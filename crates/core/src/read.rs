//! Read step: find the text in an image, with a box around every word.
//!
//! The OCR engine built into Windows (`Windows.Media.Ocr`) reads the whole
//! image first: it's fast, finds where the lines are and reads app text well.
//! It sometimes skips a word while reading the words around it, so a second
//! pass re-reads the areas it skipped (docs/decisions/0008). It also skips or
//! garbles code fonts, so the line model (`crate::model`) reads those areas
//! and reads again the parts of first-pass lines that may hold secrets
//! (docs/decisions/0009).

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;

use std::ops::Range;

use crate::detect::again;
use crate::ink::{InkMap, ink_box, luma};
use crate::model::{LineModel, ModelError, Strips};
use crate::{Line, Pass, Reading, Rect, Word};

/// Skipped areas are re-read at this enlargement. A key the first pass
/// skipped read correctly at 2x and not at all at 1x.
const SECOND_PASS_SCALE: f32 = 2.0;
/// Room left around a skipped area when it's cropped out, as a share of its
/// height. The engine reads poorly when text touches the edge of the image.
const CROP_MARGIN: f32 = 0.5;
/// A second-pass word that lies mostly inside a known word is the same word
/// read again.
const SAME_WORD_OVERLAP: f32 = 0.5;
/// An unreadable area less than this many times as wide as it is tall holds
/// under about five characters: too short for an email, phone number or key,
/// so it isn't flagged. Avatar initials and "..." are this short.
const MIN_FLAG_ASPECT: f32 = 2.5;
/// It isn't either if the line model makes out fewer letters and digits in it
/// than this: icons, arrows and grass in a photo have edges like letters do.
const MIN_FLAG_LETTERS: usize = 4;
/// ...unless it has a piece with no wide gap in it that's at least this many
/// times as wide as the area is tall. Two lines of a chat and the picture
/// beside them can be one area, and the model may see only the initials.
const LONG_PIECE: f32 = 5.0;
/// The line model's reading of a skipped area is used when the model is at
/// least this sure of it; otherwise Windows OCR tries the area again.
pub(crate) const AREA_CONFIDENCE: f32 = 0.6;
/// ...and gives at least this many characters for each stretch of the area
/// as wide as it's tall. Real text has 0.65 or more.
const MIN_CHARS: f32 = 0.6;
/// Part of a first-pass line is replaced by the model's reading of it only
/// when the model is at least this sure...
const CODE_LINE_CONFIDENCE: f32 = 0.8;
/// ...and keeps at least this share of the characters Windows OCR read there.
const CODE_LINE_KEEP: f32 = 0.8;
/// A word at least this long, with a digit and at least `KEY_LIKE_LETTERS`
/// letters, looks like a key or token. Dates and times have fewer letters.
const KEY_LIKE_LENGTH: usize = 12;
const KEY_LIKE_LETTERS: usize = 4;
/// Words of a first-pass line closer than this many line heights are taken
/// to be glued together. Windows OCR splits glued code text at its symbols,
/// leaving gaps of up to about 0.45 line heights where the image has no
/// space; a real space in a code font leaves 0.5 or more.
const GLUED_GAP: f32 = 0.5;
/// How far below a line's letters an underscore may sit, in line heights.
const UNDERSCORE_DROP: f32 = 0.2;
/// A line's words are at least this tall, in pixels, unless they're dashes.
const MIN_LINE_HEIGHT: f32 = 8.0;
/// `ab.co`: anything shorter in front of the ending isn't an email address.
const MIN_HOST_LENGTH: usize = 5;

/// How a cropped area is prepared before it's read again.
#[derive(Clone, Copy)]
enum Prepare {
    AsIs,
    /// Only the crop's brightest pixels kept, as black on white. Reads light
    /// text on a colored chip, which the engine otherwise sees as a shape.
    LightText,
    /// Only the crop's darkest pixels kept, as black on white.
    DarkText,
}

