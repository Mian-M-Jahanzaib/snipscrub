//! Recovery keys of BitLocker, which open an encrypted drive: eight groups of
//! six digits with dashes between them (docs/decisions/0042). `ENOUGH` of them
//! are enough, as the others may be in the next line.

use super::number::{self, space};
use super::{Match, Text};

const RULE: &str = "recovery-key";
const ENOUGH: usize = 4;

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found: Vec<Match> = Vec::new();
    for at in 0..c.len() {
        let known = found.last().is_some_and(|last| at < last.chars.end);
        found.extend(end(c, at).filter(|_| !known).map(|end| Match {
            rule: RULE,
            chars: at..end,
        }));
    }
    found
}

/// Where a key starting at `at` ends, if one does.
fn end(c: &[char], at: usize) -> Option<usize> {
    if !number::starts(c, at, &['-', '.']) {
        return None;
    }
    let (mut groups, mut end, mut k) = (0, at, at);
    while let Some(group) = number::group(c, k).filter(|it| it.digits.len() == 6 && !it.cut) {
        groups += 1;
        end = group.chars.end;
        let dash = end + usize::from(space(c, end));
        if c.get(dash) != Some(&'-') {
            break;
        }
        k = dash + 1 + usize::from(space(c, dash + 1));
    }
    (groups >= ENOUGH).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::super::testing::spaced;
    use super::*;

    #[test]
    fn finds_keys_and_their_halves() {
        // All of them can be divided by 11, as in a real one.
        let groups: Vec<String> = (1..=8).map(|n| (n * 61_105).to_string()).collect();
        let groups: Vec<_> = groups.iter().map(|group| format!("{group:0>6}")).collect();
        let (whole, half) = (groups.join("-"), groups[4..].join("-"));
        let numbers = |line: &str| -> Vec<String> {
            let words: Vec<&str> = line.split(' ').collect();
            let line = spaced(&words);
            let text = Text::new(&[&line]);
            let found = find(&text).into_iter();
            found.map(|found| text.string(found.chars)).collect()
        };
        for key in [&whole, &half, &groups.join("- "), &whole.replace('0', "O")] {
            assert_eq!(numbers(key), [key.as_str()]);
            assert_eq!(numbers(&format!("Recovery Key: {key}")), [key.as_str()]);
        }
        for none in [
            &groups[..3].join("-"),
            &groups.join(" "),
            "2026-01-01-120000-120500-121000",
            "555-0134-555-0199",
        ] {
            assert_eq!(numbers(none), Vec::<String>::new(), "{none}");
        }
    }
}
