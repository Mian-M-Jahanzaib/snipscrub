//! Windows' clipboard: the picture on it, and putting another in its place.

use std::io::Cursor;
use std::slice;
use std::time::{Duration, Instant};

use image::codecs::bmp::BmpDecoder;
use image::codecs::png::PngDecoder;
use image::error::{DecodingError, ImageFormatHint};
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageResult, RgbaImage};
use snipscrub_core::burn;
use windows::Win32::Foundation::{
    ERROR_SUCCESS, ERROR_TIMEOUT, GetLastError, GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM,
    SetLastError, WPARAM,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardOwner,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, MsgWaitForMultipleObjects, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW, QS_SENDMESSAGE,
    SMTO_NORMAL, SendMessageTimeoutW, WM_NULL,
};
use windows::core::{Error, Result, w};

/// Windows' numbers for a bitmap, which is a BMP file without the header of
/// the file, and for text.
const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
/// How long the header of a BMP file is.
const FILE_HEADER: usize = 14;
/// The longest pause, in milliseconds, before trying to open the clipboard
/// again.
const LONGEST_PAUSE: u32 = 200;
/// How long, in milliseconds, a program that copied something has to answer.
const ANSWER: u32 = 50;
/// How long to wait for a program that doesn't answer and hasn't handed over
/// yet what it copied.
const LONGEST_WAIT: Duration = Duration::from_secs(1);

/// The number of the format that most programs copy a PNG file as.
fn png() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("PNG")) }
}

/// The number of the format that Office programs copy shapes, charts and
/// pictures of a document as, so they can be changed where they're pasted.
pub fn office_shapes() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("Art::GVML ClipFormat")) }
}

/// The number of the format that keeps things out of Windows' clipboard
/// history. Other programs that collect what's copied know it too.
pub fn not_for_history() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) }
}

/// A picture as it is on the clipboard: the data of each format it's there
/// in, with the format's number. That's a PNG file, a bitmap, or both.
#[derive(PartialEq)]
pub struct Picture(Vec<(u32, Vec<u8>)>);

impl Picture {
    /// `image` in both formats, for programs that know only one of them.
    pub fn of(image: &RgbaImage) -> ImageResult<Self> {
        let colors = DynamicImage::ImageRgba8(image.clone()).into_rgb8();
        let mut file = Vec::new();
        colors.write_to(&mut Cursor::new(&mut file), ImageFormat::Bmp)?;
        let bitmap = file.split_off(FILE_HEADER);
        Ok(Self(vec![(png(), burn::to_png(image)?), (CF_DIB, bitmap)]))
    }

    /// The PNG file, if it's there as one.
    pub fn png(&self) -> Option<&[u8]> {
        let png = png();
        let mut parts = self.0.iter();
        parts.find_map(|(format, data)| (*format == png).then_some(data.as_slice()))
    }

    /// How big it is, which is quick to tell.
    pub fn size(&self) -> Option<(u32, u32)> {
        self.0.iter().find_map(|(format, data)| {
            let data = Cursor::new(data);
            if *format == CF_DIB {
                let bitmap = BmpDecoder::new_without_file_header(data).ok()?;
                return Some(bitmap.dimensions());
            }
            Some(PngDecoder::new(data).ok()?.dimensions())
        })
    }

    /// Its pixels, from the first format that can be read.
    pub fn image(&self) -> ImageResult<RgbaImage> {
        let nothing = DecodingError::new(ImageFormatHint::Unknown, "an empty picture");
        let mut result = Err(ImageError::Decoding(nothing));
        for (format, data) in &self.0 {
            let data = Cursor::new(data);
            result = if *format == CF_DIB {
                BmpDecoder::new_without_file_header(data).and_then(DynamicImage::from_decoder)
            } else {
                image::load(data, ImageFormat::Png)
            };
            if result.is_ok() {
                break;
            }
        }
        let mut image = result?.into_rgba8();
        // Some programs don't fill in how see-through a pixel is. Others then
        // show the picture as it is, and here it must not pass for an empty one.
        if image.pixels().all(|pixel| pixel[3] == 0) {
            image.pixels_mut().for_each(|pixel| pixel[3] = 255);
        }
        Ok(image)
    }