/// What's known about a screenshot from reading it before, when it's read
/// again with boxes painted over what was found. It holds the screenshot's
/// text, so keep it only as long as the screenshot.
#[derive(Default)]
pub struct Notes {
    strips: Strips,
    /// The boxes painted over it so far. They're not text, and text beside
    /// one doesn't go on inside it.
    pub painted: Vec<Rect>,
}

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error(
        "Windows can't read text in pictures in any of your languages. Add another one, such as \
         English, in Settings > Time & language > Language & region"
    )]
    NoLanguage,
    #[error("the image is empty")]
    EmptyImage,
    #[error("Windows OCR failed: {0}")]
    Windows(#[from] windows::core::Error),
    #[error(transparent)]
    Model(#[from] ModelError),
}

/// What Windows reads with. It can't read every language, such as Ukrainian or
/// Hindi. Then it's the engine for another one it has, English if possible:
/// most of what's private is in Latin letters anyway.
fn engine() -> Result<OcrEngine, ReadError> {
    if let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() {
        return Ok(engine);
    }
    let mut others: Vec<_> = OcrEngine::AvailableRecognizerLanguages()?
        .into_iter()
        .collect();
    let is_english = |language: &Language| {
        let tag = language.LanguageTag();
        tag.is_ok_and(|tag| tag.to_string_lossy().starts_with("en"))
    };
    others.sort_by_key(|language| !is_english(language));
    let mut engines = others.iter().map(OcrEngine::TryCreateFromLanguage);
    engines.find_map(Result::ok).ok_or(ReadError::NoLanguage)
}

/// Reads text from images with the Windows OCR engine and the line model.
pub struct Reader {
    engine: OcrEngine,
    max_dimension: u32,
    model: Option<LineModel>,
}

impl Reader {
    /// Creates a reader for the first of the user's languages that Windows can
    /// read, or for English if it can't read any, with the line model.
    pub fn new() -> Result<Self, ReadError> {
        let mut reader = Self::windows_only()?;
        reader.model = Some(LineModel::load()?);
        Ok(reader)
    }

    /// A reader without the line model, to measure what the model adds.
    /// Misses most code-font text: not for real use.
    pub fn windows_only() -> Result<Self, ReadError> {
        let engine = engine()?;
        let max_dimension = OcrEngine::MaxImageDimension()?;
        Ok(Self {
            engine,
            max_dimension,
            model: None,
        })
    }

    /// Whether this reader has the line model.
    pub fn has_model(&self) -> bool {
        self.model.is_some()
    }

    /// The language tag the engine reads, for example `en-US`.
    pub fn language(&self) -> Result<String, ReadError> {
        Ok(self
            .engine
            .RecognizerLanguage()?
            .LanguageTag()?
            .to_string_lossy())
    }

    /// The whole read step: reads the image once, then re-reads the areas
    /// that look like text but got no words back.
    pub fn read(&self, image: &RgbaImage) -> Result<Reading, ReadError> {
        self.read_again(image, &mut Notes::default())
    }

    /// `read`, for a screenshot read before and painted over since. Much
    /// faster, as most of it is still the same.
    pub fn read_again(&self, image: &RgbaImage, notes: &mut Notes) -> Result<Reading, ReadError> {
        let first = self.first_pass(image, 1.0)?;
        self.fill_in(image, first, notes)
    }

    /// Reads the whole image once, enlarged by `scale` first. Boxes are
    /// returned in the original image's pixels.
    pub fn first_pass(&self, image: &RgbaImage, scale: f32) -> Result<Vec<Line>, ReadError> {
        self.recognize(image, scale, Pass::First)
    }

    /// Reads again with the line model the parts of `first` that may hold
    /// secrets, then finds the areas of `image` that look like text but that
    /// no word covers and reads each one: with the line model, or failing that
    /// with Windows OCR, cropped out and enlarged. What's still unread then
    /// gets one more try, with the text separated from its background.
    /// Returns `first` (with the model's readings in place) and the new lines
    /// after it.
    pub fn second_pass(&self, image: &RgbaImage, first: Vec<Line>) -> Result<Reading, ReadError> {
        self.fill_in(image, first, &mut Notes::default())
    }

    /// The rest of `read_again`, after its first pass.
    pub(crate) fn fill_in(
        &self,
        image: &RgbaImage,
        first: Vec<Line>,
        notes: &mut Notes,
    ) -> Result<Reading, ReadError> {
        let Notes { strips, painted } = notes;
        // Every box Windows OCR gave stays known, even where the model
        // replaces a line, so the ink under it still counts as read.
        let mut known = rects(&first);
        let words = known.len();
        known.extend_from_slice(painted);
        let mut lines = first;
        if let Some(model) = &self.model {
            for line in &mut lines {
                if let Some(better) = read_code_runs(model, image, line, &known, painted, strips)? {
                    known.extend(better.words.iter().map(|w| w.rect));
                    *line = better;
                }
                if let Some(better) = read_named(model, image, line, painted, strips)? {
                    known.extend(better.words.iter().map(|w| w.rect));
                    *line = better;
                }
            }
        }

        let mut ink = InkMap::new(image);
        ink.erase_boxes(painted);
        ink.erase_words(&known[..words]);
        ink.erase_words(&known[words + painted.len()..]);
        let reread = ink.text_areas();

        let mut found = Vec::new();
        let mut read_by_model = Vec::new();
        let mut unread = Vec::new();
        for area in &reread {
            let mut new = match &self.model {
                Some(model) => read_area(model, image, area, &mut known, strips)?,
                None => Vec::new(),
            };
            if new.is_empty() {
                new = self.reread(image, area, Prepare::AsIs, &mut known)?;
            } else {
                // The model's word boxes are estimates: count its whole area as read.
                read_by_model.push(*area);
            }
            if new.is_empty() {
                unread.push(*area);
            }
            found.extend(new);
        }
        ink.erase_words(&rects(&found));
        ink.erase_words(&read_by_model);

        let mut found_late = Vec::new();
        let mut still_unread = Vec::new();
        for area in with_missing(ink.text_areas(), unread) {
            let mut new = self.reread(image, &area, Prepare::LightText, &mut known)?;
            if new.is_empty() {
                new = self.reread(image, &area, Prepare::DarkText, &mut known)?;
            }
            if new.is_empty() {
                still_unread.push(area);
            }
            found_late.extend(new);
        }
        ink.erase_words(&rects(&found_late));

        lines.extend(found);
        lines.extend(found_late);
        let mut unreadable = Vec::new();
        for area in with_missing(ink.text_areas(), still_unread) {
            let letters = match &self.model {
                Some(model) => model
                    .read_area(image, &area, strips)?
                    .map_or(0, |line| letters(&line.text())),
                // Nobody knows, so it counts.
                None => MIN_FLAG_LETTERS,
            };
            if may_be_private(&area, letters, ink.widest_piece(&area)) {
                unreadable.push(area);
            }
        }
        Ok(Reading {
            lines,
            reread,
            unreadable,
        })
    }

    /// Crops `area` out of `image` and reads it at 2x. Returns the lines of
    /// words that aren't in `known`, and adds those words to it.
    fn reread(
        &self,
        image: &RgbaImage,
        area: &Rect,
        prepare: Prepare,
        known: &mut Vec<Rect>,
    ) -> Result<Vec<Line>, ReadError> {
        let (width, height) = image.dimensions();
        let (x0, y0, x1, y1) = area
            .expand(area.height * CROP_MARGIN)
            .pixel_bounds(width, height);
        if x1 <= x0 || y1 <= y0 {
            return Ok(Vec::new());
        }
        let mut crop = imageops::crop_imm(image, x0, y0, x1 - x0, y1 - y0).to_image();
        match prepare {
            Prepare::AsIs => {}
            Prepare::LightText => separate_text(&mut crop, true),
            Prepare::DarkText => separate_text(&mut crop, false),
        }

        let mut lines = Vec::new();
        for line in self.recognize(&crop, SECOND_PASS_SCALE, Pass::Second)? {
            let mut words = Vec::new();
            for word in line.words {
                let rect = word.rect.offset(x0 as f32, y0 as f32);
                if !is_known(&rect, known) {
                    known.push(rect);
                    words.push(Word { rect, ..word });
                }
            }
            if !words.is_empty() {
                lines.push(Line {
                    words,
                    pass: Pass::Second,
                });
            }
        }
        Ok(lines)
    }

    /// One OCR run over `image`, enlarged by `scale` first.
    fn recognize(&self, image: &RgbaImage, scale: f32, pass: Pass) -> Result<Vec<Line>, ReadError> {
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            return Err(ReadError::EmptyImage);
        }

        let scale = fit_scale(width, height, scale, self.max_dimension);
        let scaled;
        let pixels = if (scale - 1.0).abs() < f32::EPSILON {
            image
        } else {
            let new_width = ((width as f32) * scale).round().max(1.0) as u32;
            let new_height = ((height as f32) * scale).round().max(1.0) as u32;
            scaled = imageops::resize(image, new_width, new_height, FilterType::CatmullRom);
            &scaled
        };

        let bitmap = to_software_bitmap(pixels)?;
        let result = self.engine.RecognizeAsync(&bitmap)?.join()?;
        // Windows OCR straightens an image whose text looks tilted to it, and
        // the boxes it gives are the ones in the straightened image. Mountains
        // on the wallpaper are enough for it to see a tilt that isn't there.
        let tilt = result
            .TextAngle()
            .and_then(|angle| angle.Value())
            .unwrap_or(0.0) as f32;
        let (middle_x, middle_y) = (width as f32 / 2.0, height as f32 / 2.0);

        let mut lines = Vec::new();
        for line in result.Lines()? {
            let mut words = Vec::new();
            for word in line.Words()? {
                let r = word.BoundingRect()?;
                let rect = Rect {
                    x: r.X / scale,
                    y: r.Y / scale,
                    width: r.Width / scale,
                    height: r.Height / scale,
                };
                words.push(Word {
                    text: word.Text()?.to_string_lossy(),
                    rect: rect.turned(tilt, middle_x, middle_y),
                });
            }
            lines.push(Line { words, pass });
        }
        Ok(lines)
    }
}

