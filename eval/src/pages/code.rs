//! Screens of monospace text: a code editor, a terminal (also showing logs)
//! and a plain text editor.

use super::*;
use super::{commands, files, lines};

/// What the code editor has open.
pub enum File {
    Env,
    Config,
    Key,
    /// Code and settings with a password in each of many forms.
    Source,
    /// Ordinary code with nothing sensitive in it.
    Code,
    /// The exact versions of a project's packages: nothing sensitive either.
    Lock,
}

struct Palette {
    name: &'static str,
    dark: bool,
    vars: &'static str,
}

impl Palette {
    fn theme(&self) -> &'static str {
        if self.dark { "dark" } else { "light" }
    }
}

const EDITOR_PALETTES: &[Palette] = &[
    Palette {
        name: "dark-plus",
        dark: true,
        vars: "--bg:#1e1e1e;--fg:#d4d4d4;--kw:#569cd6;--str:#ce9178;--com:#6a9955;--num:#b5cea8;--key:#9cdcfe;--fn:#dcdcaa;--gut:#858585;--cur:#282828;--side:#252526;--sidefg:#cccccc;--tabs:#252526;--tab:#2d2d2d;--tabfg:#969696;--status:#007acc;--statusfg:#ffffff;--sel:#264f78;--act:#333333;--actfg:#858585;--title:#3c3c3c;--titlefg:#cccccc;--border:#2b2b2b;",
    },
    Palette {
        name: "light-plus",
        dark: false,
        vars: "--bg:#ffffff;--fg:#000000;--kw:#0000ff;--str:#a31515;--com:#008000;--num:#098658;--key:#0451a5;--fn:#795e26;--gut:#237893;--cur:#f3f3f3;--side:#f3f3f3;--sidefg:#3b3b3b;--tabs:#f3f3f3;--tab:#ececec;--tabfg:#6f6f6f;--status:#007acc;--statusfg:#ffffff;--sel:#add6ff;--act:#2c2c2c;--actfg:#a0a0a0;--title:#dddddd;--titlefg:#333333;--border:#e5e5e5;",
    },
    Palette {
        name: "one-dark",
        dark: true,
        vars: "--bg:#282c34;--fg:#abb2bf;--kw:#c678dd;--str:#98c379;--com:#7f848e;--num:#d19a66;--key:#e06c75;--fn:#61afef;--gut:#495162;--cur:#2c313c;--side:#21252b;--sidefg:#9da5b4;--tabs:#21252b;--tab:#21252b;--tabfg:#7f848e;--status:#21252b;--statusfg:#9da5b4;--sel:#3e4451;--act:#282c34;--actfg:#5c6370;--title:#21252b;--titlefg:#9da5b4;--border:#181a1f;",
    },
    Palette {
        name: "monokai",
        dark: true,
        vars: "--bg:#272822;--fg:#f8f8f2;--kw:#f92672;--str:#e6db74;--com:#88846f;--num:#ae81ff;--key:#a6e22e;--fn:#a6e22e;--gut:#90908a;--cur:#3e3d32;--side:#1e1f1c;--sidefg:#cccccc;--tabs:#1e1f1c;--tab:#34352f;--tabfg:#ccccc7;--status:#414339;--statusfg:#ffffff;--sel:#49483e;--act:#272822;--actfg:#75715e;--title:#1e1f1c;--titlefg:#cccccc;--border:#1e1f1c;",
    },
    Palette {
        name: "solarized-light",
        dark: false,
        vars: "--bg:#fdf6e3;--fg:#657b83;--kw:#859900;--str:#2aa198;--com:#93a1a1;--num:#d33682;--key:#268bd2;--fn:#b58900;--gut:#93a1a1;--cur:#eee8d5;--side:#eee8d5;--sidefg:#586e75;--tabs:#eee8d5;--tab:#e8e1cc;--tabfg:#93a1a1;--status:#eee8d5;--statusfg:#586e75;--sel:#e5ddc5;--act:#ddd6c1;--actfg:#93a1a1;--title:#eee8d5;--titlefg:#586e75;--border:#ddd6c1;",
    },
];

