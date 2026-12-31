//! What a value looks like by itself: made up or random, as a secret is, or a
//! word, a variable, code, a place, a stand-in for a secret. The rules put
//! this together with the name before the value, or where it is.

/// The shortest secret looked for in the rest of the image.
const AGAIN: usize = 6;
/// The shortest random-looking value, the shortest without both small letters
/// and capitals, and the shortest made of hex digits.
const RANDOM: usize = 20;
const RANDOM_ONE_CASE: usize = 24;
const RANDOM_HEX: usize = 32;
/// Numbers that names in code have: `Win32`, `sha256`, `dot11`.
#[rustfmt::skip]
const NUMBERS_IN_NAMES: &[&str] = &[
    "11", "16", "32", "64", "128", "256", "512", "1252", "8601", "8859",
];
/// Values that say something about the secret and aren't one.
const PLAIN_WORDS: &[&str] = &[
    "true",
    "false",
    "null",
    "none",
    "undefined",
    "string",
    "str",
    "text",
    "char",
    "varchar",
    "bool",
    "boolean",
    "integer",
    "int",
    "number",
    "bytes",
    "object",
    "any",
    "unknown",
    "read",
    "write",
    "required",
    "optional",
    "missing",
    "present",
    "absent",
    "invalid",
    "incorrect",
    "wrong",
    "expired",
    "changed",
    "hidden",
    "enabled",
    "disabled",
    "default",
    "empty",
    "unset",
    "never",
    "clear",
    "pass",
    "passed",
    "fail",
    "failed",
    "weak",
    "strong",
    "password",
    "secret",
    "token",
    "auto",
    "prompt",
    "2-step",
    "2-factor",
    "base64",
    "sha256",
    "sha-256",
    "argon2",
    "argon2id",
    "pbkdf2",
];

/// What a word that only describes a secret ends in, after a `-`, and what it
/// does after a number: `Base64-encoded`, `12-digit`.
#[rustfmt::skip]
const DESCRIBES: &[&str] = &[
    "based", "encoded", "encrypted", "hashed", "protected", "signed",
];
const UNITS: &[&str] = &["bit", "byte", "char", "character", "digit"];

/// Whether `value` says something about a secret (see `PLAIN_WORDS`).
pub(super) fn is_plain(value: &str) -> bool {
    let word = value.trim_matches(|c: char| !c.is_alphanumeric());
    let word = word.to_lowercase();
    let describes = word.rsplit_once('-').is_some_and(|(first, last)| {
        let number = first.chars().all(|c| c.is_ascii_digit());
        DESCRIBES.contains(&last) || number && UNITS.contains(&last)
    });
    describes || PLAIN_WORDS.contains(&word.as_str())
}

/// Whether `value` stands in for a secret: a mask (`****`), a variable
/// (`${DB_PASSWORD}`, `%TOKEN%`), or a place to fill in (`<password>`,
/// `your-api-key`, `Bearer ${token}`).
pub(super) fn stands_in(value: &str) -> bool {
    let first = value.chars().next();
    let same = value.chars().count() > 1 && value.chars().all(|c| Some(c) == first);
    // A variable's name is all in capitals, or has none.
    let name = |s: &str| {
        let one_case = !(s.contains(char::is_lowercase) && s.contains(char::is_uppercase));
        !s.is_empty() && one_case && s.chars().all(|c| in_name(c) || c == ':')
    };
    let percent = value.strip_prefix('%').and_then(|v| v.strip_suffix('%'));
    let variable = value.strip_prefix('$').is_some_and(name) || percent.is_some_and(name);
    // `<password>`, but not a random `<I+YKY]rL_kE*qNq?`
    let made_up = kinds(value) == 4 && value.len() >= 12 && no_words(value);
    let made_up = made_up && !value.contains(['"', '\'', '(', ',', ':', ';']);
    let place = ["<", "&lt;", "${", "$(", "{", "["]
        .iter()
        .any(|s| value.starts_with(s) && (!made_up || s.len() > 1));
    let mask = value.contains(['•', '●', '∙']) || value.contains("***") || value.contains("...");
    let your = value.to_ascii_lowercase().starts_with("your");
    // `user-%s`, but not a random password with `%s` in it
    let rest = value.replace("%s", "");
    let random = kinds(&rest) >= 3 && rest.len() >= 8;
    let part = value.contains("${") || rest.len() < value.len() && !random;
    // The first line of a key, which `private_key` finds
    let begin = value.starts_with("-----");
    same || variable || place || mask || your || part || begin
}

