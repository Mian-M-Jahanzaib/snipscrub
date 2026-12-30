//! Page templates for generated test screenshots: screens styled like
//! everyday Windows apps, filled with made-up values. Every sensitive value,
//! and every look-alike that must be left alone, sits in a marked span so the
//! renderer can report where it ended up.

mod code;
mod office;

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
/// cases appear more than once; the last six have nothing sensitive on them,
/// to count false alarms.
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
    "editor_code",
    "terminal_build",
    "notepad_todo",
    "chat_casual",
    "spreadsheet_budget",
    "settings",
];

pub fn build(template: &'static str, f: &mut Fake) -> Page {
    let mut page = match template {
        "editor_env" => code::editor(f, code::File::Env),
        "editor_config" => code::editor(f, code::File::Config),
        "editor_key" => code::editor(f, code::File::Key),
        "editor_code" => code::editor(f, code::File::Code),
        "terminal" => code::terminal(f, code::Session::Commands),
        "terminal_build" => code::terminal(f, code::Session::Build),
        "logs" => code::terminal(f, code::Session::Logs),
        "notepad" => code::notepad(f, true),
        "notepad_todo" => code::notepad(f, false),
        "mail" => office::mail(f),
        "chat" => office::chat(f, true),
        "chat_casual" => office::chat(f, false),
        "form" => office::form(f),
        "console" => office::console(f),
        "spreadsheet" => office::spreadsheet(f, true),
        "spreadsheet_budget" => office::spreadsheet(f, false),
        "settings" => office::settings(f),
        other => panic!("no page template called {other}"),
    };
    page.template = template;
    page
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
.m { white-space: nowrap; }
.titlebar { height: 32px; flex: none; display: flex; align-items: center; padding-left: 12px; font: 12px "Segoe UI"; background: var(--title); color: var(--titlefg); white-space: nowrap; }
.appicon { width: 16px; height: 16px; border-radius: 3px; background: #0078d4; margin-right: 10px; flex: none; }
.caption { margin-left: auto; display: flex; align-self: stretch; font: 10px "Segoe MDL2 Assets"; flex: none; }
.caption span { width: 46px; display: flex; align-items: center; justify-content: center; }
"#;

/// Finds every marked span after layout and writes its box, in image pixels,
/// into the page, where `--dump-dom` picks it up. A span cut off by the page
/// edge or by a container that clips it, such as a scrolled pane or a cell
/// ending in `...`, counts as not shown whole, and its box is the part shown.
const MEASURE: &str = r#"
(() => {
  const W = +document.body.dataset.w, H = +document.body.dataset.h, dpr = devicePixelRatio;
  const clip = (r, q) => ({ left: Math.max(r.left, q.left), top: Math.max(r.top, q.top), right: Math.min(r.right, q.right), bottom: Math.min(r.bottom, q.bottom) });
  const px = v => Math.round(v * dpr * 10) / 10;
  const spans = [...document.querySelectorAll('[data-i]')].map(el => {
    const r = el.getBoundingClientRect();
    let v = clip(r, { left: 0, top: 0, right: W, bottom: H });
    for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
      const s = getComputedStyle(p);
      if (s.overflowX !== 'visible' || s.overflowY !== 'visible') v = clip(v, p.getBoundingClientRect());
    }
    const whole = r.width > 0 && r.height > 0 && v.left <= r.left + 1 && v.top <= r.top + 1 && v.right >= r.right - 1 && v.bottom >= r.bottom - 1;
    const [x, y, w, h] = whole ? [r.left, r.top, r.width, r.height] : [v.left, v.top, Math.max(0, v.right - v.left), Math.max(0, v.bottom - v.top)];
    return [+el.dataset.i, whole ? 1 : 0, px(x), px(y), px(w), px(h)];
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
            for &template in &TEMPLATES[TEMPLATES.len() - 6..] {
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
            for &template in &TEMPLATES[..TEMPLATES.len() - 6] {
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
