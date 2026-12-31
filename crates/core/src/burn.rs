//! The burn step: paints a solid box over everything found, on a copy of
//! the screenshot, and encodes a fresh PNG (docs/decisions/0005).

use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, ImageResult, Rgba, RgbaImage};

use crate::Rect;

/// Room painted around each box, as a share of its height and in pixels.
/// The OCR's boxes fit the text so tightly that the smooth edges of letters
/// stick out. Less than this left ink around 12 to 57 of the 1,716 values
/// covered in the generated set; more changed nothing.
const PADDING: f32 = 0.2;
const PADDING_PX: f32 = 2.0;
/// What boxes are painted with. A gray that stands out on both light and
/// dark windows, so nobody takes a box for an empty spot.
pub const COLOR: Rgba<u8> = Rgba([110, 118, 129, 255]);

/// `image` as it looks on a white page, with no transparency. Text can hide
/// in the colors of transparent pixels: nobody sees it, but it would stay in
/// the file. Every step after this one sees what the user sees.
pub fn flatten(image: &RgbaImage) -> RgbaImage {
    let mut flat = image.clone();
    for pixel in flat.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        if alpha < 255 {
            for channel in &mut pixel.0[..3] {
                let mixed = u32::from(*channel) * alpha + 255 * (255 - alpha);
                *channel = ((mixed + 127) / 255) as u8;
            }
            pixel[3] = 255;
        }
    }
    flat
}

/// Paints over `boxes`, each with some room around it, and returns the
/// boxes painted, in whole pixels.
pub fn paint(image: &mut RgbaImage, boxes: &[Rect]) -> Vec<Rect> {
    let (width, height) = image.dimensions();
    let with_room = |rect| with_room(rect, width, height);
    let painted: Vec<Rect> = boxes.iter().filter_map(with_room).collect();
    painted.iter().for_each(|rect| fill(image, rect));
    painted
}

/// What `paint` covers for `rect` in an image of this size, in whole pixels:
/// nothing if it's outside.
pub fn with_room(rect: &Rect, width: u32, height: u32) -> Option<Rect> {
    let room = rect.height * PADDING + PADDING_PX;
    let (x0, y0, x1, y1) = rect.expand(room).pixel_bounds(width, height);
    (x1 > x0 && y1 > y0).then(|| Rect {
        x: x0 as f32,
        y: y0 as f32,
        width: (x1 - x0) as f32,
        height: (y1 - y0) as f32,
    })
}

/// Paints over `rect` and not a pixel more, unless it cuts one in two.
pub fn fill(image: &mut RgbaImage, rect: &Rect) {
    let (x0, y0, x1, y1) = rect.pixel_bounds(image.width(), image.height());
    for y in y0..y1 {
        for x in x0..x1 {
            image.put_pixel(x, y, COLOR);
        }
    }
}

/// A new PNG file of `image`: its colors and nothing else. No text, time or
/// other data from the original file is carried over, and transparency is
/// dropped (see `flatten`).
pub fn to_png(image: &RgbaImage) -> ImageResult<Vec<u8>> {
    let colors: Vec<u8> = image
        .pixels()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    let mut png = Vec::new();
    PngEncoder::new(&mut png).write_image(
        &colors,
        image.width(),
        image.height(),
        ExtendedColorType::Rgb8,
    )?;
    Ok(png)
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

    /// An image where every pixel has its own color.
    fn busy(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            Rgba([x as u8, y as u8, (x * 7 + y * 13) as u8, 255])
        })
    }

    #[test]
    fn paints_boxes_with_room_and_leaves_the_rest() {
        let original = busy(100, 60);
        let mut image = original.clone();
        // 10 px high: 2 px of its height and 2 px more on every side.
        let painted = paint(&mut image, &[rect(20.0, 20.0, 30.0, 10.0)]);
        assert_eq!(painted, vec![rect(16.0, 16.0, 38.0, 18.0)]);
        for (x, y, pixel) in image.enumerate_pixels() {
            let inside = (16..54).contains(&x) && (16..34).contains(&y);
            let want = if inside {
                COLOR
            } else {
                *original.get_pixel(x, y)
            };
            assert_eq!(*pixel, want, "at {x},{y}");
        }
    }

    #[test]
    fn boxes_at_and_past_the_edges_are_cut_to_the_image() {
        let mut image = busy(50, 50);
        let painted = paint(
            &mut image,
            &[
                rect(-20.0, 40.0, 30.0, 10.0),
                rect(200.0, 200.0, 10.0, 10.0),
            ],
        );
        assert_eq!(painted, vec![rect(0.0, 36.0, 14.0, 14.0)]);
    }

    #[test]
    fn flattening_removes_what_transparent_pixels_hide() {
        let mut image = RgbaImage::from_pixel(3, 1, Rgba([10, 20, 30, 0]));
        image.put_pixel(1, 0, Rgba([10, 20, 30, 255]));
        image.put_pixel(2, 0, Rgba([0, 0, 0, 128]));
        let flat = flatten(&image);
        assert_eq!(*flat.get_pixel(0, 0), Rgba([255, 255, 255, 255]));
        assert_eq!(*flat.get_pixel(1, 0), Rgba([10, 20, 30, 255]));
        assert_eq!(*flat.get_pixel(2, 0), Rgba([127, 127, 127, 255]));
    }

    #[test]
    fn a_png_holds_the_pixels_and_nothing_else() {
        let image = busy(40, 30);
        let png = to_png(&image).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().to_rgba8(), image);

        // Walk the file's chunks: length, name, data, checksum.
        let mut names = Vec::new();
        let mut at = 8;
        while at < png.len() {
            let length = u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
            names.push(String::from_utf8_lossy(&png[at + 4..at + 8]).into_owned());
            at += 12 + length as usize;
        }
        assert_eq!(at, png.len(), "nothing after the last chunk");
        names.dedup();
        assert_eq!(names, vec!["IHDR", "IDAT", "IEND"]);
    }
}
