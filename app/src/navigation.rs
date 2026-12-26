use crate::terminal::{self, Input};
use crate::{App, Message, Panel};
use iced::keyboard::{key::Named, Event, Key, Modifiers};
use iced::widget::operation;
use iced::Task;
use std::{collections::BTreeMap, io};

pub type Entry = (String, bool);
pub type ResultRow = (String, usize, String);

impl App {
    pub fn rows(&self) -> Vec<Entry> {
        let listing = self.book.vault.list();
        let mut children: BTreeMap<&str, Vec<(&str, bool)>> = BTreeMap::new();
        for (paths, folder) in [(listing.folders, true), (listing.notes, false)] {
            for path in paths {
                let parent = path.rsplit_once('/').map_or("", |(p, _)| p);
                children.entry(parent).or_default().push((path, folder));
            }
        }
        let mut stack = children.remove("").unwrap_or_default();
        stack.reverse();
        let mut rows = Vec::new();
        while let Some((path, folder)) = stack.pop() {
            rows.push((path.to_owned(), folder));
            if folder && !self.collapsed.contains(path) {
                stack.extend(children.remove(path).unwrap_or_default().into_iter().rev());
            }
        }
        rows
    }

    pub fn results(&self) -> Vec<ResultRow> {
        let vault = &self.book.vault;
        if self.panel == Some(Panel::Links) {
            let needle = self.query.to_lowercase();
            vault
                .backlinks(&self.book.prefs.note)
                .into_iter()
                .filter(|p| p.to_lowercase().contains(&needle))
                .map(|p| (p.into(), 0, String::new()))
                .collect()
        } else {
            vault
                .search(&self.query, self.panel == Some(Panel::Search))
                .into_iter()
                .map(|h| (h.path.into(), h.line, h.excerpt))
                .collect()
        }
    }

    pub fn prompt(&mut self, panel: Panel) -> Task<Message> {
        self.panel = Some(panel);
        self.result = 0;
        self.error = None;
        self.query = match panel {
            Panel::Rename => self.book.prefs.note.clone(),
            Panel::Find => self.find.clone(),
            Panel::New | Panel::Folder => self
                .tree
                .and_then(|i| self.rows().get(i).cloned())
                .and_then(|(p, dir)| {
                    if dir {
                        Some(format!("{p}/"))
                    } else {
                        p.rsplit_once('/').map(|(d, _)| format!("{d}/"))
                    }
                })
                .unwrap_or_default(),
            _ => String::new(),
        };
        operation::focus("query")
    }

    pub fn submit(&mut self) -> io::Result<Task<Message>> {
        use Panel::*;
        let Some(panel) = self.panel else {
            return Ok(Task::none());
        };
        let mut name = self.query.trim().to_owned();
        match panel {
            Files | Search | Links => {
                if let Some((path, line, _)) = self.results().get(self.result) {
                    return self.handle(Message::Select(path.clone(), *line));
                }
                return Ok(Task::none());
            }
            Trash => {
                self.flush_vim(true)?;
                self.book.manage(None)?;
            }
            New | Folder | Rename | Copy => {
                if name.is_empty() || name.ends_with('/') {
                    return Err(io::Error::other("Enter a name"));
                }
                if panel != Folder && !name.to_ascii_lowercase().ends_with(".md") {
                    name.push_str(".md");
                }
                if panel == Copy && self.terminal.is_some() {
                    let body = self.terminal.as_mut().unwrap().session.copy()?;
                    self.book.vault.create(&name, false, &body)?;
                    self.error = Some(format!(
                        "Saved {name}. Use :e! to discard the conflicted buffer."
                    ));
                    return Ok(self.focus());
                }
                self.flush_vim(panel == Rename)?;
                if panel == Rename {
                    if name != self.book.prefs.note {
                        self.book.manage(Some(&name))?;
                    }
                } else {
                    self.book.create(&name, panel == Folder, panel == Copy)?;
                }
            }
            Find => {
                self.find = name;
                self.focus_panel_off();
                return self.command("next");
            }
            Menu | Help => return Ok(self.focus()),
        }
        Ok(self.selected())
    }

    fn focus_panel_off(&mut self) {
        self.panel = None;
        self.error = None;
        self.tree = None;
    }

