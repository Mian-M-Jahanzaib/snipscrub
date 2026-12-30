//! Read step: find the text in an image, with a box around every word.
//!
//! The OCR engine built into Windows (`Windows.Media.Ocr`) reads the whole
//! image first: it's fast, finds where the lines are and reads app text well.
//! It sometimes skips a word while reading the words around it, so a second
//! pass re-reads the areas it skipped (docs/decisions/0008). It also skips or
//! garbles code fonts, so the line model (`crate::model`) reads those areas
//! and reads again the parts of first-pass lines that may hold secrets
//! (docs/decisions/0009).

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;

use std::ops::Range;

use crate::ink::{InkMap, ink_box, luma};
use crate::model::{LineModel, ModelError};
use crate::{Line, Pass, Reading, Rect, Word};

/// Skipped areas are re-read at this enlargement. A key the first pass
/// skipped read correctly at 2x and not at all at 1x.
const SECOND_PASS_SCALE: f32 = 2.0;
/// Room left around a skipped area when it's cropped out, as a share of its
/// height. The engine reads poorly when text touches the edge of the image.
const CROP_MARGIN: f32 = 0.5;
/// A second-pass word that lies mostly inside a known word is the same word
/// read again.
const SAME_WORD_OVERLAP: f32 = 0.5;
/// An unreadable area less than this many times as wide as it is tall holds
/// under about five characters: too short for an email, phone number or key,
/// so it isn't flagged. Avatar initials and "..." are this short.
const MIN_FLAG_ASPECT: f32 = 2.5;
/// The line model's reading of a skipped area is used when the model is at
/// least this sure of it; otherwise Windows OCR tries the area again.
pub(crate) const AREA_CONFIDENCE: f32 = 0.6;
/// Part of a first-pass line is replaced by the model's reading of it only
/// when the model is at least this sure...
const CODE_LINE_CONFIDENCE: f32 = 0.8;
/// ...and keeps at least this share of the characters Windows OCR read there.
const CODE_LINE_KEEP: f32 = 0.8;
/// A word at least this long, with a digit and at least `KEY_LIKE_LETTERS`
/// letters, looks like a key or token. Dates and times have fewer letters.
const KEY_LIKE_LENGTH: usize = 12;
const KEY_LIKE_LETTERS: usize = 4;
/// Words of a first-pass line closer than this many line heights are taken
/// to be glued together. Windows OCR splits glued code text at its symbols,
/// leaving gaps of up to about 0.45 line heights where the image has no
/// space; a real space in a code font leaves 0.5 or more.
const GLUED_GAP: f32 = 0.5;

