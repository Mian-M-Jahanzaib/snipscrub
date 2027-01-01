//! What the window says about the app itself, and the web pages it links to. Those open
//! in the user's browser, and only on a click: the app never goes online, not even to
//! look for a newer version (docs/decisions/0044).

use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use tauri::command;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

use crate::autostart;

const DAY: u64 = 24 * 60 * 60;
/// After this many days, there's most likely a newer version.
const OLD: u64 = 90;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    version: &'static str,
    /// Then Windows gets newer versions by itself.
    from_store: bool,
    is_old: bool,
}

#[command]
pub fn about() -> About {
    let from_store = autostart::is_package();
    // The build script wrote that down.
    let built = env!("SNIPSCRUB_BUILT").parse().unwrap_or(u64::MAX);
    let today = UNIX_EPOCH.elapsed().map_or(0, |time| time.as_secs() / DAY);
    About {
        version: env!("CARGO_PKG_VERSION"),
        from_store,
        is_old: !from_store && is_old(built, today),
    }
}

/// Both are days since 1970.
fn is_old(built: u64, today: u64) -> bool {
    today.saturating_sub(built) > OLD
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Page {
    Newest,
    Mistake,
}

impl Page {
    /// Nothing is ever added to these, so nothing from a screenshot can get out with them.
    fn address(self) -> &'static str {
        match self {
            Self::Newest => "https://github.com/Mian-M-Jahanzaib/snipscrub/releases/latest",
            Self::Mistake => {
                "https://github.com/Mian-M-Jahanzaib/snipscrub/blob/main/docs/report-a-mistake.md"
            }
        }
    }
}

/// Opens a page in the user's browser.
#[command]
pub fn open_page(page: Page) -> Result<(), String> {
    let address = HSTRING::from(page.address());
    let done = unsafe { ShellExecuteW(None, w!("open"), &address, None, None, SW_SHOWNORMAL) };
    // Up to 32, it's an error's number.
    if done.0 as usize <= 32 {
        return Err(format!(
            "Windows couldn't open {} in a browser",
            page.address()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_gets_old() {
        assert!(!is_old(20_000, 20_000));
        assert!(!is_old(20_000, 20_090));
        assert!(is_old(20_000, 20_091));
        // A clock that's wrong, or a build that doesn't know its day
        assert!(!is_old(20_000, 19_000));
        assert!(!is_old(u64::MAX, 20_000));
    }

    #[test]
    fn this_build_knows_its_day() {
        assert!(!about().is_old);
        assert!(env!("SNIPSCRUB_BUILT").parse::<u64>().unwrap() > 20_000);
    }
}
