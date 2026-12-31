//! Keys and tokens whose format gives them away: a known prefix, then a run
//! of the characters such a key is made of. Publishable keys (`pk_live_`)
//! and masked ones (`sk_live_...4242`) don't have that shape, so they stay.

use super::{Match, SOFT, Text};

struct Format {
    rule: &'static str,
    /// Any of these starts the key, matched loosely (see `prefix_end`).
    prefixes: &'static [&'static str],
    /// Characters of the rest of the key, besides letters and digits.
    extra: &'static str,
    /// Fewest and most characters after the prefix. The fewest is a few
    /// under the usual length, so a dropped character doesn't hide a key.
    min: usize,
    max: usize,
}

const ANY: usize = usize::MAX;

/// Kinds of keys on a security key, as SSH names them:
/// `sk-ssh-ed25519-cert-v01@openssh.com`.
const ALGORITHMS: &[&str] = &["sk-ssh-", "sk-ecdsa-"];

/// The formats v0.1 knows. The first that matches wins.
const FORMATS: &[Format] = &[
    Format {
        rule: "aws-access-key",
        prefixes: &["AKIA", "ASIA"],
        extra: "",
        min: 14,
        max: 20,
    },
    Format {
        rule: "github-token",
        prefixes: &["github_pat_"],
        extra: "_",
        min: 60,
        max: ANY,
    },
    Format {
        rule: "github-token",
        prefixes: &["ghp_", "gho_", "ghu_", "ghs_", "ghr_"],
        extra: "",
        min: 30,
        max: ANY,
    },
    Format {
        rule: "gitlab-token",
        prefixes: &["glpat-"],
        extra: "_-",
        min: 16,
        max: ANY,
    },
    Format {
        rule: "stripe-key",
        prefixes: &["sk_live_", "sk_test_", "rk_live_", "rk_test_", "whsec_"],
        extra: "",
        min: 16,
        max: ANY,
    },
    Format {
        rule: "slack-token",
        prefixes: &["xoxb-", "xoxp-", "xoxa-", "xoxr-", "xoxs-", "xoxe-"],
        extra: "-",
        min: 10,
        max: ANY,
    },
    Format {
        rule: "slack-webhook",
        prefixes: &[
            "https://hooks.slack.com/services/",
            "hooks.slack.com/services/",
        ],
        extra: "/",
        min: 20,
        max: ANY,
    },
    Format {
        rule: "sk-key",
        prefixes: &["sk-"],
        extra: "_-",
        min: 20,
        max: ANY,
    },
    Format {
        rule: "google-api-key",
        prefixes: &["AIza"],
        extra: "_-",
        min: 30,
        max: ANY,
    },
    Format {
        rule: "sendgrid-key",
        prefixes: &["SG."],
        extra: "_.-",
        min: 55,
        max: ANY,
    },
    Format {
        rule: "npm-token",
        prefixes: &["npm_"],
        extra: "",
        min: 30,
        max: ANY,
    },
    Format {
        rule: "shopify-token",
        prefixes: &["shpat_", "shpss_", "shpca_", "shppa_"],
        extra: "",
        min: 28,
        max: ANY,
    },
    // A JSON web token: base64 of `{"`, then the rest of its three parts.
    Format {
        rule: "jwt",
        prefixes: &["eyJ"],
        extra: "_.-",
        min: 27,
        max: ANY,
    },
    // An SSH key's fingerprint, as `ssh-keygen -l` and `ssh` print it. The
    // most keeps out the 64-character hex digests of container images.
    Format {
        rule: "ssh-fingerprint",
        prefixes: &["SHA256:"],
        extra: "+/",
        min: 38,
        max: 46,
    },
];

pub(super) fn find(text: &Text) -> Vec<Match> {
    let chars = &text.chars;
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        // A key starts a piece of text: `KEY=ghp_...`, not `xghp_...`.
        let starts = at == 0 || !chars[at - 1].is_ascii_alphanumeric();
        match starts.then(|| key_at(text, at)).flatten() {
            Some((rule, end)) => {
                found.push(Match {
                    rule,
                    chars: at..end,
                });
                at = end;
            }
            None => at += 1,
        }
    }
    found
}

/// The rule and end of a key starting at `at`, if one does.
fn key_at(text: &Text, at: usize) -> Option<(&'static str, usize)> {
    FORMATS.iter().find_map(|format| {
        format.prefixes.iter().find_map(|prefix| {
            let body = prefix_end(text, at, prefix)?;
            let end = body_end(text, body, format);
            let is_name = |name: &str| text.string(at..end).starts_with(name);
            if ALGORITHMS.iter().any(|name| is_name(name)) {
                return None;
            }
            let len = text.chars[body..end].iter().filter(|&&c| c != SOFT).count();
            (format.min..=format.max)
                .contains(&len)
                .then_some((format.rule, end))
        })
    })
}

