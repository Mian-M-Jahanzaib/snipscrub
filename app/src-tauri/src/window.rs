//! The app's window: a web view that's only there while it's open
//! (docs/decisions/0011).

use std::error::Error;
use std::sync::{Mutex, mpsc};
use std::thread;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

use crate::engine::{Engine, shorten_menus};

/// What Tauri knows the window by.
pub const NAME: &str = "main";

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

/// Opens the window from another thread: building one inside an event handler
/// can deadlock on Windows (see `WebviewWindowBuilder::new`).
pub fn open_soon<R: Runtime>(app: &AppHandle<R>) {
    // A double click asks for it twice.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let app = app.clone();
    thread::spawn(move || {
        let _turn = ONE_AT_A_TIME.lock();
        if let Err(error) = open(&app) {
            crate::complain(&format!("SnipScrub couldn't open its window: {error}"));
        }
    });
}

/// Shows the window, and makes one if there's none.
fn open<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    if show(app)? {
        return Ok(());
    }
    let Engine {
        environment,
        reports,
    } = engine(app)?;
    let window = WebviewWindowBuilder::new(app, NAME, WebviewUrl::App("index.html".into()))
        .title("SnipScrub")
        .inner_size(1000.0, 640.0)
        .min_inner_size(560.0, 360.0)
        .center()
        // Until its page is there, it would be a white flash.
        .visible(false)
        .on_page_load(|window, page| {
            if page.event() == PageLoadEvent::Finished {
                let _ = show(window.app_handle());
            }
        })
        // No printing, no reloading, no search bar.
        .browser_accelerator_keys(false)
        // The engine doesn't remember what's typed.
        .general_autofill_enabled(false)
        .with_environment(environment)
        // Browsing data stays in memory, never in the web view's folder on disk.
        .incognito(true)
        .build()?;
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