/// How many kinds of characters `value` has: small letters, capitals, digits
/// and signs.
pub(super) fn kinds(value: &str) -> usize {
    let has = |f: fn(char) -> bool| usize::from(value.contains(f));
    has(char::is_lowercase)
        + has(char::is_uppercase)
        + has(|c| c.is_ascii_digit())
        + has(|c| !c.is_alphanumeric() && c != ' ')
}

/// Whether `value`, in a table's column of secrets, can be one.
pub(super) fn could_be(value: &str) -> bool {
    value.chars().count() >= 4 && !is_plain(value) && !stands_in(value) && !place(value)
}

/// Whether `value` is no word nor a date, but made up to be a secret.
pub(super) fn looks_made_up(value: &str) -> bool {
    let letter = value.contains(|c: char| c.is_alphabetic());
    let other = value.contains(|c: char| c.is_ascii_digit() || is_odd(c));
    letter && other && !of_words(value)
}

/// Whether `value`, where a password may be, is one and no word or name.
pub(super) fn is_password(value: &str) -> bool {
    looks_made_up(value) || passphrase(value) || odd_letters(value, true)
}

/// What a value looks like by itself, the surest last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shape {
    /// `BlueFalcon77`, as people's names on a site and products do too.
    Name,
    /// `willow-canyon-63`, as names of servers do too.
    Phrase,
    /// `Willow.Canyon#63`, `Tiger%Silver21`, as a ticket of a project may do.
    Dated,
    /// `kQ4xPz81Lm`, as ids do too, and `amber81-timber`, as versions do.
    Random,
    /// `Fjord30Meadow`: few names do.
    Words,
    /// `Winter2026!`, `Welcome@2026`, `S3cure!Pass`: hardly anything else does.
    Password,
    /// `Falcon#28indigo`, `wL56?w6clRm`: nothing else does.
    Sure,
}

