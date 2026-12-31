//! Logins in one piece: URLs with a password in them
//! (`postgres://app:...@10.0.0.5/prod`), with or without what the URL starts
//! with, database connection strings (`Server=db;User Id=sa;Password=...;`),
//! lines of a `.pgpass` file and the text of a Wi-Fi code.
//! Those of a database are hidden whole, as they also say where it is; in a
//! web address, only the user and password are.

// Unlike `std`, `core` has nothing that opens a connection (docs/decisions/0007).
use core::net::Ipv4Addr;
use std::ops::Range;

use super::named::PASSWORD;
use super::{Match, SOFT, Text, looks, number};

pub(super) const URL: &str = "url-with-password";
pub(super) const CONNECTION: &str = "connection-string";
/// The longest user name and password a URL is searched for.
const LONGEST: usize = 128;
/// What ends a URL, besides a space.
const URL_ENDS: &str = "\"'`<>()[]{},;|";
const QUOTES: &str = "\"'`";
/// What comes before a name or an address, not before a password.
const NOT_USERS: &[&str] = &["mailto", "sip", "sips", "acct", "xmpp"];

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found = Vec::new();
    let mut k = 0;
    while k < c.len() {
        let login = url(c, k)
            .or_else(|| bare(c, k))
            .map(|chars| (URL, chars))
            .or_else(|| connection(c, k).map(|chars| (CONNECTION, chars)))
            .or_else(|| in_fields(c, k).map(|chars| (PASSWORD, chars)));
        k = match login {
            Some((rule, chars)) => {
                let end = chars.end;
                found.push(Match { rule, chars });
                end
            }
            None => k + 1,
        };
    }
    found
}

/// The URL whose `://` starts at `k`, if it has a password. The OCR puts
/// spaces around signs at times: `postgres : //app : ...@db. example . org`.
fn url(c: &[char], k: usize) -> Option<Range<usize>> {
    let skip = |k: usize| k + usize::from(number::space(c, k));
    let slashes = skip(k + 1);
    if c[k] != ':' || c.get(slashes..slashes + 2) != Some(&['/', '/']) {
        return None;
    }
    let host = after_login(c, skip(slashes + 2))?;

    match scheme(c, k) {
        Some(start) => Some(start..url_end(c, host)),
        None => Some(skip(slashes + 2)..host - 1),
    }
}

/// Where a URL whose `://` is at `k` starts. `None` if it's a web address.
fn scheme(c: &[char], k: usize) -> Option<usize> {
    let end = k - usize::from(k > 0 && number::space(c, k - 1));
    let in_name = |c: &&char| c.is_ascii_alphanumeric() || "+-.".contains(**c);
    let start = end - c[..end].iter().rev().take_while(in_name).count();
    let name: String = c[start..end].iter().collect();
    (!name.to_ascii_lowercase().starts_with("http")).then_some(start)
}

/// The login that `text` ends in, if it was broken before the `@`:
/// `postgres://app:9s8dK`. A port has no letters, and a name no digits.
pub(super) fn cut(text: &Text) -> Option<Range<usize>> {
    let c = &text.chars;
    let sign = c.windows(3).rposition(|w| w == [':', '/', '/'])?;
    let login = text.string(sign + 3..c.len());
    let (user, password) = login.split_once(':')?;
    let in_name = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);
    let whole = !user.is_empty()
        && user.chars().all(in_name)
        && !password.contains(|c: char| c == ' ' || c == '/' || URL_ENDS.contains(c));
    let made_up = looks::looks_made_up(password) && !looks::stands_in(password);
    (whole && made_up).then(|| scheme(c, sign).unwrap_or(sign + 3)..c.len())
}

