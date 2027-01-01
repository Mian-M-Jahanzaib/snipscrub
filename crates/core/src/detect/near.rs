//! Passwords that nothing but their looks gives away, on a line that speaks of
//! one, of a login or of a server: `snmp-server community Falcon30indigo RO`,
//! `db.connect('dana', 'Winter2026!')`, `das WLAN-Passwort: Fjord30Meadow`.
//! There are too many tools, functions and languages to know them all (see
//! `command`), so the less a value looks like a password by itself, the more
//! the line has to say (docs/decisions/0020). It only looks at what no other
//! rule knows.

use std::ops::Range;

use super::between::QUOTES;
use super::looks::{Shape, shape};
use super::named::{PASSWORD, string};
use super::number::space;
use super::{Match, SOFT, Text};

/// What a word for a password has in it, in several languages, and words that
/// are one by themselves.
#[rustfmt::skip]
const PASSWORDS: &[&str] = &[
    "adgangskode", "contrasen", "geslo", "haslo", "hasło", "heslo", "jelszo", "jelszó", "kennwort",
    "losenord", "lozinka", "parola", "passcode", "passord", "passphrase", "passw", "pwd",
    "salasana", "senha", "sifre", "wachtwoord", "şifre", "κωδικός", "лозинка", "парола", "пароль",
    "パスワード", "密码", "密碼", "비밀번호",
];
const SHORT_PASSWORDS: &[&str] = &["clave", "mdp", "pass", "passe", "psk", "pw"];
/// The same for what speaks of a login or a secret.
#[rustfmt::skip]
const LOGINS: &[&str] = &[
    "bcrypt", "credential", "creds", "hmac", "jwt", "keychain", "keyring", "keystore", "secret",
    "securestring", "snmp", "zugangsdaten",
];
const SHORT_LOGINS: &[&str] = &[
    "auth",
    "community",
    "cryptsetup",
    "kinit",
    "login",
    "logon",
    "sudo",
];
/// Words that only hint at one: a user, a key, or what asks for a password.
#[rustfmt::skip]
const HINTS: &[&str] = &[
    "account", "accounts", "admin", "backup", "benutzer", "code", "connect", "connection",
    "database", "db", "decrypt", "domain", "email", "encrypt", "expect", "ftp", "guest", "host",
    "hostname", "hotspot", "imap", "join", "key", "keys", "ldap", "mail", "mariadb", "mongo",
    "mongodb", "mqtt", "mysql", "network", "oracle", "postgres", "postgresql", "psql", "rdp",
    "redis", "restic", "root", "router", "send", "sendkeys", "server", "sftp", "signin", "smb",
    "smtp", "sqlplus", "ssh", "ssid", "telnet", "token", "unlock", "user", "username", "users",
    "usuario", "utilisateur", "vault", "vnc", "vpn", "wifi", "wlan", "wpa", "zip",
];
/// The shortest of them that may be the end of a word: `getconnection`.
const PART: usize = 7;
/// How many words before the value one is if it's next to it, and how far away
/// it may be at all: a line of minified code is no sentence.
const NEXT_TO: usize = 3;
const FAR: usize = 40;
/// The shortest password looked for.
const SHORTEST: usize = 8;

/// How much a word speaks of a password.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hint {
    None,
    Weak,
    Login,
    Password,
}

/// What may be a password: its characters, and whether it's in quotes.
struct Value {
    chars: Range<usize>,
    quoted: bool,
}

