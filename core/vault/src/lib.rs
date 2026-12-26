//! Plain UTF-8 Markdown on disk. All public paths are vault-relative.
mod search;

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Error, ErrorKind, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub use search::Hit;

#[derive(Default)]
pub struct Vault {
    root: PathBuf,
    targets: BTreeMap<String, BTreeSet<String>>,
    folders: BTreeSet<String>,
    notes: BTreeMap<String, Document>,
    skipped: usize,
}

struct Document {
    text: String,
    folded: String,
    name: String,
    links: Vec<String>,
}

impl Document {
    fn new(path: &str, text: String) -> Self {
        let links = text
            .split("[[")
            .skip(1)
            .filter_map(|s| s.split_once("]]"))
            .map(|(target, _)| link_name(target))
            .filter(|name| !name.is_empty() && !name.contains('\n'))
            .collect();
        Self {
            folded: text.to_lowercase(),
            text,
            name: path.to_lowercase(),
            links,
        }
    }
}

fn link_name(target: &str) -> String {
    let name = target
        .split(['|', '#'])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    name.strip_suffix(".md").unwrap_or(&name).to_string()
}

#[derive(Serialize)]
pub struct Listing<'a> {
    pub folders: Vec<&'a String>,
    pub notes: Vec<&'a String>,
    pub skipped: usize,
}

fn invalid() -> Error {
    Error::new(
        ErrorKind::InvalidInput,
        "Use a relative path without hidden or empty components.",
    )
}

fn markdown(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".md")
}

impl Vault {
    fn index(&mut self, name: &str, body: String) {
        let full = link_name(name);
        let file = full.rsplit('/').next().unwrap_or_default().to_owned();
        for key in [full, file] {
            self.targets.entry(key).or_default().insert(name.into());
        }
        self.notes.insert(name.into(), Document::new(name, body));
    }

    pub fn open(root: &Path) -> io::Result<Self> {
        let mut vault = Self {
            root: root.canonicalize()?,
            ..Self::default()
        };
        vault.scan(&vault.root.clone())?;
        Ok(vault)
    }

