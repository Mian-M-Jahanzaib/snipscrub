//! What the user has set. It's kept in a file on this PC, and nowhere else
//! (docs/decisions/0023).

use std::error::Error;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use snipscrub_core::detect::WordList;
use tauri::State;

use crate::replace::Keep;

/// All there is to set. What a file doesn't say is as it is at first.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Whether a picture with something private in it stays on the clipboard
    /// until the user says what to hide.
    pub ask_first: bool,
    /// What stays of a saved screenshot with something private in it.
    pub keep: Keep,
    /// Whether a screenshot stays on the clipboard when the user deletes its
    /// file.
    pub keep_deleted: bool,
    /// The user's own words and phrases, which are hidden too.
    pub words: Vec<String>,
    /// Whether the user doesn't want Windows to start the app. What Windows
    /// really does is up to its own settings, too: see `autostart.rs`.
    pub no_autostart: bool,
}

/// The settings as they are now, and their file.
pub struct Store {
    /// Locked while it's written.
    file: Mutex<PathBuf>,
    /// Never locked for long: the watch asks too.
    now: Mutex<Settings>,
}

impl Store {
    /// Reads the settings, if there's a file yet. One that can't be read is an
    /// error: without it, nobody would notice that their words aren't hidden.
    pub fn open(file: PathBuf) -> Result<Self, Box<dyn Error>> {
        let settings = match fs::read(&file) {
            Ok(text) => serde_json::from_slice(&text).map_err(io::Error::from),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Settings::default()),
            Err(error) => Err(error),
        };
        let settings = settings.map_err(|error| {
            let file = file.display();
            format!("its settings can't be read ({error}).\n\nFix or delete this file: {file}")
        })?;
        Ok(Self {
            file: Mutex::new(file),
            now: Mutex::new(settings),
        })
    }

    pub fn asks_first(&self) -> bool {
        self.now().ask_first
    }

    pub fn keep(&self) -> Keep {
        self.now().keep
    }

    pub fn forgets_deleted(&self) -> bool {
        !self.now().keep_deleted
    }

    pub fn words(&self) -> WordList {
        WordList::new(&self.now().words)
    }

    pub fn may_autostart(&self) -> bool {
        !self.now().no_autostart
    }

    fn now(&self) -> MutexGuard<'_, Settings> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes them, and writes the file.
    pub fn change(&self, change: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        let mut settings = self.now().clone();
        change(&mut settings);
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        // The old file is there until the new one is complete.
        let path = file.with_extension("new");
        let mut new = File::create(&path)?;
        new.write_all(&serde_json::to_vec_pretty(&settings)?)?;
        new.sync_all()?;
        drop(new);
        fs::rename(path, &*file)?;
        *self.now() = settings;
        Ok(())
    }
}

/// For the window's page.
#[tauri::command(async)]
pub fn settings(store: State<Arc<Store>>) -> Settings {
    store.now().clone()
}

/// Keeps what the user has changed. It counts from the next picture on.
#[tauri::command(async)]
pub fn change_settings(store: State<Arc<Store>>, settings: Settings) -> Result<(), String> {
    let change = |now: &mut Settings| {
        *now = Settings {
            // The page has another command for that.
            no_autostart: now.no_autostart,
            ..settings
        }
    };
    store.change(change).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use super::*;

    #[test]
    fn settings_are_there_the_next_time() {
        let folder = env::temp_dir().join(format!("snipscrub-settings-{}", process::id()));
        let file = folder.join("settings.json");
        let open = || Store::open(file.clone());
        let store = open().unwrap();
        assert_eq!(*store.now(), Settings::default());
        for ask_first in [true, false] {
            let settings = Settings {
                ask_first,
                keep: Keep::Clean,
                keep_deleted: ask_first,
                words: vec!["Acme".into(), "Project Falcon".into()],
                no_autostart: ask_first,
            };
            store.change(|now| *now = settings.clone()).unwrap();
            assert_eq!(*store.now(), settings);
            assert_eq!(*open().unwrap().now(), settings);
        }
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);

        fs::write(&file, r#"{ "words": ["Acme"], "new": 1 }"#).unwrap();
        let store = open().unwrap();
        assert!(!store.asks_first());
        assert_eq!(store.keep(), Keep::Both);
        assert!(store.forgets_deleted());
        assert!(store.may_autostart());
        assert!(store.words() == WordList::new(["Acme"]));

        for broken in ["", "{", r#"{ "words": 5 }"#, r#"{ "keep": "all" }"#] {
            fs::write(&file, broken).unwrap();
            assert!(open().is_err());
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
