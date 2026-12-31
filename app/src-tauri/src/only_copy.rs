//! Makes sure that only one copy of the app runs, for each user who's signed
//! in. With two, one would hide the original again that the other brings back
//! (docs/decisions/0021).

use std::thread;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows::core::{PCWSTR, Result, w};

/// Whoever has this is the only copy: an event that all of them know by name.
/// It's gone when the program ends.
pub struct OnlyCopy {
    /// Its handle, as a number: handles don't go to other threads.
    event: isize,
}

impl OnlyCopy {
    /// `None` if another copy runs already. That one is told.
    pub fn new() -> Result<Option<Self>> {
        Self::named(w!("Local\\io.github.mian-m-jahanzaib.snipscrub"))
    }

    fn named(name: PCWSTR) -> Result<Option<Self>> {
        unsafe {
            let event = CreateEventW(None, false, false, name)?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                SetEvent(event)?;
                return Ok(None);
            }
            Ok(Some(Self {
                event: event.0 as isize,
            }))
        }
    }

    /// Calls `on_start` whenever somebody starts another copy, and if
    /// somebody has already.
    pub fn when_another_starts(self, on_start: impl Fn() + Send + 'static) {
        thread::spawn(move || {
            let event = HANDLE(self.event as *mut _);
            while unsafe { WaitForSingleObject(event, INFINITE) }.0 == 0 {
                on_start();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_first_copy_hears_about_the_others() {
        let start = || OnlyCopy::named(w!("Local\\snipscrub-test")).expect("an event");
        let first = start().expect("the only copy");
        assert!(start().is_none());
        let (tell, heard) = mpsc::channel();
        first.when_another_starts(move || tell.send(()).expect("somebody listens"));
        let heard = || heard.recv_timeout(Duration::from_secs(5));
        assert_eq!(heard(), Ok(()));
        assert!(start().is_none());
        assert_eq!(heard(), Ok(()));
    }
}
