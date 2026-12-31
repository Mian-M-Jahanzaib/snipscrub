//! Emails: `name@domain.tld`. The rule takes a soft space (see `SOFT`) as
//! a space: in a narrow font, `to lena@` leaves as small a gap as a split.
//! Only where the gap is too narrow for any space does it read on.

use super::number::space;
use super::{Match, SOFT, Text};

pub(super) const RULE: &str = "email";
/// Characters of the part before `@`, besides letters and digits.
const LOCAL: &str = "._%+-'";
/// Where most people's mailboxes are. A name right before one of these is an
/// address even if the OCR read its `@` as a letter: `lenaagmail.com`.
const MAIL_HOSTS: &[&str] = &[
    "gmail.com",
    "googlemail.com",
    "hotmail.com",
    "outlook.com",
    "yahoo.com",
    "icloud.com",
    "proton.me",
    "protonmail.com",
];
/// What most addresses end in.
pub(super) const ENDINGS: &[&str] = &[
    "com", "net", "org", "edu", "gov", "info", "dev", "app", "io", "ai",
];
/// What comes before `@` in Kotlin, as in `this@MainActivity.finish()`.
const KOTLIN: &[&str] = &["this", "super"];
/// Image file suffixes that follow `@` in names like `icon@2x.png`.
const IMAGE_SUFFIXES: &[&str] = &["png", "jpg", "jpeg", "gif", "svg", "webp"];

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let cut = |k: usize| text.cuts.contains(&k);
    let mut found = Vec::new();
    // Where the last match ended: the next one can't reach back into it.
    let mut taken = 0;
    for at in 0..c.len() {
        if c[at] != '@' || at < taken {
            continue;
        }
        let mut start = at;
        while start > taken
            && (c[start - 1].is_ascii_alphanumeric()
                || LOCAL.contains(c[start - 1])
                || cut(start - 1))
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
        while end < c.len()
            && (c[end].is_ascii_alphanumeric()
                || matches!(c[end], '.' | '-')
                || comma_for_dot(c, at + 1, end)
                || before_dot(c, at + 1, end)
                || beside_dot(c, at + 1, end)
                || cut(end))
        {
            end += 1;
        }
        let mut end = domain_end(c, at + 1, end);
        // Nor does it end with one: "lena@example.com." ends a sentence.
        while end > at + 1 && !c[end - 1].is_ascii_alphanumeric() {
            end -= 1;
        }
        let start = quoted_start(c, taken, start, end).unwrap_or(start);
        let host: Vec<char> = c[at + 1..end]
            .iter()
            .copied()
            .filter(|&c| c != SOFT && c != ' ')
            .collect();
        let name: String = c[start..at].iter().filter(|&&c| c != SOFT).collect();
        // `Lena <lena@quartz.example.co1:42 PM`: in a narrow column, a mail
        // app cuts the address off.
        let labels = host.split(|c| *c == '.').filter(|label| label.len() > 1);
        let bracket = start > 0 && c[start - 1] == '<' && labels.count() >= 2;
        let whole = domain(&host) || bracket;
        if start < at && whole && !KOTLIN.contains(&name.as_str()) {
            found.push(Match {
                rule: RULE,
                chars: start..end,
            });
            taken = end;
        }
    }
    found.extend(misread_at(c));
    found
}

/// Addresses whose `@` was read as a letter or digit, by where they end (see
/// `MAIL_HOSTS`).
fn misread_at(c: &[char]) -> Vec<Match> {
    let inside = |c: char| c.is_ascii_alphanumeric() || LOCAL.contains(c);
    let mut found = Vec::new();
    let mut start = 0;
    while start < c.len() {
        let len = c[start..].iter().take_while(|&&c| inside(c)).count();
        let mut end = start + len;
        while end > start && !c[end - 1].is_ascii_alphanumeric() {
            end -= 1;
        }
        let word: String = c[start..end].iter().collect();
        let word = word.to_ascii_lowercase();
        let name = MAIL_HOSTS.iter().find_map(|host| word.strip_suffix(host));
        // `mail.yahoo.com` is a site, and so is what follows a `/`.
        let named = name.is_some_and(|name| {
            name.len() > 3 && name.ends_with(|c: char| c.is_ascii_alphanumeric())
        });
        if named && !in_url(c, start) {
            found.push(Match {
                rule: RULE,
                chars: start..end,
            });
        }
        start += len.max(1);
    }
    found
}

/// Whether the comma at `k` was a dot, in the domain that starts at `from`:
/// `lena@quartz,example.org`. After a dot it ends the address, as in a list.
fn comma_for_dot(c: &[char], from: usize, k: usize) -> bool {
    c[k] == ','
        && k > from
        && !c[from..k].contains(&'.')
        && c.get(k + 1).is_some_and(char::is_ascii_alphanumeric)
}

/// Whether the space at `k` is before the first dot of the domain that starts
/// at `from`, where no space is: `lena@quartz .example.org`.
fn before_dot(c: &[char], from: usize, k: usize) -> bool {
    matches!(c[k], ' ' | SOFT)
        && k > from
        && !c[from..k].contains(&'.')
        && c.get(k + 1) == Some(&'.')
        && c.get(k + 2).is_some_and(char::is_ascii_lowercase)
}