/// Passwords in `text` that the other rules, which found `known`, know nothing
/// about.
pub(super) fn find(text: &Text, known: &[Match]) -> Vec<Match> {
    let c = &text.chars;
    let mut found = Vec::new();
    let mut words: Option<Vec<(usize, Hint)>> = None;
    for Value { chars, quoted } in values(c) {
        let mut value = string(c, &chars);
        // In a sentence, a `?` ends it.
        if quoted && value.ends_with('?') {
            value.pop();
            value.push('!');
        }
        let Some(shape) = shape(&value) else {
            continue;
        };
        // An address may cut into its end: `Walnut#70summit@sip.example.com`.
        let cut = |m: &Match| chars.start < m.chars.start && chars.end < m.chars.end;
        let overlaps =
            |m: &Match| m.chars.start < chars.end && chars.start < m.chars.end && !cut(m);
        if known.iter().any(overlaps) {
            continue;
        }
        let words = words.get_or_insert_with(|| hints(c));
        let before = words.partition_point(|(start, _)| *start < chars.start);
        let after = words.partition_point(|(start, _)| *start < chars.end);
        let has = |words: &[(usize, Hint)], hint| words.iter().any(|(_, word)| *word >= hint);
        let next_to = &words[before.saturating_sub(NEXT_TO)..before];
        let earlier = &words[before.saturating_sub(FAR)..before];
        let later = &words[after..words.len().min(after + FAR)];
        let hinted = has(earlier, Hint::Weak) || has(later, Hint::Weak);
        let sure = match shape {
            Shape::Sure => true,
            // `"GWin32Stream*"` is a type.
            Shape::Password if value.ends_with('*') => has(earlier, Hint::Login),
            Shape::Password | Shape::Words => hinted,
            Shape::Random => {
                has(next_to, Hint::Login)
                    || quoted && has(earlier, Hint::Weak)
                    || after_key(c, chars.start)
            }
            Shape::Dated => has(next_to, Hint::Password) || quoted && has(earlier, Hint::Weak),
            Shape::Phrase => quoted && has(earlier, Hint::Password),
            Shape::Name => quoted && has(earlier, Hint::Login),
        };
        let signs = matches!(shape, Shape::Sure | Shape::Password);
        if sure && (signs || !renamed(c, &value)) {
            found.push(Match {
                rule: PASSWORD,
                chars,
            });
        }
    }
    found
}

/// Whether `key:` is right before `start`, as for a Wi-Fi network.
fn after_key(c: &[char], start: usize) -> bool {
    let before = c[..start].iter().rev();
    let mut before = before.filter(|c| !matches!(**c, ' ' | SOFT));
    let signed = before.next() == Some(&':');
    let key: String = before.take(3).map(char::to_ascii_lowercase).collect();
    signed && key == "yek"
}

/// Whether `value` is on the line in other letters too, as a name in code is:
/// `BCRYPT_ECC_CURVE_X962P192V1: &str = "x962P192v1"`.
fn renamed(c: &[char], value: &str) -> bool {
    let line: String = c.iter().collect();
    let any = line.to_lowercase().matches(&value.to_lowercase()).count();
    any > line.matches(value).count()
}

/// Every word in `c`: where it starts, and how much it speaks of a password.
fn hints(c: &[char]) -> Vec<(usize, Hint)> {
    let mut words = Vec::new();
    let mut start = 0;
    for word in c.split(|c| !c.is_alphanumeric()) {
        if !word.is_empty() {
            let text: String = word.iter().collect::<String>().to_lowercase();
            // `password2`
            let text = text.trim_end_matches(|c: char| c.is_ascii_digit());
            // `dana@example.com`
            let mut host = c[start..].iter().take_while(|c| **c != ' ');
            let user = matches!(c[..start], [.., name, '@'] if name.is_alphanumeric());
            let address = user && host.any(|c| *c == '.');
            // `tool -u dana`
            let option = matches!(c[..start], [.., '-']) && c[start..].starts_with(&['u', ' ']);
            // `log in with`
            let next = c[start + word.len()..].iter().skip(1);
            let next: String = next.take_while(|c| c.is_alphabetic()).collect();
            let log_in = next == "in" && matches!(text, "log" | "logged" | "sign" | "signed");
            let around = if log_in {
                Hint::Login
            } else if address || option {
                Hint::Weak
            } else {
                Hint::None
            };
            // `getConnection`, but not `MEEwPwYIKwYBBQUHAgEWM2h0`
            let name = text.chars().all(char::is_alphabetic);
            let humps = word.chunk_by(|a, b| !a.is_lowercase() || !b.is_uppercase());
            let humps = humps.map(|hump| hump.iter().collect::<String>().to_lowercase());
            let humps = humps.filter(|_| name).map(|hump| hint(&hump));
            words.push((start, humps.fold(hint(text), Hint::max).max(around)));
        }
        start += word.len() + 1;
    }
    words
}

