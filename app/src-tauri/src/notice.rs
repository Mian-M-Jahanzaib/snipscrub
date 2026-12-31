//! A small window that says what was just hidden, and offers to show it or to
//! bring the original back. It goes away by itself (docs/decisions/0003, 0027).

use std::time::Duration;
use std::{mem, thread};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalRect, Runtime, State, WebviewWindow};
use tauri_windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SPI_GETMESSAGEDURATION, SystemParametersInfoW};

use crate::tray;
use crate::watch::{Last, Place, Watch};
use crate::window::{self, Result};

/// What Tauri knows it by.
const NAME: &str = "notice";

/// Its size, and the room between it and the edges of the screen. A screen
/// that shows everything bigger makes these bigger too.
const WIDTH: f64 = 440.0;
const HEIGHT: f64 = 76.0;
const GAP: f64 = 12.0;

/// How many seconds it stays. Some only see that too much is hidden once they
/// have pasted the picture.
const SECONDS: u32 = 10;

/// What it says about the last picture.
#[derive(Debug, PartialEq, Serialize)]
pub struct Notice {
    /// What's private in it, one name for each thing.
    names: Vec<String>,
    /// Why nobody knows what's private in it.
    trouble: Option<String>,
    /// Whether it was only saved, and is still as it was. Then there's nothing
    /// to undo.
    saved: bool,
    /// Why the file where it was saved still shows everything.
    stays: Option<String>,
    seconds: u32,
}

/// What the user does about it.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reply {
    Review,
    Undo,
    Nothing,
}

/// Opens it, unless the user looks at the window that shows the same.
pub fn open_soon<R: Runtime>(app: &AppHandle<R>) {
    window::soon(app, |app| {
        // One about an earlier picture may still be closing.
        let is_there = || app.get_webview_window(NAME).is_some();
        for _ in 0..50 {
            if is_there() {
                thread::sleep(Duration::from_millis(20));
            }
        }
        if !is_there() && !window::is_in_front(app) {
            // If that fails, the icon still says it.
            let _ = open(app);
        }
    });
}

/// Closes it, if it's there: what it says is over.
pub fn close<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(NAME) {
        let _ = window.destroy();
    }
}

fn open<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    // With an owner, it's neither on the taskbar nor in Alt+Tab.
    let owner = HWND(tray::window(app)? as *mut _);
    window::make(app, NAME, "index.html#notice", |window| {
        window
            .title("SnipScrub notice")
            .inner_size(WIDTH, HEIGHT)
            .resizable(false)
            .decorations(false)
            .always_on_top(true)
            // The user goes on typing in another program.
            .focused(false)
            .focusable(false)
            .owner_raw(owner)
    })?;
    Ok(())
}

/// For its page, which asks as soon as it's there: what to say. The window is
/// shown now, or closed if there's nothing to say anymore.
#[tauri::command(async)]
pub fn notice(window: WebviewWindow, watch: State<Watch>) -> Option<Notice> {
    let notice = match window::is_in_front(window.app_handle()) {
        true => None,
        false => Notice::about(&watch.last()),
    };
    if notice.is_none() || show(&window).is_err() {
        let _ = window.destroy();
        return None;
    }
    notice
}

/// Does what the user wants, or nothing, and closes it.
#[tauri::command(async)]
pub fn reply(window: WebviewWindow, watch: State<Watch>, reply: Reply) {
    let _ = window.hide();
    match reply {
        // The other window closes it, and is there sooner while this one keeps
        // the engine running.
        Reply::Review => return window::open_soon(window.app_handle()),
        Reply::Undo => watch.bring_back(),
        Reply::Nothing => {}
    }
    let _ = window.destroy();
}

impl Notice {
    /// There's nothing to say about a picture that's still as it was copied.
    fn about(last: &Last) -> Option<Self> {
        let Last::Checked(picture) = last else {
            return None;
        };
        if picture.place == Place::Clipboard {
            return None;
        }
        let found = picture.found.as_deref().unwrap_or_default();
        Some(Self {
            names: found.iter().map(|found| found.name.clone()).collect(),
            trouble: picture.found.as_ref().err().cloned(),
            saved: picture.place == Place::File,
            stays: picture.stays.clone(),
            seconds: SECONDS.max(message_duration()),
        })
    }
}

