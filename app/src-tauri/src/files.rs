//! Keeps saved screenshots in line with what the user sees: once something
//! private in one is hidden, its file shows the same, and the original goes
//! where the user wants it (docs/decisions/0032).
//!
//! It has a thread of its own, as a file can take a moment: another program may
//! have it open.

use std::path::{Path, PathBuf};
use std::result;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use image::{ImageResult, RgbaImage};
use snipscrub_core::burn;

use crate::clipboard::Picture;
use crate::elsewhere;
use crate::marks::Choice;
use crate::replace::{Keep, Original, Saved, is_in_use, why};
use crate::track::Track;
use crate::watch::{Checked, Last, Outcome, Place, Watch};

/// How many new files are checked at once only to tell the user.
const MOST: usize = 10;

/// How often to look whether the check of a copied picture is over. Mostly
/// there's news about that, but not if something else is copied meanwhile.
const SOON: Duration = Duration::from_secs(1);

/// How far apart a color may be in two pictures that are the same. Programs
/// round differently.
const ROUNDED: u8 = 2;

/// A new file in the folder for screenshots.
#[derive(Debug, PartialEq)]
pub struct File {
    pub made: SystemTime,
    pub path: PathBuf,
}

/// What the rest of the app can ask of it.
#[derive(Clone)]
pub struct Files {
    orders: Sender<Order>,
    known: Arc<Mutex<Known>>,
    folder: Folder,
}

/// Says where screenshots are saved, if anywhere.
type Folder = fn() -> Option<PathBuf>;

/// What's known about files, for whoever can't wait for the thread.
#[derive(Default)]
struct Known {
    /// The number of the last picture that has a file, and where its original
    /// is, unless the user has deleted that.
    last: Option<(u64, Option<Original>)>,
    /// The clean files that were made since the program started.
    clean: Vec<PathBuf>,
}

enum Order {
    /// These are new, the newest first. If there are none, something else may
    /// have happened in the folder.
    New(Vec<File>),
    /// Something happened to the user's last picture.
    Look,
    /// The user wants the file of a picture to show this.
    Put {
        number: u64,
        choice: Choice,
        /// Whether it was about the file, so the settings don't matter.
        is_asked: bool,
        answer: Sender<result::Result<Option<PathBuf>, String>>,
    },
}

/// What the thread needs to know from the rest of the app.
pub struct Rules {
    /// What the user wants to keep.
    pub keep: Box<dyn Fn() -> Keep + Send>,
    /// Whether nothing may happen before the user says so.
    pub asks_first: Box<dyn Fn() -> bool + Send>,
    /// Whether a screenshot is forgotten when the user deletes its file.
    pub forgets: Box<dyn Fn() -> bool + Send>,
    /// Hears that the file of the last picture has changed.
    pub tell: Box<dyn Fn() + Send>,
    /// How long a check may take.
    pub limit: Duration,
}

impl Files {
    /// `start` gets it to work. Before that, orders wait.
    pub fn new(folder: Folder) -> (Self, Waiting) {
        let (orders, waiting) = mpsc::channel();
        let files = Self {
            orders,
            known: Arc::default(),
            folder,
        };
        (files, Waiting(waiting))
    }

    /// These files are new in the folder for screenshots, the newest first.
    /// Without any, it only looks whether the user has deleted one.
    pub fn add(&self, files: Vec<File>) {
        let _ = self.orders.send(Order::New(files));
    }

    /// There's news about the user's last picture.
    pub fn look(&self) {
        let _ = self.orders.send(Order::Look);
    }

    /// Puts the picture with this number in the place of its file, with `choice`
    /// painted over. Returns where that is, or nothing if there's no such file,
    /// or if files are to stay as they are. That doesn't matter if the user
    /// `is_asked` about the file itself.
    pub fn put(
        &self,
        number: u64,
        choice: Choice,
        is_asked: bool,
    ) -> result::Result<Option<PathBuf>, String> {
        let (answer, wait) = mpsc::channel();
        let _ = self.orders.send(Order::Put {
            number,
            choice,
            is_asked,
            answer,
        });
        wait.recv().map_err(|error| error.to_string())?
    }

