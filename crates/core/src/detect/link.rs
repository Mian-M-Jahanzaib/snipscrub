//! Secrets in links: a signature, a code or a key among what comes after the
//! `?` (`...?sig=k2h8...`), the random part of a link that resets a password
//! or lets someone in (`.../reset-password/k2h8...`), and a token in a user's
//! place (`https://k2h8...@git.example.com`). Whoever has the link can use
//! it. Only the secret part is hidden (docs/decisions/0020).

use std::ops::Range;

use super::looks::{all_words, changes, in_words, looks_random};
use super::named::{SECRET, string};
use super::{Match, SOFT, Text};

/// What comes after `?` or `&` with a secret in it, besides names that say
/// so, such as `token`, which `named` knows.
const PARAMETERS: &[&str] = &[
    "appid",
    "auth",
    "code",
    "invite",
    "jwt",
    "key",
    "otp",
    "samlresponse",
    "session",
    "sid",
    "sig",
    "sign",
    "signature",
    "ticket",
    "x-amz-signature",
    "x-goog-signature",
];
/// Words in a part of a path that say the next one lets someone in.
const PATHS: &[&str] = &[
    "activate",
    "activation",
    "confirm",
    "confirmation",
    "hook",
    "hooks",
    "invitation",
    "invitations",
    "invite",
    "invites",
    "magic",
    "password",
    "recover",
    "recovery",
    "reset",
    "token",
    "unlock",
    "verification",
    "verify",
    "webhook",
    "webhooks",
];
/// The shortest secret in a link.
const SHORTEST: usize = 16;
/// The shortest without a digit.
const LETTERS: usize = 24;
/// What the parameter for a secret can end in: `invite_code`.
const ENDINGS: &[&str] = &["code", "key", "signature", "ticket"];
/// What ends a link, besides a space.
const ENDS: &str = "\"'`<>()[]{},;|\\";

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found: Vec<Match> = Vec::new();
    for k in 0..c.len() {
        let secret = match c[k] {
            '?' | '&' | '#' => parameter(c, k + 1),
            '/' => path(c, k),
            '@' => user(c, k),
            _ => None,
        };
        found.extend(secret.map(|chars| Match {
            rule: SECRET,
            chars,
        }));
    }
    found
}

/// The secret in the parameter whose name starts at `start`.
fn parameter(c: &[char], start: usize) -> Option<Range<usize>> {
    // `&amp;` in a page's source
    let start = start + 4 * usize::from(c[start..].starts_with(&['a', 'm', 'p', ';']));
    let in_name = |c: &&char| c.is_ascii_alphanumeric() || matches!(**c, '-' | '_');
    let equals = start + c[start..].iter().take_while(in_name).count();
    let name: String = c[start..equals].iter().collect();
    let name = name.to_ascii_lowercase();
    let last = name.rsplit(['-', '_']).next().unwrap_or_default();
    let known = PARAMETERS.contains(&name.as_str()) || ENDINGS.contains(&last);
    if !known || c.get(equals) != Some(&'=') {
        return None;
    }
    let value = part(c, equals + 1, "&#");
    is_random(&string(c, &value)).then_some(value)
}

/// The secret in the part of a path after the `/` at `slash`, if the part
/// before says that it's one.
fn path(c: &[char], slash: usize) -> Option<Range<usize>> {
    let of_part = |c: &&char| c.is_ascii_alphanumeric() || matches!(**c, '-' | '_');
    let before = slash - c[..slash].iter().rev().take_while(of_part).count();
    let name: String = c[before..slash].iter().collect();
    let name = name.to_ascii_lowercase();
    let known = name.split(['-', '_']).any(|word| PATHS.contains(&word));
    let mut value = part(c, slash + 1, "/?&#");
    // `.../private-4350e7f5.../basic.ics` is a calendar for its owner.
    let private: Vec<char> = "private-".chars().collect();
    let private = c[value.clone()].starts_with(&private);
    if !(known || private) || before == 0 || c[before - 1] != '/' {
        return None;
    }
    value.start += if private { "private-".len() } else { 0 };
    is_random(&string(c, &value)).then_some(value)
}

