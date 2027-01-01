//! How far a box reaches around the text it hides: so far that nothing of it
//! sticks out, but no further than halfway to the words next to it
//! (docs/decisions/0034).

use std::ops::Range;

use image::{Rgba, RgbaImage};

use crate::Rect;

/// Room around the text, as a share of its height and in pixels. The OCR's
/// boxes fit so tightly that the smooth edges of letters stick out. Less than
/// this left ink around 12 to 57 of the 1,716 values covered in the generated
/// set; more changed nothing.
const SHARE: f32 = 0.2;
const PIXELS: f32 = 2.0;
/// A pixel that differs from the paper by at most this, out of 255 in each of
/// its colors, has no ink on it.
const BLANK: u8 = 24;
/// The narrowest gap between two words, as a share of their height. What's
/// narrower may be between two letters of the hidden text.
const GAP: f32 = 0.2;
/// Where to start in a line above or below, as a share of its height: its box
/// may begin in the gap already, right at what sticks out of the hidden text.
const START: f32 = 0.3;

/// What to paint to hide the text at `rect` in whole pixels, with the `words`
/// that were read in `image`. `None` if it's outside of the image.
pub fn around(rect: &Rect, image: &RgbaImage, words: &[Rect]) -> Option<Rect> {
    let room = rect.height * SHARE + PIXELS;
    let most = bounds(&rect.expand(room), image);
    let [mut x0, mut y0, mut x1, mut y1] = most;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let [left, top, right, bottom] = bounds(rect, image);
    let close = rect.expand(2.0 * room);
    let close = |word: &&Rect| word.overlap_area(&close) > 0.0;
    let words: Vec<&Rect> = words.iter().filter(close).collect();
    let paper = paper(image, x0..x1, y0..y1);

    let (wide, high) = (right - left, bottom - top);
    let column = |x| is_blank(image, paper, x..x + 1, top..bottom);
    for word in words.iter().filter(|word| on_one_line(word, rect)) {
        let gap = (word.height * GAP).round() as i32;
        if word.x >= rect.right() - 1.0 {
            let start = word.x.floor() as i32 - right;
            let blank = |at| column(right + at);
            x1 = x1.min(right + reach(blank, wide, most[2] - right, start, gap));
        } else if word.right() <= rect.x + 1.0 {
            let start = left - word.right().ceil() as i32;
            let blank = |at| column(left - 1 - at);
            x0 = x0.max(left - reach(blank, wide, left - most[0], start, gap));
        }
    }

    let row = |y| is_blank(image, paper, x0..x1, y..y + 1);
    let across = |word: &&&Rect| word.x < x1 as f32 && word.right() > x0 as f32;
    for word in words.iter().filter(across) {
        let middle = word.y + word.height / 2.0;
        if middle > rect.bottom() {
            let start = (word.y + word.height * START).floor() as i32 - bottom;
            let blank = |at| row(bottom + at);
            y1 = y1.min(bottom + reach(blank, high, most[3] - bottom, start, 1));
        } else if middle < rect.y {
            let start = top - (word.bottom() - word.height * START).ceil() as i32;
            let blank = |at| row(top - 1 - at);
            y0 = y0.max(top - reach(blank, high, top - most[1], start, 1));
        }
    }
    Some(Rect {
        x: x0 as f32,
        y: y0 as f32,
        width: (x1 - x0) as f32,
        height: (y1 - y0) as f32,
    })
}

/// How far a box reaches out on one side of its text, `room` pixels at most.
///
/// `blank` tells which rows or columns of pixels have no ink in them. They're
/// numbered from the edge of the text: 0 is the first one outside, -1 the last
/// one inside, and the text is `size` wide. There's a word on this side. From
/// `start` in it, the way leads back to the first blank one, which is in the
/// gap between the two, and the box ends in the middle of that gap. Whatever
/// comes before it is covered, as it may belong to the text. Without a gap of
/// at least `gap`, the box takes all the room.
fn reach(blank: impl Fn(i32) -> bool, size: i32, room: i32, start: i32, gap: i32) -> i32 {
    let Some(between) = (0..=start.max(0)).rev().find(|&at| blank(at)) else {
        return room;
    };
    let Some(word) = (between..2 * room).find(|&at| !blank(at)) else {
        return room;
    };
    let text = (-size..between).rev().find(|&at| !blank(at));
    let after = text.unwrap_or(-size - 1) + 1;
    if word - after < gap {
        return room;
    }
    // Never less than what the OCR takes for the text
    ((after + word + 1) / 2).clamp(0, room)
}

