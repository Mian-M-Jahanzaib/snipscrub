//! Finds areas that look like text but that no word box covers.
//!
//! The OCR engine sometimes skips a word while reading the words around it
//! (docs/decisions/0008). Text is made of sharp changes in brightness, so
//! this module marks those changes ("ink"), erases the ink inside the words
//! the engine returned, and groups what's left into text-shaped areas.
//! Long straight edges (separators, underlines, the outline of a button or
//! a highlighted row) are dropped first, so they can't join text to its
//! surroundings.

use image::{Rgba, RgbaImage};

use crate::Rect;

/// Brightness difference between neighboring pixels that counts as ink.
/// Light gray borders on white (a difference of about 30) stay below it.
const EDGE: i16 = 40;
/// Vertical edges longer than this are lines (a separator, the side of a
/// panel), not part of a letter, and are dropped.
const MAX_STROKE: usize = 100;
/// Horizontal edges longer than this are rules, underlines or the top of a
/// button, and are dropped. The longest letter, an em dash, is about as wide
/// as text is tall.
const MAX_RULE: usize = 48;
/// Ink is grouped in square cells this many pixels wide.
const CELL: usize = 4;
/// Ink pixels a cell needs to count as inky.
const MIN_INK_PER_CELL: u16 = 2;
/// Gaps of up to this many cells along a row are bridged, joining letters
/// and words into runs.
const BRIDGE: usize = 3;
/// How far a word's ink may spill past its box, as a share of its height.
const WORD_MARGIN: f32 = 0.25;
/// Size limits of a text-shaped area, in pixels. Taller areas are pictures.
const MIN_HEIGHT: f32 = 6.0;
const MAX_HEIGHT: f32 = 200.0;
const MIN_WIDTH: f32 = 10.0;
/// Text runs are wider than tall. Squarer areas are mostly icons and avatars.
const MIN_ASPECT: f32 = 1.5;
/// Share of an area's cells that must be inky.
const MIN_DENSITY: f32 = 0.35;
/// Share of an area's pixel columns that must cross the side of a vertical
/// stroke. Letters are full of them; lines and box edges have almost none.
const MIN_STROKE_COLUMNS: f32 = 0.25;
/// Pixel rows that must cross the side of a vertical stroke, at least this
/// many and this share of the area's height. Letters have strokes almost
/// top to bottom; dotted lines and "..." don't.
const MIN_STROKE_ROWS: usize = 4;
const MIN_STROKE_ROW_SHARE: f32 = 0.6;

/// A pixel is ink when its brightness differs from the area's most common
/// brightness (the background) by more than this.
const INK_CONTRAST: u8 = 40;

/// The pixel differs from its right-hand neighbor: the side of a vertical stroke.
const ACROSS: u8 = 1;
/// The pixel differs from the one below it: the top or bottom of a stroke.
const DOWN: u8 = 2;

/// A pixel's brightness, 0 (black) to 255 (white).
pub(crate) fn luma(p: &Rgba<u8>) -> u8 {
    ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8
}

/// The tight box around the ink in `area`: pixels that stand out from the
/// area's most common brightness. `None` if nothing does.
pub(crate) fn ink_box(image: &RgbaImage, area: &Rect) -> Option<Rect> {
    let (width, height) = image.dimensions();
    let (x0, y0, x1, y1) = area.pixel_bounds(width, height);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mut histogram = [0u32; 256];
    for y in y0..y1 {
        for x in x0..x1 {
            histogram[luma(image.get_pixel(x, y)) as usize] += 1;
        }
    }
    let background = (0..256).max_by_key(|&l| histogram[l]).unwrap_or(0) as u8;
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for y in y0..y1 {
        for x in x0..x1 {
            if luma(image.get_pixel(x, y)).abs_diff(background) > INK_CONTRAST {
                left = left.min(x);
                right = right.max(x);
                top = top.min(y);
                bottom = bottom.max(y);
            }
        }
    }
    (left <= right).then(|| Rect {
        x: left as f32,
        y: top as f32,
        width: (right + 1 - left) as f32,
        height: (bottom + 1 - top) as f32,
    })
}

