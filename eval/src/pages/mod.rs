//! Page templates for generated test screenshots: screens styled like
//! everyday Windows apps, filled with made-up values. Every sensitive value,
//! and every look-alike that must be left alone, sits in a marked span so the
//! renderer can report where it ended up.

mod code;
mod commands;
mod files;
mod lines;
mod office;
mod tools;

use crate::fake::{Fake, Key};

const EMAIL: &str = "private_email";
const PHONE: &str = "private_phone";
const CARD: &str = "card_number";
const IP: &str = "ip_address";
/// A key or token in a format that gives it away.
const API_KEY: &str = "api_key";
/// A secret with no telling format, found only by the name it's assigned to.
const ENV_SECRET: &str = "env_secret";
const PASSWORD: &str = "password";
const DB_URL: &str = "db_url";
const JWT: &str = "jwt";
const PRIVATE_KEY: &str = "private_key";

/// What v0.1 has to find on generated pages.
pub const LABELS: &[&str] = &[
    EMAIL,
    PHONE,
    CARD,
    IP,
    API_KEY,
    ENV_SECRET,
    PASSWORD,
    DB_URL,
    JWT,
    PRIVATE_KEY,
];

/// Labels of look-alikes that must be left alone start with this.
pub const DECOY: &str = "decoy_";
const DECOY_VERSION: &str = "decoy_version";
const DECOY_UUID: &str = "decoy_uuid";
const DECOY_HASH: &str = "decoy_hash";
const DECOY_PUBLIC_KEY: &str = "decoy_public_key";
const DECOY_MASKED: &str = "decoy_masked";
const DECOY_NUMBER: &str = "decoy_number";
const DECOY_LOCAL_IP: &str = "decoy_local_ip";
const DECOY_NETMASK: &str = "decoy_netmask";
const DECOY_TIMESTAMP: &str = "decoy_timestamp";

/// Templates in the order the generator cycles through them. The common
/// cases appear more than once; the last ones (`HARMLESS`) have nothing
/// sensitive on them, to count false alarms.
pub const TEMPLATES: &[&str] = &[
    "editor_env",
    "terminal",
    "mail",
    "chat",
    "editor_config",
    "notepad",
    "form",
    "logs",
    "editor_env",
    "console",
    "spreadsheet",
    "terminal",
    "editor_key",
    "mail",
    "chat",
    "wiki_logins",
    "api_client",
    "terminal",
    "database",
    "devtools",
    "editor_config",
    "router",
    "build_log",
    "key_dialog",
    "password_manager",
    "invite",
    "terminal",
    "terminal_typed",
    "editor_source",
    "chat_logins",
    "terminal_typed",
    "editor_source",
    "notepad_logins",
    "editor_code",
    "terminal_build",
    "notepad_todo",
    "chat_casual",
    "spreadsheet_budget",
    "settings",
    "access_report",
    "editor_lock",
];
/// How many of the templates, from the end, have nothing sensitive on them.
#[cfg(test)]
const HARMLESS: usize = 8;

pub fn build(template: &'static str, f: &mut Fake) -> Page {
    let mut page = match template {
        "editor_env" => code::editor(f, code::File::Env),
        "editor_config" => code::editor(f, code::File::Config),
        "editor_key" => code::editor(f, code::File::Key),
        "editor_source" => code::editor(f, code::File::Source),
        "editor_code" => code::editor(f, code::File::Code),
        "editor_lock" => code::editor(f, code::File::Lock),
        "terminal" => code::terminal(f, code::Session::Commands),
        "terminal_typed" => code::terminal(f, code::Session::Typed),
        "terminal_build" => code::terminal(f, code::Session::Build),
        "logs" => code::terminal(f, code::Session::Logs),
        "notepad" => code::notepad(f, About::Secrets),
        "notepad_logins" => code::notepad(f, About::Logins),
        "notepad_todo" => code::notepad(f, About::Nothing),
        "mail" => office::mail(f),
        "chat" => office::chat(f, About::Secrets),
        "chat_logins" => office::chat(f, About::Logins),
        "chat_casual" => office::chat(f, About::Nothing),
        "form" => office::form(f),
        "console" => office::console(f),
        "spreadsheet" => office::spreadsheet(f, true),
        "spreadsheet_budget" => office::spreadsheet(f, false),
        "settings" => office::settings(f),
        "wiki_logins" => tools::logins(f),
        "access_report" => tools::access_report(f),
        "api_client" => tools::api_client(f),
        "database" => tools::database(f),
        "devtools" => tools::devtools(f),
        "router" => tools::router(f),
        "build_log" => tools::build_log(f),
        "key_dialog" => tools::key_dialog(f),
        "password_manager" => tools::password_manager(f),
        "invite" => tools::invite(f),
        other => panic!("no page template called {other}"),
    };
    page.template = template;
    page
}

/// What notes and messages are about.
#[derive(Clone, Copy, PartialEq)]
enum About {
    /// Keys, cards, phone numbers and other things to hide.
    Secrets,
    /// Passwords and links that let someone in, in many wordings.
    Logins,
    /// Nothing to hide.
    Nothing,
}

