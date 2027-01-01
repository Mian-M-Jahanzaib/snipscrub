//! The verify step: looks at the painted image the way someone who gets it
//! would, before anyone does (docs/decisions/0005). It reads the image again
//! and runs the rules on what still shows, and checks that every painted box
//! is solid.

use image::RgbaImage;

use crate::detect::{Finding, WordList, detect_left};
use crate::read::{Notes, ReadError, Reader};
use crate::{Rect, burn};

/// What someone can still see in a painted image.
pub struct Left {
    /// Private things the rules still find.
    pub findings: Vec<Finding>,
    /// Areas that look like text but couldn't be read, so the rules never
    /// saw what's in them.
    pub unreadable: Vec<Rect>,
    /// Where the words are that could.
    pub words: Vec<Rect>,
}

/// Reads the painted `image` again and returns what's left in it, besides
/// what's `hidden` already.
pub fn look_again(
    reader: &Reader,
    image: &RgbaImage,
    own_words: &WordList,
    hidden: &[Finding],
    notes: &mut Notes,
) -> Result<Left, ReadError> {
    let reading = reader.read_again(image, notes)?;
    Ok(Left {
        findings: detect_left(&reading, own_words, hidden),
        words: reading.words().map(|word| word.rect).collect(),
        unreadable: reading.unreadable,
    })
}

/// Whether every pixel in the `painted` boxes has the one color boxes are
/// painted with.
pub fn is_solid(image: &RgbaImage, painted: &[Rect]) -> bool {
    painted.iter().all(|rect| {
        let (x0, y0, x1, y1) = rect.pixel_bounds(image.width(), image.height());
        (y0..y1).all(|y| (x0..x1).all(|x| *image.get_pixel(x, y) == burn::COLOR))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn one_other_pixel_in_a_box_shows() {
        let mut image = RgbaImage::from_pixel(60, 40, Rgba([255, 255, 255, 255]));
        let text = Rect {
            x: 10.0,
            y: 10.0,
            width: 20.0,
            height: 10.0,
        };
        burn::fill(&mut image, &text);
        assert!(is_solid(&image, &[text]));
        image.put_pixel(15, 12, Rgba([110, 118, 130, 255]));
        assert!(!is_solid(&image, &[text]));
    }
}