/// How a cropped area is prepared before it's read again.
#[derive(Clone, Copy)]
enum Prepare {
    AsIs,
    /// Only the crop's brightest pixels kept, as black on white. Reads light
    /// text on a colored chip, which the engine otherwise sees as a shape.
    LightText,
    /// Only the crop's darkest pixels kept, as black on white.
    DarkText,
}

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("no OCR language is installed in Windows (Settings > Time & language > Language)")]
    NoLanguage,
    #[error("the image is empty")]
    EmptyImage,
    #[error("Windows OCR failed: {0}")]
    Windows(#[from] windows::core::Error),
    #[error(transparent)]
    Model(#[from] ModelError),
}

/// Reads text from images with the Windows OCR engine and the line model.
pub struct Reader {
    engine: OcrEngine,
    max_dimension: u32,
    model: Option<LineModel>,
}

impl Reader {
    /// Creates a reader for the first OCR language in the user's Windows
    /// profile, with the line model.
    pub fn new() -> Result<Self, ReadError> {
        let mut reader = Self::windows_only()?;
        reader.model = Some(LineModel::load()?);
        Ok(reader)
    }

    /// A reader without the line model, to measure what the model adds.
    /// Misses most code-font text: not for real use.
    pub fn windows_only() -> Result<Self, ReadError> {
        let engine =
            OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| ReadError::NoLanguage)?;
        let max_dimension = OcrEngine::MaxImageDimension()?;
        Ok(Self {
            engine,
            max_dimension,
            model: None,
        })
    }

    /// Whether this reader has the line model.
    pub fn has_model(&self) -> bool {
        self.model.is_some()
    }

    /// The language tag the engine reads, for example `en-US`.
    pub fn language(&self) -> Result<String, ReadError> {
        Ok(self
            .engine
            .RecognizerLanguage()?
            .LanguageTag()?
            .to_string_lossy())
    }

    /// The whole read step: reads the image once, then re-reads the areas
    /// that look like text but got no words back.
    pub fn read(&self, image: &RgbaImage) -> Result<Reading, ReadError> {
        let first = self.first_pass(image, 1.0)?;
        self.second_pass(image, first)
    }

    /// Reads the whole image once, enlarged by `scale` first. Boxes are
    /// returned in the original image's pixels.
    pub fn first_pass(&self, image: &RgbaImage, scale: f32) -> Result<Vec<Line>, ReadError> {
        self.recognize(image, scale, Pass::First)
    }

    /// Reads again with the line model the parts of `first` that may hold
    /// secrets, then finds the areas of `image` that look like text but that
    /// no word covers and reads each one: with the line model, or failing that
    /// with Windows OCR, cropped out and enlarged. What's still unread then
    /// gets one more try, with the text separated from its background.
    /// Returns `first` (with the model's readings in place) and the new lines
    /// after it.
    pub fn second_pass(&self, image: &RgbaImage, first: Vec<Line>) -> Result<Reading, ReadError> {
        // Every box Windows OCR gave stays known, even where the model
        // replaces a line, so the ink under it still counts as read.
        let mut known = rects(&first);
        let mut lines = first;
        if let Some(model) = &self.model {
            for line in &mut lines {
                if let Some(better) = read_code_runs(model, image, line)? {
                    known.extend(better.words.iter().map(|w| w.rect));
                    *line = better;
                }
            }
        }

        let mut ink = InkMap::new(image);
        ink.erase_words(&known);
        let reread = ink.text_areas();

        let mut found = Vec::new();
        let mut read_by_model = Vec::new();
        for area in &reread {
            let mut new = match &self.model {
                Some(model) => read_area(model, image, area, &mut known)?,
                None => Vec::new(),
            };
            if new.is_empty() {
                new = self.reread(image, area, Prepare::AsIs, &mut known)?;
            } else {
                // The model's word boxes are estimates: count its whole area as read.
                read_by_model.push(*area);
            }
            found.extend(new);
        }
        ink.erase_words(&rects(&found));
        ink.erase_words(&read_by_model);

        let still_unread = ink.text_areas();
        let mut found_late = Vec::new();
        for area in &still_unread {
            let mut new = self.reread(image, area, Prepare::LightText, &mut known)?;
            if new.is_empty() {
                new = self.reread(image, area, Prepare::DarkText, &mut known)?;
            }
            found_late.extend(new);
        }
        ink.erase_words(&rects(&found_late));

        lines.extend(found);
        lines.extend(found_late);
        let unreadable = if still_unread.is_empty() {
            Vec::new()
        } else {
            ink.text_areas()
                .into_iter()
                .filter(|a| a.width >= MIN_FLAG_ASPECT * a.height)
                .collect()
        };
        Ok(Reading {
            lines,
            reread,
            unreadable,
        })
    }

    /// Crops `area` out of `image` and reads it at 2x. Returns the lines of
    /// words that aren't in `known`, and adds those words to it.
    fn reread(
        &self,
        image: &RgbaImage,
        area: &Rect,
        prepare: Prepare,
        known: &mut Vec<Rect>,
    ) -> Result<Vec<Line>, ReadError> {
        let (width, height) = image.dimensions();
        let (x0, y0, x1, y1) = area
            .expand(area.height * CROP_MARGIN)
            .pixel_bounds(width, height);
        if x1 <= x0 || y1 <= y0 {
            return Ok(Vec::new());
        }
        let mut crop = imageops::crop_imm(image, x0, y0, x1 - x0, y1 - y0).to_image();
        match prepare {
            Prepare::AsIs => {}
            Prepare::LightText => separate_text(&mut crop, true),
            Prepare::DarkText => separate_text(&mut crop, false),
        }

        let mut lines = Vec::new();
        for line in self.recognize(&crop, SECOND_PASS_SCALE, Pass::Second)? {
            let mut words = Vec::new();
            for word in line.words {
                let rect = word.rect.offset(x0 as f32, y0 as f32);
                if !is_known(&rect, known) {
                    known.push(rect);
                    words.push(Word { rect, ..word });
                }
            }
            if !words.is_empty() {
                lines.push(Line {
                    words,
                    pass: Pass::Second,
                });
            }
        }
        Ok(lines)
    }

    /// One OCR run over `image`, enlarged by `scale` first.
    fn recognize(&self, image: &RgbaImage, scale: f32, pass: Pass) -> Result<Vec<Line>, ReadError> {
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            return Err(ReadError::EmptyImage);
        }

        let scale = fit_scale(width, height, scale, self.max_dimension);
        let scaled;
        let pixels = if (scale - 1.0).abs() < f32::EPSILON {
            image
        } else {
            let new_width = ((width as f32) * scale).round().max(1.0) as u32;
            let new_height = ((height as f32) * scale).round().max(1.0) as u32;
            scaled = imageops::resize(image, new_width, new_height, FilterType::CatmullRom);
            &scaled
        };

        let bitmap = to_software_bitmap(pixels)?;
        let result = self.engine.RecognizeAsync(&bitmap)?.join()?;

        let mut lines = Vec::new();
        for line in result.Lines()? {
            let mut words = Vec::new();
            for word in line.Words()? {
                let r = word.BoundingRect()?;
                words.push(Word {
                    text: word.Text()?.to_string_lossy(),
                    rect: Rect {
                        x: r.X / scale,
                        y: r.Y / scale,
                        width: r.Width / scale,
                        height: r.Height / scale,
                    },
                });
            }
            lines.push(Line { words, pass });
        }
        Ok(lines)
    }
}