    /// Hands over what was promised in this format. Only a window that Windows
    /// asks for it may do that.
    pub fn hand_over(&self, format: u32) -> Result<()> {
        let mut parts = self.0.iter();
        match parts.find(|(it, _)| *it == format) {
            Some((_, data)) => set(format, data),
            None => Ok(()),
        }
    }
}

/// Whether what's on the clipboard now was put there by `window`.
pub fn is_from(window: HWND) -> bool {
    unsafe { GetClipboardOwner() }.is_ok_and(|owner| owner == window)
}

#[cfg(test)]
impl Picture {
    pub fn raw(parts: Vec<(u32, Vec<u8>)>) -> Self {
        Self(parts)
    }

    pub fn into_raw(self) -> Vec<(u32, Vec<u8>)> {
        self.0
    }

    pub fn parts(&self) -> &[(u32, Vec<u8>)] {
        &self.0
    }
}

/// The clipboard while it's open. No other program can look at it or change
/// it until this is dropped.
pub struct Open {
    /// Whether the program that copied what's there still has to hand it over
    /// and doesn't answer. Whoever asks for it now waits for the program, and
    /// everybody else for them.
    pub is_stuck: bool,
}

impl Open {
    /// Opens it for `window`, a window of this thread that owns what's put
    /// there. Waits while another program has it open, or is about to.
    ///
    /// Most programs copy in two steps: they say what there is, and hand it
    /// over right after that. If somebody asks for it in between, both wait for
    /// each other until the program gives up and tells the user that it
    /// couldn't copy. It answers once it's through with both.
    pub fn by(window: HWND) -> Self {
        let start = Instant::now();
        loop {
            let answers = owner_answers(window);
            let mut open = Self::as_it_is(window);
            open.is_stuck = !answers && open.is_only_announced();
            if !open.is_stuck || start.elapsed() > LONGEST_WAIT {
                return open;
            }
        }
    }

    fn as_it_is(window: HWND) -> Self {
        let mut pause = 1;
        while unsafe { OpenClipboard(Some(window)) }.is_err() {
            // The program that has it open may be waiting for the window that
            // owns what's there. If that's this one, it has to answer.
            unsafe {
                MsgWaitForMultipleObjects(None, false, pause, QS_SENDMESSAGE);
                let _ = PeekMessageW(
                    &mut MSG::default(),
                    None,
                    0,
                    0,
                    PM_NOREMOVE | PM_QS_SENDMESSAGE,
                );
            }
            pause = (pause * 2).min(LONGEST_PAUSE);
        }
        Self { is_stuck: false }
    }

    /// Whether the program that copied what's there still has to hand it over.
    /// Until then, Windows keeps the number of the program's window in this
    /// format, and 0 after that.
    fn is_only_announced(&self) -> bool {
        let format = unsafe { RegisterClipboardFormatW(w!("DataObject")) };
        read(format).is_some_and(|window| window.iter().any(|byte| *byte != 0))
    }

    /// The picture on it, unless it only stands in for something else. Cells
    /// of a spreadsheet, for example, are copied as text and as a picture of
    /// them, and nobody who pastes them into another sheet wants the picture.
    /// It isn't asked for either as long as that's stuck.
    pub fn picture(&self) -> Option<Picture> {
        let has = |format: &u32| unsafe { IsClipboardFormatAvailable(*format) }.is_ok();
        if self.is_stuck || has(&CF_UNICODETEXT) || has(&office_shapes()) {
            return None;
        }
        // Windows makes a bitmap in this format out of all other kinds.
        let formats = [png(), CF_DIB].into_iter().filter(has);
        let parts: Vec<_> = formats
            .filter_map(|format| Some((format, read(format)?)))
            .collect();
        (!parts.is_empty()).then_some(Picture(parts))
    }

    /// Puts `picture` on it, in place of everything that's there.
    pub fn put(&self, picture: &Picture) -> Result<()> {
        self.clear()?;
        for (format, data) in &picture.0 {
            set(*format, data)?;
        }
        Ok(())
    }

