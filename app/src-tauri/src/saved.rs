//! Watches the folder where Windows saves screenshots. Most of them are copied
//! too, so the watch on the clipboard takes care of them. One that's only saved
//! is checked here, and the user hears about it if there's something private in
//! it. The file stays as it is (docs/decisions/0006, 0028).

use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, SystemTime};

use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindCloseChangeNotification,
    FindFirstChangeNotificationW, FindNextChangeNotification,
};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::core::{HSTRING, Result};

use crate::clipboard::Picture;
use crate::elsewhere;
use crate::watch::{Outcome, Watch};

/// How long nothing may happen in the folder before a new file is looked at.
/// Then it's complete, and copied too, if it's going to be.
const QUIET: Duration = Duration::from_secs(2);

/// How often to ask where the folder is. Windows only makes it for the first
/// screenshot, and the user can move it.
const EVERY: Duration = Duration::from_secs(60);

/// How many files are looked at if many come at once.
const MOST: usize = 10;

/// Starts it. `checker` makes what checks a picture, and a check that takes
/// longer than `limit` is given up. `watch` is told what's found.
pub fn start<C>(watch: Watch, checker: impl Fn() -> C + Clone + Send + 'static, limit: Duration)
where
    C: FnMut(&Picture, &dyn Fn()) -> Outcome,
{
    thread::spawn(move || {
        follow(elsewhere::screenshots, QUIET, EVERY, |files| {
            // The user hears about one of them at most.
            let mut files = files.iter().take(MOST);
            files.any(|file| look(file, &watch, &checker, limit));
        });
    });
}

/// A new file.
#[derive(Debug, PartialEq)]
struct File {
    made: SystemTime,
    path: PathBuf,
}

/// Checks the picture in a file, if it counts. Returns whether there was
/// something to tell.
fn look<C>(
    file: &File,
    watch: &Watch,
    checker: &(impl Fn() -> C + Clone + Send + 'static),
    limit: Duration,
) -> bool
where
    C: FnMut(&Picture, &dyn Fn()) -> Outcome,
{
    let counts = |size| watch.counts(size, file.made);
    if !image::image_dimensions(&file.path).is_ok_and(counts) {
        return false;
    }
    let picture = image::open(&file.path).and_then(|image| Picture::of(&image.into_rgba8()));
    let Ok(picture) = picture.map(Arc::new) else {
        return false;
    };
    // Its own thread, as one that takes too long can only be left alone.
    let (done, outcome) = mpsc::channel();
    let (checker, checked) = (checker.clone(), Arc::clone(&picture));
    thread::spawn(move || done.send(checker()(&checked, &|| {})));
    let found = match outcome.recv_timeout(limit) {
        Ok(Outcome::Clean(_, found)) => Ok(found.into()),
        Ok(Outcome::Unsure(why)) => Err(why),
        Ok(Outcome::Fine | Outcome::Private(_)) => return false,
        Err(RecvTimeoutError::Timeout) => Err("it took too long".into()),
        Err(RecvTimeoutError::Disconnected) => Err("the check broke off".into()),
    };
    watch.saved(picture, file.made, found);
    true
}

/// Gives `tell` the new files in a folder, the newest first, once nothing has
/// happened there for as long as `quiet` says. `folder` knows where it is, if
/// there's one, and is asked again and again.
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
            if let Some(newest) = files.first() {
                since = newest.made;
                tell(files);
            }
            let mut change = changes.wait(every);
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
    use std::sync::Mutex;
    use std::{env, process};

    use image::{Rgba, RgbaImage};

    use super::*;
    use crate::apart::apart;
    use crate::clipboard::Open;
    use crate::marks::Found;
    use crate::watch::{LIMITS, News, hidden_window};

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
                short(300),
                short(50),
                |files| {
                    let sizes = files
                        .iter()
                        .map(|file| fs::metadata(&file.path).unwrap().len());
                    let _ = tell.send((names(&files), sizes.collect::<Vec<_>>()));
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
            thread::sleep(Duration::from_millis(500));
            fs::create_dir(&place).unwrap();
            thread::sleep(Duration::from_millis(200));
            write(name, &["abc"]);
            assert_eq!(next(), (vec![name.to_owned()], vec![3]));
        }
        assert!(told.try_recv().is_err());
    }

    #[test]
    fn what_is_private_in_a_file_is_told() {
        apart(|| {
            // Another test may have left a picture there.
            Open::by(hidden_window().unwrap()).clear().unwrap();
            let (tell, news) = mpsc::channel();
            let tell = Mutex::new(tell);
            let tell = move |_, news| tell.lock().unwrap().send(news).unwrap();
            let never = || |_: &Picture, _: &dyn Fn()| Outcome::Fine;
            let watch = Watch::start(LIMITS, || false, never, tell).unwrap();

            // What the checker makes of a picture is up to its color.
            let checker = || {
                |picture: &Picture, _: &dyn Fn()| {
                    let found = Found {
                        name: "Password".into(),
                        boxes: vec![],
                    };
                    match picture.image().unwrap().get_pixel(0, 0)[0] {
                        0 => Outcome::Fine,
                        1 => Outcome::Clean(Picture::raw(vec![]).into(), vec![found; 2]),
                        2 => Outcome::Unsure("no idea".into()),
                        3 => panic!("this is meant to happen"),
                        _ => {
                            thread::sleep(Duration::from_secs(20));
                            Outcome::Fine
                        }
                    }
                }
            };
            let folder = Folder::new("look");
            let look = |name: &str, made| {
                let path = folder.0.join(name);
                look(
                    &File { made, path },
                    &watch,
                    &checker,
                    Duration::from_secs(2),
                )
            };
            for color in 0..=4 {
                let image = RgbaImage::from_pixel(5, 4, Rgba([color, 0, 0, 255]));
                image.save(folder.0.join(format!("{color}.png"))).unwrap();
            }
            fs::write(folder.0.join("half.png"), b"\x89PNG").unwrap();
            fs::write(folder.0.join("notes.txt"), b"nothing").unwrap();

            let now = SystemTime::now();
            for quiet in ["half.png", "notes.txt", "none.png", "0.png"] {
                assert!(!look(quiet, now), "{quiet}");
            }
            // It was made before the last picture was copied.
            assert!(!look("1.png", now - Duration::from_secs(60)));
            let next = || news.recv_timeout(Duration::from_secs(10)).unwrap();
            assert!(look("1.png", now));
            assert_eq!(next(), News::Saved(Ok(2)));
            for (name, why) in [
                ("2.png", "no idea"),
                ("3.png", "the check broke off"),
                ("4.png", "it took too long"),
            ] {
                assert!(look(name, now));
                assert_eq!(next(), News::Over);
                assert_eq!(next(), News::Saved(Err(why.into())));
            }
            assert!(news.try_recv().is_err());
        });
    }
}