/// `line` with the parts that may hold secrets read again by the line model,
/// or `None` if the model changed nothing. Each run of glued words (`runs`)
/// is read again on its own when Windows OCR skipped text inside it, when a
/// word in it is worth reading again, or when its words joined back together
/// glue `=`, `:` or `@` between other characters (Windows OCR splits
/// `KEY="value"` at the quote). Reading whole lines again took seconds on
/// screens full of long log lines.
fn read_code_runs(
    model: &LineModel,
    image: &RgbaImage,
    line: &Line,
) -> Result<Option<Line>, ReadError> {
    let runs = runs(image, &line.words);
    let mut words = Vec::with_capacity(line.words.len());
    let mut changed = false;
    for (i, run) in runs.iter().enumerate() {
        let old = &line.words[run.words.clone()];
        let joined: Vec<char> = old.iter().flat_map(|w| w.text.chars()).collect();
        let worth = run.skipped || old.iter().any(|w| worth_rereading(&w.text)) || glued(&joined);
        let new = if worth {
            // The crop may reach halfway to the runs beside it.
            let left = match i {
                0 => 0.0,
                _ => midpoint(&line.words[run.words.start - 1], &old[0]),
            };
            let right = match runs.get(i + 1) {
                Some(next) => midpoint(&old[old.len() - 1], &line.words[next.words.start]),
                None => image.width() as f32,
            };
            read_run(model, image, old, left, right)?
        } else {
            None
        };
        match new {
            Some(new) => {
                words.extend(new);
                changed = true;
            }
            None => words.extend_from_slice(old),
        }
    }
    Ok(changed.then_some(Line {
        words,
        pass: Pass::CodeLine,
    }))
}

