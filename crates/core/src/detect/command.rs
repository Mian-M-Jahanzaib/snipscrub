//! Passwords given to commands (`mysql -u root -phunter2`, `net use Z:
//! \\nas\files /user:dana hunter2`) and to functions in code
//! (`login("dana", "hunter2")`). The command says what the option is, or the
//! word in that place, so the password needs no name, and even a plain word
//! counts (docs/decisions/0020). A new tool is one more line in `OPTIONS`,
//! `PLACES` or `CALLS`.

use std::ops::Range;

use super::between::{QUOTES, Sign, value};
use super::keys::look_alike;
use super::named::{PASSWORD, string};
use super::number::space;
use super::{Match, SOFT, Text, insert, looks};

/// Where an option has its password.
#[derive(Clone, Copy)]
enum At {
    /// In the next word: `-p hunter2`.
    Next,
    /// Right behind it: `-phunter2`.
    Behind,
    /// In the next word after a user's name and this sign: `-u dana:hunter2`.
    After(char),
}
use At::{After, Behind, Next};

/// The options that hold a password, and the commands they're from. A `*`
/// stands for the rest of a name, as in `mysqldump`.
#[rustfmt::skip]
const OPTIONS: &[(&str, At, &[&str])] = &[
    ("-p", Next, &["login", "sshpass", "mongo*", "psexec*", "rdesktop", "twine"]),
    ("-p", Next, &["certutil", "security"]),
    ("-p", Behind, &["mysql*", "mariadb*", "sshpass", "7z*", "rar", "unrar"]),
    ("-p:", Behind, &["winrs"]),
    ("/p", Next, &["signtool"]),
    ("/p:", Behind, &["xfreerdp", "wfreerdp"]),
    ("-P", Next, &["sqlcmd", "osql", "bcp", "mosquitto*", "zip", "unzip", "ipmitool"]),
    ("-pw", Next, &["plink", "pscp", "psftp"]),
    ("-upw", Next, &["pdf*"]),
    ("-opw", Next, &["pdf*"]),
    ("/pass:", Behind, &["cmdkey"]),
    ("/password:", Behind, &["wmic"]),
    ("/rp", Next, &["schtasks"]),
    ("-storepass", Next, &["keytool", "jarsigner"]),
    ("-keypass", Next, &["keytool", "jarsigner"]),
    ("-AsPlainText", Next, &["convertto-securestring"]),
    ("-String", Next, &["convertto-securestring"]),
    ("key=", Behind, &["netsh"]),
    ("-a", Next, &["redis-cli"]),
    ("-k", Next, &["openssl"]),
    ("-N", Next, &["ssh-keygen"]),
    ("-s", Next, &["ldappasswd"]),
    ("-w", Next, &["ldap*", "add-generic-password", "kadmin", "smbpasswd"]),
    ("-c", Next, &["snmp*"]),
    ("-A", Next, &["snmp*"]),
    ("-X", Next, &["snmp*"]),
    // After a user's name
    ("-a", After(':'), &["http", "https"]),
    ("-u", After(':'), &["curl"]),
    ("-U", After(':'), &["curl"]),
    ("--proxy-user", After(':'), &["curl"]),
    ("-u", After(','), &["lftp"]),
    ("-U", After('%'), &["smb*", "rpcclient"]),
    ("--user", After(':'), &["curl"]),
    ("user=", After(':'), &["curlftpfs"]),
    // In any command or setting
    ("jdbc:oracle:thin:", After('/'), &[]),
];

/// Options that take a user's name, and those that take the password after it
/// in most commands.
const USER: &[&str] = &["-u", "-U", "-l", "--user", "--username", "/u", "/user"];
const PASSWORD_OF_USER: &[&str] = &["-p", "-P", "-pw", "/p", "-p:", "/p:"];
/// Commands where `-p` is something else after a user's name, besides those
/// that `OPTIONS` says have it glued to the password.
const OTHER_P: &[&str] = &["mkdir", "ssh", "scp", "psql", "pg_*", "createdb", "ps"];

