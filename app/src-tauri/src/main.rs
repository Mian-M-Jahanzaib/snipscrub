//! The SnipScrub tray app.
//!
//! It starts with no window, only an icon in the notification area. The icon's
//! menu opens a window (a placeholder for the review window) or quits. Closing
//! the window destroys its web view, so the app idles without one.
//!
//! The pipeline isn't called yet: the clipboard listener and auto-hide come
//! in M3 (see `docs/plan.md`).

// Release builds run without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Built in, but not called yet.
use snipscrub_core as _;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, Runtime, WebviewUrl, WebviewWindowBuilder};

/// The label Tauri knows the window by.
const WINDOW: &str = "main";

/// Menu item ids.
const OPEN: &str = "open";
const QUIT: &str = "quit";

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
    let app = tauri::Builder::default()
        .setup(|app| {
            add_tray_icon(app.handle())?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("SnipScrub couldn't start");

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
}

/// Adds the icon to the notification area. Left-click opens the window;
/// right-click shows the menu.
fn add_tray_icon<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN, "Open SnipScrub", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &separator, &quit])?;

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("SnipScrub")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => open_window_soon(app),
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
    tray.build(app)?;
    Ok(())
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
    use super::*;
    use tauri::test::{mock_builder, mock_context, noop_assets};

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
}
