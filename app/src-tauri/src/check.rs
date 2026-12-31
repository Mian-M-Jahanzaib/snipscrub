//! Checks a picture for the watch, with the pipeline in `crates/core`.

use std::error::Error;

use snipscrub_core::Rect;
use snipscrub_core::burn;
use snipscrub_core::clean::clean_and_warn;
use snipscrub_core::detect::WordList;
use snipscrub_core::read::Reader;

use crate::clipboard::Picture;
use crate::marks::{Area, Found};
use crate::names::{UNREADABLE, name};
use crate::watch::Outcome;

/// Makes what checks the pictures. `words` are the user's own at that moment.
pub fn checker(words: impl Fn() -> WordList) -> impl FnMut(&Picture, &dyn Fn()) -> Outcome {
    let reader = Reader::new();
    move |picture, private| match &reader {
        Ok(reader) => check(reader, picture, &words(), private)
            .unwrap_or_else(|error| Outcome::Unsure(error.to_string())),
        Err(error) => Outcome::Unsure(error.to_string()),
    }
}

/// Cleans `picture`. What looks like text but can't be read is painted over
/// too, but only next to something private: in photos, leaves and patterns
/// often look like that.
fn check(
    reader: &Reader,
    picture: &Picture,
    words: &WordList,
    private: &dyn Fn(),
) -> Result<Outcome, Box<dyn Error>> {
    let mut cleaned = clean_and_warn(reader, &picture.image()?, words, private)?;
    if cleaned.findings.is_empty() {
        return Ok(Outcome::Fine);
    }
    burn::paint(&mut cleaned.image, &cleaned.unreadable);

    let (width, height) = cleaned.image.dimensions();
    let boxes = |rects: &[Rect]| -> Vec<Area> {
        let painted = |rect| burn::with_room(rect, width, height);
        rects.iter().filter_map(painted).map(Area::from).collect()
    };
    let findings = cleaned.findings.iter().map(|finding| Found {
        name: name(finding.rule),
        boxes: boxes(&finding.rects),
    });
    let unreadable = cleaned.unreadable.iter().map(|rect| Found {
        name: UNREADABLE.into(),
        boxes: boxes(&[*rect]),
    });
    let found = in_reading_order(findings.chain(unreadable).collect());
    let clean = Picture::of(&cleaned.image)?;
    Ok(Outcome::Clean(clean.into(), found))
}

