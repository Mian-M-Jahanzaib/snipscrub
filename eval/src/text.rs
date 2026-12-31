//! `snipscrub-eval text`: what the rules mark in text files, laid out as
//! screens of a code font. In public code and docs hardly anything is
//! sensitive, so it finds the false alarms that generated pages don't have.
//! It needs no OCR: a million lines take under a minute.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use anyhow::{Context, Result, bail};
use snipscrub_core::detect::{WordList, detect};
use snipscrub_core::{Line, Pass, Reading, Rect, Word};

/// Lines on a screen.
const ROWS: usize = 40;
/// Characters of a line that show.
const COLUMNS: usize = 180;
/// Lines read of one file, as some are megabytes of the same thing.
const LINES: usize = 4000;
const TAB: usize = 4;
/// A code font at 14 px, in pixels: how wide its letters are, how high, and
/// how far apart its lines.
const LETTER: f32 = 8.0;
const HEIGHT: f32 = 13.0;
const ROW: f32 = 19.0;
/// How much of a line the report shows.
const SHOWN: usize = 200;

/// A row of a screen: a line of a file, or a part of one that wraps.
struct Row {
    /// The line's number, from 1.
    line: usize,
    text: String,
}

/// A mark: its rule, the text, where it is, and the line it's on.
struct Mark {
    rule: &'static str,
    text: String,
    file: usize,
    line: usize,
    around: String,
}

/// `wrap` is how many characters fit on a row, to break longer lines there as
/// a terminal does. Without it, they're cut off at `COLUMNS`.
pub fn run(paths: &[PathBuf], out: &Path, wrap: Option<usize>) -> Result<()> {
    let mut files = Vec::new();
    for path in paths {
        collect(path, &mut files)?;
    }
    files.sort();
    let next = AtomicUsize::new(0);
    let lines = AtomicUsize::new(0);
    let read = AtomicUsize::new(0);
    let marks = Mutex::new(Vec::new());
    let workers = thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // What isn't text isn't for this.
                    let Ok(text) = fs::read_to_string(path) else {
                        continue;
                    };
                    let file = files.partition_point(|other| other < path);
                    let (count, found) = marks_in(&text, file, wrap);
                    read.fetch_add(1, Ordering::Relaxed);
                    lines.fetch_add(count, Ordering::Relaxed);
                    let mut marks = marks.lock().unwrap_or_else(PoisonError::into_inner);
                    marks.extend(found);
                }
            });
        }
    });
    let mut marks = marks.into_inner().unwrap_or_else(PoisonError::into_inner);
    let (lines, read) = (lines.into_inner(), read.into_inner());
    if read == 0 {
        bail!("no text files there");
    }
    marks.sort_by(|a, b| (a.rule, &a.text, a.file, a.line).cmp(&(b.rule, &b.text, b.file, b.line)));

    let mut rules: BTreeMap<&str, usize> = BTreeMap::new();
    let mut list = String::from("rule\ttext\tfile\tline\tthe line\n");
    for mark in &marks {
        *rules.entry(mark.rule).or_default() += 1;
        writeln!(
            list,
            "{}\t{}\t{}\t{}\t{}",
            mark.rule,
            mark.text,
            files[mark.file].display(),
            mark.line,
            mark.around
        )?;
    }
    fs::create_dir_all(out).with_context(|| format!("couldn't create {}", out.display()))?;
    let list_path = out.join("text-marks.tsv");
    fs::write(&list_path, list)
        .with_context(|| format!("couldn't write {}", list_path.display()))?;

    println!("{} marks in {lines} lines of {read} files", marks.len());
    for (rule, count) in rules {
        println!("  {count:6} {rule}");
    }
    println!("All of them: {}", list_path.display());
    Ok(())
}

/// The files at `path`, all the way down. Links aren't followed.
fn collect(path: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    let kind = fs::symlink_metadata(path)
        .with_context(|| format!("couldn't open {}", path.display()))?
        .file_type();
    if kind.is_file() {
        files.push(path.to_path_buf());
    } else if kind.is_dir() {
        let entries =
            fs::read_dir(path).with_context(|| format!("couldn't open {}", path.display()))?;
        for entry in entries {
            collect(&entry?.path(), files)?;
        }
    }
    Ok(())
}

