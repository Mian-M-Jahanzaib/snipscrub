//! What the window's page may ask for. It shows the last picture, and lets the
//! user hide more in it, or less.
//!
//! All painting is done here. The page only gets pixels that are painted over
//! already, so it shows just what will be copied, and nothing that's hidden
//! gets into the web view (docs/decisions/0022).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use image::{RgbaImage, imageops};
use serde::Serialize;
use snipscrub_core::{Rect, burn};
use tauri::ipc::Response;
use tauri::{AppHandle, State};

use crate::clipboard::Picture;
use crate::elsewhere::Elsewhere;
use crate::files::Files;
use crate::marks::{Area, Choice, Found};
use crate::replace::Original;
use crate::save;
use crate::watch::{Checked, Last, Place, Watch};

type Answer<T> = Result<T, String>;

/// What the window shows, while it's open.
#[derive(Default)]
pub struct Review {
    shown: Mutex<Option<Arc<Shown>>>,
    /// Where the last one was saved.
    saved: Mutex<Option<PathBuf>>,
}

/// A picture, and its pixels as the user sees them.
struct Shown {
    picture: Checked,
    image: RgbaImage,
}

/// What the page is told about the last picture.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LastPicture {
    /// There's none on the clipboard.
    None,
    /// It's being checked, so there will be news.
    Unchecked,
    Checked {
        number: u64,
        width: u32,
        height: u32,
        found: Vec<Found>,
        /// Why nobody knows what's private in it.
        trouble: Option<String>,
        /// Where the original is.
        place: Place,
        hidden: Choice,
    },
}

/// What the page is told when something happens to a picture.
#[derive(Clone, Serialize)]
pub struct PageNews {
    pub number: u64,
    /// Where the original is now.
    pub place: Place,
}

/// The last picture. From now on, the window shows it.
#[tauri::command(async)]
pub fn last_picture(watch: State<Watch>, review: State<Review>) -> Answer<LastPicture> {
    let picture = match watch.last() {
        Last::Other => return Ok(LastPicture::None),
        Last::Unchecked(..) => return Ok(LastPicture::Unchecked),
        Last::Checked(picture) => picture,
    };
    let image = picture.original.image().map_err(to_text)?;
    let shown = Shown {
        image: burn::flatten(&image),
        picture,
    };
    let answer = shown.describe();
    *lock(&review.shown) = Some(Arc::new(shown));
    Ok(answer)
}

/// Copies a screenshot of a made-up e-mail, to show what SnipScrub does.
#[tauri::command(async)]
pub fn copy_example(watch: State<Watch>) -> Answer<()> {
    let image = image::load_from_memory(include_bytes!("../example.png")).map_err(to_text)?;
    let picture = Picture::of(&image.into_rgba8()).map_err(to_text)?;
    watch.copy_new(picture).map_err(to_text)
}

/// The pixels of these areas, one after the other, with `hidden` painted over:
/// four bytes each.
#[tauri::command(async)]
pub fn pixels(
    review: State<Review>,
    number: u64,
    hidden: Choice,
    areas: Vec<Area>,
) -> Answer<Response> {
    let shown = review.shown(number)?;
    let mut pixels = Vec::new();
    for area in areas {
        pixels.append(&mut shown.part(&hidden, area)?.into_raw());
    }
    Ok(Response::new(pixels))
}

/// Copies the picture with `hidden` painted over.
#[tauri::command(async)]
pub fn copy_picture(
    watch: State<Watch>,
    review: State<Review>,
    number: u64,
    hidden: Choice,
) -> Answer<()> {
    let shown = review.shown(number)?;
    let picture = Picture::of(&shown.painted(&hidden)).map_err(to_text)?;
    let checked = Checked {
        choice: Some(hidden),
        ..shown.picture.clone()
    };
    watch.copy(picture, checked).map_err(to_text)
}

/// What the page says about a file that was saved.
#[derive(Debug, PartialEq, Serialize)]
pub struct SavedAs {
    name: String,
    /// The last two folders of its path.
    folder: PathBuf,
}

impl SavedAs {
    fn of(file: &Path) -> Self {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let folder = file.parent().unwrap_or(file);
        let before = folder.parent().and_then(Path::file_name);
        Self {
            name: name.into_owned(),
            folder: before.into_iter().chain(folder.file_name()).collect(),
        }
    }
}

