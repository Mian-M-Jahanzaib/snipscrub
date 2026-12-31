//! Puts a clean picture in the place of a saved screenshot, and brings the
//! original back (docs/decisions/0032).

use std::fs::{self, File, FileTimes};
use std::io::{self, ErrorKind, Write};
use std::os::windows::fs::FileTimesExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::recycle::Binned;

/// The folder for originals, next to the clean ones.
const ORIGINALS: &str = "Originals";

/// How often to try again if another program has a file open, and how long to
/// wait before that. Some look at every new file for a moment.
const TRIES: u32 = 10;
const PAUSE: Duration = Duration::from_millis(300);

/// What Windows says if another program has a file open, or it's only allowed
/// to some programs to change it.
const IN_USE: i32 = 32;
const NOT_ALLOWED: i32 = 5;

/// What the user wants to keep of a saved screenshot with something private in
/// it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Keep {
    /// A clean one takes the original's place, which goes to a folder of its
    /// own.
    #[default]
    Both,
    /// The same, but the original goes to the Recycle Bin.
    Clean,
    /// The original stays, and there's no clean one.
    Original,
}

/// A saved screenshot.
#[derive(Debug)]
pub struct Saved {
    path: PathBuf,
    /// If the file there is a clean one now.
    clean: Option<Clean>,
}

#[derive(Debug)]
struct Clean {
    seal: Seal,
    /// Where the original was, and where it is.
    from: PathBuf,
    original: Away,
}

#[derive(Debug)]
enum Away {
    Folder(PathBuf),
    Bin(Binned),
}

/// Tells whether a file is still the one that was written.
#[derive(Debug, PartialEq)]
struct Seal {
    size: u64,
    written: SystemTime,
}

/// Where the original of a saved screenshot is.
#[derive(Clone, Debug, PartialEq)]
pub enum Original {
    /// Where it was saved.
    Here(PathBuf),
    /// In the folder for originals.
    Folder(PathBuf),
    Bin,
}

impl Saved {
    pub fn new(path: PathBuf) -> Self {
        Self { path, clean: None }
    }

    /// The file that has the screenshot's place now.
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_clean(&self) -> bool {
        self.clean.is_some()
    }

    /// Where the original is, unless the user has deleted it.
    pub fn original(&self) -> Option<Original> {
        let there = |path: &PathBuf| path.exists().then(|| path.clone());
        match &self.clean {
            None => there(&self.path).map(Original::Here),
            Some(clean) => match &clean.original {
                Away::Folder(path) => there(path).map(Original::Folder),
                Away::Bin(binned) => binned.is_there().then_some(Original::Bin),
            },
        }
    }

    /// Puts `png`, a clean one, in the original's place, or in the place of
    /// another clean one. Returns whether it did: if the user has deleted,
    /// moved or changed the file by now, it's theirs. After an error,
    /// everything is as it was.
    pub fn put(&mut self, png: &[u8], keep: Keep) -> io::Result<bool> {
        let about = match fs::metadata(&self.path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            about => about?,
        };
        if self
            .clean
            .as_ref()
            .is_some_and(|it| it.seal != Seal::of(&about))
        {
            return Ok(false);
        }
        // Complete, before anything else changes.
        let draft = self.path.with_added_extension("tmp");
        let times = FileTimes::new()
            .set_created(about.created()?)
            .set_modified(about.modified()?);
        let written = write(&draft, png, times).and_then(|()| self.put_draft(&draft, keep));
        if written.is_err() {
            let _ = fs::remove_file(&draft);
        }
        written.map(|()| true)
    }

    fn put_draft(&mut self, draft: &Path, keep: Keep) -> io::Result<()> {
        let seal = Seal::of(&fs::metadata(draft)?);
        if let Some(clean) = &mut self.clean {
            // This replaces the one that's there.
            patiently(|| fs::rename(draft, &self.path))?;
            clean.seal = seal;
            return Ok(());
        }
        let original = patiently(|| match keep {
            Keep::Both => to_folder(&self.path).map(Away::Folder),
            Keep::Clean | Keep::Original => Binned::put(&self.path).map(Away::Bin),
        })?;
        let path = free(self.path.with_extension("png"));
        if let Err(error) = fs::rename(draft, &path) {
            let _ = original.go_back(&self.path);
            return Err(error);
        }
        self.clean = Some(Clean {
            seal,
            from: self.path.clone(),
            original,
        });
        self.path = path;
        Ok(())
    }

    /// Puts the original back in its place. After an error, everything is as it
    /// was.
    pub fn restore(&mut self) -> io::Result<()> {
        let Some(clean) = &self.clean else {
            return Ok(());
        };
        // The clean one makes room, unless it's the user's by now.
        let is_ours = fs::metadata(&self.path).is_ok_and(|about| clean.seal == Seal::of(&about));
        let aside = self.path.with_added_extension("tmp");
        if is_ours {
            patiently(|| fs::rename(&self.path, &aside))?;
        }
        let place = free(clean.from.clone());
        if let Err(error) = clean.original.go_back(&place) {
            if is_ours {
                let _ = fs::rename(&aside, &self.path);
            }
            return Err(error);
        }
        if is_ours {
            let _ = fs::remove_file(&aside);
        }
        *self = Self::new(place);
        Ok(())
    }
}