/// The line model's reading of one run of words, if the model is sure of it
/// and it keeps most of the characters Windows OCR read there.
fn read_run(
    model: &LineModel,
    image: &RgbaImage,
    old: &[Word],
    left: f32,
    right: f32,
) -> Result<Option<Vec<Word>>, ReadError> {
    let Some(bounds) = bounds(old.iter().map(|w| w.rect)) else {
        return Ok(None);
    };
    let Some(read) = model.read_box(image, &bounds, left, right)? else {
        return Ok(None);
    };
    let before: usize = old.iter().map(|w| visible_chars(&w.text)).sum();
    let kept = visible_chars(&read.text()) as f32 >= CODE_LINE_KEEP * before as f32;
    let sure = read.confidence >= CODE_LINE_CONFIDENCE;
    Ok((sure && kept && !read.words.is_empty()).then_some(read.words))
}

/// Words of a line with no real space between them.
#[derive(Debug, PartialEq)]
struct Run {
    words: Range<usize>,
    /// Whether text Windows OCR skipped lies between two of the words.
    skipped: bool,
}

/// Splits a line's words, in reading order, into runs Windows OCR read with
/// no real space between them: the gap between neighbors is under
/// `GLUED_GAP` line heights, or holds ink no word covers (text Windows OCR
/// skipped, as it does in the middle of glued code). Any ink counts, even a
/// lone `@` too small for the ink finder (`crate::ink`) to call text; a
/// spreadsheet's grid joins its cells too, which measured no worse.
fn runs(image: &RgbaImage, words: &[Word]) -> Vec<Run> {
    let Some(band) = bounds(words.iter().map(|w| w.rect)) else {
        return Vec::new();
    };
    let height = words.iter().map(|w| w.rect.height).fold(0.0, f32::max);
    let mut runs = Vec::new();
    let mut run = Run {
        words: 0..1,
        skipped: false,
    };
    for i in 1..words.len() {
        let (a, b) = (&words[i - 1].rect, &words[i].rect);
        let gap = b.x - a.right();
        if gap >= GLUED_GAP * height {
            // A pixel in from each word, so their own edges don't count.
            let between = Rect {
                x: a.right() + 1.0,
                width: gap - 2.0,
                ..band
            };
            if ink_box(image, &between).is_some() {
                run.skipped = true;
            } else {
                runs.push(run);
                run = Run {
                    words: i..i,
                    skipped: false,
                };
            }
        }
        run.words.end = i + 1;
    }
    runs.push(run);
    runs
}

/// The x halfway across the gap between two words.
fn midpoint(a: &Word, b: &Word) -> f32 {
    (a.rect.right() + b.rect.x) / 2.0
}

/// The line model's reading of a skipped `area`, as lines of words that
/// aren't in `known` (which they're added to). Empty if the model isn't sure.
fn read_area(
    model: &LineModel,
    image: &RgbaImage,
    area: &Rect,
    known: &mut Vec<Rect>,
) -> Result<Vec<Line>, ReadError> {
    let Some(read) = model.read_area(image, area)? else {
        return Ok(Vec::new());
    };
    if read.confidence < AREA_CONFIDENCE {
        return Ok(Vec::new());
    }
    let words: Vec<Word> = read
        .words
        .into_iter()
        .filter(|w| !is_known(&w.rect, known))
        .collect();
    known.extend(words.iter().map(|w| w.rect));
    Ok(if words.is_empty() {
        Vec::new()
    } else {
        vec![Line {
            words,
            pass: Pass::Model,
        }]
    })
}

/// Whether a word of a first-pass line is worth reading again with the line
/// model. In code fonts Windows OCR garbles the kinds of text the detect step
/// looks for, so the word has to look like one: a key or token
/// (`key_like`), `=`, `:` or `@` glued between other characters
/// (`KEY=value`, `user:pass`, `name@host`, `https://`), or a character
/// Windows OCR tends to put in place of one in code.
fn worth_rereading(word: &str) -> bool {
    const MISREAD: [char; 6] = ['ø', 'Ø', '€', '—', '–', 'ß'];
    let chars: Vec<char> = word.chars().collect();
    word.contains(MISREAD) || key_like(&chars) || glued(&chars)
}

