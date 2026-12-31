//! Files of other tools for the code editor to show: keys and passwords in the
//! notations each has of its own, and a lock file with nothing to hide.

use super::code::{Opened, add_json_commas, highlight, quoted, yaml};
use super::*;
use crate::fake::base64;

const REGIONS: &[&str] = &["eu-west-1", "us-east-1", "ap-southeast-2"];

/// `key = value`, or with the signs around it that a notation has.
fn set(key: &str, between: &str, value: Vec<Tok>) -> Vec<Tok> {
    let mut line = vec![t("key", key), t("", between)];
    line.extend(value);
    line
}

/// The AWS command line's logins.
pub(super) fn aws_credentials(f: &mut Fake) -> Opened {
    let mut lines = Vec::new();
    let mut profiles = vec!["default", "staging", "production"];
    profiles.truncate(f.between(1, 3));
    for profile in profiles {
        if !lines.is_empty() {
            lines.push(vec![]);
        }
        lines.push(vec![t("kw", format!("[{profile}]"))]);
        let id = m("str", API_KEY, f.aws_key_id());
        lines.push(set("aws_access_key_id", " = ", vec![id]));
        let secret = m("str", ENV_SECRET, f.aws_secret());
        lines.push(set("aws_secret_access_key", " = ", vec![secret]));
        if f.chance(0.4) {
            let token = m("str", ENV_SECRET, f.aws_session_token());
            lines.push(set("aws_session_token", " = ", vec![token]));
        }
        lines.push(set("region", " = ", vec![t("str", f.pick(REGIONS))]));
    }
    ("credentials", ".aws", "Properties", lines)
}

/// A WordPress site's settings.
pub(super) fn wp_config(f: &mut Fake) -> Opened {
    let define = |name: &str, value: Tok| {
        vec![
            t("fn", "define"),
            t("", "( "),
            t("str", format!("'{name}'")),
            t(
                "",
                format!(
                    ",{:width$}",
                    "",
                    width = 1 + 16usize.saturating_sub(name.len())
                ),
            ),
            t("str", "'"),
            value,
            t("str", "'"),
            t("", " );"),
        ]
    };
    let mut lines = vec![
        vec![t("kw", "<?php")],
        vec![t("com", "/** The name of the database for WordPress */")],
        define("DB_NAME", t("str", f.pick(&["wordpress", "shop", "blog"]))),
        vec![t("com", "/** Database username */")],
        define("DB_USER", t("str", f.pick(&["wp_user", "shop", "root"]))),
        vec![t("com", "/** Database password */")],
        define("DB_PASSWORD", m("str", PASSWORD, f.password())),
        vec![t("com", "/** Database hostname */")],
        define("DB_HOST", m("str", IP, f.private_ip())),
        define("DB_CHARSET", t("str", "utf8mb4")),
        vec![],
    ];
    if f.chance(0.6) {
        for name in ["AUTH_KEY", "SECURE_AUTH_KEY", "LOGGED_IN_KEY", "NONCE_KEY"] {
            lines.push(define(name, m("str", ENV_SECRET, f.phrase())));
        }
        lines.push(vec![]);
    }
    lines.push(highlight("$table_prefix = 'wp_';"));
    lines.push(highlight("define( 'WP_DEBUG', false );"));
    ("wp-config.php", "", "PHP", lines)
}

/// A Java service's settings.
pub(super) fn properties(f: &mut Fake) -> Opened {
    let mut lines = vec![
        set("server.port", "=", vec![t("num", "8080")]),
        set(
            "spring.datasource.url",
            "=",
            vec![
                t("str", "jdbc:postgresql://"),
                m("str", IP, f.private_ip()),
                t("str", ":5432/billing"),
            ],
        ),
        set(
            "spring.datasource.username",
            "=",
            vec![t("str", "billing_svc")],
        ),
        set(
            "spring.datasource.password",
            "=",
            vec![m("str", PASSWORD, f.password())],
        ),
    ];
    if f.chance(0.6) {
        lines.push(set(
            "spring.mail.username",
            "=",
            vec![m("str", EMAIL, f.email())],
        ));
        lines.push(set(
            "spring.mail.password",
            "=",
            vec![m("str", PASSWORD, f.password())],
        ));
    }
    lines.push(set(
        "jwt.secret",
        "=",
        vec![m("str", ENV_SECRET, f.env_secret())],
    ));
    if f.chance(0.5) {
        let key = f.api_key();
        let name = key.name.to_lowercase().replace('_', ".");
        lines.push(set(&name, "=", vec![m("str", key_label(&key), key.value)]));
    }
    lines.push(set("logging.level.root", "=", vec![t("str", "INFO")]));
    lines.push(set(
        "app.version",
        "=",
        vec![m("num", DECOY_VERSION, f.version())],
    ));
    lines.push(set("password.min-length", "=", vec![t("num", "12")]));
    ("application.properties", "src", "Properties", lines)
}

