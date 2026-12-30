//! Emails: `name@domain.tld`. The rule takes a soft space (see `SOFT`) as
//! a space: in a narrow font, `to lena@` leaves as small a gap as a split.

use super::{Match, SOFT, Text};

const RULE: &str = "email";
/// Characters of the part before `@`, besides letters and digits.
const LOCAL: &str = "._%+-'";
/// Image file suffixes that follow `@` in names like `icon@2x.png`.
const IMAGE_SUFFIXES: &[&str] = &["png", "jpg", "jpeg", "gif", "svg", "webp"];

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found = Vec::new();
    // Where the last match ended: the next one can't reach back into it.
    let mut taken = 0;
    for at in 0..c.len() {
        if c[at] != '@' || at < taken {
            continue;
        }
        let mut start = at;
        while start > taken
            && (c[start - 1].is_ascii_alphanumeric() || LOCAL.contains(c[start - 1]))
        {
            start -= 1;
        }
        // An address doesn't start with a sign: in "-lena@" the dash was in
        // front of it.
        while start < at && !(c[start].is_ascii_alphanumeric() || c[start] == '_') {
            start += 1;
        }
        // In `https://name:token@host`, the name is a site's user, not a
        // mailbox.
        if in_url(c, start) {
            continue;
        }
        let mut end = at + 1;
        while end < c.len() && (c[end].is_ascii_alphanumeric() || c[end] == '.' || c[end] == '-') {
            end += 1;
        }
        let mut end = domain_end(c, at + 1, end);
        // Nor does it end with one: "lena@example.com." ends a sentence.
        while end > at + 1 && !c[end - 1].is_ascii_alphanumeric() {
            end -= 1;
        }
        let start = quoted_start(c, taken, start, end).unwrap_or(start);
        if start < at && domain(&c[at + 1..end]) {
            found.push(Match {
                rule: RULE,
                chars: start..end,
            });
            taken = end;
        }
    }
    found
}

/// Whether the text before `start`, back to a space, holds `://`.
fn in_url(c: &[char], start: usize) -> bool {
    let before: Vec<char> = c[..start]
        .iter()
        .rev()
        .take_while(|&&ch| ch != ' ' && ch != SOFT)
        .copied()
        .collect();
    before.windows(3).any(|w| w == ['/', '/', ':'])
}

/// Where a quoted address whose `_` OCR read as a space starts, as in
/// `"aiko mensah@example.com"`: after the opening quote, if the address
/// runs from it to a closing quote with one space (of either kind) inside.
fn quoted_start(c: &[char], taken: usize, start: usize, end: usize) -> Option<usize> {
    let quote = *c.get(end)?;
    if !matches!(quote, '"' | '\'' | '`')
        || start < taken + 2
        || !matches!(c[start - 1], ' ' | SOFT)
    {
        return None;
    }
    let mut k = start - 1;
    while k > taken && (c[k - 1].is_ascii_alphanumeric() || LOCAL.contains(c[k - 1])) {
        k -= 1;
    }
    let first = k;
    // OCR may also put a space after the opening quote.
    while k > taken && matches!(c[k - 1], ' ' | SOFT) {
        k -= 1;
    }
    (first < start - 1 && k > taken && c[k - 1] == quote).then_some(first)
}

/// Where the domain in `c[from..end]` really ends, when the OCR glued text
/// after it: before a label that starts a sentence, as in
/// `example.com.Thanks`, and at a dash in the last label, as in
/// `example.com-Mail`, since top-level domains have none.
fn domain_end(c: &[char], from: usize, mut end: usize) -> usize {
    let capitalized = |label: &[char]| {
        label.len() >= 2
            && label[0].is_ascii_uppercase()
            && label[1..].iter().any(char::is_ascii_lowercase)
    };
    // The labels, as ranges of `c`.
    let mut labels = Vec::new();
    let mut start = from;
    for (k, &ch) in c.iter().enumerate().take(end).skip(from) {
        if ch == '.' {
            labels.push(start..k);
            start = k + 1;
        }
    }
    labels.push(start..end);
    let sentence = labels[1..].iter().find(|l| capitalized(&c[(*l).clone()]));
    if let Some(sentence) = sentence.filter(|_| !capitalized(&c[labels[0].clone()])) {
        end = sentence.start - 1;
    }
    let last = c[from..end]
        .iter()
        .rposition(|&ch| ch == '.')
        .map_or(from, |dot| from + dot + 1);
    if let Some(dash) = c[last..end].iter().position(|&ch| ch == '-') {
        end = last + dash;
    }
    end
}

