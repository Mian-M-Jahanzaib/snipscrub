//! A picture that's promised before it's ready. Windows has a way to do that:
//! a program puts only the name of a format on the clipboard, and is asked for
//! the data once somebody pastes it. So whoever pastes right after a copy
//! waits a moment, instead of getting nothing (docs/decisions/0025).

use std::cell::RefCell;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, WM_DESTROYCLIPBOARD, WM_RENDERFORMAT,
};
use windows::core::Result;

use crate::clipboard::{Open, Picture};

/// A program that didn't get a picture in one format asks for the next one
/// right away. That's the same paste, and it has waited long enough.
const SAME_PASTE: Duration = Duration::from_millis(200);

thread_local! {
    /// What the window of this thread has promised, as long as that's on the
    /// clipboard.
    static MADE: RefCell<Option<Arc<Promise>>> = const { RefCell::new(None) };
}

/// What may be pasted in place of a picture somebody copied. Nobody knows that
/// before the picture is checked.
pub struct Promise {
    state: Mutex<State>,
    news: Condvar,
    /// How long a paste waits.
    patience: Duration,
}

#[derive(Default)]
struct State {
    is_known: bool,
    /// If that's known, and there's nothing here, nothing may be pasted.
    picture: Option<Arc<Picture>>,
    /// When a paste last gave up waiting.
    gave_up: Option<Instant>,
}

impl Promise {
    pub fn new(patience: Duration) -> Self {
        Self {
            state: Mutex::default(),
            news: Condvar::new(),
            patience,
        }
    }

    /// Puts it on the clipboard, in place of `original` and everything else
    /// that's there.
    pub fn make(self: &Arc<Self>, open: &Open, original: &Picture) -> Result<()> {
        open.clear()?;
        open.promise(original)?;
        MADE.set(Some(Arc::clone(self)));
        Ok(())
    }

    /// The check is over, and that's what may be pasted.
    pub fn keep(&self, picture: Option<Arc<Picture>>) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.is_known = true;
        state.picture = picture;
        self.news.notify_all();
    }

    /// What may be pasted. If that isn't known yet, this waits for it.
    fn wait(&self) -> Option<Arc<Picture>> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let is_same = |last: Instant| last.elapsed() < SAME_PASTE;
        let patience = match state.gave_up.is_some_and(is_same) {
            true => Duration::ZERO,
            false => self.patience,
        };
        let waited = self
            .news
            .wait_timeout_while(state, patience, |state| !state.is_known);
        let (mut state, _) = waited.unwrap_or_else(PoisonError::into_inner);
        if !state.is_known {
            state.gave_up = Some(Instant::now());
        }
        state.picture.clone()
    }
}

/// Answers Windows for a window that makes promises.
pub unsafe extern "system" fn answer(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
) -> LRESULT {
    match message {
        // Somebody pastes, and stands still until this returns.
        WM_RENDERFORMAT => {
            let promise = MADE.with_borrow(Clone::clone);
            if let Some(picture) = promise.and_then(|promise| promise.wait()) {
                let _ = picture.hand_over(wide.0 as u32);
            }
        }
        // What this window put on the clipboard is gone from there.
        WM_DESTROYCLIPBOARD => MADE.set(None),
        _ => return unsafe { DefWindowProcW(window, message, wide, long) },
    }
    LRESULT(0)
}