/// Where the ink is in one image.
pub struct InkMap {
    width: usize,
    height: usize,
    ink: Vec<u8>,
}

impl InkMap {
    pub fn new(image: &RgbaImage) -> Self {
        let (width, height) = (image.width() as usize, image.height() as usize);
        let luma: Vec<i16> = image.pixels().map(|p| luma(p) as i16).collect();
        let mut ink = vec![0u8; width * height];
        for y in 0..height {
            for x in 0..width {
                let i = y * width + x;
                if x + 1 < width && (luma[i] - luma[i + 1]).abs() >= EDGE {
                    ink[i] |= ACROSS;
                }
                if y + 1 < height && (luma[i] - luma[i + width]).abs() >= EDGE {
                    ink[i] |= DOWN;
                }
            }
        }
        drop_long_vertical_edges(&mut ink, width, height);
        drop_long_horizontal_edges(&mut ink, width);
        Self { width, height, ink }
    }

    /// Erases the ink inside each word box, grown a little because ink
    /// spills past the box.
    pub fn erase_words(&mut self, words: &[Rect]) {
        for rect in words {
            let margin = (rect.height * WORD_MARGIN).max(2.0);
            let (x0, y0, x1, y1) = self.bounds(&rect.expand(margin));
            for y in y0..y1 {
                self.ink[y * self.width + x0..y * self.width + x1].fill(0);
            }
        }
    }

    /// Areas of the remaining ink that look like text.
    pub fn text_areas(&self) -> Vec<Rect> {
        let cols = self.width.div_ceil(CELL);
        let rows = self.height.div_ceil(CELL);
        let mut counts = vec![0u16; cols * rows];
        for y in 0..self.height {
            let row = &self.ink[y * self.width..(y + 1) * self.width];
            for (x, _) in row.iter().enumerate().filter(|(_, bits)| **bits != 0) {
                counts[(y / CELL) * cols + x / CELL] += 1;
            }
        }
        let inky: Vec<bool> = counts.iter().map(|&c| c >= MIN_INK_PER_CELL).collect();
        let joined = bridge_rows(&inky, cols, rows);

        let mut seen = vec![false; cols * rows];
        let mut areas = Vec::new();
        for start in 0..cols * rows {
            if !joined[start] || seen[start] {
                continue;
            }
            let blob = flood(&joined, &inky, &mut seen, cols, rows, start);
            let rect = self.cell_rect(&blob);
            let density = blob.inky_cells as f32 / blob.cell_count() as f32;
            let text_shaped = (MIN_HEIGHT..=MAX_HEIGHT).contains(&rect.height)
                && rect.width >= MIN_WIDTH
                && rect.width >= MIN_ASPECT * rect.height
                && density >= MIN_DENSITY;
            if text_shaped && self.has_strokes(&rect) {
                areas.push(rect);
            }
        }
        areas
    }

    /// Whether `rect` crosses enough sides of vertical strokes to be text.
    fn has_strokes(&self, rect: &Rect) -> bool {
        let (x0, y0, x1, y1) = self.bounds(rect);
        let mut columns = vec![false; x1 - x0];
        let mut rows = 0;
        for y in y0..y1 {
            let row = &self.ink[y * self.width + x0..y * self.width + x1];
            let mut row_has = false;
            for (x, _) in row
                .iter()
                .enumerate()
                .filter(|(_, bits)| *bits & ACROSS != 0)
            {
                columns[x] = true;
                row_has = true;
            }
            rows += usize::from(row_has);
        }
        let stroke_columns = columns.iter().filter(|&&c| c).count();
        rows >= MIN_STROKE_ROWS
            && rows as f32 >= MIN_STROKE_ROW_SHARE * (y1 - y0) as f32
            && stroke_columns as f32 >= MIN_STROKE_COLUMNS * columns.len() as f32
    }