    pub fn command(&mut self, action: &str) -> io::Result<Task<Message>> {
        use Panel::*;
        if self.panel == Some(Menu) {
            self.focus_panel_off();
        }
        match action {
            "open" => {
                return Ok(Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Open vault")
                            .pick_folder()
                            .await
                            .map(|f| f.path().to_owned())
                    },
                    Message::Open,
                ))
            }
            "refresh" => {
                self.flush_vim(true)?;
                self.book
                    .open(self.book.prefs.root.clone(), &self.book.prefs.note.clone())?;
                return Ok(self.selected());
            }
            "close" => return self.handle(Message::Close),
            "save" => {
                self.flush_vim(false)?;
                self.book.save()?;
                self.error = None;
            }
            "files" => return Ok(self.prompt(Files)),
            "search" => {
                self.flush_vim(false)?;
                self.book.save()?;
                return Ok(self.prompt(Search));
            }
            "new" => return Ok(self.prompt(New)),
            "folder" => return Ok(self.prompt(Folder)),
            "copy" => return Ok(self.prompt(Copy)),
            "links" => return Ok(self.prompt(Links)),
            "find" | "next" | "previous" if self.terminal.is_some() => {
                self.reading = None;
                let key = match action {
                    "find" => "/",
                    "next" => "n",
                    _ => "N",
                };
                return self.terminal_input(Input::Keys(key.into()));
            }
            "find" => return Ok(self.prompt(Find)),
            "help" => return Ok(self.prompt(Help)),
            "undo" | "redo" => {
                self.reading = None;
                if self.terminal.is_some() {
                    let key = if action == "undo" { "u" } else { "\x12" };
                    return self.terminal_input(Input::Keys(key.into()));
                }
                self.book.editor.undo(action == "redo");
            }
            "follow" => {
                if let Some(target) = self.book.editor.target() {
                    return self.handle(Message::Follow(target));
                }
            }
            "next" | "previous" => {
                self.reading = None;
                if !self.book.editor.find(&self.find, action == "previous") {
                    self.error = Some("No match in this note".into());
                }
            }
            "back" | "forward" => {
                self.flush_vim(false)?;
                self.book.navigate(action == "forward")?;
                return Ok(self.selected());
            }
            "read" => {
                if self.reading.take().is_none() {
                    self.flush_vim(false)?;
                    self.reading = Some(crate::reader::Reader::new(&self.book));
                }
            }
            "vim" => {
                if self.book.prefs.vim {
                    self.flush_vim(true)?;
                    self.book.prefs.vim = false;
                } else {
                    self.book.prefs.vim = true;
                    if let Err(err) = self.attach_vim(0) {
                        self.book.prefs.vim = false;
                        return Err(err);
                    }
                }
                self.book.prefs.store(&self.base)?;
                self.reading = None;
            }
            "sidebar" => self.hidden = !self.hidden,
            "tree" => {
                self.hidden = false;
                self.tree = Some(
                    self.rows()
                        .iter()
                        .position(|(p, _)| p == &self.book.prefs.note)
                        .unwrap_or(0),
                );
                return Ok(operation::focus("tree"));
            }
            "editor" => self.reading = None,
            "reveal" => {
                #[cfg(target_os = "macos")]
                std::process::Command::new("open")
                    .arg("-R")
                    .arg(self.book.vault.location(&self.book.prefs.note, true)?)
                    .spawn()?;
            }
            _ => return Ok(Task::none()),
        }
        Ok(self.focus())
    }

    pub fn keyboard(&mut self, event: Event) -> io::Result<Task<Message>> {
        if let Event::ModifiersChanged(modifiers) = &event {
            self.modifiers = *modifiers;
        }
        let Event::KeyPressed {
            key,
            modified_key,
            modifiers,
            text,
            ..
        } = event
        else {
            return Ok(Task::none());
        };
        if self.terminal.is_some()
            && self.panel.is_none()
            && self.tree.is_none()
            && self.reading.is_none()
        {
            if modifiers.logo()
                || (cfg!(not(target_os = "macos")) && modifiers.control() && modifiers.shift())
            {
                if key.as_ref() == Key::Character("v") {
                    return Ok(iced::clipboard::read().map(|s| Message::Terminal(Input::Paste(s))));
                }
                if let Some(action) = shortcut(&key, modifiers) {
                    return self.command(action);
                }
                return Ok(Task::none());
            }
            if let Some(bytes) = terminal::encode(&modified_key, modifiers, text.as_deref()) {
                return self.terminal_input(Input::Keys(bytes));
            }
            return Ok(Task::none());
        }
        let key_name = match modified_key.as_ref() {
            Key::Character(c) => c,
            Key::Named(Named::Space) => " ",
            Key::Named(Named::Enter) => "enter",
            Key::Named(Named::Escape) => "esc",
            Key::Named(Named::ArrowUp) => "up",
            Key::Named(Named::ArrowDown) => "down",
            Key::Named(Named::ArrowLeft) => "left",
            Key::Named(Named::ArrowRight) => "right",
            _ => return Ok(Task::none()),
        };
        if let Some(panel) = self.panel {
            let delta = match key_name {
                "esc" => return self.handle(Message::Cancel),
                "enter" if !matches!(panel, Panel::Menu | Panel::Help) => return self.submit(),
                "down" => 1,
                "up" => -1,
                "j" if modifiers.control() => 1,
                "k" if modifiers.control() => -1,
                _ => 0,
            };
            if delta != 0 && matches!(panel, Panel::Search | Panel::Files | Panel::Links) {
                return self.handle(Message::MoveResult(delta));
            }
            return Ok(Task::none());
        }
        if let Some(action) = shortcut(&key, modifiers) {
            return self.command(action);
        }
        if self.tree.is_some() {
            return self.tree_key(key_name);
        }
        Ok(Task::none())
    }

    fn tree_key(&mut self, key: &str) -> io::Result<Task<Message>> {
        if self.book.prefs.vim {
            if let Some(mut prefix) = self.tree_prefix.take() {
                prefix.push_str(key);
                for &(keys, action) in kuarsa_modal::LEADER {
                    if keys == prefix {
                        return self.command(action);
                    }
                    if keys.starts_with(prefix.as_str()) {
                        self.tree_prefix = Some(prefix);
                        break;
                    }
                }
                return Ok(Task::none());
            }
            if key == " " {
                self.tree_prefix = Some(String::new());
                return Ok(Task::none());
            }
        }
        let rows = self.rows();
        let last = rows.len().saturating_sub(1);
        let i = self.tree.unwrap_or(0).min(last);
        let first_g = self.first_g;
        self.first_g = key == "g" && !first_g;
        if key == "esc" {
            return self.command("editor");
        }
        if key == "a" {
            return self.command("new");
        }
        let Some((path, dir)) = rows.get(i) else {
            return Ok(Task::none());
        };
        let folded = self.collapsed.contains(path);
        let next = match key {
            "j" | "down" => (i + 1).min(last),
            "k" | "up" => i.saturating_sub(1),
            "G" => last,
            "g" if first_g => 0,
            "h" | "left" if !*dir || folded => path
                .rsplit_once('/')
                .and_then(|(p, _)| rows.iter().position(|(a, _)| a == p))
                .unwrap_or(i),
            "right" | "l" if *dir && !folded => (i + 1).min(last),
            "h" | "left" | "l" | "right" | "enter" if *dir => {
                return self.handle(Message::Toggle(path.clone()));
            }
            "l" | "right" | "enter" => return self.handle(Message::Select(path.clone(), 0)),
            _ => i,
        };
        self.tree = Some(next);
        Ok(operation::scroll_to(
            "tree",
            operation::AbsoluteOffset {
                x: Some(0.0),
                y: Some((next.saturating_sub(4) * 34) as f32),
            },
        ))
    }
}

