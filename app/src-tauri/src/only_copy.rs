//! Makes sure that only one copy of the app runs, for each user who's signed
//! in. With two, one would hide the original again that the other brings back
//! (docs/decisions/0021). The installer reaches that copy here too, to have it
//! quit (docs/decisions/0039).

use std::thread;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
use windows::core::{HSTRING, Result};

/// Whoever has this is the only copy: it has events that the others, and the
/// installer, know by name. They're gone when the program ends.
pub struct OnlyCopy {
    /// "Another copy starts" and "quit", as numbers: handles don't go to other
    /// threads.
    events: [isize; 2],
}

impl OnlyCopy {
    /// `None` if another copy runs already. That one is told.
    pub fn new() -> Result<Option<Self>> {
        Self::named("Local\\io.github.mian-m-jahanzaib.snipscrub")
    }

    /// `installer.nsh` has the name with `.quit` too.
    fn named(name: &str) -> Result<Option<Self>> {
        let [starts, quit] = ["", ".quit"].map(|end| HSTRING::from(format!("{name}{end}")));
        unsafe {
            let starts = CreateEventW(None, false, false, &starts)?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                SetEvent(starts)?;
                return Ok(None);
            }
            let quit = CreateEventW(None, false, false, &quit)?;
            Ok(Some(Self {
                events: [starts, quit].map(|event| event.0 as isize),
            }))
        }
    }

    /// Calls `on_start` whenever somebody starts another copy, and `on_quit`
    /// when the installer needs the app to end. Also if that has happened
    /// already.
    pub fn listen(self, on_start: impl Fn() + Send + 'static, on_quit: impl Fn() + Send + 'static) {
        thread::spawn(move || {
            let events = self.events.map(|event| HANDLE(event as *mut _));
            loop {
                match unsafe { WaitForMultipleObjects(&events, false, INFINITE) }.0 {
                    0 => on_start(),
                    1 => on_quit(),
                    _ => break,
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use windows::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW};
    use windows::core::w;

    use super::*;

    #[test]
    fn the_first_copy_hears_about_the_others_and_the_installer() {
        let start = || OnlyCopy::named("Local\\snipscrub-test").expect("its events");
        let first = start().expect("the only copy");
        assert!(start().is_none());
        let (tell, heard) = mpsc::channel();
        let tells = |what| {
            let tell = tell.clone();
            move || tell.send(what).expect("somebody listens")
        };
        first.listen(tells("another"), tells("quit"));
        let heard = || heard.recv_timeout(Duration::from_secs(5));
        assert_eq!(heard(), Ok("another"));
        assert!(start().is_none());
        assert_eq!(heard(), Ok("another"));
        // What the installer does
        let quit = w!("Local\\snipscrub-test.quit");
        unsafe {
            let quit = OpenEventW(EVENT_MODIFY_STATE, false, quit).expect("the event");
            SetEvent(quit).expect("a signal");
        }
        assert_eq!(heard(), Ok("quit"));
    }
}
