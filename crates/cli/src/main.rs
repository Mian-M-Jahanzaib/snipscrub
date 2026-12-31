use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use snipscrub_core::detect::WordList;

#[derive(Parser)]
#[command(
    name = "snipscrub",
    version,
    about = "Hide secrets and personal info in screenshots"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the text SnipScrub reads in an image, one line per row of text.
    /// Lines the second pass found start with "+" (Windows OCR) or "*" (the
    /// line model); first-pass lines the line model read parts of again start
    /// with "~".
    /// Text that couldn't be read at all is listed at the end, starting with "?"
    Ocr {
        /// PNG or JPEG file to read
        image: PathBuf,
        /// Enlarge the image this many times before the first pass (1 reads best, see docs/decisions/0008)
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        /// Also print every word's box as x,y,width,height in pixels
        #[arg(long)]
        boxes: bool,
        /// Read only this part of the image, given as x,y,width,height in pixels
        #[arg(long, value_parser = parse_crop)]
        crop: Option<Crop>,
        /// Read with Windows OCR alone, without the line model, to compare
        #[arg(long)]
        no_model: bool,
    },
    /// Find secrets and personal info in an image: what each rule found, and
    /// the boxes SnipScrub would cover. Areas it couldn't read are listed at
    /// the end, starting with "?": they would go to you for review
    Scan {
        /// PNG or JPEG file to check
        image: PathBuf,
        /// Enlarge the image this many times before the first pass
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        /// Read with Windows OCR alone, without the line model
        #[arg(long)]
        no_model: bool,
        /// A text file with your own words to look for (names, clients, projects), one per line
        #[arg(long)]
        words: Option<PathBuf>,
        /// Print what was found in full; by default only its first characters show
        #[arg(long)]
        reveal: bool,
    },
    /// Hide secrets and personal info in an image: paint solid boxes over what
    /// `scan` finds, read the result again to make sure nothing private still
    /// shows, and only then write it as a new PNG file
    Clean {
        /// PNG or JPEG file to clean. It's never changed
        image: PathBuf,
        /// The PNG file to write
        #[arg(short, long)]
        out: PathBuf,
        /// A text file with your own words to hide (names, clients, projects), one per line
        #[arg(long)]
        words: Option<PathBuf>,
        /// Leave areas that look like text but can't be read as they are.
        /// By default they're painted over too, as nothing can tell what's in them
        #[arg(long)]
        keep_unreadable: bool,
    },
}