/// Whether the space at `k`, in the domain that starts at `from`, is beside a
/// dot that the OCR read as a word of its own: `lena@example . com`. What's
/// after it ends the domain.
fn beside_dot(c: &[char], from: usize, k: usize) -> bool {
    let before = c.get(k + 1) == Some(&'.');
    let dot = if before { k + 1 } else { k - 1 };
    let alone = c[dot] == '.' && dot > from + 1 && space(c, dot - 1) && space(c, dot + 1);
    let end = c.iter().skip(dot + 2);
    let end = end.take_while(|c| c.is_ascii_lowercase()).count();
    let goes_on = c.get(dot + 2 + end).is_some_and(|c| c.is_alphanumeric());
    alone && space(c, k) && (2..=4).contains(&end) && !goes_on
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
        if matches!(ch, '.' | ',') {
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
/// `.com` as `0`). `2x.png`, as in `icon@2x.png`, is a file name, and
/// `Gdk.ByteArray` a name in code.
fn domain(d: &[char]) -> bool {
    let labels: Vec<&[char]> = d.split(|c| matches!(c, '.' | ',')).collect();
    let Some(tld) = labels.last() else {
        return false;
    };
    let file_name = labels.len() == 2
        && matches!(labels[0], [n, 'x'] if n.is_ascii_digit())
        && IMAGE_SUFFIXES.contains(&tld.iter().collect::<String>().to_ascii_lowercase().as_str());
    let mixed =
        tld.iter().any(char::is_ascii_lowercase) && tld.iter().any(char::is_ascii_uppercase);
    let in_code = mixed && tld.len() > 4;
    labels.len() >= 2
        && labels
            .iter()
            .all(|l| l.first().is_some_and(|c| *c != '-') && l.last().is_some_and(|c| *c != '-'))
        && tld.first().is_some_and(char::is_ascii_alphabetic)
        && tld.iter().filter(|c| c.is_ascii_alphabetic()).count() >= 2
        && !file_name
        && !in_code
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, layout, spaced};
    use super::*;
    use crate::Line;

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
        assert_eq!(emails(&["LENA@Example.COM"]), vec!["LENA@Example.COM"]);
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
        // A space before the first dot.
        assert_eq!(
            emails(&["user=noor@quartz", ".example.org", "."]),
            vec!["noor@quartz .example.org"]
        );
        // The last dot read as a word of its own.
        assert_eq!(
            emails(&["'noor@quartz.example", ".", "org", "'"]),
            vec!["noor@quartz.example . org"]
        );
        assert_eq!(emails(&["noor@quartz", ".", "Then"]), Vec::<String>::new());
        // Cut off in a mail app's list, by the time.
        assert_eq!(
            emails(&["Noor", "<noor@quartz.example.0r2:54", "AM"]),
            vec!["noor@quartz.example.0r2"]
        );
        // The first dot read as a comma. In a list, it ends the address.
        assert_eq!(
            emails(&["<noor@quartz,example.org>"]),
            vec!["noor@quartz,example.org"]
        );
        assert_eq!(
            emails(&["noor@example.org,lena@example.org"]),
            vec!["noor@example.org", "lena@example.org"]
        );
    }

    #[test]
    fn finds_addresses_whose_at_sign_was_read_as_a_letter() {
        // Gmail has no names this short, so these are nobody's.
        for (words, address) in [
            (&["from", "lenaagmail.com,"][..], "lenaagmail.com"),
            (&["<lena0gmail.com>"], "lena0gmail.com"),
        ] {
            assert_eq!(emails(words), vec![address]);
        }
        for words in [
            &["gmail.com"][..],
            &["mail.yahoo.com"],
            &["https://notgmail.com/a"],
            &["smtp.gmail.com:587"],
        ] {
            assert!(emails(words).is_empty(), "{words:?}");
        }
    }

    #[test]
    fn an_address_cut_in_two_is_one() {
        let found = |line: &Line| -> Vec<String> {
            let text = Text::new(&[line]);
            let matches = find(&text).into_iter();
            matches.map(|m| text.string(m.chars)).collect()
        };
        // A gap of a sixth of a letter's width is none.
        let line = layout(&["zara.iyer", "53@exam", "ple.com"], 1.6, 0.0);
        assert_eq!(found(&line), vec!["zara.iyer53@example.com"]);
        // Nor is one far narrower than the others on the line.
        let mut line = spaced(&["receipt", "sent", "to", "zara.iyer", "53@example.com"]);
        line.words[4].rect.x -= 5.0;
        assert_eq!(found(&line), vec!["zara.iyer53@example.com"]);
        // As narrow as the others, it's a space in a narrow font.
        let line = glued(&["receipt", "sent", "to", "zara", "lena@example.com"]);
        assert_eq!(found(&line), vec!["lena@example.com"]);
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
            &["this@MainActivity.finish()"],
            &["[method@Gdk.ByteArray]"],
            &["https://ghp_token@github.com/org/repo.git"],
        ] {
            assert!(emails(words).is_empty(), "{words:?}");
        }
    }
}
