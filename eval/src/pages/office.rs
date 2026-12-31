//! Screens of proportional text: mail, chat, web pages, a spreadsheet and
//! the system's About page.

use super::*;
use crate::fake::initials;

pub(super) struct UiPalette {
    name: &'static str,
    dark: bool,
    vars: &'static str,
}

impl UiPalette {
    pub(super) fn theme(&self) -> &'static str {
        if self.dark { "dark" } else { "light" }
    }
}

/// The first two suit any app; the last two have a colored sidebar, as chat apps do.
pub(super) const UI_PALETTES: &[UiPalette] = &[
    UiPalette {
        name: "light",
        dark: false,
        vars: "--bg:#ffffff;--panel:#f5f5f5;--fg:#242424;--muted:#616161;--border:#e0e0e0;--accent:#0f6cbd;--accentfg:#ffffff;--chip:#f3f3f3;--chipfg:#c7254e;--sel:#e1ecf7;--side:#f0f0f0;--sidefg:#242424;--rail:#e8e8e8;--title:#f3f3f3;--titlefg:#1f1f1f;--input:#ffffff;",
    },
    UiPalette {
        name: "dark",
        dark: true,
        vars: "--bg:#1f1f1f;--panel:#292929;--fg:#f0f0f0;--muted:#adadad;--border:#3d3d3d;--accent:#479ef5;--accentfg:#ffffff;--chip:#2e2e2e;--chipfg:#e8a2b5;--sel:#2b3a4a;--side:#181818;--sidefg:#d6d6d6;--rail:#111111;--title:#202020;--titlefg:#ffffff;--input:#2b2b2b;",
    },
    UiPalette {
        name: "light-purple",
        dark: false,
        vars: "--bg:#ffffff;--panel:#f8f8f8;--fg:#1d1c1d;--muted:#616061;--border:#dddddd;--accent:#1164a3;--accentfg:#ffffff;--chip:#f6f6f6;--chipfg:#e01e5a;--sel:#f0f5fa;--side:#3f0e40;--sidefg:#e8d9e8;--rail:#350d36;--title:#350d36;--titlefg:#ffffff;--input:#ffffff;",
    },
    UiPalette {
        name: "dark-blue",
        dark: true,
        vars: "--bg:#1a1d21;--panel:#222529;--fg:#d1d2d3;--muted:#9a9b9e;--border:#35373b;--accent:#1d9bd1;--accentfg:#ffffff;--chip:#232529;--chipfg:#e8912d;--sel:#27242c;--side:#19171d;--sidefg:#bcabbc;--rail:#121016;--title:#121016;--titlefg:#d1d2d3;--input:#222529;",
    },
];

const AVATAR_COLORS: &[&str] = &[
    "#d13438", "#0078d4", "#498205", "#8764b8", "#ca5010", "#038387", "#c239b3", "#986f0b",
];

