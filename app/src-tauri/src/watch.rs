//! Watches the clipboard: a picture somebody copies is checked, and swapped
//! for a clean one if there's something private in it (docs/decisions/0021).
//!
//! Two threads do that. The first has a hidden window, which Windows tells
//! about every change, and only this thread uses the clipboard. The second
//! checks the pictures. That can take seconds, and the first has to answer
//! meanwhile: a program that copies something waits for the window that owns
//! what's there.

use std::panic::{self, AssertUnwindSafe};
use std::process;
use std::result;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvError, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use snipscrub_core::speed::FullSpeed;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, GetMessageW, HWND_MESSAGE, KillTimer, MSG, PM_NOREMOVE,
    PeekMessageW, PostMessageW, RegisterClassW, SetTimer, WM_APP, WM_CLIPBOARDUPDATE, WM_TIMER,
    WNDCLASSW,
};
use windows::core::{Result, w};

use crate::clipboard::{Open, Picture, is_from};
use crate::elsewhere;
use crate::marks::{Choice, Found};
use crate::promise::{self, Promise};

/// How long the checker is kept after a picture, for the next one. It holds
/// a lot of memory.
const KEEP: Duration = Duration::from_secs(120);

/// How long things may take.
#[derive(Clone, Copy)]
pub struct Limits {
    /// The longest check so far took 11 seconds, for a 4K screen full of
    /// private things. Nobody would know of one that never ends, and no other
    /// picture would be checked anymore.
    pub check: Duration,
    /// How long somebody who pastes waits for the end of a check. After five
    /// seconds, Windows says that their program doesn't respond.
    pub paste: Duration,
}

pub const LIMITS: Limits = Limits {
    check: Duration::from_secs(60),
    paste: Duration::from_secs(4),
};

/// Tells the hidden window that there are orders.
const ORDERS: u32 = WM_APP;

/// The timer that goes off when a check takes too long.
const TOO_LONG: usize = 1;

/// The timer for another look at what couldn't be read the first time, and how
/// many milliseconds later that is.
const LOOK_AGAIN: usize = 2;
const LATER: u32 = 1000;

/// What a check says about a picture.
pub enum Outcome {
    /// There's something private in it, says a first look. More is to come,
    /// and this gives it to whoever pastes until then.
    Private(Arc<Promise>),
    /// There's nothing private in it.
    Fine,
    /// This one shows nothing private, with these things hidden.
    Clean(Arc<Picture>, Vec<Found>),
    /// Nobody knows, and why.
    Unsure(String),
}

/// What happened to the user's last picture.
#[derive(Debug, PartialEq)]
pub enum News {
    /// A clean one took its place, with this many things hidden.
    Hidden(usize),
    /// It stays, as there's nothing private in it.
    Fine,
    /// It couldn't be checked, so it was taken off the clipboard, and why.
    TakenOff(String),
    /// It stays until the user says what to hide: this many private things are
    /// in it.
    Found(usize),
    /// The same, but it couldn't be checked, and why.
    Unsure(String),
    /// It was only saved, not copied, and this many private things are in it,
    /// or it couldn't be checked, and why.
    Saved(result::Result<usize, String>),
    /// It was only saved, and its file is a clean one now, with this many
    /// things hidden.
    Cleaned(usize),
    /// A clean one is on the clipboard, but the file still shows everything,
    /// and why.
    Stays(String),
    /// The user chose the original, and where that is now.
    Back(Place),
    /// Something else was copied, and nothing is known about that yet.
    Over,
    /// The user has deleted it, so it's forgotten.
    Deleted,
}

impl News {
    /// Where the original is now.
    pub fn place(&self) -> Place {
        match self {
            Self::Fine | Self::Found(_) | Self::Unsure(_) => Place::Clipboard,
            Self::Hidden(_) | Self::TakenOff(_) | Self::Stays(_) | Self::Over => Place::Memory,
            Self::Saved(_) => Place::File,
            Self::Cleaned(_) => Place::Away,
            Self::Deleted => Place::Nowhere,
            Self::Back(place) => *place,
        }
    }
}

/// Where the original of a picture is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Clipboard,
    /// It's off the clipboard, and only this program still has it.
    Memory,
    /// It was only saved, and never copied.
    File,
    /// The same, but a clean one has the file's place now.
    Away,
    /// It's forgotten, as the user has deleted its file.
    Nowhere,
}

/// What's known about the user's last picture.
pub enum Last {
    /// What was copied last is no picture, or there's more to it, such as the
    /// cells it shows.
    Other,
    /// It's still being checked, so there will be news. That's its number, and
    /// the picture itself.
    Unchecked(u64, Arc<Picture>),
    Checked(Checked),
}

/// What's private in a picture, or why nobody knows.
pub type Verdict = result::Result<Arc<[Found]>, String>;

/// A picture that was checked.
#[derive(Clone)]
pub struct Checked {
    /// Which one it is, counted from when the program started.
    pub number: u64,
    /// When it was copied, or saved.
    pub time: SystemTime,
    pub original: Arc<Picture>,
    pub place: Place,
    /// Whether the original was ever on the clipboard.
    pub was_copied: bool,
    pub found: Verdict,
    /// What the user chose to hide, if they did.
    pub choice: Option<Choice>,
    /// Why its file still shows everything, though it shouldn't.
    pub stays: Option<String>,
}

/// The watch, which goes on until the program ends.
#[derive(Clone)]
pub struct Watch {
    /// The hidden window, as a number: a window's handle stays on its thread.
    window: isize,
    orders: Sender<Order>,
}

/// What the thread of the hidden window is asked to do.
enum Order {
    /// A picture was checked, and that's its number.
    Settle(u64, Outcome),
    BringBack,
    Last(Sender<Last>),
    CopyNew(Picture, Sender<Result<()>>),
    Copy(Picture, Checked, Sender<Result<()>>),
    Counts((u32, u32), SystemTime, Sender<bool>),
    Saved(Arc<Picture>, SystemTime, Verdict, bool, Sender<Option<u64>>),
    Replaced(u64, Choice),
    Stays(u64, String),
    Discard(u64),
}