/// One page, ready to render.
pub struct Page {
    pub template: &'static str,
    pub look: Look,
    pub width: u32,
    pub height: u32,
    /// What each `data-i` index on the page stands for.
    pub marked: Vec<Marked>,
    pub html: String,
}

/// How a page looks, recorded with each screenshot so results can be split by it.
pub struct Look {
    pub app: &'static str,
    pub theme: &'static str,
    pub palette: &'static str,
    pub font: &'static str,
    pub font_px: f32,
}

pub struct Marked {
    pub label: &'static str,
    pub text: String,
}

/// Marked spans, numbered in the order they were made.
#[derive(Default)]
struct Marks(Vec<Marked>);

impl Marks {
    fn mark(&mut self, label: &'static str, text: &str) -> String {
        self.mark_class(label, "", text)
    }

    fn mark_class(&mut self, label: &'static str, class: &str, text: &str) -> String {
        let i = self.0.len();
        self.0.push(Marked {
            label,
            text: text.to_string(),
        });
        format!(
            r#"<span class="m {class}" data-i="{i}">{}</span>"#,
            esc(text)
        )
    }
}

impl Marks {
    /// A marked value whose digits and signs have colors of their own, as
    /// password managers show them.
    fn mark_colored(&mut self, label: &'static str, text: &str) -> String {
        let i = self.0.len();
        self.0.push(Marked {
            label,
            text: text.to_string(),
        });
        let chars: String = text
            .chars()
            .map(|c| match c {
                '0'..='9' => span("digit", &c.to_string()),
                c if c.is_alphabetic() => esc(&c.to_string()),
                c => span("sign", &c.to_string()),
            })
            .collect();
        format!(r#"<span class="m" data-i="{i}">{chars}</span>"#)
    }
}

/// A piece of a line of text, plain or marked. The class picks its color.
enum Tok {
    Text(&'static str, String),
    Mark(&'static str, &'static str, String),
}

fn t(class: &'static str, text: impl Into<String>) -> Tok {
    Tok::Text(class, text.into())
}

fn m(class: &'static str, label: &'static str, text: impl Into<String>) -> Tok {
    Tok::Mark(class, label, text.into())
}

impl Tok {
    fn text(&self) -> &str {
        match self {
            Tok::Text(_, text) | Tok::Mark(_, _, text) => text,
        }
    }