    /// Where the original of a picture is, among the files. `size` and `time`
    /// say which one it is, if nobody has seen its file yet.
    pub fn original(&self, number: u64, size: (u32, u32), time: SystemTime) -> Option<Original> {
        let known = lock(&self.known);
        if let Some((_, original)) = known.last.as_ref().filter(|(it, _)| *it == number) {
            // The user may have deleted it since.
            return original.clone().filter(|original| match original {
                Original::Here(path) | Original::Folder(path) => path.exists(),
                Original::Bin => true,
            });
        }
        drop(known);
        self.find(size, time).map(Original::Here)
    }

    /// The file of a picture that nobody has told about: it may have been there
    /// before the program started.
    fn find(&self, size: (u32, u32), time: SystemTime) -> Option<PathBuf> {
        let clean = lock(&self.known).clean.clone();
        let is_clean = |file: &Path| clean.iter().any(|clean| clean == file);
        elsewhere::file(&(self.folder)()?, size, time, |file| !is_clean(file))
    }

    /// Clean files aren't originals.
    fn remember(&self, saved: &Saved) {
        let mut known = lock(&self.known);
        if saved.is_clean() && !known.clean.iter().any(|path| path == saved.path()) {
            known.clean.push(saved.path().into());
        }
    }
}

/// The orders for a thread that hasn't started yet.
pub struct Waiting(Receiver<Order>);

impl Waiting {
    /// Starts the thread. `checker` makes what checks a picture.
    pub fn start<C>(
        self,
        files: &Files,
        watch: Watch,
        checker: impl Fn() -> C + Clone + Send + 'static,
        rules: Rules,
    ) where
        C: FnMut(&Picture, &dyn Fn()) -> Outcome,
    {
        let files = files.clone();
        thread::spawn(move || {
            let keeper = Keeper {
                files,
                watch,
                checker,
                rules,
                last: None,
                stuck: Vec::new(),
            };
            keeper.work(&self.0);
        });
    }
}

/// The file of the user's last picture.
struct Kept {
    /// The picture's.
    number: u64,
    picture: Arc<Picture>,
    made: SystemTime,
    saved: Saved,
    /// Where the file goes if the user moves it.
    track: Option<Track>,
    /// Whether the picture was checked by now.
    is_checked: bool,
    /// What was painted over in the picture when the file was brought in line
    /// with it for the last time.
    hidden: Option<Choice>,
}

impl Kept {
    /// Whether it's the file of this picture, which has another number.
    fn is_of(&self, picture: &Picture) -> bool {
        let is_same = |image| is_same(picture, &image);
        picture.size() == self.picture.size() && pixels(&self.picture).is_some_and(is_same)
    }
}

struct Keeper<C> {
    files: Files,
    watch: Watch,
    checker: C,
    rules: Rules,
    last: Option<Kept>,
    /// Files that another program had open for too long.
    stuck: Vec<File>,
}

