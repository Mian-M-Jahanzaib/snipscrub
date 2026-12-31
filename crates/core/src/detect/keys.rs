//! Keys and tokens whose format gives them away: a known prefix, then a run
//! of the characters such a key is made of (see `formats`). Publishable keys
//! (`pk_live_`) and masked ones (`sk_live_...4242`) don't have that shape, so
//! they stay. The tokens of chat bots have no prefix, but parts of a known
//! length.

use std::ops::Range;

use super::formats::{FORMATS, Format, LENGTHS};
use super::{Match, SOFT, Text};

/// The rule for JSON web tokens.
pub(super) const WEB_TOKEN: &str = "jwt";
/// Words before a key that the OCR reads without the space: `key issk-...`.
const WORDS_BEFORE: &[&str] = &[
    // `https://api.telegram.org/bot482913550018:AA...`
    "bot", "is", "key", "token", "secret", "bearer", "to", "with", "use",
];

/// Kinds of keys on a security key, as SSH names them:
/// `sk-ssh-ed25519-cert-v01@openssh.com`.
const ALGORITHMS: &[&str] = &["sk-ssh-", "sk-ecdsa-"];

/// How long the signature of a JSON web token is: of 32, 48 or 64 bytes with
/// a shared secret, 64, 96 or 132 on a curve, and 256 or 512 with RSA.
const SIGNATURES: &[usize] = &[43, 64, 86, 128, 176, 342, 683];

/// At most this many `_` of a key are looked for where a space was read.
const LOST: usize = 2;

/// After a prefix without a sign, a key this long has a digit in it, and a
/// name in code often has none: `cio` starts one, and `Close...` looks alike.
const LONG: usize = 30;

