//! Screens of tools that show secrets in tables, panels and dialogs: a page
//! of shared logins, an API client, a database viewer, the browser's developer
//! tools, a router's settings, a build log, a new key, a password manager and
//! an invitation to a call. The access report has nothing to hide: it's a
//! table about passwords that holds none.

use super::code::{code_with, highlight};
use super::office::{BROWSER_CSS, UI_PALETTES, UiPalette, browser, ui_look, ui_style};
use super::*;

/// The colors of code in a panel, on light and dark.
const LIGHT_CODE: &str = ".key { color: #0451a5; } .str { color: #a31515; } .num { color: #098658; } .kw { color: #0000ff; } .fn { color: #795e26; } .com { color: #008000; }";
const DARK_CODE: &str = ".key { color: #9cdcfe; } .str { color: #ce9178; } .num { color: #b5cea8; } .kw { color: #569cd6; } .fn { color: #dcdcaa; } .com { color: #6a9955; }";

const TABLE_CSS: &str = r#"
table { border-collapse: collapse; }
th, td { text-align: left; padding: 8px 14px; border-bottom: 1px solid var(--border); white-space: nowrap; }
th { font-weight: 600; color: var(--muted); }
td.mono { font-family: var(--mono); font-size: .92em; }
td.right, th.right { text-align: right; }
td.mid, th.mid { text-align: center; }
"#;

fn code_colors(palette: &UiPalette) -> &'static str {
    if palette.theme() == "dark" {
        DARK_CODE
    } else {
        LIGHT_CODE
    }
}