impl Watch {
    /// Starts it. `checker` makes what checks a picture, which calls what it's
    /// given with that if a first look finds something private. A check that
    /// takes longer than `limits` allow is given up. While `asks_first` says
    /// so, no picture is swapped before the user has seen it. `tell` gets the
    /// news and the picture's number. The last two mustn't keep the thread
    /// waiting.
    pub fn start<C>(
        limits: Limits,
        asks_first: impl Fn() -> bool + Send + 'static,
        checker: impl Fn() -> C + Clone + Send + 'static,
        tell: impl Fn(u64, News) + Send + 'static,
    ) -> Result<Self>
    where
        C: FnMut(&Picture, &dyn Fn()) -> Outcome,
    {
        let (ready, window) = mpsc::channel();
        let (orders, to_do) = mpsc::channel();
        let outcomes = orders.clone();
        thread::spawn(move || match hidden_window() {
            Ok(window) => {
                let _ = ready.send(Ok(window.0 as isize));
                let watch = Self {
                    window: window.0 as isize,
                    orders: outcomes,
                };
                let new_checks = move || {
                    let (to_check, pictures) = mpsc::channel();
                    let (watch, checker) = (watch.clone(), checker.clone());
                    thread::spawn(move || {
                        check_all(&pictures, checker, limits.paste, |number, outcome| {
                            watch.order(Order::Settle(number, outcome));
                        });
                    });
                    to_check
                };
                let mut swapper = Swapper {
                    window,
                    to_check: new_checks(),
                    new_checks: Box::new(new_checks),
                    limit: limits.check,
                    asks_first: Box::new(asks_first),
                    tell: Box::new(tell),
                    is_over: true,
                    count: 0,
                    time: SystemTime::now(),
                    through: 0,
                    copied: None,
                    recent: Vec::new(),
                };
                // What was copied before the program started counts too.
                swapper.look();
                swapper.work(&to_do);
            }
            Err(error) => {
                let _ = ready.send(Err(error));
            }
        });
        let window = window.recv().expect("the thread sends one or the other")?;
        Ok(Self { window, orders })
    }

    /// Puts the original back on the clipboard, if a clean picture took its
    /// place, or none.
    pub fn bring_back(&self) {
        self.order(Order::BringBack);
    }

    pub fn last(&self) -> Last {
        self.ask(Order::Last)
    }

    /// Copies `picture` as the user would in another program: it's checked, and
    /// swapped for a clean one.
    pub fn copy_new(&self, picture: Picture) -> Result<()> {
        self.ask(|answer| Order::CopyNew(picture, answer))
    }

    /// Puts `clean` on the clipboard: what the user's choice, which goes with
    /// `checked`, makes of that picture.
    pub fn copy(&self, clean: Picture, checked: Checked) -> Result<()> {
        self.ask(|answer| Order::Copy(clean, checked, answer))
    }

    /// Whether a screenshot of this size counts that was saved at `time`. It
    /// doesn't if it was copied too, or if another one was copied since.
    pub fn counts(&self, size: (u32, u32), time: SystemTime) -> bool {
        self.ask(|answer| Order::Counts(size, time, answer))
    }

    /// Tells it what's private in a screenshot that was saved at `time`, and
    /// whether a clean one has the file's place by now. If it counts, it's the
    /// last picture from then on, with the number this returns.
    pub fn saved(
        &self,
        picture: Arc<Picture>,
        time: SystemTime,
        found: Verdict,
        is_clean: bool,
    ) -> Option<u64> {
        self.ask(|answer| Order::Saved(picture, time, found, is_clean, answer))
    }

    /// Tells it that the file of a picture shows what `choice` makes of it.
    pub fn replaced(&self, number: u64, choice: Choice) {
        self.order(Order::Replaced(number, choice));
    }

    /// Tells it why the file of a picture still shows everything.
    pub fn stays(&self, number: u64, why: String) {
        self.order(Order::Stays(number, why));
    }

    /// Takes a picture off the clipboard, if it's still there, and forgets it.
    pub fn discard(&self, number: u64) {
        self.order(Order::Discard(number));
    }

    fn ask<T>(&self, order: impl FnOnce(Sender<T>) -> Order) -> T {
        let (answer, wait) = mpsc::channel();
        self.order(order(answer));
        wait.recv().expect("the watch ends with the program")
    }

    fn order(&self, order: Order) {
        let _ = self.orders.send(order);
        let window = HWND(self.window as *mut _);
        let _ = unsafe { PostMessageW(Some(window), ORDERS, WPARAM(0), LPARAM(0)) };
    }
}

/// A window nobody sees. It hears about every change of the clipboard, and is
/// asked for what it has promised.
pub fn hidden_window() -> Result<HWND> {
    let class = WNDCLASSW {
        lpfnWndProc: Some(promise::answer),
        lpszClassName: w!("SnipScrub clipboard"),
        ..Default::default()
    };
    unsafe {
        // If this fails, it's there already, or the next call says why not.
        RegisterClassW(&class);
        let window = CreateWindowExW(
            Default::default(),
            class.lpszClassName,
            class.lpszClassName,
            Default::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )?;
        AddClipboardFormatListener(window)?;
        Ok(window)
    }
}

/// A picture somebody copied, or only saved.
struct Copied {
    number: u64,
    time: SystemTime,
    original: Arc<Picture>,
    place: Place,
    was_copied: bool,
    /// The one that took its place, unless the user has made that.
    clean: Option<Arc<Picture>>,
    /// What the check says, once it's through.
    found: Option<Verdict>,
    /// What the user chose to hide, if they did.
    choice: Option<Choice>,
    /// Why its file still shows everything, though it shouldn't.
    stays: Option<String>,
}

/// Does all that has to do with the clipboard, on the thread of the hidden
/// window.
struct Swapper {
    window: HWND,
    to_check: Sender<(u64, Arc<Picture>)>,
    /// Starts another thread that checks, and returns the way to it.
    new_checks: Box<dyn Fn() -> Sender<(u64, Arc<Picture>)>>,
    limit: Duration,
    asks_first: Box<dyn Fn() -> bool>,
    tell: Box<dyn Fn(u64, News)>,
    /// Whether the last news was that something is over.
    is_over: bool,
    /// How many pictures there were so far, and when the last one was copied.
    count: u64,
    time: SystemTime,
    /// The last of them that needs no checking anymore.
    through: u64,
    /// The last one, until something else is copied. It's only kept in memory,
    /// and not at all if there's nothing private in it.
    copied: Option<Copied>,
    /// When pictures were copied lately, and how big they were.
    recent: Vec<(SystemTime, (u32, u32))>,
}

/// Nothing should ever end the watch but the end of the program. If something
/// does, the program ends too: its icon says that somebody watches.
impl Drop for Swapper {
    fn drop(&mut self) {
        process::abort();
    }
}

