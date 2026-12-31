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
    "base64",
    "sha256",
    "sha-256",
    "argon2",
    "argon2id",
    "pbkdf2",
];

/// Whether `value` says something about a secret (see `PLAIN_WORDS`).
pub(super) fn is_plain(value: &str) -> bool {
    let word = value.trim_matches(|c: char| !c.is_alphanumeric());
    PLAIN_WORDS.contains(&word.to_lowercase().as_str())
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
    let place = ["<", "${", "$(", "{", "["]
        .iter()
        .any(|s| value.starts_with(s));
    let mask = value.contains(['•', '●', '∙']) || value.contains("***") || value.contains("...");
    let your = value.to_ascii_lowercase().starts_with("your");
    let part = ["%s", "${"].iter().any(|s| value.contains(s));
    same || variable || place || mask || your || part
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

/// How many characters of `value` are in words, as in `Dot11SetDefaultKeyId`:
/// three small letters or more, or two after a capital.
pub(super) fn in_words(value: &str) -> usize {
    let bytes = value.as_bytes();
    let mut count = 0;
    let mut k = 0;
    while k < bytes.len() {
        let capital = usize::from(bytes[k].is_ascii_uppercase());
        let small = bytes[k + capital..].iter();
        let word = capital + small.take_while(|b| b.is_ascii_lowercase()).count();
        if word >= 3 {
            count += word;
        }
        k += word.max(1);
    }
    count
}

/// Whether `part` is written like a word in a name: `iso`, `ISO`, `Level2`.
pub(super) fn is_word(part: &str) -> bool {
    let letters = part.trim_end_matches(|c: char| c.is_ascii_digit());
    let small = letters.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let capitals = letters.len() - small.len();
    small.chars().all(|c| c.is_ascii_lowercase()) && (capitals <= 1 || small.is_empty())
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
        .is_some_and(|(name, rest)| rest.contains(|c| c != '=') && name.chars().all(in_name))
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
    let name = call || generic || slice || field || constant;
    name || number || link || value.starts_with('/') || place(value)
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