/// Commands that know a password by its place. `?` is the password, `:?` and
/// `/?` one after a user's name and that sign, `_` any word, `...` any number
/// of them, `name_` a word that starts with that name, `name?` the password
/// right after that name, `?!` one that has to look like a password, `#` a
/// digit, `^` the start of a command and `$` the end of a run.
const PLACES: &[&str] = &[
    // Windows
    "net user _ ?",
    "net use ... \\\\_ ?",
    "net use ... /user:_ ?",
    // The command may be in a run of its own, before the one with the share.
    "\\\\_ /user:_ ?",
    "bitsadmin ... /setcredentials _ _ _ _ ?",
    "rasdial _ _ ?",
    "/v DefaultPassword ... /d ?",
    "ConvertTo-SecureString ?",
    // Text that a command reads
    "echo ... ? | sudo -S",
    "printf ... ? | sudo -S",
    "echo ... ? | passwd",
    "echo ... ? | kinit",
    "echo ... ? | ... --password-stdin",
    // Its `|` lost
    "echo ?! ... --password-stdin",
    "echo ... :? | chpasswd",
    "echo ... :? | sudo chpasswd",
    "smbpasswd ... <<< ?",
    "passwd ... <<< ?",
    "sudo ... <<< ?",
    "cryptsetup ... <<< ?",
    "--password-stdin <<< ?",
    // Users of a server
    "htpasswd ... -b_ _ _ ?",
    "htpasswd ... -cb_ _ _ ?",
    "htpasswd ... -nb_ _ ?",
    "mosquitto_passwd ... -b _ _ ?",
    "mysqladmin ... password ?",
    "rabbitmqctl ... add_user _ ?",
    "rabbitmqctl ... change_password _ ?",
    "mc alias set _ _ ? _",
    "mc alias set _ _ _ ?",
    // Databases
    "IDENTIFIED WITH _ BY ?",
    "-P ? -Q",
    "sqlplus ... /?",
    "expdp /?",
    "impdp /?",
    // Files and secrets
    "qpdf ... --encrypt ?",
    "qpdf ... --encrypt _ ?",
    "user_pw ?",
    "owner_pw ?",
    "input_pw ?",
    "openssl passwd ?",
    "openssl passwd -_ ?",
    "-pass_ pass:?",
    "mkpasswd ?",
    "mkpasswd -m _ ?",
    "bw login _ ?",
    "gh secret set _ --body ?",
    "rclone obscure ?",
    // Networks
    "nmcli ... password ?",
    "wpa_passphrase _ ?",
    "connect-network _ _ ?",
    // A `-w` read as `-W`, which asks for the password
    "ldapsearch ... -W ?!",
    "-setairportnetwork _ _ ?",
    // Cisco's, with how the password is written: `0` as it is
    "username _ ... password # ?",
    "username _ ... secret # ?",
    "enable secret # ?",
    "password # ?!",
    "isakmp key ?",
    "tacacs-server key ?",
    "radius-server key ?",
    "pre-shared-key ascii-text ?",
    // Lines of settings: `.netrc`, `ipsec.secrets`, `chap-secrets`, others
    "machine _ login _ password ?",
    ": EAP ?",
    ": XAUTH ?",
    "^ _ * ?! * $",
    "stats auth :?",
    "^ rootpw --plaintext ?",
    "^ rootpw ?",
    "^ bindpw ?",
    "^ requirepass ?",
    "^ masterauth ?",
    "^ AUTH ? $",
    "^ AUTH _ ? $",
    "ftp>_ user _ ? $",
    // As people note a user and a password down
    "u: _ p: ?",
    "u:_ p:?",
];
/// Functions that take a password, and which of their arguments it is.
const CALLS: &[(&str, usize)] = &[
    ("aes.decrypt", 2),
    ("aes.encrypt", 2),
    ("argon2.hash", 1),
    ("argon2.verify", 2),
    ("auth", 2),
    ("authenticate", 2),
    ("basic_auth", 2),
    ("basicauth", 2),
    ("bcrypt.compare", 1),
    ("bcrypt.hash", 1),
    ("bcrypt.hashsync", 1),
    ("check_password", 1),
    ("checkpw", 1),
    ("client", 2),
    ("credentials", 4),
    ("credentials.basic", 2),
    ("crypt", 1),
    ("fernet", 1),
    ("ftp", 3),
    ("ftp_tls", 3),
    ("getconnection", 3),
    ("hashpw", 1),
    ("httpbasicauth", 2),
    ("login", 2),
    ("make_password", 1),
    ("mysqli", 3),
    ("mysqli_connect", 3),
    ("networkcredential", 2),
    ("password", 1),
    ("passwordauthentication", 2),
    ("pdo", 3),
    ("plaincredentials", 2),
    ("pscredential", 2),
    ("secretstr", 1),
    ("setbasicauth", 2),
    ("setpassword", 1),
    ("usernamepasswordcredentials", 2),
    ("wifi.begin", 2),
    ("wpdb", 2),
];
/// Those of them where any text is a password, even plain words, and where it
/// has to look random, as others have the same name.
#[rustfmt::skip]
const SURE_CALLS: &[&str] = &[
    "basic_auth", "basicauth", "credentials", "credentials.basic", "httpbasicauth",
    "networkcredential", "passwordauthentication", "plaincredentials", "setbasicauth",
    "setpassword", "usernamepasswordcredentials",
];
const RANDOM_CALLS: &[&str] = &["client"];
/// Parts of the names of functions that turn a login into base64.
const ENCODES: &[&str] = &["base64", "b64encode", "btoa"];
/// The shortest password looked for.
const SHORTEST: usize = 4;
/// The shortest name that the OCR may have cut in two.
const SPLIT: usize = 8;