/// Saves the picture with `hidden` painted over. If there's a clean one in the
/// Screenshots folder, or should be, it's that one.
#[tauri::command(async)]
pub fn save_picture(
    app: AppHandle,
    files: State<Files>,
    review: State<Review>,
    number: u64,
    hidden: Choice,
) -> Answer<SavedAs> {
    let png = review.shown(number)?.to_save(&hidden)?;
    let file = match files.put(number, hidden, false) {
        Ok(Some(file)) => file,
        // The user gets a clean one in any case.
        Ok(None) | Err(_) => save::save(&app, &png).map_err(to_text)?,
    };
    let saved = SavedAs::of(&file);
    *lock(&review.saved) = Some(file);
    Ok(saved)
}

/// Opens the folder of the picture that was saved last.
#[tauri::command(async)]
pub fn show_saved(review: State<Review>) -> Answer<()> {
    let file = lock(&review.saved).clone();
    save::show(&file.ok_or("nothing was saved")?).map_err(to_text)
}

/// Where the original of this picture may be, besides the clipboard.
#[tauri::command(async)]
pub fn elsewhere(files: State<Files>, review: State<Review>, number: u64) -> Answer<Elsewhere> {
    let shown = review.shown(number)?;
    let original = shown.original(&files);
    Ok(Elsewhere::look(original.as_ref(), shown.picture.was_copied))
}

/// Opens the folder where the original of this picture is.
#[tauri::command(async)]
pub fn show_original(files: State<Files>, review: State<Review>, number: u64) -> Answer<()> {
    match review.shown(number)?.original(&files) {
        Some(Original::Here(file) | Original::Folder(file)) => save::show(&file),
        Some(Original::Bin) => save::show_bin(),
        None => return Err("it isn't there anymore".into()),
    }
    .map_err(to_text)
}

/// Puts the picture with `hidden` painted over in the place of the original
/// that Windows saved.
#[tauri::command(async)]
pub fn replace_original(
    files: State<Files>,
    review: State<Review>,
    number: u64,
    hidden: Choice,
) -> Answer<()> {
    review.shown(number)?;
    let file = files.put(number, hidden, true)?;
    file.map(|_| ()).ok_or("it isn't there anymore".into())
}

impl Review {
    /// The window is closed: nothing needs the pixels anymore.
    pub fn end(&self) {
        *lock(&self.shown) = None;
    }

    fn shown(&self, number: u64) -> Answer<Arc<Shown>> {
        let shown = lock(&self.shown).clone();
        let shown = shown.filter(|shown| shown.picture.number == number);
        shown.ok_or_else(|| "the window shows another picture by now".into())
    }
}

impl Shown {
    fn describe(&self) -> LastPicture {
        let found = self.found();
        let choice = self.picture.choice.clone();
        LastPicture::Checked {
            number: self.picture.number,
            width: self.image.width(),
            height: self.image.height(),
            found: found.to_vec(),
            trouble: self.picture.found.as_ref().err().cloned(),
            place: self.picture.place,
            hidden: choice.unwrap_or_else(|| Choice::all(found)),
        }
    }

    fn found(&self) -> &[Found] {
        self.picture.found.as_deref().unwrap_or_default()
    }

    /// The whole picture with `hidden` painted over.
    fn painted(&self, hidden: &Choice) -> RgbaImage {
        let mut image = self.image.clone();
        hidden.paint(&mut image, self.found());
        image
    }

    /// Where the file of the original is.
    fn original(&self, files: &Files) -> Option<Original> {
        let (number, time) = (self.picture.number, self.picture.time);
        files.original(number, self.image.dimensions(), time)
    }

    /// What may be saved. An original never is, whatever the page asks for.
    fn to_save(&self, hidden: &Choice) -> Answer<Vec<u8>> {
        let painted = self.painted(hidden);
        if painted == self.image {
            return Err("nothing in it is hidden".into());
        }
        burn::to_png(&painted).map_err(to_text)
    }

