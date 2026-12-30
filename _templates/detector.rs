//! What this rule finds, with an example that isn't real, and what gives it
//! away.
//!
//! Copy to `crates/core/src/detect/<name>.rs`, then follow "Adding a rule"
//! in `crates/core/CONTEXT.md`.

use super::{Match, Text};

/// The name shown to the user and in the eval's report.
const RULE: &str = "short-name";

pub(super) fn find(text: &Text) -> Vec<Match> {
    // `text.chars` is one run of text with look-alikes cleaned up. `SOFT` is
    // a gap too narrow to be sure it's a space.
    text.tokens()
        .into_iter()
        .filter(|token| is_one(&text.string(token.clone())))
        .map(|chars| Match { rule: RULE, chars })
        .collect()
}

fn is_one(_token: &str) -> bool {
    todo!("the shape it has")
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, spaced};
    use super::*;

    fn found(words: &[&str]) -> Vec<String> {
        let line = spaced(words);
        let text = Text::new(&[&line]);
        let found = find(&text).into_iter();
        found.map(|m| text.string(m.chars)).collect()
    }

    #[test]
    fn finds_them_in_the_ways_people_write_them() {}

    #[test]
    fn finds_them_split_or_misread() {
        // `glued` lays words out as Windows OCR splits glued code.
        let _ = glued(&[]);
    }

    #[test]
    fn leaves_what_only_looks_like_one() {
        assert_eq!(found(&["an", "ordinary", "sentence"]), Vec::<String>::new());
    }
}