/// The login at `k` without the start of a URL, or with one that was
/// misread: `app:...@10.0.0.5:5432/prod`, or `app:...@tcp(10.0.0.5:3306)/prod`
/// in Go. The port, or an address of numbers (`corp/dana:...@10.0.0.5`), tells
/// it from other text with a `:` and an `@`.
fn bare(c: &[char], k: usize) -> Option<Range<usize>> {
    let in_name = |c: &char| c.is_ascii_alphanumeric() || "._%+-".contains(*c);
    // `corp/`, the domain of a Windows user, but not a part of a path
    let before = c[..k].strip_suffix(&['/']).unwrap_or_default();
    let domain = before.iter().rev().take_while(|c| in_name(c)).count();
    let in_domain = domain > 0 && before.iter().rev().nth(domain) != Some(&'/');
    let inside = k > 0 && (in_name(&c[k - 1]) || c[k - 1] == '/' && !in_domain || c[k - 1] == ':');
    let name = c[k..].iter().take_while(|c| in_name(c)).count();
    if inside || name == 0 || c.get(k + name) != Some(&':') {
        return None;
    }
    let user: String = c[k..k + name].iter().collect();
    if NOT_USERS.contains(&user.to_ascii_lowercase().as_str()) {
        return None;
    }
    let rest = &c[k + name + 1..];
    let password = rest.iter().take(LONGEST).position(|&c| c == '@')?;
    let host = after_login(c, k).filter(|_| password >= 3 && !rest[..password].contains(&SOFT))?;
    if c[host..].starts_with(&['t', 'c', 'p', '(']) {
        return Some(k..host - 1);
    }
    let len = c[host..].iter().take_while(|c| in_name(c)).count();
    let port = c[(host + len + 1).min(c.len())..].iter();
    let digits = port.take_while(|c| c.is_ascii_digit()).count();
    let after = c.get(host + len + 1 + digits);
    let has_port = c.get(host + len) == Some(&':')
        && matches!(digits, 2..=5)
        && !after.is_some_and(|c| c.is_alphanumeric());
    let address: String = c[host..host + len].iter().collect();
    if address.parse::<Ipv4Addr>().is_ok() && !has_port && password >= 4 {
        return Some(k..host - 1);
    }
    (len > 0 && has_port && !in_domain).then(|| k..url_end(c, host))
}

/// Where the host starts, after `user:password@` at `from`. The user's name
/// may be missing, or have an `_` in it that was read as a space. Other
/// spaces only come next to the signs.
fn after_login(c: &[char], from: usize) -> Option<usize> {
    let rest = &c[from.min(c.len())..];
    let at = rest.iter().take(LONGEST).position(|&c| c == '@')?;
    let login: String = rest[..at].iter().filter(|&&c| c != SOFT).collect();
    let (user, password) = login.split_once(':')?;
    let (user, password) = (user.trim(), password.trim());
    // `http://localhost:3000?email=lena@example.com` has none, but people do
    // leave a `#` in a password as it is.
    let port = password.trim_start_matches(|c: char| c.is_ascii_digit());
    let port = port.len() < password.len() && port.starts_with(['?', '#']);
    let whole = !login.contains(['/', '"', '<', '>'])
        && !user.contains(['?', '#'])
        && !port
        && user.matches(' ').count() <= 1
        && !password.contains(' ');
    (whole && !password.is_empty() && !looks::stands_in(password)).then_some(from + at + 1)
}

/// Where a URL whose host starts at `from` ends. In the host, the OCR may
/// put a space on either side of a dot or colon, or read a dash as one.
fn url_end(c: &[char], from: usize) -> usize {
    let sign = |k: usize| c.get(k).is_some_and(|c| ".:".contains(*c));
    let dash = |k: usize| {
        let name = c[k + 1..].iter().take_while(|c| c.is_ascii_alphanumeric());
        let dot = k + 1 + name.count();
        c[k] == SOFT && sign(dot) && c.get(dot + 1).is_some_and(|c| c.is_ascii_alphanumeric())
    };
    let mut in_host = true;
    let mut k = from;
    while let Some(&ch) = c.get(k) {
        if ch == ' ' || ch == SOFT {
            let split = sign(k + 1)
                || dash(k)
                || (k > from && sign(k - 1))
                    && c.get(k + 1)
                        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
            if !(in_host && split) {
                break;
            }
        } else if URL_ENDS.contains(ch) {
            break;
        } else if ch == '/' || ch == '?' {
            in_host = false;
        }
        k += 1;
    }
    while k > from && matches!(c[k - 1], '.' | ':' | ' ' | SOFT) {
        k -= 1;
    }
    k
}

