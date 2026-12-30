//! Read step: find the text in an image, with a box around every word.
//!
//! Uses the OCR engine built into Windows (`Windows.Media.Ocr`): no model
//! files to ship and no network access.

use image::RgbaImage;
use image::imageops::{self, FilterType};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;

use crate::{Line, Rect, Word};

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

    /// Reads `image`, enlarged by `scale` first (small UI text often reads
    /// better at 2x). Boxes are returned in the original image's pixels.
    pub fn read(&self, image: &RgbaImage, scale: f32) -> Result<Vec<Line>, ReadError> {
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
            lines.push(Line { words });
        }
        Ok(lines)
    }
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
    use super::fit_scale;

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
}