/// What `value` looks like, if it may be a password.
pub(super) fn shape(value: &str) -> Option<Shape> {
    let is_sign = |c: char| is_odd(c) || c == '?';
    let of_value = |c: char| c.is_alphanumeric() || is_sign(c) || "-_.".contains(c);
    let letters = value.matches(|c: char| c.is_alphabetic()).count();
    let digits = value.matches(|c: char| c.is_ascii_digit()).count();
    let long = (8..=64).contains(&value.len()) && letters >= 3 && digits > 0;
    let other = [".", "0x", "#x"].iter().any(|s| value.starts_with(s)) || refers(value);
    let other = other || encoded(value) || stands_in(value) || at_place(value);
    if !long || other || !value.chars().all(of_value) {
        return None;
    }
    let core = value.trim_matches(is_sign);
    let parts: Vec<&str> = core.split(is_sign).collect();
    // `+` and `=` are in base64 too, and in sums: `now+30days`.
    let sign = |c: char| is_sign(c) && !matches!(c, '+' | '=');
    if core.contains(sign) {
        // `size*16bit`
        let unit = |part: &&str| {
            let unit = part.trim_start_matches(|c: char| c.is_ascii_digit());
            unit.len() < part.len() && unit.len() <= 4 && is_word(unit)
        };
        let sum = !core.contains(|c| sign(c) && c != '*');
        let names = parts.iter().all(|part| is_name(part) || sum && unit(part));
        if word_sign_word(core) || !names && kinds(value) == 4 && no_words(value) {
            return Some(Shape::Sure);
        }
        // `Welcome@2026`, but not `len*2`
        let capital = parts[0].starts_with(|c: char| c.is_ascii_uppercase());
        let number = parts[1].len() >= 2 && parts[1].chars().all(|c| c.is_ascii_digit());
        let dated = parts.len() == 2 && capital && number && core.contains(['@', '#', '!']);
        // `Order#2026` is no password.
        if dated && is_real_word(parts[0]) && !core.contains('#') || !names {
            return Some(Shape::Password);
        }
        let words: Vec<&str> = parts[0].split(['.', '-', '_']).collect();
        if dated && words.len() <= 3 && words.iter().all(|word| is_real_word(word)) {
            return Some(Shape::Dated);
        }
        // `Tiger%Silver21`, and `Outer$Inner2`, which may be a class
        let last = parts[1].trim_end_matches(|c: char| c.is_ascii_digit());
        let both = parts.len() == 2
            && [parts[0], last].iter().all(|word| {
                is_real_word(word) && word.starts_with(|c: char| c.is_ascii_uppercase())
            });
        if both {
            let class = core.contains('$');
            return Some(if class { Shape::Phrase } else { Shape::Dated });
        }
    }
    // `Winter2026!`, but not `aGVsbG8=`, `notes2.txt~` or `lib2to3.*`
    let end = |c: char| sign(c) && !matches!(c, '?' | '~');
    let all = value.ends_with('*') && core.ends_with(['.', '-', '_']);
    if value.ends_with(end) && !all {
        return Some(Shape::Password);
    }
    // `Lantern+90River`, but not `now+30days`
    let capital = value.contains(|c: char| c.is_ascii_uppercase());
    if let [first, last] = parts[..]
        && capital
        && core.len() == value.len()
        && value.contains('+')
        && word_number_word(&[first, last].concat())
    {
        return Some(Shape::Words);
    }
    if core.len() < value.len() || parts.len() > 1 {
        return None;
    }
    let one = value.chars().all(|c| c.is_ascii_alphanumeric());
    // `beda18bce`, a commit
    let hex = value.chars().all(|c| c.is_ascii_hexdigit());
    if word_number_word(value) && !hex {
        // `node18-alpine` is a version.
        let small = value.contains('-') && !value.contains(|c: char| c.is_ascii_uppercase());
        return Some(if small { Shape::Random } else { Shape::Words });
    }
    if one && value.len() >= 10 && kinds(value) == 3 && no_words(value) {
        return Some(Shape::Random);
    }
    if phrase(value) {
        return Some(Shape::Phrase);
    }
    // `BlueFalcon77`, but not `sha256`
    let word = value.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = &value[word.len()..];
    let name = (2..=4).contains(&number.len()) && !NUMBERS_IN_NAMES.contains(&number);
    (one && name && in_words(word) == word.len()).then_some(Shape::Name)
}

/// Whether `value` is two words or more and a number, with the same sign
/// between them: `willow-canyon-63`, `clover.pepper.29`.
pub(super) fn phrase(value: &str) -> bool {
    ['-', '.', '_'].iter().any(|sign| {
        value.rsplit_once(*sign).is_some_and(|(words, number)| {
            let digits = number.chars().all(|c| c.is_ascii_digit());
            let more = words.contains(*sign) && words.split(*sign).all(is_real_word);
            (2..=4).contains(&number.len()) && digits && more
        })
    })
}