impl Swapper {
    fn work(&mut self, orders: &Receiver<Order>) {
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
            match message.message {
                WM_CLIPBOARDUPDATE => self.look(),
                ORDERS => orders.try_iter().for_each(|order| self.obey(order)),
                WM_TIMER if message.wParam.0 == LOOK_AGAIN => self.look(),
                WM_TIMER => self.give_up(),
                _ => {
                    unsafe { DispatchMessageW(&message) };
                }
            }
        }
    }

    fn obey(&mut self, order: Order) {
        // Whoever asked may have gone by now.
        match order {
            Order::Settle(number, outcome) => {
                if !matches!(outcome, Outcome::Private(_)) {
                    self.get_through(number);
                }
                self.settle(number, outcome);
            }
            Order::BringBack => self.bring_back(),
            Order::Last(answer) => {
                let _ = answer.send(self.last());
            }
            Order::CopyNew(picture, answer) => {
                let _ = answer.send(self.copy_new(picture));
            }
            Order::Copy(clean, checked, answer) => {
                let _ = answer.send(self.copy(&clean, checked));
            }
            Order::Counts(size, time, answer) => {
                let _ = answer.send(self.counts(size, time));
            }
            Order::Saved(picture, time, found, is_clean, answer) => {
                let _ = answer.send(self.add_saved(picture, time, found, is_clean));
            }
            Order::Replaced(number, choice) => self.file_is_replaced(number, choice),
            Order::Stays(number, why) => self.file_stays(number, why),
            Order::Discard(number) => self.discard(number),
        }
    }

    /// The clipboard changed: has a look whether there's a picture on it.
    fn look(&mut self) {
        let _ = unsafe { KillTimer(Some(self.window), LOOK_AGAIN) };
        if is_from(self.window) {
            return;
        }
        let open = Open::by(self.window);
        if open.is_stuck {
            unsafe { SetTimer(Some(self.window), LOOK_AGAIN, LATER, None) };
        }
        let Some(picture) = open.picture() else {
            drop(open);
            self.forget();
            return;
        };
        self.take(open, picture);
    }

    /// Puts a picture there as another program would.
    fn copy_new(&mut self, picture: Picture) -> Result<()> {
        let open = Open::by(self.window);
        open.put(&picture)?;
        self.take(open, picture);
        Ok(())
    }

    /// Takes the picture on the clipboard, which somebody has just copied, to be
    /// checked.
    fn take(&mut self, open: Open, picture: Picture) {
        let now = SystemTime::now();
        self.time = now;
        // Most screenshots are saved too, a moment before or after.
        self.recent
            .retain(|(time, _)| elsewhere::belong(*time, now));
        self.recent.extend(picture.size().map(|size| (now, size)));
        if self.comes_again(open, &picture) {
            return;
        }
        self.forget();
        if self.through == self.count {
            self.start_clock();
        }
        self.count += 1;
        let original = Arc::new(picture);
        self.copied = Some(Copied {
            number: self.count,
            time: self.time,
            original: Arc::clone(&original),
            place: Place::Clipboard,
            was_copied: true,
            clean: None,
            found: None,
            choice: None,
            stays: None,
        });
        if self.to_check.send((self.count, original)).is_err() {
            self.settle(self.count, Outcome::Unsure("nothing checks it".into()));
        }
    }

    /// Some programs copy the same picture twice. Does what's left to do then,
    /// unless it has to be checked like a new one.
    fn comes_again(&mut self, open: Open, picture: &Picture) -> bool {
        let is_same = |copied: &&Copied| *copied.original == *picture;
        let Some(copied) = self.copied.as_ref().filter(is_same) else {
            return false;
        };
        match (copied.place, &copied.found, &copied.clean) {
            // The check goes on, and in the second case, a first look has
            // found something already.
            (Place::Clipboard, None, _) => true,
            (Place::Memory, None, _) => open.clear().is_ok(),
            (Place::Memory, Some(Ok(found)), Some(clean)) if open.put(clean).is_ok() => {
                let (number, news) = (copied.number, News::Hidden(found.len()));
                drop(open);
                self.say(number, news);
                true
            }
            _ => false,
        }
    }

    /// From now on, a check may take as long as the limit says.
    fn start_clock(&self) {
        let limit = self.limit.as_millis() as u32;
        unsafe { SetTimer(Some(self.window), TOO_LONG, limit, None) };
    }

    /// The check of a picture is over. If others were copied meanwhile, the
    /// next one begins.
    fn get_through(&mut self, number: u64) {
        self.through = self.through.max(number);
        if self.through < self.count {
            self.start_clock();
        } else {
            let _ = unsafe { KillTimer(Some(self.window), TOO_LONG) };
        }
    }

    /// A check takes too long, whatever was copied since. A thread can't be
    /// stopped from outside, so that one is left alone, and another checks
    /// from now on.
    fn give_up(&mut self) {
        if self.through < self.count {
            self.to_check = (self.new_checks)();
            self.get_through(self.count);
            self.settle(self.count, Outcome::Unsure("it took too long".into()));
        }
    }

    /// Does what the check of a picture calls for.
    fn settle(&mut self, number: u64, outcome: Outcome) {
        // The answer may be about one that was copied before, or come after
        // the check was given up.
        let waits = |copied: &mut Copied| copied.number == number && copied.found.is_none();
        let Some(mut copied) = self.copied.take_if(waits) else {
            return;
        };
        let open = Open::by(self.window);
        if self.is_late(&open) {
            return;
        }
        // What's off the clipboard already can't wait for the user.
        let stays = copied.place == Place::Clipboard && (self.asks_first)();
        let (news, found) = match outcome {
            Outcome::Private(promise) => {
                if !stays {
                    let _ = promise.make(&open, &copied.original);
                }
                (None, None)
            }
            Outcome::Fine => {
                if copied.place == Place::Memory {
                    let _ = open.put(&copied.original);
                }
                drop(open);
                self.say(number, News::Fine);
                return;
            }
            Outcome::Clean(_, found) if stays => {
                (Some(News::Found(found.len())), Some(Ok(found.into())))
            }
            Outcome::Clean(picture, found) => {
                let news = match open.put(&picture) {
                    Ok(()) => News::Hidden(found.len()),
                    Err(error) => News::TakenOff(error.message()),
                };
                copied.clean = Some(picture);
                (Some(news), Some(Ok(found.into())))
            }
            Outcome::Unsure(why) if stays => (Some(News::Unsure(why.clone())), Some(Err(why))),
            Outcome::Unsure(why) => (Some(News::TakenOff(why.clone())), Some(Err(why))),
        };
        if matches!(news, Some(News::TakenOff(_))) {
            let _ = open.clear();
        }
        drop(open);
        if !stays {
            copied.place = Place::Memory;
        }
        copied.found = found;
        self.copied = Some(copied);
        if let Some(news) = news {
            self.say(number, news);
        }
    }

    /// Puts the original back, once it's checked. If only its file was taken
    /// away, there's nothing to do on the clipboard.
    fn bring_back(&mut self) {
        if let Some(copied) = &mut self.copied
            && copied.place == Place::Away
        {
            copied.place = Place::File;
            let number = copied.number;
            return self.say(number, News::Back(Place::File));
        }
        let was_taken = |copied: &Copied| copied.place == Place::Memory && copied.found.is_some();
        if !self.copied.as_ref().is_some_and(was_taken) {
            return;
        }
        let open = Open::by(self.window);
        if self.is_late(&open) {
            return;
        }
        if let Some(copied) = &mut self.copied
            && open.put(&copied.original).is_ok()
        {
            copied.place = Place::Clipboard;
            copied.was_copied = true;
            let number = copied.number;
            drop(open);
            self.say(number, News::Back(Place::Clipboard));
        }
    }

    fn last(&mut self) -> Last {
        if self.is_late(&Open::by(self.window)) {
            self.look();
        }
        if let Some(copied) = &self.copied {
            let Some(found) = copied.found.clone() else {
                return Last::Unchecked(copied.number, Arc::clone(&copied.original));
            };
            return Last::Checked(Checked {
                number: copied.number,
                time: copied.time,
                original: Arc::clone(&copied.original),
                place: copied.place,
                was_copied: copied.was_copied,
                found,
                choice: copied.choice.clone(),
                stays: copied.stays.clone(),
            });
        }
        // One with nothing private in it isn't kept, as it's still there.
        match Open::by(self.window).picture() {
            Some(picture) => Last::Checked(Checked {
                number: self.count,
                time: self.time,
                original: Arc::new(picture),
                place: Place::Clipboard,
                was_copied: true,
                found: Ok([].into()),
                choice: None,
                stays: None,
            }),
            None => Last::Other,
        }
    }

    /// Puts there what the user's choice made of a picture.
    fn copy(&mut self, clean: &Picture, checked: Checked) -> Result<()> {
        Open::by(self.window).put(clean)?;
        let hidden = checked.choice.as_ref().map_or(0, Choice::hides);
        let news = match hidden {
            0 => News::Back(Place::Clipboard),
            _ => News::Hidden(hidden),
        };
        self.copied = Some(Copied {
            number: checked.number,
            time: checked.time,
            original: checked.original,
            place: news.place(),
            was_copied: checked.was_copied || hidden == 0,
            clean: None,
            found: Some(checked.found),
            choice: checked.choice,
            stays: None,
        });
        self.say(checked.number, news);
        Ok(())
    }

    fn counts(&self, size: (u32, u32), time: SystemTime) -> bool {
        let same = |(copied, it): &_| *it == size && elsewhere::belong(*copied, time);
        // While one is being checked, somebody may be about to paste it.
        self.through == self.count && self.time < time && !self.recent.iter().any(same)
    }

    /// A screenshot that was only saved is the last picture now, if it counts.
    fn add_saved(
        &mut self,
        picture: Arc<Picture>,
        time: SystemTime,
        found: Verdict,
        is_clean: bool,
    ) -> Option<u64> {
        if !picture.size().is_some_and(|size| self.counts(size, time)) {
            return None;
        }
        self.forget();
        self.count += 1;
        self.through = self.count;
        let news = match &found {
            Ok(found) if is_clean => News::Cleaned(found.len()),
            Ok(found) => News::Saved(Ok(found.len())),
            Err(why) => News::Saved(Err(why.clone())),
        };
        self.copied = Some(Copied {
            number: self.count,
            time,
            original: picture,
            place: news.place(),
            was_copied: false,
            clean: None,
            found: Some(found),
            choice: None,
            stays: None,
        });
        self.say(self.count, news);
        Some(self.count)
    }

    /// The user chose what's hidden in the file of a picture. If it was only
    /// saved, nothing shows the original anymore.
    fn file_is_replaced(&mut self, number: u64, choice: Choice) {
        if let Some(copied) = self.copied.as_mut().filter(|it| it.number == number) {
            copied.stays = None;
            if copied.place == Place::File {
                let news = News::Cleaned(choice.hides());
                copied.place = news.place();
                copied.choice = Some(choice);
                self.say(number, news);
            }
        }
    }

    /// The file of a picture couldn't be replaced.
    fn file_stays(&mut self, number: u64, why: String) {
        let is_hidden =
            |copied: &&mut Copied| copied.number == number && copied.place == Place::Memory;
        if let Some(copied) = self.copied.as_mut().filter(is_hidden) {
            copied.stays = Some(why.clone());
            self.say(number, News::Stays(why));
        }
    }

    /// The user doesn't want a picture anymore, in any form.
    fn discard(&mut self, number: u64) {
        let open = Open::by(self.window);
        if self.is_late(&open) {
            return;
        }
        let is_there = match &self.copied {
            Some(copied) if copied.number == number => {
                matches!(copied.place, Place::Clipboard | Place::Memory)
            }
            // One with nothing private in it isn't kept.
            None if self.count == number => open.picture().is_some(),
            _ => return,
        };
        if is_there {
            let _ = open.clear();
        }
        drop(open);
        self.copied = None;
        self.say(number, News::Deleted);
    }

    /// Something else was copied, so what's known about the last picture
    /// doesn't help anymore.
    fn forget(&mut self) {
        let copied = self.copied.take();
        let number = copied.map_or(self.count, |copied| copied.number);
        if !self.is_over {
            self.say(number, News::Over);
        }
    }

    fn say(&mut self, number: u64, news: News) {
        self.is_over = matches!(news, News::Over | News::Deleted);
        (self.tell)(number, news);
    }

    /// Whether another program has put something new on the clipboard, and
    /// `look` is still to come. That's sure as long as it's open: a change
    /// leaves its message here before anybody can open it again.
    fn is_late(&self, _: &Open) -> bool {
        let (mut message, update) = (MSG::default(), WM_CLIPBOARDUPDATE);
        let waits =
            unsafe { PeekMessageW(&mut message, Some(self.window), update, update, PM_NOREMOVE) };
        waits.as_bool() && !is_from(self.window)
    }
}