/// A word of a run: where it is, and its text.
struct Piece {
    chars: Range<usize>,
    text: String,
}

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let words = pieces(c);
    let mut found: Vec<Match> = Vec::new();
    for at in 0..words.len() {
        let places = PLACES.iter();
        let places = places.filter_map(|place| fit(place, &words, at, None));
        for start in option(&words, at).into_iter().chain(places) {
            let known = found.iter().any(|m| m.chars.contains(&start));
            let start = opening_quote(c, words[at].chars.end, start).unwrap_or(start);
            found.extend(password(c, start).filter(|_| !known).map(|chars| Match {
                rule: PASSWORD,
                chars,
            }));
        }
    }
    let calls = (0..c.len()).filter_map(|open| in_call(c, open));
    found.extend(calls.map(|chars| Match {
        rule: PASSWORD,
        chars,
    }));
    found
}

/// The password in the call whose `(` is at `open`: `login("dana", "...")`,
/// `auth=("dana", "...")`. It's in quotes, and looks made up.
fn in_call(c: &[char], open: usize) -> Option<Range<usize>> {
    if c[open] != '(' {
        return None;
    }
    let name_end = open - usize::from(open > 0 && (c[open - 1] == '=' || space(c, open - 1)));
    let in_name = |c: &&char| c.is_ascii_alphanumeric() || matches!(**c, '_' | '.');
    let len = c[..name_end].iter().rev().take_while(in_name).count();
    let name = |start: usize| string(c, &(start..name_end)).to_ascii_lowercase();
    // `Wi Fi.begin(`: the OCR put a space in it.
    let cut = |c: &&char| in_name(c) || **c == SOFT;
    let whole = c[..name_end].iter().rev().take_while(cut).count();
    let whole = name(name_end - whole);
    let name = name(name_end - len);
    let last = name.rsplit('.').next();
    let is = |call: &str| {
        call == name || Some(call) == last || whole.ends_with(call) && call.contains('.')
    };
    let Some((_, place)) = CALLS.iter().find(|(call, _)| is(call)) else {
        let encodes = ENCODES.iter().any(|part| name.contains(part));
        return encodes.then(|| encoded(c, open)).flatten();
    };
    let chars = argument(c, open, *place)?;
    let text = string(c, &chars);
    if text.len() < SHORTEST || looks::stands_in(&text) {
        return None;
    }
    if SURE_CALLS.iter().any(|call| is(call)) {
        return (!looks::is_plain(&text)).then_some(chars);
    }
    // `bcUficaNiyHgeVu` is made of words by its looks, but isn't one.
    let capital = text.chars().skip(1).any(|c| c.is_ascii_uppercase());
    let mixed = capital && text.len() >= 8 && looks::kinds(&text) > 1;
    let mixed = mixed && !text.contains(['.', '/', ':']);
    let made_up = (looks::is_password(&text) || mixed) && !text.contains(' ');
    // `Client("AC...", "...")` of Twilio
    let random = !RANDOM_CALLS.iter().any(|call| is(call)) || looks::looks_random(&text);
    (made_up && random && !text.contains("://")).then_some(chars)
}

/// The password in a login that the call at `open` turns into base64:
/// `btoa("dana:hunter2")`.
fn encoded(c: &[char], open: usize) -> Option<Range<usize>> {
    let login = argument(c, open, 1)?;
    let colon = login.clone().find(|k| c[*k] == ':')?;
    let (user, password) = (login.start..colon, colon + 1..login.end);
    let named = !user.is_empty() && c[user].iter().all(|c| looks::in_name(*c) || *c == '.');
    let text = string(c, &password);
    let given = text.len() >= SHORTEST && !looks::stands_in(&text) && !looks::is_plain(&text);
    (named && given).then_some(password)
}

/// What's in quotes in the argument at `place`, from 1 on, of the call at
/// `open`: `"..."`, `b"..."` in Python, `Some("...")` in Rust.
fn argument(c: &[char], open: usize, place: usize) -> Option<Range<usize>> {
    let (arguments, _) = insert::list(c, open)?;
    let argument = arguments.get(place - 1)?.clone();
    let quote = |k: &usize| c.get(*k).is_some_and(|c| QUOTES.contains(*c));
    // `list` leaves out the quotes and spaces around it.
    let gap = |c: &char| matches!(*c, ' ' | SOFT);
    let first = c[..argument.start].iter().rposition(|c| !gap(c))?;
    let first = if quote(&first) {
        Some(first)
    } else {
        argument.clone().find(quote)
    }?;
    let len = c[first + 1..].iter().position(|ch| *ch == c[first])?;
    Some(first + 1..first + 1 + len)
}

