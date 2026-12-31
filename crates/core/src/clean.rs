//! The whole pipeline: read, detect, burn, verify.

use image::RgbaImage;

use crate::detect::{Finding, WordList, detect};
use crate::read::{Notes, ReadError, Reader};
use crate::{Reading, Rect, burn, verify};

/// How many times the painted image is looked at again. Each time, whatever
/// still shows is painted over too. One look finds what the first reading
/// missed; in the generated set, a second never found more.
const LOOKS: usize = 4;

/// A screenshot with everything found painted over.
pub struct Cleaned {
    /// The painted image, with no transparency. Save or send it as
    /// `burn::to_png` makes it.
    pub image: RgbaImage,
    /// What was painted over.
    pub findings: Vec<Finding>,
    /// Areas that look like text but couldn't be read. They're not painted
    /// over: whether to is up to the user.
    pub unreadable: Vec<Rect>,
}

#[derive(Debug, thiserror::Error)]
pub enum CleanError {
    #[error(transparent)]
    Read(#[from] ReadError),
    #[error("private text still shows after painting over it {LOOKS} times")]
    StillShows,
    #[error("a box didn't come out solid")]
    NotSolid,
}

/// Hides everything private found in `image`, on a copy of it, and makes sure
/// that none of it still shows. An error means there's no safe image.
pub fn clean(
    reader: &Reader,
    image: &RgbaImage,
    own_words: &WordList,
) -> Result<Cleaned, CleanError> {
    clean_and_warn(reader, image, own_words, || ())
}

/// `clean`, for an image that somebody may send off in the meantime. `warn` is
/// called as soon as a first quick look at it finds something private, which is
/// nearly always long before the clean image is ready (docs/decisions/0021).
pub fn clean_and_warn(
    reader: &Reader,
    image: &RgbaImage,
    own_words: &WordList,
    warn: impl FnOnce(),
) -> Result<Cleaned, CleanError> {
    let mut image = burn::flatten(image);
    let mut notes = Notes::default();
    let lines = reader.first_pass(&image, 1.0)?;
    let look = Reading {
        lines: lines.clone(),
        ..Reading::default()
    };
    if !detect(&look, own_words).is_empty() {
        warn();
    }
    let mut findings = detect(&reader.fill_in(&image, lines, &mut notes)?, own_words);
    notes.painted = paint(&mut image, &findings);
    for _ in 0..LOOKS {
        let left = verify::look_again(reader, &image, own_words, &findings, &mut notes)?;
        if left.findings.is_empty() {
            if !verify::is_solid(&image, &notes.painted) {
                return Err(CleanError::NotSolid);
            }
            return Ok(Cleaned {
                image,
                findings,
                unreadable: left.unreadable,
            });
        }
        notes.painted.extend(paint(&mut image, &left.findings));
        findings.extend(left.findings);
    }
    Err(CleanError::StillShows)
}

fn paint(image: &mut RgbaImage, findings: &[Finding]) -> Vec<Rect> {
    let boxes: Vec<Rect> = findings.iter().flat_map(|f| f.rects.clone()).collect();
    burn::paint(image, &boxes)
}
