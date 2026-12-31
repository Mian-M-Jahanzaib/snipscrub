//! Secrets in SQL that adds rows to a table: `INSERT INTO users (name,
//! password) VALUES ('dana', '...')`. The columns are named first, so what's
//! in the place of `password` in each row is one.

use std::ops::Range;

use super::between::QUOTES;
use super::looks::could_be;
use super::named::{name_before, string};
use super::{Hit, Match, SOFT, Text};

pub(super) fn find(texts: &[Text]) -> Vec<Hit> {
    let mut hits = Vec::new();
    for (run, text) in texts.iter().enumerate() {
        let c = &text.chars;
        let Some((columns, mut at)) = columns(c) else {
            continue;
        };
        if !columns.iter().any(Option::is_some) {
            continue;
        }
        // The rows come after `VALUES`, and may be on the lines below.
        let mut line = run;
        loop {
            let c = &texts[line].chars;
            at += word_len(c, at, "values");
            while let Some((values, end)) = list(c, at) {
                for (value, rule) in values.into_iter().zip(&columns) {
                    let secret = could_be(&string(c, &value));
                    hits.extend(rule.filter(|_| secret).map(|rule| Hit {
                        rule,
                        parts: vec![(line, value)],
                        boxes: None,
                    }));
                }
                at = end;
            }
            line += 1;
            at = 0;
            let more = |text: &Text| {
                let c = &text.chars;
                let start = word_len(c, 0, "values");
                start > 0 && start == c.len() || list(c, start).is_some()
            };
            if !texts.get(line).is_some_and(more) {
                break;
            }
        }
    }
    hits
}

/// The same for rows of text put together (see `wrap`).
pub(super) fn in_text(text: &Text) -> Vec<Match> {
    let hits = find(std::slice::from_ref(text)).into_iter();
    let parts = hits.flat_map(|hit| {
        hit.parts
            .into_iter()
            .map(move |(_, chars)| (hit.rule, chars))
    });
    parts.map(|(rule, chars)| Match { rule, chars }).collect()
}

/// The rule of each column of the `INSERT INTO users (name, password)` in
/// `c`, if it's a secret's, and where the list ends.
fn columns(c: &[char]) -> Option<(Vec<Option<&'static str>>, usize)> {
    let insert = (0..c.len()).find(|&k| word_len(c, k, "insert into") > 0)?;
    let open = insert + c[insert..].iter().position(|c| *c == '(')?;
    let (names, end) = list(c, open)?;
    let rule = |name: Range<usize>| name_before(c, name.end).map(|(rule, _)| rule);
    Some((names.into_iter().map(rule).collect(), end))
}

/// How long `word` is with the spaces around it, if it's at `k`.
fn word_len(c: &[char], k: usize, word: &str) -> usize {
    let rest = &c[k.min(c.len())..];
    let gap = |c: &&char| matches!(**c, ' ' | SOFT);
    let before = rest.iter().take_while(gap).count();
    let same = rest[before..]
        .iter()
        .take(word.len())
        .map(char::to_ascii_lowercase);
    if !same.eq(word.chars()) {
        return 0;
    }
    let end = before + word.len();
    end + rest[end..].iter().take_while(gap).count()
}

/// The things in the brackets at `k` or after a comma, each without its
/// quotes, and where they end. The last may be cut off by the window's edge.
pub(super) fn list(c: &[char], k: usize) -> Option<(Vec<Range<usize>>, usize)> {
    let gap = |c: &&char| matches!(**c, ' ' | ',' | SOFT);
    let open = k + c.get(k..)?.iter().take_while(gap).count();
    if c.get(open) != Some(&'(') {
        return None;
    }
    let mut things = Vec::new();
    let mut quote = None;
    // Brackets inside, as of a call
    let mut inner = 0;
    let mut start = open + 1;
    let mut end = open + 1;
    while let Some(&ch) = c.get(end) {
        match quote {
            Some(open) if ch == open => quote = None,
            Some(_) => {}
            // One with no other after it was misread: `"hunter2"'.toCharArray()`.
            None if QUOTES.contains(ch) && c[end + 1..].contains(&ch) => {
                quote = Some(ch);
                // `"dana" "hunter2"`: the comma between them was lost.
                let before = c[start..end].iter().rfind(|c| !gap(c));
                if inner == 0 && before.is_some_and(|c| QUOTES.contains(*c)) {
                    things.push(start..end);
                    start = end;
                }
            }
            None if ch == '(' && end > open => inner += 1,
            None if ch == ')' && inner > 0 => {
                inner -= 1;
                end += 1;
                continue;
            }
            None if inner == 0 && (ch == ',' || ch == ')') => {
                things.push(start..end);
                start = end + 1;
            }
            None => {}
        }
        end += 1;
        if quote.is_none() && ch == ')' {
            break;
        }
    }
    if start < end && c.get(end - 1) != Some(&')') {
        things.push(start..end);
    }
    let around = |k: usize| QUOTES.contains(c[k]) || matches!(c[k], ' ' | SOFT);
    for thing in &mut things {
        while thing.start < thing.end && around(thing.start) {
            thing.start += 1;
        }
        while thing.start < thing.end && around(thing.end - 1) {
            thing.end -= 1;
        }
    }
    Some((things, end))
}

#[cfg(test)]
mod tests {
    use super::super::testing::{layout, spaced};
    use super::*;
    use crate::Line;

    fn found(lines: &[Line]) -> Vec<String> {
        let texts: Vec<Text> = lines.iter().map(|line| Text::new(&[line])).collect();
        let hits = find(&texts).into_iter();
        hits.map(|hit| {
            let (run, chars) = hit.parts[0].clone();
            texts[run].string(chars)
        })
        .collect()
    }

    fn line(text: &str, y: f32) -> Line {
        let words: Vec<&str> = text.split(' ').collect();
        layout(&words, 8.0, y)
    }

    #[test]
    fn finds_what_goes_in_a_secret_column() {
        let one = "INSERT INTO users (name, password) VALUES ('dana', 'Winter2026'), ('lena', 'sw, (fish')";
        let words: Vec<&str> = one.split(' ').collect();
        assert_eq!(found(&[spaced(&words)]), vec!["Winter2026", "sw, (fish"]);
        let rows = [
            "insert into users (id, email, api_key, city)",
            "values",
            "(1, 'lena@example.com', 'k2h8Qx9T', 'Berlin'),",
            "(2, 'max@example.com', NULL, 'Rome'),",
            "(3, 'eva@example.com', 'Zx81qPw0",
            "(4) is another text",
        ];
        let rows: Vec<Line> = rows
            .iter()
            .enumerate()
            .map(|(n, text)| line(text, 16.0 * n as f32))
            .collect();
        assert_eq!(found(&rows), vec!["k2h8Qx9T", "Zx81qPw0"]);
    }

    #[test]
    fn leaves_other_columns() {
        for text in [
            "INSERT INTO users (name, city) VALUES ('dana', 'Winter2026')",
            "INSERT INTO users (name, password) VALUES (?, ?)",
            "INSERT INTO users (name, password) VALUES ('dana', :password)",
            "INSERT INTO users (name, password_hash) VALUES ('dana', 'Winter2026')",
        ] {
            assert_eq!(found(&[line(text, 0.0)]), Vec::<String>::new(), "{text}");
        }
    }
}