/// How many rows of `text` have something on them, and what the rules mark
/// there, a screen at a time.
fn marks_in(text: &str, file: usize, wrap: Option<usize>) -> (usize, Vec<Mark>) {
    let all: Vec<Row> = text
        .lines()
        .take(LINES)
        .enumerate()
        .flat_map(|(n, line)| rows(n + 1, line, wrap))
        .collect();
    let one_line = |text: &str| text.replace(['\n', '\t'], " ");
    let mut count = 0;
    let mut marks = Vec::new();
    for screen in all.chunks(ROWS) {
        let rows: Vec<&str> = screen.iter().map(|row| row.text.as_str()).collect();
        let reading = reading(&rows);
        count += reading.lines.len();
        for found in detect(&reading, &WordList::default()) {
            let top = found.rects.first().map_or(0.0, |rect| rect.y);
            let row = ((top / ROW).round() as usize).min(screen.len() - 1);
            marks.push(Mark {
                rule: found.rule,
                text: one_line(&found.text),
                file,
                line: screen[row].line,
                around: one_line(screen[row].text.trim())
                    .chars()
                    .take(SHOWN)
                    .collect(),
            });
        }
    }
    (count, marks)
}

/// What's read of a screen with these rows if nothing is misread.
pub fn reading(rows: &[&str]) -> Reading {
    let lines = rows.iter().enumerate();
    let lines = lines.map(|(row, text)| lay_out(text, row));
    Reading {
        lines: lines.filter(|line| !line.words.is_empty()).collect(),
        ..Reading::default()
    }
}

/// The rows that line `n` of a file takes up.
fn rows(n: usize, text: &str, wrap: Option<usize>) -> Vec<Row> {
    let row = |text: String| Row { line: n, text };
    let Some(wrap) = wrap else {
        return vec![row(text.to_string())];
    };
    let mut columns: Vec<char> = Vec::new();
    for c in text.chars() {
        if c == '\t' {
            let stop = TAB - columns.len() % TAB;
            columns.extend(std::iter::repeat_n(' ', stop));
        } else {
            columns.push(c);
        }
    }
    if columns.is_empty() {
        return vec![row(String::new())];
    }
    let parts = columns.chunks(wrap.max(1));
    parts.map(|part| row(part.iter().collect())).collect()
}

/// The words of `text` where a code font puts them, on row `row`.
fn lay_out(text: &str, row: usize) -> Line {
    let mut words: Vec<Word> = Vec::new();
    let mut column = 0;
    let mut inside = false;
    for c in text.chars() {
        if column >= COLUMNS {
            break;
        }
        if c.is_whitespace() {
            inside = false;
            column += if c == '\t' { TAB - column % TAB } else { 1 };
            continue;
        }
        if !inside {
            words.push(Word {
                text: String::new(),
                rect: Rect {
                    x: column as f32 * LETTER,
                    y: row as f32 * ROW,
                    // The gap a letter's own sides leave.
                    width: -1.0,
                    height: HEIGHT,
                },
            });
            inside = true;
        }
        if let Some(word) = words.last_mut() {
            word.text.push(c);
            word.rect.width += LETTER;
        }
        column += 1;
    }
    Line {
        words,
        pass: Pass::First,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_sit_where_a_code_font_puts_them() {
        let line = lay_out("\tlet x = 1;", 2);
        let places: Vec<(&str, f32, f32)> = line
            .words
            .iter()
            .map(|w| (w.text.as_str(), w.rect.x, w.rect.right()))
            .collect();
        assert_eq!(
            places,
            vec![
                ("let", 32.0, 55.0),
                ("x", 64.0, 71.0),
                ("=", 80.0, 87.0),
                ("1;", 96.0, 111.0)
            ]
        );
        assert!(line.words.iter().all(|w| w.rect.y == 2.0 * ROW));
        assert!(lay_out("  \t ", 0).words.is_empty());
    }

    #[test]
    fn marks_carry_their_line() {
        let text = format!("{}mail lena@example.com now\n\nend", "\n".repeat(60));
        let (lines, marks) = marks_in(&text, 7, None);
        assert_eq!(lines, 2);
        let [mark] = &marks[..] else {
            panic!("{} marks", marks.len());
        };
        assert_eq!(
            (mark.rule, mark.text.as_str()),
            ("email", "lena@example.com")
        );
        assert_eq!((mark.file, mark.line), (7, 61));
        assert_eq!(mark.around, "mail lena@example.com now");
    }

    #[test]
    fn long_lines_wrap_like_in_a_terminal() {
        let parts: Vec<String> = rows(3, "a\tbcdefg", Some(6))
            .into_iter()
            .map(|row| row.text)
            .collect();
        assert_eq!(parts, ["a   bc", "defg"]);
        let text = "\nto lena@example.com now";
        let (count, marks) = marks_in(text, 0, Some(20));
        assert_eq!((count, marks.len()), (2, 1));
        assert_eq!(marks[0].line, 2);
    }
}
