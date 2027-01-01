//! The user's own words: names, clients, projects. They match in any case,
//! as whole words, and across what the OCR gets wrong in them: look-alikes,
//! and the spaces, dashes and dots between their parts.

use super::clean::{clean, latin_twin};
use super::keys::look_alike;
use super::{Match, SOFT, Text};

pub(super) const OWN_WORD: &str = "own-word";
/// Words with fewer letters than this match without look-alikes, so that
/// `SO` doesn't hide every `50`.
const SHORT: usize = 4;
/// Words with fewer letters than this are left out.
const LEAST: usize = 2;

/// Words and phrases the user wants hidden.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WordList {
    /// Each entry's parts: `Project Falcon` has two.
    entries: Vec<Vec<Vec<char>>>,
}

impl WordList {
    /// The list with these words or phrases on it. Blank ones, and those of
    /// a single letter, are left out.
    pub fn new<S: AsRef<str>>(words: impl IntoIterator<Item = S>) -> Self {
        let parts = |entry: &str| -> Vec<Vec<char>> {
            entry
                .split(|c: char| c.is_whitespace() || is_joint(clean(c)))
                .filter(|part| !part.is_empty())
                .map(|part| part.chars().map(clean).collect())
                .collect()
        };
        let entries = words
            .into_iter()
            .map(|entry| parts(entry.as_ref()))
            .filter(|parts| parts.iter().map(Vec::len).sum::<usize>() >= LEAST)
            .collect();
        WordList { entries }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn find(&self, text: &Text) -> Vec<Match> {
        let c = &text.chars;
        let mut found = Vec::new();
        for entry in &self.entries {
            let mut k = 0;
            while k < c.len() {
                let end = entry_end(c, k, entry);
                if let Some(end) = end {
                    found.push(Match {
                        rule: OWN_WORD,
                        chars: k..end,
                    });
                }
                k = end.unwrap_or(k + 1);
            }
        }
        found
    }
}

/// What may stand between the parts of an entry, in place of a space, or be
/// lost: `project-falcon`, `ProjectFalcon`.
fn is_joint(c: char) -> bool {
    matches!(c, ' ' | SOFT | '-' | '_' | '.')
}

/// Where `entry` ends if it starts at `at`, as whole words.
fn entry_end(c: &[char], at: usize, entry: &[Vec<char>]) -> Option<usize> {
    let short = entry.iter().map(Vec::len).sum::<usize>() < SHORT;
    let in_any_case = |a: char, b: char| a.to_lowercase().eq(b.to_lowercase());
    let same = |want: char, read: char| {
        let alike =
            |a: char, b: char| in_any_case(a, b) || !short && look_alike(a) == look_alike(b);
        // One of them may be read as a Latin letter, and the other not (see
        // `clean::latin`). `Т` and `т` don't look like the same one.
        let mut cases = want.to_lowercase().chain(want.to_uppercase());
        in_any_case(want, read) || cases.any(|want| alike(latin_twin(want), latin_twin(read)))
    };
    let mut k = at;
    for (p, part) in entry.iter().enumerate() {
        while p > 0 && c.get(k).is_some_and(|&c| is_joint(c)) {
            k += 1;
        }
        for (n, &want) in part.iter().enumerate() {
            while n > 0 && c.get(k) == Some(&SOFT) {
                k += 1;
            }
            if !same(want, *c.get(k)?) {
                return None;
            }
            k += 1;
        }
    }
    (word_edge(c, at) && word_edge(c, k)).then_some(k)
}

/// Whether a word starts or ends right before character `k`: at a sign or a
/// space, at a capital letter inside a name (`AcmeCorp`, or `MKMaya Kim`
/// where the OCR joined the initials to the name), or between letters and
/// digits. Letters of scripts without capitals count as words of their own,
/// as many of those are written without spaces.
fn word_edge(c: &[char], k: usize) -> bool {
    let (Some(&a), Some(&b)) = (k.checked_sub(1).and_then(|k| c.get(k)), c.get(k)) else {
        return true;
    };
    let caseless = |c: char| c.is_alphabetic() && !c.is_lowercase() && !c.is_uppercase();
    !a.is_alphanumeric()
        || !b.is_alphanumeric()
        || a.is_lowercase() && b.is_uppercase()
        || b.is_uppercase() && c.get(k + 1).is_some_and(|c| c.is_lowercase())
        || a.is_numeric() != b.is_numeric()
        || caseless(a)
        || caseless(b)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, spaced};
    use super::*;
    use crate::Line;

