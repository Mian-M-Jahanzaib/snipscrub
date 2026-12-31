//! The web view's engine. Left alone, it reports its crashes to Microsoft, and
//! a report can hold what the window showed. This one leaves the reports on
//! this PC, where they're deleted (docs/decisions/0011).

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use tauri_windows::core::{HSTRING, Interface, PCWSTR, PWSTR};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2_11,
    ICoreWebView2ContextMenuRequestedEventArgs, ICoreWebView2Environment,
    ICoreWebView2Environment5, ICoreWebView2Environment11, ICoreWebView2EnvironmentOptions,
};
use webview2_com::{
    BrowserProcessExitedEventHandler, ContextMenuRequestedEventHandler,
    CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler,
    ProcessFailedEventHandler, take_pwstr,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

/// Keeps the engine off the network. Left alone, WebView2 connects to
/// Microsoft seconds after the window opens (docs/decisions/0011).
const ARGUMENTS: &str = concat!(
    // The first three are off in every Tauri app, but setting any argument
    // replaces Tauri's own. The last two sign in with the Windows account.
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
    ",msOneAuthWAM,msForceOneAuthWAM",
    " --disable-background-networking",
    // No name but this PC's own, where `tauri dev` serves the page, resolves.
    " --host-resolver-rules=\"MAP * ~NOTFOUND, EXCLUDE localhost\"",
);

/// All that the menu of a text box is for. The engine would also share the
/// page, print it, and take dictation (docs/decisions/0023).
const MENU: &[&str] = &[
    "undo",
    "redo",
    "cut",
    "copy",
    "paste",
    "pasteAndMatchStyle",
    "selectAll",
];

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

/// An engine for one window. It's the main thread's.
pub struct Engine {
    pub environment: ICoreWebView2Environment,
    pub reports: Reports,
}

/// Other threads only pass it on, as Tauri does with a window's settings.
unsafe impl Send for Engine {}

impl Engine {
    /// Makes one that keeps its files in `folder`, and gives it to `done`.
    /// Only the main thread can, and `done` waits for its next messages.
    pub fn make(folder: &Path, done: impl FnOnce(Result<Self>) + 'static) -> Result<()> {
        let options = CoreWebView2EnvironmentOptions::default();
        unsafe {
            // Fails if the thread has done it before, and that's fine too.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            options.set_additional_browser_arguments(ARGUMENTS.into());
            options.set_is_custom_crash_reporting_enabled(true);
        }
        let made = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |error, environment| {
                let engine = error.map_err(Into::into).and_then(|()| {
                    Self::new(environment.ok_or("WebView2 gave no reason why it didn't start")?)
                });
                done(engine);
                Ok(())
            },
        ));
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(folder),
                &ICoreWebView2EnvironmentOptions::from(options),
                &made,
            )?;
        }
        Ok(())
    }

    fn new(environment: ICoreWebView2Environment) -> Result<Self> {
        let mut folder = PWSTR::null();
        let newer: ICoreWebView2Environment11 = environment.cast()?;
        unsafe { newer.FailureReportFolderPath(&mut folder)? };
        let reports = Reports(take_pwstr(folder).into());
        // There may be some from the last time, if the app ended too.
        reports.delete();
        reports.delete_at_the_end(&environment)?;
        Ok(Self {
            environment,
            reports,
        })
    }
}

/// The folder where the engine leaves its crash reports.
#[derive(Clone)]
pub struct Reports(PathBuf);

impl Reports {
    /// Deletes what's left when one of the processes behind `view` crashes, and
    /// calls `gone` if the page went with it. The others are started again.
    pub fn delete_new_ones(self, view: &ICoreWebView2, gone: impl Fn() + 'static) -> Result<()> {
        let failed = ProcessFailedEventHandler::create(Box::new(move |_, crash| {
            self.delete();
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
            if let Some(crash) = crash {
                unsafe { crash.ProcessFailedKind(&mut kind)? };
            }
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
            {
                gone();
            }
            Ok(())
        }));
        unsafe { view.add_ProcessFailed(&failed, &mut 0)? };
        Ok(())
    }

    /// Deletes them once more when all of the engine's processes are gone.
    fn delete_at_the_end(&self, environment: &ICoreWebView2Environment) -> Result<()> {
        let environment: ICoreWebView2Environment5 = environment.cast()?;
        let reports = self.clone();
        // Nobody would be told if the environment were gone by then.
        let mut kept = Some(environment.clone());
        let gone = BrowserProcessExitedEventHandler::create(Box::new(move |_, _| {
            reports.delete();
            drop(kept.take());
            Ok(())
        }));
        unsafe { environment.add_BrowserProcessExited(&gone, &mut 0)? };
        Ok(())
    }

    /// Deletes all there are. What Windows won't let go of yet has to wait for
    /// the next time.
    fn delete(&self) {
        for entry in fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Leaves only the usual things to do with text in the menus of `view`.
pub fn shorten_menus(view: &ICoreWebView2) -> Result<()> {
    let view: ICoreWebView2_11 = view.cast()?;
    let opened = ContextMenuRequestedEventHandler::create(Box::new(|_, menu| {
        let Some(menu) = menu else { return Ok(()) };
        // Rather no menu than a long one
        shorten(&menu).or_else(|_| unsafe { menu.SetHandled(true) })
    }));
    unsafe { view.add_ContextMenuRequested(&opened, &mut 0)? };
    Ok(())
}

fn shorten(menu: &ICoreWebView2ContextMenuRequestedEventArgs) -> tauri_windows::core::Result<()> {
    unsafe {
        let items = menu.MenuItems()?;
        let mut count = 0;
        items.Count(&mut count)?;
        for place in (0..count).rev() {
            let mut name = PWSTR::null();
            items.GetValueAtIndex(place)?.Name(&mut name)?;
            if !MENU.contains(&take_pwstr(name).as_str()) {
                items.RemoveValueAtIndex(place)?;
            }
        }
    }
    Ok(())
}
