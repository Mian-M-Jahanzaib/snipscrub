//! Where Windows may have put the original of a copied picture besides the
//! clipboard. The app tells the user, and leaves it alone
//! (docs/decisions/0006, 0024).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{env, fs, thread};

use serde::Serialize;
use windows::ApplicationModel::DataTransfer::Clipboard;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{FOLDERID_Screenshots, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::Result;

/// How long before or after the copy Windows may make a file of the same
/// screenshot.
const APART: Duration = Duration::from_secs(10);

/// The variables that say where OneDrive's folders are.
const ONE_DRIVE: &[&str] = &["OneDrive", "OneDriveConsumer", "OneDriveCommercial"];

/// The places where an original may be.
#[derive(Serialize)]
pub struct Elsewhere {
    /// Windows' clipboard history is on,
    history: bool,
    /// and goes to the user's other devices.
    synced: bool,
    /// It's in the folder for screenshots,
    saved: bool,
    /// and OneDrive uploads that.
    uploaded: bool,
}

impl Elsewhere {
    /// Where a picture of this size may be that was copied or saved at `time`.
    /// Only what `was_copied` can be in the history.
    pub fn look(size: (u32, u32), time: SystemTime, was_copied: bool) -> Self {
        let history = was_copied.then(history).flatten();
        let (history, synced) = history.unwrap_or_default();
        let file = file(size, time);
        let drives = || ONE_DRIVE.iter().filter_map(env::var_os);
        Self {
            history,
            synced,
            saved: file.is_some(),
            uploaded: file.is_some_and(|file| is_in(&file, drives())),
        }
    }
}

/// The file Windows made of a screenshot of this size that was copied at `time`.
pub fn file(size: (u32, u32), time: SystemTime) -> Option<PathBuf> {
    file_in(&screenshots()?, size, time)
}

fn file_in(folder: &Path, size: (u32, u32), time: SystemTime) -> Option<PathBuf> {
    let files = fs::read_dir(folder).ok()?.flatten();
    let near = files.filter_map(|file| {
        let created = file.metadata().ok()?.created().ok()?;
        belong(time, created).then(|| (apart(time, created), file.path()))
    });
    let same = near.filter(|(_, file)| image::image_dimensions(file).is_ok_and(|it| it == size));
    same.min_by_key(|(apart, _)| *apart).map(|(_, file)| file)
}

/// Whether a picture that was copied at one time and a file that was made at the
/// other can be the same screenshot.
pub fn belong(copied: SystemTime, made: SystemTime) -> bool {
    apart(copied, made) <= APART
}

fn apart(one: SystemTime, other: SystemTime) -> Duration {
    let apart = one.duration_since(other);
    apart.unwrap_or_else(|later| later.duration())
}

/// The folder where Windows saves screenshots, wherever the user has moved it.
pub fn screenshots() -> Option<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DEFAULT, None).ok()?;
        let folder = path.to_string();
        CoTaskMemFree(Some(path.0 as *const _));
        folder.ok().map(PathBuf::from)
    }
}

/// Whether Windows' clipboard history is on, and goes to other devices. It
/// only says so on a thread that's set up for windows, so this makes one.
fn history() -> Option<(bool, bool)> {
    let ask = || -> Result<(bool, bool)> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        let on = Clipboard::IsHistoryEnabled();
        let synced = Clipboard::IsRoamingEnabled();
        unsafe { CoUninitialize() };
        let on = on?;
        Ok((on, on && synced?))
    };
    thread::spawn(ask).join().ok()?.ok()
}

fn is_in(file: &Path, mut folders: impl Iterator<Item = OsString>) -> bool {
    folders.any(|folder| !folder.is_empty() && file.starts_with(folder))
}

#[cfg(test)]
mod tests {
    use std::fs::{File, FileTimes};
    use std::os::windows::fs::FileTimesExt;
    use std::process;

    use image::RgbaImage;

    use super::*;

    #[test]
    fn the_file_of_a_screenshot_is_found() {
        let folder = env::temp_dir().join(format!("snipscrub-elsewhere-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let copied = SystemTime::now() - Duration::from_secs(1000);
        let created = |name: &str, time: SystemTime| {
            let file = File::options().write(true).open(folder.join(name));
            let times = FileTimes::new().set_created(time);
            file.unwrap().set_times(times).unwrap();
        };
        let save = |name: &str, width: u32, time: SystemTime| {
            let image = RgbaImage::new(width, 20);
            image.save(folder.join(name)).unwrap();
            created(name, time);
        };
        let find = || file_in(&folder, (30, 20), copied);
        let seconds = Duration::from_secs;

        save("another size.png", 31, copied);
        save("long before.png", 30, copied - seconds(11));
        save("long after.png", 30, copied + seconds(11));
        fs::write(folder.join("half done.png"), b"\x89PNG").unwrap();
        created("half done.png", copied);
        assert_eq!(find(), None);
        save("before.png", 30, copied - seconds(6));
        assert_eq!(find(), Some(folder.join("before.png")));
        save("after.png", 30, copied + seconds(2));
        assert_eq!(find(), Some(folder.join("after.png")));

        assert_eq!(file_in(&folder.join("none"), (30, 20), copied), None);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_that_is_uploaded_is_told_from_others() {
        let file = Path::new(r"C:\Users\dana\OneDrive\Pictures\Screenshots\a.png");
        let is_in = |folder: &str| is_in(file, [OsString::from(folder)].into_iter());
        assert!(is_in(r"C:\Users\dana\OneDrive"));
        assert!(!is_in(r"C:\Users\dana\One"));
        assert!(!is_in(r"C:\Users\dana\OneDrive - Acme"));
        assert!(!is_in(""));
    }

    #[test]
    fn windows_says_whether_it_keeps_a_history() {
        assert!(history().is_some());
    }
}