const EDITOR_CSS: &str = r#"
.editor { background: var(--bg); color: var(--fg); }
.main { display: flex; flex: 1; min-height: 0; }
.act { width: 48px; flex: none; background: var(--act); display: flex; flex-direction: column; align-items: center; padding-top: 12px; gap: 20px; }
.act i { width: 22px; height: 22px; border: 2px solid var(--actfg); border-radius: 5px; display: block; }
.act i:first-child { border-color: var(--sidefg); }
.side { width: 240px; flex: none; background: var(--side); color: var(--sidefg); font: 13px "Segoe UI"; overflow: hidden; }
.side .h { font-size: 11px; padding: 10px 20px; letter-spacing: .5px; }
.side .f { height: 22px; line-height: 22px; white-space: nowrap; }
.side .f.on { background: var(--sel); }
.side .dot { display: inline-block; width: 12px; height: 12px; border-radius: 2px; vertical-align: -1px; margin-right: 6px; }
.ed { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.tabs { height: 35px; flex: none; background: var(--tabs); display: flex; font: 13px "Segoe UI"; overflow: hidden; }
.tab { padding: 0 14px; line-height: 35px; background: var(--tab); color: var(--tabfg); border-right: 1px solid var(--border); white-space: nowrap; }
.tab.on { background: var(--bg); color: var(--fg); }
.tab .x { margin-left: 10px; font-size: 11px; }
.crumbs { height: 22px; flex: none; font: 13px "Segoe UI"; color: var(--tabfg); padding-left: 16px; line-height: 22px; white-space: nowrap; }
.code { flex: 1; min-height: 0; overflow: hidden; display: flex; padding-top: 4px; }
.lines { flex: 1; min-width: 0; overflow: hidden; font-family: var(--mono); font-size: var(--fs); }
.l { height: var(--lh); line-height: var(--lh); white-space: pre; }
.l.cur { background: var(--cur); }
.n { display: inline-block; width: 64px; padding-right: 22px; text-align: right; color: var(--gut); }
.wrap .l { display: flex; height: auto; min-height: var(--lh); }
.wrap .n { flex: none; }
.wrap .t { flex: 1; min-width: 0; padding-right: 14px; white-space: pre-wrap; overflow-wrap: anywhere; }
.mini { width: 70px; flex: none; padding-top: 2px; opacity: .5; }
.mini b { display: block; height: 2px; margin: 0 0 2px 6px; background: var(--fg); }
.statusbar { height: 22px; flex: none; background: var(--status); color: var(--statusfg); font: 12px "Segoe UI"; display: flex; gap: 16px; padding: 0 10px; align-items: center; white-space: nowrap; }
.statusbar .r { margin-left: auto; }
.kw { color: var(--kw); } .str { color: var(--str); } .com { color: var(--com); }
.num { color: var(--num); } .key { color: var(--key); } .fn { color: var(--fn); }
.sel { background: var(--sel); }
"#;

pub fn editor(f: &mut Fake, file: File) -> Page {
    let palette = &EDITOR_PALETTES[f.below(EDITOR_PALETTES.len())];
    let font = f.pick(MONO_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 14.0, 15.0, 16.0]);
    let line_px = (font_px * 1.36).round();
    let project = f.project();
    let (name, folder, language, lines) = match file {
        File::Env => (".env", "", "Properties", env_file(f)),
        File::Config => config_file(f),
        File::Key => key_file(f),
        File::Source => lines::source(f),
        File::Code => code_file(f),
        File::Lock => files::lock_file(f),
    };

    // A quarter of the time, only the code: a snip of part of the window.
    let snip = f.chance(0.25);
    let title = !snip && f.chance(0.5);
    let activity = !snip && f.chance(0.7);
    let sidebar = !snip && f.chance(0.7);
    let minimap = !snip && f.chance(0.4);
    let tabs = !snip || f.chance(0.5);
    let crumbs = !snip && f.chance(0.6);
    let wrap = f.chance(0.3);

    let longest = lines.iter().map(|l| width_in_chars(l)).max().unwrap_or(0) as f32;
    let text_px = longest * font_px * MONO_ADVANCE + 64.0 + 40.0;
    let chrome_px = [(activity, 48.0), (sidebar, 240.0), (minimap, 70.0)]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, px)| px)
        .sum::<f32>();
    let width = if wrap {
        chrome_px + f.pick(&[480.0, 600.0, 720.0, 900.0])
    } else if snip {
        text_px.max(560.0)
    } else {
        (chrome_px + text_px).max(f.pick(&[1100.0, 1280.0, 1440.0]))
    };
    let height = if snip {
        let shown = lines.len().min(f.between(12, 30)) as f32;
        shown * line_px * if wrap { 1.4 } else { 1.0 } + if tabs { 35.0 } else { 0.0 } + 12.0
    } else {
        f.pick(&[640.0, 720.0, 800.0, 900.0])
    };
    let size = (round_up(width.min(1800.0)), round_up(height));

    let mut marks = Marks::default();
    let mark_count = lines
        .iter()
        .flatten()
        .filter(|tok| matches!(tok, Tok::Mark(..)))
        .count();
    // Now and then a secret is selected, as when someone is about to copy it.
    let selected = if mark_count > 0 && f.chance(0.15) {
        Some(f.below(mark_count))
    } else {
        None
    };
    let first_number = if f.chance(0.7) { 1 } else { f.between(10, 80) };
    let current = f.below(lines.len().min(20));
    let mut code = String::new();
    let mut mark_i = 0;
    for (i, line) in lines.iter().enumerate() {
        let cur = if i == current { " cur" } else { "" };
        code += &format!(
            r#"<div class="l{cur}"><span class="n">{}</span>"#,
            first_number + i
        );
        if wrap {
            // The rows after a line's first start where its text does.
            let indent = indent(line);
            code += &format!(
                r#"<div class="t" style="padding-left:{indent}ch;text-indent:-{indent}ch">"#
            );
        }
        for tok in line {
            if let Tok::Mark(class, label, text) = tok {
                let class = if selected == Some(mark_i) {
                    format!("{class} sel")
                } else {
                    class.to_string()
                };
                code += &marks.mark_class(label, &class, text);
                mark_i += 1;
            } else {
                code += &tok.html(&mut marks);
            }
        }
        code += if wrap { "</div></div>" } else { "</div>" };
    }

    let mut body = String::from(r#"<div class="app editor">"#);
    if title {
        body += &title_bar(&esc(&format!("{name} - {project}")));
    }
    body += r#"<div class="main">"#;
    if activity {
        body += r#"<div class="act"><i></i><i></i><i></i><i></i><i></i></div>"#;
    }
    if sidebar {
        body += &file_tree(f, project, name);
    }
    body += r#"<div class="ed">"#;
    if tabs {
        body += &format!(
            r#"<div class="tabs"><div class="tab on">{}<span class="x">✕</span></div>"#,
            esc(name)
        );
        for other in ["server.ts", "README.md", "package.json"]
            .iter()
            .take(f.below(4))
        {
            body += &format!(r#"<div class="tab">{other}</div>"#);
        }
        body += "</div>";
    }
    if crumbs {
        let path = if folder.is_empty() {
            format!("{project} › {name}")
        } else {
            format!("{project} › {folder} › {name}")
        };
        body += &format!(r#"<div class="crumbs">{}</div>"#, esc(&path));
    }
    let wrap = if wrap { " wrap" } else { "" };
    body += &format!(r#"<div class="code"><div class="lines{wrap}">{code}</div>"#);
    if minimap {
        body += r#"<div class="mini">"#;
        for line in &lines {
            let len = (width_in_chars(line) as f32 * 0.9).min(60.0);
            body += &format!(r#"<b style="width:{len:.0}px"></b>"#);
        }
        body += "</div>";
    }
    body += "</div></div></div>";
    if !snip {
        body += &format!(
            r#"<div class="statusbar"><span>⎇ main</span><span>⊗ 0  ⚠ 0</span><span class="r">Ln {}, Col {}</span><span>Spaces: 2</span><span>UTF-8</span><span>LF</span><span>{language}</span></div>"#,
            first_number + current,
            f.between(1, 40)
        );
    }
    body += "</div>";

    let style = format!(
        ":root{{{}--mono:\"{font}\";--fs:{font_px}px;--lh:{line_px}px;}}{EDITOR_CSS}",
        palette.vars
    );
    let look = Look {
        app: "editor",
        theme: palette.theme(),
        palette: palette.name,
        font,
        font_px,
    };
    finish(look, size, &style, &body, marks)
}

/// How many spaces a line starts with.
fn indent(line: &[Tok]) -> usize {
    let text: String = line.iter().map(Tok::text).collect();
    text.len() - text.trim_start_matches(' ').len()
}

fn round_up(px: f32) -> u32 {
    (px / 10.0).ceil() as u32 * 10
}

/// The editor's file list, with the open file highlighted.
fn file_tree(f: &mut Fake, project: &str, open: &str) -> String {
    let mut items = vec![
        ("›", ".github", 0),
        ("›", "config", 0),
        ("›", "node_modules", 0),
        ("⌄", "src", 0),
        ("", "db.ts", 1),
        ("", "index.ts", 1),
        ("", "server.ts", 1),
        ("›", "tests", 0),
        ("", ".env.example", 0),
        ("", ".gitignore", 0),
        ("", "docker-compose.yml", 0),
        ("", "package.json", 0),
        ("", "README.md", 0),
    ];
    if !items.iter().any(|(_, name, _)| *name == open) {
        let at = items.len() - f.between(2, 5);
        items.insert(at, ("", open, 0));
    }
    let mut html = format!(
        r#"<div class="side"><div class="h">EXPLORER</div><div class="f" style="padding-left:8px;font-weight:600">⌄ {}</div>"#,
        esc(&project.to_uppercase())
    );
    for (chevron, name, depth) in items {
        let color = match name.rsplit('.').next() {
            Some("ts") => "#3178c6",
            Some("json") => "#cbcb41",
            Some("md") => "#519aba",
            Some("yml" | "yaml") => "#a074c4",
            Some("py") => "#3572a5",
            Some("js") => "#f1e05a",
            _ if chevron.is_empty() => "#8a8a8a",
            _ => "transparent",
        };
        let on = if name == open { " on" } else { "" };
        html += &format!(
            r#"<div class="f{on}" style="padding-left:{}px"><span style="display:inline-block;width:14px">{chevron}</span><span class="dot" style="background:{color}"></span>{}</div>"#,
            16 + depth * 14,
            esc(name)
        );
    }
    html + "</div>"
}

/// How the lines of one .env file are written.
struct EnvStyle {
    quote: bool,
    export: bool,
}

impl EnvStyle {
    fn line(&self, key: &str, value: Vec<Tok>) -> Vec<Tok> {
        let mut line = Vec::new();
        if self.export {
            line.push(t("kw", "export "));
        }
        line.push(t("key", key));
        line.push(t("", "="));
        let quoted = self.quote || value.iter().any(|tok| tok.text().contains(' '));
        if quoted {
            line.push(t("str", "\""));
        }
        line.extend(value);
        if quoted {
            line.push(t("str", "\""));
        }
        line
    }

    fn kv(&self, key: &str, value: Tok) -> Vec<Tok> {
        self.line(key, vec![value])
    }
}

fn env_file(f: &mut Fake) -> Vec<Vec<Tok>> {
    let s = EnvStyle {
        quote: f.chance(0.3),
        export: f.chance(0.1),
    };
    let mut groups: Vec<Vec<Vec<Tok>>> = Vec::new();

    let mut app = vec![
        vec![t("com", "# App")],
        s.kv("NODE_ENV", t("str", "production")),
        s.kv("PORT", t("num", f.pick(&["3000", "8080", "5000"]))),
    ];
    if f.chance(0.5) {
        app.push(s.kv("APP_URL", t("str", format!("https://app.{}", f.domain()))));
    }
    if f.chance(0.4) {
        app.push(s.kv("APP_VERSION", m("num", DECOY_VERSION, f.version())));
    }
    if f.chance(0.3) {
        let local = f.pick(&["0.0.0.0", "127.0.0.1"]);
        app.push(s.kv("HOST", m("num", DECOY_LOCAL_IP, local)));
    }
    groups.push(app);

    if f.chance(0.85) {
        let mut g = vec![
            vec![t("com", "# Database")],
            s.kv("DATABASE_URL", m("str", DB_URL, f.db_url())),
        ];
        if f.chance(0.5) {
            g.push(s.kv("DB_HOST", m("num", IP, f.private_ip())));
        }
        if f.chance(0.6) {
            g.push(s.kv("DB_PASSWORD", m("str", PASSWORD, f.password())));
        }
        groups.push(g);
    }
    if f.chance(0.7) {
        let mut g = vec![
            vec![t("com", "# Payments")],
            s.kv("STRIPE_SECRET_KEY", m("str", API_KEY, f.stripe_key())),
        ];
        if f.chance(0.6) {
            g.push(s.kv(
                "STRIPE_PUBLISHABLE_KEY",
                m("str", DECOY_PUBLIC_KEY, f.publishable_key()),
            ));
        }
        if f.chance(0.5) {
            g.push(s.kv(
                "STRIPE_WEBHOOK_SECRET",
                m("str", API_KEY, f.stripe_webhook_secret()),
            ));
        }
        groups.push(g);
    }
    if f.chance(0.6) {
        groups.push(vec![
            vec![t("com", "# AWS")],
            s.kv("AWS_ACCESS_KEY_ID", m("str", API_KEY, f.aws_key_id())),
            s.kv(
                "AWS_SECRET_ACCESS_KEY",
                m("str", ENV_SECRET, f.aws_secret()),
            ),
            s.kv(
                "AWS_REGION",
                t("str", f.pick(&["eu-west-1", "us-east-1", "ap-southeast-2"])),
            ),
        ]);
    }
    if f.chance(0.6) {
        let mut g = vec![
            vec![t("com", "# Auth")],
            s.kv("SESSION_SECRET", m("str", ENV_SECRET, f.env_secret())),
        ];
        if f.chance(0.5) {
            g.push(s.kv("JWT_SECRET", m("str", ENV_SECRET, f.env_secret())));
        }
        if f.chance(0.5) {
            g.push(s.kv("TEST_USER_TOKEN", m("str", JWT, f.jwt())));
        }
        groups.push(g);
    }
    if f.chance(0.6) {
        let mut g = vec![
            vec![t("com", "# Mail")],
            s.kv("SMTP_HOST", t("str", format!("smtp.{}", f.domain()))),
            s.kv("SMTP_USER", m("str", EMAIL, f.email())),
            s.kv("SMTP_PASSWORD", m("str", PASSWORD, f.password())),
        ];
        if f.chance(0.6) {
            g.push(s.kv("SUPPORT_EMAIL", m("str", EMAIL, f.email())));
        }
        if f.chance(0.5) {
            g.push(s.kv("SUPPORT_PHONE", m("str", PHONE, f.phone())));
        }
        groups.push(g);
    }
    if f.chance(0.7) {
        let mut g = vec![vec![t("com", "# Services")]];
        for _ in 0..f.between(1, 3) {
            let key = f.api_key();
            g.push(s.kv(key.name, m("str", key_label(&key), key.value)));
        }
        groups.push(g);
    }
    if f.chance(0.4) {
        let mut g = vec![
            vec![t("com", "# Network")],
            s.kv("PUBLIC_IP", m("num", IP, f.public_ip())),
        ];
        if f.chance(0.5) {
            g.push(s.line(
                "ALLOWED_IPS",
                vec![
                    m("num", IP, f.public_ip()),
                    t("", ","),
                    m("num", IP, f.ip()),
                ],
            ));
        }
        groups.push(g);
    }

    f.shuffle(&mut groups[1..]);
    let mut lines = Vec::new();
    for (i, group) in groups.into_iter().enumerate() {
        if i > 0 {
            lines.push(Vec::new());
        }
        lines.extend(group);
    }
    lines
}

/// Name, folder, language and lines of a settings file.
pub(super) type Opened = (&'static str, &'static str, &'static str, Vec<Vec<Tok>>);

fn config_file(f: &mut Fake) -> Opened {
    match f.below(10) {
        0 => ("production.yaml", "config", "YAML", yaml_file(f)),
        1 => ("appsettings.json", "", "JSON", json_file(f)),
        2 => ("settings.py", "app", "Python", python_file(f)),
        3 => ("config.js", "src", "JavaScript", js_file(f)),
        4 => files::aws_credentials(f),
        5 => files::wp_config(f),
        6 => files::properties(f),
        7 => files::tfvars(f),
        8 => files::compose(f),
        _ => files::kube_secret(f),
    }
}

pub(super) fn quoted(value: Tok) -> Vec<Tok> {
    vec![t("str", "\""), value, t("str", "\"")]
}

pub(super) fn yaml(depth: usize, key: &str, value: Vec<Tok>) -> Vec<Tok> {
    let mut line = vec![t("", "  ".repeat(depth)), t("key", key), t("", ":")];
    if !value.is_empty() {
        line.push(t("", " "));
        line.extend(value);
    }
    line
}

fn yaml_file(f: &mut Fake) -> Vec<Vec<Tok>> {
    let mut lines = vec![
        vec![t("com", format!("# {} settings", f.project()))],
        yaml(0, "server", vec![]),
        yaml(1, "host", vec![m("num", DECOY_LOCAL_IP, "0.0.0.0")]),
        yaml(1, "port", vec![t("num", "8080")]),
    ];
    if f.chance(0.6) {
        lines.push(yaml(1, "public_ip", vec![m("num", IP, f.public_ip())]));
    }
    lines.push(yaml(0, "database", vec![]));
    if f.chance(0.6) {
        lines.push(yaml(1, "url", vec![m("str", DB_URL, f.db_url())]));
    } else {
        lines.push(yaml(1, "host", vec![m("num", IP, f.private_ip())]));
        lines.push(yaml(1, "user", vec![t("str", "billing_svc")]));
        lines.push(yaml(
            1,
            "password",
            quoted(m("str", PASSWORD, f.password())),
        ));
    }
    lines.push(yaml(1, "pool_size", vec![t("num", "10")]));
    if f.chance(0.7) {
        lines.push(yaml(0, "mail", vec![]));
        lines.push(yaml(1, "from", vec![m("str", EMAIL, f.email())]));
        lines.push(yaml(
            1,
            "smtp_password",
            quoted(m("str", PASSWORD, f.password())),
        ));
    }
    if f.chance(0.7) {
        lines.push(yaml(0, "payments", vec![]));
        lines.push(yaml(
            1,
            "secret_key",
            vec![m("str", API_KEY, f.stripe_key())],
        ));
        if f.chance(0.5) {
            lines.push(yaml(
                1,
                "publishable_key",
                vec![m("str", DECOY_PUBLIC_KEY, f.publishable_key())],
            ));
        }
    }
    if f.chance(0.5) {
        let key = f.api_key();
        lines.push(yaml(0, "integrations", vec![]));
        lines.push(yaml(
            1,
            &key.name.to_lowercase(),
            vec![m("str", key_label(&key), key.value)],
        ));
    }
    if f.chance(0.6) {
        lines.push(yaml(0, "support", vec![]));
        lines.push(yaml(1, "email", vec![m("str", EMAIL, f.email())]));
        lines.push(yaml(1, "phone", quoted(m("str", PHONE, f.phone()))));
    }
    lines.push(yaml(
        0,
        "release",
        quoted(m("num", DECOY_VERSION, f.version())),
    ));
    if f.chance(0.5) {
        lines.push(yaml(0, "build_id", vec![m("str", DECOY_UUID, f.uuid())]));
    }
    lines
}

fn json_file(f: &mut Fake) -> Vec<Vec<Tok>> {
    fn key(depth: usize, name: &str) -> Vec<Tok> {
        vec![
            t("", "  ".repeat(depth)),
            t("key", format!("\"{name}\"")),
            t("", ": "),
        ]
    }
    fn value(depth: usize, name: &str, value: Tok) -> Vec<Tok> {
        let mut line = key(depth, name);
        line.extend(quoted(value));
        line
    }
    fn open(depth: usize, name: &str) -> Vec<Tok> {
        let mut line = key(depth, name);
        line.push(t("", "{"));
        line
    }
    fn close(depth: usize) -> Vec<Tok> {
        vec![t("", format!("{}}}", "  ".repeat(depth)))]
    }

    // Each section is a list of lines; commas are added once the order is known.
    let mut sections: Vec<Vec<Vec<Tok>>> = vec![vec![
        open(1, "Logging"),
        open(2, "LogLevel"),
        value(3, "Default", t("str", "Information")),
        close(2),
        close(1),
    ]];
    sections.push(vec![
        open(1, "ConnectionStrings"),
        value(2, "Default", m("str", DB_URL, f.connection_string())),
        close(1),
    ]);
    if f.chance(0.7) {
        let key = f.api_key();
        sections.push(vec![
            open(1, "Integrations"),
            value(2, "ApiKey", m("str", key_label(&key), key.value)),
            close(1),
        ]);
    }
    if f.chance(0.6) {
        sections.push(vec![
            open(1, "Jwt"),
            value(2, "Secret", m("str", ENV_SECRET, f.env_secret())),
            value(
                2,
                "Issuer",
                t("str", format!("https://auth.{}", f.domain())),
            ),
            close(1),
        ]);
    }
    if f.chance(0.6) {
        sections.push(vec![
            open(1, "Admin"),
            value(2, "Email", m("str", EMAIL, f.email())),
            value(2, "Phone", m("str", PHONE, f.phone())),
            close(1),
        ]);
    }
    sections.push(vec![value(1, "AllowedHosts", t("str", "*"))]);
    if f.chance(0.6) {
        sections.push(vec![value(1, "InstanceId", m("str", DECOY_UUID, f.uuid()))]);
    }

    let mut lines = vec![vec![t("", "{")]];
    lines.extend(sections.into_iter().flatten());
    lines.push(vec![t("", "}")]);
    add_json_commas(&mut lines);
    lines
}

/// Puts a comma after every member that another member follows: after any
/// line that doesn't open an object, unless the next line closes one.
pub(super) fn add_json_commas(lines: &mut [Vec<Tok>]) {
    let opens = |line: &[Tok]| line.last().is_some_and(|tok| tok.text().ends_with('{'));
    let closes = |line: &[Tok]| line.len() == 1 && line[0].text().trim_start().starts_with('}');
    for i in 0..lines.len().saturating_sub(1) {
        if !opens(&lines[i]) && !closes(&lines[i + 1]) {
            lines[i].push(t("", ","));
        }
    }
}

const KEYWORDS: &[&str] = &[
    "import",
    "from",
    "export",
    "const",
    "let",
    "async",
    "await",
    "function",
    "return",
    "new",
    "if",
    "else",
    "for",
    "of",
    "in",
    "use",
    "pub",
    "fn",
    "struct",
    "impl",
    "match",
    "mut",
    "self",
    "Self",
    "def",
    "class",
    "None",
    "True",
    "False",
    "while",
    "try",
    "catch",
    "except",
    "with",
    "as",
    "type",
    "interface",
    "enum",
    "static",
    "true",
    "false",
    "null",
    "module",
    "require",
];

/// Rough syntax colors for a line of code.
pub(super) fn highlight(line: &str) -> Vec<Tok> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with("# ") || trimmed.starts_with("///") {
        return vec![t("com", line)];
    }
    let chars: Vec<char> = line.chars().collect();
    let mut toks = Vec::new();
    let mut plain = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        let class = if c == '"' || c == '\'' || c == '`' {
            i += 1;
            while i < chars.len() && chars[i] != c {
                i += 1;
            }
            i = (i + 1).min(chars.len());
            let after = chars[i..].iter().find(|c| !c.is_whitespace());
            if after == Some(&':') { "key" } else { "str" }
        } else if c.is_alphabetic() || c == '_' {
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if KEYWORDS.contains(&word.as_str()) {
                "kw"
            } else if chars.get(i) == Some(&'(') {
                "fn"
            } else if chars.get(i) == Some(&':') && chars.get(i + 1) != Some(&':') {
                "key"
            } else {
                ""
            }
        } else if c.is_ascii_digit() {
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            "num"
        } else {
            i += 1;
            ""
        };
        let text: String = chars[start..i].iter().collect();
        if class.is_empty() {
            plain.push_str(&text);
        } else {
            if !plain.is_empty() {
                toks.push(t("", std::mem::take(&mut plain)));
            }
            toks.push(t(class, text));
        }
    }
    if !plain.is_empty() {
        toks.push(t("", plain));
    }
    toks
}

/// A line of code with a quoted value in it; the code around the value gets
/// rough syntax colors.
pub(super) fn code_with(prefix: &str, value: Tok, suffix: &str) -> Vec<Tok> {
    let mut line = highlight(prefix);
    line.extend(quoted(value));
    line.extend(highlight(suffix));
    line
}

fn python_file(f: &mut Fake) -> Vec<Vec<Tok>> {
    let mut lines: Vec<Vec<Tok>> = [
        "import os",
        "from pathlib import Path",
        "",
        "BASE_DIR = Path(__file__).resolve().parent.parent",
        "DEBUG = False",
    ]
    .map(highlight)
    .into();
    lines.push(code_with(
        "SECRET_KEY = ",
        m("str", ENV_SECRET, f.env_secret()),
        "",
    ));
    let mut hosts = highlight("ALLOWED_HOSTS = [");
    hosts.push(t("str", format!("\"{}\"", f.domain())));
    hosts.push(t("", ", "));
    hosts.extend(quoted(m("str", IP, f.public_ip())));
    hosts.push(t("", "]"));
    lines.push(hosts);
    lines.push(vec![]);
    lines.extend(
        [
            "DATABASES = {",
            "    \"default\": {",
            "        \"ENGINE\": \"django.db.backends.postgresql\",",
            "        \"NAME\": \"billing\",",
            "        \"USER\": \"billing_svc\",",
        ]
        .map(highlight),
    );
    lines.push(code_with(
        "        \"PASSWORD\": ",
        m("str", PASSWORD, f.password()),
        ",",
    ));
    lines.push(code_with(
        "        \"HOST\": ",
        m("str", IP, f.private_ip()),
        ",",
    ));
    lines.extend(["        \"PORT\": \"5432\",", "    }", "}", ""].map(highlight));
    if f.chance(0.7) {
        lines.push(highlight(&format!("EMAIL_HOST = \"smtp.{}\"", f.domain())));
        lines.push(code_with(
            "EMAIL_HOST_USER = ",
            m("str", EMAIL, f.email()),
            "",
        ));
        lines.push(code_with(
            "EMAIL_HOST_PASSWORD = ",
            m("str", PASSWORD, f.password()),
            "",
        ));
    }
    if f.chance(0.6) {
        let name = f.person();
        let email = f.email_for(&name);
        let mut admins = highlight(&format!("ADMINS = [(\"{name}\", "));
        admins.extend(quoted(m("str", EMAIL, email)));
        admins.push(t("", ")]"));
        lines.push(admins);
    }
    if f.chance(0.7) {
        let key = f.api_key();
        let prefix = format!("{} = os.environ.get(\"{}\", ", key.name, key.name);
        lines.push(code_with(
            &prefix,
            m("str", key_label(&key), key.value),
            ")",
        ));
    }
    lines
}

fn js_file(f: &mut Fake) -> Vec<Vec<Tok>> {
    let mut lines: Vec<Vec<Tok>> = [
        "// Settings read once at startup.",
        "const path = require(\"path\");",
        "",
        "module.exports = {",
        "  port: process.env.PORT || 3000,",
        "  publicDir: path.join(__dirname, \"public\"),",
    ]
    .map(highlight)
    .into();
    lines.push(code_with(
        "  stripeKey: ",
        m("str", API_KEY, f.stripe_key()),
        ",",
    ));
    if f.chance(0.6) {
        let key = f.api_key();
        lines.push(code_with(
            "  partnerKey: ",
            m("str", key_label(&key), key.value),
            ",",
        ));
    }
    lines.push(code_with(
        "  databaseUrl: ",
        m("str", DB_URL, f.db_url()),
        ",",
    ));
    if f.chance(0.7) {
        lines.push(highlight("  admin: {"));
        lines.push(code_with("    email: ", m("str", EMAIL, f.email()), ","));
        lines.push(code_with("    phone: ", m("str", PHONE, f.phone()), ","));
        lines.push(highlight("  },"));
    }
    lines.push(code_with(
        "  sessionSecret: ",
        m("str", ENV_SECRET, f.env_secret()),
        ",",
    ));
    lines.push(code_with(
        "  version: ",
        m("str", DECOY_VERSION, f.version()),
        ",",
    ));
    lines.push(highlight("};"));
    lines
}

fn key_file(f: &mut Fake) -> Opened {
    let key = f.private_key();
    let name = if key.kind == "OPENSSH PRIVATE KEY" {
        f.pick(&["id_ed25519", "id_rsa"])
    } else {
        f.pick(&["server.key", "deploy_key.pem", "id_rsa", "private.pem"])
    };
    let mut lines = vec![vec![t("", format!("-----BEGIN {}-----", key.kind))]];
    lines.extend(
        key.body
            .into_iter()
            .map(|line| vec![m("", PRIVATE_KEY, line)]),
    );
    lines.push(vec![t("", format!("-----END {}-----", key.kind))]);
    (name, "keys", "Plain Text", lines)
}

/// Ordinary code: nothing to hide, but full of numbers and hashes.
fn code_file(f: &mut Fake) -> Opened {
    if f.chance(0.5) {
        ("server.ts", "src", "TypeScript", ts_code(f))
    } else {
        ("retry.rs", "src", "Rust", rust_code(f))
    }
}

fn ts_code(f: &mut Fake) -> Vec<Vec<Tok>> {
    let mut lines: Vec<Vec<Tok>> = [
        "import { createServer } from \"node:http\";",
        "import { readFile } from \"node:fs/promises\";",
        "import { logger } from \"./logger\";",
        "",
    ]
    .map(highlight)
    .into();
    lines.push(code_with(
        "const VERSION = ",
        m("str", DECOY_VERSION, f.version()),
        ";",
    ));
    lines.push(code_with(
        "const BUILD_ID = ",
        m("str", DECOY_UUID, f.uuid()),
        ";",
    ));
    lines.push(code_with(
        "const HOST = ",
        m("str", DECOY_LOCAL_IP, "127.0.0.1"),
        ";",
    ));
    lines.push(highlight("const PORT = Number(process.env.PORT ?? 8080);"));
    lines.push(vec![]);
    lines.push(vec![
        t("com", "// Read twice on a cold cache, see "),
        m("com", DECOY_HASH, f.commit()),
    ]);
    lines.extend(
        [
            "export async function loadConfig(file: string) {",
            "  const text = await readFile(file, \"utf8\");",
            "  return JSON.parse(text);",
            "}",
            "",
            "export function startServer() {",
            "  const server = createServer(async (req, res) => {",
            "    const started = Date.now();",
            "    res.setHeader(\"x-version\", VERSION);",
            "    res.end(\"ok\");",
            "    logger.info(`${req.method} ${req.url} ${Date.now() - started}ms`);",
            "  });",
            "  server.listen(PORT, HOST);",
            "  return server;",
            "}",
        ]
        .map(highlight),
    );
    lines
}

fn rust_code(f: &mut Fake) -> Vec<Vec<Tok>> {
    let mut lines: Vec<Vec<Tok>> = [
        "use std::time::Duration;",
        "",
        "/// Shown in the about box.",
    ]
    .map(highlight)
    .into();
    lines.push(code_with(
        "pub const VERSION: &str = ",
        m("str", DECOY_VERSION, f.version()),
        ";",
    ));
    lines.push(code_with(
        "const SCHEMA_ID: &str = ",
        m("str", DECOY_UUID, f.uuid()),
        ";",
    ));
    lines.push(code_with(
        "const LISTEN_ON: &str = ",
        m("str", DECOY_LOCAL_IP, "127.0.0.1"),
        ";",
    ));
    lines.push(vec![]);
    lines.extend(
        [
            "/// How long to wait before the next try: doubles each time, up to 6.4 s.",
            "pub fn retry_delay(attempt: u32) -> Duration {",
            "    Duration::from_millis(100 * 2u64.pow(attempt.min(6)))",
            "}",
            "",
            "pub struct Retry {",
            "    pub attempts: u32,",
            "    pub last_error: Option<String>,",
            "}",
            "",
            "impl Retry {",
        ]
        .map(highlight),
    );
    lines.push(vec![
        t("com", "    // Since "),
        m("com", DECOY_HASH, f.short_commit()),
        t("com", " the first try counts too."),
    ]);
    lines.extend(
        [
            "    pub fn record(&mut self, error: &str) {",
            "        self.attempts += 1;",
            "        self.last_error = Some(error.to_string());",
            "    }",
            "}",
        ]
        .map(highlight),
    );
    lines
}

// Terminal

/// What the terminal shows.
pub enum Session {
    /// Commands that print or take secrets, among harmless ones.
    Commands,
    /// Commands with a password in them, as they're typed.
    Typed,
    /// Only harmless commands.
    Build,
    /// An app's log scrolling by.
    Logs,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Shell {
    Pwsh,
    Cmd,
    Bash,
}

struct TermPalette {
    name: &'static str,
    dark: bool,
    shell: Option<Shell>,
    vars: &'static str,
}

const TERM_PALETTES: &[TermPalette] = &[
    TermPalette {
        name: "campbell",
        dark: true,
        shell: None,
        vars: "--bg:#0c0c0c;--fg:#cccccc;--cmd:#f9f1a5;--str:#3a96dd;--user:#16c60c;--path:#3b78ff;--err:#e74856;--warn:#f9f1a5;--info:#3a96dd;--dim:#767676;--tabs:#202020;--tab:#0c0c0c;--tabfg:#ffffff;--title:#202020;--titlefg:#ffffff;",
    },
    TermPalette {
        name: "powershell-blue",
        dark: true,
        shell: Some(Shell::Pwsh),
        vars: "--bg:#012456;--fg:#eeedf0;--cmd:#ffff00;--str:#00d7d7;--user:#13a10e;--path:#eeedf0;--err:#ff6b6b;--warn:#ffff00;--info:#00d7d7;--dim:#9aa5ce;--tabs:#202020;--tab:#012456;--tabfg:#ffffff;--title:#ffffff;--titlefg:#000000;",
    },
    TermPalette {
        name: "cmd",
        dark: true,
        shell: Some(Shell::Cmd),
        vars: "--bg:#000000;--fg:#c0c0c0;--cmd:#c0c0c0;--str:#c0c0c0;--user:#c0c0c0;--path:#c0c0c0;--err:#c0c0c0;--warn:#c0c0c0;--info:#c0c0c0;--dim:#c0c0c0;--tabs:#202020;--tab:#000000;--tabfg:#ffffff;--title:#ffffff;--titlefg:#000000;",
    },
    TermPalette {
        name: "one-half-light",
        dark: false,
        shell: None,
        vars: "--bg:#fafafa;--fg:#383a42;--cmd:#c18401;--str:#0184bc;--user:#50a14f;--path:#0184bc;--err:#e45649;--warn:#c18401;--info:#0184bc;--dim:#a0a1a7;--tabs:#e8e8e8;--tab:#fafafa;--tabfg:#383a42;--title:#e8e8e8;--titlefg:#383a42;",
    },
    TermPalette {
        name: "ubuntu",
        dark: true,
        shell: Some(Shell::Bash),
        vars: "--bg:#300a24;--fg:#ffffff;--cmd:#ffffff;--str:#ffffff;--user:#8ae234;--path:#729fcf;--err:#ef2929;--warn:#fce94f;--info:#729fcf;--dim:#aaaaaa;--tabs:#2b2b2b;--tab:#300a24;--tabfg:#ffffff;--title:#2b2b2b;--titlefg:#ffffff;",
    },
];

const TERM_CSS: &str = r#"
.term { background: var(--bg); color: var(--fg); }
.wt { height: 40px; flex: none; background: var(--tabs); display: flex; align-items: flex-end; padding-left: 8px; font: 12px "Segoe UI"; color: var(--tabfg); }
.wt .tab { height: 32px; width: 220px; background: var(--tab); border-radius: 8px 8px 0 0; display: flex; align-items: center; gap: 8px; padding: 0 10px; white-space: nowrap; overflow: hidden; }
.wt .tab i { width: 14px; height: 14px; border-radius: 3px; background: #3a96dd; flex: none; }
.wt .tab .x { margin-left: auto; font-size: 10px; }
.wt .btn { width: 36px; height: 32px; display: flex; align-items: center; justify-content: center; font-size: 14px; }
.wt .caption { align-self: flex-start; height: 32px; color: var(--tabfg); }
.screen { flex: 1; min-height: 0; overflow: hidden; padding: 6px 10px; font-family: var(--mono); font-size: var(--fs); line-height: var(--lh); }
.tl { width: var(--cols); white-space: break-spaces; word-break: break-all; min-height: var(--lh); }
.cmd { color: var(--cmd); } .str { color: var(--str); } .user { color: var(--user); } .path { color: var(--path); }
.err { color: var(--err); } .warn { color: var(--warn); } .info { color: var(--info); } .dim { color: var(--dim); }
.cursor { display: inline-block; width: .6em; height: 1.1em; background: var(--fg); vertical-align: text-bottom; }
"#;

/// Who is typing where, for the prompt.
pub(super) struct Prompt {
    pub(super) shell: Shell,
    user: String,
    host: String,
    project: &'static str,
}

impl Prompt {
    pub(super) fn line(&self, command: Vec<Tok>) -> Vec<Tok> {
        let mut line = match self.shell {
            Shell::Pwsh => vec![t(
                "",
                format!("PS C:\\Users\\{}\\{}> ", self.user, self.project),
            )],
            Shell::Cmd => vec![t(
                "",
                format!("C:\\Users\\{}\\{}>", self.user, self.project),
            )],
            Shell::Bash => vec![
                t("user", format!("{}@{}", self.user, self.host)),
                t("", ":"),
                t("path", format!("~/{}", self.project)),
                t("", "$ "),
            ],
        };
        line.extend(command);
        line
    }

    pub(super) fn run(&self, program: &'static str, args: impl Into<String>) -> Vec<Tok> {
        self.line(vec![t("cmd", program), t("", args)])
    }
}

type Block = fn(&mut Fake, &Prompt) -> Vec<Vec<Tok>>;

const SENSITIVE_BLOCKS: &[Block] = &[
    set_key,
    curl_token,
    connect_db,
    ssh,
    ping,
    ipconfig,
    git_remote,
    cat_env,
    docker_run,
    commands::wifi_key,
    commands::kubectl_secret,
    commands::aws_keys,
    commands::git_diff,
    commands::typed_password,
    commands::environment,
    commands::print_token,
    commands::one_line_answer,
];
const HARMLESS_BLOCKS: &[Block] = &[
    git_status,
    git_log,
    cargo_build,
    npm_install,
    versions,
    run_tests,
    list_files,
];

pub fn terminal(f: &mut Fake, session: Session) -> Page {
    let palette = &TERM_PALETTES[f.below(TERM_PALETTES.len())];
    let shell = palette
        .shell
        .unwrap_or_else(|| f.pick(&[Shell::Pwsh, Shell::Pwsh, Shell::Bash, Shell::Cmd]));
    let font = f.pick(&[
        "Cascadia Mono",
        "Cascadia Mono",
        "Consolas",
        "Lucida Console",
        "Cascadia Code",
    ]);
    let font_px: f32 = f.pick(&[13.0, 14.0, 14.0, 15.0, 16.0]);
    let line_px = (font_px * 1.25).round();
    let prompt = Prompt {
        shell,
        user: f.username(),
        host: f.hostname(),
        project: f.project(),
    };

    let mut lines: Vec<Vec<Tok>> = Vec::new();
    match session {
        Session::Commands | Session::Build => {
            let mut blocks: Vec<Block> = Vec::new();
            if matches!(session, Session::Commands) {
                let mut sensitive = SENSITIVE_BLOCKS.to_vec();
                f.shuffle(&mut sensitive);
                blocks.extend(&sensitive[..f.between(2, 4)]);
            }
            let mut harmless = HARMLESS_BLOCKS.to_vec();
            f.shuffle(&mut harmless);
            let harmless_count = if blocks.is_empty() {
                f.between(3, 5)
            } else {
                f.between(0, 2)
            };
            blocks.extend(&harmless[..harmless_count]);
            f.shuffle(&mut blocks);
            for block in blocks {
                lines.extend(block(f, &prompt));
            }
        }
        Session::Typed => {
            let commands = lines::commands(f, shell).into_iter();
            lines.extend(commands.map(|command| prompt.line(command)));
        }
        Session::Logs => lines.extend(tail_log(f, &prompt)),
    }

    let windows_terminal = f.chance(0.6);
    let chrome_px = if windows_terminal { 40.0 } else { 32.0 };
    // A terminal breaks what's longer than its rows, wherever that falls. A
    // quarter are wide enough for everything they show, or as wide as fits.
    let longest = lines.iter().map(|l| width_in_chars(l)).max().unwrap_or(0);
    let columns = if f.chance(0.25) {
        longest.clamp(80, (1760.0 / (font_px * MONO_ADVANCE)) as usize)
    } else {
        f.pick(&[80, 100, 120, 120, 120, 150])
    };
    let width = columns as f32 * font_px * MONO_ADVANCE + 40.0;
    let needed: usize = lines
        .iter()
        .map(|l| width_in_chars(l).div_ceil(columns).max(1))
        .sum();
    let rows = f.between(22, 40).max(needed.min(44));
    let height = chrome_px + 12.0 + rows as f32 * line_px;
    let size = (round_up(width), round_up(height));

    let mut marks = Marks::default();
    let mut screen = String::new();
    for line in &lines {
        screen += &format!(r#"<div class="tl">{}</div>"#, render(line, &mut marks));
    }
    // The prompt waiting for the next command.
    if !matches!(session, Session::Logs) {
        screen += &format!(
            r#"<div class="tl">{}<span class="cursor"></span></div>"#,
            render(&prompt.line(vec![]), &mut marks)
        );
    }

    let title = match shell {
        Shell::Pwsh => "Windows PowerShell".to_string(),
        Shell::Cmd => "Command Prompt".to_string(),
        Shell::Bash => format!("{}@{}: ~/{}", prompt.user, prompt.host, prompt.project),
    };
    let mut body = String::from(r#"<div class="app term">"#);
    if windows_terminal {
        body += &format!(
            r#"<div class="wt"><div class="tab"><i></i>{}<span class="x">✕</span></div><div class="btn">+</div><div class="btn">⌄</div>{CAPTION}</div>"#,
            esc(&title)
        );
    } else {
        body += &title_bar(&esc(&title));
    }
    body += &format!(r#"<div class="screen">{screen}</div></div>"#);

    let style = format!(
        ":root{{{}--mono:\"{font}\";--fs:{font_px}px;--lh:{line_px}px;--cols:{columns}ch;}}{TERM_CSS}",
        palette.vars
    );
    let look = Look {
        app: "terminal",
        theme: if palette.dark { "dark" } else { "light" },
        palette: palette.name,
        font,
        font_px,
    };
    finish(look, size, &style, &body, marks)
}

fn set_key(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let key = f.api_key();
    let label = key_label(&key);
    let command = match p.shell {
        Shell::Pwsh => vec![
            t("user", format!("$env:{}", key.name)),
            t("", " = "),
            t("str", "\""),
            m("str", label, key.value.clone()),
            t("str", "\""),
        ],
        Shell::Cmd => vec![
            t("cmd", "set"),
            t("", format!(" {}=", key.name)),
            m("", label, key.value.clone()),
        ],
        Shell::Bash => vec![
            t("cmd", "export"),
            t("", format!(" {}=", key.name)),
            m("", label, key.value.clone()),
        ],
    };
    let mut lines = vec![p.line(command)];
    if f.chance(0.5) {
        let variable = match p.shell {
            Shell::Pwsh => format!("$env:{}", key.name),
            Shell::Cmd => format!("%{}%", key.name),
            Shell::Bash => format!("${}", key.name),
        };
        lines.push(p.run("echo", format!(" {variable}")));
        lines.push(vec![m("", label, key.value)]);
    }
    lines
}

fn curl_token(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let program = if p.shell == Shell::Bash {
        "curl"
    } else {
        "curl.exe"
    };
    let command = vec![
        t("cmd", program),
        t("", " -s -H "),
        t("str", "\"Authorization: Bearer "),
        m("str", JWT, f.jwt()),
        t("str", "\""),
        t("", format!(" https://api.{}/v1/me", f.domain())),
    ];
    let name = f.person();
    let email = f.email_for(&name);
    let output = vec![
        t(
            "",
            format!(
                "{{\"id\":\"usr_{}\",\"name\":\"{name}\",\"email\":\"",
                f.hex(10)
            ),
        ),
        m("", EMAIL, email),
        t("", "\",\"phone\":\""),
        m("", PHONE, f.phone()),
        t("", "\",\"plan\":\"team\"}"),
    ];
    vec![p.line(command), output]
}

fn connect_db(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    if p.shell == Shell::Cmd || f.chance(0.3) {
        let connection = f.between(10, 9999);
        vec![
            p.line(vec![
                t("cmd", "mysql"),
                t("", " -h "),
                m("", IP, f.private_ip()),
                t("", " -u root -p"),
                m("", PASSWORD, f.password()),
                t("", " billing"),
            ]),
            vec![t(
                "warn",
                "mysql: [Warning] Using a password on the command line interface can be insecure.",
            )],
            vec![t(
                "",
                "Welcome to the MySQL monitor.  Commands end with ; or \\g.",
            )],
            vec![t("", format!("Your MySQL connection id is {connection}"))],
            vec![],
            vec![t("", "mysql> ")],
        ]
    } else {
        vec![
            p.line(vec![
                t("cmd", "psql"),
                t("", " "),
                t("str", "\""),
                m("str", DB_URL, f.postgres_url()),
                t("str", "\""),
            ]),
            vec![t("", "psql (16.4)")],
            vec![t(
                "",
                "SSL connection (protocol: TLSv1.3, cipher: TLS_AES_256_GCM_SHA384, compression: off)",
            )],
            vec![t("", "Type \"help\" for help.")],
            vec![],
            vec![t("", "billing=> ")],
        ]
    }
}

fn ssh(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let ip = f.public_ip();
    let user = f.pick(&["deploy", "admin", "ubuntu", "root"]);
    vec![
        p.line(vec![
            t("cmd", "ssh"),
            t("", format!(" {user}@")),
            m("", IP, ip.clone()),
        ]),
        vec![
            t("", format!("{user}@")),
            m("", IP, ip),
            t("", "'s password: "),
        ],
        vec![t(
            "",
            "Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-49-generic x86_64)",
        )],
        vec![],
        vec![
            t("", "Last login: Tue Mar 10 09:12:44 2026 from "),
            m("", IP, f.public_ip()),
        ],
        vec![
            t("user", format!("{user}@web-01")),
            t("", ":"),
            t("path", "~"),
            t("", "$ "),
        ],
    ]
}

fn ping(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let ip = f.ip();
    let mut lines = Vec::new();
    if p.shell == Shell::Bash {
        lines.push(p.line(vec![
            t("cmd", "ping"),
            t("", " -c 3 "),
            m("", IP, ip.clone()),
        ]));
        lines.push(vec![
            t("", "PING "),
            m("", IP, ip.clone()),
            t("", " ("),
            m("", IP, ip.clone()),
            t("", ") 56(84) bytes of data."),
        ]);
        for seq in 1..=3 {
            let time = format!("{}.{}", f.between(8, 40), f.below(10));
            lines.push(vec![
                t("", "64 bytes from "),
                m("", IP, ip.clone()),
                t("", format!(": icmp_seq={seq} ttl=54 time={time} ms")),
            ]);
        }
    } else {
        lines.push(p.line(vec![t("cmd", "ping"), t("", " "), m("", IP, ip.clone())]));
        lines.push(vec![]);
        lines.push(vec![
            t("", "Pinging "),
            m("", IP, ip.clone()),
            t("", " with 32 bytes of data:"),
        ]);
        for _ in 0..4 {
            let time = f.between(8, 40);
            lines.push(vec![
                t("", "Reply from "),
                m("", IP, ip.clone()),
                t("", format!(": bytes=32 time={time}ms TTL=54")),
            ]);
        }
        lines.push(vec![]);
        lines.push(vec![
            t("", "Ping statistics for "),
            m("", IP, ip),
            t("", ":"),
        ]);
        lines.push(vec![t(
            "",
            "    Packets: Sent = 4, Received = 4, Lost = 0 (0% loss),",
        )]);
    }
    lines
}

fn ipconfig(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let ip = f.private_ip();
    let gateway = format!("{}.1", ip.rsplit_once('.').map_or("10.0.0", |(net, _)| net));
    if p.shell == Shell::Bash {
        return vec![
            p.run("ip", " -4 addr show eth0"),
            vec![t(
                "",
                "2: eth0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500 qdisc mq state UP group default qlen 1000",
            )],
            vec![
                t("", "    inet "),
                m("", IP, ip),
                t("", "/20 scope global eth0"),
            ],
            vec![t("", "       valid_lft forever preferred_lft forever")],
            p.run("ip", " route"),
            vec![
                t("", "default via "),
                m("", IP, gateway),
                t("", " dev eth0 proto kernel"),
            ],
        ];
    }
    let link_local = format!("fe80::{}:{}:{}:{}", f.hex(4), f.hex(4), f.hex(4), f.hex(4));
    vec![
        p.run("ipconfig", ""),
        vec![],
        vec![t("", "Windows IP Configuration")],
        vec![],
        vec![],
        vec![t("", "Ethernet adapter Ethernet:")],
        vec![],
        vec![t("", "   Connection-specific DNS Suffix  . : lan")],
        vec![
            t("", "   Link-local IPv6 Address . . . . . : "),
            m("", IP, link_local),
            t("", "%12"),
        ],
        vec![
            t("", "   IPv4 Address. . . . . . . . . . . : "),
            m("", IP, ip),
        ],
        vec![
            t("", "   Subnet Mask . . . . . . . . . . . : "),
            m("", DECOY_NETMASK, "255.255.255.0"),
        ],
        vec![
            t("", "   Default Gateway . . . . . . . . . : "),
            m("", IP, gateway),
        ],
    ]
}

fn git_remote(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let token = f.github_token();
    let owner = f.word();
    let remote = |kind: &str| {
        vec![
            t("", format!("origin  https://{}:", p.user)),
            m("", API_KEY, token.clone()),
            t(
                "",
                format!("@github.com/{owner}/{}.git ({kind})", p.project),
            ),
        ]
    };
    vec![
        p.run("git", " remote -v"),
        remote("fetch"),
        remote("push"),
        p.run("git", " config user.email"),
        vec![m("", EMAIL, f.email())],
    ]
}

fn cat_env(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let program = match p.shell {
        Shell::Pwsh => "Get-Content",
        Shell::Cmd => "type",
        Shell::Bash => "cat",
    };
    let mut lines = vec![
        p.run(program, " .env"),
        vec![t("", "NODE_ENV=production")],
        vec![t("", "DATABASE_URL="), m("", DB_URL, f.db_url())],
    ];
    for _ in 0..f.between(1, 3) {
        let key = f.api_key();
        lines.push(vec![
            t("", format!("{}=", key.name)),
            m("", key_label(&key), key.value),
        ]);
    }
    if f.chance(0.5) {
        lines.push(vec![t("", "ADMIN_EMAIL="), m("", EMAIL, f.email())]);
    }
    if f.chance(0.5) {
        lines.push(vec![t("", "SMTP_PASSWORD="), m("", PASSWORD, f.password())]);
    }
    lines
}

fn docker_run(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    vec![
        p.line(vec![
            t("cmd", "docker"),
            t("", " run -d -e POSTGRES_PASSWORD="),
            m("", PASSWORD, f.password()),
            t("", " -p 5432:5432 postgres:16.4"),
        ]),
        vec![m("", DECOY_HASH, f.hex(64))],
    ]
}

fn git_status(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let files = [
        "src/server.ts",
        "src/db.ts",
        "README.md",
        "package.json",
        "src/routes/orders.ts",
    ];
    let mut lines = vec![
        p.run("git", " status"),
        vec![t("", "On branch main")],
        vec![t("", "Your branch is up to date with 'origin/main'.")],
        vec![],
        vec![t("", "Changes not staged for commit:")],
        vec![t(
            "",
            "  (use \"git add <file>...\" to update what will be committed)",
        )],
    ];
    for file in &files[..f.between(1, 3)] {
        lines.push(vec![t("err", format!("        modified:   {file}"))]);
    }
    lines.push(vec![]);
    lines
}

fn git_log(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let messages = [
        "Fix retry delay on cold start",
        "Add order export",
        "Bump dependencies",
        "Handle empty carts",
        "Log slow queries",
    ];
    let mut lines = vec![p.run("git", " log --oneline -5")];
    for message in messages {
        lines.push(vec![
            m("warn", DECOY_HASH, f.short_commit()),
            t("", format!(" {message}")),
        ]);
    }
    lines
}

fn cargo_build(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let crates = [
        ("serde", "1.0.219"),
        ("tokio", "1.44.2"),
        ("anyhow", "1.0.98"),
        ("image", "0.25.6"),
        ("clap", "4.5.37"),
    ];
    let mut lines = vec![p.run("cargo", " build --release")];
    for (name, version) in crates {
        lines.push(vec![
            t("user", "   Compiling"),
            t("", format!(" {name} v{version}")),
        ]);
    }
    let seconds = format!("{}.{:02}", f.between(8, 90), f.below(100));
    lines.push(vec![
        t("user", "    Finished"),
        t(
            "",
            format!(" `release` profile [optimized] target(s) in {seconds}s"),
        ),
    ]);
    lines
}

fn npm_install(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let added = f.between(80, 900);
    let seconds = f.between(3, 40);
    let funding = f.between(10, 120);
    vec![
        p.run("npm", " install"),
        vec![],
        vec![t(
            "",
            format!(
                "added {added} packages, and audited {} packages in {seconds}s",
                added + 1
            ),
        )],
        vec![],
        vec![t("", format!("{funding} packages are looking for funding"))],
        vec![t("", "  run `npm fund` for details")],
        vec![],
        vec![t("", "found "), t("user", "0"), t("", " vulnerabilities")],
    ]
}

fn versions(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let node = format!("v{}.{}.{}", f.between(18, 24), f.below(20), f.below(10));
    let python = format!("Python 3.{}.{}", f.between(10, 13), f.below(10));
    let mut lines = vec![
        p.run("node", " -v"),
        vec![t("", node)],
        p.run("python", " --version"),
        vec![t("", python)],
    ];
    if p.shell != Shell::Bash {
        let build = format!("10.0.26100.{}", f.between(1000, 4000));
        lines.push(p.run("cmd", " /c ver"));
        lines.push(vec![]);
        lines.push(vec![
            t("", "Microsoft Windows [Version "),
            m("", DECOY_VERSION, build),
            t("", "]"),
        ]);
    }
    lines
}

fn run_tests(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let dots = ".".repeat(f.between(20, 60));
    let passed = f.between(12, 400);
    let seconds = format!("{}.{:02}", f.between(1, 30), f.below(100));
    vec![
        p.run("pytest", " -q"),
        vec![t("", format!("{dots} [100%]"))],
        vec![
            t("user", format!("{passed} passed")),
            t("", format!(" in {seconds}s")),
        ],
    ]
}

fn list_files(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let entries = [
        ("src", None),
        ("tests", None),
        (".env.example", Some(412)),
        ("package.json", Some(1830)),
        ("README.md", Some(5214)),
        ("tsconfig.json", Some(377)),
    ];
    let day = f.between(1, 28);
    let mut lines = Vec::new();
    match p.shell {
        Shell::Bash => {
            lines.push(p.run("ls", " -la"));
            lines.push(vec![t("", format!("total {}", f.between(20, 90)))]);
            for (name, size) in entries {
                let (mode, size) = match size {
                    Some(size) => ("-rw-r--r--", size),
                    None => ("drwxr-xr-x", 4096),
                };
                lines.push(vec![t(
                    "",
                    format!(
                        "{mode} 1 {0} {0} {size:>6} Mar {day:>2} 09:21 {name}",
                        p.user
                    ),
                )]);
            }
        }
        Shell::Pwsh => {
            lines.push(p.run("Get-ChildItem", ""));
            lines.push(vec![]);
            lines.push(vec![t(
                "",
                format!("    Directory: C:\\Users\\{}\\{}", p.user, p.project),
            )]);
            lines.push(vec![]);
            lines.push(vec![t(
                "info",
                "Mode                 LastWriteTime         Length Name",
            )]);
            lines.push(vec![t(
                "info",
                "----                 -------------         ------ ----",
            )]);
            for (name, size) in entries {
                let (mode, size) = match size {
                    Some(size) => ("-a---", size.to_string()),
                    None => ("d----", String::new()),
                };
                lines.push(vec![t(
                    "",
                    format!("{mode}          3/{day:>2}/2026  9:21 AM {size:>14} {name}"),
                )]);
            }
        }
        Shell::Cmd => {
            lines.push(p.run("dir", ""));
            lines.push(vec![t("", " Volume in drive C has no label.")]);
            lines.push(vec![]);
            lines.push(vec![t(
                "",
                format!(" Directory of C:\\Users\\{}\\{}", p.user, p.project),
            )]);
            lines.push(vec![]);
            for (name, size) in entries {
                let size = match size {
                    Some(size) => format!("{size:>14}"),
                    None => format!("{:<14}", "<DIR>"),
                };
                lines.push(vec![t(
                    "",
                    format!("03/{day:02}/2026  09:21 AM    {size} {name}"),
                )]);
            }
        }
    }
    lines
}

fn tail_log(f: &mut Fake, p: &Prompt) -> Vec<Vec<Tok>> {
    let mut lines = vec![match p.shell {
        Shell::Pwsh => p.run("Get-Content", " logs\\app.log -Wait -Tail 30"),
        Shell::Cmd => p.run("type", " logs\\app.log"),
        Shell::Bash => p.run("tail", " -f logs/app.log"),
    }];
    for _ in 0..f.between(18, 34) {
        lines.push(log_line(f));
    }
    lines
}

fn log_line(f: &mut Fake) -> Vec<Tok> {
    let mut line = vec![m("dim", DECOY_TIMESTAMP, f.timestamp()), t("", " ")];
    let level = |line: &mut Vec<Tok>, name: &'static str, class: &'static str| {
        line.push(t(class, format!("{name:<5}")));
        line.push(t("", " "));
    };
    match f.below(12) {
        0..=2 => {
            level(&mut line, "INFO", "info");
            let path = f.pick(&["/api/v1/orders", "/api/v1/cart", "/api/v1/me", "/health"]);
            let ms = f.between(3, 900);
            line.push(t("", format!("[http] GET {path} 200 {ms}ms ip=")));
            line.push(m("", IP, f.ip()));
            line.push(t("", " user="));
            line.push(m("", EMAIL, f.email()));
        }
        3 => {
            level(&mut line, "DEBUG", "dim");
            line.push(t("", "[auth] Authorization: Bearer "));
            line.push(m("", JWT, f.jwt()));
        }
        4 => {
            level(&mut line, "WARN", "warn");
            let attempt = f.between(2, 5);
            line.push(t("", format!("[db] retry {attempt}/5 url=")));
            line.push(m("", DB_URL, f.db_url()));
        }
        5 => {
            level(&mut line, "ERROR", "err");
            line.push(t("", "[payments] charge failed card="));
            let digits: String = f.card().chars().filter(char::is_ascii_digit).collect();
            line.push(m("", CARD, digits));
            line.push(t("", " code=card_declined"));
        }
        6 => {
            level(&mut line, "INFO", "info");
            line.push(t("", "[mail] receipt sent to "));
            line.push(m("", EMAIL, f.email()));
        }
        7 => {
            level(&mut line, "INFO", "info");
            line.push(t("", "[sms] sign-in code sent to "));
            line.push(m("", PHONE, f.phone()));
        }
        8 => {
            level(&mut line, "INFO", "info");
            let seconds = format!("{}.{:02}", f.below(10), f.below(100));
            line.push(t("", "[worker] job "));
            line.push(m("", DECOY_UUID, f.uuid()));
            line.push(t("", format!(" done in {seconds}s")));
        }
        9 => {
            level(&mut line, "DEBUG", "dim");
            line.push(t("", "[config] loaded release "));
            line.push(m("", DECOY_VERSION, f.version()));
        }
        10 => {
            level(&mut line, "WARN", "warn");
            line.push(t("", "[auth] failed sign-in for "));
            line.push(m("", EMAIL, f.email()));
            line.push(t("", " from "));
            line.push(m("", IP, f.public_ip()));
        }
        _ => {
            level(&mut line, "INFO", "info");
            let ms = f.between(40, 400);
            line.push(t("", format!("[http] POST /api/v1/login 200 {ms}ms ip=")));
            line.push(m("", IP, f.ip()));
            line.push(t("", " req="));
            line.push(m("", DECOY_UUID, f.uuid()));
        }
    }
    line
}

// Plain text editor

const NOTEPAD_PALETTES: &[Palette] = &[
    Palette {
        name: "light",
        dark: false,
        vars: "--bg:#ffffff;--fg:#000000;--tabs:#f3f3f3;--tab:#ffffff;--tabfg:#1a1a1a;--menufg:#1a1a1a;--status:#f3f3f3;--statusfg:#5c5c5c;--border:#e5e5e5;--title:#f3f3f3;--titlefg:#1a1a1a;",
    },
    Palette {
        name: "dark",
        dark: true,
        vars: "--bg:#272727;--fg:#ffffff;--tabs:#202020;--tab:#272727;--tabfg:#ffffff;--menufg:#ffffff;--status:#202020;--statusfg:#c5c5c5;--border:#3a3a3a;--title:#202020;--titlefg:#ffffff;",
    },
];

const NOTEPAD_CSS: &str = r#"
.np { background: var(--bg); color: var(--fg); }
.np-tabs { height: 40px; flex: none; background: var(--tabs); display: flex; align-items: flex-end; padding-left: 8px; font: 12px "Segoe UI"; color: var(--tabfg); }
.np-tab { height: 32px; width: 200px; background: var(--tab); border-radius: 8px 8px 0 0; display: flex; align-items: center; gap: 8px; padding: 0 12px; white-space: nowrap; overflow: hidden; }
.np-tab i { width: 14px; height: 16px; border: 1.5px solid var(--tabfg); border-radius: 2px; flex: none; }
.np-tab .x { margin-left: auto; font-size: 10px; }
.np-tabs .plus { width: 36px; height: 32px; display: flex; align-items: center; justify-content: center; font-size: 16px; }
.np-tabs .caption { align-self: flex-start; height: 32px; }
.np-menu { height: 34px; flex: none; display: flex; gap: 22px; align-items: center; padding: 0 16px; font: 13px "Segoe UI"; color: var(--menufg); border-bottom: 1px solid var(--border); }
.np-menu .gear { margin-left: auto; }
.np-text { flex: 1; min-height: 0; overflow: hidden; padding: 6px 10px; font-family: var(--mono); font-size: var(--fs); line-height: var(--lh); }
.np-text div { white-space: pre; min-height: var(--lh); }
.np-text.wrap div { white-space: pre-wrap; overflow-wrap: anywhere; }
.np-status { height: 26px; flex: none; display: flex; align-items: center; gap: 0; padding: 0 8px; background: var(--status); color: var(--statusfg); font: 12px "Segoe UI"; white-space: nowrap; }
.np-status span { padding: 0 14px; border-right: 1px solid var(--border); }
.np-status .r { margin-left: auto; border-left: 1px solid var(--border); }
"#;

pub(super) fn notepad(f: &mut Fake, about: About) -> Page {
    let palette = &NOTEPAD_PALETTES[f.below(NOTEPAD_PALETTES.len())];
    let font = f.pick(&[
        "Consolas",
        "Consolas",
        "Consolas",
        "Lucida Console",
        "Courier New",
        "Segoe UI",
        "Cascadia Mono",
    ]);
    // 10, 11, 12 and 14 point.
    let font_px: f32 = f.pick(&[13.33, 14.67, 14.67, 14.67, 16.0, 18.67]);
    let line_px = (font_px * 1.32).round();

    let mut blocks = match about {
        About::Secrets => secret_notes(f),
        About::Logins => {
            let messages = lines::messages(f).into_iter();
            messages.map(|line| vec![line]).collect()
        }
        About::Nothing => harmless_notes(f),
    };
    f.shuffle(&mut blocks);
    if about != About::Logins {
        blocks.truncate(f.between(3, 5));
    }
    let mut lines: Vec<Vec<Tok>> = Vec::new();
    if f.chance(0.5) {
        let heading = f.pick(&["misc", "keep", "notes", "stuff to remember", "IMPORTANT"]);
        lines.push(vec![t("", heading)]);
        lines.push(vec![]);
    }
    for block in blocks {
        lines.extend(block);
        lines.push(vec![]);
    }

    let snip = f.chance(0.3);
    let wrap = f.chance(0.6);
    let longest = lines.iter().map(|l| width_in_chars(l)).max().unwrap_or(0) as f32;
    let width = if wrap {
        f.pick(&[420.0, 560.0, 700.0, 900.0])
    } else {
        (longest * font_px * MONO_ADVANCE + 60.0).max(if snip {
            480.0
        } else {
            f.pick(&[800.0, 960.0, 1100.0])
        })
    };
    let chrome = if snip { 0.0 } else { 40.0 + 34.0 + 26.0 };
    let extra = f.between(0, 8) + if wrap { 4 } else { 0 };
    let height = chrome + 12.0 + (lines.len() + extra) as f32 * line_px;
    let size = (round_up(width.min(1600.0)), round_up(height.max(240.0)));

    let mut marks = Marks::default();
    let text: String = lines
        .iter()
        .map(|line| format!("<div>{}</div>", render(line, &mut marks)))
        .collect();
    let file = f.pick(&[
        "notes.txt",
        "passwords.txt",
        "todo.txt",
        "Untitled",
        "server.txt",
    ]);
    let characters: usize = lines.iter().map(|l| width_in_chars(l) + 2).sum();
    let mut body = String::from(r#"<div class="app np">"#);
    if !snip {
        body += &format!(
            r#"<div class="np-tabs"><div class="np-tab"><i></i>{file}<span class="x">✕</span></div><div class="plus">+</div>{CAPTION}</div><div class="np-menu"><span>File</span><span>Edit</span><span>View</span><span class="gear">⚙</span></div>"#
        );
    }
    let wrap = if wrap { " wrap" } else { "" };
    body += &format!(r#"<div class="np-text{wrap}">{text}</div>"#);
    if !snip {
        body += &format!(
            r#"<div class="np-status"><span>Ln {}, Col {}</span><span>{characters} characters</span><span class="r">100%</span><span>Windows (CRLF)</span><span>UTF-8</span></div>"#,
            f.between(1, lines.len().max(1)),
            f.between(1, 30)
        );
    }
    body += "</div>";

    let style = format!(
        ":root{{{}--mono:\"{font}\";--fs:{font_px}px;--lh:{line_px}px;}}{NOTEPAD_CSS}",
        palette.vars
    );
    let look = Look {
        app: "notepad",
        theme: palette.theme(),
        palette: palette.name,
        font,
        font_px,
    };
    finish(look, size, &style, &body, marks)
}

fn secret_notes(f: &mut Fake) -> Vec<Vec<Vec<Tok>>> {
    let wifi = format!("wifi {}-5G", f.word());
    let (a, b) = (f.person(), f.person());
    let b_email = f.email_for(&b);
    let key = f.api_key();
    vec![
        vec![
            vec![t("", wifi)],
            vec![t("", "pw: "), m("", PASSWORD, f.password())],
        ],
        vec![
            vec![t("", format!("{a}  ")), m("", PHONE, f.phone())],
            vec![t("", format!("{b}  ")), m("", EMAIL, b_email)],
        ],
        vec![vec![t("", "prod db")], vec![m("", DB_URL, f.db_url())]],
        vec![vec![
            t("", "card for ads "),
            m("", CARD, f.card()),
            t("", format!(" exp {} cvc {}", f.expiry(), f.digits(3))),
        ]],
        vec![vec![
            t("", "router admin "),
            m("", IP, f.private_ip()),
            t("", " / "),
            m("", PASSWORD, f.password()),
        ]],
        vec![
            vec![t("", format!("{} (staging):", key.name.to_lowercase()))],
            vec![m("", key_label(&key), key.value)],
        ],
        vec![vec![
            t("", "server "),
            m("", IP, f.public_ip()),
            t("", "  user root  pass "),
            m("", PASSWORD, f.password()),
        ]],
        vec![
            vec![t("", "aws")],
            vec![t("", "id "), m("", API_KEY, f.aws_key_id())],
            vec![t("", "secret "), m("", ENV_SECRET, f.aws_secret())],
        ],
    ]
}

fn harmless_notes(f: &mut Fake) -> Vec<Vec<Vec<Tok>>> {
    let review = f.between(1000, 9999);
    vec![
        vec![
            vec![t("", "TODO")],
            vec![t("", format!("- renew domain before {}", f.date()))],
            vec![
                t("", "- send invoice "),
                m("", DECOY_NUMBER, f.order_number()),
            ],
            vec![t("", format!("- review PR #{review}"))],
            vec![t("", "- book flights")],
        ],
        vec![
            vec![t("", format!("meeting {} {}", f.date(), f.clock()))],
            vec![
                t("", "- release "),
                m("", DECOY_VERSION, f.version()),
                t("", " planned"),
            ],
            vec![t("", "- move standup to 9:30")],
        ],
        vec![vec![t("", "groceries: milk, eggs, coffee, rice, lemons")]],
        vec![
            vec![
                t("", "build "),
                m("", DECOY_HASH, f.short_commit()),
                t("", " ok on test rig"),
            ],
            vec![t("", "ticket "), m("", DECOY_NUMBER, f.digits(8))],
        ],
        vec![
            vec![t("", "books")],
            vec![t("", "- The Pragmatic Programmer")],
            vec![t("", "- Designing Data-Intensive Applications")],
        ],
    ]
}
