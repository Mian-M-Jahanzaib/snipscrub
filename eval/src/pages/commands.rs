//! More commands for the terminal: ones that print a secret in a notation of
//! their own, and ones that take a password as they're typed.

use super::code::{Prompt, Shell, highlight, yaml};
use super::*;
use crate::fake::base64;

type Lines = Vec<Vec<Tok>>;

fn text(line: impl Into<String>) -> Vec<Tok> {
    vec![t("", line)]
}

/// The password of a Wi-Fi network this PC knows.
pub(super) fn wifi_key(f: &mut Fake, p: &Prompt) -> Lines {
    let network = format!("{}-5G", f.word());
    if p.shell == Shell::Bash {
        return vec![
            p.run("sudo", " cat /etc/wpa_supplicant/wpa_supplicant.conf"),
            text("network={"),
            text(format!("    ssid=\"{network}\"")),
            vec![
                t("", "    psk=\""),
                m("", PASSWORD, f.password()),
                t("", "\""),
            ],
            text("    key_mgmt=WPA-PSK"),
            text("}"),
        ];
    }
    let line = |name: &str, value: &str| text(format!("    {name:<23}: {value}"));
    vec![
        p.run(
            "netsh",
            format!(" wlan show profile name=\"{network}\" key=clear"),
        ),
        vec![],
        text(format!("Profile {network} on interface Wi-Fi:")),
        text("======================================================================="),
        vec![],
        text("Profile information"),
        text("-------------------"),
        line("Version", "1"),
        line("Type", "Wireless LAN"),
        line("Name", &network),
        vec![],
        text("Security settings"),
        text("-----------------"),
        line("Authentication", "WPA2-Personal"),
        line("Cipher", "CCMP"),
        line("Security key", "Present"),
        vec![
            t("", "    Key Content            : "),
            m("", PASSWORD, f.password()),
        ],
    ]
}

pub(super) fn kubectl_secret(f: &mut Fake, p: &Prompt) -> Lines {
    let password = base64(f.password().as_bytes());
    let key = f.env_secret();
    vec![
        p.run("kubectl", " get secret billing-db -n production -o yaml"),
        yaml(0, "apiVersion", vec![t("", "v1")]),
        yaml(0, "data", vec![]),
        yaml(1, "password", vec![m("", PASSWORD, password)]),
        yaml(
            1,
            "signing-key",
            vec![m("", ENV_SECRET, base64(key.as_bytes()))],
        ),
        yaml(0, "kind", vec![t("", "Secret")]),
        yaml(0, "metadata", vec![]),
        yaml(
            1,
            "creationTimestamp",
            vec![t("", format!("\"{}\"", f.timestamp()))],
        ),
        yaml(1, "name", vec![t("", "billing-db")]),
        yaml(1, "uid", vec![m("", DECOY_UUID, f.uuid())]),
        yaml(0, "type", vec![t("", "Opaque")]),
    ]
}

/// Typing in the keys that `aws` asks for, or reading a temporary set.
pub(super) fn aws_keys(f: &mut Fake, p: &Prompt) -> Lines {
    if f.chance(0.5) {
        let masked = |f: &mut Fake| format!("{}{}", "*".repeat(16), f.hex(4).to_uppercase());
        return vec![
            p.run("aws", " configure"),
            vec![
                t("", format!("AWS Access Key ID [{}]: ", masked(f))),
                m("", API_KEY, f.aws_key_id()),
            ],
            vec![
                t("", format!("AWS Secret Access Key [{}]: ", masked(f))),
                m("", ENV_SECRET, f.aws_secret()),
            ],
            text("Default region name [eu-west-1]:"),
            text("Default output format [json]:"),
        ];
    }
    let field = |name: &str, value: Tok| {
        vec![
            t("", format!("        \"{name}\": \"")),
            value,
            t("", "\","),
        ]
    };
    let id = f.aws_key_id().replacen("AKIA", "ASIA", 1);
    vec![
        p.run("aws", " sts get-session-token"),
        text("{"),
        text("    \"Credentials\": {"),
        field("AccessKeyId", m("", API_KEY, id)),
        field("SecretAccessKey", m("", ENV_SECRET, f.aws_secret())),
        field("SessionToken", m("", ENV_SECRET, f.aws_session_token())),
        text(format!(
            "        \"Expiration\": \"{}T10:00:00+00:00\"",
            f.date()
        )),
        text("    }"),
        text("}"),
    ]
}

/// A changed `.env`, before and after.
pub(super) fn git_diff(f: &mut Fake, p: &Prompt) -> Lines {
    let (old, new) = (f.stripe_key(), f.stripe_key());
    vec![
        p.run("git", " diff"),
        text("diff --git a/.env b/.env"),
        text(format!(
            "index {}..{} 100644",
            f.short_commit(),
            f.short_commit()
        )),
        text("--- a/.env"),
        text("+++ b/.env"),
        vec![t("info", "@@ -4,6 +4,7 @@ NODE_ENV=production")],
        vec![t("", " DATABASE_URL="), m("", DB_URL, f.db_url())],
        vec![t("err", "-STRIPE_SECRET_KEY="), m("err", API_KEY, old)],
        vec![t("user", "+STRIPE_SECRET_KEY="), m("user", API_KEY, new)],
        vec![
            t("user", "+SMTP_PASSWORD="),
            m("user", PASSWORD, f.password()),
        ],
        text(" LOG_LEVEL=info"),
    ]
}