    fn html(&self, marks: &mut Marks) -> String {
        match self {
            Tok::Text("", text) => esc(text),
            Tok::Text(class, text) => span(class, text),
            Tok::Mark(class, label, text) => marks.mark_class(label, class, text),
        }
    }
}

fn render(line: &[Tok], marks: &mut Marks) -> String {
    line.iter().map(|tok| tok.html(marks)).collect()
}

/// How many characters a line shows, to size pages so long lines fit.
fn width_in_chars(line: &[Tok]) -> usize {
    line.iter().map(|tok| tok.text().chars().count()).sum()
}

/// Keys with a telling format are API keys; the rest are found by their name.
fn key_label(key: &Key) -> &'static str {
    if key.known_format {
        API_KEY
    } else {
        ENV_SECRET
    }
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn span(class: &str, text: &str) -> String {
    format!(r#"<span class="{class}">{}</span>"#, esc(text))
}

const MONO_FONTS: &[&str] = &[
    "Consolas",
    "Consolas",
    "Cascadia Mono",
    "Cascadia Code",
    "Courier New",
    "Lucida Console",
];
const UI_FONTS: &[&str] = &[
    "Segoe UI", "Segoe UI", "Segoe UI", "Arial", "Calibri", "Tahoma", "Verdana",
];
/// The widest of the monospace fonts above, per pixel of font size.
const MONO_ADVANCE: f32 = 0.6;

/// A Windows 11 title bar with the window's caption buttons. The title is
/// HTML, so it can hold a marked span.
fn title_bar(title_html: &str) -> String {
    format!(
        r#"<div class="titlebar"><span class="appicon"></span><span>{title_html}</span>{CAPTION}</div>"#
    )
}

/// Minimize, maximize and close, drawn with the system's icon font.
const CAPTION: &str = r#"<span class="caption"><span>&#xE921;</span><span>&#xE922;</span><span>&#xE8BB;</span></span>"#;

const BASE_CSS: &str = r#"
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; overflow: hidden; }
.app { position: relative; width: 100%; height: 100%; overflow: hidden; display: flex; flex-direction: column; }
.titlebar { height: 32px; flex: none; display: flex; align-items: center; padding-left: 12px; font: 12px "Segoe UI"; background: var(--title); color: var(--titlefg); white-space: nowrap; }
.appicon { width: 16px; height: 16px; border-radius: 3px; background: #0078d4; margin-right: 10px; flex: none; }
.caption { margin-left: auto; display: flex; align-self: stretch; font: 10px "Segoe MDL2 Assets"; flex: none; }
.caption span { width: 46px; display: flex; align-items: center; justify-content: center; }
"#;

/// Finds every marked span after layout and writes where it is, in image
/// pixels, into the page, where `--dump-dom` picks it up: a box for each row
/// the text is on, with the characters there. A row cut off by the page edge
/// or by a container that clips it, such as a scrolled pane or a cell ending
/// in `...`, counts as not shown whole, and its box is the part shown.
const MEASURE: &str = r#"
(() => {
  const W = +document.body.dataset.w, H = +document.body.dataset.h, dpr = devicePixelRatio;
  const clip = (r, q) => ({ left: Math.max(r.left, q.left), top: Math.max(r.top, q.top), right: Math.min(r.right, q.right), bottom: Math.min(r.bottom, q.bottom) });
  const px = v => Math.round(v * dpr * 10) / 10;
  // The rows the text is on: a character whose middle is below the row starts a new one.
  const rows = el => {
    const found = [], range = document.createRange(), texts = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    let n = 0;
    for (let node = texts.nextNode(); node; node = texts.nextNode()) {
      for (let i = 0; i < node.length; i++, n++) {
        range.setStart(node, i);
        range.setEnd(node, i + 1);
        const c = range.getBoundingClientRect(), row = found.at(-1);
        if (c.width === 0 || c.height === 0) {
          if (row) row.to = n + 1;
        } else if (!row || (c.top + c.bottom) / 2 > row.bottom) {
          found.push({ left: c.left, top: c.top, right: c.right, bottom: c.bottom, from: n, to: n + 1 });
        } else {
          row.left = Math.min(row.left, c.left);
          row.top = Math.min(row.top, c.top);
          row.right = Math.max(row.right, c.right);
          row.bottom = Math.max(row.bottom, c.bottom);
          row.to = n + 1;
        }
      }
    }
    return found;
  };
  const spans = [...document.querySelectorAll('[data-i]')].flatMap(el => {
    const found = rows(el);
    if (!found.length) return [[+el.dataset.i, 0, 0, 0, 0, 0, 0, 0]];
    return found.map(r => {
      let v = clip(r, { left: 0, top: 0, right: W, bottom: H });
      for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
        const s = getComputedStyle(p);
        if (s.overflowX !== 'visible' || s.overflowY !== 'visible') v = clip(v, p.getBoundingClientRect());
      }
      const whole = v.left <= r.left + 1 && v.top <= r.top + 1 && v.right >= r.right - 1 && v.bottom >= r.bottom - 1;
      if (whole) v = r;
      return [+el.dataset.i, whole ? 1 : 0, px(v.left), px(v.top), px(Math.max(0, v.right - v.left)), px(Math.max(0, v.bottom - v.top)), r.from, r.to];
    });
  });
  document.getElementById('boxes').textContent = JSON.stringify({ dpr, spans });
})();
"#;

/// Puts a page together. `style` holds the page's own CSS, `body` its HTML.
fn finish(look: Look, (width, height): (u32, u32), style: &str, body: &str, marks: Marks) -> Page {
    let html = format!(
        "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><style>{BASE_CSS}{style}</style></head>\n\
         <body data-w=\"{width}\" data-h=\"{height}\" style=\"width:{width}px;height:{height}px\">\n\
         {body}\n<pre id=\"boxes\" hidden></pre>\n<script>{MEASURE}</script>\n</body></html>\n"
    );
    Page {
        template: "",
        look,
        width,
        height,
        marked: marks.0,
        html,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_builds_with_its_marks() {
        let mut fake = Fake::new(1);
        for _ in 0..5 {
            for &template in TEMPLATES {
                let page = build(template, &mut fake);
                assert_eq!(page.template, template);
                let marks = page.html.matches("data-i=").count();
                assert_eq!(marks, page.marked.len(), "{template}");
                for marked in &page.marked {
                    assert!(
                        LABELS.contains(&marked.label) || marked.label.starts_with(DECOY),
                        "{template}: {}",
                        marked.label
                    );
                    assert!(
                        !marked.text.is_empty(),
                        "{template}: empty {}",
                        marked.label
                    );
                }
            }
        }
    }

    #[test]
    fn harmless_templates_have_only_decoys() {
        let mut fake = Fake::new(2);
        for _ in 0..10 {
            for &template in &TEMPLATES[TEMPLATES.len() - HARMLESS..] {
                let page = build(template, &mut fake);
                for marked in &page.marked {
                    assert!(
                        marked.label.starts_with(DECOY),
                        "{template}: {}",
                        marked.label
                    );
                }
            }
        }
    }

    #[test]
    fn sensitive_templates_have_something_to_find() {
        let mut fake = Fake::new(3);
        for _ in 0..10 {
            for &template in &TEMPLATES[..TEMPLATES.len() - HARMLESS] {
                let page = build(template, &mut fake);
                assert!(
                    page.marked.iter().any(|m| LABELS.contains(&m.label)),
                    "{template}"
                );
            }
        }
    }

    #[test]
    fn marked_text_is_escaped() {
        let mut marks = Marks::default();
        let html = marks.mark(PASSWORD, "a<b&c\"d");
        assert_eq!(
            html,
            r#"<span class="m " data-i="0">a&lt;b&amp;c&quot;d</span>"#
        );
        assert_eq!(marks.0[0].text, "a<b&c\"d");
    }
}