/// Whether `value` is a place in a page or in a project's history
/// (`guide.html#v2-setup`, `cli#c12ea07`), a macro of Rust
/// (`is_x86_feature_detected!`), a name that a bundler of JavaScript made
/// (`toArray$1`, `key$jscomp$0`), a standard (`PKCS#1v1.5`), or a pattern
/// (`v7a-*-windows`).
fn refers(value: &str) -> bool {
    let page = [".html#", ".htm#", ".md#", ".php#"];
    let commit = value.split_once('#').is_some_and(|(name, commit)| {
        let hex = commit.chars().all(|c| c.is_ascii_hexdigit());
        let digit = commit.contains(|c: char| c.is_ascii_digit());
        name.chars().all(|c| in_name(c) || matches!(c, '-' | '.'))
            && hex
            && digit
            && commit.len() >= 7
    });
    let call = value.strip_suffix('!').is_some_and(|name| {
        let small = name.chars().all(|c| in_name(c) && !c.is_ascii_uppercase());
        small && name.contains('_') && name.ends_with(|c: char| c.is_ascii_lowercase())
    });
    let numbered = value.rsplit_once('$').is_some_and(|(name, number)| {
        let digits = number.chars().all(|c| c.is_ascii_digit());
        let most = if name.contains('$') { 1 } else { 2 };
        let named = name.chars().all(|c| in_name(c) || c == '$');
        named && digits && (1..=most).contains(&number.len())
    });
    let pattern = ["-*", "*-", "a-z", "0-9"];
    let other = pattern.iter().any(|part| value.contains(part)) || value.starts_with("PKCS#");
    page.iter().any(|page| value.contains(page)) || commit || call || numbered || other
}

/// Whether `value` is in the code of a link or a mail (`a%20b`, `=?utf-8?...`),
/// a name and its value (`a=b`, `a&b=c`), or has signs that only code has
/// (`%5.2f`).
fn encoded(value: &str) -> bool {
    let percent = |code: &str| {
        let hex = code.chars().take(2).filter(char::is_ascii_hexdigit);
        // `%5.2f`, but not `%3poJtu`
        let number = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-');
        let format = code.trim_start_matches(number);
        let word = format.chars().take_while(char::is_ascii_alphanumeric);
        hex.count() == 2 || format.len() < code.len() && word.count() <= 1
    };
    let code = [
        "=?", "?=", "==", "!=", "&&", "++", "&#", "%d", "?q?", "?Q?", "?b?", "?B?",
    ];
    let named = |rest: &str| {
        let name = rest.trim_start_matches(in_name);
        name.len() < rest.len() && name.len() > 1 && name.starts_with('=')
    };
    value.split('%').skip(1).any(percent)
        || code.iter().any(|sign| value.contains(sign))
        || value.split('&').any(named)
}

/// Whether `value` is an address, a user on a computer
/// (`dana@DESKTOP-9W9KF72`), or a thing and its version or speed
/// (`eslint@9.1.0`, `i7-1165G7@2.80GHz`).
fn at_place(value: &str) -> bool {
    let Some((user, host)) = value.rsplit_once('@') else {
        return false;
    };
    let of_name = |c: char| in_name(c) || matches!(c, '-' | '.');
    let small = user.len() >= 2 && !user.contains(|c: char| c.is_ascii_uppercase());
    let user = small && user.chars().all(of_name) && all_words(user);
    let number = host.starts_with(|c: char| c.is_ascii_digit()) && host.contains('.');
    let ending = host.rsplit_once('.').is_some_and(|(_, ending)| {
        (2..=6).contains(&ending.len()) && ending.chars().all(|c| c.is_ascii_lowercase())
    });
    host.chars().all(of_name) && (number || ending || user && host.contains(['-', '.']))
}

/// Whether `c` starts with the prompt of a terminal: `dana@srv1:~/web$`,
/// `dana@Danas-MacBook-Pro ~ %`, `dana@DESKTOP-9W9KF72 MINGW64 ~/web`, or
/// `dana@srv1:N/web$`, its `~` misread.
pub(super) fn starts_with_prompt(c: &[char]) -> bool {
    let mut words = c.split(|c| *c == ' ');
    let first = words.next().unwrap_or_default();
    let Some(at) = first.iter().position(|c| *c == '@') else {
        return false;
    };
    let place = |c: &[char]| matches!(c, [':', '~' | '/' | '\\', ..]);
    let next = words
        .take(2)
        .any(|word| matches!(word, ['~', ..] | ['%' | '$' | '#']));
    let named = |c: &[char]| {
        let of_name = |c: &char| in_name(*c) || matches!(*c, '-' | '.');
        !c.is_empty() && c.iter().all(of_name)
    };
    let host = first[at + 1..].split(|c| *c == ':').next();
    let misread = matches!(first, [.., '$' | '#'])
        && first[at..].contains(&':')
        && named(&first[..at])
        && host.is_some_and(named);
    at > 0 && ((at..first.len()).any(|k| place(&first[k..])) || next || misread)
}

