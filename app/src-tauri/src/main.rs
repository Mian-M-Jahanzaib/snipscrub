//! The SnipScrub tray app.
//!
//! It starts with no window, except for the first time, only an icon in the
//! notification area, and watches the clipboard: a screenshot copied there with
//! something private in it is swapped for a clean one. A small notice says so,
//! and so does the icon. The icon's menu brings the original back, opens a window
//! that shows what was hidden, or quits. Closing a window destroys its web view,
//! so the app idles without one.

// Release builds run without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
#[cfg(test)]
mod apart;
mod autostart;
mod check;
mod clipboard;
mod elsewhere;
mod engine;
mod files;
mod icon;
mod marks;
mod names;
mod notice;
mod only_copy;
mod promise;
mod recycle;
mod replace;
mod review;
mod save;
mod saved;
mod settings;
mod track;
mod tray;
mod watch;
mod window;

use std::error::Error;
use std::process;
use std::sync::Arc;

use snipscrub_core::read::Reader;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent, Wry, generate_handler};
use windows::Win32::System::ErrorReporting::{WER_FAULT_REPORTING_FLAG_NOHEAP, WerSetFlags};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
use windows::core::{HSTRING, w};

use files::{Files, Rules};
use only_copy::OnlyCopy;
use review::{PageNews, Review};
use settings::Store;
use tray::Tray;
use watch::{LIMITS, News, Watch};

fn main() {
    if let Err(error) = run() {
        // Otherwise nobody knows: an icon isn't missed soon.
        complain(&format!("SnipScrub couldn't start: {error}"));
        process::exit(1);
    }
}

/// Shows an error: there's no console to print it to.
fn complain(error: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(error), w!("SnipScrub"), MB_ICONERROR) };
}

fn run() -> Result<(), Box<dyn Error>> {
    // The app keeps copied pictures in its memory. If it crashes, Windows may
    // send a report to Microsoft, which mustn't hold them.
    unsafe { WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP)? };
    // If there's another copy, that one opens its window now.
    let Some(only_copy) = OnlyCopy::new()? else {
        return Ok(());
    };
    // If it can't read them, all it could do is take pictures away.
    Reader::new()?;

    let app = tauri::Builder::default()
        .manage(Review::default())
        .invoke_handler(generate_handler![
            review::last_picture,
            review::copy_example,
            review::pixels,
            review::copy_picture,
            review::save_picture,
            review::show_saved,
            review::elsewhere,
            review::show_original,
            review::replace_original,
            settings::settings,
            settings::change_settings,
            autostart::autostart,
            autostart::change_autostart,
            about::about,
            about::open_page,
            tray::quit,
            notice::notice,
            notice::reply,
        ])
        .build(tauri::generate_context!())?;
    let folder = app.path().app_local_data_dir()?;
    let settings = folder.join("settings.json");
    let first_start = !settings.try_exists()?;
    let store = Arc::new(Store::open(settings)?);
    if first_start {
        // From now on, there's that file.
        let _ = store.change(|_| ());
    }
    autostart::begin(&store, first_start);
    app.manage(Arc::clone(&store));
    let (watch, files) = watch(app.handle().clone(), store)?;
    app.manage(watch);
    app.manage(files);
    // After the watch, as this waits for the taskbar. That can take a while when
    // the user has just signed in.
    app.manage(Tray::new(app.handle())?);
    let (starting, quitting) = (app.handle().clone(), app.handle().clone());
    only_copy.listen(
        move || window::open_soon(&starting),
        move || quitting.exit(0),
    );
    if first_start {
        // Otherwise nobody knows that it runs now, and what it's for.
        window::open_soon(app.handle());
    }

    app.run(|app, event| match event {
        // Closing the last window asks to exit without a code: stay in the
        // tray instead. Quit calls `exit`, which passes one.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } if label == window::NAME => app.state::<Review>().end(),
        _ => {}
    });
    Ok(())
}

/// Starts the watch on the clipboard, and what looks after saved screenshots.
/// They tell the icon and the window once the app runs.
fn watch(app: AppHandle, store: Arc<Store>) -> Result<(Watch, Files), Box<dyn Error>> {
    let (keeping, asking) = (Arc::clone(&store), Arc::clone(&store));
    let forgetting = Arc::clone(&store);
    let asks_first = move || asking.asks_first();
    let checker = move || {
        let store = Arc::clone(&store);
        check::checker(move || store.words())
    };
    let (files, waiting) = Files::new(elsewhere::screenshots);
    let (telling, page) = (files.clone(), app.clone());
    let tell = move |number, news: News| {
        telling.look();
        // The icon is the main thread's, and the watch can't wait for it.
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            handle.state::<Tray<Wry>>().show(&news);
            let place = news.place();
            let _ = handle.emit_to(window::NAME, "news", PageNews { number, place });
            match news {
                // The window is how the app asks.
                News::Found(_) | News::Unsure(_) => window::open_soon(&handle),
                News::Hidden(_)
                | News::TakenOff(_)
                | News::Saved(_)
                | News::Cleaned(_)
                | News::Stays(_) => notice::open_soon(&handle),
                News::Fine | News::Back(_) | News::Over | News::Deleted => notice::close(&handle),
            }
        });
    };
    let watch = Watch::start(LIMITS, asks_first.clone(), checker.clone(), tell)?;
    let rules = Rules {
        keep: Box::new(move || keeping.keep()),
        asks_first: Box::new(asks_first),
        forgets: Box::new(move || forgetting.forgets_deleted()),
        tell: Box::new(move || {
            let _ = page.emit_to(window::NAME, "files", ());
        }),
        limit: LIMITS.check,
    };
    waiting.start(&files, watch.clone(), checker, rules);
    saved::start(files.clone());
    Ok((watch, files))
}
