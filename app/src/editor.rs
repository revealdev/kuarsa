//! Translation between Iced's UTF-8 columns and the modal engine's UTF-16 ranges.
use iced::widget::text_editor::{Action, Content, Cursor, Motion, Position};
use kuarsa_modal::Vim;
use std::time::Instant;

struct Snapshot {
    text: String,
    cursor: Cursor,
}

#[derive(Default)]
pub struct Editor {
    pub content: Content,
    pub changed: Option<Instant>,
    pub mode: String,
    pub pending: String,
    pub words: usize,
    vim: Vim,
    synced: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    crlf: bool,
}

fn byte_at(s: &str, units: usize) -> usize {
    let mut offset = 0;
    for (i, ch) in s.char_indices() {
        if offset >= units {
            return i;
        }
        offset += ch.len_utf16();
    }
    s.len()
}

fn position(s: &str, index: usize) -> Position {
    let prefix = &s[..index];
    Position {
        line: prefix.matches('\n').count(),
        column: prefix.rsplit('\n').next().unwrap().len(),
    }
}

fn offset(s: &str, pos: Position) -> usize {
    let start: usize = s.split_inclusive('\n').take(pos.line).map(str::len).sum();
    (start + pos.column).min(s.len())
}

impl Editor {
    pub fn load(&mut self, text: &str) {
        self.crlf = text.contains("\r\n");
        self.content = Content::with_text(&text.replace("\r\n", "\n"));
        self.words = text.split_whitespace().count();
        self.changed = None;
        self.undo.clear();
        self.redo.clear();
        self.reset();
    }

    pub fn reset(&mut self) {
        self.vim.reset();
        self.mode = "NORMAL".into();
        self.pending.clear();
        self.synced = false;
    }

    pub fn body(&self) -> String {
        let text = self.content.text();
        if self.crlf {
            text.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            text
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.content.text(),
            cursor: self.content.cursor(),
        }
    }

    fn checkpoint(&mut self) {
        let state = self.snapshot();
        // Bound retained text for large documents.
        let mut bytes = state.text.len();
        let keep = self
            .undo
            .iter()
            .rev()
            .take(99)
            .take_while(|s| {
                bytes += s.text.len();
                bytes <= 8 * 1024 * 1024
            })
            .count();
        self.undo.drain(..self.undo.len() - keep);
        self.undo.push(state);
        self.redo.clear();
    }

    fn mark_changed(&mut self) {
        self.synced = false;
        self.words = self.content.text().split_whitespace().count();
        self.changed = Some(Instant::now());
    }

    pub fn undo(&mut self, redo: bool) {
        let previous = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(state) = previous {
            let now = self.snapshot();
            if redo {
                self.undo.push(now);
            } else {
                self.redo.push(now);
            }
            self.content = Content::with_text(&state.text);
            self.content.move_to(state.cursor);
            self.reset();
            self.mark_changed();
        }
    }

    pub fn perform(&mut self, action: Action) {
        let edit = action.is_edit();
        if edit {
            self.checkpoint();
        } else if matches!(action, Action::Click(_)) && self.mode != "INSERT" {
            self.reset();
        }
        self.content.perform(action);
        if edit {
            self.mark_changed();
        }
    }

    fn select(&mut self, position: Position, selection: Option<Position>) {
        // Iced 0.14 move_to leaves the old anchor intact when given None.
        if selection.is_none() && self.content.cursor().selection.is_some() {
            self.content.perform(Action::Move(Motion::Left));
        }
        self.content.move_to(Cursor {
            position,
            selection,
        });
    }

    pub fn jump(&mut self, line: usize) {
        let line = line.min(self.content.line_count().saturating_sub(1));
        self.select(Position { line, column: 0 }, None);
    }

    pub fn key(&mut self, key: &str) -> String {
        let mut s = self.content.text();
        let index = offset(&s, self.content.cursor().position);
        let effect = self.vim.key(
            (!self.synced).then_some(s.as_str()),
            s[..index].encode_utf16().count(),
            key,
        );
        self.synced = true;
        self.mode = effect.mode;
        self.pending = effect.pending;
        let mut anchor = None;
        let mut cursor = effect.cursor;
        if let Some(value) = effect.insert {
            self.checkpoint();
            let start = byte_at(&s, effect.start);
            let end = byte_at(&s, effect.start + effect.length);
            s.replace_range(start..end, &value);
            self.content = Content::with_text(&s);
            self.mark_changed();
        } else if effect.length > 0 {
            cursor = effect.start + effect.length;
            anchor = Some(position(&s, byte_at(&s, effect.start)));
        }
        self.select(position(&s, byte_at(&s, cursor)), anchor);
        effect.action
    }

    pub fn find(&mut self, query: &str, backwards: bool) -> bool {
        if query.is_empty() {
            return false;
        }
        let s = self.content.text();
        let cursor = self.content.cursor();
        let index = offset(&s, cursor.position);
        let boundary = cursor.selection.map_or(index, |a| offset(&s, a));
        let mut matches = s.match_indices(query).map(|(i, _)| i);
        let found = if backwards {
            matches
                .filter(|&i| i < boundary.min(index))
                .last()
                .or_else(|| s.rfind(query))
        } else {
            matches
                .find(|&i| i >= boundary.max(index))
                .or_else(|| s.find(query))
        };
        if let Some(i) = found {
            self.select(position(&s, i + query.len()), Some(position(&s, i)));
        }
        found.is_some()
    }

    pub fn target(&self) -> Option<String> {
        let s = self.content.text();
        let i = offset(&s, self.content.cursor().position);
        let target = links(&s)
            .find(|(start, end, _)| (*start..*end).contains(&i))
            .map(|(_, _, link)| link.to_owned());
        target
    }
}

pub fn links(mut s: &str) -> impl Iterator<Item = (usize, usize, &str)> {
    let mut base = 0;
    std::iter::from_fn(move || loop {
        let start = s.find("[[")?;
        let rest = &s[start + 2..];
        let end = rest.find("]]")?;
        let raw = &rest[..end];
        let origin = base + start;
        base = origin + end + 4;
        s = &rest[end + 2..];
        if !raw.is_empty() && !raw.contains('\n') {
            return Some((origin, base, raw));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modal_edit_and_history_use_the_correct_unicode_boundaries() {
        let mut editor = Editor::default();
        editor.load("🐚 blue\r\n海岸");
        editor.key("x");
        assert_eq!(editor.body(), " blue\r\n海岸");
        editor.undo(false);
        assert_eq!(editor.body(), "🐚 blue\r\n海岸");
        editor.undo(true);
        editor.key("G");
        editor.key("x");
        assert_eq!(editor.body(), " blue\r\n岸");
    }

    #[test]
    fn find_wraps_and_link_aliases_survive() {
        let mut editor = Editor::default();
        editor.load("é\n[[Tide pools|shore]]\nshore");
        assert!(editor.find("shore", false));
        assert_eq!(editor.target().as_deref(), Some("Tide pools|shore"));
        assert!(editor.find("shore", false));
        assert_eq!(editor.content.cursor().position.line, 2);
        assert!(editor.find("shore", false));
        assert_eq!(editor.content.cursor().position.line, 1);
    }
}