/// Whether `value` is a word, a sign and another word with a number before it:
/// `Falcon#28indigo`, but not `size*16bit` or `fill#87afaf`.
fn word_sign_word(value: &str) -> bool {
    let digit = |c: char| c.is_ascii_digit();
    let sign = |k: usize| value[k..].chars().next().unwrap_or(' ');
    let mut word = false;
    let mut start = 0;
    for (k, c) in value.char_indices().chain([(value.len(), ' ')]) {
        if c != ' ' && !is_odd(c) && c != '?' {
            continue;
        }
        let part = &value[start..k];
        let rest = part.trim_start_matches(digit);
        let next = rest.split(['-', '_', '.']).next().unwrap_or_default();
        let number = part.len() - rest.len();
        let color = sign(start.saturating_sub(1)) == '#' && is_color(part);
        let least = match sign(start.saturating_sub(1)) {
            '#' | '!' | '$' | '^' => 3,
            '@' | '&' | '%' | '?' => 4,
            _ => usize::MAX,
        };
        if word && (1..=4).contains(&number) && next.len() >= least && is_real_word(next) && !color
        {
            return true;
        }
        word |= is_real_word(part);
        start = k + c.len_utf8();
    }
    false
}

/// Whether `value` is a color's six hex digits.
fn is_color(value: &str) -> bool {
    value.len() == 6 && value.chars().all(|c| c.is_ascii_hexdigit())
}

/// Whether `part` is a word of letters: three or more, and a vowel.
fn is_real_word(part: &str) -> bool {
    part.len() >= 3 && is_word(part) && in_words(part) == part.len()
}

/// Whether `part` could be a name in code, or a number: `pwd_len`,
/// `resourceState`, `v2.4.3`, `0xff`, but not `S3cure` or `1qaz`.
fn is_name(part: &str) -> bool {
    part.starts_with("0x")
        || part.split(['-', '_', '.']).all(|part| {
            let digits = part.matches(|c: char| c.is_ascii_digit()).count();
            let first = part.starts_with(|c: char| c.is_ascii_digit());
            is_word(part) || !first && in_words(part) + digits == part.len()
        })
}

/// Whether `value` is two words with a number between them: `Fjord30Meadow`,
/// `timber81-amber`, but not `Win32Window` or `PhysicalDeviceVulkan12Features`.
fn word_number_word(value: &str) -> bool {
    let first = value.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let last = first.trim_start_matches(|c: char| c.is_ascii_digit());
    let number = &first[..first.len() - last.len()];
    // `canyon11-walnut`, but not `dot11Ssid` or `base64-encoded`
    let dash = last.starts_with('-') && number == "11";
    let last = last.strip_prefix('-').unwrap_or(last);
    let first = &value[..value.len() - first.len()];
    let words = words_in(first);
    (2..=4).contains(&number.len())
        && (dash || !NUMBERS_IN_NAMES.contains(&number))
        && first.len() >= 3
        && words.len() <= 2
        && in_words(first) == first.len()
        && is_real_word(last)
}

/// Whether `value` can't be an ordinary word, as `postgres` can.
pub(super) fn stands_out(value: &str) -> bool {
    let letter = value.contains(|c: char| c.is_alphabetic());
    let other = value.contains(|c: char| c.is_ascii_digit() || is_odd(c));
    letter && other && value.chars().count() >= AGAIN
}

/// Signs that passwords have and words don't.
pub(super) fn is_odd(c: char) -> bool {
    "@#$%^&*!+=~".contains(c)
}