/// Whether the middle of one lies beside the other.
fn on_one_line(a: &Rect, b: &Rect) -> bool {
    let beside = |a: &Rect, b: &Rect| {
        let middle = a.y + a.height / 2.0;
        middle > b.y && middle < b.bottom()
    };
    beside(a, b) || beside(b, a)
}

/// The color behind the text in these pixels: the one that most of them have.
/// Colors that differ by a few steps count as the same.
fn paper(image: &RgbaImage, columns: Range<i32>, rows: Range<i32>) -> Rgba<u8> {
    let mut seen = vec![0u32; 1 << 15];
    let kind = |Rgba([red, green, blue, _]): &Rgba<u8>| {
        usize::from(red >> 3) << 10 | usize::from(green >> 3) << 5 | usize::from(blue >> 3)
    };
    let mut paper = Rgba([255; 4]);
    for (x, y) in pixels(columns, rows) {
        let pixel = image.get_pixel(x, y);
        seen[kind(pixel)] += 1;
        if seen[kind(pixel)] > seen[kind(&paper)] {
            paper = *pixel;
        }
    }
    paper
}

/// Whether there's only paper in these pixels.
fn is_blank(image: &RgbaImage, paper: Rgba<u8>, columns: Range<i32>, rows: Range<i32>) -> bool {
    pixels(columns, rows).all(|(x, y)| {
        let Some(pixel) = image.get_pixel_checked(x, y) else {
            return false;
        };
        let mut colors = pixel.0.iter().zip(&paper.0);
        colors.all(|(a, b)| a.abs_diff(*b) <= BLANK)
    })
}

fn pixels(columns: Range<i32>, rows: Range<i32>) -> impl Iterator<Item = (u32, u32)> {
    rows.flat_map(move |y| columns.clone().map(move |x| (x as u32, y as u32)))
}

