//! Starting together with Windows, as SnipScrub hides nothing while it isn't
//! running (docs/decisions/0035).
//!
//! When the user signs in, Windows starts what's on a list in the registry. An
//! app from the Microsoft Store has a task instead, which its package names.
//! Windows' own settings can turn off both.

use std::env;
use std::error::Error;
use std::ffi::c_void;
use std::sync::Arc;

use windows::ApplicationModel::StartupTask;
use windows::ApplicationModel::StartupTaskState as State;
use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, REG_ROUTINE_FLAGS, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, h, w};

use crate::settings::Store;

/// What the list and the package call the app.
const NAME: &HSTRING = h!("SnipScrub");
/// The list, and what the user turned off on it in Windows' settings or the
/// Task Manager.
const LIST: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const SWITCHES: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Whether Windows starts the app when the user signs in, for the window's page.
#[tauri::command(async)]
pub fn autostart() -> std::result::Result<bool, String> {
    is_on().map_err(|error| error.to_string())
}

/// Turns that on or off.
#[tauri::command(async)]
pub fn change_autostart(
    store: tauri::State<Arc<Store>>,
    on: bool,
) -> std::result::Result<(), String> {
    turn(on).map_err(|error| error.to_string())?;
    store
        .change(|settings| settings.no_autostart = !on)
        .map_err(|error| error.to_string())
}

/// What somebody who installs the app expects: it's there after the next
/// sign-in too, unless they turn that off. To be called at every start, because
/// an update may have taken it off the list. A package says the same in its
/// manifest, and a copy nobody installed isn't put on the list.
pub fn begin(store: &Store, first_start: bool) {
    let installed = env::current_exe().is_ok_and(|exe| {
        // The installer puts that next to it.
        exe.with_file_name("uninstall.exe").is_file()
    });
    if installed && !is_package() && store.may_autostart() {
        // If it fails, the switch in the settings says so.
        let _ = List::of_user().and_then(|list| list.begin(first_start));
    }
}

fn is_on() -> Result<bool> {
    if is_package() {
        let state = task()?.State()?;
        return Ok(matches!(state, State::Enabled | State::EnabledByPolicy));
    }
    List::of_user()?.is_on()
}

fn turn(on: bool) -> Result<()> {
    if is_package() {
        let task = task()?;
        // Windows doesn't let the app undo what the user or a company decided.
        let _ = match on {
            true => task.RequestEnableAsync()?.join().map(|_| ()),
            false => task.Disable(),
        };
    } else {
        List::of_user()?.turn(on)?;
    }
    if is_on()? != on {
        return Err("it's set in Windows' settings, under Apps > Startup".into());
    }
    Ok(())
}

/// Whether the app came as a package, as those from the Microsoft Store do.
pub fn is_package() -> bool {
    let mut length = 0;
    unsafe { GetCurrentPackageFullName(&mut length, None) != APPMODEL_ERROR_NO_PACKAGE }
}

fn task() -> windows::core::Result<StartupTask> {
    StartupTask::GetAsync(NAME)?.join()
}

/// The list in the registry.
struct List {
    /// Where the user's part of it begins.
    user: HKEY,
    /// What's on the list for this program: where it is, in quotes.
    command: String,
}

impl List {
    fn of_user() -> Result<Self> {
        Ok(Self {
            user: HKEY_CURRENT_USER,
            command: format!("\"{}\"", env::current_exe()?.display()),
        })
    }

    /// Whether Windows starts this program.
    fn is_on(&self) -> Result<bool> {
        // An odd number in the first byte means off.
        let switch = self.read(SWITCHES, RRF_RT_REG_BINARY)?;
        let is_off = switch.is_some_and(|data| data.first().is_some_and(|state| state % 2 == 1));
        Ok(self.has_it()? && !is_off)
    }

    fn turn(&self, on: bool) -> Result<()> {
        if on {
            self.add()?;
        } else {
            self.remove(LIST)?;
        }
        // It's the last word: without it, what's on the list counts.
        self.remove(SWITCHES)
    }

    /// Turns it on at the first start. Later, it only makes sure that the program
    /// is on the list: whether that's turned off is up to the user.
    fn begin(&self, first_start: bool) -> Result<()> {
        if first_start {
            self.turn(true)
        } else if !self.has_it()? {
            self.add()
        } else {
            Ok(())
        }
    }

    /// Whether this program is on it. Another copy that's somewhere else doesn't
    /// count.
    fn has_it(&self) -> Result<bool> {
        let Some(data) = self.read(LIST, RRF_RT_REG_SZ)? else {
            return Ok(false);
        };
        let (letters, _) = data.as_chunks();
        let letters: Vec<u16> = letters
            .iter()
            .map(|&pair| u16::from_ne_bytes(pair))
            .collect();
        let command = String::from_utf16_lossy(&letters).to_lowercase();
        Ok(command.trim_end_matches('\0') == self.command.to_lowercase())
    }