/// Whether `d` looks like a domain: two or more labels between dots, the
/// last starting with a letter and holding two or more (OCR may read `o` in
/// `.com` as `0`). `2x.png`, as in `icon@2x.png`, is a file name.
fn domain(d: &[char]) -> bool {
    let labels: Vec<&[char]> = d.split(|&c| c == '.').collect();
    let Some(tld) = labels.last() else {
        return false;
    };
    let file_name = labels.len() == 2
        && matches!(labels[0], [n, 'x'] if n.is_ascii_digit())
        && IMAGE_SUFFIXES.contains(&tld.iter().collect::<String>().to_ascii_lowercase().as_str());
    labels.len() >= 2
        && labels
            .iter()
            .all(|l| l.first().is_some_and(|c| *c != '-') && l.last().is_some_and(|c| *c != '-'))
        && tld.first().is_some_and(char::is_ascii_alphabetic)
        && tld.iter().filter(|c| c.is_ascii_alphabetic()).count() >= 2
        && !file_name
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, spaced};
    use super::*;

    fn emails(words: &[&str]) -> Vec<String> {
        let line = spaced(words);
        let text = Text::new(&[&line]);
        find(&text)
            .into_iter()
            .map(|m| text.string(m.chars))
            .collect()
    }

    #[test]
    fn finds_addresses_in_text() {
        assert_eq!(
            emails(&["Contact", "lena.walsh@example.com", "today"]),
            vec!["lena.walsh@example.com"]
        );
        assert_eq!(
            emails(&["o'brien+news@mail.example.co.uk,", "ops_team@example.io"]),
            vec!["o'brien+news@mail.example.co.uk", "ops_team@example.io"]
        );
    }

    #[test]
    fn signs_around_an_address_are_left_out() {
        assert_eq!(emails(&["(lena@example.com)."]), vec!["lena@example.com"]);
        assert_eq!(emails(&["To:-lena@example.com"]), vec!["lena@example.com"]);
        assert_eq!(
            emails(&["<billing@harbor-bio.example.net>"]),
            vec!["billing@harbor-bio.example.net"]
        );
    }

    #[test]
    fn finds_addresses_the_ocr_split_or_misread() {
        let line = glued(&["lena.walsh", "@", "example", ".com"]);
        let text = Text::new(&[&line]);
        let found: Vec<String> = find(&text)
            .into_iter()
            .map(|m| text.string(m.chars))
            .collect();
        assert_eq!(found, vec!["lena.walsh@example.com"]);
        assert_eq!(
            emails(&["mcosta@granite—systems.example.net"]),
            vec!["mcosta@granite-systems.example.net"]
        );
        assert_eq!(emails(&["lena@example.c0m"]), vec!["lena@example.c0m"]);
        // `_` read as a space inside quotes.
        assert_eq!(
            emails(&["\"aiko", "mensah@example.test\","]),
            vec!["aiko mensah@example.test"]
        );
        assert_eq!(
            emails(&["\"", "kwame", "abebe@example.com\""]),
            vec!["kwame abebe@example.com"]
        );
        let line = glued(&["\"", "kwame", "abebe@example.com\""]);
        let text = Text::new(&[&line]);
        let found: Vec<String> = find(&text)
            .into_iter()
            .map(|m| text.string(m.chars))
            .collect();
        assert_eq!(found, vec!["kwameabebe@example.com"]);
        // Without quotes around it, the word before is a word.
        assert_eq!(
            emails(&["to", "mensah@example.test"]),
            vec!["mensah@example.test"]
        );
    }

    #[test]
    fn text_glued_after_an_address_is_left_out() {
        assert_eq!(
            emails(&["lena@example.com.Thanks"]),
            vec!["lena@example.com"]
        );
        assert_eq!(
            emails(&["lena@ironbark-energy.example.net-Mail"]),
            vec!["lena@ironbark-energy.example.net"]
        );
        // Close by, but not part of it: lone dashes, as in a window's title,
        // and words a soft space away (a narrow font's spaces).
        for words in [
            &["Inbox", "-", "lena@example.com", "-", "Mail"][..],
            &["to", "lena@example.com", "please"],
        ] {
            let line = glued(words);
            let text = Text::new(&[&line]);
            let found: Vec<String> = find(&text)
                .into_iter()
                .map(|m| text.string(m.chars))
                .collect();
            assert_eq!(found, vec!["lena@example.com"], "{words:?}");
        }
    }

    #[test]
    fn leaves_what_only_looks_like_an_address() {
        for words in [
            &["@types/node"][..],
            &["user@localhost"],
            &["dev@DESKTOP-7QK2:~$"],
            &["left-pad@1.3.0"],
            &["a@b.c"],
            &["icon@2x.png"],
            &["name", "@", "example.com"],
            &["@"],
            &["mail@-example.com"],
            &["https://ghp_token@github.com/org/repo.git"],
        ] {
            assert!(emails(words).is_empty(), "{words:?}");
        }
    }
}