pub(super) fn looks_random(value: &str) -> bool {
    let digit = value.contains(|c: char| c.is_ascii_digit());
    let hex = value.chars().all(|c| c.is_ascii_hexdigit());
    if !digit || value.starts_with("AAAA") || value.starts_with("pk_") {
        return false;
    }
    if hex {
        return value.len() >= RANDOM_HEX && value.contains(|c: char| c.is_ascii_alphabetic());
    }
    // `51EEE242-AD87-11d3-9C1E-0090278BBD99` is an id, and
    // `KEY_ISO_Level2_Latch` a name.
    let parts: Vec<&str> = value.split('_').collect();
    if is_uuid(value) || (parts.len() >= 3 && parts.iter().all(|part| is_word(part))) {
        return false;
    }
    let mixed = value.contains(|c: char| c.is_ascii_lowercase())
        && value.contains(|c: char| c.is_ascii_uppercase());
    if !mixed {
        let plain = value.chars().all(|c| c.is_ascii_alphanumeric());
        return plain && value.len() >= RANDOM_ONE_CASE && changes(value) * 4 >= value.len();
    }
    value.len() >= RANDOM && no_words(value)
}

/// Whether `value`, with small letters and capitals in it, is no name made of
/// words: `eFpOWEpuWXFvJSpI`, but not `getUserIdOrNull`.
pub(super) fn no_words(value: &str) -> bool {
    changes(value) * 5 >= value.len() * 2 && in_words(value) * 5 < value.len() * 3
}

/// How many characters of `value` are of another kind than the one before.
/// In random text, most are. In names made of words, few are.
pub(super) fn changes(value: &str) -> usize {
    let kind = |c: u8| match c {
        b'a'..=b'z' => 0,
        b'A'..=b'Z' => 1,
        b'0'..=b'9' => 2,
        _ => 3,
    };
    let pairs = value.as_bytes().windows(2);
    pairs.filter(|pair| kind(pair[0]) != kind(pair[1])).count()
}

/// Whether `value`, all letters, has capitals where no word and no name made
/// of words has them: `IshCPH`, `dvtnaiuW`, but not `userPassword`, `UserID`.
pub(super) fn odd_capitals(value: &str) -> bool {
    let has = |f: fn(char) -> bool| value.contains(f);
    let both = has(|c| c.is_ascii_lowercase()) && has(|c| c.is_ascii_uppercase());
    let letters = value.chars().all(|c| c.is_ascii_alphabetic());
    let last = value.as_bytes().windows(2).last();
    let last = last.is_some_and(|c| c[0].is_ascii_lowercase() && c[1].is_ascii_uppercase());
    letters && both && (last || in_words(value) * 5 <= value.len() * 3)
}

/// Whether `value`, letters with a `-` or `_` at most, can be no word or name:
/// `eFpOWEpuWXFvJSpI`, or in a password's place `IshCPH`.
pub(super) fn odd_letters(value: &str, password: bool) -> bool {
    let letters = |c: char| c.is_ascii_alphabetic() || matches!(c, '-' | '_');
    let random = value.len() >= 8 && no_words(value) && !all_words(value);
    let odd = random || password && value.len() >= 6 && odd_capitals(value);
    odd && value.chars().all(letters)
}

/// Whether `value` is made of words and digits as passwords to remember are:
/// `correct-horse-battery-9`.
pub(super) fn passphrase(value: &str) -> bool {
    let digit = value.contains(|c: char| c.is_ascii_digit());
    digit && value.len() >= 16 && value.matches('-').count() >= 3
}

/// Words cut short in names in code, without a vowel.
const SHORT_WORDS: &[&str] = &[
    "btn", "cfg", "clr", "cmd", "cnt", "crt", "css", "ctl", "ctrl", "ctx", "dbg", "dbl", "dns",
    "dst", "fmt", "ftp", "hdr", "http", "https", "lng", "mgr", "msg", "pkcs", "pkg", "png", "prt",
    "ptr", "pwd", "rgb", "sql", "src", "ssh", "ssl", "str", "tcp", "tls", "tmp", "txt", "vtbl",
    "wnd", "xml",
];

