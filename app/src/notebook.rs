use kuarsa_vault::Vault;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::editor::Editor;

#[derive(Default, Deserialize, Serialize)]
pub struct Preferences {
    pub root: PathBuf,
    pub note: String,
    pub vim: bool,
}

impl Preferences {
    pub fn load(base: &Path) -> Self {
        fs::read(base.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_slice(&s).ok())
            .unwrap_or_default()
    }

    pub fn store(&self, base: &Path) -> io::Result<()> {
        fs::create_dir_all(base)?;
        let file = tempfile::NamedTempFile::new_in(base)?;
        serde_json::to_writer(&file, self)?;
        file.persist(base.join("settings.json"))
            .map_err(|e| e.error)?;
        Ok(())
    }
}

pub fn starter(base: &Path) -> io::Result<PathBuf> {
    let root = base.join("Field Notes");
    if !root.try_exists()? {
        fs::create_dir_all(base)?;
        fs::create_dir(&root)?;
        let mut vault = Vault::open(&root)?;
        vault.create("Journal", true, "")?;
        vault.create("Resources", true, "")?;
        for (path, body) in [
            ("Welcome.md", include_str!("../assets/welcome.md")),
            ("Journal/Tide pools.md", "# Tide pools\n\nLook for ochre sea stars at low tide. Pack [[The field kit]].\n\n[[Welcome]]"),
            ("Journal/First light.md", "# First light\n\nSketch the headland before the fog arrives."),
            ("Resources/The field kit.md", "# The field kit\n\n- Waterproof pencil\n- Hand lens\n- Tide table\n\nNext walk · [[Tide pools]]"),
            ("Reading list.md", "# Reading list\n\nThe Sea Around Us — Rachel Carson\n\n[[Welcome]]"),
        ] {
            vault.create(path, false, body)?;
        }
    }
    Ok(root)
}

#[derive(Default)]
pub struct Notebook {
    pub prefs: Preferences,
    pub vault: Vault,
    pub editor: Editor,
    pub back: Vec<String>,
    pub forward: Vec<String>,
}

impl Notebook {
    pub fn save(&mut self) -> io::Result<()> {
        if self.editor.changed.is_some() {
            self.vault.save(&self.prefs.note, &self.editor.body())?;
            self.editor.changed = None;
        }
        Ok(())
    }

    pub fn open(&mut self, root: PathBuf, preferred: &str) -> io::Result<()> {
        self.save()?;
        let root = root.canonicalize()?;
        let mut vault = Vault::open(&root)?;
        let notes = vault.list().notes;
        let name = notes
            .iter()
            .copied()
            .find(|p| p.as_str() == preferred)
            .or_else(|| notes.first().copied())
            .cloned()
            .unwrap_or_default();
        self.editor.load(if name.is_empty() {
            ""
        } else {
            vault.read(&name)?
        });
        self.vault = vault;
        self.prefs.root = root;
        self.prefs.note = name;
        self.back.clear();
        self.forward.clear();
        Ok(())
    }

    pub fn select(&mut self, path: &str, line: usize) -> io::Result<()> {
        self.save()?;
        if path != self.prefs.note {
            self.editor.load(self.vault.read(path)?);
            if !self.prefs.note.is_empty() {
                self.back.push(self.prefs.note.clone());
            }
            self.forward.clear();
            self.prefs.note = path.into();
        }
        if line > 0 {
            self.editor.jump(line - 1);
        }
        Ok(())
    }

    pub fn navigate(&mut self, forward: bool) -> io::Result<()> {
        self.save()?;
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        if let Some(path) = from.last() {
            self.editor.load(self.vault.read(path)?);
            to.push(std::mem::replace(&mut self.prefs.note, path.clone()));
            from.pop();
        }
        Ok(())
    }

    pub fn create(&mut self, path: &str, folder: bool, copy: bool) -> io::Result<()> {
        // Saving a copy must work even when the original has a revision conflict.
        if !copy {
            self.save()?;
        }
        let body = if copy {
            self.editor.body()
        } else {
            String::new()
        };
        self.vault.create(path, folder, &body)?;
        if !folder {
            self.editor.changed = None;
            self.select(path, 0)?;
        }
        Ok(())
    }

    pub fn manage(&mut self, destination: Option<&str>) -> io::Result<()> {
        self.save()?;
        let src = self.vault.location(&self.prefs.note, true)?;
        if let Some(name) = destination {
            fs::rename(src, self.vault.location(name, false)?)?;
        } else {
            trash::delete(src).map_err(io::Error::other)?;
        }
        self.open(self.prefs.root.clone(), destination.unwrap_or(""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::text_editor::{Action, Edit};

    #[test]
    fn conflict_blocks_navigation_and_copy_preserves_both_versions() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = starter(dir.path())?;
        let mut book = Notebook::default();
        book.open(root.clone(), "Welcome.md")?;
        book.editor.perform(Action::Edit(Edit::Insert('!')));
        fs::write(root.join("Welcome.md"), "outside")?;
        assert!(book.select("Reading list.md", 0).is_err());
        assert_eq!(book.prefs.note, "Welcome.md");
        book.create("Recovery.md", false, true)?;
        assert!(fs::read_to_string(root.join("Recovery.md"))?.starts_with('!'));
        assert_eq!(fs::read_to_string(root.join("Welcome.md"))?, "outside");
        Ok(())
    }
}