/// A cell's class and its HTML.
type Cell = (&'static str, String);

fn table(headers: &[Cell], rows: &[Vec<Cell>]) -> String {
    let mut html = String::from("<table><tr>");
    for (class, header) in headers {
        html += &format!(r#"<th class="{class}">{header}</th>"#);
    }
    html += "</tr>";
    for row in rows {
        html += "<tr>";
        for (class, cell) in row {
            html += &format!(r#"<td class="{class}">{cell}</td>"#);
        }
        html += "</tr>";
    }
    html + "</table>"
}

// Shared logins

const WIKI_CSS: &str = r#"
.wiki { padding: 28px 40px; }
.wiki h1 { font-size: 1.6em; margin: 0 0 8px; }
.wiki p { color: var(--muted); margin: 0 0 18px; }
"#;

const SERVICES: &[&str] = &[
    "Office Wi-Fi",
    "Guest Wi-Fi",
    "Printer",
    "NAS",
    "Router",
    "Staging server",
    "Backup server",
    "Door system",
    "CRM",
    "Camera",
    "VPN",
    "Shipping portal",
];
/// Passwords that are ordinary words: only the column says what they are.
pub(super) const WEAK_PASSWORDS: &[&str] = &["welcome", "changeme", "letmein", "printer"];

/// A wiki page with a table of logins.
pub fn logins(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(UI_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 15.0]);
    let mono = f.pick(MONO_FONTS);
    let domain = f.domain();
    let mut marks = Marks::default();

    let (with_ip, with_phone, with_date) = (f.chance(0.6), f.chance(0.5), f.chance(0.6));
    let value = if f.chance(0.5) { "mono" } else { "" };
    let mut headers = vec![
        ("", f.pick(&["Service", "System", "Device"])),
        ("", f.pick(&["User", "Username", "Login"])),
        (
            "",
            f.pick(&["Password", "Password", "Pass", "Admin password"]),
        ),
    ];
    if with_ip {
        headers.push(("", f.pick(&["IP address", "IP", "LAN IP"])));
    }
    if with_phone {
        headers.push(("", f.pick(&["Support phone", "Phone", "Mobile"])));
    }
    if with_date {
        headers.push(("", "Changed"));
    }
    let headers: Vec<Cell> = headers.iter().map(|(c, h)| (*c, h.to_string())).collect();

    let mut services = SERVICES.to_vec();
    f.shuffle(&mut services);
    let mut rows = Vec::new();
    for (n, service) in services[..f.between(4, 10)].iter().enumerate() {
        let user = if f.chance(0.25) {
            marks.mark(EMAIL, &f.email())
        } else {
            f.pick(&["admin", "root", "office", "svc_backup", "guest"])
                .to_string()
        };
        let password = match f.below(8) {
            0 if n > 0 => marks.mark(DECOY_MASKED, "••••••••••"),
            1 if n > 0 => marks.mark(PASSWORD, f.pick(WEAK_PASSWORDS)),
            _ => marks.mark(PASSWORD, &f.password()),
        };
        let mut row = vec![("", service.to_string()), (value, user), (value, password)];
        if with_ip {
            let ip = if f.chance(0.85) {
                marks.mark(IP, &f.private_ip())
            } else {
                "DHCP".to_string()
            };
            row.push((value, ip));
        }
        if with_phone {
            row.push(("", marks.mark(PHONE, &f.phone())));
        }
        if with_date {
            row.push(("", marks.mark(DECOY_TIMESTAMP, &f.date())));
        }
        rows.push(row);
    }

    let site = format!(
        r#"<div class="wiki"><h1>Shared logins</h1><p>Last edited by {} on {}. Ask before changing any of these.</p>{}</div>"#,
        esc(&f.person()),
        f.date(),
        table(&headers, &rows)
    );
    let url = format!("https://wiki.{domain}/it/shared-logins");
    let body = browser(f, "Shared logins", &url, &site);
    let size = (f.pick(&[1100, 1280, 1440]), f.pick(&[640, 760, 860]));
    let css = format!("{BROWSER_CSS}{TABLE_CSS}{WIKI_CSS}");
    let style = ui_style(palette, font, font_px, mono, &css);
    finish(
        ui_look("browser", palette, font, font_px),
        size,
        &style,
        &body,
        marks,
    )
}

/// A page about who has which kind of login: the same headers as a table of
/// secrets, over words, dates and versions.
pub fn access_report(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(UI_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 15.0]);
    let domain = f.domain();
    let mut marks = Marks::default();

    let headers: Vec<Cell> = [
        "User",
        "Password",
        "Token",
        "Phone",
        "Last change",
        "Client version",
    ]
    .iter()
    .map(|header| ("", header.to_string()))
    .collect();
    let mut rows = Vec::new();
    for _ in 0..f.between(6, 14) {
        rows.push(vec![
            ("", esc(&f.person())),
            (
                "",
                f.pick(&[
                    "Set",
                    "Expired",
                    "Never changed",
                    "Weak",
                    "Reset 2 days ago",
                ])
                .to_string(),
            ),
            (
                "",
                f.pick(&[
                    "Active",
                    "Revoked",
                    "None",
                    "2 active",
                    "Expires in 14 days",
                ])
                .to_string(),
            ),
            (
                "",
                f.pick(&["Verified", "Not verified", "Added"]).to_string(),
            ),
            ("", marks.mark(DECOY_TIMESTAMP, &f.date())),
            ("", marks.mark(DECOY_VERSION, &f.version())),
        ]);
    }
    let site = format!(
        r#"<div class="wiki"><h1>Access report</h1><p>{} of 214 people, week {}</p>{}</div>"#,
        rows.len(),
        f.between(1, 52),
        table(&headers, &rows)
    );
    let url = format!("https://admin.{domain}/reports/access");
    let body = browser(f, "Access report", &url, &site);
    let size = (f.pick(&[1100, 1280, 1440]), f.pick(&[640, 760, 860]));
    let css = format!("{BROWSER_CSS}{TABLE_CSS}{WIKI_CSS}");
    let style = ui_style(palette, font, font_px, "Consolas", &css);
    finish(
        ui_look("browser", palette, font, font_px),
        size,
        &style,
        &body,
        marks,
    )
}

// API client

const CLIENT_CSS: &str = r#"
.client { background: var(--bg); color: var(--fg); font-family: var(--ui); font-size: var(--fs); }
.cols { display: flex; flex: 1; min-height: 0; }
.tree { width: 230px; flex: none; background: var(--panel); border-right: 1px solid var(--border); padding: 10px 0; overflow: hidden; }
.tree div { padding: 6px 14px; white-space: nowrap; }
.tree b, .req b { font-size: .8em; margin-right: 8px; color: #0a8a3f; }
.work { flex: 1; min-width: 0; display: flex; flex-direction: column; overflow: hidden; }
.req { flex: none; display: flex; align-items: center; margin: 12px 14px 4px; height: 36px; border: 1px solid var(--border); border-radius: 4px; padding: 0 12px; white-space: nowrap; overflow: hidden; }
.req .send { margin-left: auto; background: var(--accent); color: var(--accentfg); border-radius: 4px; padding: 4px 18px; }
.tabs { flex: none; display: flex; gap: 22px; padding: 8px 16px 0; border-bottom: 1px solid var(--border); color: var(--muted); white-space: nowrap; }
.tabs span { padding-bottom: 7px; }
.tabs .on { color: var(--fg); border-bottom: 2px solid #ff6c37; }
.client table { margin: 6px 14px 14px; }
.client th, .client td { padding: 5px 12px; border: 1px solid var(--border); }
.json { flex: 1; min-height: 0; overflow: hidden; font-family: var(--mono); font-size: .95em; line-height: 1.5; padding: 8px 16px; }
.json div { white-space: pre; }
.json .n { color: var(--muted); display: inline-block; width: 30px; }
"#;

/// An app for trying out APIs: the request's headers, and what came back.
pub fn api_client(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(&["Segoe UI", "Segoe UI", "Arial"]);
    let font_px: f32 = f.pick(&[12.0, 13.0, 14.0]);
    let mono = f.pick(&["Consolas", "Cascadia Mono", "Courier New"]);
    let domain = f.domain();
    let mut marks = Marks::default();

    let mut address = format!("https://api.{domain}/v1/customers?limit=2");
    if f.chance(0.4) {
        address = format!(
            "{address}&amp;api_key={}",
            marks.mark(ENV_SECRET, &f.hex(32))
        );
    }
    let bearer = match f.below(3) {
        0 => marks.mark(JWT, &f.jwt()),
        1 => marks.mark(API_KEY, &f.stripe_key()),
        _ => marks.mark(ENV_SECRET, &f.env_secret()),
    };
    let mut headers = vec![
        ("Authorization", format!("Bearer {bearer}")),
        ("Accept", "application/json".to_string()),
        ("X-Request-Id", marks.mark(DECOY_UUID, &f.uuid())),
        ("User-Agent", "ApiClient/11.42.3".to_string()),
    ];
    if f.chance(0.5) {
        headers.push(("X-Api-Key", marks.mark(ENV_SECRET, &f.hex(40))));
    }
    if f.chance(0.5) {
        headers.push(("X-Forwarded-For", marks.mark(IP, &f.public_ip())));
    }
    f.shuffle(&mut headers);
    let rows: Vec<Vec<Cell>> = headers
        .into_iter()
        .map(|(key, value)| vec![("", key.to_string()), ("", value), ("", String::new())])
        .collect();
    let titles = ["Key", "Value", "Description"].map(|title| ("", title.to_string()));

    let mut lines = vec![highlight("{"), highlight("  \"data\": [")];
    let people = f.between(1, 2);
    for n in 0..people {
        lines.push(highlight("    {"));
        lines.extend(customer(f));
        lines.push(highlight(if n + 1 < people { "    }," } else { "    }" }));
    }
    lines.push(highlight("  ],"));
    lines.push(highlight("  \"has_more\": true"));
    lines.push(highlight("}"));
    let json: String = lines
        .iter()
        .enumerate()
        .map(|(n, line)| {
            let line = render(line, &mut marks);
            format!(r#"<div><span class="n">{}</span>{line}</div>"#, n + 1)
        })
        .collect();

    let mut tree = String::from(r#"<div class="tree">"#);
    for (method, name) in [
        ("GET", "List customers"),
        ("GET", "Get customer"),
        ("POST", "Create customer"),
        ("GET", "List invoices"),
        ("DEL", "Delete invoice"),
    ] {
        tree += &format!("<div><b>{method}</b>{name}</div>");
    }
    tree += "</div>";
    let body = format!(
        r#"<div class="app client">{}<div class="cols">{tree}<div class="work"><div class="req"><b>GET</b><span>{address}</span><span class="send">Send</span></div><div class="tabs"><span>Params</span><span>Authorization</span><span class="on">Headers ({})</span><span>Body</span><span>Tests</span></div>{}<div class="tabs"><span class="on">Body</span><span>Cookies</span><span>Headers (12)</span><span>200 OK</span><span>{} ms</span><span>1.4 KB</span></div><div class="json">{json}</div></div></div></div>"#,
        title_bar("Billing API"),
        rows.len(),
        table(&titles, &rows),
        f.between(40, 900),
    );
    let size = (f.pick(&[1200, 1366, 1500]), f.pick(&[800, 900, 1000]));
    let css = format!("{TABLE_CSS}{CLIENT_CSS}{}", code_colors(palette));
    let style = ui_style(palette, font, font_px, mono, &css);
    finish(
        ui_look("api client", palette, font, font_px),
        size,
        &style,
        &body,
        marks,
    )
}

/// One customer in an API's answer.
fn customer(f: &mut Fake) -> Vec<Vec<Tok>> {
    let name = f.person();
    let email = f.email_for(&name);
    let field = |key: &str, value: Tok| code_with(&format!("      \"{key}\": "), value, ",");
    let mut lines = vec![
        field("id", m("str", DECOY_UUID, f.uuid())),
        field("name", t("str", name)),
        field("email", m("str", EMAIL, email)),
        field("phone", m("str", PHONE, f.phone())),
        field("last_ip", m("str", IP, f.ip())),
        field("card", m("str", DECOY_MASKED, f.masked_card())),
    ];
    if f.chance(0.5) {
        lines.push(field("api_token", m("str", ENV_SECRET, f.hex(32))));
    }
    lines.push(code_with(
        "      \"created_at\": ",
        m("str", DECOY_TIMESTAMP, f.timestamp()),
        "",
    ));
    lines
}

// Database viewer

const DATABASE_CSS: &str = r#"
.db { background: var(--bg); color: var(--fg); font-family: var(--ui); font-size: var(--fs); }
.dcols { display: flex; flex: 1; min-height: 0; }
.objects { width: 200px; flex: none; background: var(--panel); border-right: 1px solid var(--border); padding: 8px 0; overflow: hidden; }
.objects div { padding: 4px 12px; white-space: nowrap; }
.objects .on { background: var(--sel); }
.dmain { flex: 1; min-width: 0; display: flex; flex-direction: column; overflow: hidden; }
.sql { flex: none; font-family: var(--mono); padding: 10px 14px; line-height: 1.5; border-bottom: 1px solid var(--border); }
.sql div { white-space: pre; }
.db th, .db td { border: 1px solid var(--border); padding: 4px 9px; }
.db th { background: var(--panel); }
.foot { flex: none; margin-top: auto; background: var(--panel); padding: 5px 12px; border-top: 1px solid var(--border); color: var(--muted); white-space: nowrap; }
"#;

/// A database client: a query, and the rows it found.
pub fn database(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(&["Segoe UI", "Segoe UI", "Tahoma", "Consolas"]);
    let font_px: f32 = f.pick(&[12.0, 12.0, 13.0]);
    let mono = f.pick(&["Consolas", "Cascadia Mono", "Courier New"]);
    let mut marks = Marks::default();

    // Phone numbers kept as numbers have no signs, and line up on the right.
    let digits = f.chance(0.4);
    let with_token = f.chance(0.5);
    let with_card = f.chance(0.4);
    let mut headers: Vec<Cell> = [("right", "id"), ("", "name"), ("", "email")]
        .map(|(class, name)| (class, name.to_string()))
        .into();
    headers.push(if digits {
        (f.pick(&["", "right"]), "phone".to_string())
    } else {
        ("", "phone".to_string())
    });
    headers.push(("", f.pick(&["last_ip", "ip", "signup_ip"]).to_string()));
    if with_card {
        headers.push(("", "card_number".to_string()));
    }
    if with_token {
        headers.push(("", f.pick(&["api_token", "reset_token"]).to_string()));
    }
    headers.push(("", "created_at".to_string()));

    let mut id = f.between(1000, 90_000);
    let mut rows = Vec::new();
    for _ in 0..f.between(8, 18) {
        id += f.between(1, 40);
        let name = f.person();
        let email = f.email_for(&name);
        let phone = if digits { f.phone_digits() } else { f.phone() };
        let mut row = vec![
            ("right", id.to_string()),
            ("", esc(&name)),
            ("", marks.mark(EMAIL, &email)),
            (if digits { "right" } else { "" }, marks.mark(PHONE, &phone)),
            ("", marks.mark(IP, &f.ip())),
        ];
        if with_card {
            row.push(("", marks.mark(CARD, &f.card())));
        }
        if with_token {
            let token = if f.chance(0.75) {
                marks.mark(ENV_SECRET, &f.hex(32))
            } else {
                "NULL".to_string()
            };
            row.push(("", token));
        }
        row.push(("", marks.mark(DECOY_TIMESTAMP, &f.timestamp())));
        rows.push(row);
    }

    let mut query = vec![highlight("SELECT * FROM customers")];
    if f.chance(0.5) {
        query.push(vec![
            t("kw", "WHERE"),
            t("", " email = "),
            t("str", "'"),
            m("str", EMAIL, f.email()),
            t("str", "'"),
        ]);
    }
    query.push(vec![
        t("kw", "ORDER BY"),
        t("", " id "),
        t("kw", "LIMIT"),
        t("num", " 100;"),
    ]);
    let query: String = query
        .iter()
        .map(|line| format!("<div>{}</div>", render(line, &mut marks)))
        .collect();

    let mut objects = String::from(r#"<div class="objects">"#);
    for name in [
        "billing",
        "Tables",
        "customers",
        "invoices",
        "payments",
        "sessions",
        "Views",
    ] {
        let on = if name == "customers" {
            r#" class="on""#
        } else {
            ""
        };
        objects += &format!("<div{on}>{name}</div>");
    }
    objects += "</div>";
    let host = marks.mark(IP, &f.private_ip());
    let body = format!(
        r#"<div class="app db">{}<div class="dcols">{objects}<div class="dmain"><div class="sql">{query}</div>{}<div class="foot">postgres@{host}:5432 / billing   {} rows, {} ms</div></div></div></div>"#,
        title_bar("customers - Database client"),
        table(&headers, &rows),
        rows.len(),
        f.between(2, 90)
    );
    let size = (f.pick(&[1366, 1500, 1600]), f.pick(&[720, 800, 900]));
    let css = format!("{TABLE_CSS}{DATABASE_CSS}{}", code_colors(palette));
    let style = ui_style(palette, font, font_px, mono, &css);
    finish(
        ui_look("database", palette, font, font_px),
        size,
        &style,
        &body,
        marks,
    )
}

// Developer tools

const DEVTOOLS_CSS: &str = r#"
.dev { background: var(--bg); color: var(--fg); font-family: var(--ui); font-size: var(--fs); }
.dtabs { height: 30px; flex: none; display: flex; align-items: center; gap: 18px; padding: 0 14px; background: var(--panel); border-bottom: 1px solid var(--border); white-space: nowrap; }
.dtabs .on { color: var(--accent); border-bottom: 2px solid var(--accent); padding: 5px 0; }
.vcols { display: flex; flex: 1; min-height: 0; }
.side { width: 210px; flex: none; border-right: 1px solid var(--border); padding: 8px 0; overflow: hidden; }
.side div { padding: 4px 14px; white-space: nowrap; }
.side .on { background: var(--sel); }
.view { flex: 1; min-width: 0; padding: 4px 0; overflow: hidden; }
.dev th, .dev td { padding: 3px 10px; border: 1px solid var(--border); }
.dev td { max-width: 620px; overflow: hidden; text-overflow: ellipsis; }
.view h4 { margin: 10px 12px 4px; font-size: 1em; }
.hd { display: flex; padding: 2px 12px 2px 24px; line-height: 1.5; }
.hd b { width: 170px; flex: none; font-weight: 600; color: var(--muted); }
.hd span { white-space: nowrap; }
"#;

/// The browser's developer tools: what a site keeps, or a request's headers.
pub fn devtools(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(&["Segoe UI", "Consolas"]);
    let font_px: f32 = f.pick(&[12.0, 12.0, 13.0]);
    let domain = f.domain();
    let mut marks = Marks::default();

    let kind = f.below(3);
    let storage = kind < 2;
    let (side, view) = if kind == 0 {
        let session = match f.below(4) {
            0 => ("PHPSESSID", f.hex(26)),
            1 => ("connect.sid", format!("s%3A{}", f.env_secret())),
            2 => ("sessionid", f.hex(32)),
            _ => ("__Host-session", f.env_secret()),
        };
        let mut cookies = vec![
            (session.0, marks.mark(ENV_SECRET, &session.1)),
            (
                "_ga",
                marks.mark(
                    DECOY_NUMBER,
                    &format!("GA1.2.{}.{}", f.digits(9), f.digits(10)),
                ),
            ),
            ("theme", "dark".to_string()),
            ("locale", "en-GB".to_string()),
            ("csrf_token", marks.mark(ENV_SECRET, &f.hex(40))),
        ];
        f.shuffle(&mut cookies);
        let titles = ["Name", "Value", "Domain", "Path", "Expires", "HttpOnly"]
            .map(|title| ("", title.to_string()));
        let rows: Vec<Vec<Cell>> = cookies
            .into_iter()
            .map(|(name, value)| {
                vec![
                    ("", name.to_string()),
                    ("", value),
                    ("", format!("app.{domain}")),
                    ("", "/".to_string()),
                    (
                        "",
                        f.pick(&["Session", "2027-01-14", "2026-12-01"]).to_string(),
                    ),
                    ("mid", f.pick(&["✓", ""]).to_string()),
                ]
            })
            .collect();
        let side = [
            ("Storage", false),
            ("Local storage", false),
            ("Session storage", false),
            ("IndexedDB", false),
            ("Cookies", true),
        ];
        (side.to_vec(), table(&titles, &rows))
    } else if storage {
        let mut values = vec![
            ("access_token", marks.mark(JWT, &f.jwt())),
            ("theme", "dark".to_string()),
            ("sidebar_open", "true".to_string()),
            ("visitor", marks.mark(DECOY_UUID, &f.uuid())),
            ("app_version", marks.mark(DECOY_VERSION, &f.version())),
        ];
        if f.chance(0.7) {
            values.push(("refresh_token", marks.mark(ENV_SECRET, &f.env_secret())));
        }
        if f.chance(0.6) {
            values.push(("user_email", marks.mark(EMAIL, &f.email())));
        }
        if f.chance(0.5) {
            values.push(("maps_key", marks.mark(API_KEY, &f.google_key())));
        }
        f.shuffle(&mut values);
        let rows: Vec<Vec<Cell>> = values
            .into_iter()
            .map(|(key, value)| vec![("", key.to_string()), ("", value)])
            .collect();
        let titles = ["Key", "Value"].map(|title| ("", title.to_string()));
        let side = [
            ("Storage", false),
            ("Local storage", true),
            ("Session storage", false),
            ("IndexedDB", false),
            ("Cookies", false),
        ];
        (side.to_vec(), table(&titles, &rows))
    } else {
        let line = |name: &str, value: String| {
            format!(r#"<div class="hd"><b>{name}</b><span>{value}</span></div>"#)
        };
        let mut view = String::from("<h4>General</h4>");
        view += &line("Request URL:", format!("https://api.{domain}/v1/session"));
        view += &line("Request method:", "GET".to_string());
        view += &line("Status code:", "200 OK".to_string());
        view += &line(
            "Remote address:",
            format!("{}:443", marks.mark(IP, &f.public_ip())),
        );
        view += "<h4>Response headers</h4>";
        view += &line("content-type:", "application/json".to_string());
        view += &line("etag:", format!("W/\"{}\"", f.hex(27)));
        let cookie = marks.mark(ENV_SECRET, &f.hex(32));
        view += &line(
            "set-cookie:",
            format!("session_token={cookie}; Path=/; HttpOnly; Secure"),
        );
        view += "<h4>Request headers</h4>";
        view += &line("accept:", "application/json, text/plain, */*".to_string());
        let bearer = if f.chance(0.6) {
            marks.mark(JWT, &f.jwt())
        } else {
            marks.mark(ENV_SECRET, &f.env_secret())
        };
        view += &line("authorization:", format!("Bearer {bearer}"));
        if f.chance(0.6) {
            let key = marks.mark(ENV_SECRET, &f.hex(40));
            view += &line("x-api-key:", key);
        }
        view += &line("x-request-id:", marks.mark(DECOY_UUID, &f.uuid()));
        let side = [
            ("Name", false),
            ("session", true),
            ("customers?limit=20", false),
            ("main.8f3c21.js", false),
            ("logo.svg", false),
        ];
        (side.to_vec(), view)
    };

    let mut left = String::from(r#"<div class="side">"#);
    for (name, on) in side {
        let on = if on { r#" class="on""# } else { "" };
        left += &format!("<div{on}>{name}</div>");
    }
    left += "</div>";
    let tabs: String = [
        "Elements",
        "Console",
        "Sources",
        "Network",
        "Performance",
        "Application",
    ]
    .iter()
    .map(|tab| {
        let open = if storage { "Application" } else { "Network" };
        let on = if *tab == open { r#" class="on""# } else { "" };
        format!("<span{on}>{tab}</span>")
    })
    .collect();
    let body = format!(
        r#"<div class="app dev"><div class="dtabs">{tabs}</div><div class="vcols">{left}<div class="view">{view}</div></div></div>"#
    );
    let size = (f.pick(&[1366, 1500, 1600]), f.pick(&[420, 500, 620]));
    let css = format!("{TABLE_CSS}{DEVTOOLS_CSS}");
    let style = ui_style(palette, font, font_px, "Consolas", &css);
    finish(
        ui_look("developer tools", palette, font, font_px),
        size,
        &style,
        &body,
        marks,
    )
}

// Router

const ROUTER_CSS: &str = r#"
.router { padding: 24px 40px; }
.router h1 { font-size: 1.4em; margin: 0 0 6px; }
.router h2 { font-size: 1.05em; margin: 22px 0 6px; color: var(--accent); }
.set { display: flex; padding: 6px 0; border-bottom: 1px solid var(--border); white-space: nowrap; }
.set span:first-child { width: 230px; flex: none; color: var(--muted); }
"#;

/// A router's settings page.
pub fn router(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(UI_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 15.0]);
    let mut marks = Marks::default();
    let set = |name: &str, value: String| {
        format!(r#"<div class="set"><span>{name}</span><span>{value}</span></div>"#)
    };
    let own = f.private_ip();
    let network = own
        .rsplit_once('.')
        .map_or("10.0.0", |(net, _)| net)
        .to_string();

    let mut page = String::from("<h1>Network status</h1><h2>Internet</h2>");
    page += &set("Connection", "Connected (PPPoE)".to_string());
    let wan = f.pick(&["WAN IP address", "External IP", "IPv4 address"]);
    page += &set(wan, marks.mark(IP, &f.public_ip()));
    page += &set("Default gateway", marks.mark(IP, &f.public_ip()));
    page += "<h2>Wi-Fi</h2>";
    page += &set("Network name (SSID)", format!("{}-5G", esc(f.word())));
    page += &set("Security", "WPA2/WPA3-Personal".to_string());
    let name = f.pick(&[
        "Wi-Fi password",
        "Network security key",
        "Passphrase",
        "Password",
    ]);
    page += &set(name, marks.mark(PASSWORD, &f.password()));
    page += "<h2>Local network</h2>";
    page += &set("Router address", marks.mark(IP, &own));
    page += &set("Subnet mask", marks.mark(DECOY_NETMASK, "255.255.255.0"));
    page += &set("Firmware version", marks.mark(DECOY_VERSION, &f.version()));
    let titles = ["Device", "IP address", "Connected"].map(|title| ("", title.to_string()));
    let mut rows = Vec::new();
    for _ in 0..f.between(3, 6) {
        let ip = format!("{network}.{}", f.between(2, 254));
        rows.push(vec![
            ("", f.hostname()),
            ("", marks.mark(IP, &ip)),
            ("", format!("{} h {} min", f.below(24), f.below(60))),
        ]);
    }
    page += "<h2>Devices</h2>";
    page += &table(&titles, &rows);

    let site = format!(r#"<div class="router">{page}</div>"#);
    let body = browser(f, "Network status", "router.lan/status", &site);
    let size = (f.pick(&[1000, 1100, 1280]), f.pick(&[860, 960]));
    let css = format!("{BROWSER_CSS}{TABLE_CSS}{ROUTER_CSS}");
    let style = ui_style(palette, font, font_px, "Consolas", &css);
    finish(
        ui_look("browser", palette, font, font_px),
        size,
        &style,
        &body,
        marks,
    )
}

// Build log

const BUILD_CSS: &str = r#"
.run { height: 100%; background: #0d1117; color: #c9d1d9; padding: 14px 20px; overflow: hidden; }
.run h3 { margin: 0 0 10px; font-size: 1.05em; }
.log { font-family: var(--mono); font-size: var(--ls); line-height: 1.55; }
.log div { white-space: pre; }
.log .n { display: inline-block; width: 40px; color: #6e7681; }
.log .dim { color: #8b949e; }
.log .err { color: #ff7b72; }
.log .ok { color: #3fb950; }
"#;

/// The log of an automated build, with a secret or two that slipped in.
pub fn build_log(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[1];
    let font = "Segoe UI";
    let font_px: f32 = f.pick(&[13.0, 14.0]);
    let log_px: f32 = f.pick(&[12.0, 12.0, 13.0]);
    let mono = f.pick(&["Consolas", "Consolas", "Cascadia Mono", "Courier New"]);
    let domain = f.domain();
    let mut marks = Marks::default();

    let mut lines: Vec<Vec<Tok>> = vec![
        vec![t("dim", "Run npm ci && npm run deploy")],
        vec![t("dim", "  shell: /usr/bin/bash -e {0}")],
        vec![t("dim", "  env:")],
        vec![t("dim", "    NODE_ENV: production")],
        vec![t("dim", "    API_TOKEN: "), m("dim", DECOY_MASKED, "***")],
        vec![
            t("", "Cache restored from key: node-cache-Linux-x64-npm-"),
            m("", DECOY_HASH, f.hex(64)),
        ],
        vec![t(
            "",
            format!(
                "added {} packages in {}s",
                f.between(80, 1400),
                f.between(4, 60)
            ),
        )],
        vec![t("", "HEAD is now at "), m("", DECOY_HASH, f.commit())],
    ];
    let key = f.api_key();
    let mut leaks = vec![
        vec![
            t("", format!("+ export {}=", key.name)),
            m("", key_label(&key), key.value),
        ],
        vec![
            t("", "+ curl -sS -H 'Authorization: Bearer "),
            m("", JWT, f.jwt()),
            t("", format!("' https://api.{domain}/deploy")),
        ],
        vec![
            t("", "+ ssh deploy@"),
            m("", IP, f.public_ip()),
            t("", " 'systemctl restart web'"),
        ],
        vec![t("", "DATABASE_URL="), m("", DB_URL, f.db_url())],
        vec![
            t("", "+ docker login -u deploy -p "),
            m("", PASSWORD, f.password()),
            t("", format!(" registry.{domain}")),
        ],
        vec![
            t("err", "Error: login failed for "),
            m("err", EMAIL, f.email()),
        ],
    ];
    f.shuffle(&mut leaks);
    leaks.truncate(f.between(2, 4));
    for leak in leaks {
        lines.push(leak);
        lines.push(match f.below(4) {
            0 => vec![
                t("", "digest: sha256:"),
                m("", DECOY_HASH, f.hex(64)),
                t("", " size: 1786"),
            ],
            1 => vec![t("ok", format!("  ✓ {} modules built", f.between(20, 900)))],
            2 => vec![t("", "Using node "), m("", DECOY_VERSION, f.version())],
            _ => vec![t(
                "",
                format!("Done in {}.{:02}s.", f.between(1, 40), f.below(100)),
            )],
        });
    }
    lines.push(vec![t("dim", "Cleaning up orphan processes")]);

    let with_time = f.chance(0.6);
    let log: String = lines
        .iter()
        .enumerate()
        .map(|(n, line)| {
            let time = if with_time {
                span("dim", &format!("{} ", f.timestamp()))
            } else {
                String::new()
            };
            let line = render(line, &mut marks);
            format!(r#"<div><span class="n">{}</span>{time}{line}</div>"#, n + 1)
        })
        .collect();
    let site =
        format!(r#"<div class="run"><h3>build-and-deploy</h3><div class="log">{log}</div></div>"#);
    let url = format!("https://ci.{domain}/web/runs/{}", f.between(1000, 90_000));
    let body = browser(f, "build-and-deploy", &url, &site);
    let size = (f.pick(&[1440, 1600, 1700]), f.pick(&[480, 560, 640]));
    let css = format!("{BROWSER_CSS}:root{{--ls:{log_px}px;}}{BUILD_CSS}");
    let style = ui_style(palette, font, font_px, mono, &css);
    finish(
        ui_look("build log", palette, mono, log_px),
        size,
        &style,
        &body,
        marks,
    )
}

// A new key

const DIALOG_CSS: &str = r#"
.back { position: relative; height: 100%; padding: 26px 40px; }
.back h1 { font-size: 1.5em; margin: 0 0 14px; }
.back .row { height: 14px; margin: 18px 0; border-radius: 4px; background: var(--panel); }
.shade { position: absolute; inset: 0; background: rgba(0, 0, 0, .45); display: flex; align-items: center; justify-content: center; }
.dialog { background: var(--bg); border-radius: 10px; padding: 22px 26px; line-height: 1.5; }
.dialog h2 { margin: 0 0 8px; font-size: 1.25em; }
.dialog p { margin: 0 0 14px; }
.dialog label { display: block; color: var(--muted); font-size: .88em; margin-top: 10px; }
.dialog .box { font-family: var(--mono); font-size: .95em; border: 1px solid var(--border); border-radius: 6px; padding: 9px 12px; background: var(--panel); word-break: break-all; }
.dialog .buttons { display: flex; justify-content: flex-end; gap: 10px; margin-top: 18px; }
.dialog .buttons span { border: 1px solid var(--border); border-radius: 6px; padding: 6px 16px; }
.dialog .buttons .main { background: var(--accent); color: var(--accentfg); }
"#;

/// The dialog that shows a new key once.
pub fn key_dialog(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(UI_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 15.0]);
    let mono = f.pick(MONO_FONTS);
    let domain = f.domain();
    let mut marks = Marks::default();

    let values = if f.chance(0.35) {
        format!(
            r#"<label>Access key</label><div class="box">{}</div><label>Secret access key</label><div class="box">{}</div>"#,
            marks.mark(API_KEY, &f.aws_key_id()),
            marks.mark(ENV_SECRET, &f.aws_secret())
        )
    } else {
        let mut key = f.api_key();
        while !key.known_format {
            key = f.api_key();
        }
        format!(
            r#"<div class="box">{}</div>"#,
            marks.mark(API_KEY, &key.value)
        )
    };
    let title = f.pick(&["Save your key", "API key created", "New access token"]);
    let note = f.pick(&[
        "Copy it now. For your security, it won't be shown again.",
        "Keep this key somewhere safe. If you lose it, you'll have to make a new one.",
        "Anyone with this token can act for your account.",
    ]);
    let dialog = format!(
        r#"<div class="dialog" style="width:{}px"><h2>{title}</h2><p>{note}</p>{values}<label>Name</label>{}-deploy<div class="buttons"><span>Copy</span><span class="main">Done</span></div></div>"#,
        f.pick(&[400, 460, 520, 640]),
        esc(f.word())
    );
    let rows = r#"<div class="row"></div>"#.repeat(9);
    let site = format!(
        r#"<div class="back"><h1>Access keys</h1>{rows}<div class="shade">{dialog}</div></div>"#
    );
    let url = format!("https://console.{domain}/settings/keys");
    let body = browser(f, "Access keys", &url, &site);
    let size = (f.pick(&[1000, 1200, 1366]), f.pick(&[620, 700, 780]));
    let css = format!("{BROWSER_CSS}{DIALOG_CSS}");
    let style = ui_style(palette, font, font_px, mono, &css);
    finish(
        ui_look("browser", palette, font, font_px),
        size,
        &style,
        &body,
        marks,
    )
}

// Password manager

const MANAGER_CSS: &str = r#"
.vault { background: var(--bg); color: var(--fg); font-family: var(--ui); font-size: var(--fs); }
.pcols { display: flex; flex: 1; min-height: 0; }
.entries { width: 280px; flex: none; background: var(--panel); border-right: 1px solid var(--border); padding: 8px 0; overflow: hidden; }
.entries div { padding: 8px 16px; white-space: nowrap; }
.entries .on { background: var(--sel); }
.entries small { display: block; color: var(--muted); }
.entry { flex: 1; min-width: 0; padding: 24px 32px; overflow: hidden; }
.entry h1 { font-size: 1.4em; margin: 0 0 18px; }
.fields { border: 1px solid var(--border); border-radius: 8px; max-width: 560px; }
.fields div { padding: 9px 14px; border-bottom: 1px solid var(--border); overflow-wrap: anywhere; }
.fields div:last-child { border-bottom: none; }
.fields label { display: block; font-size: .82em; color: var(--muted); }
.fields .side { display: flex; }
.fields .side label { width: 150px; flex: none; font-size: 1em; }
.secret { font-family: var(--mono); font-size: 1.08em; }
.digit { color: #0b6bcb; } .sign { color: #c4320a; }
"#;

/// A password manager with one entry open and its password shown.
pub fn password_manager(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(&["Segoe UI", "Segoe UI", "Arial", "Verdana"]);
    let font_px: f32 = f.pick(&[13.0, 14.0, 15.0]);
    let mono = f.pick(MONO_FONTS);
    let mut marks = Marks::default();

    let mut names = SERVICES.to_vec();
    f.shuffle(&mut names);
    let mut entries = String::from(r#"<div class="entries">"#);
    for (n, name) in names[..7].iter().enumerate() {
        let on = if n == 0 { r#" class="on""# } else { "" };
        let user = f.pick(&["admin", "office", "deploy", "root"]);
        entries += &format!("<div{on}>{name}<small>{user}</small></div>");
    }
    entries += "</div>";

    // The name of a field above its value, or on its left.
    let side = if f.chance(0.4) {
        r#" class="side""#
    } else {
        ""
    };
    let field = |name: &str, value: String| {
        format!("<div{side}><label>{name}</label><span>{value}</span></div>")
    };
    let login = if f.chance(0.6) {
        marks.mark(EMAIL, &f.email())
    } else {
        "admin".to_string()
    };
    let password = f.password();
    let password = if f.chance(0.6) {
        marks.mark_colored(PASSWORD, &password)
    } else {
        marks.mark(PASSWORD, &password)
    };
    let mut fields = field(f.pick(&["Username", "username", "Email or user"]), login);
    let name = f.pick(&["Password", "password", "Password"]);
    fields += &field(name, format!(r#"<span class="secret">{password}</span>"#));
    if f.chance(0.6) {
        fields += &field("Website", format!("https://{}", f.domain()));
    }
    if f.chance(0.5) {
        fields += &field("Server", marks.mark(IP, &f.private_ip()));
    }
    if f.chance(0.5) {
        let key = f.api_key();
        let value = marks.mark(key_label(&key), &key.value);
        fields += &field("API key", format!(r#"<span class="secret">{value}</span>"#));
    }
    if f.chance(0.5) {
        fields += &field("Phone", marks.mark(PHONE, &f.phone()));
    }
    fields += &field("Last changed", f.date());

    let body = format!(
        r#"<div class="app vault">{}<div class="pcols">{entries}<div class="entry"><h1>{}</h1><div class="fields">{fields}</div></div></div></div>"#,
        title_bar("Passwords"),
        names[0]
    );
    let size = (f.pick(&[900, 1000, 1200]), f.pick(&[620, 700]));
    let style = ui_style(palette, font, font_px, mono, MANAGER_CSS);
    finish(
        ui_look("password manager", palette, font, font_px),
        size,
        &style,
        &body,
        marks,
    )
}

// Invitation

const INVITE_CSS: &str = r#"
.invite { background: var(--bg); color: var(--fg); font-family: var(--ui); font-size: var(--fs); padding: 20px 28px; line-height: 1.55; overflow-wrap: anywhere; }
.invite h1 { font-size: 1.4em; margin: 0 0 4px; }
.invite .when { color: var(--muted); margin-bottom: 14px; }
.invite .join { display: inline-block; background: var(--accent); color: var(--accentfg); border-radius: 5px; padding: 7px 18px; margin-bottom: 14px; }
.invite p { margin: 0 0 12px; }
"#;

/// A calendar event with a video call to join: numbers that are secret, and
/// ones that aren't.
pub fn invite(f: &mut Fake) -> Page {
    let palette = &UI_PALETTES[f.below(2)];
    let font = f.pick(UI_FONTS);
    let font_px: f32 = f.pick(&[13.0, 14.0, 15.0]);
    let domain = f.domain();
    let mut marks = Marks::default();

    let organizer = f.person();
    let organizer_email = f.email_for(&organizer);
    let title = f.pick(&["Quarterly review", "Project kickoff", "Budget check-in"]);
    let passcode = if f.chance(0.5) {
        f.digits(6)
    } else {
        f.short_password()
    };
    let meeting = f.meeting_id();
    let name = f.pick(&["Passcode", "Passcode", "Password", "Meeting password"]);
    let mut text = format!(
        "<p>{} is inviting you to a scheduled meeting.</p><p>Meeting ID: {}<br>{name}: {}</p>",
        esc(&organizer),
        marks.mark(DECOY_NUMBER, &meeting),
        marks.mark(PASSWORD, &passcode)
    );
    if f.chance(0.7) {
        text += &format!(
            "<p>Dial by your location<br>{} US (Chicago)<br>{} United Kingdom</p>",
            marks.mark(PHONE, &f.phone()),
            marks.mark(PHONE, &f.phone())
        );
    }
    text += &format!(
        "<p>Organizer: {} &lt;{}&gt;</p><p>Guests: {}, {}</p>",
        esc(&organizer),
        marks.mark(EMAIL, &organizer_email),
        marks.mark(EMAIL, &f.email()),
        marks.mark(EMAIL, &f.email())
    );
    let site = format!(
        r#"<div class="invite"><h1>{title}</h1><div class="when">{}, {} - {}</div><div class="join">Join video call</div>{text}</div>"#,
        f.date(),
        f.clock(),
        f.clock()
    );
    let url = format!("https://calendar.{domain}/event/{}", f.hex(10));
    let body = browser(f, title, &url, &site);
    let size = (f.pick(&[620, 760, 960]), f.pick(&[560, 640]));
    let css = format!("{BROWSER_CSS}{INVITE_CSS}");
    let style = ui_style(palette, font, font_px, "Consolas", &css);
    finish(
        ui_look("browser", palette, font, font_px),
        size,
        &style,
        &body,
        marks,
    )
}
