//! The SnipScrub tray app.
//!
//! It starts with no window, only an icon in the notification area, and watches
//! the clipboard: a screenshot copied there with something private in it is
//! swapped for a clean one. The icon says so, and its menu brings the original
//! back, opens a window (a placeholder for the review window) or quits. Closing
//! the window destroys its web view, so the app idles without one.

// Release builds run without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(test)]
mod apart;
mod clipboard;
mod only_copy;
mod watch;

use std::error::Error;
use std::process;
use std::sync::Arc;

use snipscrub_core::burn;
use snipscrub_core::clean::clean_and_warn;
use snipscrub_core::detect::WordList;
use snipscrub_core::read::Reader;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, Runtime, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
use windows::core::{HSTRING, w};

use clipboard::Picture;
use only_copy::OnlyCopy;
use watch::{News, Outcome, Watch};

/// The label Tauri knows the window by.
const WINDOW: &str = "main";

/// Menu item ids.
const OPEN: &str = "open";
const BRING_BACK: &str = "bring-back";
const QUIT: &str = "quit";

/// The longest text Windows shows for an icon.
const TOOLTIP: usize = 127;

/// Keeps the web view's engine off the network. Left alone, WebView2 connects
/// to Microsoft seconds after the window opens (docs/decisions/0011).
const BROWSER_ARGS: &str = concat!(
    // The first three are off in every Tauri app, but setting any argument
    // replaces Tauri's own. The last two sign in with the Windows account.
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
    ",msOneAuthWAM,msForceOneAuthWAM",
    " --disable-background-networking",
    // No name but this PC's own, where `tauri dev` serves the page, resolves.
    " --host-resolver-rules=\"MAP * ~NOTFOUND, EXCLUDE localhost\"",
);

fn main() {
    if let Err(error) = run() {
        // There's no console to print it to, and an icon isn't missed soon.
        let text = HSTRING::from(format!("SnipScrub couldn't start: {error}"));
        unsafe { MessageBoxW(None, &text, w!("SnipScrub"), MB_ICONERROR) };
        process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    // If there's another copy, that one opens its window now.
    let Some(only_copy) = OnlyCopy::new()? else {
        return Ok(());
    };
    // If it can't read them, all it could do is take pictures away.
    Reader::new()?;

    let app = tauri::Builder::default().build(tauri::generate_context!())?;
    let tray = Arc::new(add_tray_icon(app.handle())?);
    let handle = app.handle().clone();
    let watch = Watch::start(checker, move |news| {
        // The icon is the main thread's, and the watch can't wait for it.
        let tray = Arc::clone(&tray);
        let _ = handle.run_on_main_thread(move || tray.show(&news));
    })?;
    app.manage(watch);
    let handle = app.handle().clone();
    only_copy.when_another_starts(move || open_window_soon(&handle));

    app.run(|_, event| {
        // Closing the last window asks to exit without a code: stay in the
        // tray instead. Quit calls `exit`, which passes one.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
    Ok(())
}

/// Makes what checks the pictures for the watch.
fn checker() -> impl FnMut(&Picture, &dyn Fn()) -> Outcome {
    let reader = Reader::new();
    move |picture, private| match &reader {
        Ok(reader) => check(reader, picture, private)
            .unwrap_or_else(|error| Outcome::Unsure(error.to_string())),
        Err(error) => Outcome::Unsure(error.to_string()),
    }
}

/// Cleans `picture`. What looks like text but can't be read is painted over
/// too, but only next to something private: in photos, leaves and patterns
/// often look like that.
fn check(
    reader: &Reader,
    picture: &Picture,
    private: &dyn Fn(),
) -> Result<Outcome, Box<dyn Error>> {
    let words = WordList::default();
    let mut cleaned = clean_and_warn(reader, &picture.image()?, &words, private)?;
    if cleaned.findings.is_empty() {
        return Ok(Outcome::Fine);
    }
    burn::paint(&mut cleaned.image, &cleaned.unreadable);
    let hidden = cleaned.findings.len() + cleaned.unreadable.len();
    Ok(Outcome::Clean(Picture::of(&cleaned.image)?, hidden))
}

/// The icon in the notification area, and the menu item that depends on what
/// happened last.
struct Tray<R: Runtime> {
    icon: TrayIcon<R>,
    bring_back: MenuItem<R>,
}

impl<R: Runtime> Tray<R> {
    fn show(&self, news: &News) {
        let _ = self.icon.set_tooltip(Some(tooltip(news)));
        let _ = self.bring_back.set_enabled(*news != News::Over);
    }
}

/// What the icon says when the mouse is over it.
fn tooltip(news: &News) -> String {
    let text = match news {
        News::Hidden(1) => "SnipScrub hid 1 thing in the last screenshot".into(),
        News::Hidden(count) => format!("SnipScrub hid {count} things in the last screenshot"),
        News::TakenOff(why) => {
            format!("SnipScrub couldn't check the last picture, so it's off the clipboard: {why}")
        }
        News::Over => "SnipScrub".into(),
    };
    text.chars().take(TOOLTIP).collect()
}

/// Adds the icon to the notification area. Left-click opens the window;
/// right-click shows the menu.
fn add_tray_icon<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Tray<R>> {
    let open = MenuItem::with_id(app, OPEN, "Open SnipScrub", true, None::<&str>)?;
    let text = "Bring back the original";
    let bring_back = MenuItem::with_id(app, BRING_BACK, text, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &bring_back, &separator, &quit])?;

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip(tooltip(&News::Over))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => open_window_soon(app),
            BRING_BACK => app.state::<Watch>().bring_back(),
            QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_window_soon(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    Ok(Tray {
        icon: tray.build(app)?,
        bring_back,
    })
}

/// Opens the window from another thread: building one inside an event handler
/// can deadlock on Windows (see `WebviewWindowBuilder::new`).
fn open_window_soon<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(error) = open_window(&app) {
            eprintln!("couldn't open the window: {error}");
        }
    });
}

