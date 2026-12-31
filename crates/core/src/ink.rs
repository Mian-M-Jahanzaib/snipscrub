//! Finds areas that look like text but that no word box covers.
//!
//! The OCR engine sometimes skips a word while reading the words around it
//! (docs/decisions/0008). Text is made of sharp changes in brightness, so
//! this module marks those changes ("ink"), erases the ink inside the words
//! the engine returned, and groups what's left into text-shaped areas, one
//! per line of text. Long straight edges (separators, underlines, the
//! outline of a button or a highlighted row) are dropped first, so they
//! can't join text to its surroundings. Lines set close together touch
//! where a `g` reaches down to an `h`, so only the rows that letters have
//! their bodies in are grouped.

use image::{Rgba, RgbaImage};

use crate::Rect;

/// Brightness difference between neighboring pixels that counts as ink.
/// Light gray borders on white (a difference of about 30) stay below it.
const EDGE: u8 = 40;
/// Vertical edges longer than this are lines (a separator, the side of a
/// panel), not part of a letter, and are dropped.
const MAX_STROKE: usize = 100;
/// Horizontal edges longer than this are rules, underlines or the top of a
/// button, and are dropped. The longest letter, an em dash, is about as wide
/// as text is tall.
const MAX_RULE: usize = 48;
/// A pixel row's vertical strokes are counted per this many columns...
const CELL: usize = 4;
/// ...and summed over this many of those on either side.
const NEAR_CELLS: usize = 6;
/// Rows this close, up or down, are compared: about as far as an ascender or
/// descender reaches.
const NEAR_ROWS: usize = 10;
/// A row with less than one this-many-th of the strokes of the strongest row
/// near it holds only ascenders and descenders, not the bodies of letters.
const WEAK: u8 = 4;
/// Gaps of up to this many pixels along a row are bridged, joining letters
/// and words into runs.
const BRIDGE: usize = 14;
/// How far a word's ink may spill past its box, as a share of its height.
const WORD_MARGIN: f32 = 0.25;
/// Pieces of a line are joined over gaps of up to this share of its height:
/// a space, in large text that `BRIDGE` is too short for.
const JOIN: f32 = 1.1;
/// Two pieces with a gap of up to this share of an area's height between them
/// can be words of one line. Icons in a row are further apart.
const SPACE: f32 = 0.4;
/// How far ascenders and descenders may reach past the bodies of a line's
/// letters, as a share of the bodies' height.
const TAILS: f32 = 0.6;
/// Limits on the bodies of a line's letters, in pixels. Anything taller is a
/// picture.
const MIN_HEIGHT: usize = 5;
const MAX_HEIGHT: usize = 200;
const MIN_WIDTH: usize = 10;
/// Text runs are wider than tall. Squarer areas are mostly icons and avatars.
const MIN_ASPECT: f32 = 1.5;
/// Share of an area that its runs must fill. A line of text fills most of it,
/// but only a third or so when a word in it has a box drawn around it.
const MIN_FILL: f32 = 0.25;
/// Share of an area's pixel columns that must cross the side of a vertical
/// stroke. Letters are full of them; lines and box edges have almost none.
const MIN_STROKE_COLUMNS: f32 = 0.25;
/// Share of an area's pixel rows that must cross the side of a vertical
/// stroke. Letters have strokes almost top to bottom.
const MIN_STROKE_ROWS: f32 = 0.6;

/// Share of an area's pixels that must be about as bright as one another:
/// the background text is on. Leaves and grass in a photo have edges like
/// letters do, but nothing flat behind them.
const MIN_FLAT: f32 = 0.28;
/// How far around the letters that's looked for, in pixels.
const AROUND: usize = 1;
/// How far, up or down, brightness may be off and still count as the same.
const SAME_LUMA: usize = 8;

/// A pixel is ink when its brightness differs from the area's most common
/// brightness (the background) by more than this.
const INK_CONTRAST: u8 = 40;

