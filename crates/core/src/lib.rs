//! Find and permanently hide secrets and personal info in screenshots.
//!
//! The pipeline runs in this order: read, detect, burn, verify.
//! Only the read step exists so far; see `CONTEXT.md` for the plan.

#[cfg(windows)]
pub mod read;

/// A rectangle in image pixels, measured from the top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// One word the OCR engine read, and where it sits in the image.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub rect: Rect,
}

/// One line of text, as the OCR engine grouped it.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub words: Vec<Word>,
}

impl Line {
    /// The line's words joined by single spaces.
    pub fn text(&self) -> String {
        let words: Vec<&str> = self.words.iter().map(|w| w.text.as_str()).collect();
        words.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str) -> Word {
        Word {
            text: text.to_string(),
            rect: Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        }
    }

    #[test]
    fn line_text_joins_words_with_spaces() {
        let line = Line {
            words: vec![word("API_KEY"), word("="), word("abc123")],
        };
        assert_eq!(line.text(), "API_KEY = abc123");
    }

    #[test]
    fn empty_line_has_empty_text() {
        assert_eq!(Line { words: vec![] }.text(), "");
    }
}