/// Values for a Terraform run, lined up at the `=`.
pub(super) fn tfvars(f: &mut Fake) -> Opened {
    let set = |key: &str, value: Vec<Tok>| set(&format!("{key:<21}"), "= ", value);
    let mut lines = vec![
        set("region", quoted(t("str", f.pick(REGIONS)))),
        set("environment", quoted(t("str", "production"))),
        set(
            "instance_count",
            vec![t("num", f.between(1, 9).to_string())],
        ),
        set("db_username", quoted(t("str", "admin"))),
        set("db_password", quoted(m("str", PASSWORD, f.password()))),
    ];
    let key = f.api_key();
    let name = key.name.to_lowercase();
    lines.push(set(&name, quoted(m("str", key_label(&key), key.value))));
    if f.chance(0.7) {
        lines.push(set(
            "allowed_cidrs",
            vec![
                t("", "["),
                t("str", "\""),
                m("str", IP, f.public_ip()),
                t("str", "/32\""),
                t("", "]"),
            ],
        ));
    }
    if f.chance(0.7) {
        lines.push(set("alert_email", quoted(m("str", EMAIL, f.email()))));
    }
    ("terraform.tfvars", "infra", "Terraform", lines)
}

/// Services for Docker to run, with their settings in both notations.
pub(super) fn compose(f: &mut Fake) -> Opened {
    let item = |name: &str, value: Vec<Tok>| {
        let mut line = vec![t("", "      - "), t("str", name)];
        line.extend(value);
        line
    };
    let key = f.api_key();
    let name = format!("{}=", key.name);
    let lines = vec![
        yaml(0, "services", vec![]),
        yaml(1, "db", vec![]),
        yaml(2, "image", vec![t("str", "postgres:16.4")]),
        yaml(2, "environment", vec![]),
        yaml(3, "POSTGRES_USER", vec![t("str", "app")]),
        yaml(
            3,
            "POSTGRES_PASSWORD",
            vec![m("str", PASSWORD, f.password())],
        ),
        yaml(2, "ports", vec![]),
        item("\"5432:5432\"", vec![]),
        yaml(1, "web", vec![]),
        yaml(
            2,
            "image",
            vec![t("str", format!("registry.{}/web:2.14.1", f.domain()))],
        ),
        yaml(2, "environment", vec![]),
        item("NODE_ENV=production", vec![]),
        item("DATABASE_URL=", vec![m("str", DB_URL, f.db_url())]),
        item("SECRET_KEY=", vec![m("str", ENV_SECRET, f.env_secret())]),
        item(&name, vec![m("str", key_label(&key), key.value)]),
        yaml(2, "ports", vec![]),
        item(
            "\"",
            vec![
                m("str", DECOY_LOCAL_IP, "127.0.0.1"),
                t("str", ":8080:80\""),
            ],
        ),
        yaml(2, "restart", vec![t("str", "unless-stopped")]),
    ];
    ("docker-compose.yml", "", "YAML", lines)
}

/// A Kubernetes secret, which only looks unreadable: its values are in base64.
pub(super) fn kube_secret(f: &mut Fake) -> Opened {
    let mut lines = vec![
        yaml(0, "apiVersion", vec![t("str", "v1")]),
        yaml(0, "kind", vec![t("str", "Secret")]),
        yaml(0, "metadata", vec![]),
        yaml(1, "name", vec![t("str", "billing-secrets")]),
        yaml(1, "namespace", vec![t("str", "production")]),
        yaml(0, "type", vec![t("str", "Opaque")]),
        yaml(0, "data", vec![]),
    ];
    let key = f.api_key();
    let password = base64(f.password().as_bytes());
    let mut values = vec![
        ("DB_PASSWORD", m("str", PASSWORD, password)),
        (key.name, m("str", ENV_SECRET, base64(key.value.as_bytes()))),
        (
            "jwt-secret",
            m("str", ENV_SECRET, base64(f.env_secret().as_bytes())),
        ),
    ];
    f.shuffle(&mut values);
    for (name, value) in values {
        lines.push(yaml(1, name, vec![value]));
    }
    ("secrets.yaml", "deploy", "YAML", lines)
}

const PACKAGES: &[&str] = &[
    "ansi-styles",
    "body-parser",
    "cookie-signature",
    "debug",
    "jsonwebtoken",
    "password-prompt",
    "semver",
    "token-types",
    "ws",
];

/// A lock file: long random strings and links, and all of it public.
pub(super) fn lock_file(f: &mut Fake) -> Opened {
    let mut lines = vec![
        highlight("{"),
        highlight(&format!("  \"name\": \"{}\"", f.project())),
        highlight("  \"lockfileVersion\": 3"),
        highlight("  \"requires\": true"),
        highlight("  \"packages\": {"),
    ];
    let mut packages = PACKAGES.to_vec();
    f.shuffle(&mut packages);
    for name in packages {
        let version = format!("{}.{}.{}", f.between(1, 9), f.below(20), f.below(30));
        lines.push(highlight(&format!("    \"node_modules/{name}\": {{")));
        lines.push(highlight(&format!("      \"version\": \"{version}\"")));
        lines.push(highlight(&format!(
            "      \"resolved\": \"https://registry.npmjs.org/{name}/-/{name}-{version}.tgz\""
        )));
        let mut integrity = vec![t("", "      "), t("key", "\"integrity\""), t("", ": ")];
        integrity.extend(quoted(m("str", DECOY_HASH, f.integrity())));
        lines.push(integrity);
        if f.chance(0.4) {
            lines.push(highlight("      \"license\": \"MIT\""));
        }
        lines.push(highlight("    }"));
    }
    lines.push(highlight("  }"));
    lines.push(highlight("}"));
    add_json_commas(&mut lines);
    ("package-lock.json", "", "JSON", lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_file_is_json() {
        let mut fake = Fake::new(6);
        for _ in 0..10 {
            let (_, _, _, lines) = lock_file(&mut fake);
            let text: String = lines.iter().flatten().map(Tok::text).collect();
            serde_json::from_str::<serde_json::Value>(&text).expect(&text);
        }
    }
}