/// The pixel differs from its right-hand neighbor: the side of a vertical stroke.
const ACROSS: u8 = 1;
/// The pixel differs from the one below it: the top or bottom of a stroke.
const DOWN: u8 = 2;
/// The pixel is ink in a row that letters have their bodies in.
const BODY: u8 = 4;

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
    luma: Vec<u8>,
    ink: Vec<u8>,
}

impl InkMap {
    pub fn new(image: &RgbaImage) -> Self {
        let (width, height) = (image.width() as usize, image.height() as usize);
        let luma: Vec<u8> = image.pixels().map(luma).collect();
        let mut ink = vec![0u8; width * height];
        for y in 0..height {
            for x in 0..width {
                let i = y * width + x;
                if x + 1 < width && luma[i].abs_diff(luma[i + 1]) >= EDGE {
                    ink[i] |= ACROSS;
                }
                if y + 1 < height && luma[i].abs_diff(luma[i + width]) >= EDGE {
                    ink[i] |= DOWN;
                }
            }
        }
        drop_long_vertical_edges(&mut ink, width, height);
        drop_long_horizontal_edges(&mut ink, width);
        mark_bodies(&mut ink, width);
        Self {
            width,
            height,
            luma,
            ink,
        }
    }

    /// Erases the ink inside each word box, grown a little because ink
    /// spills past the box.
    pub fn erase_words(&mut self, words: &[Rect]) {
        for rect in words {
            self.erase(&rect.expand((rect.height * WORD_MARGIN).max(2.0)));
        }
    }

    /// Erases boxes painted over the image, down to their edges.
    pub fn erase_boxes(&mut self, painted: &[Rect]) {
        for rect in painted {
            self.erase(&rect.expand(1.0));
        }
    }

    fn erase(&mut self, rect: &Rect) {
        let (x0, y0, x1, y1) = self.bounds(rect);
        for y in y0..y1 {
            self.ink[y * self.width + x0..y * self.width + x1].fill(0);
        }
    }

    /// Areas of the remaining ink that look like lines of text.
    pub fn text_areas(&self) -> Vec<Rect> {
        let pieces = self
            .blobs()
            .into_iter()
            .filter(|blob| self.is_lettering(blob))
            .map(|blob| Piece {
                area: self.with_tails(&blob),
                is_line: blob.is_line(),
            })
            .collect();
        join_pieces(pieces)
            .into_iter()
            .filter(|piece| piece.is_line)
            .map(|piece| piece.area)
            .collect()
    }

    /// How wide the widest piece of `area` is that has no gap in it but
    /// spaces: all of a line of text, but only an icon or two of a row of them.
    /// Ink that has been erased since counts too.
    pub fn widest_piece(&self, area: &Rect) -> f32 {
        let (x0, y0, x1, y1) = self.bounds(area);
        let luma = |x: usize, y: usize| self.luma[y * self.width + x];
        let has_ink = |&x: &usize| {
            (y0..y1).any(|y| {
                let here = luma(x, y);
                (x + 1 < x1 && here.abs_diff(luma(x + 1, y)) >= EDGE)
                    || (y + 1 < y1 && here.abs_diff(luma(x, y + 1)) >= EDGE)
            })
        };
        let pieces = join_near((x0..x1).filter(has_ink), (SPACE * area.height) as usize);
        let widths = pieces.iter().map(|piece| piece.end - piece.start);
        widths.max().unwrap_or(0) as f32
    }

