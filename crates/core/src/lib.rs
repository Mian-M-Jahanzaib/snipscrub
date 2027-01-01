//! Find and permanently hide secrets and personal info in screenshots.
//!
//! The pipeline runs in this order: read, detect, burn, verify. `clean` runs
//! all of it; `CONTEXT.md` says what each step does.

pub mod burn;
#[cfg(windows)]
pub mod clean;
pub mod detect;
pub mod ink;
#[cfg(windows)]
pub mod model;
#[cfg(windows)]
pub mod read;
pub mod room;
#[cfg(windows)]
pub mod speed;
#[cfg(windows)]
pub mod verify;

/// A rectangle in image pixels, measured from the top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn area(&self) -> f32 {
        self.width.max(0.0) * self.height.max(0.0)
    }

    /// The same rectangle grown by `by` pixels on every side.
    pub fn expand(&self, by: f32) -> Rect {
        Rect {
            x: self.x - by,
            y: self.y - by,
            width: self.width + 2.0 * by,
            height: self.height + 2.0 * by,
        }
    }

    /// The same rectangle moved by `dx`, `dy`.
    pub fn offset(&self, dx: f32, dy: f32) -> Rect {
        Rect {
            x: self.x + dx,
            y: self.y + dy,
            ..*self
        }
    }

    /// The smallest upright rectangle that holds this one after a turn of
    /// `degrees` clockwise around the point `x`, `y`.
    pub fn turned(&self, degrees: f32, x: f32, y: f32) -> Rect {
        if degrees == 0.0 {
            return *self;
        }
        let (sin, cos) = degrees.to_radians().sin_cos();
        let dx = self.x + self.width / 2.0 - x;
        let dy = self.y + self.height / 2.0 - y;
        let width = self.width * cos.abs() + self.height * sin.abs();
        let height = self.width * sin.abs() + self.height * cos.abs();
        Rect {
            x: x + dx * cos - dy * sin - width / 2.0,
            y: y + dx * sin + dy * cos - height / 2.0,
            width,
            height,
        }
    }

    /// The part of this rectangle inside a `width` x `height` image, as whole
    /// pixels `(x0, y0, x1, y1)` with `x1` and `y1` exclusive. Empty if outside.
    pub fn pixel_bounds(&self, width: u32, height: u32) -> (u32, u32, u32, u32) {
        let clamp_x = |v: f32| v.clamp(0.0, width as f32) as u32;
        let clamp_y = |v: f32| v.clamp(0.0, height as f32) as u32;
        let (x0, x1) = (clamp_x(self.x.floor()), clamp_x(self.right().ceil()));
        let (y0, y1) = (clamp_y(self.y.floor()), clamp_y(self.bottom().ceil()));
        (x0, y0, x1.max(x0), y1.max(y0))
    }

    /// The smallest rectangle holding both.
    pub fn union(&self, other: &Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect {
            x,
            y,
            width: self.right().max(other.right()) - x,
            height: self.bottom().max(other.bottom()) - y,
        }
    }

    /// Area shared by the two rectangles (0 if they don't touch).
    pub fn overlap_area(&self, other: &Rect) -> f32 {
        let w = self.right().min(other.right()) - self.x.max(other.x);
        let h = self.bottom().min(other.bottom()) - self.y.max(other.y);
        w.max(0.0) * h.max(0.0)
    }
}

/// One word the OCR engine read, and where it sits in the image.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub rect: Rect,
}

/// Which reading pass found a line, and with what.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    /// Windows OCR: the whole image, read once.
    First,
    /// Windows OCR: an area the first pass skipped, cropped out and enlarged.
    Second,
    /// The line model: an area the first pass skipped.
    Model,
    /// A first-pass line where the line model read again the parts that may
    /// hold secrets, and its readings replaced what Windows OCR made of them.
    CodeLine,
}

/// One line of text, as the OCR engine grouped it.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub words: Vec<Word>,
    pub pass: Pass,
}

