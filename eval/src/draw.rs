//! Draws what the read step found onto a copy of a test image, to see what
//! the second pass catches and what it gets wrong.

use image::{Rgba, RgbaImage};
use snipscrub_core::{Pass, Reading, Rect};

const LABEL: Rgba<u8> = Rgba([200, 0, 200, 255]);
const FIRST_PASS: Rgba<u8> = Rgba([0, 170, 0, 255]);
const REREAD: Rgba<u8> = Rgba([255, 140, 0, 255]);
const SECOND_PASS: Rgba<u8> = Rgba([0, 90, 255, 255]);
const MODEL: Rgba<u8> = Rgba([0, 190, 210, 255]);
const CODE_LINE: Rgba<u8> = Rgba([150, 90, 0, 255]);
const UNREADABLE: Rgba<u8> = Rgba([230, 0, 0, 255]);

/// The colors, for the report.
pub const LEGEND: &str = "magenta: labeled span, green: first-pass word, orange: area re-read, \
                          blue: second-pass word, cyan: word the line model read in a re-read area, \
                          brown: word the line model read again on a first-pass line, red: still unreadable";

pub fn draw(image: &RgbaImage, reading: &Reading, labels: &[Rect]) -> RgbaImage {
    let mut out = image.clone();
    for rect in labels {
        outline(&mut out, &rect.expand(1.0), LABEL, 1);
    }
    for line in &reading.lines {
        let color = match line.pass {
            Pass::First => FIRST_PASS,
            Pass::Second => SECOND_PASS,
            Pass::Model => MODEL,
            Pass::CodeLine => CODE_LINE,
        };
        for word in &line.words {
            outline(&mut out, &word.rect, color, 1);
        }
    }
    for area in &reading.reread {
        outline(&mut out, &area.expand(3.0), REREAD, 2);
    }
    for area in &reading.unreadable {
        outline(&mut out, &area.expand(6.0), UNREADABLE, 3);
    }
    out
}

fn outline(image: &mut RgbaImage, rect: &Rect, color: Rgba<u8>, thickness: u32) {
    let (x0, y0, x1, y1) = rect.pixel_bounds(image.width(), image.height());
    for y in y0..y1 {
        for x in x0..x1 {
            let on_edge = x < x0 + thickness
                || x + thickness >= x1
                || y < y0 + thickness
                || y + thickness >= y1;
            if on_edge {
                image.put_pixel(x, y, color);
            }
        }
    }
}