fn bounds(rect: &Rect, image: &RgbaImage) -> [i32; 4] {
    let (x0, y0, x1, y1) = rect.pixel_bounds(image.width(), image.height());
    [x0, y0, x1, y1].map(|at| at as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER: Rgba<u8> = Rgba([255, 255, 255, 255]);
    const INK: Rgba<u8> = Rgba([20, 20, 60, 255]);
    /// The hidden text on every page here. It gets 6 pixels of room.
    const TEXT: Rect = rect(50.0, 40.0, 60.0, 20.0);

    const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    /// A page with `TEXT` and these other words on it: letters like `l`, one
    /// pixel wide and three apart, and one at each word's end.
    fn page(words: &[Rect]) -> RgbaImage {
        let mut page = RgbaImage::from_pixel(200, 120, PAPER);
        for word in words.iter().chain([&TEXT]) {
            let [x0, y0, x1, y1] = bounds(word, &page);
            for (x, y) in pixels(x0..x1, y0..y1) {
                if (x as i32 - x0) % 4 == 0 || x as i32 == x1 - 1 {
                    page.put_pixel(x, y, INK);
                }
            }
        }
        page
    }

    #[test]
    fn a_box_gets_room_on_every_side() {
        let all = Some(rect(44.0, 34.0, 72.0, 32.0));
        assert_eq!(around(&TEXT, &page(&[]), &[TEXT]), all);
    }

    #[test]
    fn boxes_at_and_past_the_edges_are_cut_to_the_image() {
        let page = page(&[]);
        let corner = around(&rect(-20.0, 110.0, 30.0, 10.0), &page, &[]);
        assert_eq!(corner, Some(rect(0.0, 106.0, 14.0, 14.0)));
        assert_eq!(around(&rect(300.0, 200.0, 10.0, 10.0), &page, &[]), None);
    }

    #[test]
    fn a_box_ends_before_the_lines_above_and_below() {
        let above = rect(20.0, 17.0, 100.0, 20.0);
        let below = rect(60.0, 64.0, 80.0, 20.0);
        // The tail of a letter sticks out of the text by 2 pixels.
        let tail = rect(70.0, 60.0, 3.0, 2.0);
        let page = page(&[above, below, tail]);
        // Halfway between 37 and 40, and between 62 and 64
        let boxed = around(&TEXT, &page, &[above, TEXT, below]);
        assert_eq!(boxed, Some(rect(44.0, 38.0, 72.0, 25.0)));
        // Not even when the line's box begins higher than its letters.
        let loose = rect(60.0, 60.0, 80.0, 24.0);
        assert_eq!(around(&TEXT, &page, &[above, TEXT, loose]), boxed);
        // Whatever isn't text may be cut into.
        let all = Some(rect(44.0, 34.0, 72.0, 32.0));
        assert_eq!(around(&TEXT, &page, &[TEXT]), all);
    }

    #[test]
    fn a_box_ends_before_the_words_beside_it() {
        let before = rect(5.0, 40.0, 40.0, 20.0);
        let after = rect(114.0, 42.0, 40.0, 20.0);
        let page = page(&[before, after]);
        // Halfway between 45 and 50, and between 110 and 114
        let boxed = around(&TEXT, &page, &[before, TEXT, after]);
        assert_eq!(boxed, Some(rect(47.0, 34.0, 65.0, 32.0)));
        // What's twice as far as the box reaches makes no difference.
        let far = [rect(5.0, 40.0, 33.0, 20.0), rect(122.0, 40.0, 30.0, 20.0)];
        let all = Some(rect(44.0, 34.0, 72.0, 32.0));
        assert_eq!(around(&TEXT, &self::page(&far), &far), all);
    }

    #[test]
    fn a_letter_the_box_missed_is_covered() {
        // As close as letters are, and no closer.
        let letter = rect(113.0, 40.0, 10.0, 20.0);
        let all = Some(rect(44.0, 34.0, 72.0, 32.0));
        assert_eq!(around(&TEXT, &page(&[letter]), &[TEXT, letter]), all);
        let word = rect(114.0, 40.0, 10.0, 20.0);
        let boxed = around(&TEXT, &page(&[word]), &[TEXT, word]);
        assert_eq!(boxed, Some(rect(44.0, 34.0, 68.0, 32.0)));
    }

    #[test]
    fn without_a_gap_a_box_takes_all_the_room() {
        let all = Some(rect(44.0, 34.0, 72.0, 32.0));
        let below = rect(60.0, 63.0, 80.0, 20.0);
        // A letter that reaches down into the next line
        let tail = rect(70.0, 60.0, 3.0, 8.0);
        assert_eq!(around(&TEXT, &page(&[below, tail]), &[TEXT, below]), all);
        // Text on a photo
        let photo = RgbaImage::from_fn(200, 120, |x, y| {
            Rgba([x as u8, y as u8, (x * 37 + y * 91) as u8, 255])
        });
        assert_eq!(around(&TEXT, &photo, &[TEXT, below]), all);
    }

    #[test]
    fn two_hidden_lines_leave_nothing_between_them() {
        let next = rect(50.0, 66.0, 60.0, 20.0);
        // Below the first line's letters, something nobody read.
        let mut page = page(&[next, rect(60.0, 61.0, 30.0, 2.0)]);
        for text in [TEXT, next] {
            let boxed = around(&text, &page.clone(), &[TEXT, next]).unwrap();
            crate::burn::fill(&mut page, &boxed);
        }
        assert!(page.pixels().all(|pixel| *pixel != INK));
    }
}