/// `line` with the parts that may hold secrets read again by the line model,
/// or `None` if the model changed nothing. Each run of glued words (`runs`)
/// is read again on its own when Windows OCR skipped text inside it, when a
/// word in it is worth reading again, or when its words joined back together
/// glue `=`, `:` or `@` between other characters (Windows OCR splits
/// `KEY="value"` at the quote). Reading whole lines again took seconds on
/// screens full of long log lines.
fn read_code_runs(
    model: &LineModel,
    image: &RgbaImage,
    line: &Line,
    known: &[Rect],
    painted: &[Rect],
    strips: &mut Strips,
) -> Result<Option<Line>, ReadError> {
    let runs = runs(image, &line.words, known, painted);
    let mut words = Vec::with_capacity(line.words.len());
    let mut changed = false;
    for (i, run) in runs.iter().enumerate() {
        let old = &line.words[run.words.clone()];
        let joined: Vec<char> = old.iter().flat_map(|w| w.text.chars()).collect();
        let worth = run.skipped
            || old.iter().any(|w| worth_rereading(&w.text))
            || glued(&joined)
            || ends_like_a_host(&joined);
        let new = if worth {
            // The crop may reach halfway to the runs beside it.
            let left = match i {
                0 => 0.0,
                _ => midpoint(&line.words[run.words.start - 1], &old[0]),
            };
            let right = match runs.get(i + 1) {
                Some(next) => midpoint(&old[old.len() - 1], &line.words[next.words.start]),
                None => image.width() as f32,
            };
            read_run(model, image, old, &run.text, left, right, strips)?
        } else {
            None
        };
        match new {
            Some(new) => {
                words.extend(new);
                changed = true;
            }
            None => words.extend_from_slice(old),
        }
    }
    Ok(changed.then_some(Line {
        words,
        pass: Pass::CodeLine,
    }))
}