/// At least `KEY_LIKE_LENGTH` characters, with a digit and at least
/// `KEY_LIKE_LETTERS` letters.
fn key_like(word: &[char]) -> bool {
    word.len() >= KEY_LIKE_LENGTH
        && word.iter().any(char::is_ascii_digit)
        && word.iter().filter(|c| c.is_alphabetic()).count() >= KEY_LIKE_LETTERS
}

/// `=`, `:` or `@` between two characters that aren't the same sign and
/// aren't both digits: `a=b` and `s://` count, `::`, `==` and `10:42` don't.
fn glued(word: &[char]) -> bool {
    word.windows(3).any(|w| {
        matches!(w[1], '=' | ':' | '@')
            && w[0] != w[1]
            && w[2] != w[1]
            && !(w[0].is_ascii_digit() && w[2].is_ascii_digit())
    })
}

/// Characters in `text` that aren't spaces.
fn visible_chars(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

/// The smallest rectangle around all of `rects`, or `None` if there are none.
fn bounds(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    rects.reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Rect {
            x,
            y,
            width: a.right().max(b.right()) - x,
            height: a.bottom().max(b.bottom()) - y,
        }
    })
}

/// Every word box in `lines`.
fn rects(lines: &[Line]) -> Vec<Rect> {
    lines
        .iter()
        .flat_map(|line| line.words.iter().map(|w| w.rect))
        .collect()
}

/// Turns the crop into black text on white: the pixels in the brightest
/// third of its range (or the darkest third) become text, the rest goes.
fn separate_text(crop: &mut RgbaImage, light_text: bool) {
    let (min, max) = crop.pixels().fold((u8::MAX, u8::MIN), |(lo, hi), p| {
        let l = luma(p);
        (lo.min(l), hi.max(l))
    });
    let third = (max - min) / 3;
    for p in crop.pixels_mut() {
        let l = luma(p);
        let is_text = if light_text {
            l > max - third
        } else {
            l < min + third
        };
        *p = if is_text {
            Rgba([0, 0, 0, 255])
        } else {
            Rgba([255, 255, 255, 255])
        };
    }
}

/// Whether `rect` lies mostly inside a word that was already read.
fn is_known(rect: &Rect, known: &[Rect]) -> bool {
    known
        .iter()
        .any(|k| rect.overlap_area(k) > SAME_WORD_OVERLAP * rect.area())
}

/// Lowers `scale` if needed so neither side exceeds what the engine accepts.
fn fit_scale(width: u32, height: u32, scale: f32, max_dimension: u32) -> f32 {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let longest = width.max(height) as f32;
    scale.min(max_dimension as f32 / longest)
}

