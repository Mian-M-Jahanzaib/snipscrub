//! The app's windows: web views that are only there while they're open
//! (docs/decisions/0011).

use std::error::Error;
use std::sync::{Mutex, mpsc};
use std::thread;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::engine::{Engine, shorten_menus};
use crate::{icon, notice};

/// What Tauri knows the window by that shows the last picture.
pub const NAME: &str = "main";

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
type Builder<'a, R> = WebviewWindowBuilder<'a, R, AppHandle<R>>;

/// Opens the window that shows the last picture.
pub fn open_soon<R: Runtime>(app: &AppHandle<R>) {
    soon(app, |app| {
        if let Err(error) = open(app) {
            crate::complain(&format!("SnipScrub couldn't open its window: {error}"));
        }
    });
}

/// Has another thread do something with the windows: building one inside an
/// event handler can deadlock on Windows (see `WebviewWindowBuilder::new`).
pub fn soon<R: Runtime>(app: &AppHandle<R>, act: impl FnOnce(&AppHandle<R>) + Send + 'static) {
    // A double click asks for a window twice.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let app = app.clone();
    thread::spawn(move || {
        let _turn = ONE_AT_A_TIME.lock();
        act(&app);
    });
}

/// Shows the window, and makes one if there's none.
fn open<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    if !show(app)? {
        make(app, NAME, "index.html", |window| {
            window
                .title("SnipScrub")
                .inner_size(1000.0, 640.0)
                .min_inner_size(560.0, 360.0)
                .center()
                .on_page_load(|window, page| {
                    if page.event() == PageLoadEvent::Finished {
                        let _ = show(window.app_handle());
                    }
                })
        })?;
    }
    // This one says the same, and more.
    notice::close(app);
    Ok(())
}

/// Makes a window with a page of the app in it. `dress` says what it looks
/// like. Until its page is there, it would be a white flash, so it's hidden.
pub fn make<R: Runtime>(
    app: &AppHandle<R>,
    name: &str,
    page: &str,
    dress: impl FnOnce(Builder<R>) -> Builder<R>,
) -> Result<()> {
    let Engine {
        environment,
        reports,
    } = engine(app)?;
    let window = WebviewWindowBuilder::new(app, name, WebviewUrl::App(page.into()))
        .visible(false)
        // No printing, no reloading, no search bar.
        .browser_accelerator_keys(false)
        // The engine doesn't remember what's typed.
        .general_autofill_enabled(false)
        .with_environment(environment)
        // Browsing data stays in memory, never in the web view's folder on disk.
        .incognito(true);
    let window = dress(window).build()?;
    let _ = icon::give(&window);
    let moved = window.clone();
    window.on_window_event(move |event| {
        // To a screen where everything has another size
        if let WindowEvent::ScaleFactorChanged { .. } = event {
            let _ = icon::give(&moved);
        }
    });
    let empty = window.clone();
    window.with_webview(move |view| {
        if let Ok(view) = unsafe { view.controller().CoreWebView2() } {
            let _ = shorten_menus(&view);
            let _ = reports.delete_new_ones(&view, move || {
                let _ = empty.destroy();
            });
        }
    })?;
    Ok(())
}

/// Brings the window to the front, if there's one.
fn show<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<bool> {
    let Some(window) = app.get_webview_window(NAME) else {
        return Ok(false);
    };
    window.unminimize()?;
    window.show()?;
    window.set_focus()?;
    Ok(true)
}

/// Whether the user looks at the window right now.
pub fn is_in_front<R: Runtime>(app: &AppHandle<R>) -> bool {
    // Tauri would say no if the focus is in its web view.
    let window = app.get_webview_window(NAME);
    let window = window.and_then(|window| window.hwnd().ok());
    window.is_some_and(|window| window.0 == unsafe { GetForegroundWindow() }.0)
}

/// Has the main thread make an engine, and waits for it.
fn engine<R: Runtime>(app: &AppHandle<R>) -> Result<Engine> {
    let folder = app.path().app_local_data_dir()?;
    let (done, engine) = mpsc::channel();
    app.run_on_main_thread(move || {
        let failed = done.clone();
        let made = Engine::make(&folder, move |engine| {
            let _ = done.send(engine);
        });
        if let Err(error) = made {
            let _ = failed.send(Err(error));
        }
    })?;
    engine.recv()?
}

#[cfg(test)]
mod tests {
    use tauri::test::{mock_builder, mock_context, noop_assets};

    use super::*;

    #[test]
    fn a_window_is_shown_again_and_not_made_twice() {
        let app = mock_builder()
            .build(mock_context(noop_assets()))
            .expect("a mock app");
        assert!(!show(app.handle()).unwrap());
        WebviewWindowBuilder::new(&app, NAME, WebviewUrl::default())
            .build()
            .unwrap();
        assert!(show(app.handle()).unwrap());
        assert_eq!(app.webview_windows().len(), 1);
    }
}