impl Line {
    /// The line's words joined by single spaces.
    pub fn text(&self) -> String {
        let words: Vec<&str> = self.words.iter().map(|w| w.text.as_str()).collect();
        words.join(" ")
    }
}

/// Everything the read step found in one image.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    /// Lines from both passes, first-pass lines (some read again as code)
    /// first. Boxes are in image pixels.
    pub lines: Vec<Line>,
    /// Areas the first pass skipped, which the second pass read again.
    pub reread: Vec<Rect>,
    /// Areas that look like text, long enough to hold an email or key, that
    /// neither pass could read. Nothing downstream can check these, so they
    /// go to the user for review.
    pub unreadable: Vec<Rect>,
}

impl Reading {
    /// Every word from both passes.
    pub fn words(&self) -> impl Iterator<Item = &Word> {
        self.lines.iter().flat_map(|line| line.words.iter())
    }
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

    fn word(text: &str) -> Word {
        Word {
            text: text.to_string(),
            rect: rect(0.0, 0.0, 1.0, 1.0),
        }
    }

    #[test]
    fn line_text_joins_words_with_spaces() {
        let line = Line {
            words: vec![word("API_KEY"), word("="), word("abc123")],
            pass: Pass::First,
        };
        assert_eq!(line.text(), "API_KEY = abc123");
    }

    #[test]
    fn empty_line_has_empty_text() {
        let line = Line {
            words: vec![],
            pass: Pass::First,
        };
        assert_eq!(line.text(), "");
    }

    #[test]
    fn a_turned_rect_holds_all_of_the_word() {
        let word = rect(60.0, 20.0, 40.0, 10.0);
        assert_eq!(word.turned(0.0, 50.0, 50.0), word);

        let same = |a: Rect, b: Rect| {
            let pairs = [
                (a.x, b.x),
                (a.y, b.y),
                (a.right(), b.right()),
                (a.bottom(), b.bottom()),
            ];
            pairs.iter().all(|(a, b)| (a - b).abs() < 0.001)
        };
        // Clockwise: what was above the middle is on its right.
        let quarter = word.turned(90.0, 50.0, 50.0);
        assert!(same(quarter, rect(70.0, 60.0, 10.0, 40.0)), "{quarter:?}");

        let corners = [(60.0, 20.0), (100.0, 20.0), (60.0, 30.0), (100.0, 30.0)];
        let corners = corners.map(|(x, y)| rect(x, y, 0.0, 0.0).turned(-4.0, 50.0, 50.0));
        let around = corners.into_iter().reduce(|a, b| a.union(&b)).unwrap();
        let tilted = word.turned(-4.0, 50.0, 50.0);
        assert!(same(tilted, around), "{tilted:?} {around:?}");
    }

    #[test]
    fn overlap_of_crossing_rects() {
        let a = rect(0.0, 0.0, 10.0, 10.0);
        let b = rect(5.0, 5.0, 10.0, 10.0);
        assert_eq!(a.overlap_area(&b), 25.0);
        assert_eq!(a.overlap_area(&rect(20.0, 0.0, 5.0, 5.0)), 0.0);
    }

    #[test]
    fn pixel_bounds_round_outward_and_clamp() {
        let r = rect(-2.5, 3.2, 10.0, 4.5);
        assert_eq!(r.pixel_bounds(5, 100), (0, 3, 5, 8));
        assert_eq!(
            rect(50.0, 50.0, 5.0, 5.0).pixel_bounds(10, 10),
            (10, 10, 10, 10)
        );
    }

    #[test]
    fn union_holds_both() {
        assert_eq!(
            rect(0.0, 5.0, 10.0, 10.0).union(&rect(20.0, 0.0, 5.0, 5.0)),
            rect(0.0, 0.0, 25.0, 15.0)
        );
    }

    #[test]
    fn expand_grows_every_side() {
        assert_eq!(
            rect(10.0, 10.0, 4.0, 2.0).expand(1.0),
            rect(9.0, 9.0, 6.0, 4.0)
        );
    }
}