pub(super) fn find(text: &Text) -> Vec<Match> {
    let chars = &text.chars;
    let mut found = Vec::new();
    let mut at = 0;
    // Where the letters and digits right before `at` start.
    let mut word = 0;
    while at < chars.len() {
        if at > 0 && !chars[at - 1].is_ascii_alphanumeric() {
            word = at;
        }
        // A key starts a piece of text: `KEY=ghp_...`, not `xghp_...`.
        let starts = word == at || is_word_before(&chars[word..at]);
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

fn is_word_before(word: &[char]) -> bool {
    let word = word.iter().map(char::to_ascii_lowercase);
    WORDS_BEFORE
        .iter()
        .any(|before| word.clone().eq(before.chars()))
}

/// The rule and end of a key starting at `at`, if one does.
fn key_at(text: &Text, at: usize) -> Option<(&'static str, usize)> {
    let known = FORMATS.iter().find_map(|format| {
        format.prefixes.iter().find_map(|prefix| {
            let start = prefix_end(text, at, prefix)?;
            let end = body_end(text, start, format);
            let is_name = |name: &str| text.string(at..end).starts_with(name);
            if ALGORITHMS.iter().any(|name| is_name(name)) {
                return None;
            }
            let body = text.string(start..end);
            let len = body.chars().count();
            let whole = (format.min..=format.max).contains(&len);
            let digit = body.contains(|c: char| c.is_ascii_digit());
            let sign = text
                .string(at..start)
                .contains(|c: char| !c.is_alphanumeric());
            let key = digit || (sign || len < LONG) && !body.contains(' ');
            (whole && key && !filled_in(&body)).then_some((format.rule, end))
        })
    });
    known.or_else(|| Some(("bot-token", bot_token(&text.chars, at)?)))
}

/// Whether `body` only fills the place of a key, as in `ghp_xxxxxxxx`: with
/// one or two different letters.
fn filled_in(body: &str) -> bool {
    let mut letters: Vec<char> = body.to_ascii_lowercase().chars().collect();
    letters.retain(|c| c.is_ascii_alphanumeric());
    letters.sort_unstable();
    letters.dedup();
    letters.len() <= 2
}

/// Where a chat bot's token starting at `at` ends: Telegram's is the bot's
/// number, `:AA` and 33 characters, Discord's three parts with dots between.
fn bot_token(c: &[char], at: usize) -> Option<usize> {
    let part = |from: usize| {
        let rest = c.get(from..).unwrap_or_default().iter();
        let len = rest.take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
        from + len.count()
    };
    let random = |range: Range<usize>| {
        let has = |kind: fn(&char) -> bool| c[range.clone()].iter().any(kind);
        has(char::is_ascii_digit) && has(char::is_ascii_lowercase) && has(char::is_ascii_uppercase)
    };
    let first = part(at);
    let number = c[at..first].iter().all(char::is_ascii_digit);
    if number && matches!(first - at, 8..=10) && c.get(first) == Some(&':') {
        let end = part(first + 1);
        let body = first + 1..end;
        let telegram = matches!(body.len(), 33..=37) && c[body.clone()].starts_with(&['A', 'A']);
        return (telegram && random(body)).then_some(end);
    }
    let second = part(first + 1);
    let end = part(second + 1);
    let discord = matches!(c.get(at), Some('M'..='O'))
        && matches!(first - at, 23..=28)
        && c.get(first) == Some(&'.')
        && matches!(second - first, 7..=8)
        && c.get(second) == Some(&'.')
        && matches!(end - second, 28..=41);
    (discord && random(at..first) && random(second + 1..end)).then_some(end)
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
    // Most don't get further than this.
    if look_alike(prefix.chars().next()?) != look_alike(*chars.get(at)?) {
        return None;
    }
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
    let small = if c.is_ascii() {
        c.to_ascii_lowercase()
    } else {
        c.to_lowercase().next().unwrap_or(c)
    };
    match small {
        '1' | 'l' | '|' | 'ł' => 'i',
        '0' | 'ó' | 'ö' => 'o',
        '5' | 'ş' | 'ś' => 's',
        '2' => 'z',
        'é' => 'e',
        'ú' | 'ü' => 'u',
        'ć' => 'c',
        'ñ' => 'n',
        c => c,
    }
}

/// Whether `value`, a JSON web token, is one down to its last letter: three
/// parts, the last as long as a signature. The OCR may have lost a letter.
pub(super) fn is_whole_token(value: &str) -> bool {
    let parts: Vec<usize> = value.split('.').map(str::len).collect();
    let signature = |len: usize| SIGNATURES.iter().any(|known| known.abs_diff(len) <= 1);
    parts.len() == 3 && signature(parts[2])
}

/// Whether `rule` is one that knows keys by their format.
pub(super) fn has_format(rule: &str) -> bool {
    FORMATS.iter().any(|format| format.rule == rule)
}

/// How many characters the start of a key in `range` still lacks, if keys
/// like it always have the same number (see `LENGTHS`).
pub(super) fn missing(text: &Text, range: &Range<usize>) -> Option<usize> {
    LENGTHS.iter().find_map(|(prefix, len)| {
        let start = prefix_end(text, range.start, prefix).filter(|start| *start <= range.end)?;
        len.checked_sub(text.string(start..range.end).len())
    })
}

/// Where the run of a key's characters starting at `from` ends. The run
/// goes on across a soft space unless an ordinary word follows it, over a
/// stray thin letter, and across a space where OCR lost a `_` if the key
/// would be too short without what follows. A key doesn't end with `.`; a
/// sentence does.
fn body_end(text: &Text, from: usize, format: &Format) -> usize {
    let chars = &text.chars;
    let mut k = from;
    while let Some(&c) = chars.get(k) {
        let more = c.is_ascii_alphanumeric()
            || format.extra.contains(c)
            || (c == SOFT && !word_at(chars, k + 1))
            || text.stray.contains(&k);
        let lost = c == ' '
            && format.extra.contains('_')
            && chars[from..k].iter().filter(|&&c| c == ' ').count() < LOST
            && chars[from..k].iter().filter(|&&c| c != SOFT).count() < format.min
            && code_at(chars, k + 1, format.extra);
        if !more && !lost {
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

/// Whether the text from `k` to the next space looks like more of a key: it
/// starts with one of the key's signs, or mixes letters and digits, or small
/// letters and capitals.
pub(super) fn code_at(chars: &[char], k: usize, extra: &str) -> bool {
    let piece = piece(chars, k);
    let starts_with_sign = piece.first().is_some_and(|&c| extra.contains(c));
    let mixed =
        piece.iter().any(char::is_ascii_digit) && piece.iter().any(char::is_ascii_alphabetic);
    let hump = |c: &[char]| c[0].is_ascii_lowercase() && c[1].is_ascii_uppercase();
    starts_with_sign || mixed || piece.windows(2).any(hump)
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
            ("aws-access-key", key("QUtJQ", 22) + "="),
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
            (
                "session-cookie",
                format!("{}.{}%2B{}", key("s%3A", 32), key("", 20), key("", 20)),
            ),
            ("aws-session-token", key("IQoJb3JpZ2luX2Vj", 300)),
            ("google-oauth", key("GOCSPX-", 28)),
            ("google-oauth", key("ya29.", 200)),
            ("google-oauth", key("1//0", 60)),
            ("digitalocean-token", key("dop_v1_", 64)),
            ("heroku-key", key("HRKU-AA", 58)),
            ("fly-token", key("fo1_", 43)),
            ("netlify-token", key("nfp_", 36)),
            ("supabase-key", key("sbp_", 40)),
            ("supabase-key", key("sb_secret_", 31)),
            ("planetscale-token", key("pscale_pw_", 43)),
            ("databricks-token", key("dapi", 32)),
            (
                "tailscale-key",
                format!("{}-{}", key("tskey-auth-", 11), key("", 32)),
            ),
            ("openshift-token", key("sha256~", 43)),
            ("gitlab-token", key("glrt-", 20)),
            (
                "gitlab-token",
                format!("{}.01.{}", key("glpat-", 27), key("", 9)),
            ),
            ("atlassian-token", key("ATATT3xFfGF0", 180)),
            ("atlassian-token", key("ATBB", 32)),
            ("pypi-token", key("pypi-AgEIcHlwaS5vcmc", 100)),
            ("rubygems-key", key("rubygems_", 48)),
            ("crates-io-token", key("cio", 32)),
            ("nuget-key", key("oy2", 43)),
            ("docker-token", key("dckr_pat_", 27)),
            ("sonar-token", key("squ_", 40)),
            ("pulumi-token", key("pul-", 40)),
            ("vault-token", key("hvs.", 24)),
            ("doppler-token", key("dp.pt.", 43)),
            (
                "1password-key",
                format!("{}-{}", key("A3-", 6), "A2B3C-4D5E6-F7G8H-J9K2M-N3P4Q"),
            ),
            ("age-key", key("AGE-SECRET-KEY-1", 58)),
            ("square-token", key("sq0atp-", 22)),
            ("slack-token", key("xapp-1-", 60)),
            (
                "discord-webhook",
                format!(
                    "https://discord.com/api/webhooks/{}/{}",
                    "123456789012345678",
                    key("", 68)
                ),
            ),
            ("facebook-token", key("EAAG", 180)),
            ("grafana-token", format!("{}_1a2b3c4d", key("glsa_", 32))),
            ("newrelic-key", key("NRAK-", 27)),
            ("sentry-token", key("sntryu_", 64)),
            ("linear-key", key("lin_api_", 40)),
            ("notion-token", key("ntn_", 46)),
            ("figma-token", key("figd_", 40)),
            (
                "postman-key",
                format!("{}-{}", key("PMAK-", 24), key("", 34)),
            ),
            ("dropbox-token", key("sl.", 140)),
            ("api-token", key("hf_", 34)),
            ("api-token", key("gsk_", 52)),
            ("bot-token", key("1234567890:AA", 33)),
            (
                "bot-token",
                format!("{}.Gh2x_Q.{}", key("MT", 24), key("", 38)),
            ),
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
        let (a, b, c) = (key("glpat-", 4), "caXbtW", key("", 8));
        assert_eq!(
            keys(&[a.as_str(), b, c.as_str()]),
            vec![("gitlab-token", format!("{a} {b} {c}"))]
        );
        // Not when the key is whole without what follows, nor across a word.
        let (whole, b) = (key("AIza", 35), key("", 18));
        assert_eq!(
            keys(&[whole.as_str(), b.as_str()]),
            vec![("google-api-key", whole.clone())]
        );
        assert_eq!(keys(&["AIza", "is", "how", "they", "start"]), vec![]);
        assert_eq!(keys(&["giftAnswerNum", "MoreMsg"]), vec![]);
        assert_eq!(
            keys(&[
                "A12A", "135AF", "A13A", "135B0", "A13B", "135B6", "A13E", "135B7"
            ]),
            vec![]
        );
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
    fn finds_keys_stuck_to_the_word_before() {
        let value = key("sk-proj-", 48);
        for word in ["is", "Key", "Bearer"] {
            let glued = format!("{word}{value}");
            assert_eq!(
                keys(&["the", glued.as_str(), "now"]),
                vec![("sk-key", value.clone())],
                "{word}"
            );
        }
    }

    #[test]
    fn leaves_look_alikes_alone() {
        let masked_dots = key("sk_live_...", 4);
        let masked_bullets = key("sk_live_••••••••", 4);
        let publishable = key("pk_live_", 24);
        let digest = format!("sha256:{}", "3b4f".repeat(16));
        let too_short = key("ghp_", 12);
        let inside_a_word = key("risk-", 30);
        let cache = format!("node-cache-x64-npm-{}", "3b4f".repeat(16));
        let filled_in = format!("ghp_{}", "x".repeat(36));
        let some_filled_in = format!("xoxb-{}-{}", "X".repeat(12), "X".repeat(12));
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
            [cache.as_str()],
            [filled_in.as_str()],
            [some_filled_in.as_str()],
            ["secretManagerClientConfigurationBuilderFactory"],
            ["CloseThreadpoolCleanupGroupMembers"],
            ["1735689600:AAPL"],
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