/// Checks pictures as they come in, until no more can. Whoever pastes one
/// meanwhile waits for `patience` at most.
fn check_all<C>(
    pictures: &Receiver<(u64, Arc<Picture>)>,
    checker: impl Fn() -> C,
    patience: Duration,
    done: impl Fn(u64, Outcome),
) where
    C: FnMut(&Picture, &dyn Fn()) -> Outcome,
{
    let mut check = None;
    loop {
        let next = match check {
            Some(_) => pictures.recv_timeout(KEEP),
            None => pictures
                .recv()
                .map_err(|RecvError| RecvTimeoutError::Disconnected),
        };
        let next = match next {
            Ok(next) => next,
            Err(RecvTimeoutError::Timeout) => {
                check = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // If more were copied meanwhile, only the last is still there.
        let (number, picture) = pictures.try_iter().last().unwrap_or(next);
        // Somebody may paste it any moment.
        let _speed = FullSpeed::ask();
        let promise = Arc::new(Promise::new(patience));
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
            let private = || done(number, Outcome::Private(Arc::clone(&promise)));
            check.get_or_insert_with(&checker)(&picture, &private)
        }));
        let outcome = outcome.unwrap_or_else(|_| Outcome::Unsure("the check broke off".into()));
        if matches!(outcome, Outcome::Unsure(_)) {
            // What's wrong with it may stay wrong.
            check = None;
        }
        // Somebody may be waiting to paste it, and the watch with them, so this
        // can't be left to the watch.
        promise.keep(match &outcome {
            Outcome::Clean(clean, _) => Some(Arc::clone(clean)),
            Outcome::Fine => Some(picture),
            _ => None,
        });
        done(number, outcome);
    }
}

#[cfg(test)]
mod tests {
    use std::mem::ManuallyDrop;
    use std::ptr;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread::JoinHandle;
    use std::time::Instant;

    use image::{Rgba, RgbaImage};
    use windows::Win32::Graphics::Gdi::CreateBitmap;
    use windows::Win32::System::Com::{
        DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
    };
    use windows::Win32::System::DataExchange::{
        CountClipboardFormats, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
        SetClipboardData,
    };
    use windows::Win32::System::Ole::{OleFlushClipboard, OleInitialize, OleSetClipboard};
    use windows::Win32::UI::Shell::SHCreateDataObject;
    use windows::Win32::UI::WindowsAndMessaging::PM_REMOVE;

    use super::*;
    use crate::apart::apart;
    use crate::clipboard::{memory, not_for_history, office_shapes};
    use crate::marks::Area;