/// The password in the fields that start at `k`, as some files and codes have
/// them.
fn in_fields(c: &[char], k: usize) -> Option<Range<usize>> {
    if k > 0 && !number::space(c, k - 1) {
        return None;
    }
    let rest = &c[k..];
    let fields = &rest[..rest.iter().take_while(|c| **c != ' ').count()];
    // The name and the password of a Wi-Fi network may have spaces in them.
    let value = of_wifi_code(rest)
        .or_else(|| of_mail_user(fields))
        .or_else(|| of_pgpass(fields))?;
    let text: String = rest[value.clone()].iter().collect();
    (value.len() >= 4 && !looks::stands_in(&text)).then_some(k + value.start..k + value.end)
}

/// In the text of a Wi-Fi code: `WIFI:T:WPA;S:office;P:...;;`.
fn of_wifi_code(c: &[char]) -> Option<Range<usize>> {
    let start = 3 + c.windows(3).position(|w| w == [';', 'P', ':'])?;
    let wifi = c.starts_with(&['W', 'I', 'F', 'I', ':']);
    wifi.then(|| start..field_end(c, start, ';'))
}

/// In Dovecot's list of users: `dana:{PLAIN}...:1000:1000`.
fn of_mail_user(c: &[char]) -> Option<Range<usize>> {
    let user = field_end(c, 0, ':');
    let close = field_end(c, user, '}');
    let scheme = c.get(user + 2..close)?;
    let of_user = |c: &char| c.is_ascii_alphanumeric() || "._%+-@".contains(*c);
    let of_scheme = |c: &char| c.is_ascii_uppercase() || *c == '-';
    let named = scheme.len() >= 4 && scheme.iter().all(of_scheme) && c[..user].iter().all(of_user);
    let start = close + 1;
    (named && c[user + 1] == '{' && close < c.len()).then(|| start..field_end(c, start, ':'))
}

/// In a line of `.pgpass`: `db.example.com:5432:billing:dana:...`.
fn of_pgpass(c: &[char]) -> Option<Range<usize>> {
    let host = field_end(c, 0, ':');
    let port = field_end(c, host + 1, ':');
    let database = field_end(c, port + 1, ':');
    let user = field_end(c, database + 1, ':');
    let password = c.get(user + 1..)?;
    let any = |field: &[char]| field == ['*'];
    let of_host = |c: &char| c.is_alphanumeric() || matches!(*c, '.' | '-' | '_' | '/');
    let is_host = c[..host].iter().all(of_host) && c[..host].iter().any(|c| !c.is_ascii_digit());
    let digits = &c[host + 1..port];
    let is_port = matches!(digits.len(), 4..=5) && digits.iter().all(char::is_ascii_digit);
    let named = database > port + 1 && user > database + 1;
    let whole = named && !password.contains(&':');
    ((is_host || any(&c[..host])) && (is_port || any(digits)) && whole).then(|| user + 1..c.len())
}

/// Where the field ends that starts at `from`: before the next `sign`, or
/// with `c`.
fn field_end(c: &[char], from: usize, sign: char) -> usize {
    let rest = c.get(from..).unwrap_or_default();
    from + rest.iter().position(|c| *c == sign).unwrap_or(rest.len())
}