impl Away {
    fn go_back(&self, place: &Path) -> io::Result<()> {
        match self {
            Self::Folder(path) => patiently(|| fs::rename(path, place)),
            Self::Bin(binned) => binned.take_out(place),
        }
    }
}

impl Seal {
    fn of(about: &fs::Metadata) -> Self {
        Self {
            size: about.len(),
            written: about.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        }
    }
}

/// Moves a file to the folder for originals, and returns where it is.
fn to_folder(file: &Path) -> io::Result<PathBuf> {
    let name = file.file_name().ok_or(ErrorKind::InvalidInput)?;
    let folder = file.with_file_name(ORIGINALS);
    fs::create_dir_all(&folder)?;
    let place = free(folder.join(name));
    fs::rename(file, &place)?;
    Ok(place)
}

/// Writes a file that looks as old as `times` say, so it's sorted as the one
/// it stands for.
fn write(path: &Path, content: &[u8], times: FileTimes) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(content)?;
    file.set_times(times)?;
    file.sync_all()
}

/// `path`, or one with a number if there's a file already.
fn free(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let kind = path.extension().unwrap_or_default().to_string_lossy();
    let mut numbered = (2..).map(|number| path.with_file_name(format!("{name} ({number}).{kind}")));
    let free = numbered.find(|path| !path.exists());
    free.expect("there's always another number")
}

/// Tries something again if another program has the file open.
fn patiently<T>(mut work: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 1..TRIES {
        match work() {
            Err(error) if is_in_use(&error) => thread::sleep(PAUSE),
            done => return done,
        }
    }
    work()
}

/// Whether another program had the file open, so it can be worth another try.
pub fn is_in_use(error: &io::Error) -> bool {
    error.raw_os_error() == Some(IN_USE)
}