#[derive(Clone, Copy)]
struct Crop {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

fn parse_crop(s: &str) -> Result<Crop, String> {
    let parts: Vec<u32> = s
        .split(',')
        .map(|p| p.trim().parse::<u32>())
        .collect::<Result<_, _>>()
        .map_err(|_| "expected four whole numbers: x,y,width,height".to_string())?;
    match parts[..] {
        [x, y, width, height] if width > 0 && height > 0 => Ok(Crop {
            x,
            y,
            width,
            height,
        }),
        _ => Err("expected x,y,width,height with a non-zero width and height".to_string()),
    }
}

fn main() -> Result<()> {
    let command = Cli::parse().command;
    #[cfg(windows)]
    let _speed = snipscrub_core::speed::FullSpeed::ask();
    match command {
        Command::Ocr {
            image,
            scale,
            boxes,
            crop,
            no_model,
        } => ocr(&image, scale, boxes, crop, !no_model),
        Command::Scan {
            image,
            scale,
            no_model,
            words,
            reveal,
        } => scan(&image, scale, !no_model, &word_list(words)?, reveal),
        Command::Clean {
            image,
            out,
            words,
            keep_unreadable,
        } => clean(&image, &out, &word_list(words)?, keep_unreadable),
    }
}

/// Fails unless `out` is a PNG file other than `image`.
fn check_out(image: &Path, out: &Path) -> Result<()> {
    let png = out
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
    if !png {
        bail!("the result is a PNG file: give --out a name ending in .png");
    }
    let real = |path: &Path| path.canonicalize().ok();
    if real(out).is_some() && real(out) == real(image) {
        bail!("--out is the image itself, which is never changed: give another name");
    }
    Ok(())
}

/// The words in the file at `path`, one per line.
fn word_list(path: Option<PathBuf>) -> Result<WordList> {
    let Some(path) = path else {
        return Ok(WordList::default());
    };
    let words = std::fs::read_to_string(&path)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    let words = words.strip_prefix('\u{FEFF}').unwrap_or(&words);
    Ok(WordList::new(words.lines()))
}

/// `text` with all but its first characters left out, so a found secret
/// doesn't end up in a terminal's scrollback.
fn masked(text: &str) -> String {
    const SHOWN: usize = 4;
    let count = text.chars().count();
    if count <= SHOWN {
        return "…".to_string();
    }
    let start: String = text.chars().take(SHOWN).collect();
    format!("{start}… ({count} characters)")
}

#[cfg(windows)]
fn format_rect(r: &snipscrub_core::Rect) -> String {
    format!("{:.0},{:.0},{:.0},{:.0}", r.x, r.y, r.width, r.height)
}

#[cfg(windows)]
fn print_findings(findings: &[snipscrub_core::detect::Finding], reveal: bool) {
    for finding in findings {
        let text = finding.text.replace('\n', " ");
        let text = if reveal { text } else { masked(&text) };
        let boxes: Vec<String> = finding.rects.iter().map(format_rect).collect();
        println!("{:<16} {text}", finding.rule);
        println!("{:<16} at {}", "", boxes.join(" "));
    }
}

#[cfg(windows)]
fn clean(path: &Path, out: &Path, words: &WordList, keep_unreadable: bool) -> Result<()> {
    use snipscrub_core::{burn, clean::clean, read::Reader};
    use std::time::Instant;

    check_out(path, out)?;
    let image = image::open(path)
        .with_context(|| format!("couldn't open {}", path.display()))?
        .to_rgba8();
    let reader = Reader::new()?;
    let started = Instant::now();
    let mut cleaned = clean(&reader, &image, words).context("nothing was written")?;
    let ms = started.elapsed().as_millis();
    if !keep_unreadable {
        burn::paint(&mut cleaned.image, &cleaned.unreadable);
    }
    std::fs::write(out, burn::to_png(&cleaned.image)?)
        .with_context(|| format!("couldn't write {}", out.display()))?;

    print_findings(&cleaned.findings, false);
    for area in &cleaned.unreadable {
        let done = if keep_unreadable {
            "left as it is"
        } else {
            "painted over"
        };
        println!("? unreadable text at {}, {done}", format_rect(area));
    }
    eprintln!(
        "{} hidden, {} unreadable areas; checked in {ms} ms, written to {}",
        cleaned.findings.len(),
        cleaned.unreadable.len(),
        out.display(),
    );
    Ok(())
}

#[cfg(windows)]
fn ocr(path: &Path, scale: f32, boxes: bool, crop: Option<Crop>, model: bool) -> Result<()> {
    use snipscrub_core::read::Reader;
    use snipscrub_core::{Pass, Rect};
    use std::time::Instant;

    fn format_rect(r: &Rect) -> String {
        format!(
            "{:>5.0},{:>5.0},{:>4.0},{:>3.0}",
            r.x, r.y, r.width, r.height
        )
    }

    let mut image = image::open(path)
        .with_context(|| format!("couldn't open {}", path.display()))?
        .to_rgba8();
    if let Some(c) = crop {
        let (w, h) = image.dimensions();
        if c.x >= w || c.y >= h {
            bail!("crop starts outside the {w}x{h} image");
        }
        let width = c.width.min(w - c.x);
        let height = c.height.min(h - c.y);
        image = image::imageops::crop_imm(&image, c.x, c.y, width, height).to_image();
    }
    let loading = Instant::now();
    let reader = if model {
        Reader::new()?
    } else {
        Reader::windows_only()?
    };
    let load_ms = loading.elapsed().as_millis();
    let started = Instant::now();
    let first = reader.first_pass(&image, scale)?;
    let reading = reader.second_pass(&image, first)?;
    let elapsed = started.elapsed();

    for line in &reading.lines {
        let mark = match line.pass {
            Pass::First => "",
            Pass::Second => "+ ",
            Pass::Model => "* ",
            Pass::CodeLine => "~ ",
        };
        println!("{mark}{}", line.text());
        if boxes {
            for word in &line.words {
                println!("    {}  {}", format_rect(&word.rect), word.text);
            }
        }
    }
    for area in &reading.unreadable {
        println!(
            "? unreadable text at {}",
            format_rect(area).replace(' ', "")
        );
    }

    let count = |pass| reading.lines.iter().filter(|l| l.pass == pass).count();
    let found = count(Pass::Second) + count(Pass::Model);
    eprintln!(
        "{} lines ({found} from re-reading {} skipped areas, {} partly read again), \
         {} unreadable, {} ms (reader ready in {load_ms} ms), language {}{}",
        reading.lines.len(),
        reading.reread.len(),
        count(Pass::CodeLine),
        reading.unreadable.len(),
        elapsed.as_millis(),
        reader.language()?,
        if reader.has_model() {
            ", with the line model"
        } else {
            ", Windows OCR only"
        },
    );
    Ok(())
}

#[cfg(windows)]
fn scan(path: &Path, scale: f32, model: bool, words: &WordList, reveal: bool) -> Result<()> {
    use snipscrub_core::detect::detect;
    use snipscrub_core::read::Reader;
    use std::time::Instant;

    let image = image::open(path)
        .with_context(|| format!("couldn't open {}", path.display()))?
        .to_rgba8();
    let reader = if model {
        Reader::new()?
    } else {
        Reader::windows_only()?
    };
    let started = Instant::now();
    let first = reader.first_pass(&image, scale)?;
    let reading = reader.second_pass(&image, first)?;
    let read_ms = started.elapsed().as_millis();
    let started = Instant::now();
    let findings = detect(&reading, words);
    let detect_ms = started.elapsed().as_secs_f64() * 1000.0;

    print_findings(&findings, reveal);
    for area in &reading.unreadable {
        println!("? unreadable text at {}", format_rect(area));
    }
    eprintln!(
        "{} found, {} unreadable areas; read in {read_ms} ms, checked in {detect_ms:.1} ms",
        findings.len(),
        reading.unreadable.len(),
    );
    Ok(())
}

#[cfg(not(windows))]
fn clean(_path: &Path, _out: &Path, _words: &WordList, _keep_unreadable: bool) -> Result<()> {
    bail!("reading text needs Windows for now")
}

#[cfg(not(windows))]
fn scan(_path: &Path, _scale: f32, _model: bool, _words: &WordList, _reveal: bool) -> Result<()> {
    bail!("reading text needs Windows for now")
}

#[cfg(not(windows))]
fn ocr(_path: &Path, _scale: f32, _boxes: bool, _crop: Option<Crop>, _model: bool) -> Result<()> {
    bail!("reading text needs Windows for now")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_text_shows_only_its_start() {
        assert_eq!(masked("lena@example.com"), "lena… (16 characters)");
        assert_eq!(masked("abc"), "…");
    }

    #[test]
    fn the_result_never_replaces_the_image() {
        let image = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(check_out(&image, Path::new("clean.jpg")).is_err());
        assert!(check_out(&image, Path::new("not-there-yet.PNG")).is_ok());

        // The same file under another name counts as the same.
        let shot = std::env::temp_dir().join(format!("snipscrub-test-{}.png", std::process::id()));
        std::fs::write(&shot, b"").unwrap();
        let folder = shot.parent().unwrap();
        let roundabout = folder.join(".").join(shot.file_name().unwrap());
        let same = check_out(&shot, &roundabout);
        std::fs::remove_file(&shot).unwrap();
        assert!(same.is_err());
    }
}