/// The token in a user's place before the `@` at `at`.
fn user(c: &[char], at: usize) -> Option<Range<usize>> {
    let of_user = |c: &&char| c.is_ascii_alphanumeric() || matches!(**c, '-' | '_' | SOFT);
    let start = at - c[..at].iter().rev().take_while(of_user).count();
    let link = c[..start].ends_with(&[':', '/', '/']);
    (link && is_random(&string(c, &(start..at)))).then_some(start..at)
}

/// The part of a link from `start` on, up to one of `signs` or its end.
fn part(c: &[char], start: usize, signs: &str) -> Range<usize> {
    let ends = |ch: &&char| ch.is_whitespace() || ENDS.contains(**ch) || signs.contains(**ch);
    let len = c[start..].iter().position(|ch| *ch != SOFT && ends(&ch));
    let mut end = start + len.unwrap_or(c.len() - start);
    while end > start && matches!(c[end - 1], '.' | ':' | '!' | SOFT) {
        end -= 1;
    }
    start..end
}

/// Whether `value` is long and random enough to be made up: letters and
/// digits, and no words.
fn is_random(value: &str) -> bool {
    let has = |f: fn(char) -> bool| value.contains(f);
    let mixed = has(|c| c.is_ascii_lowercase()) && has(|c| c.is_ascii_uppercase());
    let both = has(|c| c.is_ascii_digit()) && has(|c| c.is_ascii_alphabetic());
    // Without a digit, it's longer.
    let letters = mixed && value.len() >= LETTERS && in_words(value) * 2 < value.len();
    let words = mixed && in_words(value) * 4 >= value.len() * 3;
    let random = changes(value) * 4 >= value.len() && !words;
    let random = value.len() >= SHORTEST && (both || letters) && random && !all_words(value);
    random || looks_random(value)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{key, spaced};
    use super::*;

    fn secrets(line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let line = spaced(&words);
        let text = Text::new(&[&line]);
        let found = find(&text).into_iter();
        found.map(|found| text.string(found.chars)).collect()
    }

    #[test]
    fn finds_what_a_parameter_holds() {
        let (mixed, hex) = (key("", 40), "3f7a9b2c4d5e6f70".repeat(2));
        for (line, secret) in [
            (
                format!("https://a.example/b?sp=r&sig={mixed}%3D"),
                format!("{mixed}%3D"),
            ),
            (
                format!("https://a.example/geo?q=Berlin&appid={hex}"),
                hex.clone(),
            ),
            (
                format!(
                    "https://a.example/geo?appid={}",
                    "3f73669012245607".repeat(2)
                ),
                "3f73669012245607".repeat(2),
            ),
            (
                format!("callback?code={mixed}&state=k2h8Qx9T"),
                mixed.clone(),
            ),
            (
                format!("X-Amz-Expires=300&X-Amz-Signature={hex}"),
                hex.clone(),
            ),
            (
                format!("href=\"https://a.example/?a=b&amp;code={mixed}\">"),
                mixed.clone(),
            ),
        ] {
            assert_eq!(secrets(&line), vec![secret], "{line}");
        }
    }

    #[test]
    fn finds_links_that_let_someone_in() {
        let secret = key("", 32);
        for line in [
            format!("https://a.example/reset-password/{secret}"),
            format!("https://a.example/users/verify_email/{secret}?lang=de"),
            format!("Join here: a.example/invite/{secret}."),
            format!("https://a.example/webhooks/{secret}/github"),
            format!("origin https://{secret}@git.example.com/shop/web.git"),
        ] {
            assert_eq!(secrets(&line), vec![secret.clone()], "{line}");
        }
    }

    #[test]
    fn leaves_other_parts_of_links() {
        let secret = key("", 32);
        for line in [
            "https://a.example/?code=404&key=billing-2026".to_string(),
            "https://a.example/?code=SUMMER2026-SALE&sort=date".to_string(),
            format!("https://a.example/watch?v={secret}&list={secret}"),
            format!("https://a.example/files/{secret}"),
            "https://a.example/password/how-to-reset-it-in-2026".to_string(),
            "https://a.example/hooks/useLocalStorage2026Example".to_string(),
            "https://dana-from-accounts-2026@git.example.com/shop.git".to_string(),
        ] {
            assert_eq!(secrets(&line), Vec::<String>::new(), "{line}");
        }
    }
}