    /// The part of `rect` inside the image, in whole pixels.
    fn bounds(&self, rect: &Rect) -> (usize, usize, usize, usize) {
        let (x0, y0, x1, y1) = rect.pixel_bounds(self.width as u32, self.height as u32);
        (x0 as usize, y0 as usize, x1 as usize, y1 as usize)
    }

    /// A blob's cells as a rectangle in image pixels.
    fn cell_rect(&self, blob: &Blob) -> Rect {
        let x = blob.min_col * CELL;
        let y = blob.min_row * CELL;
        let right = ((blob.max_col + 1) * CELL).min(self.width);
        let bottom = ((blob.max_row + 1) * CELL).min(self.height);
        Rect {
            x: x as f32,
            y: y as f32,
            width: (right - x) as f32,
            height: (bottom - y) as f32,
        }
    }
}

/// Clears every vertical edge running longer than [`MAX_STROKE`]. Sweeps
/// row by row, keeping each column's open run, which is much faster on large
/// screenshots than walking down the columns.
fn drop_long_vertical_edges(ink: &mut [u8], width: usize, height: usize) {
    let mut start = vec![0usize; width];
    for y in 0..=height {
        for x in 0..width {
            if y < height && ink[y * width + x] & ACROSS != 0 {
                continue;
            }
            if y - start[x] > MAX_STROKE {
                for yy in start[x]..y {
                    ink[yy * width + x] &= !ACROSS;
                }
            }
            start[x] = y + 1;
        }
    }
}

/// Clears every horizontal edge running longer than [`MAX_RULE`].
fn drop_long_horizontal_edges(ink: &mut [u8], width: usize) {
    if width == 0 {
        return;
    }
    for row in ink.chunks_exact_mut(width) {
        let mut start = 0;
        for x in 0..=width {
            if x < width && row[x] & DOWN != 0 {
                continue;
            }
            if x - start > MAX_RULE {
                for bits in &mut row[start..x] {
                    *bits &= !DOWN;
                }
            }
            start = x + 1;
        }
    }
}

/// Fills short gaps between inky cells along each row.
fn bridge_rows(inky: &[bool], cols: usize, rows: usize) -> Vec<bool> {
    let mut joined = inky.to_vec();
    for row in 0..rows {
        let mut last: Option<usize> = None;
        for col in 0..cols {
            if !inky[row * cols + col] {
                continue;
            }
            if let Some(prev) = last {
                let gap = col - prev - 1;
                if (1..=BRIDGE).contains(&gap) {
                    joined[row * cols + prev + 1..row * cols + col].fill(true);
                }
            }
            last = Some(col);
        }
    }
    joined
}

/// A group of touching cells.
struct Blob {
    min_col: usize,
    max_col: usize,
    min_row: usize,
    max_row: usize,
    inky_cells: usize,
}

impl Blob {
    fn cell_count(&self) -> usize {
        (self.max_col - self.min_col + 1) * (self.max_row - self.min_row + 1)
    }
}

