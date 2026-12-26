//! Iced surface for the system Vim. All editing and screen layout belong to Vim.
use crate::{appearance::*, App, Message};
use iced::{
    keyboard::{key::Named, Key, Modifiers},
    mouse::ScrollDelta,
    widget::{column, container, mouse_area, rich_text, sensor, text},
    Color, Element, Fill, Font, Point, Size, Task,
};
use kuarsa_modal::{Color as Ansi, Event, Session};
use std::{
    io,
    path::PathBuf,
    time::{Duration, Instant},
};

const WIDTH: f32 = 9.7;
const HEIGHT: f32 = 22.0;

pub struct Terminal {
    pub session: Session,
    pub dirty: Option<Instant>,
    cursor: (u16, u16),
    dragging: bool,
}

#[derive(Debug, Clone)]
pub enum Input {
    Frame,
    Resize(Size),
    Move(Point),
    Mouse(u8, bool),
    Paste(Option<String>),
    Keys(String),
}

impl App {
    fn note_path(&self) -> PathBuf {
        self.book.prefs.root.join(&self.book.prefs.note)
    }

    pub fn attach_vim(&mut self, line: usize) -> io::Result<()> {
        if !self.book.prefs.vim || self.book.prefs.note.is_empty() {
            return Ok(());
        }
        let path = self.note_path();
        if let Some(vim) = &mut self.terminal {
            vim.session.open(&path, line)?;
            vim.dirty = None;
        } else {
            self.book.save()?;
            let pos = self.book.editor.content.cursor().position;
            let session =
                Session::launch(&self.book.prefs.root, &path, pos.line + 1, pos.column + 1)?;
            self.terminal = Some(Terminal {
                session,
                dirty: None,
                cursor: (1, 1),
                dragging: false,
            });
        }
        Ok(())
    }

    pub fn flush_vim(&mut self, finish: bool) -> io::Result<()> {
        let path = self.note_path();
        if let Some(vim) = &mut self.terminal {
            vim.session.save(&path, finish)?;
            vim.dirty = None;
            self.book
                .editor
                .load(self.book.vault.read(&self.book.prefs.note)?);
            if finish {
                self.terminal = None;
            }
        }
        Ok(())
    }

    pub fn terminal_input(&mut self, input: Input) -> io::Result<Task<Message>> {
        use Input::*;
        let Some(vim) = &mut self.terminal else {
            return Ok(Task::none());
        };
        match input {
            Resize(size) => {
                let rows = (size.height / HEIGHT).floor().clamp(3., 400.) as u16;
                let cols = (size.width / WIDTH).floor().clamp(12., 600.) as u16;
                vim.session.resize(rows, cols)?;
            }
            Move(point) => {
                let next = ((point.x / WIDTH) as u16 + 1, (point.y / HEIGHT) as u16 + 1);
                if vim.cursor != next {
                    vim.cursor = next;
                    if vim.dragging {
                        vim.mouse(32, true)?;
                    }
                }
            }
            Mouse(button, pressed) => {
                self.tree = None;
                self.tree_prefix = None;
                if button == 0 {
                    vim.dragging = pressed;
                }
                vim.mouse(button, pressed)?;
            }
            Keys(keys) => vim.session.send(keys.as_bytes())?,
            Paste(Some(s)) => {
                let paste = s.replace('\x1b', "");
                if vim.session.screen().bracketed_paste() {
                    vim.session
                        .send(format!("\x1b[200~{paste}\x1b[201~").as_bytes())?;
                } else {
                    return Err(io::Error::other(
                        "Use Vim's clipboard register in this mode.",
                    ));
                }
            }
            Paste(None) => {}
            Frame => {
                if vim.session.exited()? {
                    self.terminal = None;
                    self.book.prefs.vim = false;
                    self.book
                        .open(self.book.prefs.root.clone(), &self.book.prefs.note.clone())?;
                    return Ok(self.selected());
                }
                let events = vim.session.events()?;
                let mut actions = Vec::new();
                for Event(action, path, _, _) in events {
                    let relative = path
                        .strip_prefix(&self.book.prefs.root)
                        .ok()
                        .and_then(|p| p.to_str())
                        .unwrap_or("");
                    match action.as_str() {
                        "written" | "buffer" => {
                            if let Ok(body) = self.book.vault.read(relative) {
                                if action == "buffer" {
                                    self.book.prefs.note = relative.into();
                                }
                                if relative == self.book.prefs.note {
                                    self.book.editor.load(body);
                                    vim.dirty = None;
                                }
                            }
                        }
                        "changed" if relative == self.book.prefs.note => {
                            vim.dirty = Some(Instant::now())
                        }
                        target if target.starts_with("follow:") => {
                            actions.push(Message::Follow(target[7..].to_owned()));
                        }
                        _ => {
                            if let Some(&(_, command)) =
                                kuarsa_modal::LEADER.iter().find(|(_, a)| *a == action)
                            {
                                actions.push(Message::Command(command));
                            }
                        }
                    }
                }
                let save_due = vim
                    .dirty
                    .is_some_and(|t| t.elapsed() > Duration::from_millis(700));
                if save_due && self.error.is_none() {
                    self.flush_vim(false)?;
                }
                let mut tasks = Vec::new();
                for action in actions {
                    tasks.push(self.handle(action)?);
                }
                return Ok(Task::batch(tasks));
            }
        }
        Ok(Task::none())
    }
}

impl Terminal {
    fn mouse(&mut self, button: u8, pressed: bool) -> io::Result<()> {
        let (x, y) = self.cursor;
        let suffix = if pressed { 'M' } else { 'm' };
        self.session
            .send(format!("\x1b[<{button};{x};{y}{suffix}").as_bytes())
    }

