//! The icon in the notification area, and its menu.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use crate::watch::{News, Place, Watch};
use crate::{icon, window};

/// What Tauri knows the icon by.
const ICON: &str = "main";

/// Menu item ids.
const OPEN: &str = "open";
const BRING_BACK: &str = "bring-back";
const QUIT: &str = "quit";

/// The longest text Windows shows for an icon.
const TOOLTIP: usize = 127;

/// What changes about the icon in the notification area. The icon itself is
/// Tauri's alone: it only takes it away at the end if nobody else has it, and
/// Windows 10 would go on showing it.
pub struct Tray<R: Runtime> {
    app: AppHandle<R>,
    /// The menu item that depends on what happened last
    bring_back: MenuItem<R>,
}

impl<R: Runtime> Tray<R> {
    /// Adds the icon. Left-click opens the window; right-click shows the menu.
    pub fn new(app: &AppHandle<R>) -> tauri::Result<Self> {
        let open = MenuItem::with_id(app, OPEN, "Open SnipScrub", true, None::<&str>)?;
        let text = "Bring back the original";
        let bring_back = MenuItem::with_id(app, BRING_BACK, text, false, None::<&str>)?;
        let quit = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
        let separator = PredefinedMenuItem::separator(app)?;
        let menu = Menu::with_items(app, &[&open, &bring_back, &separator, &quit])?;

        let mut tray = TrayIconBuilder::with_id(ICON)
            .tooltip(tooltip(&News::Over))
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| match event.id().as_ref() {
                OPEN => window::open_soon(app),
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
                    window::open_soon(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
        let tray = tray.build(app)?;
        if let Ok(icon) = icon::for_tray() {
            tray.with_inner_tray_icon(|tray| tray.set_icon(Some(icon)).is_ok())?;
        }
        Ok(Self {
            app: app.clone(),
            bring_back,
        })
    }

    pub fn show(&self, news: &News) {
        if let Some(icon) = self.app.tray_by_id(ICON) {
            let _ = icon.set_tooltip(Some(tooltip(news)));
        }
        let is_away = matches!(news.place(), Place::Memory | Place::Away) && *news != News::Over;
        let _ = self.bring_back.set_enabled(is_away);
    }
}

/// The same as the menu's Quit, for the window's page: an icon among many, or
/// behind an arrow, isn't easy to find.
#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

/// The window behind the icon, as a number. Nobody sees it, and it's there as
/// long as the app runs.
pub fn window<R: Runtime>(app: &AppHandle<R>) -> window::Result<isize> {
    let icon = app.tray_by_id(ICON).ok_or("there's no icon")?;
    Ok(icon.with_inner_tray_icon(|icon| icon.window_handle() as isize)?)
}

/// What the icon says when the mouse is over it.
fn tooltip(news: &News) -> String {
    let text = match news {
        News::Hidden(1) | News::Cleaned(1) => "SnipScrub hid 1 thing in the last screenshot".into(),
        News::Hidden(count) | News::Cleaned(count) => {
            format!("SnipScrub hid {count} things in the last screenshot")
        }
        News::Stays(why) => {
            format!("SnipScrub couldn't replace the last screenshot that was saved: {why}")
        }
        News::TakenOff(why) => {
            format!("SnipScrub couldn't check the last picture, so it's off the clipboard: {why}")
        }
        News::Found(1) | News::Saved(Ok(1)) => {
            "SnipScrub found 1 private thing in the last screenshot".into()
        }
        News::Found(count) | News::Saved(Ok(count)) => {
            format!("SnipScrub found {count} private things in the last screenshot")
        }
        News::Unsure(why) | News::Saved(Err(why)) => {
            format!("SnipScrub couldn't check the last picture: {why}")
        }
        News::Fine => "SnipScrub found nothing private in the last screenshot".into(),
        News::Back(_) | News::Over | News::Deleted => "SnipScrub".into(),
    };
    text.chars().take(TOOLTIP).collect()
}