/// The words in `value`, as in `Dot11SetDefaultKeyId`: three small letters or
/// more, or two after a capital, with a vowel among them (or see
/// `SHORT_WORDS`).
pub(super) fn words_in(value: &str) -> Vec<&str> {
    let bytes = value.as_bytes();
    let mut words = Vec::new();
    let mut k = 0;
    while k < bytes.len() {
        let capital = usize::from(bytes[k].is_ascii_uppercase());
        let small = bytes[k + capital..].iter();
        let word = capital + small.take_while(|b| b.is_ascii_lowercase()).count();
        if word >= 3 {
            let word = &value[k..k + word];
            let vowel = word.contains(|c| "aeiouyAEIOUY".contains(c));
            if vowel || SHORT_WORDS.contains(&word.to_ascii_lowercase().as_str()) {
                words.push(word);
            }
        }
        k += word.max(1);
    }
    words
}

/// How many characters of `value` are in words (see `words_in`).
pub(super) fn in_words(value: &str) -> usize {
    words_in(value).iter().map(|word| word.len()).sum()
}

/// Whether `part` is written like a word in a name: `iso`, `ISO`, `Level2`.
pub(super) fn is_word(part: &str) -> bool {
    let letters = part.trim_end_matches(|c: char| c.is_ascii_digit());
    let small = letters.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let capitals = letters.len() - small.len();
    small.chars().all(|c| c.is_ascii_lowercase()) && (capitals <= 1 || small.is_empty())
}

/// Whether all of `value` between `-`, `_` and `.` is written like words:
/// `Summer2026-sale`.
pub(super) fn all_words(value: &str) -> bool {
    value.split(['-', '_', '.']).all(is_word)
}

/// Whether `value` is a name made of words and numbers: `my-tls-cert-2026`.
pub(super) fn of_words(value: &str) -> bool {
    let parts: Vec<&str> = value.split(['-', '_', '.']).collect();
    parts.len() >= 3
        && parts.iter().all(|part| {
            let word = part.chars().all(|c| c.is_ascii_lowercase());
            word || part.chars().all(|c| c.is_ascii_digit())
        })
}

pub(super) fn is_uuid(value: &str) -> bool {
    value.split('-').map(str::len).eq([8, 4, 4, 4, 12])
}

/// Whether `value` is a name and value of its own: `KEY=...`.
pub(super) fn pair(value: &str) -> bool {
    value
        .trim_start_matches('(')
        .split_once('=')
        .is_some_and(|(name, rest)| {
            // `fsl=+63WC#` is a password with a `=` in it.
            let sign = |c: char| c == '=' || is_odd(c) && !matches!(c, '$' | '%');
            !rest.is_empty() && !rest.starts_with(sign) && name.chars().all(in_name)
        })
}