/// How much `word` speaks of a password by itself.
fn hint(word: &str) -> Hint {
    let is = |parts: &[&str], short: &[&str]| {
        parts.iter().any(|part| word.contains(part)) || short.contains(&word)
    };
    let part = |hint: &&str| hint.len() >= PART && word.ends_with(*hint);
    if is(PASSWORDS, SHORT_PASSWORDS) {
        Hint::Password
    } else if is(LOGINS, SHORT_LOGINS) {
        Hint::Login
    } else if HINTS.contains(&word) || HINTS.iter().any(part) {
        Hint::Weak
    } else {
        Hint::None
    }
}

/// The values on a line: what's between spaces or quotes, without the signs
/// around it, the names before it and the host after it.
fn values(c: &[char]) -> Vec<Value> {
    let mut values = Vec::new();
    let mut start = 0;
    for part in c.split(|c| matches!(*c, ' ' | SOFT) || QUOTES.contains(*c)) {
        let end = start + part.len();
        let quote = |k: usize| c.get(k).is_some_and(|c| QUOTES.contains(*c));
        let quoted = start > 0 && quote(start - 1) && quote(end);
        let chars = after_name(c, trim(c, start..end));
        if chars.len() >= SHORTEST {
            values.push(Value { chars, quoted });
        }
        start = end + 1;
    }
    // In quotes, the OCR may have put narrow spaces in it: `"Wi nter2026!"`.
    let quotes: Vec<usize> = (0..c.len()).filter(|k| QUOTES.contains(c[*k])).collect();
    for pair in quotes.windows(2).filter(|pair| c[pair[0]] == c[pair[1]]) {
        let mut chars = pair[0] + 1..pair[1];
        while chars.start < chars.end && space(c, chars.end - 1) {
            chars.end -= 1;
        }
        let inside = &c[chars.clone()];
        if chars.len() >= SHORTEST && inside.contains(&SOFT) && !inside.contains(&' ') {
            values.push(Value {
                chars,
                quoted: true,
            });
        }
    }
    values
}

/// `part` without the brackets and signs around it, those of bold text
/// (`**hunter2!**`), and a line's end as code writes it (`hunter2!\n`).
fn trim(c: &[char], part: Range<usize>) -> Range<usize> {
    let Range { mut start, mut end } = part;
    while start < end && "([{<>".contains(c[start]) {
        start += 1;
    }
    while start < end {
        let line_end = end - start > 2 && c[end - 2] == '\\' && matches!(c[end - 1], 'n' | 'r');
        if line_end {
            end -= 2;
        } else if ".,;:)]}>\\".contains(c[end - 1]) {
            end -= 1;
        } else if end - start > 2 && c[start] == '*' && c[end - 1] == '*' {
            (start, end) = (start + 1, end - 1);
        } else {
            break;
        }
    }
    start..end
}

/// `part` from after its names on, and up to the host of the user it names:
/// `/p:hunter2-prod`, `--user=dana:hunter2-prod`, `dana/hunter2-prod@db`.
fn after_name(c: &[char], part: Range<usize>) -> Range<usize> {
    let of_name = |c: &&char| c.is_alphanumeric() || "_-./\\@".contains(**c);
    let Range { mut start, end } = part;
    loop {
        let name = c[start..end].iter().take_while(of_name).count();
        let sign = start + name;
        if sign + SHORTEST >= end || !":=,".contains(c[sign]) {
            break;
        }
        start = sign + 1;
    }
    // `dana/`, but no path
    let mut slashes = (start..end).filter(|k| matches!(c[*k], '/' | '\\'));
    if let (Some(slash), None) = (slashes.next(), slashes.next())
        && slash > start
        && !(c[start..slash].contains(&'.') && has_query(&c[slash + 1..end]))
    {
        start = slash + 1;
    }
    let host = |k: &usize| {
        let host = &c[k + 1..end];
        let name = host
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'));
        c[*k] == '@' && name && host.iter().any(|c| c.is_alphabetic() || *c == '.')
    };
    let host = (start..end).rev().find(host);
    let named = start > part.start;
    let host = host.filter(|k| named && start + SHORTEST <= *k);
    start..host.unwrap_or(end)
}

