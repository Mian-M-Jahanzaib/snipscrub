//! Tells whether the user has deleted a file, or only moved it or given it
//! another name (docs/decisions/0041).

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_DESCRIPTOR,
    FILE_ID_DESCRIPTOR_0, FILE_NAME_NORMALIZED, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FileIdType, GetFileInformationByHandle, GetFinalPathNameByHandleW,
    OpenFileById,
};
use windows::core::Owned;

/// Windows' longest path
const LONGEST: usize = 32_768;

/// Windows' folders for what was deleted: the Recycle Bin, and the one where a
/// file waits until no program has it open anymore.
const GONE: [&str; 2] = ["$Recycle.Bin", "$Extend"];

/// A file, wherever it is on its drive, and whatever it's called.
#[derive(Debug)]
pub struct Track {
    /// A folder on the same drive
    folder: PathBuf,
    /// Its number there
    file: i64,
}

impl Track {
    /// `None` if there's no such file, or if its drive can't find files by their
    /// number.
    pub fn of(file: &Path) -> Option<Self> {
        let folder = file.parent()?.to_owned();
        let file = open(file).ok()?;
        let mut about = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut about) }.ok()?;
        let file = i64::from(about.nFileIndexHigh) << 32 | i64::from(about.nFileIndexLow);
        let track = Self { folder, file };
        track.place().is_some().then_some(track)
    }

    /// Whether it's gone, or in the Recycle Bin.
    pub fn is_deleted(&self) -> bool {
        self.place().is_none_or(|place| {
            let mut folders = place.components().map(|folder| folder.as_os_str());
            folders.any(|folder| GONE.iter().any(|gone| folder.eq_ignore_ascii_case(gone)))
        })
    }

    /// Where it is now.
    fn place(&self) -> Option<PathBuf> {
        let folder = open(&self.folder).ok()?;
        let file = FILE_ID_DESCRIPTOR {
            dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32,
            Type: FileIdType,
            Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: self.file },
        };
        let others_may = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        let mut path = vec![0; LONGEST];
        let length = unsafe {
            let folder = HANDLE(folder.as_raw_handle());
            let file = OpenFileById(folder, &file, 0, others_may, None, Default::default()).ok()?;
            GetFinalPathNameByHandleW(*Owned::new(file), &mut path, FILE_NAME_NORMALIZED)
        };
        let path = path
            .get(..length as usize)
            .filter(|path| !path.is_empty())?;
        Some(OsString::from_wide(path).into())
    }
}

/// Opens a file or a folder only to ask about it. That doesn't fetch one that's
/// kept in the cloud, and nobody else has to wait.
fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::*;
    use crate::recycle::Binned;

    #[test]
    fn a_file_with_another_name_or_place_is_not_deleted() {
        let folder = env::temp_dir().join(format!("snipscrub-track-{}", process::id()));
        fs::create_dir_all(folder.join("another")).unwrap();
        let (file, moved) = (folder.join("1.png"), folder.join("another").join("2.png"));
        assert!(Track::of(&file).is_none());
        fs::write(&file, "1").unwrap();
        let track = Track::of(&file).unwrap();
        assert!(!track.is_deleted());
        fs::rename(&file, &moved).unwrap();
        // That's another file.
        fs::write(&file, "2").unwrap();
        assert!(!track.is_deleted());

        let binned = Binned::put(&moved).unwrap();
        assert!(track.is_deleted());
        binned.take_out(&moved).unwrap();
        let track = Track::of(&moved).unwrap();
        assert!(!track.is_deleted());
        // Another program may still have it open.
        let reader = File::open(&moved).unwrap();
        fs::remove_file(&moved).unwrap();
        assert!(track.is_deleted());
        drop(reader);
        assert!(track.is_deleted());
        fs::remove_dir_all(&folder).unwrap();
        assert!(track.is_deleted());
    }
}