/// Where `prefix` ends if it starts at `at`. Matched loosely, as OCR reads
/// look-alikes and often loses or splits `_` and `-`: a letter matches in
/// either case or as the digit or sign it's mistaken for (`l` or `1` for
/// `I`, `0` for `O`), and `_` or `-` match either, a space, or, in a prefix
/// with four letters and digits or more, nothing. Soft spaces inside the
/// prefix are read across, and a stray thin letter (see `Text::stray`) is
/// skipped.
fn prefix_end(text: &Text, at: usize, prefix: &str) -> Option<usize> {
    let chars = &text.chars;
    let can_drop = prefix.chars().filter(char::is_ascii_alphanumeric).count() >= 4;
    let mut k = at;
    for (n, want) in prefix.chars().enumerate() {
        while n > 0 && chars.get(k) == Some(&SOFT) {
            k += 1;
        }
        let matches = |k: usize| {
            let got = chars.get(k).copied();
            if want == '_' || want == '-' {
                matches!(got, Some('_' | '-' | ' '))
            } else {
                got.is_some_and(|got| look_alike(want) == look_alike(got))
            }
        };
        let droppable = (want == '_' || want == '-') && can_drop;
        if matches(k) {
            k += 1;
        } else if n > 0 && text.stray.contains(&k) && matches(k + 1) {
            k += 2;
        } else if !droppable {
            return None;
        }
    }
    Some(k)
}

/// What a character may be mistaken for, lower-cased.
pub(super) fn look_alike(c: char) -> char {
    match c.to_ascii_lowercase() {
        '1' | 'l' | '|' => 'i',
        '0' => 'o',
        '5' => 's',
        '2' => 'z',
        c => c,
    }
}

/// Where the run of a key's characters starting at `from` ends. The run
/// goes on across a soft space unless an ordinary word follows it, over a
/// stray thin letter, and across one space where OCR lost a `_` if the key
/// would be too short without what follows. A key doesn't end with `.`; a
/// sentence does.
fn body_end(text: &Text, from: usize, format: &Format) -> usize {
    let chars = &text.chars;
    let mut k = from;
    let mut lost_underscore = false;
    while let Some(&c) = chars.get(k) {
        let more = c.is_ascii_alphanumeric()
            || format.extra.contains(c)
            || (c == SOFT && !word_at(chars, k + 1))
            || text.stray.contains(&k);
        let lost = c == ' '
            && !lost_underscore
            && format.extra.contains('_')
            && chars[from..k].iter().filter(|&&c| c != SOFT).count() < format.min
            && code_at(chars, k + 1, format.extra);
        if lost {
            lost_underscore = true;
        } else if !more {
            break;
        }
        k += 1;
    }
    while k > from && matches!(chars[k - 1], '.' | SOFT | ' ') {
        k -= 1;
    }
    k
}

/// The text from `k` to the next space.
fn piece(chars: &[char], k: usize) -> Vec<char> {
    chars[k.min(chars.len())..]
        .iter()
        .take_while(|&&c| c != ' ' && c != SOFT)
        .copied()
        .collect()
}

/// Whether the text from `k` to the next space is an ordinary word, not
/// more of a key: four letters or more, lower case after the first.
pub(super) fn word_at(chars: &[char], k: usize) -> bool {
    let piece = piece(chars, k);
    piece.len() >= 4
        && piece[0].is_ascii_alphabetic()
        && piece[1..].iter().all(char::is_ascii_lowercase)
}

/// Whether the text from `k` to the next space looks like more of a key:
/// it starts with one of the key's signs, or mixes letters and digits.
fn code_at(chars: &[char], k: usize, extra: &str) -> bool {
    let piece = piece(chars, k);
    let starts_with_sign = piece.first().is_some_and(|&c| extra.contains(c));
    let mixed =
        piece.iter().any(char::is_ascii_digit) && piece.iter().any(char::is_ascii_alphabetic);
    starts_with_sign || mixed
}

#[cfg(test)]
mod tests {
    use super::super::testing::{CHAR, glued, key, layout, shifted, spaced};
    use super::*;
    use crate::Line;

    /// The rules and texts found in a line of these words.
    fn keys(words: &[&str]) -> Vec<(&'static str, String)> {
        keys_in(&spaced(words))
    }

    fn keys_in(line: &Line) -> Vec<(&'static str, String)> {
        let text = Text::new(&[line]);
        find(&text)
            .into_iter()
            .map(|m| (m.rule, text.string(m.chars)))
            .collect()
    }