/// The connection string whose password's name starts at `k`: pairs like
/// `Server=db` with `;` between them.
fn connection(c: &[char], k: usize) -> Option<Range<usize>> {
    let word = |name: &str| {
        let end = k + name.len();
        let same = c.get(k..end)?.iter().collect::<String>();
        same.eq_ignore_ascii_case(name).then_some(end)
    };
    if k > 0 && c[k - 1].is_alphanumeric() {
        return None;
    }
    let name_end = word("password").or_else(|| word("pwd"))?;
    let equals = name_end + usize::from(number::space(c, name_end));
    if c.get(equals) != Some(&'=') {
        return None;
    }
    // The other pairs, back to an opening quote and on to a closing one.
    let quote = |c: &char| QUOTES.contains(*c);
    let start = c[..k].iter().rposition(quote).map_or(0, |q| q + 1);
    let before: String = c[start..k].iter().collect();
    let pairs = before.matches(';').count();
    let known = [
        "server=",
        "host=",
        "data source=",
        "database=",
        "user id=",
        "uid=",
    ];
    let lower = before.to_ascii_lowercase().replace(SOFT, " ");
    if pairs == 0 || !known.iter().any(|name| lower.contains(name)) {
        return None;
    }
    let first = known.iter().filter_map(|name| lower.find(name)).min()?;
    let start = start + lower[..first].chars().count();
    let mut end = equals + 1;
    for piece in c[equals + 1..].split_inclusive(|&c| c == ';') {
        let pair = end == equals + 1 || piece.contains(&'=');
        if !pair || piece.iter().any(quote) {
            end += piece.iter().take_while(|&c| pair && !quote(c)).count();
            break;
        }
        end += piece.len();
    }
    Some(start..end)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, spaced};
    use super::*;

    fn logins(words: &[&str]) -> Vec<(&'static str, String)> {
        let line = spaced(words);
        let text = Text::new(&[&line]);
        find(&text)
            .into_iter()
            .map(|m| (m.rule, text.string(m.chars)))
            .collect()
    }

    fn url_in(words: &[&str]) -> Option<String> {
        match &logins(words)[..] {
            [(URL, url)] => Some(url.clone()),
            _ => None,
        }
    }

    #[test]
    fn finds_logins_at_an_address_of_numbers() {
        for (line, login) in [
            (
                &["psexec", "corp/dana:hunter2@10.0.0.5"][..],
                "dana:hunter2",
            ),
            (&["dana:hunter2@10.0.0.5"][..], "dana:hunter2"),
        ] {
            assert_eq!(url_in(line).as_deref(), Some(login), "{line:?}");
        }
        for line in [
            &["scp", "a.txt", "dana@10.0.0.5:/home/dana"][..],
            &["sip:dana@10.0.0.5"][..],
            &["ssh", "-L", "8080:localhost:80", "dana@10.0.0.5"][..],
        ] {
            assert_eq!(url_in(line), None, "{line:?}");
        }
    }

    /// Built at run time, so no secret scanner takes it for a real one.
    fn postgres(password: &str) -> String {
        format!("postgres://app:{password}@10.0.0.5:5432/prod")
    }

    #[test]
    fn hides_urls_with_a_password() {
        let url = postgres("k2h8Qx9");
        for line in [
            format!("DATABASE_URL={url}"),
            format!("url: \"{url}\","),
            format!("retry 2/5 url={url} failed"),
            format!("psql '{url}'"),
        ] {
            let words: Vec<&str> = line.split(' ').collect();
            assert_eq!(url_in(&words), Some(url.clone()), "{line}");
        }
        for url in [
            postgres("k2h8#Qx9"),
            format!(
                "mongodb+srv://root:{}@cluster0.qysle.mongodb.net/app",
                "KJsK9"
            ),
            format!("redis://:{}@cache.example.com:6379/0", "x7Tq"),
            format!(
                "postgresql://a:{}@db.example.com/x?sslmode=require",
                "p%4012"
            ),
        ] {
            assert_eq!(url_in(&[url.as_str()]), Some(url.clone()));
        }
    }

    #[test]
    fn hides_only_the_login_in_a_web_address() {
        let url = format!("https://deploy:{}@git.example.com/org/repo.git", "a1b2c3");
        assert_eq!(
            url_in(&["origin", url.as_str(), "(fetch)"]),
            Some("deploy:a1b2c3".into())
        );
    }

    #[test]
    fn hides_urls_the_ocr_split() {
        assert_eq!(
            url_in(&[
                "url=postgres",
                ":",
                "//admin",
                ":",
                "6VdNzY@db.",
                "bluefin.",
                "example",
                ".",
                "org",
                ":",
                "5432/app",
                "failed"
            ]),
            Some("postgres : //admin : 6VdNzY@db. bluefin. example . org : 5432/app".into())
        );
        // `_` in the user's name read as a space, and the scheme cut off.
        assert_eq!(
            url_in(&["mysql://billing", "svc:IuD9Xr@db.example.com"]),
            Some("mysql://billing svc:IuD9Xr@db.example.com".into())
        );
        assert_eq!(
            url_in(&["://app:yWT3SG@db.example.net:3306/x"]),
            Some("://app:yWT3SG@db.example.net:3306/x".into())
        );
        // A dash read as a narrow space.
        let line = glued(&["mysql://a:IuD9Xr@db.river", "side.example.net/x", "ok"]);
        let text = Text::new(&[&line]);
        assert_eq!(
            text.string(find(&text)[0].chars.clone()),
            "mysql://a:IuD9Xr@db.riverside.example.net/x"
        );
    }

    #[test]
    fn hides_passwords_in_fields() {
        for (line, password) in [
            (
                "db.example.com:5432:billing:dana:Winter2026!",
                "Winter2026!",
            ),
            ("*:5432:*:dana:swordfish", "swordfish"),
            ("WIFI:T:WPA;S:office;P:Winter2026!;;", "Winter2026!"),
            ("dana:{PLAIN}swordfish:1000:1000", "swordfish"),
        ] {
            assert_eq!(logins(&[line]), vec![(PASSWORD, password.into())]);
        }
        let words = ["WIFI:S:office;T:WPA;P:copper", "lake;;"];
        assert_eq!(logins(&words), vec![(PASSWORD, "copper lake".into())]);
        for line in [
            "2001:0db8:85a3:0000:8a2e",
            "10:4000:12:4:billing",
            "a:80:b:c:/etc",
            "WIFI:T:WPA;S:<name>;P:<password>;;",
            "dana:{SHA256}",
            "\"fd00:1234:5678::/24\".parse().unwrap();",
            "fd00:1234::7:a2b4c6",
        ] {
            assert_eq!(logins(&[line]), vec![], "{line}");
        }
    }

    #[test]
    fn hides_logins_without_the_start_of_a_url() {
        // `://` misread, and Go's way of writing one.
        assert_eq!(
            url_in(&[
                "CACHE_URL=redis",
                ":77",
                "app:k2h8Qx9@192.168.3.4:6379/0",
                "ok"
            ]),
            Some("app:k2h8Qx9@192.168.3.4:6379/0".into())
        );
        assert_eq!(
            url_in(&["dsn", ":=", "\"app:k2h8Qx9@tcp(127.0.0.1:3306)/billing\""]),
            Some("app:k2h8Qx9".into())
        );
        for words in [
            &["image:", "postgres:16@sha256:4853cda1b2"][..],
            &["INVITE", "sip:lena@10.0.0.5:5060"],
            &["mailto:lena@example.com:"],
            &["10:42", "lena@example.com"],
            &["app:****@db.example.com:5432"],
            &["http://localhost:3000?email=lena@example.com"],
        ] {
            assert_eq!(logins(words), vec![], "{words:?}");
        }
    }

    #[test]
    fn urls_without_a_password_stay() {
        for words in [
            &["https://example.com/a?b=c"][..],
            &["http://localhost:3000/@vite/client"],
            &["ssh://git@github.com/org/repo.git"],
            &["postgres://app@db.example.com/prod"],
            &["postgres://app:****@db.example.com/prod"],
            &["postgres://app:${DB_PASSWORD}@db/prod"],
            &["postgres://USER:<password>@HOST/db"],
            &["see", "https://example.com:", "mail", "lena@example.com"],
        ] {
            assert_eq!(logins(words), vec![], "{words:?}");
        }
    }

    #[test]
    fn hides_connection_strings_whole() {
        let found = logins(&[
            "\"Default\":",
            "\"Server=db.example.com;",
            "Database=Crm;User",
            "Id=sa;",
            "Password=k2h8Qx9;Encrypt=true;\",",
        ]);
        let whole =
            "Server=db.example.com; Database=Crm;User Id=sa; Password=k2h8Qx9;Encrypt=true;";
        assert_eq!(found, vec![(CONNECTION, whole.to_string())]);
        // A pair on its own is for the rule that goes by names.
        assert_eq!(logins(&["Password=k2h8Qx9;"]), vec![]);
        assert_eq!(logins(&["a;", "b;", "password=x"]), vec![]);
    }
}