    fn add(&self) -> Result<()> {
        let command = HSTRING::from(&self.command);
        // With the zero at the end
        let size = (command.len() as u32 + 1) * 2;
        let data = Some(command.as_ptr() as *const c_void);
        unsafe { RegSetKeyValueW(self.user, LIST, NAME, REG_SZ.0, data, size) }.ok()?;
        Ok(())
    }

    fn read(&self, key: PCWSTR, kind: REG_ROUTINE_FLAGS) -> Result<Option<Vec<u8>>> {
        // Longer than any path
        let mut data = vec![0; 1 << 16];
        let mut size = data.len() as u32;
        let to = Some(data.as_mut_ptr().cast());
        let read = unsafe { RegGetValueW(self.user, key, NAME, kind, None, to, Some(&mut size)) };
        if read == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        read.ok()?;
        data.truncate(size as usize);
        Ok(Some(data))
    }

    fn remove(&self, key: PCWSTR) -> Result<()> {
        match unsafe { RegDeleteKeyValueW(self.user, key, NAME) } {
            WIN32_ERROR(0) | ERROR_FILE_NOT_FOUND => Ok(()),
            error => Ok(error.ok()?),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, process};

    use windows::Win32::System::Registry::{
        KEY_ALL_ACCESS, REG_BINARY, REG_PROCESS_APPKEY, RegCloseKey, RegLoadAppKeyW,
    };

    use super::*;

    /// A registry of its own, in a file that's gone afterwards.
    fn with_list(name: &str, test: impl FnOnce(&mut List)) {
        let folder = env::temp_dir().join(format!("snipscrub-{name}-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = HSTRING::from(folder.join("registry").as_path());
        let mut user = HKEY::default();
        unsafe { RegLoadAppKeyW(&file, &mut user, KEY_ALL_ACCESS.0, REG_PROCESS_APPKEY, None) }
            .ok()
            .unwrap();
        let command = r#""C:\Users\Dana Berg\AppData\Local\SnipScrub\snipscrub-app.exe""#;
        test(&mut List {
            user,
            command: command.into(),
        });
        unsafe { RegCloseKey(user) }.ok().unwrap();
        fs::remove_dir_all(folder).unwrap();
    }

    /// What the Task Manager does when somebody turns it off there.
    fn turn_off_there(list: &List) {
        let off = [3, 0, 0, 0, 0x5C, 0x1D, 0x26, 0x3A, 0x6F, 0x7B, 0xDD, 1];
        let data = Some(off.as_ptr() as *const c_void);
        unsafe { RegSetKeyValueW(list.user, SWITCHES, NAME, REG_BINARY.0, data, 12) }
            .ok()
            .unwrap();
    }

    #[test]
    fn windows_starts_what_is_on_the_list() {
        with_list("list", |list| {
            assert!(!list.is_on().unwrap());
            // Taking it off twice is fine, and so is putting it on twice.
            for on in [false, true, true, false, false, true] {
                list.turn(on).unwrap();
                assert_eq!(list.is_on().unwrap(), on);
            }
            turn_off_there(list);
            assert!(!list.is_on().unwrap());
            list.turn(true).unwrap();
            assert!(list.is_on().unwrap());

            // Another copy isn't this one, but letters' case makes no difference.
            let command = list.command.clone();
            list.command = command.replace("SnipScrub", "Old");
            assert!(!list.is_on().unwrap());
            list.command = command.to_uppercase();
            assert!(list.is_on().unwrap());
        });
    }

    #[test]
    fn an_update_changes_nothing() {
        with_list("update", |list| {
            // What's left of a copy from before doesn't matter.
            turn_off_there(list);
            list.begin(true).unwrap();
            assert!(list.is_on().unwrap());
            for off in [false, true] {
                if off {
                    turn_off_there(list);
                }
                // The next start, one after the old version was removed first, and
                // one after the new version went to another folder
                for update in 0..3 {
                    match update {
                        1 => list.remove(LIST).unwrap(),
                        2 => list.command.insert_str(1, "D:"),
                        _ => {}
                    }
                    list.begin(false).unwrap();
                    assert!(list.has_it().unwrap());
                    assert_eq!(list.is_on().unwrap(), !off);
                }
            }
        });
    }

    #[test]
    fn nobody_installed_the_tests() {
        let file = env::temp_dir().join(format!("snipscrub-nobody-{}.json", process::id()));
        assert!(!is_package());
        begin(&Store::open(file).unwrap(), true);
        assert!(!is_on().unwrap());
    }
}