    fn one(words: &[&str]) -> Option<&'static str> {
        match keys(words)[..] {
            [(rule, _)] => Some(rule),
            _ => None,
        }
    }

    #[test]
    fn finds_every_known_format() {
        let cases = [
            ("aws-access-key", key("AKIA", 16)),
            ("aws-access-key", key("ASIA", 16)),
            ("github-token", key("ghp_", 36)),
            ("github-token", key("github_pat_", 82)),
            ("gitlab-token", key("glpat-", 20)),
            ("stripe-key", key("sk_live_", 24)),
            ("stripe-key", key("rk_test_", 99)),
            ("stripe-key", key("whsec_", 32)),
            (
                "slack-token",
                format!("{}-{}", key("xoxb-", 12), key("", 24)),
            ),
            (
                "slack-webhook",
                key("https://hooks.slack.com/services/T", 40),
            ),
            ("sk-key", key("sk-proj-", 48)),
            ("google-api-key", key("AIza", 35)),
            (
                "sendgrid-key",
                format!("{}.{}", key("SG.", 22), key("", 43)),
            ),
            ("npm-token", key("npm_", 36)),
            ("shopify-token", key("shpat_", 32)),
            (
                "jwt",
                format!("{}.{}.{}", key("eyJ", 33), key("eyJ", 20), key("", 43)),
            ),
            ("ssh-fingerprint", key("SHA256:", 43)),
        ];
        for (rule, value) in cases {
            let line = format!("TOKEN=\"{value}\"");
            assert_eq!(
                keys(&[line.as_str()]),
                vec![(rule, value.clone())],
                "{value}"
            );
        }
    }

    #[test]
    fn finds_keys_the_ocr_misread() {
        // `I` read as `l`, `O` as `0`.
        assert_eq!(one(&[key("Alza", 35).as_str()]), Some("google-api-key"));
        assert_eq!(one(&[key("AKlA", 16).as_str()]), Some("aws-access-key"));
        assert_eq!(one(&[key("x0xb-", 30).as_str()]), Some("slack-token"));
        // Underscores lost or read as spaces.
        assert_eq!(
            one(&["sk", "live", key("", 24).as_str()]),
            Some("stripe-key")
        );
        assert_eq!(one(&[key("sklive", 24).as_str()]), Some("stripe-key"));
        // A JWT at the end of a sentence.
        let token = key("eyJ", 40);
        assert_eq!(keys(&[format!("{token}.").as_str()]), vec![("jwt", token)]);
    }

    #[test]
    fn reads_across_splits_at_narrow_letters() {
        // Windows OCR split the key at its `i` and between letters, close
        // together: soft spaces, read across.
        let rest = key("", 24);
        let (a, b) = rest.split_at(10);
        let line = glued(&["KEY=sk_l", "i", "ve_", a, b]);
        assert_eq!(
            keys_in(&line),
            vec![("stripe-key", format!("sk_live_{rest}"))]
        );
        // An ordinary word after the key isn't more of it.
        let token = key("ghp_", 36);
        let line = glued(&[token.as_str(), "please"]);
        assert_eq!(keys_in(&line), vec![("github-token", token.clone())]);
    }

    #[test]
    fn reads_across_an_underscore_read_as_a_space() {
        let (a, b) = (key("AIza", 16), key("", 18));
        assert_eq!(
            keys(&[a.as_str(), b.as_str()]),
            vec![("google-api-key", format!("{a} {b}"))]
        );
        // Not when the key is whole without what follows, nor across a word.
        let whole = key("AIza", 35);
        assert_eq!(
            keys(&[whole.as_str(), b.as_str()]),
            vec![("google-api-key", whole.clone())]
        );
        assert_eq!(keys(&["AIza", "is", "how", "they", "start"]), vec![]);
    }

    #[test]
    fn skips_a_thin_letter_read_twice_where_two_pieces_meet() {
        // Two passes read `SG` and `.rest`; the second saw the edge of the
        // `G` as an `i`.
        let rest = format!("{}.{}", key("", 22), key("", 43));
        let start = layout(&["KEY=SG"], 8.0, 0.0);
        let end = shifted(
            layout(&[format!("i.{rest}").as_str()], 8.0, 0.0),
            6.0 * CHAR,
        );
        let texts = [Text::new(&[&start, &end])];
        let found: Vec<_> = find(&texts[0])
            .into_iter()
            .map(|m| (m.rule, texts[0].string(m.chars)))
            .collect();
        assert_eq!(found, vec![("sendgrid-key", format!("SGi.{rest}"))]);
    }

    #[test]
    fn leaves_look_alikes_alone() {
        let masked_dots = key("sk_live_...", 4);
        let masked_bullets = key("sk_live_••••••••", 4);
        let publishable = key("pk_live_", 24);
        let digest = format!("sha256:{}", "3b4f".repeat(16));
        let too_short = key("ghp_", 12);
        let inside_a_word = key("risk-", 30);
        let commit = "7604ef17282a880005dced762a63989d3a6fbec0";
        for words in [
            [masked_dots.as_str()],
            [masked_bullets.as_str()],
            [publishable.as_str()],
            [digest.as_str()],
            ["sk-ssh-ed25519-cert-v01@openssh.com"],
            ["sk-ecdsa-sha2-nistp256@openssh.com"],
            [too_short.as_str()],
            [inside_a_word.as_str()],
            [commit],
            ["SKIP-LIST-ITEMS"],
        ] {
            assert_eq!(keys(&words), vec![], "{words:?}");
        }
        // Short prefixes need their `_` or `-`: "sk" plus letters is a word.
        assert_eq!(keys(&["skeleton_loading_component_names"]), vec![]);
        assert_eq!(keys(&["npm", "install", "left-pad"]), vec![]);
    }
}
