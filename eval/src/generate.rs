//! `snipscrub-eval generate`: makes labeled test screenshots. Each page is
//! filled with made-up values and rendered by a headless Chromium-based
//! browser, which also reports where every marked value ended up.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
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
    /// `[index, shown whole, x, y, width, height]` for each marked span: for
    /// one not shown whole, the box of the part shown.
    boxes: Vec<[f32; 6]>,
}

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
    text: &'a str,
    /// x, y, width, height in image pixels.
    bbox: [f32; 4],
    /// Cut off by the page edge or a container: `bbox` is the part shown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    cut: bool,
}

/// A cut-off span is labeled if at least this much of it shows, in pixels
/// each way.
const SHOWN_PX: f32 = 2.0;

pub fn run(out: &Path, count: usize, seed: u64, browser: Option<PathBuf>) -> Result<()> {
    let browser = match browser {
        Some(path) => path,
        None => find_edge()?,
    };
    let image_dir = out.join("images");
    let page_dir = out.join("pages");
    fs::create_dir_all(&image_dir)?;
    fs::create_dir_all(&page_dir)?;

    let mut fake = Fake::new(seed);
    let templates = pages::TEMPLATES;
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
    for (job, rendered) in jobs.iter().zip(&rendered) {
        if rendered.boxes.len() != job.page.marked.len() {
            bail!(
                "{}: the page reported {} boxes for {} marked spans",
                job.id,
                rendered.boxes.len(),
                job.page.marked.len()
            );
        }
        let mut spans = Vec::new();
        for &[i, shown, x, y, width, height] in &rendered.boxes {
            let marked = job
                .page
                .marked
                .get(i as usize)
                .with_context(|| format!("{}: unknown span {i}", job.id))?;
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
                text: &marked.text,
                bbox: [x, y, width, height],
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
    fs::write(out.join("README.txt"), readme(count, seed))?;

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
    if cut > 0 {
        println!("{cut} marked spans are cut off by an edge: labeled `cut`, with the part shown.");
    }
    if hidden > 0 {
        println!("{hidden} marked spans fell outside what the screenshot shows and were left out.");
    }
    Ok(())
}

/// The scale for page `i`: each round through the templates moves every
/// template on to the next scale, so each template meets each scale.
fn scale_for(i: usize, templates: usize) -> f32 {
    SCALES[(i % templates + i / templates) % SCALES.len()]
}

fn readme(count: usize, seed: u64) -> String {
    format!(
        "Made by `snipscrub-eval generate --count {count} --seed {seed}`.\n\n\
         Every name, address, number and key in these screenshots is made up: email\n\
         domains are reserved for examples, IP addresses come from documentation and\n\
         private ranges, phone numbers from ranges kept for fiction, card numbers are\n\
         payment test numbers, and keys are random characters in each provider's\n\
         format. Keep this folder out of Git all the same: secret scanners can't tell\n\
         these keys from real ones.\n\n\
         labels.jsonl  one line per screenshot: which text is where (bbox is x, y,\n\
         \x20             width, height in image pixels; `cut` marks text cut off by\n\
         \x20             an edge, and its bbox is the part shown)\n\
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
    spans: Vec<[f32; 6]>,
}

/// The boxes the page's script wrote into its `boxes` element.
fn parse_boxes(dom: &str) -> Result<Vec<[f32; 6]>> {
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
        let dom = r#"<html><body><p>x</p><pre id="boxes" hidden="">{"dpr":1.5,"spans":[[0,1,85.3,30,241.7,28],[1,0,0,0,0,0]]}</pre><script></script></body></html>"#;
        let boxes = parse_boxes(dom).unwrap();
        assert_eq!(boxes.len(), 2);
        assert_eq!(boxes[0], [0.0, 1.0, 85.3, 30.0, 241.7, 28.0]);
        assert!(parse_boxes("<html></html>").is_err());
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