    fn scan(&mut self, dir: &Path) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            let relative = path.strip_prefix(&self.root).unwrap();
            let Some(name) = relative.to_str() else {
                self.skipped += 1;
                continue;
            };
            #[cfg(windows)]
            let normalized = name.replace('\\', "/");
            #[cfg(windows)]
            let name = normalized.as_str();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                self.folders.insert(name.to_string());
                if self.scan(&path).is_err() {
                    self.skipped += 1;
                }
            } else if kind.is_file() && markdown(name) {
                match fs::read_to_string(&path) {
                    Ok(body) => self.index(name, body),
                    Err(_) => self.skipped += 1,
                }
            }
        }
        Ok(())
    }

    pub fn list(&self) -> Listing<'_> {
        Listing {
            folders: self.folders.iter().collect(),
            notes: self.notes.keys().collect(),
            skipped: self.skipped,
        }
    }

    fn checked(&self, name: &str) -> io::Result<PathBuf> {
        if self.root.as_os_str().is_empty() || name.contains('\\') {
            return Err(invalid());
        }
        let mut path = self.root.clone();
        for part in name.split('/') {
            if part.is_empty() || part.starts_with('.') || part.contains(':') {
                return Err(invalid());
            }
            path.push(part);
            match path.symlink_metadata() {
                Ok(meta) if meta.is_symlink() => return Err(invalid()),
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(path)
    }

    // File management in the desktop app requires path and on-disk revision checks.
    pub fn location(&self, name: &str, existing: bool) -> io::Result<PathBuf> {
        let path = self.checked(name)?;
        if !markdown(name) {
            return Err(invalid());
        }
        if existing {
            let doc = self.notes.get(name).ok_or_else(invalid)?;
            if !path.is_file() || fs::read_to_string(&path)? != doc.text {
                return Err(Error::other("Changed on disk. Refresh the vault first."));
            }
        } else if path.try_exists()? {
            return Err(Error::new(ErrorKind::AlreadyExists, "Name already in use"));
        }
        Ok(path)
    }

    pub fn create(&mut self, name: &str, folder: bool, body: &str) -> io::Result<()> {
        let path = self.checked(name)?;
        if folder {
            fs::create_dir(path)?;
            self.folders.insert(name.into());
        } else {
            if !markdown(name) {
                return Err(invalid());
            }
            let mut temp = NamedTempFile::new_in(path.parent().ok_or_else(invalid)?)?;
            temp.write_all(body.as_bytes())?;
            temp.persist_noclobber(path).map_err(|e| e.error)?;
            self.index(name, body.into());
        }
        Ok(())
    }

    pub fn read(&mut self, name: &str) -> io::Result<&str> {
        if !self.notes.contains_key(name) {
            return Err(Error::new(ErrorKind::NotFound, "Unknown note"));
        }
        let body = fs::read_to_string(self.checked(name)?)?;
        let doc = self.notes.get_mut(name).unwrap();
        if doc.text != body {
            *doc = Document::new(name, body);
        }
        Ok(&doc.text)
    }

    pub fn save(&mut self, name: &str, body: &str) -> io::Result<()> {
        let path = self.checked(name)?;
        let doc = self.notes.get_mut(name).ok_or_else(invalid)?;
        let mut temp = NamedTempFile::new_in(path.parent().ok_or_else(invalid)?)?;
        temp.as_file()
            .set_permissions(path.metadata()?.permissions())?;
        temp.write_all(body.as_bytes())?;
        temp.as_file().sync_all()?;
        if fs::read_to_string(&path)? != doc.text {
            return Err(Error::other(
                "Changed on disk. Save a copy to keep your edits.",
            ));
        }
        temp.persist(path).map_err(|e| e.error)?;
        *doc = Document::new(name, body.into());
        Ok(())
    }

    pub fn resolve(&self, from: &str, target: &str) -> Option<&str> {
        let name = link_name(target);
        let beside = from
            .rsplit_once('/')
            .map(|(dir, _)| format!("{}/{name}", dir.to_lowercase()));
        self.targets
            .get(&name)?
            .iter()
            .min_by_key(|path| {
                let key = link_name(path);
                if beside.as_ref() == Some(&key) {
                    0
                } else if key == name {
                    1
                } else {
                    2
                }
            })
            .map(String::as_str)
    }

    pub fn backlinks(&self, path: &str) -> Vec<&str> {
        let file = link_name(path.rsplit('/').next().unwrap_or(path));
        let full = link_name(path);
        self.notes
            .iter()
            .filter_map(|(name, doc)| {
                (name != path
                    && doc.links.iter().any(|target| {
                        (target == &file || target == &full)
                            && self.resolve(name, target) == Some(path)
                    }))
                .then_some(name.as_str())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_conflicts() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let mut v = Vault::open(root.path())?;
        v.create("Ideas", true, "")?;
        v.create("Ideas/α.md", false, "one")?;
        assert!(v.create("Ideas/α.md", false, "oops").is_err());
        assert!(v.location("Ideas/α.md", false).is_err());
        assert!(v.location("Ideas/α.md", true).is_ok());
        v.save("Ideas/α.md", "two")?;
        assert_eq!(Vault::open(root.path())?.read("Ideas/α.md")?, "two");
        fs::write(root.path().join("Ideas/α.md"), "outside")?;
        assert!(v.save("Ideas/α.md", "three").is_err());
        assert!(v.location("Ideas/α.md", true).is_err());
        assert_eq!(v.read("Ideas/α.md")?, "outside");
        Ok(())
    }

    #[test]
    fn boundaries_and_links() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let mut v = Vault::open(root.path())?;
        for bad in ["/etc/x.md", "../x.md", ".git/x.md", "a.txt", "a/../b.md"] {
            assert!(v.create(bad, false, "").is_err());
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.path(), root.path().join("loop"))?;
            assert!(v.create("loop/a.md", false, "").is_err());
        }
        v.create("Birds", true, "")?;
        v.create("Birds/Owl.md", false, "")?;
        v.create("Owl.md", false, "")?;
        v.create("Birds/Index.md", false, "[[owl#Night|read]]")?;
        assert_eq!(v.backlinks("Birds/Owl.md"), ["Birds/Index.md"]);
        assert!(v.backlinks("Owl.md").is_empty());
        Ok(())
    }
}
