//! `snipscrub-eval generate`: makes labeled test screenshots. Each page is
//! filled with made-up values and rendered by a headless Chromium-based
//! browser, which also reports where every marked value ended up.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::fake::Fake;
use crate::pages::{self, Page};

/// The display scales Windows offers most, as they show up in screenshots.
const SCALES: &[f32] = &[1.0, 1.25, 1.5, 2.0];
/// Browsers rendering at once.
const MAX_WORKERS: usize = 4;

struct Job {
    id: String,
    scale: f32,
    page: Page,
}

/// What the browser reported for one page.
struct Rendered {
    width_px: u32,
    height_px: u32,
    boxes: Vec<PartBox>,
}

/// Where one row of a marked span is: `[index, shown whole, x, y, width,
/// height, first character, one past the last]`. For a row not shown whole,
/// the box is the part shown.
type PartBox = [f32; 8];

/// One line of labels.jsonl, in the ScreenLeak layout plus a few fields
/// that results can be split by.
#[derive(Serialize)]
struct LabelRecord<'a> {
    id: &'a str,
    image_path: String,
    app: &'a str,
    template: &'a str,
    theme: &'a str,
    palette: &'a str,
    font: &'a str,
    font_px: f32,
    device_scale_factor: f32,
    width_px: u32,
    height_px: u32,
    spans: Vec<LabelSpan<'a>>,
}

#[derive(Serialize)]
struct LabelSpan<'a> {
    label: &'a str,
    text: String,
    /// x, y, width, height in image pixels.
    bbox: [f32; 4],
    /// Which row of a value that wraps this is, from 1. The text and box are
    /// that row's.
    #[serde(skip_serializing_if = "Option::is_none")]
    row: Option<usize>,
    /// Cut off by the page edge or a container: `bbox` is the part shown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    cut: bool,
}

/// A cut-off span is labeled if at least this much of it shows, in pixels
/// each way.
const SHOWN_PX: f32 = 2.0;