    /// Groups of touching runs of ink, from the top down.
    fn blobs(&self) -> Vec<Blob> {
        let mut blobs: Vec<Blob> = Vec::new();
        // Where a blob that was joined to another one went.
        let mut joined: Vec<usize> = Vec::new();
        let mut above: Vec<(Run, usize)> = Vec::new();
        for y in 0..self.height {
            let mut here = Vec::with_capacity(above.len());
            let mut first = 0;
            for run in self.runs(y) {
                let mut blob = blobs.len();
                blobs.push(Blob::new(run, y));
                joined.push(blob);
                // Runs that end before this one starts touch none after it.
                while above.get(first).is_some_and(|(r, _)| r.end < run.start) {
                    first += 1;
                }
                for &(_, other) in above[first..]
                    .iter()
                    .take_while(|(r, _)| r.start <= run.end)
                {
                    let other = follow(&mut joined, other);
                    if other != blob {
                        let (into, from) = (other.min(blob), other.max(blob));
                        let part = blobs[from];
                        blobs[into].add(&part);
                        joined[from] = into;
                        blob = into;
                    }
                }
                here.push((run, blob));
            }
            above = here;
        }
        (0..blobs.len())
            .filter(|&i| joined[i] == i)
            .map(|i| blobs[i])
            .collect()
    }

    /// The runs of body ink in row `y`, with short gaps bridged.
    fn runs(&self, y: usize) -> Vec<Run> {
        let row = &self.ink[y * self.width..(y + 1) * self.width];
        let body = row.iter().enumerate().filter(|(_, bits)| *bits & BODY != 0);
        join_near(body.map(|(x, _)| x), BRIDGE)
    }

    /// Whether a blob is as tall and full as letters are, crosses enough sides
    /// of vertical strokes to be some, and lies on a flat background.
    fn is_lettering(&self, blob: &Blob) -> bool {
        let (width, height) = blob.size();
        if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&height)
            || (blob.filled as f32) < MIN_FILL * (width * height) as f32
        {
            return false;
        }
        let mut columns = vec![false; width];
        let mut rows = 0;
        for y in blob.top..blob.bottom {
            let row = &self.ink[y * self.width + blob.left..y * self.width + blob.right];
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
        rows as f32 >= MIN_STROKE_ROWS * height as f32
            && stroke_columns as f32 >= MIN_STROKE_COLUMNS * width as f32
            && self.is_flat(blob)
    }

    /// Whether the letters in `blob` lie on something flat. Small bold ones
    /// leave little of it between them, so this looks around them too.
    fn is_flat(&self, blob: &Blob) -> bool {
        let (left, right) = (blob.left.saturating_sub(AROUND), blob.right + AROUND);
        let (top, bottom) = (blob.top.saturating_sub(AROUND), blob.bottom + AROUND);
        let (right, bottom) = (right.min(self.width), bottom.min(self.height));
        let mut histogram = [0usize; 256];
        for y in top..bottom {
            for &luma in &self.luma[y * self.width + left..y * self.width + right] {
                histogram[usize::from(luma)] += 1;
            }
        }
        let background = histogram
            .windows(2 * SAME_LUMA + 1)
            .map(|near| near.iter().sum::<usize>())
            .max()
            .unwrap_or(0);
        let pixels = (right - left) * (bottom - top);
        background as f32 >= MIN_FLAT * pixels as f32
    }

    /// The blob's box, grown to take in the ascenders and descenders on it.
    fn with_tails(&self, blob: &Blob) -> Rect {
        let reach = ((blob.bottom - blob.top) as f32 * TAILS).ceil() as usize;
        // Ink on its own: a body in the row is the next line's.
        let is_tail = |y: usize| {
            let row = &self.ink[y * self.width + blob.left..y * self.width + blob.right];
            row.iter().any(|&bits| bits != 0) && row.iter().all(|bits| bits & BODY == 0)
        };
        let top = (blob.top.saturating_sub(reach)..blob.top)
            .rev()
            .take_while(|&y| is_tail(y))
            .last()
            .unwrap_or(blob.top);
        let bottom = (blob.bottom..(blob.bottom + reach).min(self.height))
            .take_while(|&y| is_tail(y))
            .last()
            .map_or(blob.bottom, |y| y + 1);
        Rect {
            x: blob.left as f32,
            y: top as f32,
            width: (blob.right - blob.left) as f32,
            height: (bottom - top) as f32,
        }
    }

