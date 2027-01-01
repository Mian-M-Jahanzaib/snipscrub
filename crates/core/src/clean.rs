//! The whole pipeline: read, detect, burn, verify.

use image::RgbaImage;

use crate::detect::{Finding, WordList, detect};
use crate::read::{Notes, ReadError, Reader};
use crate::{Reading, Rect, burn, room, verify};

/// How many times the painted image is looked at again. Each time, whatever
/// still shows is painted over too. One look finds what the first reading
/// missed; in the generated set, a second never found more.
const LOOKS: usize = 4;

/// A screenshot with everything found painted over.
pub struct Cleaned {
    /// The painted image, with no transparency. Save or send it as
    /// `burn::to_png` makes it.
    pub image: RgbaImage,
    /// What was painted over, with the boxes that were painted.
    pub findings: Vec<Finding>,
    /// The boxes that would hide what looks like text but couldn't be read.
    /// They're not painted: whether to is up to the user.
    pub unreadable: Vec<Rect>,
}

impl Cleaned {
    /// Paints over what couldn't be read, too.
    pub fn hide_unreadable(&mut self) {
        for area in &self.unreadable {
            burn::fill(&mut self.image, area);
        }
    }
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
    let original = burn::flatten(image);
    let mut notes = Notes::default();
    let lines = reader.first_pass(&original, 1.0)?;
    let look = Reading {
        lines: lines.clone(),
        ..Reading::default()
    };
    if !detect(&look, own_words).is_empty() {
        warn();
    }
    let reading = reader.fill_in(&original, lines, &mut notes)?;
    let mut image = original.clone();
    let mut found = Vec::new();
    let mut findings = Vec::new();
    let mut words: Vec<Rect> = reading.words().map(|word| word.rect).collect();
    let mut more = detect(&reading, own_words);
    for _ in 0..=LOOKS {
        for finding in &more {
            let boxes = with_room(&finding.rects, &original, &words);
            boxes.iter().for_each(|area| burn::fill(&mut image, area));
            notes.painted.extend(&boxes);
            findings.push(Finding {
                rects: boxes,
                ..finding.clone()
            });
        }
        found.append(&mut more);

        let left = verify::look_again(reader, &image, own_words, &found, &mut notes)?;
        words.extend(left.words);
        if left.findings.is_empty() {
            if !verify::is_solid(&image, &notes.painted) {
                return Err(CleanError::NotSolid);
            }
            return Ok(Cleaned {
                unreadable: with_room(&left.unreadable, &original, &words),
                image,
                findings,
            });
        }
        more = left.findings;
    }
    Err(CleanError::StillShows)
}

/// The boxes that hide what's at `rects`.
fn with_room(rects: &[Rect], original: &RgbaImage, words: &[Rect]) -> Vec<Rect> {
    let around = |rect| room::around(rect, original, words);
    rects.iter().filter_map(around).collect()
}
