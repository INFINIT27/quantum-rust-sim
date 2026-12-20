//! Examples of one's own: programs saved from the lab, listed after the built-in examples, and
//! deleted from it again.
//!
//! The built-in examples ([`crate::examples`]) are compiled into the binary and never change. A
//! saved example is a file, `<name>.qsim`, in a folder of the user's own (the [`Shelf`]), so it
//! survives closing the lab and can be opened, copied or edited with any editor. The file is the
//! program text exactly as it was in the editor; nothing else is stored, so its name is its file
//! name.
//!
//! # Where the folder is
//!
//! Each system has a place for an application's files that belong to the user
//! ([`default_dir`]): `%APPDATA%` on Windows, `~/Library/Application Support` on macOS, and
//! `$XDG_DATA_HOME` (or `~/.local/share`) elsewhere. The lab keeps its examples in a folder of
//! its own inside it. Not the project's folder: a saved example is the user's work, not the lab's
//! source, and it should be there however the lab was started.
//!
//! # Names
//!
//! A name becomes a file name, so it is held to what every system accepts in one ([`check_name`]):
//! letters, digits, spaces and a few marks, no separators of folders, not a name Windows keeps for
//! a device, and not a built-in example's name, so the menu never shows two entries alike. Windows
//! and macOS compare file names without regard to case, so two names that differ only in case are
//! the same example here too, on every system.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::constants::{SAVED_APP_DIR, SAVED_EXAMPLES_DIR, SAVED_NAME_MAX_CHARS};
use crate::examples::Example;

/// The extension of a program file. Not tunable: it is the language's, the one the command-line
/// runner and the example programs use.
// ALGORITHM CONSTANT: the language's file extension.
const PROGRAM_EXTENSION: &str = "qsim";

/// One saved example: its name, as shown in the menu, and its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedExample {
    /// The name, the file's name without its extension.
    pub name: String,
    /// The file holding the program.
    pub path: PathBuf,
}

/// The folder saved examples are kept in, inside the user's application data (see the module
/// documentation); `None` when the system gives no such place (no home folder is known).
pub fn default_dir() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let base = if cfg!(windows) {
        var("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| var("HOME").map(|home| PathBuf::from(home).join(".local/share")))
    };
    base.map(|base| base.join(SAVED_APP_DIR).join(SAVED_EXAMPLES_DIR))
}

/// The name, without spaces at its ends, if it can name a saved example; if not, why not.
///
/// Allowed: letters and digits (of any script), spaces, and `- _ ( ) , + ' .`. Not allowed: an
/// empty name, one longer than [`SAVED_NAME_MAX_CHARS`], one ending in `.` (Windows drops it, so
/// the file would not be found by that name), a name Windows keeps for a device (`CON`, `NUL`,
/// `COM1`, ...), and a built-in example's name.
pub fn check_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give the example a name.".to_string());
    }
    if name.chars().count() > SAVED_NAME_MAX_CHARS {
        return Err(format!(
            "A name has at most {SAVED_NAME_MAX_CHARS} characters."
        ));
    }
    if let Some(bad) = name
        .chars()
        .find(|&c| !(c.is_alphanumeric() || " -_(),+'.".contains(c)))
    {
        return Err(format!(
            "“{bad}” cannot be part of a file name everywhere. Use letters, digits, spaces and \
             - _ ( ) , + ' ."
        ));
    }
    if name.ends_with('.') {
        return Err("A name cannot end with a dot.".to_string());
    }
    // ALGORITHM CONSTANT: the device names Windows reserves, which no file may take.
    const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
    let upper = name.to_uppercase();
    let numbered = |prefix: &str| {
        upper
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit())
    };
    if RESERVED.contains(&upper.as_str()) || numbered("COM") || numbered("LPT") {
        return Err(format!("“{name}” is the name of a device on Windows."));
    }
    if let Some(example) = Example::ALL
        .iter()
        .find(|example| example.name().to_lowercase() == name.to_lowercase())
    {
        return Err(format!(
            "“{}” is a built-in example; choose another name.",
            example.name()
        ));
    }
    Ok(name)
}