pub fn shortcut(key: &Key, modifiers: Modifiers) -> Option<&'static str> {
    let Key::Character(c) = key.as_ref() else {
        return None;
    };
    if !modifiers.command() {
        return None;
    }
    Some(match (c, modifiers.shift()) {
        ("n", true) => "folder",
        ("n", _) => "new",
        ("o", _) => "open",
        ("p", _) => "files",
        ("f", true) => "search",
        ("f", _) => "find",
        ("g", _) => "next",
        ("e", _) => "read",
        ("b", true) => "links",
        ("[", _) => "back",
        ("]", _) => "forward",
        ("1", _) => "tree",
        ("2", _) => "editor",
        ("s", true) => "copy",
        ("s", _) => "save",
        ("r", _) => "refresh",
        (",", _) => "vim",
        ("/", _) => "help",
        ("\\", _) => "sidebar",
        ("z", true) => "redo",
        ("z", _) => "undo",
        ("q", _) => "close",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starter;

    #[test]
    fn collapsed_tree_and_history_preserve_the_requested_note() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App {
            base: dir.path().to_owned(),
            ..App::default()
        };
        app.book.open(starter(dir.path())?, "Welcome.md")?;
        let _ = app.handle(Message::Toggle("Journal".into()))?;
        assert!(!app.rows().iter().any(|(p, _)| p.starts_with("Journal/")));
        let _ = app.handle(Message::Follow("Tide pools|the coast".into()))?;
        assert_eq!(app.book.prefs.note, "Journal/Tide pools.md");
        assert!(!app.collapsed.contains("Journal"));
        let _ = app.command("back")?;
        assert_eq!(app.book.prefs.note, "Welcome.md");
        let _ = app.command("forward")?;
        assert_eq!(app.book.prefs.note, "Journal/Tide pools.md");
        Ok(())
    }

    #[test]
    fn search_opens_the_matching_line_and_preserves_vim_mode() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App {
            base: dir.path().to_owned(),
            ..App::default()
        };
        app.book.open(starter(dir.path())?, "Welcome.md")?;
        let _ = app.command("vim")?;
        let _ = app.command("search")?;
        let _ = app.handle(Message::Query("ochre".into()))?;
        let _ = app.submit()?;
        assert_eq!(app.book.prefs.note, "Journal/Tide pools.md");
        assert_eq!(app.book.editor.content.cursor().position.line, 2);
        assert!(app.book.prefs.vim);
        assert!(app.terminal.is_some());
        let _ = app.command("tree")?;
        for key in [" ", "w", "l"] {
            let _ = app.tree_key(key)?;
        }
        assert!(app.tree.is_none());
        Ok(())
    }
}