impl<C, F> Keeper<F>
where
    C: FnMut(&Picture, &dyn Fn()) -> Outcome,
    F: Fn() -> C + Clone + Send + 'static,
{
    fn work(mut self, orders: &Receiver<Order>) {
        loop {
            let order = match self.last.as_ref().is_some_and(|last| !last.is_checked) {
                true => orders.recv_timeout(SOON),
                false => orders.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match order {
                Ok(Order::New(files)) => {
                    if !files.is_empty() {
                        self.add(files);
                    }
                    self.forget_deleted();
                }
                Ok(Order::Look) | Err(RecvTimeoutError::Timeout) => self.follow(),
                Ok(Order::Put {
                    number,
                    choice,
                    is_asked,
                    answer,
                }) => {
                    let put = self.put(number, choice, is_asked);
                    self.publish();
                    let _ = answer.send(put);
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.publish();
        }
    }

    /// Whether files are replaced without asking.
    fn replaces(&self) -> bool {
        (self.rules.keep)() != Keep::Original && !(self.rules.asks_first)()
    }

    /// Looks at new files, the newest first. The user hears about one of them
    /// at most.
    fn add(&mut self, mut files: Vec<File>) {
        files.append(&mut self.stuck);
        if !self.replaces() {
            files.truncate(MOST);
        }
        let mut is_told = false;
        for File { made, path } in files {
            let Ok(image) = image::open(&path) else {
                continue;
            };
            let image = burn::flatten(&image.into_rgba8());
            let Ok(picture) = Picture::of(&image).map(Arc::new) else {
                continue;
            };
            let saved = Saved::new(path);
            match self.number_of(&image) {
                Some(number) => {
                    self.let_go();
                    self.last = Some(Kept {
                        number,
                        picture,
                        made,
                        saved,
                        track: None,
                        is_checked: false,
                        hidden: None,
                    });
                    self.follow();
                }
                None => is_told |= self.check(picture, made, saved, !is_told),
            }
        }
    }

    /// The number of the user's last picture, if this is the same.
    fn number_of(&self, image: &RgbaImage) -> Option<u64> {
        let (number, picture) = match self.watch.last() {
            Last::Checked(picture) => (picture.number, picture.original),
            Last::Unchecked(number, picture) => (number, picture),
            Last::Other => return None,
        };
        is_same(&picture, image).then_some(number)
    }

    /// Checks a screenshot that isn't the user's last picture, and puts a clean
    /// one in its place. Returns whether the user hears about it.
    fn check(
        &mut self,
        picture: Arc<Picture>,
        made: SystemTime,
        mut saved: Saved,
        may_tell: bool,
    ) -> bool {
        let counts = |size| self.watch.counts(size, made);
        let counts = may_tell && picture.size().is_some_and(counts);
        if !counts && !self.replaces() {
            return false;
        }
        let (clean, found) = match self.outcome(&picture) {
            Outcome::Clean(clean, found) => (Some(clean), Ok(Arc::from(found))),
            Outcome::Unsure(why) => (None, Err(why)),
            Outcome::Fine | Outcome::Private(_) => return false,
        };
        let clean = clean.as_deref().and_then(Picture::png);
        if let Some(png) = clean.filter(|_| self.replaces()) {
            match saved.put(png, (self.rules.keep)()) {
                Ok(true) => {}
                // The user has deleted it.
                Ok(false) => return false,
                Err(error) if is_in_use(&error) => self.stuck.push(File {
                    made,
                    path: saved.path().into(),
                }),
                Err(_) => {}
            }
        }
        self.files.remember(&saved);
        let is_clean = saved.is_clean();
        let hidden = found.as_ref().ok().filter(|_| is_clean);
        let hidden = hidden.map(|found| Choice::all(found));
        let told = counts.then(|| {
            let picture = Arc::clone(&picture);
            self.watch.saved(picture, made, found, is_clean)
        });
        let told = told.flatten();
        // Somebody may have copied it in the meantime.
        let image = || Some(burn::flatten(&picture.image().ok()?));
        if let Some(number) = told.or_else(|| self.number_of(&image()?)) {
            self.let_go();
            self.last = Some(Kept {
                number,
                picture,
                made,
                saved,
                track: None,
                is_checked: true,
                hidden,
            });
            self.follow();
        }
        told.is_some()
    }

    /// What a check says about a picture. It has its own thread, as one that
    /// takes too long can only be left alone.
    fn outcome(&self, picture: &Arc<Picture>) -> Outcome {
        let (done, outcome) = mpsc::channel();
        let (checker, picture) = (self.checker.clone(), Arc::clone(picture));
        thread::spawn(move || done.send(checker()(&picture, &|| {})));
        outcome
            .recv_timeout(self.rules.limit)
            .unwrap_or_else(|error| {
                Outcome::Unsure(match error {
                    RecvTimeoutError::Timeout => "it took too long".into(),
                    RecvTimeoutError::Disconnected => "the check broke off".into(),
                })
            })
    }

    /// Who deletes a screenshot mostly doesn't want to paste it either, or see
    /// it in the window.
    fn forget_deleted(&mut self) {
        let is_deleted = |last: &mut Kept| {
            let track = last.track.as_ref();
            !last.saved.path().exists() && track.is_some_and(Track::is_deleted)
        };
        if (self.rules.forgets)()
            && let Some(last) = self.last.take_if(is_deleted)
        {
            self.watch.discard(last.number);
        }
    }

    /// The last picture isn't this one anymore. If nobody has checked it, it's
    /// done now.
    fn let_go(&mut self) {
        if let Some(last) = self.last.take_if(|last| !last.is_checked) {
            self.check(last.picture, last.made, last.saved, false);
        }
        self.last = None;
    }

    /// Brings the file of the last picture in line with it.
    fn follow(&mut self) {
        let Some(mut last) = self.last.take() else {
            return;
        };
        let is_it = |number, picture: &Picture| number == last.number || last.is_of(picture);
        let picture = match self.watch.last() {
            Last::Checked(it) if is_it(it.number, &it.original) => it,
            Last::Unchecked(number, original) if is_it(number, &original) => {
                last.number = number;
                self.last = Some(last);
                return;
            }
            _ => {
                self.last = Some(last);
                return self.let_go();
            }
        };
        last.number = picture.number;
        last.is_checked = true;
        let hidden = hidden(&picture);
        if hidden == last.hidden {
            self.last = Some(last);
            return;
        }
        match &hidden {
            None => {
                if last.saved.restore().is_err() && picture.place == Place::File {
                    // It's still a clean one.
                    let choice = last.hidden.take().expect("it was hidden");
                    self.watch.replaced(last.number, choice.clone());
                    last.hidden = Some(choice);
                    self.last = Some(last);
                    return;
                }
            }
            Some(_) if !last.saved.is_clean() && (self.rules.keep)() == Keep::Original => {}
            Some(choice) => {
                let png = png(&picture, choice);
                let put = png.map(|png| last.saved.put(&png, (self.rules.keep)()));
                if let Ok(Err(error)) = put {
                    self.watch.stays(last.number, why(&error));
                }
                self.files.remember(&last.saved);
            }
        }
        last.hidden = hidden;
        self.last = Some(last);
    }

    /// Does what the user wants with the file of a picture.
    fn put(
        &mut self,
        number: u64,
        choice: Choice,
        is_asked: bool,
    ) -> result::Result<Option<PathBuf>, String> {
        self.follow();
        let picture = match self.watch.last() {
            Last::Checked(picture) if picture.number == number => picture,
            _ => return Err("there's another picture by now".into()),
        };
        if self.last.as_ref().is_none_or(|last| last.number != number) {
            self.last = self.find(&picture);
        }
        let Some(last) = &mut self.last else {
            return Ok(None);
        };
        let keep = (self.rules.keep)();
        if !is_asked && !last.saved.is_clean() && keep == Keep::Original {
            return Ok(None);
        }
        let png = png(&picture, &choice)?;
        if !last.saved.put(&png, keep).map_err(|error| why(&error))? {
            return Ok(None);
        }
        let path = last.saved.path().to_owned();
        self.files.remember(&last.saved);
        if picture.place == Place::File {
            last.hidden = Some(choice.clone());
        }
        self.watch.replaced(number, choice);
        Ok(Some(path))
    }

    /// The file of a picture, if it's there and nobody has told about it yet.
    fn find(&self, picture: &Checked) -> Option<Kept> {
        let path = self.files.find(picture.original.size()?, picture.time)?;
        let image = burn::flatten(&image::open(&path).ok()?.into_rgba8());
        is_same(&picture.original, &image).then(|| Kept {
            number: picture.number,
            picture: Arc::clone(&picture.original),
            made: picture.time,
            saved: Saved::new(path),
            track: None,
            is_checked: true,
            hidden: None,
        })
    }

    /// Lets the others know where the original of the last picture is, and
    /// keeps track of its file, which may be another one by now.
    fn publish(&mut self) {
        if let Some(last) = &mut self.last
            && let Some(track) = Track::of(last.saved.path())
        {
            last.track = Some(track);
        }
        let last = self.last.as_ref();
        let last = last.map(|last| (last.number, last.saved.original()));
        let mut known = lock(&self.files.known);
        if known.last != last {
            known.last = last;
            drop(known);
            (self.rules.tell)();
        }
    }
}

/// What's hidden in a picture now, if anything is.
fn hidden(picture: &Checked) -> Option<Choice> {
    match (&picture.choice, &picture.found) {
        // The user sees the original, or nobody has decided yet.
        _ if matches!(picture.place, Place::Clipboard | Place::File) => None,
        (Some(choice), _) => Some(choice.clone()),
        (None, Ok(found)) => Some(Choice::all(found)),
        // It was only taken off the clipboard.
        (None, Err(_)) => None,
    }
}

/// A PNG file of a picture with `choice` painted over. An original is never
/// written, whatever that says.
fn png(picture: &Checked, choice: &Choice) -> result::Result<Vec<u8>, String> {
    let original = pixels(&picture.original).ok_or("it can't be read")?;
    let mut image = original.clone();
    choice.paint(&mut image, picture.found.as_deref().unwrap_or_default());
    if image == original {
        return Err("nothing in it is hidden".into());
    }
    burn::to_png(&image).map_err(|error| error.to_string())
}

/// What a picture looks like.
fn pixels(picture: &Picture) -> Option<RgbaImage> {
    let image: ImageResult<RgbaImage> = picture.image();
    Some(burn::flatten(&image.ok()?))
}

fn is_same(picture: &Picture, image: &RgbaImage) -> bool {
    let near = |other: &RgbaImage| {
        let mut colors = other.as_raw().iter().zip(image.as_raw());
        colors.all(|(one, other)| one.abs_diff(*other) <= ROUNDED)
    };
    picture.size() == Some(image.dimensions()) && pixels(picture).as_ref().is_some_and(near)
}

/// A thread that broke off can't have left anything half done in these.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;
    use std::{env, fs, process};

    use image::Rgba;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW};

    use super::*;
    use crate::apart::apart;
    use crate::clipboard::Open;
    use crate::marks::{Area, Found};
    use crate::watch::{LIMITS, News, hidden_window};

    /// What the checker of these tests makes of a picture is up to the color
    /// of its first pixel.
    const FINE: u8 = 10;
    const PRIVATE: u8 = 20;
    const UNSURE: u8 = 30;
    /// Like `PRIVATE`, but it takes a moment.
    const SLOW: u8 = 40;

    /// The folder for screenshots. Each test has a program of its own.
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();

    /// A program that copies and saves screenshots, and what happens then.
    struct Test {
        window: HWND,
        watch: Watch,
        files: Files,
        news: Receiver<News>,
        keep: Arc<Mutex<Keep>>,
        asks_first: Arc<AtomicBool>,
        forgets: Arc<AtomicBool>,
    }

    impl Test {
        fn new() -> Self {
            let folder = env::temp_dir().join(format!("snipscrub-files-{}", process::id()));
            fs::create_dir_all(&folder).unwrap();
            FOLDER.set(folder).unwrap();
            let window = hidden_window().unwrap();
            Open::by(window).clear().unwrap();
            let checker = || |picture: &Picture, _: &dyn Fn()| check(picture);
            let (files, waiting) = Files::new(|| FOLDER.get().cloned());
            let (tell, news) = mpsc::channel();
            let telling = files.clone();
            let tell = move |_, news| {
                telling.look();
                tell.send(news).unwrap();
            };
            let (keep, asks_first) = (Arc::default(), Arc::new(AtomicBool::new(false)));
            let forgets = Arc::new(AtomicBool::new(true));
            let asks = {
                let asks_first = Arc::clone(&asks_first);
                move || asks_first.load(Ordering::SeqCst)
            };
            let watch = Watch::start(LIMITS, asks.clone(), checker, tell).unwrap();
            let (keeps, forgetting) = (Arc::clone(&keep), Arc::clone(&forgets));
            let rules = Rules {
                keep: Box::new(move || *lock(&keeps)),
                asks_first: Box::new(asks),
                forgets: Box::new(move || forgetting.load(Ordering::SeqCst)),
                tell: Box::new(|| {}),
                limit: Duration::from_secs(2),
            };
            waiting.start(&files, watch.clone(), checker, rules);
            // The times of files are less exact than the clock. A new one
            // mustn't look older than the program.
            thread::sleep(Duration::from_millis(50));
            Self {
                window,
                watch,
                files,
                news,
                keep,
                asks_first,
                forgets,
            }
        }

        fn copy(&self, image: &RgbaImage) {
            let picture = Picture::of(image).unwrap();
            Open::by(self.window).put(&picture).unwrap();
        }

        /// Saves pictures as files, the last first, and tells about them.
        fn save(&self, images: &[(&str, &RgbaImage)]) {
            let file = |(name, image): &(&str, &RgbaImage)| {
                image.save(at(name)).unwrap();
                let made = fs::metadata(at(name)).unwrap().created().unwrap();
                let path = at(name);
                File { made, path }
            };
            let mut files: Vec<_> = images.iter().map(file).collect();
            files.reverse();
            self.files.add(files);
        }

        /// Waits until this is so, and answers Windows meanwhile, as every
        /// program with a window does.
        #[track_caller]
        fn until(&self, what: impl Fn() -> bool) {
            let start = Instant::now();
            while !what() {
                assert!(start.elapsed() < Duration::from_secs(10), "it never is");
                let mut message = MSG::default();
                while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {}
                thread::sleep(Duration::from_millis(1));
            }
        }

        #[track_caller]
        fn next_news(&self) -> News {
            let news = Mutex::new(None);
            self.until(|| {
                *lock(&news) = self.news.try_recv().ok();
                lock(&news).is_some()
            });
            news.into_inner().unwrap().unwrap()
        }

        /// Gives it the time to do something it shouldn't.
        fn pause(&self) {
            let start = Instant::now();
            self.until(|| start.elapsed() > Duration::from_millis(300));
        }

        #[track_caller]
        fn is_quiet(&self) {
            self.pause();
            assert_eq!(self.news.try_recv().ok(), None);
        }

        fn number(&self) -> u64 {
            match self.watch.last() {
                Last::Checked(picture) => picture.number,
                _ => panic!("no picture"),
            }
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(FOLDER.get().unwrap());
        }
    }

    fn at(name: &str) -> PathBuf {
        FOLDER.get().unwrap().join(name)
    }

    /// Whether a file is there and looks like this.
    fn shows(name: &str, image: &RgbaImage) -> bool {
        image::open(at(name)).is_ok_and(|file| file.into_rgba8() == *image)
    }

    fn shot(color: u8) -> RgbaImage {
        another(color, 0)
    }

    /// One of many that look different.
    fn another(color: u8, number: u8) -> RgbaImage {
        RgbaImage::from_fn(12, 6, |x, y| {
            Rgba([color, x as u8 * 20, y as u8 * 20 + number, 255])
        })
    }

    fn found() -> [Found; 2] {
        [1, 6].map(|x| Found {
            name: "Password".into(),
            boxes: vec![Area {
                x,
                y: 1,
                width: 3,
                height: 2,
            }],
        })
    }

    /// `image` with some of the things in it painted over.
    fn without(image: &RgbaImage, hidden: &[usize]) -> RgbaImage {
        let mut image = image.clone();
        some(hidden).paint(&mut image, &found());
        image
    }

    fn some(hidden: &[usize]) -> Choice {
        Choice {
            found: hidden.to_vec(),
            own: vec![],
        }
    }

    fn check(picture: &Picture) -> Outcome {
        let image = picture.image().unwrap();
        let color = image.get_pixel(0, 0)[0];
        if color == SLOW {
            thread::sleep(Duration::from_millis(400));
        }
        match color {
            PRIVATE | SLOW => {
                let clean = Picture::of(&without(&image, &[0, 1])).unwrap();
                Outcome::Clean(clean.into(), found().into())
            }
            UNSURE => Outcome::Unsure("no idea".into()),
            _ => Outcome::Fine,
        }
    }

    #[test]
    fn the_file_of_a_copied_screenshot_follows_it() {
        apart(|| {
            let test = Test::new();
            let (shot, clean) = (shot(PRIVATE), without(&shot(PRIVATE), &[0, 1]));
            test.copy(&shot);
            assert_eq!(test.next_news(), News::Hidden(2));
            test.save(&[("a.png", &shot)]);
            test.until(|| shows("a.png", &clean) && shows("Originals/a.png", &shot));
            let original = || {
                test.files
                    .original(test.number(), (12, 6), SystemTime::now())
            };
            test.until(|| original() == Some(Original::Folder(at("Originals/a.png"))));

            // The user brings it back, and then hides one thing only.
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            test.until(|| shows("a.png", &shot) && !at("Originals/a.png").exists());
            test.until(|| original() == Some(Original::Here(at("a.png"))));
            let Last::Checked(last) = test.watch.last() else {
                panic!("no picture");
            };
            let choice = Some(some(&[1]));
            let picture = Picture::of(&without(&shot, &[1])).unwrap();
            test.watch
                .copy(picture, Checked { choice, ..last })
                .unwrap();
            assert_eq!(test.next_news(), News::Hidden(1));
            test.until(|| shows("a.png", &without(&shot, &[1])));
            assert!(shows("Originals/a.png", &shot));

            // Once something else is copied, both stay as they are.
            Open::by(test.window).clear().unwrap();
            assert_eq!(test.next_news(), News::Over);
            test.watch.bring_back();
            test.is_quiet();
            assert!(shows("a.png", &without(&shot, &[1])));
        });
    }

    #[test]
    fn a_screenshot_is_forgotten_when_its_file_is_deleted() {
        apart(|| {
            let test = Test::new();
            let is_there = || Open::by(test.window).picture().is_some();
            let known = || lock(&test.files.known).last.clone();
            // One with nothing private in it, and one with something
            for (color, news) in [(FINE, News::Fine), (PRIVATE, News::Hidden(2))] {
                for (forgets, number) in [(false, 0), (true, 50)] {
                    let shot = another(color, number);
                    test.forgets.store(forgets, Ordering::SeqCst);
                    test.copy(&shot);
                    assert_eq!(test.next_news(), news);
                    test.save(&[("a.png", &shot)]);
                    test.until(|| {
                        known().is_some_and(|(number, original)| {
                            number == test.number() && original.is_some()
                        })
                    });
                    // With another name, it's still there.
                    fs::rename(at("a.png"), at("b.png")).unwrap();
                    test.files.add(vec![]);
                    test.is_quiet();
                    assert!(is_there());
                    fs::remove_file(at("b.png")).unwrap();
                    test.files.add(vec![]);
                    if forgets {
                        assert_eq!(test.next_news(), News::Deleted);
                        assert!(matches!(test.watch.last(), Last::Other));
                    } else {
                        test.is_quiet();
                        Open::by(test.window).clear().unwrap();
                        assert_eq!(test.next_news(), News::Over);
                    }
                    assert!(!is_there());
                }
            }
        });
    }

    #[test]
    fn a_file_can_come_before_the_check_is_over() {
        apart(|| {
            let test = Test::new();
            let first = shot(SLOW);
            test.copy(&first);
            test.save(&[("a.png", &first)]);
            assert_eq!(test.next_news(), News::Hidden(2));
            test.until(|| shows("a.png", &without(&first, &[0, 1])));

            // The next one is copied before anybody knows about this one.
            let (first, second) = (another(SLOW, 5), shot(PRIVATE));
            test.copy(&first);
            test.save(&[("b.png", &first)]);
            thread::sleep(Duration::from_millis(50));
            test.copy(&second);
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Hidden(2));
            test.save(&[("c.png", &second)]);
            for (name, shot) in [("b.png", &first), ("c.png", &second)] {
                test.until(|| shows(name, &without(shot, &[0, 1])));
                assert!(shows(&format!("Originals/{name}"), shot));
            }
            test.is_quiet();
        });
    }

    #[test]
    fn a_screenshot_that_is_only_saved_is_replaced_too() {
        apart(|| {
            let test = Test::new();
            let (first, second) = (shot(PRIVATE), another(PRIVATE, 5));
            let fine = shot(FINE);
            fs::write(at("half.png"), b"\x89PNG").unwrap();
            fs::write(at("notes.txt"), b"nothing").unwrap();
            let made = SystemTime::now();
            let broken = ["half.png", "notes.txt", "none.png"].map(|name| File {
                made,
                path: at(name),
            });
            test.files.add(broken.into());
            // The user hears about the last one with something private in it.
            test.save(&[("a.png", &first), ("b.png", &second), ("c.png", &fine)]);
            assert_eq!(test.next_news(), News::Cleaned(2));
            for (name, shot) in [("a.png", &first), ("b.png", &second)] {
                test.until(|| shows(name, &without(shot, &[0, 1])));
                test.until(|| shows(&format!("Originals/{name}"), shot));
            }
            test.is_quiet();
            assert!(shows("c.png", &fine));
            assert_eq!(fs::read_dir(at("Originals")).unwrap().count(), 2);

            // Undo is about that one.
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::File));
            test.until(|| shows("b.png", &second) && !at("Originals/b.png").exists());
            assert!(shows("a.png", &without(&first, &[0, 1])));
            // The user wants a clean one after all.
            let file = test.files.put(test.number(), some(&[0]), false);
            assert_eq!(file, Ok(Some(at("b.png"))));
            assert!(shows("b.png", &without(&second, &[0])));
            assert_eq!(test.next_news(), News::Cleaned(1));

            // The original is gone, so it can't come back.
            fs::remove_file(at("Originals/b.png")).unwrap();
            let original = test.files.original(test.number(), (12, 6), made);
            assert_eq!(original, None);
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::File));
            assert_eq!(test.next_news(), News::Cleaned(1));
            test.is_quiet();
            assert!(shows("b.png", &without(&second, &[0])));
        });
    }

    #[test]
    fn a_file_stays_if_the_user_wants_that() {
        apart(|| {
            let test = Test::new();
            let shot = shot(PRIVATE);
            *lock(&test.keep) = Keep::Original;
            test.save(&[("a.png", &shot)]);
            assert_eq!(test.next_news(), News::Saved(Ok(2)));
            test.save(&[("b.png", &self::shot(UNSURE))]);
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Saved(Err("no idea".into())));
            test.copy(&shot);
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Hidden(2));
            test.save(&[("c.png", &shot)]);
            assert_eq!(test.files.put(test.number(), some(&[0]), false), Ok(None));
            test.is_quiet();
            assert!(shows("a.png", &shot) && shows("c.png", &shot));

            // The user asks for it, and changes their mind.
            *lock(&test.keep) = Keep::Both;
            test.pause();
            assert!(shows("c.png", &shot));
            *lock(&test.keep) = Keep::Original;
            // The Recycle Bin is another test's, so this one has the folder.
            let put = |choice| {
                *lock(&test.keep) = Keep::Both;
                let put = test.files.put(test.number(), choice, true);
                *lock(&test.keep) = Keep::Original;
                put
            };
            assert_eq!(put(some(&[0, 1])), Ok(Some(at("c.png"))));
            assert!(shows("c.png", &without(&shot, &[0, 1])));
            assert!(put(some(&[])).is_err());
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            test.until(|| shows("c.png", &shot));
        });
    }

    #[test]
    fn a_file_waits_for_the_user_if_they_want_to_be_asked() {
        apart(|| {
            let test = Test::new();
            let shot = shot(PRIVATE);
            test.asks_first.store(true, Ordering::SeqCst);
            test.copy(&shot);
            assert_eq!(test.next_news(), News::Found(2));
            test.save(&[("a.png", &shot)]);
            test.is_quiet();
            assert!(shows("a.png", &shot));
            let Last::Checked(last) = test.watch.last() else {
                panic!("no picture");
            };
            let clean = without(&shot, &[0]);
            let choice = Some(some(&[0]));
            let picture = Picture::of(&clean).unwrap();
            test.watch
                .copy(picture, Checked { choice, ..last })
                .unwrap();
            assert_eq!(test.next_news(), News::Hidden(1));
            test.until(|| shows("a.png", &clean));

            let other = RgbaImage::from_pixel(9, 9, Rgba([PRIVATE, 0, 0, 255]));
            test.save(&[("b.png", &other)]);
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Saved(Ok(2)));
            test.is_quiet();
            assert!(shows("b.png", &other));
        });
    }

    #[test]
    fn the_user_hears_about_a_file_that_stays() {
        apart(|| {
            let test = Test::new();
            let shot = shot(PRIVATE);
            shot.save(at("a.png")).unwrap();
            // Another program has it open, and doesn't let go.
            let reading = {
                use std::os::windows::fs::OpenOptionsExt;
                let mut options = fs::File::options();
                options.read(true).share_mode(1).open(at("a.png")).unwrap()
            };
            test.copy(&shot);
            assert_eq!(test.next_news(), News::Hidden(2));
            let made = SystemTime::now();
            let path = at("a.png");
            test.files.add(vec![File { made, path }]);
            let why = "another program has it open";
            assert_eq!(test.next_news(), News::Stays(why.into()));
            test.is_quiet();
            assert!(shows("a.png", &shot));
            assert_eq!(fs::read_dir(at("")).unwrap().count(), 2);
            drop(reading);
            let file = test.files.put(test.number(), some(&[0, 1]), true);
            assert_eq!(file, Ok(Some(at("a.png"))));
        });
    }
}