pub fn run(
    out: &Path,
    count: usize,
    seed: u64,
    only: Option<&str>,
    browser: Option<PathBuf>,
) -> Result<()> {
    let templates: Vec<&'static str> = pages::TEMPLATES
        .iter()
        .copied()
        .filter(|name| only.is_none_or(|part| name.contains(part)))
        .collect();
    if templates.is_empty() {
        bail!(
            "no kind of page has that name: {}",
            pages::TEMPLATES.join(", ")
        );
    }
    let browser = match browser {
        Some(path) => path,
        None => find_edge()?,
    };
    let image_dir = out.join("images");
    let page_dir = out.join("pages");
    fs::create_dir_all(&image_dir)?;
    fs::create_dir_all(&page_dir)?;

    let mut fake = Fake::new(seed);
    let jobs: Vec<Job> = (0..count)
        .map(|i| {
            let template = templates[i % templates.len()];
            Job {
                id: format!("win_{i:03}_{template}"),
                scale: scale_for(i, templates.len()),
                page: pages::build(template, &mut fake),
            }
        })
        .collect();
    for job in &jobs {
        fs::write(page_dir.join(format!("{}.html", job.id)), &job.page.html)?;
    }

    let started = Instant::now();
    let rendered = render_all(&browser, &jobs, &page_dir, &image_dir)?;

    let mut labels = String::new();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut hidden = 0;
    let mut cut = 0;
    let mut wrapped = 0;
    for (job, rendered) in jobs.iter().zip(&rendered) {
        let mut rows = vec![0; job.page.marked.len()];
        for part in &rendered.boxes {
            *rows
                .get_mut(part[0] as usize)
                .with_context(|| format!("{}: unknown span {}", job.id, part[0]))? += 1;
        }
        if rows.contains(&0) {
            bail!("{}: the page left out a marked span", job.id);
        }
        wrapped += rows.iter().filter(|&&n| n > 1).count();
        let mut spans: Vec<LabelSpan> = Vec::new();
        let mut row = 0;
        let mut before = f32::NAN;
        for &[i, shown, x, y, width, height, from, to] in &rendered.boxes {
            let marked = &job.page.marked[i as usize];
            row = if i == before { row + 1 } else { 1 };
            before = i;
            let whole = shown != 0.0;
            if !whole && (width < SHOWN_PX || height < SHOWN_PX) {
                hidden += 1;
                continue;
            }
            if whole {
                *counts.entry(marked.label).or_default() += 1;
            } else {
                cut += 1;
            }
            spans.push(LabelSpan {
                label: marked.label,
                text: part_text(&marked.text, from as usize..to as usize),
                bbox: [x, y, width, height],
                row: (rows[i as usize] > 1).then_some(row),
                cut: !whole,
            });
        }
        let look = &job.page.look;
        let record = LabelRecord {
            id: &job.id,
            image_path: format!("images/{}.png", job.id),
            app: look.app,
            template: job.page.template,
            theme: look.theme,
            palette: look.palette,
            font: look.font,
            font_px: look.font_px,
            device_scale_factor: job.scale,
            width_px: rendered.width_px,
            height_px: rendered.height_px,
            spans,
        };
        labels += &serde_json::to_string(&record)?;
        labels.push('\n');
    }
    fs::write(out.join("labels.jsonl"), labels)?;
    fs::write(out.join("README.txt"), readme(count, seed, only))?;

    let (decoys, sensitive): (Vec<_>, Vec<_>) = counts
        .iter()
        .partition(|(label, _)| label.starts_with(pages::DECOY));
    let list = |counts: Vec<(&&str, &usize)>| {
        counts
            .iter()
            .map(|(label, n)| format!("{label} {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!(
        "Made {count} screenshots in {:.0} s: {}",
        started.elapsed().as_secs_f64(),
        out.display()
    );
    println!("To find: {}", list(sensitive));
    println!("Look-alikes to leave alone: {}", list(decoys));
    if wrapped > 0 {
        println!("{wrapped} marked spans wrap onto more rows: each row has a label of its own.");
    }
    if cut > 0 {
        println!("{cut} marked spans are cut off by an edge: labeled `cut`, with the part shown.");
    }
    if hidden > 0 {
        println!("{hidden} marked spans fell outside what the screenshot shows and were left out.");
    }
    Ok(())
}

/// The characters a page counted as `part`, in JavaScript's UTF-16 units,
/// without the space a row was broken at.
fn part_text(text: &str, part: Range<usize>) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let part = units.get(part).unwrap_or(&units);
    String::from_utf16_lossy(part).trim_end().to_string()
}

/// The scale for page `i`: each round through the templates moves every
/// template on to the next scale, so each template meets each scale.
fn scale_for(i: usize, templates: usize) -> f32 {
    SCALES[(i % templates + i / templates) % SCALES.len()]
}

fn readme(count: usize, seed: u64, only: Option<&str>) -> String {
    let only = only.map_or(String::new(), |part| format!(" --only {part}"));
    format!(
        "Made by `snipscrub-eval generate --count {count} --seed {seed}{only}`.\n\n\
         Every name, address, number and key in these screenshots is made up: email\n\
         domains are reserved for examples, IP addresses come from documentation and\n\
         private ranges, phone numbers from ranges kept for fiction, card numbers are\n\
         payment test numbers, and keys are random characters in each provider's\n\
         format. Keep this folder out of Git all the same: secret scanners can't tell\n\
         these keys from real ones.\n\n\
         labels.jsonl  one line per screenshot: which text is where (bbox is x, y,\n\
         \x20             width, height in image pixels; `cut` marks text cut off by\n\
         \x20             an edge, and its bbox is the part shown; `row` counts the\n\
         \x20             rows of a value that wraps, each with its part of the text)\n\
         images/       the screenshots\n\
         pages/        the HTML each screenshot was rendered from\n"
    )
}

fn find_edge() -> Result<PathBuf> {
    [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|path| path.exists())
    .context(
        "couldn't find Microsoft Edge: pass --browser with the path to a Chromium-based browser",
    )
}

/// Renders every page, a few at a time, each browser with its own throwaway profile.
fn render_all(
    browser: &Path,
    jobs: &[Job],
    page_dir: &Path,
    image_dir: &Path,
) -> Result<Vec<Rendered>> {
    let workers = thread::available_parallelism()
        .map_or(2, |n| n.get())
        .clamp(1, MAX_WORKERS);
    let profiles = std::env::temp_dir().join(format!("snipscrub-render-{}", std::process::id()));
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Result<Rendered>>>> =
        Mutex::new((0..jobs.len()).map(|_| None).collect());

    thread::scope(|scope| {
        for worker in 0..workers {
            let profile = profiles.join(worker.to_string());
            let (next, done, results) = (&next, &done, &results);
            scope.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(i) else { break };
                    let html = page_dir.join(format!("{}.html", job.id));
                    let png = image_dir.join(format!("{}.png", job.id));
                    // A browser that fails to start usually works on a second try.
                    let result = render(browser, &profile, &html, &png, job)
                        .or_else(|_| render(browser, &profile, &html, &png, job));
                    results.lock().unwrap()[i] = Some(result);
                    let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if finished % 25 == 0 {
                        eprintln!("{finished} of {} rendered", jobs.len());
                    }
                }
            });
        }
    });
    let _ = fs::remove_dir_all(&profiles);

    let results = results.into_inner().unwrap_or_else(|e| e.into_inner());
    results
        .into_iter()
        .zip(jobs)
        .map(|(result, job)| {
            result
                .context("never rendered")
                .and_then(|r| r)
                .with_context(|| format!("couldn't render {}", job.id))
        })
        .collect()
}

