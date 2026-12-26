//! Exercise a disposable notebook and capture real Iced frames for review.
use crate::{App, Message, Panel};
use iced::{
    widget::text_editor::{Action, Edit},
    window::Screenshot,
    Task,
};
use std::{fs, io, time::Duration};

pub struct Run {
    pub dir: tempfile::TempDir,
    step: usize,
}

impl Run {
    pub fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("proof directory"),
            step: 0,
        }
    }
}

pub fn after_draw() -> Task<Message> {
    Task::perform(
        async { std::thread::sleep(Duration::from_millis(450)) },
        |_| Message::Capture,
    )
}

impl App {
    pub fn captured(&mut self, shot: Screenshot) -> io::Result<Task<Message>> {
        let proof = self.proof.as_mut().expect("proof mode");
        let view = ["editor", "search", "reading", "markdown", "vim"][proof.step];
        proof.step += 1;
        assert!(shot.size.width >= 780 && shot.size.height >= 540);
        let file = fs::File::create(format!("build/{view}.png"))?;
        let mut encoder = png::Encoder::new(file, shot.size.width, shot.size.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&shot.rgba)?;
        match view {
            "editor" => {
                assert_eq!(self.book.prefs.note, "Welcome.md");
                let _ = self.handle(Message::Edit(Action::Edit(Edit::Insert('!'))))?;
                self.book.save()?;
                assert!(
                    fs::read_to_string(self.book.prefs.root.join("Welcome.md"))?.starts_with('!')
                );
                self.book.editor.undo(false);
                self.book.save()?;
                let focus = self.prompt(Panel::Search);
                self.query = "tide".into();
                Ok(Task::batch([focus, after_draw()]))
            }
            "search" => {
                let results = self.results();
                self.result = results
                    .iter()
                    .position(|(path, line, _)| path == "Journal/Tide pools.md" && *line > 1)
                    .expect("search result");
                let expected = results[self.result].1;
                let _ = self.submit()?;
                assert_eq!(
                    self.book.editor.content.cursor().position.line + 1,
                    expected
                );
                self.book.navigate(false)?;
                let _ = self.command("read")?;
                Ok(after_draw())
            }
            "reading" => {
                let sample = "# A day on the coast\n\n> **Low tide** at 07:40. See [[The field kit|packing notes]].\n\n| Site | Time | Count |\n| :--- | :---: | ---: |\n| North cove | 07:10 | 12 |\n| West reef | 07:30 | 5 |\n\n- [x] Pack a lens\n- [ ] Log ~~yesterday's~~ today's sightings[^1]\n\n[^1]: Check the tide table.";
                self.book.vault.create("Coast.md", false, sample)?;
                let _ = self.handle(Message::Select("Coast.md".into(), 0))?;
                let _ = self.command("read")?;
                Ok(after_draw())
            }
            "markdown" => {
                let _ = self.command("vim")?;
                let vim = self.terminal.as_mut().unwrap();
                vim.session
                    .send(b":%s/West reef/South reef/g\r:w\r:vsplit\r")?;
                Ok(after_draw())
            }
            "vim" => {
                let saved = fs::read_to_string(self.book.prefs.root.join("Coast.md"))?;
                assert!(saved.contains("South reef"));
                self.flush_vim(true)?;
                Ok(iced::exit())
            }
            _ => unreachable!(),
        }
    }
}