    const CF_BITMAP: u32 = 2;
    const CF_UNICODETEXT: u32 = 13;

    /// What the checker of these tests makes of a picture is up to the color
    /// of its first pixel.
    const FINE: u8 = 10;
    const PRIVATE: u8 = 20;
    const UNSURE: u8 = 30;
    const BREAKS: u8 = 40;
    /// Like `PRIVATE`, but only once the test says go.
    const SLOW: u8 = 50;
    /// The same, and a first look has found something already.
    const EARLY: u8 = 60;
    /// The same, but in the end it's nothing.
    const FALSE_ALARM: u8 = 70;
    /// The same, but in the end nobody knows.
    const LOST: u8 = 80;

    /// A watch, and another program that copies things. Both have a clipboard
    /// that's theirs alone.
    struct Test {
        window: HWND,
        watch: Watch,
        /// Whether the user wants to be asked first.
        asks_first: Arc<AtomicBool>,
        news: Receiver<(u64, News)>,
        /// How many checks have begun.
        checks: Arc<AtomicUsize>,
        go: Sender<()>,
    }

    impl Test {
        fn new() -> Self {
            Self::with(&Picture::raw(Vec::new()))
        }

        /// One that finds this on the clipboard when it starts.
        fn with(there: &Picture) -> Self {
            Self::start(there, LIMITS)
        }

        fn start(there: &Picture, limits: Limits) -> Self {
            // Any window will do for the other program.
            let window = hidden_window().expect("a window");
            Open::by(window).put(there).expect("a copy");
            let (tell, news) = mpsc::channel();
            let (go, wait) = mpsc::channel();
            let checks = Arc::new(AtomicUsize::new(0));
            let (count, wait) = (Arc::clone(&checks), Arc::new(Mutex::new(wait)));
            let checker = move || {
                let (count, wait) = (Arc::clone(&count), Arc::clone(&wait));
                move |picture: &Picture, private: &dyn Fn()| {
                    count.fetch_add(1, Ordering::SeqCst);
                    let first = picture.image().expect("pixels").get_pixel(0, 0)[0];
                    if [EARLY, FALSE_ALARM, LOST].contains(&first) {
                        private();
                    }
                    if first >= SLOW {
                        wait.lock().expect("a turn").recv().expect("go");
                    }
                    match first {
                        FINE | FALSE_ALARM => Outcome::Fine,
                        UNSURE | LOST => Outcome::Unsure("no idea".into()),
                        BREAKS => panic!("this is meant to happen"),
                        _ => Outcome::Clean(picture_of(first + 1).into(), vec![found(); 3]),
                    }
                }
            };
            let tell = move |number, news| tell.send((number, news)).expect("somebody listens");
            let asks_first = Arc::new(AtomicBool::new(false));
            let asks = Arc::clone(&asks_first);
            let asks = move || asks.load(Ordering::SeqCst);
            let watch = Watch::start(limits, asks, checker, tell).expect("a watch");
            Self {
                window,
                watch,
                asks_first,
                news,
                checks,
                go,
            }
        }

        fn copy(&self, picture: &Picture) {
            Open::by(self.window).put(picture).expect("a copy");
        }

        fn copy_text(&self) {
            self.copy(&text());
        }

        fn on_clipboard(&self) -> Option<Picture> {
            Open::by(self.window).picture()
        }

        /// Waits until the watch has taken off what this program copied.
        fn is_taken_off(&self) {
            let watch = HWND(self.watch.window as *mut _);
            self.wait(|| is_from(watch).then_some(()));
        }

        /// What a third program gets that has begun to paste.
        fn pasted(&self, paste: JoinHandle<Option<Picture>>) -> Option<Picture> {
            self.wait(|| paste.is_finished().then_some(()));
            paste.join().expect("a paste")
        }

        /// Waits until `get` has something, and answers Windows meanwhile, as
        /// every program with a window does.
        fn wait<T>(&self, mut get: impl FnMut() -> Option<T>) -> T {
            let start = Instant::now();
            loop {
                if let Some(value) = get() {
                    return value;
                }
                assert!(start.elapsed() < Duration::from_secs(10), "nothing came");
                let mut message = MSG::default();
                while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {}
                thread::sleep(Duration::from_millis(1));
            }
        }

        fn next_news(&self) -> News {
            self.wait(|| self.news.try_recv().ok()).1
        }

        fn last(&self) -> Checked {
            match self.watch.last() {
                Last::Checked(checked) => checked,
                Last::Unchecked(..) => panic!("not checked yet"),
                Last::Other => panic!("no picture"),
            }
        }

        /// Gives the watch the time to look at a copy, or to do something it
        /// shouldn't.
        fn pause(&self) {
            let start = Instant::now();
            self.wait(|| (start.elapsed() > Duration::from_millis(200)).then_some(()));
        }

        /// Waits until check number `count` has begun.
        fn begins(&self, count: usize) {
            self.wait(|| (self.checks.load(Ordering::SeqCst) >= count).then_some(()));
        }

        /// Makes sure that check number `count` is the last, and that there's
        /// no more news.
        fn ends_with(&self, count: usize) {
            self.begins(count);
            self.pause();
            assert_eq!(self.checks.load(Ordering::SeqCst), count);
            assert_eq!(self.news.try_recv().ok(), None);
        }
    }

    /// Copies like most programs do: says what there is, which others can ask
    /// for from then on, and puts all of it there a moment later.
    fn copy_in_two_steps(picture: &Picture, pause: Duration) -> Result<()> {
        unsafe {
            OleInitialize(None)?;
            let data: IDataObject = SHCreateDataObject(None, None, None)?;
            for (format, part) in picture.parts() {
                let format = FORMATETC {
                    cfFormat: *format as u16,
                    ptd: ptr::null_mut(),
                    dwAspect: DVASPECT_CONTENT.0,
                    lindex: -1,
                    tymed: TYMED_HGLOBAL.0 as u32,
                };
                let part = STGMEDIUM {
                    tymed: TYMED_HGLOBAL.0 as u32,
                    u: STGMEDIUM_0 {
                        hGlobal: memory(part)?,
                    },
                    pUnkForRelease: ManuallyDrop::new(None),
                };
                data.SetData(&format, &part, true)?;
            }
            OleSetClipboard(&data)?;
            thread::sleep(pause);
            OleFlushClipboard()
        }
    }

    /// Pastes in a third program. That may have to wait.
    fn paste() -> JoinHandle<Option<Picture>> {
        thread::spawn(|| Open::by(hidden_window().expect("a window")).picture())
    }

    fn text() -> Picture {
        Picture::raw(vec![(CF_UNICODETEXT, b"h\0i\0\0\0".to_vec())])
    }

    fn found() -> Found {
        let boxes = vec![Area {
            x: 1,
            y: 1,
            width: 2,
            height: 2,
        }];
        Found {
            name: "Password".into(),
            boxes,
        }
    }

    fn picture_of(color: u8) -> Picture {
        let color = Rgba([color, 0, 0, 255]);
        Picture::of(&RgbaImage::from_pixel(5, 4, color)).expect("a picture")
    }