/// The folder of saved examples, and what is in it as last read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shelf {
    dir: Option<PathBuf>,
    examples: Vec<SavedExample>,
    error: Option<String>,
}

impl Shelf {
    /// The shelf in [`default_dir`], read.
    pub fn open() -> Self {
        Self::read(default_dir())
    }

    /// The shelf in `dir`, read; it need not exist yet. Tests use a folder of their own.
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self::read(Some(dir.into()))
    }

    fn read(dir: Option<PathBuf>) -> Self {
        let mut shelf = Shelf {
            dir,
            examples: Vec::new(),
            error: None,
        };
        shelf.refresh();
        shelf
    }

    /// The folder, if there is one.
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// The saved examples, by name, as last read.
    pub fn examples(&self) -> &[SavedExample] {
        &self.examples
    }

    /// Why the folder could not be read last time, if it could not.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The saved example of this name, compared without regard to case.
    pub fn find(&self, name: &str) -> Option<&SavedExample> {
        let name = name.trim().to_lowercase();
        self.examples
            .iter()
            .find(|example| example.name.to_lowercase() == name)
    }

    /// Reads the folder again: every `.qsim` file in it, sorted by name without regard to case.
    /// A folder that does not exist yet holds nothing; any other failure is kept in
    /// [`Shelf::error`], with the list left empty.
    pub fn refresh(&mut self) {
        self.examples.clear();
        self.error = None;
        let Some(dir) = &self.dir else {
            return;
        };
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                self.error = Some(format!("Could not read {}: {error}", dir.display()));
                return;
            }
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_program = path.extension().is_some_and(|e| e == PROGRAM_EXTENSION);
            if !is_program || !path.is_file() {
                continue;
            }
            if let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) {
                self.examples.push(SavedExample {
                    name: name.to_string(),
                    path: path.clone(),
                });
            }
        }
        self.examples
            .sort_by_key(|example| (example.name.to_lowercase(), example.name.clone()));
    }

    /// Saves `source` as the example `name` (checked by [`check_name`]), creating the folder if
    /// needed, and returns the name saved. An example of the same name, in any case, is replaced:
    /// the caller asks first. Its file is removed when the case differs, so the new name's case
    /// is the one kept, whatever the system.
    pub fn save(&mut self, name: &str, source: &str) -> Result<String, String> {
        let name = check_name(name)?.to_string();
        let Some(dir) = self.dir.clone() else {
            return Err("No folder for saved examples: the system gives no home folder.".into());
        };
        fs::create_dir_all(&dir)
            .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
        let path = dir.join(format!("{name}.{PROGRAM_EXTENSION}"));
        if let Some(old) = self.find(&name).filter(|old| old.name != name) {
            fs::remove_file(&old.path)
                .map_err(|error| format!("Could not replace {}: {error}", old.path.display()))?;
        }
        let written = fs::write(&path, source)
            .map_err(|error| format!("Could not write {}: {error}", path.display()));
        self.refresh();
        written.map(|()| name)
    }

    /// The program saved as `name`, read from its file now (so a change made to the file outside
    /// the lab is what loads).
    pub fn load(&self, name: &str) -> Result<String, String> {
        let example = self
            .find(name)
            .ok_or_else(|| format!("No saved example is named “{name}”."))?;
        fs::read_to_string(&example.path)
            .map_err(|error| format!("Could not read {}: {error}", example.path.display()))
    }

    /// Deletes the example `name`: its file is removed. The caller asks first.
    pub fn delete(&mut self, name: &str) -> Result<(), String> {
        let example = self
            .find(name)
            .cloned()
            .ok_or_else(|| format!("No saved example is named “{name}”."))?;
        let removed = fs::remove_file(&example.path)
            .map_err(|error| format!("Could not delete {}: {error}", example.path.display()));
        self.refresh();
        removed
    }
}

#[cfg(test)]
#[path = "../tst/saved_tests.rs"]
mod tests;