    /// The part of `rect` inside the image, in whole pixels.
    fn bounds(&self, rect: &Rect) -> (usize, usize, usize, usize) {
        let (x0, y0, x1, y1) = rect.pixel_bounds(self.width as u32, self.height as u32);
        (x0 as usize, y0 as usize, x1 as usize, y1 as usize)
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

/// Marks the ink in rows that letters have their bodies in: those with
/// about as many sides of vertical strokes as the strongest row near them.
/// What's left out is the sparse ink between lines, of ascenders and
/// descenders, and rows with no vertical stroke at all, such as rules. Close
/// to the end of a line there are few letters to go by, so two descenders
/// there can still tie it to the next line.
fn mark_bodies(ink: &mut [u8], width: usize) {
    if width == 0 {
        return;
    }
    let height = ink.len() / width;
    let cells = width.div_ceil(CELL);
    let mut strokes = vec![0u8; cells * height];
    let mut counts = vec![0u8; cells];
    for (row, strokes) in ink.chunks_exact(width).zip(strokes.chunks_exact_mut(cells)) {
        for (count, cell) in counts.iter_mut().zip(row.chunks(CELL)) {
            *count = cell.iter().map(|bits| bits & ACROSS).sum();
        }
        let mut sum: u8 = counts.iter().take(NEAR_CELLS).sum();
        for (i, stroke) in strokes.iter_mut().enumerate() {
            sum += counts.get(i + NEAR_CELLS).copied().unwrap_or(0);
            *stroke = sum;
            sum -= i.checked_sub(NEAR_CELLS).map_or(0, |gone| counts[gone]);
        }
    }

    let mut strongest = vec![0u8; cells];
    for y in 0..height {
        strongest.fill(0);
        let near = y.saturating_sub(NEAR_ROWS)..(y + NEAR_ROWS + 1).min(height);
        for row in strokes[near.start * cells..near.end * cells].chunks_exact(cells) {
            for (most, &stroke) in strongest.iter_mut().zip(row) {
                *most = (*most).max(stroke);
            }
        }
        let here = &strokes[y * cells..(y + 1) * cells];
        for (i, cell) in ink[y * width..(y + 1) * width].chunks_mut(CELL).enumerate() {
            if here[i] > 0 && here[i] >= strongest[i].div_ceil(WEAK) {
                for bits in cell.iter_mut().filter(|bits| **bits != 0) {
                    *bits |= BODY;
                }
            }
        }
    }
}

/// Neighboring ink in one pixel row, from `start` up to `end`.
#[derive(Clone, Copy)]
struct Run {
    start: usize,
    end: usize,
}

/// Runs of the `columns` that have ink, from left to right, with gaps of up to
/// `bridge` columns bridged.
fn join_near(columns: impl Iterator<Item = usize>, bridge: usize) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for x in columns {
        match runs.last_mut() {
            Some(run) if x - run.end <= bridge => run.end = x + 1,
            _ => runs.push(Run {
                start: x,
                end: x + 1,
            }),
        }
    }
    runs
}

/// A group of runs that touch each other from row to row.
#[derive(Clone, Copy)]
struct Blob {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    /// How many pixels its runs hold.
    filled: usize,
}

impl Blob {
    fn new(run: Run, y: usize) -> Self {
        Self {
            left: run.start,
            top: y,
            right: run.end,
            bottom: y + 1,
            filled: run.end - run.start,
        }
    }

    fn size(&self) -> (usize, usize) {
        (self.right - self.left, self.bottom - self.top)
    }

    /// Whether it's as wide as a line of text, or at least a word of one.
    fn is_line(&self) -> bool {
        let (width, height) = self.size();
        width >= MIN_WIDTH && width as f32 >= MIN_ASPECT * height as f32
    }