/// Why a file couldn't be replaced, for the user.
pub fn why(error: &io::Error) -> String {
    match error.raw_os_error() {
        Some(IN_USE) => "another program has it open".into(),
        Some(NOT_ALLOWED) => "Windows doesn't let SnipScrub change it".into(),
        _ => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::Instant;
    use std::{env, process};

    use super::*;

    /// A folder with a screenshot from some time ago.
    struct Test(PathBuf);

    impl Test {
        fn new(name: &str) -> Self {
            let folder = env::temp_dir().join(format!("snipscrub-{name}-{}", process::id()));
            fs::create_dir_all(&folder).unwrap();
            let test = Self(folder);
            let times = FileTimes::new().set_created(ago(50)).set_modified(ago(40));
            write(&test.at("a.png"), b"original", times).unwrap();
            test
        }

        fn at(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }

        /// All files, with what's in them.
        fn files(&self) -> Vec<(String, String)> {
            let mut files = Vec::new();
            for folder in [self.0.clone(), self.at(ORIGINALS)] {
                for file in fs::read_dir(folder).into_iter().flatten().flatten() {
                    let path = file.path();
                    if path.is_file() {
                        let name = path.strip_prefix(&self.0).unwrap().display().to_string();
                        files.push((name, fs::read_to_string(&path).unwrap()));
                    }
                }
            }
            files.sort();
            files
        }

        fn has(&self, files: &[(&str, &str)]) {
            let files = files
                .iter()
                .map(|(name, text)| ((*name).into(), (*text).into()));
            assert_eq!(self.files(), files.collect::<Vec<_>>());
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn ago(seconds: u64) -> SystemTime {
        let whole = Duration::from_secs(1_700_000_000 - seconds);
        SystemTime::UNIX_EPOCH + whole
    }

    #[test]
    fn a_clean_one_takes_the_place_and_the_original_comes_back() {
        let test = Test::new("both");
        let mut saved = Saved::new(test.at("a.png"));
        assert_eq!(saved.original(), Some(Original::Here(test.at("a.png"))));
        assert!(saved.put(b"clean", Keep::Both).unwrap());
        test.has(&[("Originals\\a.png", "original"), ("a.png", "clean")]);
        let away = test.at(ORIGINALS).join("a.png");
        assert_eq!(saved.original(), Some(Original::Folder(away.clone())));
        for file in [saved.path(), &away] {
            let about = fs::metadata(file).unwrap();
            assert_eq!(about.created().unwrap(), ago(50));
            assert_eq!(about.modified().unwrap(), ago(40));
        }
        assert!(saved.put(b"cleaner", Keep::Both).unwrap());
        test.has(&[("Originals\\a.png", "original"), ("a.png", "cleaner")]);

        saved.restore().unwrap();
        test.has(&[("a.png", "original")]);
        assert_eq!(saved.original(), Some(Original::Here(test.at("a.png"))));
        saved.restore().unwrap();
        test.has(&[("a.png", "original")]);
    }

    #[test]
    #[ignore = "uses the Recycle Bin"]
    fn the_original_can_wait_in_the_recycle_bin() {
        for keep in [Keep::Clean, Keep::Original] {
            let test = Test::new("bin");
            let mut saved = Saved::new(test.at("a.png"));
            assert!(saved.put(b"clean", keep).unwrap());
            test.has(&[("a.png", "clean")]);
            assert_eq!(saved.original(), Some(Original::Bin));
            saved.restore().unwrap();
            test.has(&[("a.png", "original")]);
            let about = fs::metadata(saved.path()).unwrap();
            assert_eq!(about.modified().unwrap(), ago(40));
        }
    }

    #[test]
    fn no_other_file_is_overwritten() {
        let test = Test::new("names");
        fs::create_dir(test.at(ORIGINALS)).unwrap();
        fs::write(test.at("Originals\\a.png"), "older").unwrap();
        fs::write(test.at("b.jpg"), "photo").unwrap();
        fs::write(test.at("b.png"), "other").unwrap();
        let (mut a, mut b) = (Saved::new(test.at("a.png")), Saved::new(test.at("b.jpg")));
        assert!(a.put(b"clean a", Keep::Both).unwrap());
        assert!(b.put(b"clean b", Keep::Both).unwrap());
        test.has(&[
            ("Originals\\a (2).png", "original"),
            ("Originals\\a.png", "older"),
            ("Originals\\b.jpg", "photo"),
            ("a.png", "clean a"),
            ("b (2).png", "clean b"),
            ("b.png", "other"),
        ]);
        fs::write(test.at("b.jpg"), "new").unwrap();
        a.restore().unwrap();
        b.restore().unwrap();
        test.has(&[
            ("Originals\\a.png", "older"),
            ("a.png", "original"),
            ("b (2).jpg", "photo"),
            ("b.jpg", "new"),
            ("b.png", "other"),
        ]);
    }

    #[test]
    fn what_the_user_does_with_a_file_stays() {
        // Changed, and then the original comes back next to it.
        let test = Test::new("changed");
        let mut saved = Saved::new(test.at("a.png"));
        saved.put(b"clean", Keep::Both).unwrap();
        fs::write(test.at("a.png"), "drawn on").unwrap();
        assert!(!saved.put(b"cleaner", Keep::Both).unwrap());
        test.has(&[("Originals\\a.png", "original"), ("a.png", "drawn on")]);
        saved.restore().unwrap();
        test.has(&[("a (2).png", "original"), ("a.png", "drawn on")]);

        // Deleted, first the clean one and then the original too.
        let test = Test::new("deleted");
        let mut saved = Saved::new(test.at("a.png"));
        saved.put(b"clean", Keep::Both).unwrap();
        fs::remove_file(test.at("a.png")).unwrap();
        assert!(!saved.put(b"cleaner", Keep::Both).unwrap());
        test.has(&[("Originals\\a.png", "original")]);
        fs::remove_file(test.at("Originals\\a.png")).unwrap();
        assert_eq!(saved.original(), None);
        assert!(saved.restore().is_err());

        let mut gone = Saved::new(test.at("none.png"));
        assert!(!gone.put(b"clean", Keep::Both).unwrap());
        assert_eq!(gone.original(), None);
        test.has(&[]);
    }

    #[test]
    fn a_file_that_is_open_elsewhere_is_waited_for() {
        let test = Test::new("open");
        let open = |time: u64| {
            // Others may read it meanwhile, but not move it.
            let open = File::options()
                .read(true)
                .share_mode(1)
                .open(test.at("a.png"));
            let open = open.unwrap();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(time));
                drop(open);
            })
        };
        let mut saved = Saved::new(test.at("a.png"));
        let released = open(500);
        assert!(saved.put(b"clean", Keep::Both).unwrap());
        released.join().unwrap();
        test.has(&[("Originals\\a.png", "original"), ("a.png", "clean")]);

        // Not forever, and then nothing has changed.
        let start = Instant::now();
        let released = open(u64::from(TRIES) * 300 + 1500);
        let error = saved.restore().unwrap_err();
        assert_eq!(why(&error), "another program has it open");
        assert!(start.elapsed() >= PAUSE * (TRIES - 1));
        test.has(&[("Originals\\a.png", "original"), ("a.png", "clean")]);
        let error = saved.put(b"cleaner", Keep::Both).map(|_| ());
        released.join().unwrap();
        if error.is_err() {
            test.has(&[("Originals\\a.png", "original"), ("a.png", "clean")]);
        }
        saved.restore().unwrap();
        test.has(&[("a.png", "original")]);
    }
}
