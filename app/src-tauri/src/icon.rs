//! The app's icon, in the sizes Windows shows it in. Tauri only takes the first picture
//! in the icon's file, and Windows would stretch that one until it's blurry.

use std::sync::Mutex;

use tauri::{Runtime, WebviewWindow};
use tray_icon::{BadIcon, Icon};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{
    ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON, SM_CXSMICON,
    SendMessageW, WM_SETICON,
};
use windows::core::PCWSTR;

use crate::window::Result;

/// What Tauri's build script calls the icon in the program.
const ID: u16 = 32512;

/// The icon for the notification area.
pub fn for_tray() -> std::result::Result<Icon, BadIcon> {
    Icon::from_resource(ID, None)
}

/// Gives a window its icons: a small one for the title bar, and a big one for the taskbar.
pub fn give<R: Runtime>(window: &WebviewWindow<R>) -> Result<()> {
    let window = HWND(window.hwnd()?.0);
    for (kind, width) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
        let size = unsafe { GetSystemMetricsForDpi(width, GetDpiForWindow(window)) };
        let (kind, icon) = (WPARAM(kind as usize), LPARAM(of_size(size)?));
        unsafe { SendMessageW(window, WM_SETICON, Some(kind), Some(icon)) };
    }
    Ok(())
}

/// Loads the icon for a place of `size` x `size` pixels. Each is only loaded once, as a
/// window doesn't say when it's done with it.
fn of_size(size: i32) -> Result<isize> {
    static LOADED: Mutex<Vec<(i32, isize)>> = Mutex::new(Vec::new());
    let mut loaded = LOADED.lock().map_err(|error| error.to_string())?;
    if let Some((_, icon)) = loaded.iter().find(|(known, _)| *known == size) {
        return Ok(*icon);
    }
    let icon = unsafe {
        let program = GetModuleHandleW(None)?;
        let name = PCWSTR(ID as *const u16);
        LoadImageW(
            Some(program.into()),
            name,
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        )?
    };
    loaded.push((size, icon.0 as isize));
    Ok(icon.0 as isize)
}