/// Whether an unquoted `value` is code or a place: a call, a type
/// (`Option<Token>`, `&'static`), a field (`config.password`, `$user->pass`),
/// a constant (`MAX_PATH`, `0x04`, `16u32`), a path or a link.
pub(super) fn code(value: &str) -> bool {
    // What a sign or an opening bracket is in front of is a name.
    let (refers, value) = match value.trim_start_matches('(') {
        inner if inner.starts_with(['&', '*', '$', '@', '\\']) => {
            (true, inner[1..].trim_start_matches('\''))
        }
        inner => (inner.len() < value.len(), inner),
    };
    let name_end = value
        .find(|c: char| !in_name(c) && c != '.')
        .unwrap_or(value.len());
    let (name, rest) = value.split_at(name_end);
    let digit = name.contains(|c: char| c.is_ascii_digit());
    let after = |signs: &[&str]| name_end > 0 && signs.iter().any(|sign| rest.starts_with(sign));
    let call = after(&["(", "[", "!(", "![", "!{", "::", "->"]) || (refers && after(&["{", "\\"]));
    let inner = rest.strip_prefix('<');
    let generic = name_end > 0
        && inner.is_some_and(|t| t.starts_with(|c: char| c.is_alphabetic() || "&'$*".contains(c)));
    let slice = refers && value.starts_with('[');
    let last = name.rsplit('.').next().unwrap_or_default();
    // `settings.oauth2_token`, but not `winter.2026`
    let snake = last.contains('_') && !value.contains(|c: char| c.is_uppercase());
    let dotted = name.contains('.');
    let field = rest.is_empty() && ((refers || dotted) && !digit || dotted && snake);
    // Codes to type in have digits in every part: `AB12_CD34`.
    let parts: Vec<&str> = last.split('_').filter(|part| !part.is_empty()).collect();
    let capitals = |part: &&str| part.len() > 2 && part.chars().all(|c| c.is_ascii_uppercase());
    let constant = rest.is_empty()
        && last.contains('_')
        && !last.contains(|c: char| c.is_ascii_lowercase())
        && parts.iter().any(capitals);
    let hex = value.strip_prefix("0x").unwrap_or_default();
    let hex = matches!(hex.len(), 1..=8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    let number = hex || number_type(value);
    let link = ["http://", "https://"].iter().any(|s| value.starts_with(s)) || value.contains("](");
    let name = call || generic || slice || field || constant || cmdlet(value);
    name || number || link || value.starts_with('/') || place(value)
}

/// Whether `value` is a command of PowerShell: `Read-Host`.
fn cmdlet(value: &str) -> bool {
    value.split_once('-').is_some_and(|(verb, noun)| {
        let verbs = [
            "Read",
            "Get",
            "New",
            "ConvertTo",
            "ConvertFrom",
            "Import",
            "Invoke",
        ];
        let name = noun.starts_with(|c: char| c.is_ascii_uppercase())
            && noun.chars().all(|c| c.is_ascii_alphabetic());
        name && verbs.contains(&verb)
    })
}

/// What `value` says in base64, or nothing if it isn't that.
pub(super) fn from_base64(value: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let (mut bits, mut count) = (0u32, 0);
    for c in value.trim_end_matches('=').bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Vec::new(),
        };
        bits = bits << 6 | u32::from(six);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    bytes
}

/// Whether `value` is a type of number, or a number with its type:
/// `uint64_t`, `1024u32`, `-5_000i64`, `4096UL`.
pub(super) fn number_type(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let digit = |c: char| c.is_ascii_digit() || matches!(c, '-' | '_' | '.');
    let kind = value.trim_start_matches(digit);
    let counted = value.starts_with(|c: char| c.is_ascii_digit() || c == '-');
    let name = kind.trim_end_matches("_t").trim_end_matches(digit);
    let bits = &kind.trim_end_matches("_t")[name.len()..];
    let sized = matches!(bits, "8" | "16" | "32" | "64" | "128");
    match name {
        "i" | "u" | "f" | "int" | "uint" | "float" => sized || (counted && kind == "u"),
        "isize" | "usize" => bits.is_empty(),
        "l" | "ll" | "ul" | "ull" => counted && bits.is_empty(),
        _ => false,
    }
}

/// Whether `value` is an option of a command, as in ``Pass `--target` ``.
pub(super) fn is_option(value: &str) -> bool {
    let name = value.strip_prefix("--").or_else(|| value.strip_prefix('-'));
    let name = name.and_then(|name| name.split(['=', ':']).next());
    name.is_some_and(|name| {
        name.starts_with(|c: char| c.is_ascii_lowercase())
            && !name.contains(|c: char| c.is_ascii_uppercase())
    })
}

/// Whether `value` is a path or a server: `/home/dana`, `~/.ssh`, `C:\\Users`,
/// `localhost:8080`.
pub(super) fn place(value: &str) -> bool {
    let home = ["~/", "./", "../"].iter().any(|s| value.starts_with(s));
    let root = value.starts_with('/') && value.matches('/').count() > 1;
    let server = value.split_once(':').is_some_and(|(host, port)| {
        let name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
        (host == "localhost" || host.contains('.') && host.chars().all(name))
            && matches!(port.len(), 2..=5)
            && port.chars().all(|c| c.is_ascii_digit())
    });
    home || root || server || value.get(1..3) == Some(":\\")
}

pub(super) fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