    /// The same as `painted`, for a part of it.
    fn part(&self, hidden: &Choice, area: Area) -> Answer<RgbaImage> {
        let Area {
            x,
            y,
            width,
            height,
        } = area;
        let fits = |start: u32, length: u32, end: u32| {
            start.checked_add(length).is_some_and(|stop| stop <= end)
        };
        if !fits(x, width, self.image.width()) || !fits(y, height, self.image.height()) {
            return Err("that's not in the picture".into());
        }
        let mut part = imageops::crop_imm(&self.image, x, y, width, height).to_image();
        for area in hidden.boxes(self.found()) {
            burn::fill(
                &mut part,
                &Rect::from(*area).offset(-(x as f32), -(y as f32)),
            );
        }
        Ok(part)
    }
}

fn to_text(error: impl ToString) -> String {
    error.to_string()
}

/// A thread that broke off can't have left anything half done in these.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use image::Rgba;

    use super::*;

    const fn area(x: u32, y: u32, width: u32, height: u32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    /// A picture where every pixel has its own color, with two things in it.
    fn shown() -> Shown {
        let image = RgbaImage::from_fn(40, 30, |x, y| Rgba([x as u8, y as u8, 200, 255]));
        let thing = |boxes: &[Area]| Found {
            name: "Password".into(),
            boxes: boxes.to_vec(),
        };
        let found = [
            thing(&[area(2, 3, 10, 5)]),
            thing(&[area(8, 6, 10, 5), area(0, 20, 40, 10)]),
        ];
        Shown {
            picture: Checked {
                number: 1,
                time: SystemTime::now(),
                original: Arc::new(Picture::of(&image).unwrap()),
                place: Place::Memory,
                was_copied: true,
                found: Ok(found.into()),
                choice: None,
                stays: None,
            },
            image,
        }
    }

    #[test]
    fn exactly_what_is_chosen_is_painted_over() {
        let shown = shown();
        let hidden = Choice {
            found: vec![1],
            own: vec![area(30, 0, 5, 5)],
        };
        let painted = shown.painted(&hidden);
        for (x, y, pixel) in painted.enumerate_pixels() {
            let boxes = [area(8, 6, 10, 5), area(0, 20, 40, 10), area(30, 0, 5, 5)];
            let want = match boxes.iter().any(|area| area.holds(x, y)) {
                true => burn::COLOR,
                false => *shown.image.get_pixel(x, y),
            };
            assert_eq!(*pixel, want, "at {x},{y}");
        }
    }

    #[test]
    fn an_original_is_never_saved() {
        let shown = shown();
        let choice = |found: &[usize], own: &[Area]| Choice {
            found: found.to_vec(),
            own: own.to_vec(),
        };
        // The last two hide nothing, though they don't look like it.
        for nothing in [
            choice(&[], &[]),
            choice(&[7], &[]),
            choice(&[], &[area(5, 5, 0, 9)]),
        ] {
            assert!(shown.to_save(&nothing).is_err());
        }
        for hidden in [choice(&[0], &[]), choice(&[], &[area(39, 29, 1, 1)])] {
            let png = shown.to_save(&hidden).unwrap();
            let saved = image::load_from_memory(&png).unwrap().into_rgba8();
            assert!(saved == shown.painted(&hidden));
        }
    }

    #[test]
    fn the_page_says_where_a_file_is() {
        let saved = SavedAs::of(Path::new(r"C:\Users\dana\Pictures\Screenshots\a b.png"));
        let (name, folder) = ("a b.png".into(), r"Pictures\Screenshots".into());
        assert_eq!(saved, SavedAs { name, folder });
        assert_eq!(
            SavedAs::of(Path::new(r"D:\Shots\a.png")).folder,
            Path::new("Shots")
        );
    }

    #[test]
    fn a_part_shows_what_the_whole_does() {
        let shown = shown();
        let all = Choice::all(shown.found());
        for hidden in [
            &all,
            &Choice {
                found: vec![],
                ..all.clone()
            },
        ] {
            let painted = shown.painted(hidden);
            for part in [area(0, 0, 40, 30), area(5, 4, 20, 18), area(9, 7, 1, 1)] {
                let Area {
                    x,
                    y,
                    width,
                    height,
                } = part;
                let want = imageops::crop_imm(&painted, x, y, width, height).to_image();
                assert!(shown.part(hidden, part).unwrap() == want);
            }
        }
        assert!(shown.part(&all, area(30, 0, 11, 5)).is_err());
        assert!(shown.part(&all, area(0, u32::MAX, 1, 2)).is_err());
    }
}