    /// Promises a picture in the formats of `like`. Windows asks the window
    /// for it when somebody pastes it. The clipboard history would ask at
    /// once, and as long as one program waits, no other can paste.
    pub fn promise(&self, like: &Picture) -> Result<()> {
        set(not_for_history(), &[0])?;
        for (format, _) in &like.0 {
            unsafe {
                // What this returns looks the same whether it has failed or not.
                let _ = SetClipboardData(*format, None);
                IsClipboardFormatAvailable(*format)?;
            }
        }
        Ok(())
    }

    /// Takes everything off it. That waits for the program which put it there,
    /// but no longer than five seconds, and nobody can paste meanwhile.
    pub fn clear(&self) -> Result<()> {
        unsafe { EmptyClipboard() }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

/// Whether the program that copied what's there now answers. This doesn't
/// need the clipboard, so the program can use it meanwhile.
fn owner_answers(window: HWND) -> bool {
    let Ok(owner) = (unsafe { GetClipboardOwner() }) else {
        return true;
    };
    if owner == window {
        return true;
    }
    let (wide, long) = (WPARAM(0), LPARAM(0));
    unsafe {
        SetLastError(ERROR_SUCCESS);
        let answer = SendMessageTimeoutW(owner, WM_NULL, wide, long, SMTO_NORMAL, ANSWER, None);
        answer.0 != 0 || GetLastError() != ERROR_TIMEOUT
    }
}

/// A copy of what's on the open clipboard in `format`.
fn read(format: u32) -> Option<Vec<u8>> {
    unsafe {
        // This memory stays the clipboard's.
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let start = GlobalLock(memory).cast::<u8>();
        if start.is_null() {
            return None;
        }
        let data = slice::from_raw_parts(start, GlobalSize(memory)).to_vec();
        let _ = GlobalUnlock(memory);
        Some(data)
    }
}

/// Puts `data` on the clipboard in `format`.
fn set(format: u32, data: &[u8]) -> Result<()> {
    let memory = memory(data)?;
    // From here on the memory is the clipboard's, unless this fails.
    let set = unsafe { SetClipboardData(format, Some(HANDLE(memory.0))) };
    if set.is_err() {
        let _ = unsafe { GlobalFree(Some(memory)) };
    }
    set.map(|_| ())
}

/// A copy of `data` in the kind of memory the clipboard takes.
pub fn memory(data: &[u8]) -> Result<HGLOBAL> {
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, data.len())?;
        let start = GlobalLock(memory).cast::<u8>();
        if start.is_null() {
            let error = Error::from_thread();
            let _ = GlobalFree(Some(memory));
            return Err(error);
        }
        start.copy_from_nonoverlapping(data.as_ptr(), data.len());
        let _ = GlobalUnlock(memory);
        Ok(memory)
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    /// A picture where every pixel has its own color.
    fn busy(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            Rgba([x as u8, y as u8, (x * 7 + y * 13) as u8, 255])
        })
    }

    #[test]
    fn both_formats_hold_the_same_pixels() {
        // Rows of a bitmap end at a multiple of 4 bytes.
        for width in 1..=5 {
            let image = busy(width, 3);
            let Picture(parts) = Picture::of(&image).expect("formats");
            assert_eq!(parts.len(), 2);
            for part in parts {
                let format = part.0;
                let part = Picture(vec![part]);
                assert_eq!(part.size(), Some((width, 3)));
                let read = part.image().expect("pixels");
                assert!(read == image, "format {format}, {width} pixels wide");
            }
        }
    }

    #[test]
    fn reads_the_format_it_can() {
        let image = busy(4, 4);
        let Picture(mut parts) = Picture::of(&image).expect("formats");
        parts[0].1 = b"no PNG file".to_vec();
        assert!(Picture(parts).image().expect("pixels") == image);
        assert!(
            Picture(vec![(CF_DIB, b"no bitmap".to_vec())])
                .image()
                .is_err()
        );
        assert!(Picture(Vec::new()).image().is_err());
    }

    #[test]
    fn a_picture_with_no_opaque_pixel_is_no_empty_one() {
        let mut image = busy(4, 4);
        image.pixels_mut().for_each(|pixel| pixel[3] = 0);
        let mut file = Vec::new();
        let written = image.write_to(&mut Cursor::new(&mut file), ImageFormat::Png);
        written.expect("PNG");
        assert!(Picture(vec![(png(), file)]).image().expect("pixels") == busy(4, 4));
    }
}