/// Whether `path` asks a site for something, as in a link without its
/// `https://`: `youtube.com/watch?v=dQw4w9WgXcQ`.
fn has_query(path: &[char]) -> bool {
    let of_name = |c: &&char| c.is_ascii_alphanumeric() || matches!(**c, '_' | '-' | '.');
    let query = path.split(|c| *c == '?').nth(1).unwrap_or_default();
    let name = query.iter().take_while(of_name).count();
    name > 0 && query.get(name) == Some(&'=')
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, spaced};
    use super::*;

    fn passwords(line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let line = spaced(&words);
        let text = Text::new(&[&line]);
        let found = find(&text, &[]).into_iter();
        found.map(|found| text.string(found.chars)).collect()
    }

    #[test]
    fn finds_passwords_by_their_looks_and_what_the_line_says() {
        for (line, password) in [
            // Commands and settings of tools no rule knows
            ("somedb-cli connect dana Winter2026!", "Winter2026!"),
            ("sometool -u dana --with S3cure!Pass srv1", "S3cure!Pass"),
            ("user set admin Fjord30Meadow", "Fjord30Meadow"),
            ("community timber81-amber RO", "timber81-amber"),
            ("login dana kQ4xPz81Lm", "kQ4xPz81Lm"),
            ("office Falcon#28indigo", "Falcon#28indigo"),
            ("srv1 dana wL56?w6clRm", "wL56?w6clRm"),
            // After a user's name, before a host
            ("--auth=dana:Winter2026!", "Winter2026!"),
            ("smtp dana:Winter2026!@smtp.example.com", "Winter2026!"),
            ("db: dana/Fjord30Meadow@ORCL", "Fjord30Meadow"),
            ("dana.kim/wL56?w6clRm", "wL56?w6clRm"),
            // Code
            ("db.open('dana', 'Winter2026!')", "Winter2026!"),
            ("seal(user, \"Fjord30Meadow\");", "Fjord30Meadow"),
            ("jwt.sign(data, 'BlueFalcon77')", "BlueFalcon77"),
            ("openConnection('dana', 'Winter2026!')", "Winter2026!"),
            (
                "connect(\"dana\", \"kW%3poJtuTdsF_oKDQ\")",
                "kW%3poJtuTdsF_oKDQ",
            ),
            ("db.connect('dana', 'kQ4xPz81Lm')", "kQ4xPz81Lm"),
            (
                "expect(password).toBe('willow-canyon-63')",
                "willow-canyon-63",
            ),
            ("send \"Winter2026!\\r\"", "Winter2026!"),
            ("bcrypt.verify(hash, \"Winter2026?\")", "Winter2026?"),
            // Text
            ("dana@example.com Winter2026!", "Winter2026!"),
            ("the wifi is Lantern+90River.", "Lantern+90River"),
            ("use dana:Welcome@2026 to log in", "Welcome@2026"),
            (
                "the password was Willow.Canyon#63 before",
                "Willow.Canyon#63",
            ),
            ("new password Tiger%Silver21 set", "Tiger%Silver21"),
            ("Network: office Key: kQ4xPz81Lm", "kQ4xPz81Lm"),
            ("Das WLAN-Passwort: **Winter2026!**", "Winter2026!"),
            ("wachtwoord voor de wifi: Fjord30Meadow", "Fjord30Meadow"),
        ] {
            assert_eq!(passwords(line), vec![password], "{line}");
        }
        let line = glued(&["db.open(\"dana\",\"Wi", "nter2026!\")"]);
        let text = Text::new(&[&line]);
        let mut found = find(&text, &[]).into_iter();
        assert!(found.any(|found| text.string(found.chars) == "Winter2026!"));
    }

    #[test]
    fn leaves_what_the_line_says_nothing_about() {
        for line in [
            "See you at Euro2026! It starts at 10:42.",
            "Fjord30Meadow is a nice name for a boat",
            "let haystack = \"abc123def\", other = \"Winter2026!\";",
            "id: kQ4xPz81Lm",
            "BlueFalcon77 joined the server",
            "deployed willow-canyon-63 with the new password policy",
        ] {
            assert_eq!(passwords(line), Vec::<String>::new(), "{line}");
        }
    }

    #[test]
    fn leaves_names_versions_and_code() {
        for line in [
            // Users, hosts, versions, speeds
            "login: dana@DESKTOP-9W9KF72 on srv1.example.com",
            "user dana@web-01.example.com logged in",
            "the server has an i7-1165G7@2.80GHz",
            "code: eslint@9.1.0 and react@18.3.1-canary",
            // Names in code
            "password: Win32DeleteFile, sha256sum, Float16Array",
            "pub const STATUS_WRONG_PASSWORD: NTSTATUS = 0xC000006A;",
            "BCRYPT_ECC_CURVE_X962P192V1: &str = \"x962P192v1\"",
            "<type c:type=\"GWin32Stream*\"/>",
            "password = resourceState$jscomp$0;",
            "user: is_x86_feature_detected!(\"avx2\")",
            // Places in pages and projects
            "login: see guide.html#v2-setup or \"mochajs/mocha#4727d357ea\"",
            "fix the login in Billing.Web#482",
            "node18-alpine base image, user node",
            "server: java.util.Map$Entry2 or \"Outer$Inner2\"",
            "the user has paid Order#4821",
            "token: see [`beda18bce`] and PKCS#1v1.5",
            "let userId$1 = 0;",
            "Subject: =?utf-8?q?Login_f=C3=BCr_Dana?=",
            "server: v7a-*-windows-msvc, [a-zA-Z_@0-9]",
            // Links as browsers show them, and one with its start hidden
            "youtube.com/watch?v=dQw4w9WgXcQ",
            "youtu.be/dQw4w9WgXcQ?t=43",
            "s3.example.com/a.pdf?X-Amz-Expires=36o0&X-Amz-Signature",
            // Sums, colors, links, formats
            "token expires now+30days or size*16bit",
            "key guifg=#87afaf guibg=#51aebe",
            "user=name%20with%20spaces&id=482913",
            "login took time=21ms, retry timeout=30sec",
            "printf(\"user%5.2f\", x); server(\"Node%3d\")",
            "MEEwPwYIKwYBBQUHAgEWM2h0 RG9jcy9SZXBvc2l0b3J5Lmh0bTAZ",
            "Reconnects: DWORD, Lanman20Connects: DWORD",
            "byte-u8-ref, byte-u8-set!",
            "fortran90Loop start=\"\\@6<!if.\"",
            "the key is JSCompiler_inline$jscomp$0",
            "key: \"MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIz==\"",
        ] {
            assert_eq!(passwords(line), Vec::<String>::new(), "{line}");
        }
    }

    #[test]
    fn leaves_what_another_rule_found() {
        let words = ["mysql", "-u", "dana", "-pWinter2026!", "Fjord30Meadow@srv1"];
        let line = spaced(&words);
        let text = Text::new(&[&line]);
        let known = Match {
            rule: PASSWORD,
            chars: 16..27,
        };
        assert_eq!(text.string(known.chars.clone()), "Winter2026!");
        let found = find(&text, &[known]).into_iter();
        let found: Vec<String> = found.map(|found| text.string(found.chars)).collect();
        assert!(
            !found.iter().any(|found| found.contains("Winter")),
            "{found:?}"
        );
    }
}