/// The line model's reading of a whole line that says something private is on
/// it while no rule finds that, if it's better: in small code fonts, Windows
/// OCR reads some `Password` as `Passinrd` and some digits as letters.
fn read_named(
    model: &LineModel,
    image: &RgbaImage,
    line: &Line,
    painted: &[Rect],
    strips: &mut Strips,
) -> Result<Option<Line>, ReadError> {
    let Some(text) = bounds(line.words.iter().map(|w| w.rect)) else {
        return Ok(None);
    };
    let right = image.width() as f32;
    // A name whose value is painted over lacks it too.
    let row = Rect {
        width: right - text.x,
        ..text
    };
    if painted.iter().any(|p| p.overlap_area(&row) > 0.0) || !again::lacks_value(line) {
        return Ok(None);
    }
    let words = read_run(model, image, &line.words, &text, 0.0, right, strips)?;
    let better = words.map(|words| Line {
        words,
        pass: Pass::CodeLine,
    });
    Ok(better.filter(|better| again::has_value(line, better)))
}

/// The line model's reading of one run of words, if the model is sure of it
/// and it keeps most of the characters Windows OCR read there.
fn read_run(
    model: &LineModel,
    image: &RgbaImage,
    old: &[Word],
    text: &Rect,
    left: f32,
    right: f32,
    strips: &mut Strips,
) -> Result<Option<Vec<Word>>, ReadError> {
    let Some(read) = model.read_box(image, text, left, right, strips)? else {
        return Ok(None);
    };
    let before: usize = old.iter().map(|w| visible_chars(&w.text)).sum();
    let kept = visible_chars(&read.text()) as f32 >= CODE_LINE_KEEP * before as f32;
    let sure = read.confidence >= CODE_LINE_CONFIDENCE;
    Ok((sure && kept && !read.words.is_empty()).then_some(read.words))
}

/// Words of a line with no real space between them.
#[derive(Debug, PartialEq)]
struct Run {
    words: Range<usize>,
    /// Whether text Windows OCR skipped lies between two of the words, or
    /// right beside them.
    skipped: bool,
    /// The box around the words and the skipped text.
    text: Rect,
}

/// Splits a line's words, in reading order, into runs Windows OCR read with
/// no real space between them: the gap between neighbors is under
/// `GLUED_GAP` line heights, or holds ink no word covers (text Windows OCR
/// skipped, as it does in the middle of glued code). Text it skipped right
/// before the line's first word or after its last is part of their run too.
/// A `painted` box in a gap ends the run.
/// Any ink counts, even a lone `@` too small for the ink finder
/// (`crate::ink`) to call text; a spreadsheet's grid joins its cells too,
/// which measured no worse.
fn runs(image: &RgbaImage, words: &[Word], known: &[Rect], painted: &[Rect]) -> Vec<Run> {
    let Some(line) = bounds(words.iter().map(|w| w.rect)) else {
        return Vec::new();
    };
    let height = words.iter().map(|w| w.rect.height).fold(0.0, f32::max);
    // An underscore sits just below the letters.
    let band = Rect {
        height: line.height + (UNDERSCORE_DROP * height).max(2.0),
        ..line
    };
    let gap = GLUED_GAP * height;
    let mut runs = Vec::new();
    let mut run = Run::new(0, &words[0].rect);
    for i in 1..words.len() {
        let (a, b) = (&words[i - 1].rect, &words[i].rect);
        if b.x - a.right() >= gap {
            // A pixel in from each word, so their own edges don't count.
            let between = Rect {
                x: a.right() + 1.0,
                width: b.x - a.right() - 2.0,
                ..band
            };
            let over = painted.iter().any(|p| p.overlap_area(&between) > 0.0);
            if !over && ink_box(image, &between).is_some() {
                run.skipped = true;
            } else {
                runs.push(run);
                run = Run::new(i, b);
            }
        }
        run.words.end = i + 1;
        run.text = run.text.union(b);
    }
    runs.push(run);

    let last = runs.len() - 1;
    for (i, end, step) in [(0, line.x, -1.0), (last, line.right(), 1.0)] {
        // Anything narrower is the edge of a letter, or a line beside it.
        if let Some(text) =
            text_beside(image, &band, end, step * gap, known).filter(|text| text.width >= gap / 2.0)
        {
            runs[i].skipped = true;
            runs[i].text = runs[i].text.union(&text);
        }
    }
    for run in runs.iter_mut().filter(|run| run.skipped) {
        // The words around skipped text may be mere dashes.
        run.text = run.text.union(&Rect {
            y: line.y,
            height: line.height,
            ..run.text
        });
        if run.text.height < MIN_LINE_HEIGHT {
            let room = Rect {
                y: run.text.y - MIN_LINE_HEIGHT,
                height: run.text.height + 2.0 * MIN_LINE_HEIGHT,
                ..run.text
            };
            run.text = ink_box(image, &room).unwrap_or(run.text);
        }
    }
    runs
}