    #[test]
    fn a_clean_picture_takes_the_place_of_a_private_one() {
        apart(|| {
            let test = Test::new();
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Hidden(3));
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE + 1)));
            test.ends_with(1);
        });
    }

    #[test]
    fn a_picture_this_program_copies_as_a_new_one_is_checked_too() {
        apart(|| {
            let test = Test::new();
            let copied = test.watch.copy_new(picture_of(PRIVATE));
            copied.expect("a copy");
            assert_eq!(test.next_news(), News::Hidden(3));
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE + 1)));
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE)));
            test.ends_with(1);
        });
    }

    #[test]
    fn what_is_there_at_the_start_is_checked_too() {
        apart(|| {
            let test = Test::with(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Hidden(3));
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE + 1)));
            test.ends_with(1);
        });
    }

    #[test]
    fn everything_else_stays_as_it_is() {
        apart(|| {
            let test = Test::new();
            test.copy(&picture_of(FINE));
            let copy = unsafe { GetClipboardSequenceNumber() };
            assert_eq!(test.next_news(), News::Fine);
            test.ends_with(1);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);
            test.copy_text();
            assert_eq!(test.next_news(), News::Over);

            // Cells of a spreadsheet, and shapes of a slide, with a picture
            for format in [CF_UNICODETEXT, office_shapes()] {
                let mut parts = vec![(format, b"h\0i\0\0\0".to_vec())];
                parts.extend(picture_of(PRIVATE).into_raw());
                test.copy(&Picture::raw(parts));
                let copy = unsafe { GetClipboardSequenceNumber() };
                test.ends_with(1);
                assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);
            }
        });
    }

    #[test]
    fn the_original_goes_as_soon_as_something_private_is_found() {
        apart(|| {
            let test = Test::new();
            let is_kept_out = || unsafe { IsClipboardFormatAvailable(not_for_history()) }.is_ok();
            test.copy(&picture_of(EARLY));
            test.is_taken_off();
            test.ends_with(1);
            assert!(is_kept_out());
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Hidden(3));
            assert!(!is_kept_out());
            assert!(test.on_clipboard() == Some(picture_of(EARLY + 1)));

            test.copy(&picture_of(FALSE_ALARM));
            assert_eq!(test.next_news(), News::Over);
            test.is_taken_off();
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Fine);
            test.ends_with(2);
            assert!(!is_kept_out());
            assert!(test.on_clipboard() == Some(picture_of(FALSE_ALARM)));

            // What's copied before the check is over
            test.copy(&picture_of(EARLY));
            test.is_taken_off();
            test.copy_text();
            let copy = unsafe { GetClipboardSequenceNumber() };
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Over);
            test.ends_with(3);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);
        });
    }

    #[test]
    fn a_paste_waits_for_the_end_of_the_check() {
        apart(|| {
            let test = Test::new();
            let clean = |color| (picture_of(color + 1), News::Hidden(3));
            let original = |color| (picture_of(color), News::Fine);
            for (color, (picture, news)) in
                [(EARLY, clean(EARLY)), (FALSE_ALARM, original(FALSE_ALARM))]
            {
                test.copy(&picture_of(color));
                test.is_taken_off();
                let paste = paste();
                test.pause();
                assert!(!paste.is_finished());
                test.go.send(()).expect("go");
                assert!(test.pasted(paste).as_ref() == Some(&picture));
                assert_eq!(test.next_news(), news);
                assert!(test.on_clipboard() == Some(picture));
                test.copy_text();
                assert_eq!(test.next_news(), News::Over);
            }

            test.copy(&picture_of(LOST));
            test.is_taken_off();
            let paste = paste();
            test.go.send(()).expect("go");
            assert!(test.pasted(paste).is_none());
            assert_eq!(test.next_news(), News::TakenOff("no idea".into()));
            assert_eq!(unsafe { CountClipboardFormats() }, 0);
        });
    }

    #[test]
    fn a_paste_does_not_wait_forever() {
        apart(|| {
            let limit = Duration::from_millis(500);
            let limits = Limits {
                paste: limit,
                ..LIMITS
            };
            let test = Test::start(&Picture::raw(Vec::new()), limits);
            test.copy(&picture_of(EARLY));
            test.is_taken_off();
            let start = Instant::now();
            assert!(test.pasted(paste()).is_none());
            let waited = start.elapsed();
            assert!(waited >= limit);
            assert!(waited < 2 * limit, "it waited for each format");
            // The next one gets it.
            test.go.send(()).expect("go");
            assert!(test.pasted(paste()) == Some(picture_of(EARLY + 1)));
            assert_eq!(test.next_news(), News::Hidden(3));
        });
    }

    #[test]
    fn what_was_copied_since_stays() {
        apart(|| {
            let test = Test::new();
            test.copy(&picture_of(SLOW));
            test.begins(1);
            test.copy_text();
            let copy = unsafe { GetClipboardSequenceNumber() };
            test.go.send(()).expect("go");
            test.ends_with(1);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);

            // A second picture before the first is done
            test.copy(&picture_of(SLOW));
            test.begins(2);
            test.copy(&picture_of(PRIVATE));
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Hidden(3));
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE + 1)));
            test.ends_with(3);
        });
    }

    #[test]
    fn what_is_copied_at_the_last_moment_stays() {
        apart(|| {
            let test = Test::new();
            test.copy(&picture_of(SLOW));
            test.begins(1);
            let open = Open::by(test.window);
            test.go.send(()).expect("go");
            // Now there's a clean picture, and the watch waits to put it here.
            test.pause();
            open.put(&text()).expect("a copy");
            drop(open);
            let copy = unsafe { GetClipboardSequenceNumber() };
            test.ends_with(1);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);

            // The same while it waits to bring an original back
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Hidden(3));
            let open = Open::by(test.window);
            test.watch.bring_back();
            test.pause();
            open.put(&text()).expect("a copy");
            drop(open);
            let copy = unsafe { GetClipboardSequenceNumber() };
            assert_eq!(test.next_news(), News::Over);
            test.ends_with(2);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);
        });
    }

    #[test]
    fn a_picture_nobody_could_check_is_taken_off() {
        apart(|| {
            let test = Test::new();
            for (color, why) in [(UNSURE, "no idea"), (BREAKS, "the check broke off")] {
                test.copy(&picture_of(color));
                assert_eq!(test.next_news(), News::TakenOff(why.into()));
                assert_eq!(unsafe { CountClipboardFormats() }, 0);
                test.watch.bring_back();
                assert_eq!(test.next_news(), News::Back(Place::Clipboard));
                assert!(test.on_clipboard() == Some(picture_of(color)));
                test.copy_text();
                assert_eq!(test.next_news(), News::Over);
            }
            test.ends_with(2);
        });
    }

    #[test]
    fn a_check_that_never_ends_is_given_up() {
        apart(|| {
            let limits = Limits {
                check: Duration::from_millis(300),
                ..LIMITS
            };
            let test = Test::start(&Picture::raw(Vec::new()), limits);
            let took_too_long = News::TakenOff("it took too long".into());
            test.copy(&picture_of(SLOW));
            assert_eq!(test.next_news(), took_too_long);
            assert_eq!(unsafe { CountClipboardFormats() }, 0);

            // Others are still checked, and it's too late for the first.
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Hidden(3));
            test.go.send(()).expect("go");
            test.ends_with(2);
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE + 1)));

            // The same if the user brought it back in the meantime
            test.copy(&picture_of(SLOW));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), took_too_long);
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            test.go.send(()).expect("go");
            test.ends_with(3);
            assert!(test.on_clipboard() == Some(picture_of(SLOW)));
        });
    }

    #[test]
    fn copying_more_does_not_put_off_the_end_of_a_check() {
        apart(|| {
            let limit = Duration::from_millis(300);
            let limits = Limits {
                check: limit,
                ..LIMITS
            };
            let test = Test::start(&Picture::raw(Vec::new()), limits);
            // Something else is there by the time it's given up.
            test.copy(&picture_of(SLOW));
            test.begins(1);
            test.copy_text();
            test.pause();
            test.pause();
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Hidden(3));

            // One picture after the other, and none has the time it needs
            test.copy(&picture_of(SLOW));
            assert_eq!(test.next_news(), News::Over);
            let mut colors = 100..;
            let (_, news) = test.wait(|| {
                test.copy(&picture_of(colors.next()?));
                thread::sleep(limit / 4);
                test.news.try_recv().ok()
            });
            assert_eq!(news, News::TakenOff("it took too long".into()));
        });
    }

    #[test]
    fn the_original_can_be_brought_back_until_the_next_copy() {
        apart(|| {
            let test = Test::new();
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Hidden(3));
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE)));
            // It isn't checked again, but the same picture copied anew is.
            test.ends_with(1);
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Hidden(3));

            test.copy_text();
            assert_eq!(test.next_news(), News::Over);
            test.watch.bring_back();
            test.ends_with(2);
            assert!(test.on_clipboard().is_none());
        });
    }

    #[test]
    fn the_last_picture_and_what_was_found_in_it_are_known() {
        apart(|| {
            let test = Test::new();
            assert!(matches!(test.watch.last(), Last::Other));

            test.copy(&picture_of(SLOW));
            assert!(matches!(test.watch.last(), Last::Unchecked(1, _)));
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Hidden(3));
            let is_known = |place| {
                let last = test.last();
                assert_eq!(last.number, 1);
                assert_eq!(last.place, place);
                assert!(last.was_copied);
                assert!(*last.original == picture_of(SLOW));
                assert_eq!(last.found.expect("a check").to_vec(), vec![found(); 3]);
            };
            is_known(Place::Memory);
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            is_known(Place::Clipboard);

            // One that's fine is still on the clipboard.
            test.copy(&picture_of(FINE));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Fine);
            let last = test.last();
            assert_eq!(last.number, 2);
            assert_eq!(last.place, Place::Clipboard);
            assert!(*last.original == picture_of(FINE));
            assert_eq!(last.found.expect("a check").to_vec(), vec![]);

            test.copy(&picture_of(UNSURE));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::TakenOff("no idea".into()));
            assert_eq!(test.last().found.expect_err("no idea"), "no idea");

            test.copy_text();
            assert_eq!(test.next_news(), News::Over);
            assert!(matches!(test.watch.last(), Last::Other));
        });
    }

    #[test]
    fn what_the_user_chose_goes_to_the_clipboard() {
        apart(|| {
            let test = Test::new();
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Hidden(3));
            let choice = |hidden: &[usize], own: usize| Checked {
                choice: Some(Choice {
                    found: hidden.to_vec(),
                    own: vec![found().boxes[0]; own],
                }),
                ..test.last()
            };
            let chosen = choice(&[0, 2], 2);
            test.watch
                .copy(picture_of(90), chosen.clone())
                .expect("a copy");
            assert_eq!(test.next_news(), News::Hidden(4));
            assert!(test.on_clipboard() == Some(picture_of(90)));
            assert_eq!(test.last().choice, chosen.choice);
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE)));

            // Whoever hides nothing has the original.
            test.watch
                .copy(picture_of(91), choice(&[], 0))
                .expect("a copy");
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            test.watch.bring_back();
            test.ends_with(1);
            assert!(test.on_clipboard() == Some(picture_of(91)));

            // It works for a picture that was copied before the last, too.
            let before = choice(&[1], 0);
            test.copy(&picture_of(SLOW));
            assert_eq!(test.next_news(), News::Over);
            test.begins(2);
            test.watch.copy(picture_of(92), before).expect("a copy");
            assert_eq!(test.next_news(), News::Hidden(1));
            test.go.send(()).expect("go");
            test.ends_with(2);
            assert!(test.on_clipboard() == Some(picture_of(92)));
        });
    }

    #[test]
    fn a_picture_stays_if_the_user_wants_to_be_asked_first() {
        apart(|| {
            let test = Test::new();
            test.asks_first.store(true, Ordering::SeqCst);
            // Not even the first look takes it off.
            test.copy(&picture_of(EARLY));
            let copy = unsafe { GetClipboardSequenceNumber() };
            test.begins(1);
            test.pause();
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Found(3));
            let last = test.last();
            assert_eq!(last.place, Place::Clipboard);
            assert_eq!(last.found.clone().expect("a check").len(), 3);
            test.watch.bring_back();
            test.ends_with(1);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);

            // The user says what to hide.
            let choice = Choice::all(&[found()]);
            let choice = Some(choice);
            let chosen = Checked { choice, ..last };
            test.watch.copy(picture_of(90), chosen).expect("a copy");
            assert_eq!(test.next_news(), News::Hidden(1));
            assert!(test.on_clipboard() == Some(picture_of(90)));
            assert_eq!(test.last().place, Place::Memory);

            test.copy(&picture_of(UNSURE));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Unsure("no idea".into()));
            assert!(test.on_clipboard() == Some(picture_of(UNSURE)));
            assert_eq!(test.last().place, Place::Clipboard);
            test.copy(&picture_of(FINE));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Fine);
        });
    }

    #[test]
    fn a_screenshot_that_is_only_saved_can_be_the_last_picture() {
        apart(|| {
            let test = Test::new();
            let seconds = Duration::from_secs;
            let add = |picture: Picture, found| {
                let now = SystemTime::now();
                test.watch.saved(picture.into(), now, found, false)
            };
            let things = || Ok(vec![found(); 2].into());
            let big = || Picture::of(&RgbaImage::new(9, 8)).expect("a picture");

            // This one was copied too.
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Hidden(3));
            let now = SystemTime::now();
            assert!(!test.watch.counts((5, 4), now + seconds(2)));
            assert_eq!(add(picture_of(PRIVATE), things()), None);
            test.ends_with(1);
            // Another of the same size
            assert!(test.watch.counts((5, 4), now + seconds(20)));
            // One that was saved before the user copied this one
            assert!(!test.watch.counts((9, 8), now - seconds(20)));

            assert!(test.watch.counts((9, 8), now));
            assert_eq!(add(big(), things()), Some(2));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Saved(Ok(2)));
            let last = test.last();
            assert_eq!((last.number, last.place), (2, Place::File));
            assert!(!last.was_copied);
            assert!(*last.original == big());
            assert_eq!(last.found.clone().expect("a check").len(), 2);
            // Nothing happens on the clipboard before the user says so.
            test.watch.bring_back();
            test.ends_with(1);
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE + 1)));
            let choice = Some(Choice::all(&[found()]));
            let chosen = Checked { choice, ..last };
            test.watch.copy(picture_of(90), chosen).expect("a copy");
            assert_eq!(test.next_news(), News::Hidden(1));
            let last = test.last();
            assert_eq!(last.place, Place::Memory);
            assert!(!last.was_copied);
            assert!(test.on_clipboard() == Some(picture_of(90)));
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            assert!(test.last().was_copied);

            add(big(), Err("no idea".into()));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Saved(Err("no idea".into())));
            // Pictures that are copied are still checked as before.
            test.copy(&picture_of(SLOW));
            assert_eq!(test.next_news(), News::Over);
            test.begins(2);
            assert!(!test.watch.counts((9, 8), SystemTime::now()));
            add(big(), things());
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Hidden(3));
            test.ends_with(2);
            assert_eq!(test.last().number, 4);
        });
    }

    #[test]
    fn a_saved_screenshot_can_be_replaced_and_come_back() {
        apart(|| {
            let test = Test::new();
            let copy = unsafe { GetClipboardSequenceNumber() };
            let big = Picture::of(&RgbaImage::new(9, 8)).expect("a picture");
            let things = Ok(vec![found(); 2].into());
            let saved = test
                .watch
                .saved(big.into(), SystemTime::now(), things, true);
            assert_eq!(saved, Some(1));
            assert_eq!(test.next_news(), News::Cleaned(2));
            assert_eq!(test.last().place, Place::Away);
            for _ in 0..2 {
                test.watch.bring_back();
            }
            assert_eq!(test.next_news(), News::Back(Place::File));
            assert_eq!(test.last().place, Place::File);
            // The user wants another one there after all.
            let choice = Choice::all(&[found()]);
            for number in [1, 2] {
                test.watch.replaced(number, choice.clone());
            }
            assert_eq!(test.next_news(), News::Cleaned(1));
            assert_eq!(test.last().choice, Some(choice.clone()));
            test.ends_with(0);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);

            // One that was copied stays the way it is on the clipboard.
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Over);
            assert_eq!(test.next_news(), News::Hidden(3));
            test.watch.replaced(2, choice.clone());
            for number in [1, 2] {
                test.watch.stays(number, "it's open".into());
            }
            assert_eq!(test.next_news(), News::Stays("it's open".into()));
            let last = test.last();
            assert_eq!((last.place, last.choice), (Place::Memory, None));
            assert_eq!(last.stays.as_deref(), Some("it's open"));
            test.watch.replaced(2, choice);
            assert_eq!(test.last().stays, None);
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            test.watch.stays(2, "it's open".into());
            test.ends_with(1);
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE)));
        });
    }

    #[test]
    fn a_picture_is_forgotten_if_the_user_has_deleted_it() {
        apart(|| {
            let test = Test::new();
            for (color, news) in [(FINE, News::Fine), (PRIVATE, News::Hidden(3))] {
                test.copy(&picture_of(color));
                assert_eq!(test.next_news(), news);
                let number = test.last().number;
                // That's another one.
                test.watch.discard(number - 1);
                assert!(test.on_clipboard().is_some());
                test.watch.discard(number);
                assert_eq!(test.next_news(), News::Deleted);
                assert!(test.on_clipboard().is_none());
                assert!(matches!(test.watch.last(), Last::Other));
                test.watch.bring_back();
            }
            test.ends_with(2);

            // What has nothing to do with it stays on the clipboard.
            test.copy_text();
            let copy = unsafe { GetClipboardSequenceNumber() };
            let big = Picture::of(&RgbaImage::new(9, 8)).expect("a picture");
            let things = Ok(vec![found()].into());
            let saved = test
                .watch
                .saved(big.into(), SystemTime::now(), things, true);
            assert_eq!(saved, Some(3));
            assert_eq!(test.next_news(), News::Cleaned(1));
            test.watch.discard(3);
            assert_eq!(test.next_news(), News::Deleted);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);
            test.ends_with(2);
        });
    }

    #[test]
    fn a_program_can_copy_in_two_steps() {
        apart(|| {
            let test = Test::new();
            // Some wait a moment in between, and one may have a lot to do.
            for (count, pause) in [0, 0, 10, 10, 300, 2500].into_iter().enumerate() {
                let pause = Duration::from_millis(pause);
                let copy = thread::spawn(move || copy_in_two_steps(&picture_of(PRIVATE), pause));
                test.wait(|| copy.is_finished().then_some(()));
                copy.join().expect("no panic").expect("both steps");
                assert_eq!(test.next_news(), News::Hidden(3));
                assert!(test.on_clipboard() == Some(picture_of(PRIVATE + 1)));
                test.ends_with(count + 1);
                test.copy_text();
                assert_eq!(test.next_news(), News::Over);
            }
        });
    }

    #[test]
    fn the_same_picture_copied_twice_is_checked_once() {
        apart(|| {
            let test = Test::new();
            test.copy(&picture_of(SLOW));
            test.begins(1);
            test.copy(&picture_of(SLOW));
            test.pause();
            test.go.send(()).expect("go");
            // The second time, it's clear at once what to do.
            for _ in 0..2 {
                assert_eq!(test.next_news(), News::Hidden(3));
                assert!(test.on_clipboard() == Some(picture_of(SLOW + 1)));
                test.ends_with(1);
                test.copy(&picture_of(SLOW));
            }
            assert_eq!(test.next_news(), News::Hidden(3));

            // Once the user has brought it back, it's one like any other.
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Back(Place::Clipboard));
            test.copy(&picture_of(SLOW));
            assert_eq!(test.next_news(), News::Over);
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Hidden(3));
            test.ends_with(2);

            // A first look has found something, and more is to come.
            for _ in 0..2 {
                test.copy(&picture_of(EARLY));
                test.is_taken_off();
            }
            assert_eq!(test.next_news(), News::Over);
            assert!(test.on_clipboard().is_none());
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Hidden(3));
            assert!(test.on_clipboard() == Some(picture_of(EARLY + 1)));
            test.ends_with(3);
        });
    }

    #[test]
    fn a_bare_bitmap_is_a_picture_too() {
        apart(|| {
            let test = Test::new();
            // As the PrtScn key copies one: 4 bytes per pixel, the last unused
            let pixels = [0, 0, PRIVATE, 0].repeat(5 * 4);
            let bitmap = unsafe { CreateBitmap(5, 4, 1, 32, Some(pixels.as_ptr().cast())) };
            {
                let open = Open::by(test.window);
                open.clear().expect("an empty clipboard");
                let bitmap = windows::Win32::Foundation::HANDLE(bitmap.0);
                unsafe { SetClipboardData(CF_BITMAP, Some(bitmap)) }.expect("a copy");
            }
            assert_eq!(test.next_news(), News::Hidden(3));
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE + 1)));
        });
    }
}