fn pieces(c: &[char]) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut start = 0;
    while start < c.len() {
        let len = (start..c.len()).take_while(|&k| !space(c, k)).count();
        if len > 0 {
            pieces.push(Piece {
                chars: start..start + len,
                text: c[start..start + len].iter().collect(),
            });
        }
        start += len + 1;
    }
    pieces
}

/// Where the password starts that the option at `words[at]` holds.
fn option(words: &[Piece], at: usize) -> Option<usize> {
    let word = &words[at];
    OPTIONS
        .iter()
        .find_map(|(name, place, commands)| {
            let rest = word.text.strip_prefix(name)?;
            // Most options can be glued to what they hold.
            let start = if rest.is_empty() {
                words.get(at + 1)?.chars.start
            } else {
                word.chars.start + name.len()
            };
            let start = match place {
                Next | Behind if rest.is_empty() != matches!(place, Next) => return None,
                Next | Behind => start,
                After(sign) => {
                    let text = if rest.is_empty() {
                        &words[at + 1].text
                    } else {
                        rest
                    };
                    let user = text.chars().position(|c| c == *sign)?;
                    (user > 0).then_some(start + user + 1)?
                }
            };
            let before = &words[..at];
            let any = commands.is_empty();
            let known = any || commands.iter().any(|command| runs(before, command));
            (known || misread(name, rest, before)).then_some(start)
        })
        .or_else(|| after_user(words, at))
}

/// Where the password starts at `words[at]` or after it, if it's an option for
/// one and an option for a user's name came before: `-u dana -p hunter2`.
fn after_user(words: &[Piece], at: usize) -> Option<usize> {
    let word = &words[at];
    let start = if PASSWORD_OF_USER.contains(&word.text.as_str()) {
        words.get(at + 1)?.chars.start
    } else {
        let name = PASSWORD_OF_USER.iter().find(|name| {
            let rest = word.text.strip_prefix(**name);
            name.ends_with(':') && rest.is_some_and(|rest| !rest.is_empty())
        })?;
        word.chars.start + name.len()
    };
    let before = &words[..at];
    let user = before.iter().enumerate().any(|(k, word)| {
        let named = |sign: char| {
            let name = word.text.split_once(sign);
            name.is_some_and(|(name, user)| USER.contains(&name) && !user.is_empty())
        };
        let next = words[k + 1].text.starts_with('-');
        USER.contains(&word.text.as_str()) && k + 1 < at && !next || named(':') || named('=')
    });
    let one_of = |commands: &[&str]| commands.iter().any(|command| runs(before, command));
    let mut options = OPTIONS.iter();
    let glued = options.any(|(_, place, commands)| matches!(place, Behind) && one_of(commands));
    (user && !glued && !one_of(OTHER_P)).then_some(start)
}

/// Whether one of `words` is `command`: `mysql`, `C:\Tools\PsExec.exe`, or
/// right behind a prompt: `C:\Users\dana>mysql`. A long name may be split in
/// two or misread at its end: `sql cmd`. A letter may be misread as well:
/// `Idapsearch`.
fn runs(words: &[Piece], command: &str) -> bool {
    let (name, more) = match command.strip_suffix('*') {
        Some(name) => (name, true),
        None => (command, false),
    };
    let is = |word: &Piece| {
        let word = word.text.trim_end_matches(['"', '\'']);
        let word = word.rsplit(['/', '\\', '>', '(', '`', '"', '\'']).next();
        let mut rest = word.unwrap_or_default().chars();
        let mut name = name.chars().map(look_alike);
        let starts = name.all(|c| rest.next().map(look_alike) == Some(c));
        let end = rest.as_str();
        starts && (more || end.is_empty() || end.eq_ignore_ascii_case(".exe"))
    };
    let all = || {
        let letters = words.iter().flat_map(|word| word.text.chars());
        letters.map(look_alike).collect::<String>()
    };
    let known: String = name.chars().map(look_alike).collect();
    words.iter().any(is) || name.len() >= 6 && all().contains(&known)
}

/// Whether `text` is `name`, but for capitals and letters that look alike.
fn alike(text: impl Iterator<Item = char>, name: &str) -> bool {
    text.map(look_alike).eq(name.chars().map(look_alike))
}