    fn found_in(line: &Line, words: &[&str]) -> Vec<String> {
        let text = Text::new(&[line]);
        WordList::new(words)
            .find(&text)
            .into_iter()
            .map(|m| text.string(m.chars))
            .collect()
    }

    fn found(line: &str, words: &[&str]) -> Vec<String> {
        let line: Vec<&str> = line.split(' ').collect();
        found_in(&spaced(&line), words)
    }

    #[test]
    fn finds_words_in_any_case_and_place() {
        for (line, word, value) in [
            ("Call ACME about it", "acme", "ACME"),
            ("acme's invoice", "Acme", "acme"),
            ("git@github.com:acme/api", "Acme", "acme"),
            ("new AcmeClient()", "acme", "Acme"),
            ("ACME_API_URL", "acme", "ACME"),
            ("acme2026.xlsx", "acme", "acme"),
            ("ask Zoe Muller", "Zoë Müller", "Zoe Muller"),
            ("ZMZoe Muller <zoe@example.com>", "Zoë Müller", "Zoe Muller"),
            ("in #falcon-prod now", "falcon-prod", "falcon-prod"),
        ] {
            assert_eq!(found(line, &[word]), vec![value], "{line}");
        }
    }

    #[test]
    fn finds_phrases_however_their_parts_are_joined() {
        for line in [
            "Project Falcon",
            "project-falcon",
            "PROJECT_FALCON",
            "ProjectFalcon",
            "project.falcon",
            // A zero for an O.
            "Pr0ject Falc0n",
        ] {
            assert_eq!(found(line, &["Project Falcon"]), vec![line], "{line}");
        }
        // Split by the OCR at a narrow letter.
        let line = glued(&["Proj", "ect", "Falcon"]);
        assert_eq!(found_in(&line, &["project falcon"]), vec!["ProjectFalcon"]);
    }

    #[test]
    fn leaves_other_words_alone() {
        for (line, word) in [
            ("annual planning", "Ann"),
            ("a plan next week", "Ann"),
            ("Falconer Street", "Falcon"),
            ("Project Eagle", "Project Falcon"),
            ("50 of them", "SO"),
            ("order 147110", "4711"),
        ] {
            assert_eq!(found(line, &[word]), Vec::<String>::new(), "{line}");
        }
    }

    #[test]
    fn finds_words_of_scripts_without_spaces() {
        assert_eq!(found("私は田中太郎です", &["田中太郎"]), vec!["田中太郎"]);
    }

    #[test]
    fn finds_words_read_in_another_script() {
        for (line, word, value) in [
            // Latin letters read as Cyrillic ones, and among real ones
            ("спросить Мауа Сох", "Maya Cox", "Maya Cox"),
            ("МауаИванова", "Maya", "Мауа"),
            // Cyrillic letters that all look like Latin ones
            ("это Тарас.", "Тарас", "Tapac"),
            ("ТАРАС", "Тарас", "TAPAC"),
            ("марта", "Марта", "Mapma"),
            ("Анна Петрова", "анна петрова", "Анна Петрова"),
        ] {
            assert_eq!(found(line, &[word]), vec![value], "{line}");
        }
    }

    #[test]
    fn blank_and_single_letter_entries_are_left_out() {
        assert!(WordList::new(["", "  ", "a", "-"]).is_empty());
        assert!(!WordList::new(["ab"]).is_empty());
        assert_eq!(found("a b c", &["", "a"]), Vec::<String>::new());
    }
}