/// Collects every cell touching `start` (including diagonally).
fn flood(
    joined: &[bool],
    inky: &[bool],
    seen: &mut [bool],
    cols: usize,
    rows: usize,
    start: usize,
) -> Blob {
    let mut blob = Blob {
        min_col: start % cols,
        max_col: start % cols,
        min_row: start / cols,
        max_row: start / cols,
        inky_cells: 0,
    };
    let mut stack = vec![start];
    seen[start] = true;
    while let Some(i) = stack.pop() {
        let (row, col) = (i / cols, i % cols);
        blob.min_col = blob.min_col.min(col);
        blob.max_col = blob.max_col.max(col);
        blob.min_row = blob.min_row.min(row);
        blob.max_row = blob.max_row.max(row);
        blob.inky_cells += usize::from(inky[i]);
        for next_row in row.saturating_sub(1)..=(row + 1).min(rows - 1) {
            for next_col in col.saturating_sub(1)..=(col + 1).min(cols - 1) {
                let j = next_row * cols + next_col;
                if joined[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
    }
    blob
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_box_fits_the_text_and_ignores_empty_areas() {
        let mut image = RgbaImage::from_pixel(50, 20, Rgba([30, 30, 30, 255]));
        for x in 10..20 {
            for y in 5..9 {
                image.put_pixel(x, y, Rgba([220, 220, 220, 255]));
            }
        }
        let all = Rect {
            x: 0.0,
            y: 0.0,
            width: 50.0,
            height: 20.0,
        };
        let found = ink_box(&image, &all).expect("ink");
        assert_eq!(
            (found.x, found.y, found.width, found.height),
            (10.0, 5.0, 10.0, 4.0)
        );
        let empty = Rect {
            x: 30.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
        };
        assert_eq!(ink_box(&image, &empty), None);
    }

    const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
    const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);
    const BLUE: Rgba<u8> = Rgba([29, 155, 209, 255]);

    fn blank(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_pixel(width, height, WHITE)
    }

    fn fill_with(image: &mut RgbaImage, x0: u32, y0: u32, x1: u32, y1: u32, color: Rgba<u8>) {
        for y in y0..y1 {
            for x in x0..x1 {
                image.put_pixel(x, y, color);
            }
        }
    }

    fn fill(image: &mut RgbaImage, x0: u32, y0: u32, x1: u32, y1: u32) {
        fill_with(image, x0, y0, x1, y1, BLACK);
    }

    /// Thin 12px-tall bars 4px apart, from `x` to about `x + 80`: roughly
    /// what a word looks like to the ink finder.
    fn draw_word(image: &mut RgbaImage, x: u32, y: u32) {
        for i in 0..20 {
            fill(image, x + i * 4, y, x + i * 4 + 1, y + 12);
        }
    }

    fn areas(image: &RgbaImage, covered: &[Rect]) -> Vec<Rect> {
        let mut ink = InkMap::new(image);
        ink.erase_words(covered);
        ink.text_areas()
    }

    #[test]
    fn finds_uncovered_text() {
        let mut image = blank(200, 40);
        draw_word(&mut image, 20, 14);
        let found = areas(&image, &[]);
        assert_eq!(found.len(), 1);
        let a = found[0];
        assert!(a.x <= 20.0 && a.right() >= 97.0, "{a:?}");
        assert!(a.y <= 14.0 && a.bottom() >= 26.0, "{a:?}");
    }

    #[test]
    fn finds_a_skipped_word_beside_a_read_one() {
        let mut image = blank(300, 40);
        draw_word(&mut image, 10, 14);
        draw_word(&mut image, 150, 14);
        let read = Rect {
            x: 10.0,
            y: 14.0,
            width: 77.0,
            height: 12.0,
        };
        let found = areas(&image, &[read]);
        assert_eq!(found.len(), 1);
        assert!(found[0].x >= 140.0 && found[0].x <= 150.0, "{:?}", found[0]);
    }

    #[test]
    fn finds_text_on_a_wide_highlight() {
        // A selected list item: a short word on a long colored bar. The
        // bar's edges must not swallow the word.
        let mut image = blank(300, 50);
        fill_with(&mut image, 10, 10, 290, 42, BLUE);
        draw_word(&mut image, 30, 20);
        let found = areas(&image, &[]);
        assert_eq!(found.len(), 1);
        assert!(found[0].width < 120.0, "{:?}", found[0]);
    }

    #[test]
    fn finds_text_beside_a_long_separator() {
        let mut image = blank(200, 300);
        fill(&mut image, 100, 0, 101, 300);
        draw_word(&mut image, 10, 140);
        let found = areas(&image, &[]);
        assert_eq!(found.len(), 1);
        assert!(found[0].height < 30.0, "{:?}", found[0]);
    }

    #[test]
    fn ignores_text_inside_word_boxes() {
        let mut image = blank(200, 40);
        draw_word(&mut image, 20, 14);
        let word = Rect {
            x: 20.0,
            y: 14.0,
            width: 77.0,
            height: 12.0,
        };
        assert!(areas(&image, &[word]).is_empty());
    }

    #[test]
    fn ignores_box_outlines() {
        let mut image = blank(200, 60);
        fill(&mut image, 20, 10, 171, 11);
        fill(&mut image, 20, 50, 171, 51);
        fill(&mut image, 20, 10, 21, 51);
        fill(&mut image, 170, 10, 171, 51);
        assert!(areas(&image, &[]).is_empty());
    }

    #[test]
    fn ignores_solid_and_thin_lines() {
        let mut image = blank(200, 40);
        fill(&mut image, 10, 10, 190, 11);
        fill(&mut image, 10, 20, 190, 26);
        assert!(areas(&image, &[]).is_empty());
    }

    #[test]
    fn ignores_dashed_lines() {
        let mut image = blank(200, 30);
        for x in (10..190).step_by(5) {
            // Row 12 sits on a cell border, so this line is two cells tall.
            fill(&mut image, x, 12, x + 3, 13);
        }
        assert!(areas(&image, &[]).is_empty());
    }

    #[test]
    fn ignores_dots() {
        // "......": as wide and inky as a short word, but the dots cover
        // only half the height of the cells they fall in.
        let mut image = blank(200, 40);
        for x in (20..60).step_by(6) {
            fill(&mut image, x, 22, x + 4, 26);
        }
        assert!(areas(&image, &[]).is_empty());
    }

    #[test]
    fn ignores_square_icons() {
        let mut image = blank(100, 100);
        for x in (30..50).step_by(3) {
            fill(&mut image, x, 30, x + 1, 50);
        }
        assert!(areas(&image, &[]).is_empty());
    }

    #[test]
    fn blank_and_tiny_images_have_no_text() {
        assert!(areas(&blank(50, 50), &[]).is_empty());
        assert!(areas(&blank(1, 1), &[]).is_empty());
    }

    #[test]
    fn long_edges_are_dropped_and_short_ones_kept() {
        // Two columns: a long vertical edge with a gap near the top, and a
        // short one. Each pixel also has a horizontal edge, which must stay.
        let height = MAX_STROKE + 20;
        let mut ink = vec![ACROSS | DOWN; 2 * height];
        ink[2 * 10] = 0;
        for y in 30..height {
            ink[2 * y + 1] = DOWN;
        }
        drop_long_vertical_edges(&mut ink, 2, height);
        let column = |x: usize| (0..height).map(|y| ink[2 * y + x]).collect::<Vec<_>>();
        assert!(
            column(0)[..10].iter().all(|&b| b == ACROSS | DOWN),
            "short run kept"
        );
        assert!(
            column(0)[11..].iter().all(|&b| b == DOWN),
            "long run dropped"
        );
        assert!(
            column(1)[..30].iter().all(|&b| b == ACROSS | DOWN),
            "other column kept"
        );

        let width = MAX_RULE + 1;
        let mut row = vec![DOWN; width];
        row.extend(vec![DOWN; MAX_RULE]);
        row.resize(2 * width, 0);
        drop_long_horizontal_edges(&mut row, width);
        assert!(row[..width].iter().all(|&b| b == 0), "long rule dropped");
        assert!(
            row[width..width + MAX_RULE].iter().all(|&b| b == DOWN),
            "short one kept"
        );
    }

    #[test]
    fn keeps_underscored_words_whole() {
        // "abc_def": the underscore must not split the word in two.
        let mut image = blank(200, 40);
        for i in 0..8 {
            fill(&mut image, 10 + i * 4, 14, 11 + i * 4, 26);
        }
        fill(&mut image, 42, 25, 58, 27);
        for i in 0..4 {
            fill(&mut image, 60 + i * 4, 14, 61 + i * 4, 26);
        }
        let found = areas(&image, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].x <= 10.0 && found[0].right() >= 73.0,
            "{:?}",
            found[0]
        );
    }
}