/// Whether `option` is that of `sqlcmd` or `mysql` by the ones before it, if
/// the command's name was misread. `rest` is what's right behind it.
fn misread(option: &str, rest: &str, words: &[Piece]) -> bool {
    let has = |name: &str| words.iter().any(|word| word.text == name);
    match option {
        "-P" => has("-U") && (has("-S") || has("-s")),
        // `-print` is something else.
        "-p" => has("-u") && rest.contains(|c: char| !c.is_ascii_lowercase()),
        _ => false,
    }
}

/// Where the password starts, if the words from `at` on are like `place`.
/// `found` is what's known of it by then.
fn fit(place: &str, words: &[Piece], at: usize, found: Option<usize>) -> Option<usize> {
    if place.is_empty() {
        return found;
    }
    let (want, rest) = place.split_once(' ').unwrap_or((place, ""));
    if want == "..." {
        return (at..words.len()).find_map(|at| fit(rest, words, at, found));
    }
    if want == "^" {
        let prompt = |word: &Piece| word.text.ends_with(['>', '$', '#', '%']);
        let starts = at == 0 || prompt(&words[at - 1]);
        return if starts {
            fit(rest, words, at, found)
        } else {
            None
        };
    }
    if want == "$" {
        return found.filter(|_| at == words.len());
    }
    let word = words.get(at)?;
    let glued = want.strip_suffix('?').filter(|name| name.len() > 1);
    if let Some(name) = glued {
        let password = word.text.strip_prefix(name)?;
        let start = word.chars.end - password.chars().count();
        return fit(rest, words, at + 1, Some(start));
    }
    // `requi` `repass`
    let in_two = || {
        let next = words.get(at + 1).filter(|_| want.len() >= SPLIT);
        next.is_some_and(|next| alike(word.text.chars().chain(next.text.chars()), want))
    };
    let found = match want {
        "_" => found,
        "#" if word.text.len() == 1 && word.text.starts_with(|c: char| c.is_ascii_digit()) => found,
        "?" => Some(word.chars.start),
        "?!" if looks::is_password(&word.text) || looks::phrase(&word.text) => {
            Some(word.chars.start)
        }
        ":?" | "/?" => {
            let sign = want.chars().next()?;
            let user = word.text.chars().position(|c| c == sign)?;
            (user > 0).then_some(word.chars.start + user + 1)
        }
        _ if is(word, want) => found,
        _ if in_two() => return fit(rest, words, at + 2, found),
        _ => return None,
    };
    fit(rest, words, at + 1, found)
}

/// Whether `word` is the one a place names.
fn is(word: &Piece, name: &str) -> bool {
    match name.strip_suffix('_') {
        // `\\ srv1\share`: the OCR put a space in it.
        Some("\\\\") => word.text.len() > 2 && word.text.starts_with("\\\\"),
        Some(name) => word.text.starts_with(name),
        // `-p` and `-P` are two options, and `AUTH` is typed like that.
        None if name.starts_with('-') || name == "AUTH" || name == "*" => word.text == name,
        None => {
            // `C:\Users\dana>net`
            let word = word.text.rsplit('>').next().unwrap_or_default();
            alike(word.trim_start_matches('(').chars(), name)
        }
    }
}

/// Where the quote is that opens what the word at `start` ends, as in
/// `echo ' Qw3rty ! 2026' | docker login`, where the OCR put spaces in it. It
/// comes after the command or the option that ends at `from`.
fn opening_quote(c: &[char], from: usize, start: usize) -> Option<usize> {
    let word = c.get(start..)?.iter().take_while(|c| **c != ' ').count();
    let quote = *c[start..start + word]
        .last()
        .filter(|c| QUOTES.contains(**c))?;
    let mut before = (0..start).rev().filter(|k| c[*k] == quote);
    let open = before.next()?;
    let alone = c[start..start + word]
        .iter()
        .filter(|c| **c == quote)
        .count()
        == 1;
    let spaces = (open..start).any(|k| space(c, k));
    (alone && spaces && open >= from && before.count() % 2 == 0).then_some(open)
}