fn render(browser: &Path, profile: &Path, html: &Path, png: &Path, job: &Job) -> Result<Rendered> {
    let png = std::path::absolute(png)?;
    let _ = fs::remove_file(&png);
    let output = Command::new(browser)
        .args([
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-extensions",
            "--disable-sync",
            "--disable-background-networking",
            "--disable-component-update",
            "--force-color-profile=srgb",
            "--dump-dom",
        ])
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(format!("--force-device-scale-factor={}", job.scale))
        .arg(format!(
            "--window-size={},{}",
            job.page.width, job.page.height
        ))
        .arg(format!("--screenshot={}", png.display()))
        .arg(file_url(html)?)
        .output()
        .with_context(|| format!("couldn't run {}", browser.display()))?;
    if !output.status.success() {
        bail!("the browser stopped with {}", output.status);
    }
    let boxes = parse_boxes(&String::from_utf8_lossy(&output.stdout))?;
    let (width_px, height_px) = image::image_dimensions(&png)
        .with_context(|| format!("no screenshot at {}", png.display()))?;
    Ok(Rendered {
        width_px,
        height_px,
        boxes,
    })
}

/// A `file:` URL for a local path.
fn file_url(path: &Path) -> Result<String> {
    let path = std::path::absolute(path)?
        .to_string_lossy()
        .replace('\\', "/");
    let mut url = String::from(if path.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                url.push(byte as char)
            }
            _ => {
                let _ = write!(url, "%{byte:02X}");
            }
        }
    }
    Ok(url)
}

#[derive(Deserialize)]
struct Boxes {
    spans: Vec<PartBox>,
}

/// The boxes the page's script wrote into its `boxes` element.
fn parse_boxes(dom: &str) -> Result<Vec<PartBox>> {
    let start = dom
        .find(r#"id="boxes""#)
        .context("the page reported no label boxes")?;
    let start = start + dom[start..].find('>').context("bad label boxes")? + 1;
    let end = start + dom[start..].find("</pre>").context("bad label boxes")?;
    let boxes: Boxes = serde_json::from_str(&dom[start..end]).context("bad label boxes")?;
    Ok(boxes.spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_boxes_from_the_dumped_page() {
        let dom = r#"<html><body><p>x</p><pre id="boxes" hidden="">{"dpr":1.5,"spans":[[0,1,85.3,30,241.7,28,0,24],[1,0,0,0,0,0,0,0]]}</pre><script></script></body></html>"#;
        let boxes = parse_boxes(dom).unwrap();
        assert_eq!(boxes.len(), 2);
        assert_eq!(boxes[0], [0.0, 1.0, 85.3, 30.0, 241.7, 28.0, 0.0, 24.0]);
        assert!(parse_boxes("<html></html>").is_err());
    }

    #[test]
    fn a_wrapped_value_is_split_where_its_rows_end() {
        let text = "\u{2022}\u{2022}42 4242 4242";
        assert_eq!(part_text(text, 0..5), "\u{2022}\u{2022}42");
        assert_eq!(part_text(text, 5..14), "4242 4242");
    }

    #[cfg(windows)]
    #[test]
    fn file_urls_escape_what_urls_cannot_hold() {
        assert_eq!(
            file_url(Path::new(r"C:\Test Data\page #1.html")).unwrap(),
            "file:///C:/Test%20Data/page%20%231.html"
        );
    }

    #[test]
    fn every_template_meets_every_scale() {
        for templates in [pages::TEMPLATES.len(), 4, 7, 20] {
            let mut seen = std::collections::HashSet::new();
            for i in 0..templates * SCALES.len() {
                seen.insert((i % templates, scale_for(i, templates).to_bits()));
            }
            assert_eq!(
                seen.len(),
                templates * SCALES.len(),
                "{templates} templates"
            );
        }
    }
}