impl Run {
    fn new(word: usize, rect: &Rect) -> Self {
        Self {
            words: word..word + 1,
            skipped: false,
            text: *rect,
        }
    }
}

/// The ink in `band` that follows on from `end`, with gaps smaller than
/// `reach` in it: to the right, or to the left if `reach` is negative. Stops
/// at a `known` word.
fn text_beside(
    image: &RgbaImage,
    band: &Rect,
    end: f32,
    reach: f32,
    known: &[Rect],
) -> Option<Rect> {
    let mut text: Option<Rect> = None;
    let mut edge = end;
    loop {
        // A pixel away, so the edge of the last letter doesn't count.
        let from = edge + reach.signum();
        let next = Rect {
            x: from.min(from + reach),
            width: reach.abs(),
            ..*band
        };
        let on_image = next.x >= 0.0 && next.right() <= image.width() as f32;
        if !on_image || known.iter().any(|k| k.overlap_area(&next) > 0.0) {
            return text;
        }
        let Some(ink) = ink_box(image, &next) else {
            return text;
        };
        edge = if reach > 0.0 { ink.right() } else { ink.x };
        text = Some(text.map_or(ink, |text| text.union(&ink)));
    }
}

/// The x halfway across the gap between two words.
fn midpoint(a: &Word, b: &Word) -> f32 {
    (a.rect.right() + b.rect.x) / 2.0
}

/// The line model's reading of a skipped `area`, as lines of words that
/// aren't in `known` (which they're added to). Empty if the model isn't sure,
/// or read too little to have read all of it.
fn read_area(
    model: &LineModel,
    image: &RgbaImage,
    area: &Rect,
    known: &mut Vec<Rect>,
    strips: &mut Strips,
) -> Result<Vec<Line>, ReadError> {
    let Some(read) = model.read_area(image, area, strips)? else {
        return Ok(Vec::new());
    };
    if read.confidence < AREA_CONFIDENCE || !fills(&read.text(), area) {
        return Ok(Vec::new());
    }
    let words: Vec<Word> = read
        .words
        .into_iter()
        .filter(|w| !is_known(&w.rect, known))
        .collect();
    known.extend(words.iter().map(|w| w.rect));
    Ok(if words.is_empty() {
        Vec::new()
    } else {
        vec![Line {
            words,
            pass: Pass::Model,
        }]
    })
}

/// Whether `text` is long enough to be all of the text in `area`. When a
/// picture or a second line is part of the area, the model may read just the
/// initials on an avatar and be sure of them.
fn fills(text: &str, area: &Rect) -> bool {
    text.chars().count() as f32 * area.height >= MIN_CHARS * area.width
}

/// Whether a word of a first-pass line is worth reading again with the line
/// model. In code fonts Windows OCR garbles the kinds of text the detect step
/// looks for, so the word has to look like one: a key or token
/// (`key_like`), `=`, `:` or `@` glued between other characters
/// (`KEY=value`, `user:pass`, `name@host`, `https://`), or a character
/// Windows OCR tends to put in place of one in code.
fn worth_rereading(word: &str) -> bool {
    const MISREAD: [char; 6] = ['ø', 'Ø', '€', '—', '–', 'ß'];
    let chars: Vec<char> = word.chars().collect();
    word.contains(MISREAD) || key_like(&chars) || glued(&chars)
}