    fn add(&mut self, other: &Blob) {
        self.left = self.left.min(other.left);
        self.top = self.top.min(other.top);
        self.right = self.right.max(other.right);
        self.bottom = self.bottom.max(other.bottom);
        self.filled += other.filled;
    }
}

/// Lettering, and whether it's wide enough to be text by itself. A single
/// letter or an icon isn't, but it may belong to a line beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    area: Rect,
    is_line: bool,
}

/// `pieces` with those that lie side by side on one line, close together,
/// joined into one.
fn join_pieces(mut pieces: Vec<Piece>) -> Vec<Piece> {
    let mut joined: Vec<Piece> = Vec::with_capacity(pieces.len());
    // From left to right, so each piece joins what's left of it.
    pieces.sort_by(|a, b| a.area.x.total_cmp(&b.area.x));
    for piece in pieces {
        let before = joined
            .iter_mut()
            .find(|before| on_one_line(&before.area, &piece.area));
        match before {
            Some(before) => {
                before.area = before.area.union(&piece.area);
                before.is_line |= piece.is_line;
            }
            None => joined.push(piece),
        }
    }
    joined.sort_by(|a, b| {
        let (a, b) = (&a.area, &b.area);
        a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
    });
    joined
}

/// Whether `b`, which starts right of where `a` does, carries on its line.
fn on_one_line(a: &Rect, b: &Rect) -> bool {
    let (low, high) = (a.height.min(b.height), a.height.max(b.height));
    let shared = a.bottom().min(b.bottom()) - a.y.max(b.y);
    shared > low / 2.0 && high < 2.0 * low && b.x - a.right() <= JOIN * low
}