/// Copies RGBA pixels into the BGRA bitmap the OCR engine expects.
fn to_software_bitmap(image: &RgbaImage) -> Result<SoftwareBitmap, ReadError> {
    let mut bgra = image.as_raw().clone();
    for pixel in bgra.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let buffer = CryptographicBuffer::CreateFromByteArray(&bgra)?;
    let (width, height) = image.dimensions();
    Ok(SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
        BitmapAlphaMode::Premultiplied,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn keeps_requested_scale_when_it_fits() {
        assert_eq!(fit_scale(1920, 1080, 2.0, 10_000), 2.0);
    }

    #[test]
    fn shrinks_scale_to_engine_limit() {
        assert_eq!(fit_scale(4000, 1000, 4.0, 10_000), 2.5);
    }

    #[test]
    fn treats_bad_scale_as_one() {
        assert_eq!(fit_scale(100, 100, 0.0, 10_000), 1.0);
        assert_eq!(fit_scale(100, 100, f32::NAN, 10_000), 1.0);
    }

    #[test]
    fn separates_light_text_from_its_chip() {
        // Dark page, gray chip, light text: as GitHub draws labels in dark mode.
        let page = Rgba([13, 17, 23, 255]);
        let chip = Rgba([110, 118, 129, 255]);
        let text = Rgba([230, 237, 243, 255]);
        let crop = RgbaImage::from_fn(3, 1, |x, _| [page, chip, text][x as usize]);
        let black = Rgba([0, 0, 0, 255]);
        let white = Rgba([255, 255, 255, 255]);

        let mut light = crop.clone();
        separate_text(&mut light, true);
        assert_eq!(
            light.pixels().copied().collect::<Vec<_>>(),
            [white, white, black]
        );

        let mut dark = crop;
        separate_text(&mut dark, false);
        assert_eq!(
            dark.pixels().copied().collect::<Vec<_>>(),
            [black, white, white]
        );
    }

    #[test]
    fn separating_a_flat_crop_leaves_no_text() {
        let mut crop = RgbaImage::from_pixel(4, 4, Rgba([90, 90, 90, 255]));
        separate_text(&mut crop, true);
        assert!(crop.pixels().all(|p| p[0] == 255));
    }

    #[test]
    fn a_word_read_again_is_known() {
        let key = rect(100.0, 10.0, 40.0, 14.0);
        // The colon of "key:" read again at the edge of a crop.
        assert!(is_known(&rect(134.0, 11.0, 5.0, 12.0), &[key]));
    }

    #[test]
    fn words_that_may_hold_secrets_are_read_again() {
        for word in [
            "DB_PASSWORD=letmein",
            "SECRET=vUJZah9",
            "postgres://app@db",
            "x9Kq2LmZ8vB4nR7t",
            "2ø26",
            "lena.walsh@example.com",
            "user:pass",
        ] {
            assert!(worth_rereading(word), "{word}");
        }
    }

    #[test]
    fn plain_words_dates_and_ordinary_code_are_not_read_again() {
        for word in [
            "Welcome",
            "12345",
            "2026-12-30",
            "2026-06-07T14:43:19.673Z",
            "10:42",
            "std::io::Result;",
            "==",
            "=",
            "items.length;",
        ] {
            assert!(!worth_rereading(word), "{word}");
        }
    }

    fn word(text: &str, x: f32, width: f32) -> Word {
        Word {
            text: text.to_string(),
            rect: rect(x, 10.0, width, 10.0),
        }
    }

    #[test]
    fn runs_split_at_real_spaces_but_not_across_skipped_text() {
        let mut image = RgbaImage::from_pixel(160, 30, Rgba([255, 255, 255, 255]));
        // Text Windows OCR skipped, between the third and fourth words.
        for x in 100..110 {
            for y in 12..18 {
                image.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        let words = [
            word("KEY", 10.0, 20.0),
            word("=", 32.0, 18.0),     // 2 px gap: glued
            word("value", 70.0, 20.0), // 20 px of background: a real space
            word("rest", 120.0, 20.0), // 30 px, with skipped text in it
        ];
        let run = |words, skipped| Run { words, skipped };
        assert_eq!(
            runs(&image, &words),
            vec![run(0..2, false), run(2..4, true)]
        );
        let blank = RgbaImage::from_pixel(160, 30, Rgba([255, 255, 255, 255]));
        assert_eq!(
            runs(&blank, &words),
            vec![run(0..2, false), run(2..3, false), run(3..4, false)]
        );
        assert_eq!(runs(&image, &words[..1]), vec![run(0..1, false)]);
        assert!(runs(&image, &[]).is_empty());
    }

    #[test]
    fn bounds_cover_every_rect() {
        let b = bounds([rect(10.0, 5.0, 20.0, 10.0), rect(40.0, 3.0, 5.0, 14.0)].into_iter());
        assert_eq!(b, Some(rect(10.0, 3.0, 35.0, 14.0)));
        assert_eq!(bounds(std::iter::empty()), None);
    }

    #[test]
    fn a_new_word_touching_a_known_one_is_new() {
        let key = rect(100.0, 10.0, 40.0, 14.0);
        assert!(!is_known(&rect(138.0, 10.0, 200.0, 14.0), &[key]));
        assert!(!is_known(&rect(300.0, 10.0, 40.0, 14.0), &[key]));
    }
}