/// At least `KEY_LIKE_LENGTH` characters, with a digit and at least
/// `KEY_LIKE_LETTERS` letters.
fn key_like(word: &[char]) -> bool {
    word.len() >= KEY_LIKE_LENGTH
        && word.iter().any(char::is_ascii_digit)
        && word.iter().filter(|c| c.is_alphabetic()).count() >= KEY_LIKE_LETTERS
}

/// `=`, `:` or `@` between two characters that aren't the same sign and
/// aren't both digits: `a=b` and `s://` count, `::`, `==` and `10:42` don't.
fn glued(word: &[char]) -> bool {
    word.windows(3).any(|w| {
        matches!(w[1], '=' | ':' | '@')
            && w[0] != w[1]
            && w[2] != w[1]
            && !(w[0].is_ascii_digit() && w[2].is_ascii_digit())
    })
}

/// Whether a run ends like an internet address (`example.com`). It may be an
/// email address: in code fonts Windows OCR reads some `@` as `a`.
fn ends_like_a_host(run: &[char]) -> bool {
    const ENDINGS: [&str; 12] = [
        "com", "org", "net", "io", "dev", "co", "edu", "gov", "me", "app", "ai", "uk",
    ];
    let run: String = run.iter().collect();
    let run = run.trim_end_matches(|c: char| !c.is_alphanumeric());
    run.rsplit_once('.').is_some_and(|(name, ending)| {
        let ending = ending.to_lowercase();
        visible_chars(name) >= MIN_HOST_LENGTH && ENDINGS.contains(&ending.as_str())
    })
}

/// Whether an area nobody could read may hold something private: it's wide
/// enough, and has enough `letters`, as far as the line model can tell, or is
/// as wide as a line, going by its `widest` piece.
fn may_be_private(area: &Rect, letters: usize, widest: f32) -> bool {
    area.width >= MIN_FLAG_ASPECT * area.height
        && (letters >= MIN_FLAG_LETTERS || widest >= LONG_PIECE * area.height)
}

/// How many letters and digits there are in `text`.
fn letters(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphanumeric()).count()
}