/// A password given to a command as it's typed.
pub(super) fn typed_password(f: &mut Fake, p: &Prompt) -> Lines {
    let ip = f.private_ip();
    let password = f.password();
    let kind = if p.shell == Shell::Bash {
        f.below(5)
    } else {
        f.between(4, 8)
    };
    let (program, before, after): (&str, Vec<Tok>, String) = match kind {
        0 => (
            "sshpass",
            vec![t("", " -p '")],
            format!("' ssh deploy@web-01.{}", f.domain()),
        ),
        1 => (
            "redis-cli",
            vec![t("", " -h "), m("", IP, ip), t("", " -a ")],
            " ping".to_string(),
        ),
        2 => (
            "PGPASSWORD=",
            vec![],
            " psql -h db.internal -U app billing".to_string(),
        ),
        3 => (
            "docker",
            vec![t("", " login -u deploy -p ")],
            format!(" registry.{}", f.domain()),
        ),
        4 => (
            "mysql",
            vec![t("", " -h "), m("", IP, ip), t("", " -u root -p")],
            " billing".to_string(),
        ),
        5 => (
            "net",
            vec![t(
                "",
                " use Z: \\\\fileserver\\projects /user:office\\admin ",
            )],
            String::new(),
        ),
        6 => (
            "sqlcmd",
            vec![t("", " -S "), m("", IP, ip), t("", " -U sa -P \"")],
            "\" -Q \"SELECT 1\"".to_string(),
        ),
        7 => (
            "cmdkey",
            vec![t("", " /generic:fileserver /user:admin /pass:")],
            String::new(),
        ),
        _ => (
            "curl.exe",
            vec![t("", " -u admin:")],
            format!(" https://status.{}/api/health", f.domain()),
        ),
    };
    let mut command = vec![t("cmd", program)];
    command.extend(before);
    command.push(m("", PASSWORD, password));
    command.push(t("", after));
    vec![p.line(command)]
}

/// Every variable that is set, as each shell lists them.
pub(super) fn environment(f: &mut Fake, p: &Prompt) -> Lines {
    let key = f.api_key();
    let secret = m("", key_label(&key), key.value);
    let mut values = vec![
        ("NODE_ENV", t("", "production")),
        ("PROCESSOR_LEVEL", t("", "6")),
        ("LANG", t("", "en_US.UTF-8")),
        ("DB_PASSWORD", m("", PASSWORD, f.password())),
        (key.name, secret),
        ("APP_VERSION", m("", DECOY_VERSION, f.version())),
    ];
    f.shuffle(&mut values);
    if p.shell == Shell::Pwsh {
        let mut lines = vec![
            p.run("Get-ChildItem", " Env:"),
            vec![],
            text("Name                           Value"),
            text("----                           -----"),
        ];
        lines.extend(
            values
                .into_iter()
                .map(|(name, value)| vec![t("", format!("{name:<30} ")), value]),
        );
        return lines;
    }
    let mut lines = vec![p.run(
        if p.shell == Shell::Cmd {
            "set"
        } else {
            "printenv"
        },
        "",
    )];
    lines.extend(
        values
            .into_iter()
            .map(|(name, value)| vec![t("", format!("{name}=")), value]),
    );
    lines
}

/// Commands that print a token and nothing else.
pub(super) fn print_token(f: &mut Fake, p: &Prompt) -> Lines {
    if f.chance(0.5) {
        vec![
            p.run("gcloud", " auth print-access-token"),
            vec![m("", API_KEY, f.google_access_token())],
        ]
    } else {
        vec![
            p.run("gh", " auth token"),
            vec![m("", API_KEY, f.github_token().replacen("ghp", "gho", 1))],
        ]
    }
}

/// An API's answer on one long line.
pub(super) fn one_line_answer(f: &mut Fake, p: &Prompt) -> Lines {
    let program = if p.shell == Shell::Cmd { "type" } else { "cat" };
    let mut lines = vec![p.run(program, " token.json")];
    let mut answer = highlight("{\"token_type\":\"Bearer\",\"expires_in\":3600,\"access_token\":");
    answer.push(t("str", "\""));
    answer.push(m("str", JWT, f.jwt()));
    answer.push(t("str", "\""));
    answer.extend(highlight(",\"refresh_token\":"));
    answer.push(t("str", "\""));
    answer.push(m("str", ENV_SECRET, f.env_secret()));
    answer.push(t("str", "\""));
    answer.extend(highlight(",\"scope\":\"read write\"}"));
    lines.push(answer);
    lines
}
