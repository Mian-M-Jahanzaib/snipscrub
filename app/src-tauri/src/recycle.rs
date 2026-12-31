//! Windows' Recycle Bin: puts a file there, and takes the same one out again.
//! What else is in there is never looked at (docs/decisions/0032).

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::{slice, thread};

use windows::Win32::Foundation::{E_ABORT, E_FAIL};
use windows::Win32::Storage::FileSystem::DELETE;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    FOF_NO_UI, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation, IFileOperation,
    IFileOperationProgressSink, IFileOperationProgressSink_Impl, ILGetSize, IShellItem,
    SHCreateItemFromIDList, SHCreateItemFromParsingName, SHGetIDListFromObject, SIGDN_FILESYSPATH,
    TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{Error, HRESULT, HSTRING, PCWSTR, Ref, Result, implement};

/// A file in the Recycle Bin.
#[derive(Debug)]
pub struct Binned {
    /// What Windows knows it by: the bytes of an `ITEMIDLIST`.
    id: Vec<u8>,
    path: PathBuf,
}

impl Binned {
    /// Puts `file` there. If its drive has no Recycle Bin, that's an error, and
    /// the file stays.
    pub fn put(file: &Path) -> io::Result<Self> {
        // Otherwise, whether another program has it open is hard to tell from
        // the error.
        File::options().access_mode(DELETE.0).open(file)?;
        let file = HSTRING::from(file);
        let binned = with_shell(move || unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&file, None)?;
            let (tell, binned) = mpsc::channel();
            let sink = IFileOperationProgressSink::from(Sink(tell));
            let work: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            work.SetOperationFlags(FOF_NO_UI | FOFX_EARLYFAILURE | FOFX_RECYCLEONDELETE)?;
            work.DeleteItem(&item, &sink)?;
            work.PerformOperations()?;
            binned.try_recv().map_err(|_| Error::from(E_FAIL))
        });
        binned.map_err(|error| match error.raw_os_error() {
            Some(code) if code == E_ABORT.0 => io::Error::other("its drive has no Recycle Bin"),
            _ => error,
        })
    }

    /// Whether it's still there. The user may have emptied the Recycle Bin.
    pub fn is_there(&self) -> bool {
        self.path.exists()
    }

    /// Puts it in place of `file`, which isn't there anymore.
    pub fn take_out(&self, file: &Path) -> io::Result<()> {
        if !self.is_there() {
            return Err(ErrorKind::NotFound.into());
        }
        let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
            return Err(ErrorKind::InvalidInput.into());
        };
        let (folder, name) = (HSTRING::from(folder), HSTRING::from(name));
        let id = self.id.clone();
        with_shell(move || unsafe {
            let item: IShellItem = SHCreateItemFromIDList(id.as_ptr().cast())?;
            let folder: IShellItem = SHCreateItemFromParsingName(&folder, None)?;
            let work: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            work.SetOperationFlags(FOF_NO_UI | FOFX_EARLYFAILURE)?;
            work.MoveItem(&item, &folder, &name, None)?;
            work.PerformOperations()
        })?;
        if !file.exists() {
            return Err(ErrorKind::NotFound.into());
        }
        if let Some(note) = self.note() {
            let _ = fs::remove_file(note);
        }
        Ok(())
    }

    /// Next to `$RABC123.png`, there's a `$IABC123.png` that says where the
    /// file came from. Windows leaves it behind if a program takes the file.
    fn note(&self) -> Option<PathBuf> {
        let name = self.path.file_name()?.to_str()?;
        Some(
            self.path
                .with_file_name(format!("$I{}", name.strip_prefix("$R")?)),
        )
    }
}

/// Does something on a thread that's set up for Windows' shell.
fn with_shell<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> io::Result<T> {
    let done = thread::spawn(|| {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()? };
        let done = work();
        unsafe { CoUninitialize() };
        done
    });
    let done = done.join().map_err(|_| io::Error::other("it broke off"))?;
    done.map_err(io::Error::from)
}

/// Hears what Windows is about to do with a file, and where it went.
#[implement(IFileOperationProgressSink)]
struct Sink(Sender<Binned>);

impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        // Without this, it would be gone for good.
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            return Err(E_ABORT.into());
        }
        Ok(())
    }

    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: HRESULT,
        binned: Ref<IShellItem>,
    ) -> Result<()> {
        let Some(item) = binned.as_ref() else {
            return Ok(());
        };
        unsafe {
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            let file = path.to_string();
            CoTaskMemFree(Some(path.0.cast()));
            let list = SHGetIDListFromObject(item)?;
            let size = ILGetSize(Some(list)) as usize;
            let id = slice::from_raw_parts(list.cast(), size).to_vec();
            CoTaskMemFree(Some(list.cast()));
            let path = file?.into();
            let _ = self.0.send(Binned { id, path });
        }
        Ok(())
    }

    // Nothing to do for the rest.
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::*;

    #[test]
    #[ignore = "uses the Recycle Bin"]
    fn a_file_comes_back_out() {
        let folder = env::temp_dir().join(format!("snipscrub-recycle-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (file, another) = (folder.join("a.png"), folder.join("b.png"));
        fs::write(&file, "one").unwrap();
        let written = fs::metadata(&file).unwrap().modified().unwrap();

        let binned = Binned::put(&file).unwrap();
        let note = binned.note().unwrap();
        assert!(!file.exists() && binned.is_there() && note.exists());
        fs::write(&file, "two").unwrap();
        binned.take_out(&another).unwrap();
        assert!(!binned.is_there() && !note.exists());
        assert_eq!(fs::read(&another).unwrap(), b"one");
        assert_eq!(fs::metadata(&another).unwrap().modified().unwrap(), written);
        assert_eq!(fs::read(&file).unwrap(), b"two");
        assert!(binned.take_out(&another).is_err());

        // One that another program has open stays.
        let open = File::options()
            .read(true)
            .share_mode(1)
            .open(&file)
            .unwrap();
        assert_eq!(Binned::put(&file).unwrap_err().raw_os_error(), Some(32));
        drop(open);
        assert!(Binned::put(&folder.join("none.png")).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