fn avatar(f: &mut Fake, name: &str) -> String {
    format!(
        r#"<div class="av" style="background:{}">{}</div>"#,
        f.pick(AVATAR_COLORS),
        esc(&initials(name))
    )
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// The page's palette and fonts as CSS variables, then its own CSS.
pub(super) fn ui_style(
    palette: &UiPalette,
    font: &str,
    font_px: f32,
    mono: &str,
    css: &str,
) -> String {
    format!(
        ":root{{{}--ui:\"{font}\";--fs:{font_px}px;--mono:\"{mono}\";}}{css}",
        palette.vars
    )
}

pub(super) fn ui_look(
    app: &'static str,
    palette: &UiPalette,
    font: &'static str,
    font_px: f32,
) -> Look {
    Look {
        app,
        theme: palette.theme(),
        palette: palette.name,
        font,
        font_px,
    }
}

// Mail

const MAIL_CSS: &str = r#"
.mail { background: var(--bg); color: var(--fg); font-family: var(--ui); font-size: var(--fs); }
.cols { display: flex; flex: 1; min-height: 0; }
.folders { width: 210px; flex: none; background: var(--panel); padding: 12px 0; overflow: hidden; }
.folders .acct { padding: 4px 16px 14px; font-weight: 600; white-space: nowrap; }
.folders .fo { padding: 7px 16px; display: flex; white-space: nowrap; }
.folders .fo.on { background: var(--sel); font-weight: 600; }
.folders .fo span { margin-left: auto; color: var(--accent); }
.list { width: 330px; flex: none; border-right: 1px solid var(--border); overflow: hidden; }
.search { margin: 10px 12px; padding: 6px 10px; border: 1px solid var(--border); border-radius: 4px; color: var(--muted); background: var(--input); }
.item { padding: 10px 14px; border-bottom: 1px solid var(--border); border-left: 3px solid transparent; }
.item.on { background: var(--sel); border-left-color: var(--accent); }
.item .top { display: flex; font-weight: 600; white-space: nowrap; }
.item .top span { margin-left: auto; font-weight: 400; color: var(--muted); font-size: .88em; }
.item .sub, .item .pre { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.item .pre { color: var(--muted); font-size: .92em; }
.read { flex: 1; min-width: 0; padding: 18px 28px; overflow: hidden; }
.read h1 { font-size: 1.45em; font-weight: 600; margin: 0 0 16px; }
.from { display: flex; align-items: center; gap: 12px; margin-bottom: 20px; }
.av { width: 40px; height: 40px; border-radius: 50%; color: #fff; display: flex; align-items: center; justify-content: center; font-weight: 600; flex: none; font-size: 15px; }
.who { flex: 1; min-width: 0; white-space: nowrap; }
.who .to, .from .date { color: var(--muted); font-size: .92em; }
.from .date { white-space: nowrap; align-self: flex-start; }
.body { overflow-wrap: anywhere; }
.body p { margin: 0 0 12px; line-height: 1.5; }
.body code { font-family: var(--mono); font-size: .92em; background: var(--chip); border: 1px solid var(--border); border-radius: 3px; padding: 1px 4px; }
.sig { color: var(--muted); line-height: 1.45; }
"#;

const OTHER_MAILS: &[(&str, &str)] = &[
    (
        "Weekly team update",
        "Here's what shipped this week and what's next",
    ),
    (
        "Invoice INV-2041",
        "Please find attached the invoice for March",
    ),
    (
        "Re: Offsite planning",
        "Works for me, let's lock in Thursday",
    ),
    (
        "Your order has shipped",
        "Good news! Your package is on its way",
    ),
    (
        "New sign-in to your account",
        "We noticed a new sign-in from Windows",
    ),
    (
        "Lunch and learn: Rust",
        "Join us on Friday for a short intro",
    ),
    ("Re: Q3 budget", "Updated numbers are in the sheet"),
    ("Contract renewal", "The current agreement ends next month"),
];
const JOB_TITLES: &[&str] = &[
    "Account Manager",
    "Engineering Lead",
    "Office Manager",
    "Finance",
    "Product Designer",
    "Head of Operations",
];

pub fn mail(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(UI_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 14.0, 15.0]);
    let mono = f.pick(&["Consolas", "Cascadia Mono"]);
    let me = f.person();
    let my_email = f.email_for(&me);
    let sender = f.person();
    let sender_email = f.email_for(&sender);
    let folders = f.chance(0.6);
    let width: u32 = f.pick(&[1080, 1280, 1440, 1600]);
    let height: u32 = f.pick(&[720, 800, 900]);

    let mut marks = Marks::default();
    let (subject, preview, text) = mail_body(f, &mut marks, &me, &sender);

    let mut body = String::from(r#"<div class="app mail">"#);
    if f.chance(0.5) {
        body += &title_bar(&format!("Inbox - {} - Mail", marks.mark(EMAIL, &my_email)));
    }
    body += r#"<div class="cols">"#;
    if folders {
        body += &format!(
            r#"<div class="folders"><div class="acct">{}</div>"#,
            marks.mark(EMAIL, &my_email)
        );
        let unread = f.between(1, 40).to_string();
        let junk = f.between(1, 9).to_string();
        for (name, count) in [
            ("Inbox", unread.as_str()),
            ("Drafts", "2"),
            ("Sent", ""),
            ("Archive", ""),
            ("Junk", junk.as_str()),
            ("Deleted", ""),
        ] {
            let on = if name == "Inbox" { " on" } else { "" };
            body += &format!(r#"<div class="fo{on}">{name}<span>{count}</span></div>"#);
        }
        body += "</div>";
    }
    let time = f.clock();
    body += &format!(
        r#"<div class="list"><div class="search">Search</div><div class="item on"><div class="top">{}<span>{time}</span></div><div class="sub">{}</div><div class="pre">{}</div></div>"#,
        esc(&sender),
        esc(&subject),
        esc(&preview)
    );
    let mut others = OTHER_MAILS.to_vec();
    f.shuffle(&mut others);
    for (subject, preview) in others.into_iter().take(f.between(5, 8)) {
        let name = f.person();
        let when = f.pick(&["Yesterday", "Mon", "Tue", "Wed", "3/12/2026", "3/9/2026"]);
        body += &format!(
            r#"<div class="item"><div class="top">{}<span>{when}</span></div><div class="sub">{subject}</div><div class="pre">{preview}</div></div>"#,
            esc(&name)
        );
    }
    body += "</div>";
    let date = format!("{} {time}", f.date());
    body += &format!(
        r#"<div class="read"><h1>{}</h1><div class="from">{}<div class="who"><b>{}</b> &lt;{}&gt;<div class="to">To: {} &lt;{}&gt;</div></div><div class="date">{date}</div></div><div class="body">{text}</div></div>"#,
        esc(&subject),
        avatar(f, &sender),
        esc(&sender),
        marks.mark(EMAIL, &sender_email),
        esc(&me),
        marks.mark(EMAIL, &my_email),
    );
    body += "</div></div>";

    let style = ui_style(palette, font, font_px, mono, MAIL_CSS);
    finish(
        ui_look("mail", palette, font, font_px),
        (width, height),
        &style,
        &body,
        marks,
    )
}

/// Subject, list preview and the body's HTML.
fn mail_body(f: &mut Fake, marks: &mut Marks, me: &str, sender: &str) -> (String, String, String) {
    let hi = format!("<p>Hi {},</p>", esc(first(me)));
    let sign = esc(first(sender));
    let company = f.company();
    let signature = |f: &mut Fake, marks: &mut Marks| {
        let email = f.email_for(sender);
        format!(
            r#"<div class="sig">{}<br>{}, {}<br>{}<br>{}</div>"#,
            esc(sender),
            f.pick(JOB_TITLES),
            esc(&company),
            marks.mark(PHONE, &f.phone()),
            marks.mark(EMAIL, &email)
        )
    };
    let (subject, preview, html) = match f.below(5) {
        0 => {
            let colleague = f.person();
            let colleague_email = f.email_for(&colleague);
            let html = format!(
                "{hi}<p>Thanks for the call earlier. My direct line is {} and my mobile is {}.</p>\
                 <p>For anything about invoices, {} can help: {}.</p><p>Best,<br>{sign}</p>{}",
                marks.mark(PHONE, &f.phone()),
                marks.mark(PHONE, &f.phone()),
                esc(&colleague),
                marks.mark(EMAIL, &colleague_email),
                signature(f, marks),
            );
            ("Contact details", "Thanks for the call earlier.", html)
        }
        1 => {
            let html = format!(
                "{hi}<p>Could you renew the analytics licence with the company card? Number {}, \
                 expiry {}, CVC {}.</p><p>Last year it went on the card {} and the order number \
                 was {}.</p><p>Thanks,<br>{sign}</p>{}",
                marks.mark(CARD, &f.card()),
                f.expiry(),
                f.digits(3),
                marks.mark(DECOY_MASKED, &f.masked_card()),
                marks.mark(DECOY_NUMBER, &f.order_number()),
                signature(f, marks),
            );
            (
                "Licence renewal",
                "Could you renew the analytics licence",
                html,
            )
        }
        2 => {
            let helpdesk = format!("helpdesk@{}", f.domain());
            let html = format!(
                "<p>Hello {},</p><p>Your VPN access is ready. Gateway: {}. User name: {}. \
                 Temporary password: {}</p><p>Please change the password after you first sign \
                 in. If anything fails, call the help desk on {} or write to {}.</p><p>IT Support</p>",
                esc(first(me)),
                marks.mark(IP, &f.public_ip()),
                f.username(),
                marks.mark(PASSWORD, &f.password()),
                marks.mark(PHONE, &f.phone()),
                marks.mark(EMAIL, &helpdesk),
            );
            ("Your VPN access", "Your VPN access is ready.", html)
        }
        3 => {
            let key = f.api_key();
            let mut html = format!(
                "{hi}<p>Staging is up. The sandbox key is <code>{}</code></p>\
                 <p>and the database is at <code>{}</code></p>",
                marks.mark(key_label(&key), &key.value),
                marks.mark(DB_URL, &f.db_url()),
            );
            if f.chance(0.6) {
                html += &format!(
                    "<p>Token for today's demo: <code>{}</code></p>",
                    marks.mark(JWT, &f.jwt())
                );
            }
            html += &format!("<p>Cheers,<br>{sign}</p>");
            ("Staging is up", "Staging is up. The sandbox key is", html)
        }
        _ => {
            let html = format!(
                "<p>Thanks for your order!</p><p>Order number {}. Paid with {}. Total {}.</p>\
                 <p>A copy of this receipt went to {}. Questions? Reply to this email or call \
                 {}.</p><p>{}</p>",
                marks.mark(DECOY_NUMBER, &f.order_number()),
                marks.mark(DECOY_MASKED, &f.masked_card()),
                f.money(),
                marks.mark(EMAIL, &f.email()),
                marks.mark(PHONE, &f.phone()),
                esc(&company),
            );
            ("Your receipt", "Thanks for your order!", html)
        }
    };
    (subject.to_string(), preview.to_string(), html)
}

// Chat

const CHAT_CSS: &str = r#"
.chat { background: var(--bg); color: var(--fg); font-family: var(--ui); font-size: var(--fs); }
.cols { display: flex; flex: 1; min-height: 0; }
.rail { width: 64px; flex: none; background: var(--rail); display: flex; flex-direction: column; align-items: center; padding-top: 12px; gap: 12px; }
.rail i { width: 36px; height: 36px; border-radius: 8px; display: block; }
.chans { width: 250px; flex: none; background: var(--side); color: var(--sidefg); padding: 10px 0; overflow: hidden; }
.chans .ws { font-weight: 700; padding: 4px 16px 14px; font-size: 1.1em; white-space: nowrap; }
.chans .sec { padding: 12px 16px 4px; opacity: .75; font-size: .9em; }
.chans .ch { padding: 4px 16px; white-space: nowrap; }
.chans .ch.on { background: var(--accent); color: var(--accentfg); }
.chans .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; background: #2bac76; margin-right: 8px; }
.conv { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.conv .head { height: 50px; flex: none; border-bottom: 1px solid var(--border); display: flex; align-items: center; padding: 0 18px; font-weight: 700; gap: 12px; white-space: nowrap; }
.conv .head span { font-weight: 400; color: var(--muted); font-size: .92em; }
.msgs { flex: 1; min-height: 0; overflow: hidden; display: flex; flex-direction: column; justify-content: flex-end; padding-bottom: 8px; }
.msg { display: flex; gap: 10px; padding: 6px 18px; }
.msg .av { width: 36px; height: 36px; border-radius: 6px; color: #fff; display: flex; align-items: center; justify-content: center; font-weight: 700; flex: none; font-size: 14px; }
.msg .who { font-weight: 700; }
.msg .time { color: var(--muted); font-size: .82em; font-weight: 400; margin-left: 6px; }
.msg > div:last-child { min-width: 0; }
.msg .text { line-height: 1.45; overflow-wrap: anywhere; }
.msg code { font-family: var(--mono); font-size: .9em; background: var(--chip); color: var(--chipfg); border: 1px solid var(--border); border-radius: 3px; padding: 1px 4px; }
.msg pre { font-family: var(--mono); font-size: .9em; background: var(--chip); border: 1px solid var(--border); border-radius: 4px; padding: 8px 10px; margin: 4px 0 0; white-space: pre-wrap; }
.composer { margin: 0 18px 16px; border: 1px solid var(--border); border-radius: 8px; padding: 12px; color: var(--muted); flex: none; }
"#;

const CHANNELS: &[&str] = &[
    "general",
    "deploys",
    "backend",
    "random",
    "billing-team",
    "ops",
];
const SECRET_MESSAGES: usize = 9;
const CASUAL_MESSAGES: usize = 10;

pub(super) fn chat(f: &mut Fake, about: About) -> Page {
    let palette = &UI_PALETTES[f.below(UI_PALETTES.len())];
    let font = f.pick(UI_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 15.0]);
    let mono = f.pick(&["Consolas", "Cascadia Mono", "Courier New"]);
    let channel = f.pick(CHANNELS);
    let people: Vec<String> = (0..4).map(|_| f.person()).collect();
    let mut marks = Marks::default();

    let texts = match about {
        About::Logins => {
            let messages = lines::messages(f);
            let texts = messages.iter().map(|line| render(line, &mut marks));
            texts.collect()
        }
        _ => chat_messages(f, &mut marks, about == About::Secrets),
    };
    let mut messages = String::new();
    let hour = f.between(8, 16);
    let mut minute = f.below(30);
    for text in texts {
        let who = &people[f.below(people.len())];
        minute = (minute + f.between(1, 6)).min(59);
        let shown_hour = if hour > 12 { hour - 12 } else { hour };
        let ampm = if hour >= 12 { "PM" } else { "AM" };
        messages += &format!(
            r#"<div class="msg">{}<div><div class="who">{}<span class="time">{shown_hour}:{minute:02} {ampm}</span></div><div class="text">{text}</div></div></div>"#,
            avatar(f, who),
            esc(who)
        );
    }

    let mut body = String::from(r#"<div class="app chat">"#);
    if f.chance(0.4) {
        body += &title_bar(&esc(&format!("#{channel}")));
    }
    body += r#"<div class="cols"><div class="rail">"#;
    for _ in 0..3 {
        body += &format!(r#"<i style="background:{}"></i>"#, f.pick(AVATAR_COLORS));
    }
    body += &format!(
        r#"</div><div class="chans"><div class="ws">{}</div><div class="sec">Channels</div>"#,
        esc(&f.company())
    );
    for name in CHANNELS {
        let on = if *name == channel { " on" } else { "" };
        body += &format!(r#"<div class="ch{on}"># {name}</div>"#);
    }
    body += r#"<div class="sec">Direct messages</div>"#;
    for person in &people {
        body += &format!(
            r#"<div class="ch"><span class="dot"></span>{}</div>"#,
            esc(person)
        );
    }
    let topic = f.pick(&[
        "Release planning and deploy notes",
        "Ask anything",
        "On call this week: see pinned",
        "Builds, deploys and alerts",
    ]);
    body += &format!(
        r#"</div><div class="conv"><div class="head"># {channel}<span>{topic}</span></div><div class="msgs">{messages}</div><div class="composer">Message #{channel}</div></div></div></div>"#
    );

    let width: u32 = f.pick(&[900, 1100, 1280, 1440, 1600]);
    let height: u32 = f.pick(&[720, 800, 900]);
    let style = ui_style(palette, font, font_px, mono, CHAT_CSS);
    finish(
        ui_look("chat", palette, font, font_px),
        (width, height),
        &style,
        &body,
        marks,
    )
}

/// A few messages, some of them with something to hide if they're `sensitive`.
fn chat_messages(f: &mut Fake, marks: &mut Marks, sensitive: bool) -> Vec<String> {
    let mut kinds: Vec<(bool, usize)> = Vec::new();
    let mut casual: Vec<usize> = (0..CASUAL_MESSAGES).collect();
    f.shuffle(&mut casual);
    if sensitive {
        let mut secret: Vec<usize> = (0..SECRET_MESSAGES).collect();
        f.shuffle(&mut secret);
        kinds.extend(secret[..f.between(2, 4)].iter().map(|&k| (true, k)));
        kinds.extend(casual[..f.between(2, 4)].iter().map(|&k| (false, k)));
    } else {
        kinds.extend(casual[..f.between(4, 8)].iter().map(|&k| (false, k)));
    }
    f.shuffle(&mut kinds);
    let mut messages = Vec::new();
    for (secret, kind) in kinds {
        messages.push(if secret {
            secret_message(f, marks, kind)
        } else {
            casual_message(f, marks, kind)
        });
    }
    messages
}

fn secret_message(f: &mut Fake, marks: &mut Marks, kind: usize) -> String {
    match kind {
        0 => {
            let key = f.api_key();
            format!(
                "here's the staging key, rotate it after the demo: <code>{}</code>",
                marks.mark(key_label(&key), &key.value)
            )
        }
        1 => format!(
            "db string if you need it <code>{}</code>",
            marks.mark(DB_URL, &f.db_url())
        ),
        2 => format!("can you call me? {}", marks.mark(PHONE, &f.phone())),
        3 => format!(
            "send the signed contract to {} please",
            marks.mark(EMAIL, &f.email())
        ),
        4 => format!(
            "box is up at {}, ssh in as deploy",
            marks.mark(IP, &f.public_ip())
        ),
        5 => format!(
            "token from the logs: <code>{}</code>",
            marks.mark(JWT, &f.jwt())
        ),
        6 => format!(
            "card for the conference booking: {} exp {}",
            marks.mark(CARD, &f.card()),
            f.expiry()
        ),
        7 => format!(
            "office wifi password is {}",
            marks.mark(PASSWORD, &f.password())
        ),
        _ => {
            let key = f.api_key();
            let mut lines = vec![
                format!("DATABASE_URL={}", marks.mark(DB_URL, &f.db_url())),
                format!("{}={}", key.name, marks.mark(key_label(&key), &key.value)),
            ];
            if f.chance(0.5) {
                lines.push(format!(
                    "SMTP_PASSWORD={}",
                    marks.mark(PASSWORD, &f.password())
                ));
            }
            format!(
                "my .env for local, don't share<pre>{}</pre>",
                lines.join("\n")
            )
        }
    }
}

fn casual_message(f: &mut Fake, marks: &mut Marks, kind: usize) -> String {
    match kind {
        0 => "morning! standup in 5".to_string(),
        1 => "lunch at 12:30?".to_string(),
        2 => format!("deploying {} now", marks.mark(DECOY_VERSION, &f.version())),
        3 => format!("PR #{} is ready for review", f.between(1000, 9999)),
        4 => "thanks, looks good 👍".to_string(),
        5 => "I'm out tomorrow, back Thursday".to_string(),
        6 => format!(
            "build {} is green",
            marks.mark(DECOY_HASH, &f.short_commit())
        ),
        7 => "can someone look at the release notes before 3?".to_string(),
        8 => format!(
            "order {} was refunded, closing the ticket",
            marks.mark(DECOY_NUMBER, &f.order_number())
        ),
        _ => "the meeting moved to 3pm".to_string(),
    }
}

// Web pages

pub(super) const BROWSER_CSS: &str = r#"
.web { background: var(--bg); color: var(--fg); font-family: var(--ui); font-size: var(--fs); }
.btabs { height: 38px; flex: none; background: var(--title); display: flex; align-items: flex-end; padding-left: 8px; font: 12px "Segoe UI"; color: var(--titlefg); }
.btab { height: 30px; width: 240px; padding: 0 12px; background: var(--bg); color: var(--fg); border-radius: 8px 8px 0 0; display: flex; align-items: center; gap: 8px; white-space: nowrap; overflow: hidden; }
.btab i { width: 14px; height: 14px; border-radius: 50%; background: var(--accent); flex: none; }
.btabs .caption { align-self: flex-start; height: 32px; }
.bar { height: 42px; flex: none; display: flex; align-items: center; gap: 14px; padding: 0 12px; border-bottom: 1px solid var(--border); font: 14px "Segoe UI"; color: var(--muted); }
.url { flex: 1; height: 30px; border-radius: 15px; background: var(--panel); display: flex; align-items: center; padding: 0 14px; font: 13px "Segoe UI"; color: var(--fg); white-space: nowrap; overflow: hidden; }
.site { flex: 1; min-height: 0; overflow: hidden; }
"#;

/// A browser window showing `site`, unless only the page itself was snipped.
pub(super) fn browser(f: &mut Fake, tab: &str, url: &str, site: &str) -> String {
    if f.chance(0.3) {
        return format!(r#"<div class="app web"><div class="site">{site}</div></div>"#);
    }
    format!(
        r#"<div class="app web"><div class="btabs"><div class="btab"><i></i>{}</div>{CAPTION}</div><div class="bar"><span>←</span><span>→</span><span>↻</span><div class="url">{}</div><span>☆</span><span>⋯</span></div><div class="site">{site}</div></div>"#,
        esc(tab),
        esc(url)
    )
}

const FORM_CSS: &str = r#"
.checkout { display: flex; gap: 32px; padding: 32px 48px; justify-content: center; }
.card { width: 470px; flex: none; border: 1px solid var(--border); border-radius: 10px; padding: 24px 28px; }
.card h2 { margin: 0 0 18px; font-size: 1.3em; }
.card h3 { margin: 22px 0 12px; font-size: 1.05em; }
.field { margin-bottom: 14px; }
.field label { display: block; font-size: .85em; color: var(--muted); margin-bottom: 5px; }
.in { border: 1px solid var(--border); border-radius: 6px; padding: 9px 11px; background: var(--input); display: flex; align-items: center; white-space: nowrap; overflow: hidden; }
.in .brand { margin-left: auto; font-size: .75em; font-weight: 700; color: #1a1f71; background: #fff; border: 1px solid #ccc; border-radius: 3px; padding: 1px 5px; }
.pair { display: flex; gap: 12px; }
.pair .field { flex: 1; }
.pay { margin-top: 8px; background: var(--accent); color: var(--accentfg); border-radius: 6px; padding: 11px; text-align: center; font-weight: 600; }
.summary { width: 320px; flex: none; padding-top: 8px; }
.summary h3 { margin: 0 0 14px; font-size: 1.05em; }
.summary .line { display: flex; justify-content: space-between; padding: 7px 0; border-bottom: 1px solid var(--border); white-space: nowrap; }
.summary .note { color: var(--muted); font-size: .9em; margin-top: 14px; line-height: 1.7; }
"#;

fn field(label: &str, value_html: &str) -> String {
    format!(r#"<div class="field"><label>{label}</label><div class="in">{value_html}</div></div>"#)
}

pub fn form(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(UI_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 15.0]);
    let domain = f.domain();
    let name = f.person();
    let email = f.email_for(&name);
    let mut marks = Marks::default();

    let (tab, url, site) = if f.chance(0.6) {
        let card = f.card();
        let brand = match card.chars().next() {
            Some('4') => "VISA",
            Some('5' | '2') => "MC",
            Some('3') => "AMEX",
            _ => "DISC",
        };
        let mut card_html = field("Full name", &esc(&name));
        card_html += &field("Email", &marks.mark(EMAIL, &email));
        card_html += &field("Phone", &marks.mark(PHONE, &f.phone()));
        card_html += &field(
            "Card number",
            &format!(
                r#"{}<span class="brand">{brand}</span>"#,
                marks.mark(CARD, &card)
            ),
        );
        card_html += &format!(
            r#"<div class="pair">{}{}</div>"#,
            field("Expiry", &f.expiry()),
            field("CVC", &f.digits(3))
        );
        card_html += &field(
            "Billing address",
            &format!("{} Harbor Street, Springfield", f.between(2, 990)),
        );
        let total = f.money();
        let mut summary = String::from("<h3>Order summary</h3>");
        for item in ["Team plan, 12 months", "Extra storage", "Priority support"]
            .iter()
            .take(f.between(1, 3))
        {
            summary += &format!(
                r#"<div class="line"><span>{item}</span><span>{}</span></div>"#,
                f.money()
            );
        }
        summary += &format!(
            r#"<div class="line"><b>Total</b><b>{total}</b></div><div class="note">Order {}<br>Saved card {}</div>"#,
            marks.mark(DECOY_NUMBER, &f.order_number()),
            marks.mark(DECOY_MASKED, &f.masked_card())
        );
        let site = format!(
            r#"<div class="checkout"><div class="card"><h2>Payment details</h2>{card_html}<div class="pay">Pay {total}</div></div><div class="summary">{summary}</div></div>"#
        );
        ("Checkout", format!("https://shop.{domain}/checkout"), site)
    } else {
        let mut card_html = String::from("<h2>Your account</h2>");
        card_html += &field("Name", &esc(&name));
        card_html += &field("Email", &marks.mark(EMAIL, &email));
        card_html += &field("Recovery email", &marks.mark(EMAIL, &f.email()));
        card_html += &field("Phone", &marks.mark(PHONE, &f.phone()));
        card_html += "<h3>Security</h3>";
        card_html += &field(
            "Last sign-in",
            &format!("{} from {}", f.date(), marks.mark(IP, &f.ip())),
        );
        card_html += &field("Session", &marks.mark(DECOY_UUID, &f.uuid()));
        card_html += &field("Two-step verification", "On");
        let site = format!(r#"<div class="checkout"><div class="card">{card_html}</div></div>"#);
        (
            "Account settings",
            format!("https://account.{domain}/profile"),
            site,
        )
    };

    let body = browser(f, tab, &url, &site);
    let width: u32 = f.pick(&[1100, 1280, 1440]);
    let height: u32 = f.pick(&[760, 860, 960]);
    let style = ui_style(
        palette,
        font,
        font_px,
        "Consolas",
        &format!("{BROWSER_CSS}{FORM_CSS}"),
    );
    finish(
        ui_look("browser", palette, font, font_px),
        (width, height),
        &style,
        &body,
        marks,
    )
}

const CONSOLE_CSS: &str = r#"
.console { display: flex; height: 100%; }
.nav { width: 220px; flex: none; background: var(--panel); padding: 16px 0; border-right: 1px solid var(--border); }
.nav .logo { font-weight: 700; padding: 0 20px 16px; white-space: nowrap; }
.nav div { padding: 8px 20px; white-space: nowrap; }
.nav .on { background: var(--sel); color: var(--accent); font-weight: 600; }
.cmain { flex: 1; min-width: 0; padding: 24px 32px; overflow: hidden; }
.cmain h1 { font-size: 1.5em; margin: 0 0 16px; }
.cmain h2 { font-size: 1.1em; margin: 22px 0 10px; }
.banner { border: 1px solid var(--accent); background: var(--sel); border-radius: 8px; padding: 12px 16px; line-height: 1.5; }
.keybox { font-family: var(--mono); font-size: .92em; background: var(--input); border: 1px solid var(--border); border-radius: 5px; padding: 7px 10px; margin-top: 8px; display: inline-block; word-break: break-all; }
table { border-collapse: collapse; width: 100%; }
th { text-align: left; font-weight: 600; color: var(--muted); font-size: .88em; padding: 8px 10px; border-bottom: 1px solid var(--border); }
td { padding: 9px 10px; border-bottom: 1px solid var(--border); white-space: nowrap; }
td.mono { font-family: var(--mono); font-size: .92em; }
.chips span { display: inline-block; font-family: var(--mono); font-size: .9em; border: 1px solid var(--border); border-radius: 12px; padding: 3px 10px; margin: 0 6px 6px 0; }
"#;

pub fn console(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(UI_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 15.0]);
    let mono = f.pick(&["Consolas", "Cascadia Mono", "Courier New"]);
    let domain = f.domain();
    let mut marks = Marks::default();

    let mut main = String::from("<h1>API keys</h1>");
    // At least one of the new key and the webhook secret is on the page.
    let new_key = f.chance(0.7);
    let webhook = !new_key || f.chance(0.6);
    if new_key {
        let key = if f.chance(0.5) {
            f.stripe_key()
        } else {
            let key = f.api_key();
            if key.known_format {
                key.value
            } else {
                f.github_token()
            }
        };
        main += &format!(
            r#"<div class="banner">Here is your new secret key. Copy it now: you won't be able to see it again.<br><span class="keybox">{}</span></div>"#,
            marks.mark(API_KEY, &key)
        );
    }
    main +=
        "<h2>Keys</h2><table><tr><th>Name</th><th>Key</th><th>Created</th><th>Last used</th></tr>";
    for name in [
        "Production",
        "Staging",
        "CI pipeline",
        "Analytics export",
        "Mobile app",
    ]
    .iter()
    .take(f.between(2, 5))
    {
        let key = if f.chance(0.25) {
            marks.mark(DECOY_PUBLIC_KEY, &f.publishable_key())
        } else {
            marks.mark(DECOY_MASKED, &f.masked_key())
        };
        let used = f.pick(&["2 hours ago", "yesterday", "5 days ago", "never"]);
        main += &format!(
            r#"<tr><td>{name}</td><td class="mono">{key}</td><td>{}</td><td>{used}</td></tr>"#,
            f.date()
        );
    }
    main += "</table>";
    if webhook {
        main += &format!(
            r#"<h2>Webhook signing secret</h2><span class="keybox">{}</span>"#,
            marks.mark(API_KEY, &f.stripe_webhook_secret())
        );
    }
    if f.chance(0.6) {
        main += r#"<h2>Allowed IP addresses</h2><div class="chips">"#;
        for _ in 0..f.between(1, 4) {
            main += &format!("<span>{}</span>", marks.mark(IP, &f.ip()));
        }
        main += "</div>";
    }
    if f.chance(0.5) {
        main += "<h2>Team</h2><table><tr><th>Name</th><th>Email</th><th>Role</th></tr>";
        for _ in 0..f.between(2, 4) {
            let name = f.person();
            let email = f.email_for(&name);
            let role = f.pick(&["Owner", "Admin", "Developer", "Viewer"]);
            main += &format!(
                "<tr><td>{}</td><td>{}</td><td>{role}</td></tr>",
                esc(&name),
                marks.mark(EMAIL, &email)
            );
        }
        main += "</table>";
    }

    let mut nav = format!(
        r#"<div class="nav"><div class="logo">{}</div>"#,
        esc(&f.company())
    );
    for item in [
        "Overview", "API keys", "Webhooks", "Team", "Billing", "Logs", "Settings",
    ] {
        let on = if item == "API keys" {
            r#" class="on""#
        } else {
            ""
        };
        nav += &format!("<div{on}>{item}</div>");
    }
    nav += "</div>";
    let site = format!(r#"<div class="console">{nav}<div class="cmain">{main}</div></div>"#);
    let url = format!("https://dashboard.{domain}/settings/api-keys");
    let body = browser(f, "API keys", &url, &site);

    let width: u32 = f.pick(&[1280, 1440, 1600]);
    let height: u32 = f.pick(&[800, 900, 1000]);
    let style = ui_style(
        palette,
        font,
        font_px,
        mono,
        &format!("{BROWSER_CSS}{CONSOLE_CSS}"),
    );
    finish(
        ui_look("browser", palette, font, font_px),
        (width, height),
        &style,
        &body,
        marks,
    )
}

// Spreadsheet

const SHEET_CSS: &str = r#"
.sheet { background: #ffffff; color: #000000; font-family: var(--ui); font-size: var(--fs); }
.ribbon { height: 30px; flex: none; display: flex; gap: 20px; align-items: center; padding: 0 14px; font: 13px "Segoe UI"; background: #f3f3f3; color: #1f1f1f; }
.ribbon .on { border-bottom: 2px solid #107c41; font-weight: 600; }
.tools { height: 64px; flex: none; display: flex; gap: 10px; align-items: center; padding: 0 14px; border-bottom: 1px solid #d4d4d4; background: #f5f5f5; }
.tools i { width: 28px; height: 28px; border-radius: 4px; background: #e1e1e1; display: block; }
.tools .sep { width: 1px; height: 40px; background: #d4d4d4; }
.fbar { height: 28px; flex: none; display: flex; align-items: center; border-bottom: 1px solid #d4d4d4; font: 13px "Segoe UI"; white-space: nowrap; }
.fbar .ref { width: 90px; padding: 0 8px; border-right: 1px solid #d4d4d4; }
.fbar .fx { width: 40px; text-align: center; color: #666; font-style: italic; border-right: 1px solid #d4d4d4; }
.fbar .val { padding: 0 8px; }
.grid { flex: 1; min-height: 0; overflow: hidden; }
.grid table { border-collapse: collapse; table-layout: fixed; }
.grid td, .grid th { border: 1px solid #e1e1e1; height: 22px; padding: 0 5px; white-space: nowrap; overflow: hidden; }
.grid th { background: #f3f3f3; color: #444444; font: 12px "Segoe UI"; text-align: center; }
.grid td.h { font-weight: 700; }
.grid td.sel { outline: 2px solid #107c41; outline-offset: -2px; }
.grid td.num { text-align: right; }
.sheets { height: 30px; flex: none; display: flex; align-items: flex-end; gap: 2px; padding-left: 40px; background: #f3f3f3; border-top: 1px solid #d4d4d4; font: 12px "Segoe UI"; }
.sheets span { padding: 5px 16px; }
.sheets .on { background: #ffffff; color: #107c41; font-weight: 600; border-bottom: 2px solid #107c41; }
.status { height: 24px; flex: none; display: flex; align-items: center; padding: 0 12px; font: 12px "Segoe UI"; background: #f3f3f3; color: #444444; }
"#;

/// One spreadsheet cell: its text, and its label if it's marked.
struct Cell {
    text: String,
    label: Option<&'static str>,
    number: bool,
}

fn plain(text: impl Into<String>) -> Cell {
    Cell {
        text: text.into(),
        label: None,
        number: false,
    }
}

fn marked(label: &'static str, text: impl Into<String>) -> Cell {
    Cell {
        text: text.into(),
        label: Some(label),
        number: false,
    }
}

fn amount(f: &mut Fake) -> Cell {
    let dollars = f.between(120, 48_000);
    let cents = f.below(100);
    let text = if dollars >= 1000 {
        format!("{},{:03}.{cents:02}", dollars / 1000, dollars % 1000)
    } else {
        format!("{dollars}.{cents:02}")
    };
    Cell {
        text,
        label: None,
        number: true,
    }
}

/// File name, sheet name, columns with their widths, and the rows below the header.
type Sheet = (
    &'static str,
    &'static str,
    Vec<(&'static str, u32)>,
    Vec<Vec<Cell>>,
);

pub fn spreadsheet(f: &mut Fake, sensitive: bool) -> Page {
    let font = f.pick(&["Calibri", "Calibri", "Arial", "Segoe UI"]);
    let font_px: f32 = f.pick(&[14.67, 14.67, 13.33]);
    let rows = f.between(10, 22);

    let (file, sheet, columns, mut cells): Sheet = if sensitive {
        let columns = vec![
            ("Name", 150),
            ("Email", 260),
            ("Phone", 160),
            ("Card number", 190),
            ("Last IP", 130),
            ("Order", 150),
        ];
        let cells = (0..rows)
            .map(|_| {
                let name = f.person();
                let email = f.email_for(&name);
                vec![
                    plain(name),
                    marked(EMAIL, email),
                    marked(PHONE, f.phone()),
                    if f.chance(0.7) {
                        marked(CARD, f.card())
                    } else {
                        marked(DECOY_MASKED, f.masked_card())
                    },
                    marked(IP, f.ip()),
                    marked(DECOY_NUMBER, f.order_number()),
                ]
            })
            .collect();
        ("customers.xlsx", "Customers", columns, cells)
    } else {
        let columns = vec![
            ("Category", 150),
            ("Jan", 100),
            ("Feb", 100),
            ("Mar", 100),
            ("Q1", 110),
            ("Notes", 230),
        ];
        let categories = [
            "Rent",
            "Payroll",
            "Software",
            "Travel",
            "Marketing",
            "Office",
            "Utilities",
            "Insurance",
            "Training",
            "Hardware",
            "Legal",
            "Events",
        ];
        let cells = (0..rows.min(categories.len()))
            .map(|i| {
                let note = match f.below(4) {
                    0 => marked(DECOY_NUMBER, f.order_number()),
                    1 => plain(format!("renews {}", f.date())),
                    2 => marked(DECOY_TIMESTAMP, f.date()),
                    _ => plain(""),
                };
                vec![
                    plain(categories[i]),
                    amount(f),
                    amount(f),
                    amount(f),
                    amount(f),
                    note,
                ]
            })
            .collect();
        ("budget-2026.xlsx", "Q1", columns, cells)
    };

    cells.insert(0, columns.iter().map(|(name, _)| plain(*name)).collect());

    let mut marks = Marks::default();
    let (active_row, active_col) = (f.between(1, cells.len() - 1), f.below(columns.len()));
    let letters = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J"];
    let active = &cells[active_row][active_col];
    let formula = match active.label {
        Some(label) => marks.mark(label, &active.text),
        None => esc(&active.text),
    };
    let reference = format!("{}{}", letters[active_col], active_row + 1);

    let extra = 3;
    let mut table = String::from(r#"<table><colgroup><col style="width:40px">"#);
    for (_, width) in &columns {
        table += &format!(r#"<col style="width:{width}px">"#);
    }
    for _ in 0..extra {
        table += r#"<col style="width:90px">"#;
    }
    table += "</colgroup><tr><th></th>";
    for letter in &letters[..columns.len() + extra] {
        table += &format!("<th>{letter}</th>");
    }
    table += "</tr>";
    for (r, row) in cells.iter().enumerate() {
        table += &format!("<tr><th>{}</th>", r + 1);
        for (c, cell) in row.iter().enumerate() {
            let mut class = Vec::new();
            if r == 0 {
                class.push("h");
            }
            if cell.number {
                class.push("num");
            }
            if (r, c) == (active_row, active_col) {
                class.push("sel");
            }
            let text = match cell.label {
                Some(label) => marks.mark(label, &cell.text),
                None => esc(&cell.text),
            };
            table += &format!(r#"<td class="{}">{text}</td>"#, class.join(" "));
        }
        table += &"<td></td>".repeat(extra);
        table += "</tr>";
    }
    table += "</table>";

    let mut body = String::from(r#"<div class="app sheet">"#);
    if f.chance(0.6) {
        body += &title_bar(file);
    }
    body += r#"<div class="ribbon"><span>File</span><span class="on">Home</span><span>Insert</span><span>Page Layout</span><span>Formulas</span><span>Data</span><span>Review</span><span>View</span></div>"#;
    body += r#"<div class="tools"><i></i><i></i><span class="sep"></span><i></i><i></i><i></i><span class="sep"></span><i></i><i></i></div>"#;
    body += &format!(
        r#"<div class="fbar"><span class="ref">{reference}</span><span class="fx">fx</span><span class="val">{formula}</span></div>"#
    );
    body += &format!(
        r#"<div class="grid">{table}</div><div class="sheets"><span class="on">{sheet}</span><span>Sheet2</span><span>+</span></div><div class="status">Ready</div></div>"#
    );

    let table_width: u32 = 40 + columns.iter().map(|(_, w)| w).sum::<u32>() + extra as u32 * 90;
    let width = table_width.max(f.pick(&[1100, 1280]));
    let height =
        32 + 30 + 64 + 28 + 30 + 24 + 24 * (cells.len() as u32 + 1) + f.pick(&[0, 48, 120]);
    let style = format!(
        ":root{{--title:#f3f3f3;--titlefg:#1f1f1f;--ui:\"{font}\";--fs:{font_px}px;}}{SHEET_CSS}"
    );
    let look = Look {
        app: "spreadsheet",
        theme: "light",
        palette: "light",
        font,
        font_px,
    };
    finish(look, (width, height), &style, &body, marks)
}

// The system's About page

const SETTINGS_CSS: &str = r#"
.settings { background: var(--bg); color: var(--fg); font-family: "Segoe UI"; font-size: 14px; }
.scols { display: flex; flex: 1; min-height: 0; }
.snav { width: 280px; flex: none; padding: 16px 12px; overflow: hidden; }
.snav .user { display: flex; gap: 12px; align-items: center; padding: 8px 8px 18px; white-space: nowrap; }
.snav .av { width: 56px; height: 56px; border-radius: 50%; color: #fff; display: flex; align-items: center; justify-content: center; font-size: 20px; flex: none; }
.snav .muted { color: var(--muted); font-size: 12px; }
.snav .search { border: 1px solid var(--border); border-radius: 4px; padding: 6px 10px; color: var(--muted); margin-bottom: 12px; background: var(--input); }
.snav .it { padding: 9px 12px; border-radius: 4px; white-space: nowrap; }
.snav .it.on { background: var(--sel); }
.smain { flex: 1; min-width: 0; padding: 20px 36px; overflow: hidden; }
.smain h1 { font-size: 28px; font-weight: 600; margin: 0 0 20px; }
.panel { background: var(--panel); border: 1px solid var(--border); border-radius: 6px; padding: 14px 18px; margin-bottom: 10px; }
.panel h3 { margin: 0 0 12px; font-size: 14px; font-weight: 600; }
.panel .big { font-size: 20px; font-weight: 600; }
.kv { display: flex; padding: 5px 0; white-space: nowrap; }
.kv > span:first-child { width: 220px; flex: none; color: var(--muted); }
"#;

pub fn settings(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let mut marks = Marks::default();
    let name = f.person();
    let host = f.hostname();
    let build = f.between(1000, 4000);
    let pack = format!("1000.26100.{}.0", f.between(10, 99));
    let product = format!("00330-{}-{}-AA{}", f.digits(5), f.digits(5), f.digits(3));

    let kv = |key: &str, value: String| {
        format!(r#"<div class="kv"><span>{key}</span><span>{value}</span></div>"#)
    };
    let device = [
        kv("Device name", esc(&host)),
        kv(
            "Processor",
            "Intel(R) Core(TM) i7-1165G7 @ 2.80GHz   2.80 GHz".to_string(),
        ),
        kv("Installed RAM", "16.0 GB (15.7 GB usable)".to_string()),
        kv(
            "Device ID",
            marks.mark(DECOY_UUID, &f.uuid().to_uppercase()),
        ),
        kv("Product ID", marks.mark(DECOY_NUMBER, &product)),
        kv(
            "System type",
            "64-bit operating system, x64-based processor".to_string(),
        ),
        kv(
            "Pen and touch",
            "No pen or touch input is available for this display".to_string(),
        ),
    ]
    .concat();
    let windows = [
        kv("Edition", "Windows 11 Pro".to_string()),
        kv("Version", "24H2".to_string()),
        kv("Installed on", marks.mark(DECOY_TIMESTAMP, &f.date())),
        kv("OS build", format!("26100.{build}")),
        kv(
            "Experience",
            format!(
                "Windows Feature Experience Pack {}",
                marks.mark(DECOY_VERSION, &pack)
            ),
        ),
    ]
    .concat();

    let mut nav = format!(
        r#"<div class="snav"><div class="user">{}<div>{}<div class="muted">Local Account</div></div></div><div class="search">Find a setting</div>"#,
        avatar(f, &name),
        esc(&name)
    );
    for item in [
        "System",
        "Bluetooth &amp; devices",
        "Network &amp; internet",
        "Personalization",
        "Apps",
        "Accounts",
        "Time &amp; language",
        "Gaming",
        "Accessibility",
        "Privacy &amp; security",
        "Windows Update",
    ] {
        let on = if item == "System" { " on" } else { "" };
        nav += &format!(r#"<div class="it{on}">{item}</div>"#);
    }
    nav += "</div>";

    let mut body = String::from(r#"<div class="app settings">"#);
    if f.chance(0.6) {
        body += &title_bar("Settings");
    }
    body += &format!(
        r#"<div class="scols">{nav}<div class="smain"><h1>System › About</h1><div class="panel"><div class="big">{}</div><div>Laptop 14</div></div><div class="panel"><h3>Device specifications</h3>{device}</div><div class="panel"><h3>Windows specifications</h3>{windows}</div></div></div></div>"#,
        esc(&host)
    );

    let width: u32 = f.pick(&[1100, 1280, 1440]);
    let height: u32 = f.pick(&[760, 860]);
    let style = format!(":root{{{}}}{SETTINGS_CSS}", palette.vars);
    finish(
        ui_look("settings", palette, "Segoe UI", 14.0),
        (width, height),
        &style,
        &body,
        marks,
    )
}