/// Row by row, and each row from left to right.
fn in_reading_order(mut found: Vec<Found>) -> Vec<Found> {
    let corner = |found: &Found| found.boxes.first().map_or((0, 0), |area| (area.y, area.x));
    found.sort_by_key(corner);
    // What starts no lower than the middle of a row's first box is in the row.
    let mut row = 0;
    for next in 1..=found.len() {
        let middle = found[row]
            .boxes
            .first()
            .map_or(0, |area| area.y + area.height / 2);
        if next == found.len() || corner(&found[next]).0 > middle {
            found[row..next].sort_by_key(|found| corner(found).1);
            row = next;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use image::{Rgba, RgbaImage};
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontIndirectW,
        DIB_RGB_COLORS, GdiFlush, LOGFONTW, PatBlt, SelectObject, TextOutW, WHITENESS,
    };

    use super::*;
    use crate::apart::apart;
    use crate::clipboard::Open;
    use crate::watch::{LIMITS, Last, News, Watch, hidden_window};

    /// All of it, from the copied screenshot to the clean one. Needs ONNX
    /// Runtime: run with `cargo test -p snipscrub-app -- --ignored` and
    /// `SNIPSCRUB_ONNXRUNTIME` set to onnxruntime.dll.
    #[test]
    #[ignore = "needs onnxruntime.dll"]
    fn a_password_on_a_screenshot_is_hidden() {
        apart(|| {
            let (tell, news) = mpsc::channel();
            let tell = move |_, news| tell.send(news).expect("somebody listens");
            let checker = || checker(|| WordList::new(["falcon"]));
            let watch = Watch::start(LIMITS, || false, checker, tell).expect("a watch");
            let screenshot = screenshot(&["Deploy Falcon at 5 pm", "password: hunter2-prod"]);
            let picture = Picture::of(&screenshot).expect("a picture");
            // The window that copied it is gone afterwards, as this thread
            // doesn't answer Windows while it waits.
            let copy = move || {
                let window = hidden_window().expect("a window");
                Open::by(window).put(&picture).expect("a copy");
            };
            thread::spawn(copy).join().expect("a copy");
            let news = news.recv_timeout(Duration::from_secs(30));
            let last = match watch.last() {
                Last::Other => panic!("nobody saw the picture: {news:?}"),
                Last::Unchecked(..) => panic!("the check goes on and on: {news:?}"),
                Last::Checked(last) => last,
            };
            assert_eq!(news, Ok(News::Hidden(2)));

            let found = last.found.expect("no trouble");
            let names: Vec<_> = found.iter().map(|found| found.name.as_str()).collect();
            assert_eq!(names, ["Your own word", "Password"]);
            let window = hidden_window().expect("a window");
            let picture = Open::by(window).picture().expect("a picture");
            let clean = picture.image().expect("pixels");
            let mut painted = 0;
            for (x, y, after) in clean.enumerate_pixels() {
                let mut boxes = found.iter().flat_map(|found| &found.boxes);
                if boxes.any(|area| area.holds(x, y)) {
                    assert_eq!(*after, burn::COLOR);
                    painted += 1;
                } else {
                    assert_eq!(after, screenshot.get_pixel(x, y));
                }
            }
            assert!(painted > 1000, "{painted} pixels");
        });
    }

    /// A white page with these lines of text on it.
    fn screenshot(lines: &[&str]) -> RgbaImage {
        const SIZE: (i32, i32) = (700, 200);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = SIZE.0;
        // From the top down
        info.bmiHeader.biHeight = -SIZE.1;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut pixels = std::ptr::null_mut();
        let pixels = unsafe {
            let page = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0);
            SelectObject(page, bitmap.expect("a bitmap").into());
            let _ = PatBlt(page, 0, 0, SIZE.0, SIZE.1, WHITENESS);
            let mut font = LOGFONTW {
                lfHeight: -24,
                ..Default::default()
            };
            let name = "Consolas".encode_utf16();
            let letters = font.lfFaceName.iter_mut().zip(name);
            letters.for_each(|(to, letter)| *to = letter);
            SelectObject(page, CreateFontIndirectW(&font).into());
            for (line, y) in lines.iter().zip((40..).step_by(60)) {
                let text: Vec<u16> = line.encode_utf16().collect();
                let _ = TextOutW(page, 40, y, &text);
            }
            let _ = GdiFlush();
            std::slice::from_raw_parts(pixels.cast::<[u8; 4]>(), (SIZE.0 * SIZE.1) as usize)
        };
        RgbaImage::from_fn(SIZE.0 as u32, SIZE.1 as u32, |x, y| {
            let [blue, green, red, _] = pixels[(y as i32 * SIZE.0) as usize + x as usize];
            Rgba([red, green, blue, 255])
        })
    }

    #[test]
    fn things_are_listed_as_people_read() {
        let thing = |name: &str, x, y| Found {
            name: name.into(),
            boxes: vec![Area {
                x,
                y,
                width: 50,
                height: 20,
            }],
        };
        let found = in_reading_order(vec![
            thing("last", 0, 130),
            // One row, though its boxes aren't quite level.
            thing("third", 200, 48),
            thing("second", 10, 52),
            thing("first", 300, 5),
        ]);
        let names: Vec<_> = found.iter().map(|found| found.name.as_str()).collect();
        assert_eq!(names, ["first", "second", "third", "last"]);
        assert_eq!(in_reading_order(Vec::new()), []);
    }
}