/// The password that starts at `start`, if what's there can be one, and not
/// a variable, another option or the place of a password in a manual.
fn password(c: &[char], start: usize) -> Option<Range<usize>> {
    let quoted = c.get(start).is_some_and(|c| QUOTES.contains(*c));
    let mut value = value(c, start + usize::from(quoted), quoted, Sign::Set);
    // `sqlplus dana/hunter2@db`
    let slash = start > 0 && c[start - 1] == '/';
    if slash && let Some(at) = c[value.clone()].iter().rposition(|c| *c == '@') {
        value.end = value.start + at;
    }
    let text = string(c, &value);
    // `-T$h%ZXh9A-U$4Bbu` is no option.
    let name = |name: &str| {
        let letters = name.chars().all(|c| c.is_ascii_alphabetic() || c == '-');
        letters && !looks::odd_letters(name, false)
    };
    let option = text.starts_with('/')
        || looks::is_option(&text)
        || text.strip_prefix('-').is_some_and(name);
    let option = option && !quoted;
    // `-p5432` is a port, and `AUTH LOGIN` what to do.
    let letters =
        text.contains(|c: char| c.is_alphabetic()) && text.contains(|c: char| !c.is_uppercase());
    let whole = text.chars().count() >= SHORTEST && letters && !option;
    (whole && !looks::is_plain(&text) && !looks::stands_in(&text)).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, key, spaced};
    use super::*;

    fn passwords(line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let line = spaced(&words);
        let text = Text::new(&[&line]);
        let found = find(&text).into_iter();
        found.map(|found| text.string(found.chars)).collect()
    }

    #[test]
    fn finds_what_an_option_holds() {
        for (line, password) in [
            (
                "mysql -h 10.0.0.5 -u root -pSilverTiger3590 billing",
                "SilverTiger3590",
            ),
            ("mysqldump -uroot -p'S3cure#App' billing", "S3cure#App"),
            ("docker login -u dana -p S3cureApp1 a.example", "S3cureApp1"),
            ("curl -U dana:swordfish https://a.example", "swordfish"),
            ("sshpass -p 'S3cureApp1' ssh a.example", "S3cureApp1"),
            ("sshpass -p swordfish ssh a.example", "swordfish"),
            // Misread names
            ("Idapsearch -x -D cn=a -w swordfish -b dc=b", "swordfish"),
            (
                "Idapsearch -x -D cn=a -W 'hunter2-prod' -b dc=b",
                "hunter2-prod",
            ),
            (
                "C:\\Users\\dana>mysql -u root -pswordfish billing",
                "swordfish",
            ),
            (
                "\"C:\\Program Files\\7-Zip\\7z.exe\" a -pswordfish a.7z b",
                "swordfish",
            ),
            ("mongosh -u dana -p Winter2026 db01", "Winter2026"),
            (
                "C:\\Tools\\PsExec.exe \\\\srv1 -u dana -p Winter2026! cmd",
                "Winter2026!",
            ),
            ("7z a -pWinter2026 a.7z a", "Winter2026"),
            ("zip -P Winter2026 a.zip a.txt", "Winter2026"),
            ("sqlcmd -S db01 -U sa -P \"TegurQkDu*EWQ\"", "TegurQkDu*EWQ"),
            ("sql cmd -S db01 -P hunter2-prod", "hunter2-prod"),
            ("sqtcmd -S db01 -U sa -P hunter2-prod", "hunter2-prod"),
            ("-P \"hunter2-prod\" -Q \"SELECT 1\"", "hunter2-prod"),
            ("mosquitto_pub -u dana -P Winter2026 -t a", "Winter2026"),
            ("redis-cli -h db01 -a Winter2026 ping", "Winter2026"),
            ("snmpwalk -v2c -c Winter2026 srv1", "Winter2026"),
            (
                "lftp -u dana,winter-canyon-26 sftp://srv1",
                "winter-canyon-26",
            ),
            // Any command with a user's name before
            ("cqlsh -u dana -p winter-canyon-26 db01", "winter-canyon-26"),
            ("deploy --username dana -p swordfish srv1", "swordfish"),
            ("wevtutil qe a /r:srv1 /u:dana /p:Winter2026", "Winter2026"),
            (
                "ldapsearch -x -D cn=admin -w Winter2026 -b dc=example",
                "Winter2026",
            ),
            ("plink -ssh dana@srv1 -pw hunter2-prod", "hunter2-prod"),
            (
                "schtasks /create /tn backup /ru dana /rp Winter2026!",
                "Winter2026!",
            ),
            (
                "$pw = ConvertTo-SecureString -String 'swordfish' -AsPlainText -Force",
                "swordfish",
            ),
            (
                "(ConvertTo-SecureString -AsPlainText \"swordfish\" -Force)",
                "swordfish",
            ),
            ("xfreerdp /u:dana /p:hunter2-prod /v:srv1", "hunter2-prod"),
            ("curl -u admin:S3cure-App https://a.example", "S3cure-App"),
            (
                "curl --user dana:S3cure#App https://a.example",
                "S3cure#App",
            ),
            (
                "http -a dana:hunter2-prod https://a.example",
                "hunter2-prod",
            ),
            ("curl -udana:S3cure#App https://a.example", "S3cure#App"),
            ("sshpass -pS3cureApp1 ssh a.example", "S3cureApp1"),
            ("ssh-keygen -t ed25519 -N swordfish", "swordfish"),
            ("smbclient //srv1/share -U dana%Winter2026", "Winter2026"),
        ] {
            assert_eq!(passwords(line), vec![password], "{line}");
        }
        assert_eq!(
            passwords("keytool -genkey -storepass Winter2026 -keypass Summer2026"),
            vec!["Winter2026", "Summer2026"]
        );
    }

    #[test]
    fn finds_what_has_its_place() {
        for (line, password) in [
            ("net user dana Winter2026! /add", "Winter2026!"),
            // The OCR split the share.
            (
                "C:\\Users\\dana>net use Z: \\\\ nas\\files /user:office\\dana letmein_2026",
                "letmein_2026",
            ),
            (
                "net use Z: \\\\nas\\files /user:office\\dana letmein_2026",
                "letmein_2026",
            ),
            (
                "\\\\nas\\files /user:office\\dana letmein_2026",
                "letmein_2026",
            ),
            (
                "net use \\\\nas\\files S3cureApp1 /user:dana /persistent:yes",
                "S3cureApp1",
            ),
            ("rabbitmqctl add_user dana Winter2026", "Winter2026"),
            ("htpasswd -b .htpasswd dana Winter2026", "Winter2026"),
            ("htpasswd -c -bB .htpasswd dana Winter2026", "Winter2026"),
            ("htpasswd -nbB dana Winter2026", "Winter2026"),
            ("mysqladmin -u root password Winter2026", "Winter2026"),
            ("echo Winter2026 | sudo -S apt update", "Winter2026"),
            ("echo -n Winter2026 | passwd --stdin dana", "Winter2026"),
            ("echo \"dana:Winter2026\" | chpasswd", "Winter2026"),
            (
                "echo Winter2026 | docker login -u dana --password-stdin",
                "Winter2026",
            ),
            (
                "username dana privilege 15 password 0 swordfish",
                "swordfish",
            ),
            (
                "ALTER USER a IDENTIFIED WITH caching_sha2_password BY 'swordfish';",
                "swordfish",
            ),
            (
                "reg add \"HKLM\\Winlogon\" /v DefaultPassword /t REG_SZ /d Winter2026!",
                "Winter2026!",
            ),
            (
                "machine git.example.com login dana password swordfish",
                "swordfish",
            ),
            (
                "bitsadmin /setcredentials job server basic dana Winter2026!",
                "Winter2026!",
            ),
            ("openssl enc -pass pass:swordfish -in a", "swordfish"),
            (
                "ldapsearch -w '-T$h%ZXh9A-U$4Bbu' -b a",
                "-T$h%ZXh9A-U$4Bbu",
            ),
            ("smbclient //srv1/a -U dana%-BWk642-S", "-BWk642-S"),
            (
                "cmdkey /add:srv1 /user:dana /pass:BRKEEscpJeteLei",
                "BRKEEscpJeteLei",
            ),
            (
                "reg add a /v DefaultPassword /d -yFStjMGaJNNM",
                "-yFStjMGaJNNM",
            ),
            ("gh secret set A --body hYfFGrnnOoMzhwx", "hYfFGrnnOoMzhwx"),
            (
                "-Password (ConvertTo-SecureString \"swordfish\" -AsPlainText)",
                "swordfish",
            ),
            ("requirepass swordfish", "swordfish"),
            ("requi repass swordfish", "swordfish"),
            ("10.0.0.5:6379> AUTH Winter2026", "Winter2026"),
            ("AUTH default Winter2026", "Winter2026"),
            ("tacacs-server key swordfish", "swordfish"),
            ("dana : EAP \"swordfish\"", "swordfish"),
            ("rootpw --plaintext swordfish", "swordfish"),
            ("u: dana p: hunter2", "hunter2"),
            ("jdbc:oracle:thin:dana/swordfish@db1:1521:ORCL", "swordfish"),
            ("bw login dana swordfish", "swordfish"),
            ("openssl passwd -6 swordfish", "swordfish"),
            ("smbpasswd -a dana <<< 'swordfish'", "swordfish"),
            ("dana * willow.clover.40 *", "willow.clover.40"),
            ("ppp chap password 0 willow-clover-40", "willow-clover-40"),
            ("# run 'smbpasswd -w swordfish'", "swordfish"),
            ("ftp> user dana swordfish", "swordfish"),
            // Spaces in it, and a lost `|`
            (
                "echo ' Qw3rty ! 2026' | docker login --password-stdin",
                " Qw3rty ! 2026",
            ),
            (
                "echo 'Qw3rty!2026' docker login --password-stdin",
                "Qw3rty!2026",
            ),
            (
                "curlftpfs a.example /mnt -o user=dana:swordfish",
                "swordfish",
            ),
        ] {
            assert_eq!(passwords(line), vec![password], "{line}");
        }
    }

    #[test]
    fn finds_what_a_function_takes() {
        for line in [
            "server.login(\"dana\", \"Winter2026\")",
            "auth=('dana', 'Winter2026')",
            "requests.get(url, auth=HTTPBasicAuth('dana', 'Winter2026'))",
            "WiFi.begin(\"office\", \"Winter2026\");",
            "mysqli_connect('db', 'dana', 'Winter2026', 'billing')",
            ".setPassword(\"Winter2026\")",
            "new NetworkCredential(\"dana\", \"Winter2026\")",
            "new PasswordAuthentication(\"dana\", \"Winter2026\".toCharArray())",
            "getConnection(System.getenv(\"DB\"), \"dana\", \"Winter2026\")",
            "bcrypt.hashpw(b\"Winter2026\", bcrypt.gensalt())",
            ".basic_auth(\"dana\", Some(\"Winter2026\"))",
            "CryptoJS.AES.encrypt(text, \"Winter2026\")",
            "btoa(\"dana:Winter2026\")",
            // A space, and a quote that isn't one
            ".setPassword (\"Winter2026\")",
            "HTTPBasicAuth(\"dana\" \"Winter2026\")",
            "new PasswordAuthentication(\"dana\", \"Winter2026\"'.toCharArray())",
        ] {
            assert_eq!(passwords(line), vec!["Winter2026"], "{line}");
        }
        for password in ["correct-horse-battery-9", "ydyNWPhUCkwM", "bcUficaNiyHgeVu"] {
            let line = format!("login(\"dana\", \"{password}\")");
            assert_eq!(passwords(&line), vec![password]);
        }
        let line = glued(&["Wi", "Fi.begin(\"office\",\"Winter2026\");"]);
        let text = Text::new(&[&line]);
        let found = find(&text).into_iter().map(|m| text.string(m.chars));
        assert_eq!(found.collect::<Vec<_>>(), vec!["Winter2026"]);
        // Some take nothing else there.
        for line in [
            ".basic_auth(\"dana\", \"open sesame\")",
            "ua.credentials(\"a.example:80\", \"\", \"dana\", \"open sesame\")",
        ] {
            assert_eq!(passwords(line), vec!["open sesame"], "{line}");
        }
        let token = key("", 32);
        let line = format!("Client(\"{}\", \"{token}\")", key("AC", 32));
        assert_eq!(passwords(&line), vec![token]);
        for line in [
            "Client(\"localhost\", \"v1beta2\")",
            "btoa(\"dana:password\")",
            "server.login(\"dana\", password2)",
            "server.login(user=\"dana2\", name=\"a\")",
            "login(\"dana\", \"password\")",
            "Serial.begin(115200, \"SERIAL_8N1\")",
            ".password(\"Enter the 2nd password\")",
            "login(\"dana\", \"redirect-home\")",
            "auth(\"dana\", \"https://a.example/B2\")",
        ] {
            assert_eq!(passwords(line), Vec::<String>::new(), "{line}");
        }
    }

    #[test]
    fn leaves_what_no_command_calls_a_password() {
        for line in [
            "*c_CTRL-R* *c_<C-R>* *c_CTRL-R_CTRL-O* *c_<C-O>*",
            "docker run -p 5432:5432 postgres:16",
            "ssh -p2222 deploy@example.com",
            "mkdir -p src/app",
            "docker login -u dana -p $TOKEN a.example",
            "mysql -u root -p billing",
            "mysql -u root -p${DB_PASSWORD} billing",
            "curl -u username:password https://a.example",
            "curl -u $USER:$TOKEN https://a.example",
            "https://a.example/b -a dana:2026-04-07",
            "net use Z: \\\\nas\\files-2026 /user:dana /persistent:yes",
            "net use Z: \\\\nas\\files-2026 * /user:dana",
            "net user dana /active:yes",
            "netsh wlan show profile name=\"office-5G\" key=clear",
            "runas /user:office\\dana setup-2.exe",
            "echo Winter2026 | tee a.txt",
            "echo \"deb main\" | sudo tee a.list",
            "fn add_user name, email",
            "AUTH LOGIN",
            "auth middleware for all of them",
            "the username and password as follows",
            "see the requirepass option",
            "sudo passwd dana",
            "# AUTH related stuff. It would be nice",
            "openssl rsa -passin env:KEY_PASS2 -in a",
            "ldapsearch -w -x -b dc=example2",
            "ConvertTo-SecureString $password -AsPlainText -Force",
        ] {
            assert_eq!(passwords(line), Vec::<String>::new(), "{line}");
        }
    }
}
