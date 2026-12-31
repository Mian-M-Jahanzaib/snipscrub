//! Saves clean pictures to a folder of their own. Everything in it can be
//! shared (docs/decisions/0022).

use std::error::Error;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, io};

use tauri::{AppHandle, Manager};
use windows::Win32::System::SystemInformation::GetLocalTime;

/// The folder's name, in the user's `Pictures`.
const FOLDER: &str = "SnipScrub";

/// Saves `png` under a new name, and returns where.
pub fn save(app: &AppHandle, png: &[u8]) -> Result<PathBuf, Box<dyn Error>> {
    let folder = app.path().picture_dir()?.join(FOLDER);
    let now = unsafe { GetLocalTime() };
    // As Windows names its own.
    let name = format!(
        "Screenshot {}-{:02}-{:02} {:02}{:02}{:02}",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond
    );
    Ok(save_in(&folder, &name, png)?)
}

/// Saves `png` in `folder` as `name`, with a number if there's one already.
fn save_in(folder: &Path, name: &str, png: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    for number in 1.. {
        let path = folder.join(match number {
            1 => format!("{name}.png"),
            _ => format!("{name} ({number}).png"),
        });
        match File::create_new(&path) {
            Ok(mut file) => {
                return match file.write_all(png) {
                    Ok(()) => Ok(path),
                    Err(error) => {
                        drop(file);
                        let _ = fs::remove_file(&path);
                        Err(error)
                    }
                };
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    unreachable!("there's always another number")
}

/// Opens the folder `file` is in, with the file selected.
pub fn show(file: &Path) -> io::Result<()> {
    // It wants its quotes in a place of its own choosing.
    explore(&format!("/select,\"{}\"", file.display()))
}

/// Opens the Recycle Bin.
pub fn show_bin() -> io::Result<()> {
    explore("shell:RecycleBinFolder")
}

fn explore(what: &str) -> io::Result<()> {
    let windows = env::var_os("windir").ok_or(ErrorKind::NotFound)?;
    let explorer = Path::new(&windows).join("explorer.exe");
    Command::new(explorer).raw_arg(what).spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::process;

    use super::*;

    #[test]
    fn nothing_is_overwritten() {
        let folder = env::temp_dir().join(format!("snipscrub-{}", process::id()));
        let first = save_in(&folder, "a", b"1").unwrap();
        let second = save_in(&folder, "a", b"2").unwrap();
        assert_eq!(first, folder.join("a.png"));
        assert_eq!(second, folder.join("a (2).png"));
        assert_eq!(fs::read(first).unwrap(), b"1");
        assert_eq!(fs::read(second).unwrap(), b"2");
        fs::remove_dir_all(folder).unwrap();
    }
}
