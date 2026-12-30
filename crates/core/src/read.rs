//! Read step: find the text in an image, with a box around every word.
//!
//! Uses the OCR engine built into Windows (`Windows.Media.Ocr`): no model
//! files to ship and no network access. The engine sometimes skips a word
//! while reading the words around it, so reading takes two passes
//! (docs/decisions/0008).

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;

use crate::ink::{InkMap, luma};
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
}

/// Reads text from images with the Windows OCR engine.
pub struct Reader {
    engine: OcrEngine,
    max_dimension: u32,
}

impl Reader {
    /// Creates a reader for the first OCR language in the user's Windows profile.
    pub fn new() -> Result<Self, ReadError> {
        let engine =
            OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| ReadError::NoLanguage)?;
        let max_dimension = OcrEngine::MaxImageDimension()?;
        Ok(Self {
            engine,
            max_dimension,
        })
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

    /// Finds the areas of `image` that look like text but that no word in
    /// `first` covers, and reads each one again, cropped out and enlarged.
    /// What's still unread then gets one more try, with the text separated
    /// from its background. Returns `first` with the new lines added after it.
    pub fn second_pass(&self, image: &RgbaImage, first: Vec<Line>) -> Result<Reading, ReadError> {
        let mut known: Vec<Rect> = first
            .iter()
            .flat_map(|line| line.words.iter().map(|w| w.rect))
            .collect();
        let mut ink = InkMap::new(image);
        ink.erase_words(&known);
        let reread = ink.text_areas();

        let mut lines = first;
        let mut found = Vec::new();
        for area in &reread {
            found.extend(self.reread(image, area, Prepare::AsIs, &mut known)?);
        }
        ink.erase_words(&rects(&found));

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
    fn a_new_word_touching_a_known_one_is_new() {
        let key = rect(100.0, 10.0, 40.0, 14.0);
        assert!(!is_known(&rect(138.0, 10.0, 200.0, 14.0), &[key]));
        assert!(!is_known(&rect(300.0, 10.0, 40.0, 14.0), &[key]));
    }
}
