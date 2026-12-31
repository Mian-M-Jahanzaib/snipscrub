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
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvError, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, PM_NOREMOVE, PeekMessageW,
    PostMessageW, WM_APP, WM_CLIPBOARDUPDATE,
};
use windows::core::{Result, w};

use crate::clipboard::{Open, Picture, is_from};

/// How long the checker is kept after a picture, for the next one. It holds
/// a lot of memory.
const KEEP: Duration = Duration::from_secs(120);

/// Messages to the hidden window: a picture was checked, and the user wants
/// the original back.
const CHECKED: u32 = WM_APP;
const BRING_BACK: u32 = WM_APP + 1;

/// What a check says about a picture.
pub enum Outcome {
    /// There's something private in it, says a first look. More is to come.
    Private,
    /// There's nothing private in it.
    Fine,
    /// This one shows nothing private, with this many things hidden.
    Clean(Picture, usize),
    /// Nobody knows, and why.
    Unsure(String),
}

/// What happened to the picture the user copied.
#[derive(Debug, PartialEq)]
pub enum News {
    /// A clean one took its place, with this many things hidden.
    Hidden(usize),
    /// It couldn't be checked, so it was taken off the clipboard, and why.
    TakenOff(String),
    /// The original can't be brought back anymore, or it's back already.
    Over,
}

/// The watch, which goes on until the program ends.
pub struct Watch {
    /// The hidden window, as a number: a window's handle stays on its thread.
    window: isize,
}

impl Watch {
    /// Starts it. `checker` makes what checks a picture, and calls what it's
    /// given with that if a first look finds something private. `tell` gets
    /// the news, and mustn't keep the thread waiting.
    pub fn start<C>(
        checker: impl Fn() -> C + Send + 'static,
        tell: impl Fn(News) + Send + 'static,
    ) -> Result<Self>
    where
        C: FnMut(&Picture, &dyn Fn()) -> Outcome,
    {
        let (ready, window) = mpsc::channel();
        thread::spawn(move || match hidden_window() {
            Ok(window) => {
                let _ = ready.send(Ok(window.0 as isize));
                let (to_check, pictures) = mpsc::channel();
                let (outcomes, checked) = mpsc::channel();
                let number = window.0 as isize;
                thread::spawn(move || {
                    check_all(&pictures, checker, |outcome| {
                        let _ = outcomes.send(outcome);
                        post(number, CHECKED);
                    });
                });
                let mut swapper = Swapper {
                    window,
                    to_check,
                    tell: Box::new(tell),
                    count: 0,
                    copied: None,
                };
                // What was copied before the program started counts too.
                swapper.look();
                swapper.work(&checked);
            }
            Err(error) => {
                let _ = ready.send(Err(error));
            }
        });
        let window = window.recv().expect("the thread sends one or the other")?;
        Ok(Self { window })
    }

    /// Puts the original back on the clipboard, if a clean picture took its
    /// place, or none.
    pub fn bring_back(&self) {
        post(self.window, BRING_BACK);
    }
}