/// Shows it on the screen the mouse is on: that's where the screenshot was made.
fn show(window: &WebviewWindow) -> tauri::Result<()> {
    let below_mouse = window
        .cursor_position()
        .and_then(|mouse| window.monitor_from_point(mouse.x, mouse.y));
    let screen = match below_mouse {
        Ok(Some(screen)) => Some(screen),
        _ => window.primary_monitor()?,
    };
    if let Some(screen) = screen {
        let free = screen.work_area();
        // Its size is up to the screen, so it has to be there first.
        window.set_position(free.position)?;
        let place = corner(free, window.inner_size()?.height, screen.scale_factor());
        // Windows counts an edge around it that nobody sees.
        let (outer, inner) = (window.outer_position()?, window.inner_position()?);
        window.set_position(PhysicalPosition::new(
            place.x - (inner.x - outer.x),
            place.y - (inner.y - outer.y),
        ))?;
    }
    window.show()
}

/// The bottom left of what the taskbar leaves free. At the bottom right,
/// Windows shows its own notices, and the Snipping Tool's would cover this one.
fn corner(free: &PhysicalRect<i32, u32>, height: u32, scale: f64) -> PhysicalPosition<i32> {
    let gap = (GAP * scale).round() as i32;
    let bottom = free.position.y + free.size.height as i32;
    PhysicalPosition::new(free.position.x + gap, bottom - gap - height as i32)
}

/// How many seconds the user wants notices to stay, as set in Windows.
fn message_duration() -> u32 {
    let mut seconds = 0_u32;
    let into = (&raw mut seconds).cast();
    // If that fails, it stays 0.
    let _ = unsafe { SystemParametersInfoW(SPI_GETMESSAGEDURATION, 0, Some(into), mem::zeroed()) };
    seconds
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::SystemTime;

    use image::RgbaImage;
    use tauri::PhysicalSize;

    use super::*;
    use crate::clipboard::Picture;
    use crate::marks::Found;
    use crate::watch::Checked;

    #[test]
    fn it_sits_in_the_bottom_left_corner() {
        let place = |x, y, width, height, scale| {
            let free = PhysicalRect {
                position: PhysicalPosition::new(x, y),
                size: PhysicalSize::new(width, height),
            };
            let place = corner(&free, 100, scale);
            (place.x, place.y)
        };
        assert_eq!(place(0, 0, 1920, 1032, 1.0), (12, 920));
        // The taskbar is on the left, and everything is bigger.
        assert_eq!(place(72, 0, 2488, 1440, 1.5), (90, 1322));
        // The screen is to the left of the main one, and further up.
        assert_eq!(place(-1280, -300, 1280, 1024, 1.0), (-1268, 612));
    }

    #[test]
    fn it_has_nothing_to_say_about_a_picture_on_the_clipboard() {
        let last = |place, found| {
            Last::Checked(Checked {
                number: 1,
                time: SystemTime::now(),
                original: Arc::new(Picture::of(&RgbaImage::new(1, 1)).unwrap()),
                place,
                was_copied: matches!(place, Place::Clipboard | Place::Memory),
                found,
                choice: None,
                stays: None,
            })
        };
        let thing = |name: &str| Found {
            name: name.into(),
            boxes: vec![],
        };
        let things = [thing("Password"), thing("Email address"), thing("Password")];

        for (place, saved) in [
            (Place::Memory, false),
            (Place::File, true),
            (Place::Away, false),
        ] {
            let notice = Notice::about(&last(place, Ok(things.clone().into()))).unwrap();
            assert_eq!(notice.names, ["Password", "Email address", "Password"]);
            assert_eq!(notice.trouble, None);
            assert_eq!(notice.saved, saved);
            assert!(notice.seconds >= SECONDS);

            let notice = Notice::about(&last(place, Err("no idea".into()))).unwrap();
            assert_eq!(notice.names, [""; 0]);
            assert_eq!(notice.trouble.as_deref(), Some("no idea"));
        }

        for quiet in [
            last(Place::Clipboard, Ok(things.into())),
            last(Place::Clipboard, Ok([].into())),
            last(Place::Clipboard, Err("no idea".into())),
            Last::Unchecked(1, Arc::new(Picture::raw(vec![]))),
            Last::Other,
        ] {
            assert_eq!(Notice::about(&quiet), None);
        }
    }
}
