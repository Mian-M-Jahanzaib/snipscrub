//! Watches the folder where Windows saves screenshots, and says which files are
//! new there (docs/decisions/0028).

use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindCloseChangeNotification,
    FindFirstChangeNotificationW, FindNextChangeNotification,
};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::core::{HSTRING, Result};

use crate::elsewhere;
use crate::files::{File, Files};

/// How long nothing may happen in the folder before a new file is looked at.
/// Then it's complete, and copied too, if it's going to be.
const QUIET: Duration = Duration::from_secs(2);

/// How often to ask where the folder is. Windows only makes it for the first
/// screenshot, and the user can move it.
const EVERY: Duration = Duration::from_secs(60);

/// Starts it. `files` gets the new ones.
pub fn start(files: Files) {
    thread::spawn(move || follow(elsewhere::screenshots, QUIET, EVERY, |new| files.add(new)));
}

/// Gives `tell` the new files in a folder, the newest first, once nothing has
/// happened there for as long as `quiet` says. That's none if something else
/// happened, such as a file that was deleted, or if nothing did for long.
/// `folder` knows where it is, if there's one, and is asked again and again.
fn follow(
    folder: impl Fn() -> Option<PathBuf>,
    quiet: Duration,
    every: Duration,
    mut tell: impl FnMut(Vec<File>),
) -> ! {
    let mut since = SystemTime::now();
    loop {
        let place = folder();
        let changes = place
            .as_deref()
            .and_then(|place| Changes::in_folder(place).ok());
        let (Some(place), Some(changes)) = (place, changes) else {
            thread::sleep(every);
            continue;
        };
        while folder().as_ref() == Some(&place) {
            // Somebody may have set the clock back.
            since = since.min(SystemTime::now());
            let files = new_files(&place, since);
            // One that was made in this very moment isn't complete yet.
            let mut change = changes.wait(Duration::ZERO);
            if let Ok(false) = change {
                if let Some(newest) = files.first() {
                    since = newest.made;
                }
                tell(files);
                change = changes.wait(every);
            }
            while let Ok(true) = change {
                change = changes.wait(quiet);
            }
            // If the folder was deleted, there may be another one by now.
            if change.is_err() {
                break;
            }
        }
    }
}

/// The files that were made in a folder after `since`, the newest first. One
/// that was only moved or copied there was written before it was made, or made
/// before.
fn new_files(folder: &Path, since: SystemTime) -> Vec<File> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let new = files.filter_map(|file| {
        let about = file.metadata().ok()?;
        let made = about.created().ok()?;
        let is_new = made > since && about.modified().ok()? >= made && about.is_file();
        is_new.then(|| File {
            made,
            path: file.path(),
        })
    });
    let mut new: Vec<_> = new.collect();
    new.sort_by_key(|file| Reverse(file.made));
    new
}

/// What Windows tells about the files in a folder.
struct Changes(HANDLE);

impl Changes {
    fn in_folder(folder: &Path) -> Result<Self> {
        let kinds = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE;
        let folder = HSTRING::from(folder);
        unsafe { FindFirstChangeNotificationW(&folder, false, kinds) }.map(Self)
    }

    /// Waits for a change, but no longer than this. It's an error if the
    /// folder is gone.
    fn wait(&self, time: Duration) -> Result<bool> {
        unsafe {
            if WaitForSingleObject(self.0, time.as_millis() as u32) != WAIT_OBJECT_0 {
                return Ok(false);
            }
            FindNextChangeNotification(self.0)?;
        }
        Ok(true)
    }
}

impl Drop for Changes {
    fn drop(&mut self) {
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use std::fs::FileTimes;
    use std::os::windows::fs::FileTimesExt;
    use std::sync::mpsc;
    use std::{env, process};

    use super::*;

    /// A folder that's gone when the test is over.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = env::temp_dir().join(format!("snipscrub-{name}-{}", process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        /// Makes a file that says when it was made and written.
        fn add(&self, name: &str, made: SystemTime, written: SystemTime) {
            let file = fs::File::create(self.0.join(name)).unwrap();
            let times = FileTimes::new().set_created(made).set_modified(written);
            file.set_times(times).unwrap();
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(files: &[File]) -> Vec<String> {
        let name = |file: &File| {
            file.path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };
        files.iter().map(name).collect()
    }

    #[test]
    fn only_files_that_were_made_there_are_new() {
        let folder = Folder::new("new");
        let since = SystemTime::now() - Duration::from_secs(100);
        let after = |seconds| since + Duration::from_secs(seconds);
        folder.add("old.png", since, after(5));
        folder.add("copied there.png", after(5), after(4));
        folder.add("first.png", after(1), after(1));
        folder.add("third.png", after(3), after(3));
        folder.add("second.png", after(2), after(4));
        fs::create_dir(folder.0.join("a folder")).unwrap();

        let new = names(&new_files(&folder.0, since));
        assert_eq!(new, ["third.png", "second.png", "first.png"]);
        assert_eq!(new_files(&folder.0.join("none"), since), []);
    }

    #[test]
    fn a_new_file_is_told_about_once_it_is_complete() {
        let folder = Folder::new("follow");
        let place = folder.0.join("Screenshots");
        let (tell, told) = mpsc::channel();
        let there = place.clone();
        thread::spawn(move || {
            let short = Duration::from_millis;
            follow(
                || Some(there.clone()),
                short(500),
                short(50),
                |files| {
                    let sizes = files
                        .iter()
                        .map(|file| fs::metadata(&file.path).unwrap().len());
                    let sizes: Vec<_> = sizes.collect();
                    if !sizes.is_empty() {
                        let _ = tell.send((names(&files), sizes));
                    }
                },
            );
        });
        let next = || told.recv_timeout(Duration::from_secs(10)).unwrap();
        let write = |name: &str, parts: &[&str]| {
            let mut all = String::new();
            for part in parts {
                all += part;
                fs::write(place.join(name), &all).unwrap();
                thread::sleep(Duration::from_millis(60));
            }
        };

        // Windows makes the folder for the first one.
        thread::sleep(Duration::from_millis(100));
        fs::create_dir(&place).unwrap();
        thread::sleep(Duration::from_millis(200));
        write("1.png", &["ab", "cd", "ef"]);
        assert_eq!(next(), (vec!["1.png".to_owned()], vec![6]));
        write("2.png", &["ab", "cd"]);
        write("3.png", &["a"]);
        let both = vec!["3.png".to_owned(), "2.png".to_owned()];
        assert_eq!(next(), (both, vec![1, 4]));

        // The user deletes it, and Windows makes another.
        for name in ["4.png", "5.png"] {
            write("too late.png", &["a"]);
            fs::remove_dir_all(&place).unwrap();
            thread::sleep(Duration::from_millis(700));
            fs::create_dir(&place).unwrap();
            thread::sleep(Duration::from_millis(200));
            write(name, &["abc"]);
            assert_eq!(next(), (vec![name.to_owned()], vec![3]));
        }
        assert!(told.try_recv().is_err());
    }
}
