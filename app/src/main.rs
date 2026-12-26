mod appearance;
mod navigation;
mod proof;
mod reader;
mod terminal;
mod view;

use iced::widget::{operation, text_editor};
use iced::{event, keyboard, time, window, Size, Subscription, Task};
use kuarsa::notebook::{starter, Notebook, Preferences};
use std::collections::HashSet;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("Kuarsa")
        .theme(appearance::theme)
        .window(window::Settings {
            size: Size::new(1160.0, 780.0),
            min_size: Some(Size::new(780.0, 540.0)),
            exit_on_close_request: false,
            ..Default::default()
        })
        .centered()
        .subscription(App::subscription)
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Panel {
    Files,
    Search,
    Links,
    Find,
    New,
    Folder,
    Copy,
    Rename,
    Trash,
    Help,
    Menu,
}

#[derive(Debug, Clone)]
enum Message {
    Edit(text_editor::Action),
    Keyboard(keyboard::Event),
    Command(&'static str),
    Prompt(Panel),
    Query(String),
    MoveResult(isize),
    Submit,
    Cancel,
    Open(Option<PathBuf>),
    Select(String, usize),
    Toggle(String),
    Follow(String),
    Terminal(terminal::Input),
    Reader(reader::Input),
    Tick,
    Close,
    Capture,
    Captured(window::Screenshot),
}

#[derive(Default)]
struct App {
    book: Notebook,
    base: PathBuf,
    error: Option<String>,
    panel: Option<Panel>,
    query: String,
    result: usize,
    find: String,
    hidden: bool,
    collapsed: HashSet<String>,
    tree: Option<usize>,
    first_g: bool,
    tree_prefix: Option<String>,
    reading: Option<reader::Reader>,
    terminal: Option<terminal::Terminal>,
    modifiers: keyboard::Modifiers,
    proof: Option<proof::Run>,
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let proof = std::env::args()
            .any(|a| a == "--proof")
            .then(proof::Run::new);
        let base = proof
            .as_ref()
            .map(|p| p.dir.path().to_owned())
            .unwrap_or_else(|| {
                dirs::data_dir()
                    .expect("No user data directory")
                    .join("Kuarsa")
            });
        let prefs = Preferences::load(&base);
        let mut app = App {
            base,
            proof,
            ..Self::default()
        };
        app.book.prefs.vim = prefs.vim;
        let (root, note) = if prefs.root.as_os_str().is_empty() {
            (starter(&app.base), "Welcome.md")
        } else {
            (Ok(prefs.root), prefs.note.as_str())
        };
        if let Err(e) = root.and_then(|path| app.book.open(path, note)) {
            app.error = Some(format!("{e} · Open a vault to continue"));
        }
        if let Err(e) = app.attach_vim(0) {
            app.book.prefs.vim = false;
            app.error = Some(e.to_string());
        }
        let task = if app.proof.is_some() {
            Task::batch([operation::focus("editor"), proof::after_draw()])
        } else {
            operation::focus("editor")
        };
        (app, task)
    }

    fn subscription(&self) -> Subscription<Message> {
        let keys = event::listen_with(|event, _, _| match event {
            iced::Event::Keyboard(key) => Some(Message::Keyboard(key)),
            _ => None,
        });
        let tick = if self.book.editor.changed.is_some() && self.error.is_none() {
            time::every(Duration::from_millis(250)).map(|_| Message::Tick)
        } else {
            Subscription::none()
        };
        let frames = if self.terminal.is_some() {
            time::every(Duration::from_millis(33))
                .map(|_| Message::Terminal(terminal::Input::Frame))
        } else {
            Subscription::none()
        };
        Subscription::batch([
            keys,
            frames,
            tick,
            window::close_requests().map(|_| Message::Close),
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match self.handle(message) {
            Ok(task) => task,
            Err(e) if self.proof.is_some() => panic!("Capture failed: {e}"),
            Err(e) => {
                self.error = Some(e.to_string());
                Task::none()
            }
        }
    }

    fn focus(&mut self) -> Task<Message> {
        self.panel = None;
        self.tree = None;
        self.first_g = false;
        self.tree_prefix = None;
        operation::focus("editor")
    }

    fn selected(&mut self) -> Task<Message> {
        self.reading = None;
        if let Err(e) = self.attach_vim(self.book.editor.content.cursor().position.line + 1) {
            self.error = Some(e.to_string());
            return self.focus();
        }
        self.error = self
            .book
            .prefs
            .store(&self.base)
            .err()
            .map(|e| e.to_string());
        for (i, _) in self.book.prefs.note.match_indices('/') {
            self.collapsed.remove(&self.book.prefs.note[..i]);
        }
        self.focus()
    }

    fn handle(&mut self, message: Message) -> io::Result<Task<Message>> {
        use Message::*;
        match message {
            Terminal(input) => return self.terminal_input(input),
            Reader(input) => return self.reader_input(input),
            Keyboard(event) => return self.keyboard(event),
            Command(action) => return self.command(action),
            Prompt(panel) => return Ok(self.prompt(panel)),
            Query(s) => {
                self.query = s;
                self.result = 0;
                self.error = None;
            }
            MoveResult(delta) => {
                self.result = self
                    .result
                    .saturating_add_signed(delta)
                    .min(self.results().len().saturating_sub(1));
                return Ok(operation::focus("query"));
            }
            Cancel => {
                self.error = None;
                return Ok(self.focus());
            }
            Submit => return self.submit(),
            Open(Some(path)) => {
                self.flush_vim(true)?;
                self.book.open(path, "Welcome.md")?;
                self.collapsed.clear();
                return Ok(self.selected());
            }
            Open(None) => return Ok(self.focus()),
            Select(path, line) => {
                self.flush_vim(false)?;
                self.book.select(&path, line)?;
                return Ok(self.selected());
            }
            Toggle(path) => {
                if !self.collapsed.remove(&path) {
                    self.collapsed.insert(path);
                }
            }
            Follow(raw) => {
                if let Some(path) = self.book.vault.resolve(&self.book.prefs.note, &raw) {
                    return self.handle(Select(path.into(), 0));
                }
                let task = self.prompt(Panel::New);
                self.query = raw.split(['#', '|']).next().unwrap_or("").trim().into();
                return Ok(task);
            }
            Edit(action) if self.panel.is_none() => {
                let click = matches!(action, text_editor::Action::Click(_));
                if click {
                    self.tree = None;
                }
                self.book.editor.perform(action);
                if click && self.modifiers.command() {
                    return self.command("follow");
                }
            }
            Edit(_) => {}
            Tick => {
                if self
                    .book
                    .editor
                    .changed
                    .is_some_and(|t| t.elapsed() >= Duration::from_millis(650))
                {
                    self.book.save()?;
                }
            }
            Close => {
                self.flush_vim(true)?;
                self.book.save()?;
                return Ok(iced::exit());
            }
            Capture => return Ok(window::oldest().and_then(window::screenshot).map(Captured)),
            Captured(shot) => return self.captured(shot),
        }
        Ok(Task::none())
    }
}