/// Shows the window, creating it if it's closed.
fn open_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(WINDOW) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html".into()))
        .title("SnipScrub")
        .inner_size(440.0, 280.0)
        .resizable(false)
        .maximizable(false)
        .center()
        .additional_browser_args(BROWSER_ARGS)
        // Browsing data stays in memory, never in the web view's folder on disk.
        .incognito(true)
        .build()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use image::{Rgba, RgbaImage};
    use tauri::test::{mock_builder, mock_context, noop_assets};
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontIndirectW,
        DIB_RGB_COLORS, GdiFlush, LOGFONTW, PatBlt, SelectObject, TextOutW, WHITENESS,
    };

    use super::*;
    use crate::apart::apart;
    use crate::clipboard::Open;
    use crate::watch::hidden_window;

    #[test]
    fn opening_twice_keeps_one_window() {
        let app = mock_builder()
            .build(mock_context(noop_assets()))
            .expect("mock app");
        assert!(app.get_webview_window(WINDOW).is_none());

        open_window(app.handle()).expect("first open");
        open_window(app.handle()).expect("second open");

        assert_eq!(app.webview_windows().len(), 1);
        assert!(app.get_webview_window(WINDOW).is_some());
    }

    /// Everything but the icon. Needs ONNX Runtime: run with
    /// `cargo test -p snipscrub-app -- --ignored` and `SNIPSCRUB_ONNXRUNTIME`
    /// set to onnxruntime.dll.
    #[test]
    #[ignore = "needs onnxruntime.dll"]
    fn a_password_on_a_screenshot_is_hidden() {
        apart(|| {
            let (tell, news) = mpsc::channel();
            let tell = move |news| tell.send(news).expect("somebody listens");
            let _watch = Watch::start(checker, tell).expect("a watch");
            let screenshot = screenshot(&["Deploy at 5 pm", "password: hunter2-prod"]);
            let window = hidden_window().expect("a window");
            let picture = Picture::of(&screenshot).expect("a picture");
            Open::by(window).put(&picture).expect("a copy");
            let news = news.recv_timeout(Duration::from_secs(30));
            assert_eq!(news, Ok(News::Hidden(1)));

            let picture = Open::by(window).picture().expect("a picture");
            let clean = picture.image().expect("pixels");
            let changed = |(before, after): &(&Rgba<u8>, &Rgba<u8>)| before != after;
            let changed = screenshot.pixels().zip(clean.pixels()).filter(changed);
            let mut painted = 0;
            for (_, after) in changed {
                assert_eq!(*after, burn::COLOR);
                painted += 1;
            }
            assert!(painted > 1000, "{painted} pixels");
        });
    }

    /// A white page with these lines of text on it.
    fn screenshot(lines: &[&str]) -> RgbaImage {
        const SIZE: (i32, i32) = (700, 200);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = SIZE.0;
        // From the top down
        info.bmiHeader.biHeight = -SIZE.1;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut pixels = std::ptr::null_mut();
        let pixels = unsafe {
            let page = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0);
            SelectObject(page, bitmap.expect("a bitmap").into());
            let _ = PatBlt(page, 0, 0, SIZE.0, SIZE.1, WHITENESS);
            let mut font = LOGFONTW {
                lfHeight: -24,
                ..Default::default()
            };
            let name = "Consolas".encode_utf16();
            font.lfFaceName
                .iter_mut()
                .zip(name)
                .for_each(|(to, c)| *to = c);
            SelectObject(page, CreateFontIndirectW(&font).into());
            for (line, y) in lines.iter().zip((40..).step_by(60)) {
                let text: Vec<u16> = line.encode_utf16().collect();
                let _ = TextOutW(page, 40, y, &text);
            }
            let _ = GdiFlush();
            std::slice::from_raw_parts(pixels.cast::<[u8; 4]>(), (SIZE.0 * SIZE.1) as usize)
        };
        RgbaImage::from_fn(SIZE.0 as u32, SIZE.1 as u32, |x, y| {
            let [blue, green, red, _] = pixels[(y as i32 * SIZE.0) as usize + x as usize];
            Rgba([red, green, blue, 255])
        })
    }
}