/// The blob that `blob` is part of by now.
fn follow(joined: &mut [usize], mut blob: usize) -> usize {
    while joined[blob] != blob {
        joined[blob] = joined[joined[blob]];
        blob = joined[blob];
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
    fn finds_small_bold_text() {
        // Between strokes this close, little of the background is left.
        let mut image = blank(200, 40);
        for (i, shade) in (0..11).flat_map(|_| [0, 90, 255, 170, 60]).enumerate() {
            let x = 20 + i as u32;
            fill_with(
                &mut image,
                x,
                14,
                x + 1,
                21,
                Rgba([shade, shade, shade, 255]),
            );
        }
        assert_eq!(areas(&image, &[]).len(), 1);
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
    fn keeps_lines_set_close_together_apart() {
        // Three lines of different lengths, 16 px apart. Every fifth letter
        // reaches down to the next line, as a `g` does to an `h`.
        let mut image = blank(400, 80);
        for (line, letters) in [80, 20, 50].into_iter().enumerate() {
            let y = 10 + 16 * line as u32;
            for i in 0..letters {
                let bottom = if i % 5 == 2 { y + 16 } else { y + 9 };
                fill(&mut image, 10 + i * 4, y, 11 + i * 4, bottom);
            }
        }
        let found = areas(&image, &[]);
        let widths: Vec<f32> = found.iter().map(|a| a.width).collect();
        assert_eq!(widths, [318.0, 78.0, 198.0], "{found:?}");
        // Each with the descenders around it, but not with a second line.
        assert!(found.iter().all(|a| a.height < 24.0), "{found:?}");
    }

    #[test]
    fn joins_the_pieces_of_a_line_of_large_text() {
        let piece = |x: f32, y: f32, width: f32, height: f32| Piece {
            area: Rect {
                x,
                y,
                width,
                height,
            },
            is_line: width > 1.5 * height,
        };
        // "+44 20 7946", 22 px apart: a space in text 21 px tall. "20" is
        // too square to be a line of its own.
        let (code, area, number) = (
            piece(20.0, 14.0, 40.0, 21.0),
            piece(82.0, 15.0, 28.0, 20.0),
            piece(132.0, 14.0, 64.0, 21.0),
        );
        let joined = join_pieces(vec![number, area, code]);
        assert_eq!(joined, [piece(20.0, 14.0, 176.0, 21.0)]);
        // Not in text 12 px tall, nor with the line below.
        let small = [
            piece(20.0, 14.0, 60.0, 12.0),
            piece(102.0, 14.0, 60.0, 12.0),
        ];
        assert_eq!(join_pieces(small.to_vec()), small);
        let below = [piece(20.0, 14.0, 60.0, 21.0), piece(84.0, 34.0, 60.0, 21.0)];
        assert_eq!(join_pieces(below.to_vec()), below);
    }

    #[test]
    fn a_row_of_icons_is_no_line() {
        // Three icons, 24 px wide and tall, 20 px apart.
        let mut image = blank(200, 60);
        for icon in 0..3 {
            for i in 0..8 {
                let x = 20 + icon * 44 + i * 3;
                fill(&mut image, x, 15, x + 1, 39);
            }
        }
        assert!(areas(&image, &[]).is_empty());
    }

    #[test]
    fn only_a_line_of_text_has_a_wide_piece() {
        // Icons by the clock are close enough to pass for one line: these are
        // 16 px wide and tall, 8 px apart.
        let mut image = blank(300, 40);
        for icon in 0..5 {
            for i in 0..6 {
                let x = 20 + icon * 24 + i * 3;
                fill(&mut image, x, 12, x + 1, 28);
            }
        }
        let found = areas(&image, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].width > 100.0, "{:?}", found[0]);
        let widest = InkMap::new(&image).widest_piece(&found[0]);
        assert!((15.0..20.0).contains(&widest), "{widest}");

        // Two words
        let mut image = blank(300, 40);
        draw_word(&mut image, 20, 14);
        draw_word(&mut image, 101, 14);
        let found = areas(&image, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        let mut ink = InkMap::new(&image);
        ink.erase_words(&found);
        let widest = ink.widest_piece(&found[0]);
        assert!((widest - found[0].width).abs() <= 1.0, "{widest}");

        let nothing = Rect {
            y: 0.0,
            height: 5.0,
            ..found[0]
        };
        assert_eq!(ink.widest_piece(&nothing), 0.0);
    }

    #[test]
    fn takes_in_ascenders_and_descenders() {
        let mut image = blank(200, 40);
        draw_word(&mut image, 20, 14);
        fill(&mut image, 24, 10, 25, 14);
        fill(&mut image, 28, 26, 29, 30);
        let found = areas(&image, &[]);
        assert_eq!(found.len(), 1);
        assert!(
            found[0].y <= 10.0 && found[0].bottom() >= 30.0,
            "{:?}",
            found[0]
        );
    }

    #[test]
    fn finds_a_line_with_a_word_in_an_outline() {
        // A code word in a chat message: an outline around it, taller than
        // the line. The rest of the line is plain.
        let mut image = blank(300, 60);
        draw_word(&mut image, 10, 24);
        draw_word(&mut image, 106, 24);
        for y in [16, 43] {
            fill(&mut image, 100, y, 140, y + 1);
            fill(&mut image, 150, y, 192, y + 1);
        }
        fill(&mut image, 100, 16, 101, 44);
        fill(&mut image, 191, 16, 192, 44);
        let found = areas(&image, &[]);
        let covers = |x: f32| found.iter().any(|a| a.x <= x && x <= a.right());
        assert!(covers(12.0) && covers(84.0), "{found:?}");
        assert!(covers(108.0) && covers(180.0), "{found:?}");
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
    fn ignores_texture_with_nothing_flat_behind_it() {
        // Strokes like a word's, but no two of them equally bright.
        let mut image = blank(200, 40);
        for i in 0..40 {
            let shade = (i * 97 % 256) as u8;
            let color = Rgba([shade, shade, shade, 255]);
            fill_with(&mut image, 20 + i * 3, 14, 23 + i * 3, 26, color);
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
