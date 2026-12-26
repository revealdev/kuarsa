//! Stateful Vim commands. No window system, clipboard or disk access.
mod buffer;

use buffer::Buffer;
use serde::Serialize;

#[derive(Serialize, Default, Debug)]
pub struct Effect {
    pub action: String,
    pub mode: String,
    pub pending: String,
    pub start: usize,
    pub length: usize,
    pub cursor: usize,
    pub insert: Option<String>,
}

pub struct Vim {
    buf: Buffer,
    pending: String,
    count: usize,
    column: Option<usize>,
    insert: bool,
    visual: Option<(usize, usize, bool)>,
    register: String,
    linewise: bool,
}

impl Default for Vim {
    fn default() -> Self {
        Self {
            buf: Buffer::new(""),
            pending: String::new(),
            count: 0,
            column: None,
            insert: false,
            visual: None,
            register: String::new(),
            linewise: false,
        }
    }
}

impl Vim {
    pub fn reset(&mut self) {
        self.pending.clear();
        self.count = 0;
        self.insert = false;
        self.visual = None;
        self.column = None;
    }

    pub fn key(&mut self, snapshot: Option<&str>, offset: usize, key: &str) -> Effect {
        if let Some(text) = snapshot {
            self.buf = Buffer::new(text);
            self.visual = None;
            self.column = None;
        }
        let b = &self.buf;
        let raw = b.index(offset);
        let mut i = self
            .visual
            .map_or_else(|| b.normal(raw), |(_, head, _)| head);
        let mut effect = Effect::default();
        let mut prefix = std::mem::take(&mut self.pending);
        let mut count = std::mem::take(&mut self.count);
        let mut range = None;
        let mut op = "";
        let mut line = false;
        if key == "esc" {
            if self.insert {
                i = raw.saturating_sub(1).max(b.start(raw));
            }
            self.insert = false;
            self.visual = None;
            self.column = None;
        } else if prefix.starts_with(' ') {
            prefix.push_str(key);
            effect.action = match prefix.as_str() {
                " f" | " s" | " w" | " b" | " t" => {
                    self.pending = prefix.clone();
                    ""
                }
                " ff" => "files",
                " /" | " ss" | " sg" => "search",
                " ft" | " fe" | " e" | " wh" => "tree",
                " fs" => "save",
                " bl" => "links",
                " fn" => "new",
                " bb" => "files",
                " wl" => "editor",
                " tt" => "sidebar",
                " ?" => "help",
                "  " => "files",
                _ => "",
            }
            .into();
        } else if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() && (count > 0 || key != "0")
        {
            self.count = (count * 10 + (key.as_bytes()[0] - b'0') as usize).min(9999);
            self.pending = prefix;
        } else {
            let mut command = key;
            if prefix.ends_with('g') {
                prefix.pop();
                command = if key == "g" {
                    "gg"
                } else if key == "f" {
                    "gf"
                } else {
                    ""
                };
            }
            let mut n = count.max(1);
            if command == "ctrl-d" || command == "ctrl-u" {
                command = if command == "ctrl-d" { "j" } else { "k" };
                count = if count == 0 { 16 } else { count };
                n = count;
            }
            if matches!(prefix.as_str(), "ci" | "di" | "yi" | "ca" | "da" | "ya") {
                if command == "w" {
                    op = &prefix[..1];
                    range = Some(b.word(i, prefix.ends_with('a')));
                }
            } else if !prefix.is_empty() && matches!(command, "i" | "a") {
                self.pending = prefix + command;
            } else if command == "g" || command == " " {
                self.pending = prefix + command;
                self.count = count;
            } else if !prefix.is_empty() && prefix == command {
                op = command;
                line = true;
                let end = b.motion(i, "j", n - 1, &mut None).unwrap();
                range = Some((b.start(i), b.after(if n == 1 { i } else { end })));
            } else if prefix == "c" && command == "w" && n == 1 {
                op = "c";
                range = Some((i, b.word(i, false).1));
            } else if let Some(dest) = b.motion(i, command, count, &mut self.column) {
                if prefix.is_empty() {
                    i = b.normal(dest);
                } else {
                    op = prefix.as_str();
                    line = matches!(command, "j" | "k" | "G" | "gg");
                    let (a, z) = (i.min(dest), i.max(dest));
                    range = Some(if line {
                        (b.start(a), b.after(z))
                    } else if matches!(command, "e" | "$") {
                        (a, (z + 1).min(b.len()))
                    } else {
                        (a, z)
                    });
                }
            } else if prefix.is_empty() {
                self.column = None;
                match command {
                    "d" | "c" | "y" | "x" if self.visual.is_some() => {
                        let (anchor, _, lines) = self.visual.take().unwrap();
                        let (a, z) = (anchor.min(i), anchor.max(i));
                        line = lines;
                        op = if command == "x" { "d" } else { command };
                        range = Some(if line {
                            (b.start(a), b.after(z))
                        } else {
                            (a, (z + 1).min(b.len()))
                        });
                    }
                    "v" | "V" => {
                        let lines = command == "V";
                        self.visual = match self.visual {
                            Some((_, _, prev)) if prev == lines => None,
                            Some((a, _, _)) => Some((a, i, lines)),
                            None => Some((i, i, lines)),
                        };
                    }
                    "d" | "c" | "y" => {
                        self.pending = command.into();
                        self.count = count;
                    }
                    "D" | "C" | "x" => {
                        op = if command == "C" { "c" } else { "d" };
                        let end = if command == "x" {
                            (i + n).min(b.end(i))
                        } else {
                            b.end(i)
                        };
                        range = Some((i, end));
                    }
                    "i" | "a" | "I" | "A" | "o" | "O" => {
                        self.insert = true;
                        self.visual = None;
                        i = match command {
                            "a" => (i + 1).min(b.end(i)),
                            "I" => b.motion(i, "^", 1, &mut None).unwrap(),
                            "A" | "o" => b.end(i),
                            "O" => b.start(i),
                            _ => i,
                        };
                        if matches!(command, "o" | "O") {
                            range = Some((i, i));
                            effect.insert = Some("\n".into());
                        }
                    }
                    "p" | "P" if !self.register.is_empty() => {
                        self.visual = None;
                        let after = command == "p";
                        let mut value = self.register.clone();
                        i = match (self.linewise, after) {
                            (true, true) => b.after(i),
                            (true, false) => b.start(i),
                            (false, true) => (i + 1).min(b.end(i)),
                            _ => i,
                        };
                        if self.linewise
                            && after
                            && i == b.len()
                            && b.after(b.index(offset)) == b.end(b.index(offset))
                        {
                            value = format!("\n{}", value.strip_suffix('\n').unwrap_or(&value));
                        }
                        range = Some((i, i));
                        effect.insert = Some(value);
                    }
                    "u" => effect.action = "undo".into(),
                    "ctrl-r" => effect.action = "redo".into(),
                    "ctrl-h" => effect.action = "tree".into(),
                    ":" => effect.action = "ex".into(),
                    "/" => effect.action = "find".into(),
                    "n" => effect.action = "next".into(),
                    "N" => effect.action = "previous".into(),
                    "gf" | "enter" => effect.action = "follow".into(),
                    "ctrl-o" => effect.action = "back".into(),
                    "ctrl-i" => effect.action = "forward".into(),
                    _ => {}
                }
            }
        }

        if let Some((mut a, mut z)) = range {
            if !op.is_empty() {
                self.register = b.slice(a, z).into();
                self.linewise = line;
                if line && !self.register.ends_with('\n') {
                    self.register.push('\n');
                }
                if op == "y" {
                    i = a;
                } else {
                    self.insert = op == "c";
                    if line && self.insert && z > a && b.slice(z - 1, z).ends_with('\n') {
                        z -= 1;
                    } else if line
                        && !self.insert
                        && z == b.len()
                        && a > 0
                        && !b.slice(a, z).ends_with('\n')
                    {
                        a -= 1;
                    }
                    i = a;
                    effect.insert = Some(String::new());
                }
            }
            if effect.insert.is_some() {
                effect.start = b.unit(a);
                effect.length = b.unit(z) - b.unit(a);
            }
        }
        effect.cursor = b.unit(i);
        if let Some(value) = &effect.insert {
            if key == "o" || (self.linewise && value.starts_with('\n') && key == "p") {
                effect.cursor += 1;
            } else if !self.linewise && matches!(key, "p" | "P") {
                use unicode_segmentation::UnicodeSegmentation;
                effect.cursor += value.encode_utf16().count()
                    - value
                        .graphemes(true)
                        .next_back()
                        .unwrap_or("")
                        .encode_utf16()
                        .count();
            }
        } else if let Some((anchor, head, lines)) = &mut self.visual {
            *head = i;
            let (a, z) = (i.min(*anchor), i.max(*anchor));
            effect.start = b.unit(if *lines { b.start(a) } else { a });
            effect.length = b.unit(if *lines { b.after(z) } else { z + 1 }) - effect.start;
        } else {
            effect.start = effect.cursor;
        }
        effect.mode = match (self.insert, self.visual) {
            (true, _) => "INSERT",
            (_, Some((_, _, true))) => "V-LINE",
            (_, Some(_)) => "VISUAL",
            _ => "NORMAL",
        }
        .into();
        effect.pending = format!(
            "{}{}",
            if self.count > 0 {
                self.count.to_string()
            } else {
                String::new()
            },
            self.pending
        );
        effect
    }
}