    pub fn view(&self) -> Element<'_, Message> {
        let screen = self.session.screen();
        let (rows, cols) = screen.size();
        let mut grid = column![];
        for y in 0..rows {
            let mut spans: Vec<text::Span<'static, ()>> = Vec::new();
            let mut last = None;
            let mut run = String::new();
            for x in 0..cols {
                let Some(cell) = screen.cell(y, x) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let mut fg = ansi(cell.fgcolor(), INK);
                let mut bg = ansi(cell.bgcolor(), WHITE);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if !screen.hide_cursor() && (y, x) == screen.cursor_position() {
                    fg = WHITE;
                    bg = BLUE;
                }
                let style = (fg, bg, cell.bold(), cell.italic(), cell.underline());
                if last != Some(style) {
                    if let Some(old) = last {
                        spans.push(styled(std::mem::take(&mut run), old));
                    }
                    last = Some(style);
                }
                if cell.has_contents() {
                    run.push_str(&cell.contents());
                } else {
                    run.push(' ');
                }
            }
            if let Some(style) = last {
                spans.push(styled(run, style));
            }
            grid = grid.push(
                rich_text(spans)
                    .size(16)
                    .height(HEIGHT)
                    .line_height(text::LineHeight::Absolute(HEIGHT.into()))
                    .wrapping(text::Wrapping::None)
                    .font(Font::MONOSPACE),
            );
        }
        let surface = mouse_area(container(grid).width(Fill).height(Fill).clip(true))
            .on_move(|p| Message::Terminal(Input::Move(p)))
            .on_press(Message::Terminal(Input::Mouse(0, true)))
            .on_release(Message::Terminal(Input::Mouse(0, false)))
            .on_scroll(|delta| {
                let y = match delta {
                    ScrollDelta::Lines { y, .. } | ScrollDelta::Pixels { y, .. } => y,
                };
                Message::Terminal(Input::Mouse(if y > 0. { 64 } else { 65 }, true))
            });
        sensor(surface)
            .on_show(|s| Message::Terminal(Input::Resize(s)))
            .on_resize(|s| Message::Terminal(Input::Resize(s)))
            .into()
    }
}

fn styled(
    s: String,
    (fg, bg, bold, italic, underline): (Color, Color, bool, bool, bool),
) -> text::Span<'static, ()> {
    let mut font = Font::MONOSPACE;
    if bold {
        font.weight = iced::font::Weight::Bold;
    }
    if italic {
        font.style = iced::font::Style::Italic;
    }
    text::Span::new(s)
        .font(font)
        .color(fg)
        .background(bg)
        .underline(underline)
}

fn ansi(color: Ansi, default: Color) -> Color {
    match color {
        Ansi::Default => default,
        Ansi::Rgb(r, g, b) => Color::from_rgb8(r, g, b),
        Ansi::Idx(i @ 0..=15) => {
            let palette = [
                0x172f56u32,
                0xbe3154,
                0x21715b,
                0xa36018,
                0x245fdc,
                0x8d37ae,
                0x087a97,
                0xc3d2e6,
                0x52698e,
                0xdc4666,
                0x279573,
                0xb8780e,
                0x4279e5,
                0x984dc4,
                0x149abc,
                0xffffff,
            ];
            let rgb = palette[i as usize];
            Color::from_rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
        }
        Ansi::Idx(i @ 16..=231) => {
            let c = i - 16;
            let level = |n: u8| if n == 0 { 0 } else { 55 + n * 40 };
            Color::from_rgb8(level(c / 36), level(c / 6 % 6), level(c % 6))
        }
        Ansi::Idx(i) => {
            let level = 8 + (i - 232) * 10;
            Color::from_rgb8(level, level, level)
        }
    }
}

pub fn encode(key: &Key, modifiers: Modifiers, text: Option<&str>) -> Option<String> {
    use Named::*;
    let mut s = match key.as_ref() {
        Key::Character(c) if modifiers.control() => {
            let ch = c.chars().next()?.to_ascii_uppercase();
            match ch {
                '@'..='_' => char::from(ch as u8 & 31).to_string(),
                ' ' | '2' => "\0".into(),
                '3' => "\x1b".into(),
                '4' => "\x1c".into(),
                '5' => "\x1d".into(),
                '6' => "\x1e".into(),
                '7' | '-' => "\x1f".into(),
                '8' | '?' => "\x7f".into(),
                _ => c.to_owned(),
            }
        }
        Key::Character(c) => text.filter(|s| !s.is_empty()).unwrap_or(c).to_owned(),
        Key::Named(n) => match n {
            Space if modifiers.control() => "\0",
            Space => " ",
            Escape => "\x1b",
            Enter => "\r",
            Backspace => "\x7f",
            Tab if modifiers.shift() => "\x1b[Z",
            Tab => "\t",
            ArrowUp => "\x1b[A",
            ArrowDown => "\x1b[B",
            ArrowRight => "\x1b[C",
            ArrowLeft => "\x1b[D",
            Home => "\x1b[H",
            End => "\x1b[F",
            Insert => "\x1b[2~",
            Delete => "\x1b[3~",
            PageUp => "\x1b[5~",
            PageDown => "\x1b[6~",
            F1 => "\x1bOP",
            F2 => "\x1bOQ",
            F3 => "\x1bOR",
            F4 => "\x1bOS",
            F5 => "\x1b[15~",
            F6 => "\x1b[17~",
            F7 => "\x1b[18~",
            F8 => "\x1b[19~",
            F9 => "\x1b[20~",
            F10 => "\x1b[21~",
            F11 => "\x1b[23~",
            F12 => "\x1b[24~",
            _ => return None,
        }
        .into(),
        _ => return None,
    };
    if modifiers.alt() && s.is_ascii() {
        s.insert(0, '\x1b');
    }
    Some(s)
}