/// Characters in `text` that aren't spaces.
fn visible_chars(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

/// The smallest rectangle around all of `rects`, or `None` if there are none.
fn bounds(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    rects.reduce(|a, b| a.union(&b))
}

/// `areas`, plus those of `unread` that aren't among them any more: erasing
/// the lines read around one can leave too little of its ink to find it by.
fn with_missing(mut areas: Vec<Rect>, unread: Vec<Rect>) -> Vec<Rect> {
    for area in unread {
        if !is_known(&area, &areas) {
            areas.push(area);
        }
    }
    areas
}

/// Every word box in `lines`.
fn rects(lines: &[Line]) -> Vec<Rect> {
    lines
        .iter()
        .flat_map(|line| line.words.iter().map(|w| w.rect))
        .collect()
}

/// Turns the crop into black text on white: the pixels in the brightest
/// third of its range (or the darkest third) become text, the rest goes.
fn separate_text(crop: &mut RgbaImage, light_text: bool) {
    let (min, max) = crop.pixels().fold((u8::MAX, u8::MIN), |(lo, hi), p| {
        let l = luma(p);
        (lo.min(l), hi.max(l))
    });
    let third = (max - min) / 3;
    for p in crop.pixels_mut() {
        let l = luma(p);
        let is_text = if light_text {
            l > max - third
        } else {
            l < min + third
        };
        *p = if is_text {
            Rgba([0, 0, 0, 255])
        } else {
            Rgba([255, 255, 255, 255])
        };
    }
}

/// Whether `rect` lies mostly inside a word that was already read.
fn is_known(rect: &Rect, known: &[Rect]) -> bool {
    known
        .iter()
        .any(|k| rect.overlap_area(k) > SAME_WORD_OVERLAP * rect.area())
}

/// Lowers `scale` if needed so neither side exceeds what the engine accepts.
fn fit_scale(width: u32, height: u32, scale: f32, max_dimension: u32) -> f32 {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let longest = width.max(height) as f32;
    scale.min(max_dimension as f32 / longest)
}

/// Copies RGBA pixels into the BGRA bitmap the OCR engine expects.
fn to_software_bitmap(image: &RgbaImage) -> Result<SoftwareBitmap, ReadError> {
    let mut bgra = image.as_raw().clone();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = CryptographicBuffer::CreateFromByteArray(&bgra)?;
    let (width, height) = image.dimensions();
    Ok(SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
        BitmapAlphaMode::Premultiplied,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn keeps_requested_scale_when_it_fits() {
        assert_eq!(fit_scale(1920, 1080, 2.0, 10_000), 2.0);
    }

    #[test]
    fn shrinks_scale_to_engine_limit() {
        assert_eq!(fit_scale(4000, 1000, 4.0, 10_000), 2.5);
    }

    #[test]
    fn treats_bad_scale_as_one() {
        assert_eq!(fit_scale(100, 100, 0.0, 10_000), 1.0);
        assert_eq!(fit_scale(100, 100, f32::NAN, 10_000), 1.0);
    }

    #[test]
    fn separates_light_text_from_its_chip() {
        // Dark page, gray chip, light text: as GitHub draws labels in dark mode.
        let page = Rgba([13, 17, 23, 255]);
        let chip = Rgba([110, 118, 129, 255]);
        let text = Rgba([230, 237, 243, 255]);
        let crop = RgbaImage::from_fn(3, 1, |x, _| [page, chip, text][x as usize]);
        let black = Rgba([0, 0, 0, 255]);
        let white = Rgba([255, 255, 255, 255]);

        let mut light = crop.clone();
        separate_text(&mut light, true);
        assert_eq!(
            light.pixels().copied().collect::<Vec<_>>(),
            [white, white, black]
        );

        let mut dark = crop;
        separate_text(&mut dark, false);
        assert_eq!(
            dark.pixels().copied().collect::<Vec<_>>(),
            [black, white, white]
        );
    }

    #[test]
    fn separating_a_flat_crop_leaves_no_text() {
        let mut crop = RgbaImage::from_pixel(4, 4, Rgba([90, 90, 90, 255]));
        separate_text(&mut crop, true);
        assert!(crop.pixels().all(|p| p[0] == 255));
    }

    #[test]
    fn initials_are_not_all_of_a_chat_line() {
        let line = rect(328.0, 692.0, 559.0, 21.0);
        assert!(!fills("DN", &line));
        assert!(fills("card for the conference booking: 4111", &line));
        // An avatar on its own, and a small, wide-set word.
        assert!(fills("SV", &rect(10.0, 10.0, 55.0, 18.0)));
        assert!(fills("main", &rect(10.0, 10.0, 39.0, 7.0)));
    }

    #[test]
    fn icons_hold_nothing_private_but_a_line_may() {
        // The icons by the clock, as wide as a word, and an arrow.
        assert!(!may_be_private(&rect(829.0, 735.0, 73.0, 17.0), 0, 18.0));
        assert!(!may_be_private(&rect(58.0, 87.0, 16.0, 6.0), 1, 16.0));
        // A key at the edge of the screen, cut off halfway up.
        assert!(may_be_private(&rect(15.0, 922.0, 60.0, 8.0), 6, 20.0));
        assert!(!may_be_private(&rect(15.0, 922.0, 16.0, 8.0), 6, 16.0));
        // A chat message with a card number, tied to the picture beside it.
        assert!(may_be_private(&rect(367.0, 705.0, 356.0, 20.0), 0, 346.0));
    }

    #[test]
    fn a_word_read_again_is_known() {
        let key = rect(100.0, 10.0, 40.0, 14.0);
        // The colon of "key:" read again at the edge of a crop.
        assert!(is_known(&rect(134.0, 11.0, 5.0, 12.0), &[key]));
    }

    #[test]
    fn words_that_may_hold_secrets_are_read_again() {
        for word in [
            "DB_PASSWORD=letmein",
            "SECRET=vUJZah9",
            "postgres://app@db",
            "x9Kq2LmZ8vB4nR7t",
            "2ø26",
            "lena.walsh@example.com",
            "user:pass",
        ] {
            assert!(worth_rereading(word), "{word}");
        }
    }

    #[test]
    fn plain_words_dates_and_ordinary_code_are_not_read_again() {
        for word in [
            "Welcome",
            "12345",
            "2026-12-30",
            "2026-06-07T14:43:19.673Z",
            "10:42",
            "std::io::Result;",
            "==",
            "=",
            "items.length;",
        ] {
            assert!(!worth_rereading(word), "{word}");
        }
    }

    fn word(text: &str, x: f32, width: f32) -> Word {
        Word {
            text: text.to_string(),
            rect: rect(x, 10.0, width, 10.0),
        }
    }

    #[test]
    fn runs_split_at_real_spaces_but_not_across_skipped_text() {
        let mut image = RgbaImage::from_pixel(160, 30, Rgba([255, 255, 255, 255]));
        // Text Windows OCR skipped, between the third and fourth words.
        for x in 100..110 {
            for y in 12..18 {
                image.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        let words = [
            word("KEY", 10.0, 20.0),
            word("=", 32.0, 18.0),     // 2 px gap: glued
            word("value", 70.0, 20.0), // 20 px of background: a real space
            word("rest", 120.0, 20.0), // 30 px, with skipped text in it
        ];
        assert_eq!(split(&image, &words), [(0..2, false), (2..4, true)]);
        let blank = RgbaImage::from_pixel(160, 30, Rgba([255, 255, 255, 255]));
        assert_eq!(
            split(&blank, &words),
            [(0..2, false), (2..3, false), (3..4, false)]
        );
        assert_eq!(split(&image, &words[..1]), [(0..1, false)]);
        assert!(split(&image, &[]).is_empty());
    }

    /// The runs' words, and whether text was skipped in them.
    fn split(image: &RgbaImage, words: &[Word]) -> Vec<(Range<usize>, bool)> {
        runs(image, words, &[], &[])
            .into_iter()
            .map(|run| (run.words, run.skipped))
            .collect()
    }

    fn with_ink(boxes: &[Rect]) -> RgbaImage {
        let mut image = RgbaImage::from_pixel(200, 40, Rgba([255, 255, 255, 255]));
        for ink in boxes {
            let (x0, y0, x1, y1) = ink.pixel_bounds(200, 40);
            for x in x0..x1 {
                for y in y0..y1 {
                    image.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                }
            }
        }
        image
    }

    #[test]
    fn a_painted_box_ends_the_text_beside_it() {
        // "url=" and "code=x" around a box painted over an address.
        let painted = rect(46.0, 8.0, 48.0, 14.0);
        let image = with_ink(&[painted]);
        let words = [word("url=", 10.0, 30.0), word("code=x", 100.0, 40.0)];
        assert_eq!(split(&image, &words), [(0..2, true)]);
        let found: Vec<_> = runs(&image, &words, &[painted], &[painted])
            .into_iter()
            .map(|run| (run.words, run.skipped))
            .collect();
        assert_eq!(found, [(0..1, false), (1..2, false)]);
        // Nor does the line's last word go on into the box.
        assert!(!runs(&image, &words[..1], &[painted], &[painted])[0].skipped);
    }

    #[test]
    fn an_underscore_below_the_line_joins_its_words() {
        // "mateo" and "hughes" around an underscore that Windows OCR skipped.
        let image = with_ink(&[rect(61.0, 21.0, 9.0, 1.0)]);
        let words = [word("mateo", 20.0, 40.0), word("hughes", 71.0, 50.0)];
        assert_eq!(split(&image, &words), [(0..2, true)]);
    }

    #[test]
    fn text_right_after_a_line_is_part_of_it() {
        // "org" after "kepler.example.", in three letters 3 px apart.
        let letters = [0.0, 8.0, 16.0].map(|x| rect(104.0 + x, 12.0, 5.0, 8.0));
        let image = with_ink(&letters);
        let words = [word("kepler.example.", 20.0, 80.0)];
        let found = runs(&image, &words, &[], &[]);
        assert!(found[0].skipped);
        assert_eq!((found[0].text.x, found[0].text.right()), (20.0, 125.0));

        // Not when it's a word of its own, or just the line of a border.
        let known = rect(104.0, 12.0, 21.0, 8.0);
        assert!(!runs(&image, &words, &[known], &[])[0].skipped);
        let border = with_ink(&[rect(103.0, 0.0, 1.0, 40.0)]);
        assert!(!runs(&border, &words, &[], &[])[0].skipped);
    }

    #[test]
    fn text_between_dashes_is_read_at_its_own_height() {
        let strokes: Vec<Rect> = (0..15)
            .map(|i| rect(60.0 + 4.0 * i as f32, 8.0, 1.0, 14.0))
            .collect();
        let image = with_ink(&strokes);
        let dash = |x| Word {
            text: "-".to_string(),
            rect: rect(x, 15.0, 5.0, 1.0),
        };
        let found = runs(&image, &[dash(50.0), dash(125.0)], &[], &[]);
        assert_eq!(found.len(), 1);
        assert!(found[0].skipped);
        assert_eq!((found[0].text.y, found[0].text.height), (8.0, 14.0));
    }

    #[test]
    fn a_run_that_ends_like_a_host_may_be_an_email_address() {
        let ends = |run: &str| ends_like_a_host(&run.chars().collect::<Vec<_>>());
        assert!(ends("meiaexample.com"));
        assert!(ends("=samuelaexample.org,"));
        for other in ["server.ts", "a.io", "example", "v2.10", "Done."] {
            assert!(!ends(other), "{other}");
        }
    }

    #[test]
    fn an_unread_area_stays_when_its_ink_is_gone() {
        let (a, b) = (rect(10.0, 10.0, 80.0, 12.0), rect(10.0, 30.0, 80.0, 12.0));
        let found_again = rect(12.0, 10.0, 70.0, 10.0);
        assert_eq!(
            with_missing(vec![found_again], vec![a, b]),
            [found_again, b]
        );
    }

    #[test]
    fn bounds_cover_every_rect() {
        let b = bounds([rect(10.0, 5.0, 20.0, 10.0), rect(40.0, 3.0, 5.0, 14.0)].into_iter());
        assert_eq!(b, Some(rect(10.0, 3.0, 35.0, 14.0)));
        assert_eq!(bounds(std::iter::empty()), None);
    }

    #[test]
    fn a_new_word_touching_a_known_one_is_new() {
        let key = rect(100.0, 10.0, 40.0, 14.0);
        assert!(!is_known(&rect(138.0, 10.0, 200.0, 14.0), &[key]));
        assert!(!is_known(&rect(300.0, 10.0, 40.0, 14.0), &[key]));
    }
}