/// A window nobody sees. It hears about every change of the clipboard.
pub fn hidden_window() -> Result<HWND> {
    unsafe {
        let window = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("SnipScrub clipboard"),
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

fn post(window: isize, message: u32) {
    let window = HWND(window as *mut _);
    let _ = unsafe { PostMessageW(Some(window), message, WPARAM(0), LPARAM(0)) };
}

/// A picture somebody copied.
struct Copied {
    number: u64,
    original: Arc<Picture>,
    /// Whether it has been taken off the clipboard.
    gone: bool,
}

/// Does all that has to do with the clipboard, on the thread of the hidden
/// window.
struct Swapper {
    window: HWND,
    to_check: Sender<(u64, Arc<Picture>)>,
    tell: Box<dyn Fn(News)>,
    /// How many pictures were copied so far.
    count: u64,
    /// The last one, while it's being checked or can be brought back. It's
    /// only kept in memory.
    copied: Option<Copied>,
}

/// Nothing should ever end the watch but the end of the program. If something
/// does, the program ends too: its icon says that somebody watches.
impl Drop for Swapper {
    fn drop(&mut self) {
        process::abort();
    }
}

impl Swapper {
    fn work(&mut self, checked: &Receiver<(u64, Outcome)>) {
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
            match message.message {
                WM_CLIPBOARDUPDATE => self.look(),
                CHECKED => checked.try_iter().for_each(|(number, outcome)| {
                    self.settle(number, outcome);
                }),
                BRING_BACK => self.bring_back(),
                _ => {
                    unsafe { DispatchMessageW(&message) };
                }
            }
        }
    }

    /// The clipboard changed: takes a picture on it to be checked.
    fn look(&mut self) {
        if is_from(self.window) {
            return;
        }
        let picture = Open::by(self.window).picture();
        if let Some(copied) = &self.copied {
            // Some programs copy the same thing twice in a row.
            if !copied.gone && picture.as_ref() == Some(&*copied.original) {
                return;
            }
        }
        self.forget();
        let Some(picture) = picture else { return };
        self.count += 1;
        let original = Arc::new(picture);
        self.copied = Some(Copied {
            number: self.count,
            original: Arc::clone(&original),
            gone: false,
        });
        if self.to_check.send((self.count, original)).is_err() {
            self.settle(self.count, Outcome::Unsure("nothing checks it".into()));
        }
    }

    /// Does what the check of a picture calls for.
    fn settle(&mut self, number: u64, outcome: Outcome) {
        // The answer may be about one that was copied before.
        let Some(copied) = self.copied.take_if(|copied| copied.number == number) else {
            return;
        };
        let open = Open::by(self.window);
        if self.is_late(&open) {
            return;
        }
        let news = match outcome {
            Outcome::Private => None,
            Outcome::Fine => {
                if copied.gone {
                    let _ = open.put(&copied.original);
                }
                return;
            }
            Outcome::Clean(picture, hidden) => Some(match open.put(&picture) {
                Ok(()) => News::Hidden(hidden),
                Err(error) => News::TakenOff(error.message()),
            }),
            Outcome::Unsure(why) => Some(News::TakenOff(why)),
        };
        if !matches!(news, Some(News::Hidden(_))) {
            let _ = open.clear();
        }
        drop(open);
        self.copied = Some(Copied {
            gone: true,
            ..copied
        });
        if let Some(news) = news {
            (self.tell)(news);
        }
    }

    /// Puts the original back.
    fn bring_back(&mut self) {
        let Some(copied) = self.copied.as_ref().filter(|copied| copied.gone) else {
            return;
        };
        let open = Open::by(self.window);
        if !self.is_late(&open) && open.put(&copied.original).is_ok() {
            self.forget();
        }
    }

    fn forget(&mut self) {
        if self.copied.take().is_some_and(|copied| copied.gone) {
            (self.tell)(News::Over);
        }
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

/// Checks pictures as they come in, until no more can.
fn check_all<C>(
    pictures: &Receiver<(u64, Arc<Picture>)>,
    checker: impl Fn() -> C,
    done: impl Fn((u64, Outcome)),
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
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
            let private = || done((number, Outcome::Private));
            check.get_or_insert_with(&checker)(&picture, &private)
        }));
        let outcome = outcome.unwrap_or_else(|_| Outcome::Unsure("the check broke off".into()));
        if matches!(outcome, Outcome::Unsure(_)) {
            // What's wrong with it may stay wrong.
            check = None;
        }
        done((number, outcome));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use image::{Rgba, RgbaImage};
    use windows::Win32::Graphics::Gdi::CreateBitmap;
    use windows::Win32::System::DataExchange::{
        CountClipboardFormats, GetClipboardSequenceNumber, SetClipboardData,
    };
    use windows::Win32::UI::WindowsAndMessaging::PM_REMOVE;

    use super::*;
    use crate::apart::apart;
    use crate::clipboard::office_shapes;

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

    /// A watch, and another program that copies things. Both have a clipboard
    /// that's theirs alone.
    struct Test {
        window: HWND,
        watch: Watch,
        news: Receiver<News>,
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
                    if first == EARLY || first == FALSE_ALARM {
                        private();
                    }
                    if first >= SLOW {
                        wait.lock().expect("a turn").recv().expect("go");
                    }
                    match first {
                        FINE | FALSE_ALARM => Outcome::Fine,
                        UNSURE => Outcome::Unsure("no idea".into()),
                        BREAKS => panic!("this is meant to happen"),
                        _ => Outcome::Clean(picture_of(first + 1), 3),
                    }
                }
            };
            let tell = move |news| tell.send(news).expect("somebody listens");
            let watch = Watch::start(checker, tell).expect("a watch");
            Self {
                window,
                watch,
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
            self.wait(|| self.news.try_recv().ok())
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

    fn text() -> Picture {
        Picture::raw(vec![(CF_UNICODETEXT, b"h\0i\0\0\0".to_vec())])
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
            test.ends_with(1);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);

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
            let is_empty = || (unsafe { CountClipboardFormats() } == 0).then_some(());
            test.copy(&picture_of(EARLY));
            test.wait(is_empty);
            test.ends_with(1);
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Hidden(3));
            assert!(test.on_clipboard() == Some(picture_of(EARLY + 1)));

            test.copy(&picture_of(FALSE_ALARM));
            assert_eq!(test.next_news(), News::Over);
            test.wait(is_empty);
            test.go.send(()).expect("go");
            test.ends_with(2);
            assert!(test.on_clipboard() == Some(picture_of(FALSE_ALARM)));

            // What's copied while there's nothing there
            test.copy(&picture_of(EARLY));
            test.wait(is_empty);
            test.copy_text();
            let copy = unsafe { GetClipboardSequenceNumber() };
            test.go.send(()).expect("go");
            assert_eq!(test.next_news(), News::Over);
            test.ends_with(3);
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, copy);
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
                assert_eq!(test.next_news(), News::Over);
                assert!(test.on_clipboard() == Some(picture_of(color)));
            }
            test.ends_with(2);
        });
    }

    #[test]
    fn the_original_can_be_brought_back_until_the_next_copy() {
        apart(|| {
            let test = Test::new();
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Hidden(3));
            test.watch.bring_back();
            assert_eq!(test.next_news(), News::Over);
            assert!(test.on_clipboard() == Some(picture_of(PRIVATE)));
            // It isn't checked again, but the same picture copied anew is.
            test.ends_with(1);
            test.copy(&picture_of(PRIVATE));
            assert_eq!(test.next_news(), News::Hidden(3));

            test.copy_text();
            assert_eq!(test.next_news(), News::Over);
            test.watch.bring_back();
            test.ends_with(2);
            assert!(test.on_clipboard().is_none());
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
            assert_eq!(test.next_news(), News::Hidden(3));
            assert!(test.on_clipboard() == Some(picture_of(SLOW + 1)));
            test.ends_with(1);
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
