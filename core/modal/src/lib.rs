//! Host the system Vim on a private PTY. Vim owns input, buffers, and the screen.
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
pub use vt100::{Color, Screen};

/// Normal-mode suffixes following Space. The PR and README tables list every row.
pub const LEADER: &[(&str, &str)] = &[
    ("ff", "files"),
    ("bb", "files"),
    (" ", "files"),
    ("/", "search"),
    ("ss", "search"),
    ("sg", "search"),
    ("e", "tree"),
    ("ft", "tree"),
    ("fe", "tree"),
    ("wh", "tree"),
    ("wl", "editor"),
    ("tt", "sidebar"),
    ("fn", "new"),
    ("fs", "save"),
    ("bl", "links"),
    ("?", "help"),
];

#[derive(Debug, Deserialize)]
pub struct Event(pub String, pub PathBuf, pub usize, pub usize);

#[derive(Serialize)]
struct Request<'a> {
    id: u64,
    op: &'a str,
    path: &'a Path,
    line: usize,
    column: usize,
}

#[derive(Deserialize)]
struct Reply {
    id: u64,
    error: String,
    text: String,
}

pub struct Session {
    dir: tempfile::TempDir,
    child: Box<dyn Child + Send + Sync>,
    master: Box<dyn MasterPty + Send>,
    input: Box<dyn Write + Send>,
    parser: Arc<Mutex<vt100::Parser>>,
    events: File,
    partial: String,
    seq: u64,
}

fn pty_size(rows: u16, cols: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

// macOS exposes its temporary directory under both /var and /private/var.
// Resolve aliases in the directory only. Never follow a replaced note symlink.
fn note_path(path: &Path) -> io::Result<PathBuf> {
    let parent = path.parent().ok_or_else(|| io::Error::other("Missing note directory"))?;
    let name = path.file_name().ok_or_else(|| io::Error::other("Missing note name"))?;
    let note = parent.canonicalize()?.join(name);
    if note.symlink_metadata()?.is_symlink() {
        return Err(io::Error::other("The note is a symbolic link. Refresh the vault."));
    }
    Ok(note)
}

impl Session {
    pub fn launch(root: &Path, note: &Path, line: usize, column: usize) -> io::Result<Self> {
        let dir = tempfile::tempdir()?;
        let events = File::create_new(dir.path().join("events"))?;
        let mut startup = include_str!("session.vim").to_owned();
        for &(keys, action) in LEADER {
            let suffix = keys.replace(' ', "<Space>");
            startup.push_str(&format!(
                "nnoremap <silent> <Space>{suffix} <Cmd>call <SID>emit('{action}')<CR>\n"
            ));
        }
        startup.push_str(&format!("call cursor({line}, {column})\n"));
        let script = dir.path().join("session.vim");
        fs::write(&script, startup)?;
        let pair = native_pty_system()
            .openpty(pty_size(24, 80))
            .map_err(io::Error::other)?;
        let mut cmd = CommandBuilder::new("vim");
        cmd.cwd(root.canonicalize()?);
        cmd.env("TERM", "xterm-256color");
        cmd.env("KUARSA_SESSION", dir.path());
        cmd.args([
            "-N",
            "-u",
            "NONE",
            "-U",
            "NONE",
            "-i",
            "NONE",
            "-n",
            "-X",
            "--noplugin",
            "--cmd",
            "set nomodeline noexrc t_RV= t_u7=",
            "-S",
        ]);
        cmd.arg(script);
        cmd.arg("--");
        cmd.arg(note_path(note)?);
        let mut output = pair.master.try_clone_reader().map_err(io::Error::other)?;
        let input = pair.master.take_writer().map_err(io::Error::other)?;
        let child = pair.slave.spawn_command(cmd).map_err(|e| {
            io::Error::other(format!("Could not start Vim 9. Check your PATH. {e}"))
        })?;
        drop(pair.slave);
        let parser = Arc::new(Mutex::new(vt100::Parser::new(24, 80, 0)));
        let screen = parser.clone();
        thread::spawn(move || {
            let mut data = [0; 8192];
            while let Ok(n) = output.read(&mut data) {
                if n == 0 {
                    break;
                }
                screen.lock().unwrap().process(&data[..n]);
            }
        });
        let mut session = Self {
            dir,
            child,
            input,
            master: pair.master,
            parser,
            events,
            partial: String::new(),
            seq: 0,
        };
        session.request("ready", note, 0, 0)?;
        Ok(session)
    }

    pub fn screen(&self) -> Screen {
        self.parser.lock().unwrap().screen().clone()
    }

    pub fn resize(&mut self, rows: u16, cols: u16) -> io::Result<()> {
        let mut parser = self.parser.lock().unwrap();
        if parser.screen().size() != (rows, cols) {
            self.master
                .resize(pty_size(rows, cols))
                .map_err(io::Error::other)?;
            parser.set_size(rows, cols);
        }
        Ok(())
    }

    pub fn send(&mut self, keys: &[u8]) -> io::Result<()> {
        self.input.write_all(keys)?;
        self.input.flush()
    }

    pub fn exited(&mut self) -> io::Result<bool> {
        Ok(self.child.try_wait()?.is_some())
    }

    pub fn events(&mut self) -> io::Result<Vec<Event>> {
        self.events.read_to_string(&mut self.partial)?;
        let Some(end) = self.partial.rfind('\n') else {
            return Ok(Vec::new());
        };
        let tail = self.partial.split_off(end + 1);
        let frames = std::mem::replace(&mut self.partial, tail);
        frames
            .lines()
            .map(|s| serde_json::from_str(s).map_err(io::Error::other))
            .collect()
    }

    pub fn open(&mut self, path: &Path, line: usize) -> io::Result<()> {
        self.request("open", &note_path(path)?, line, 1).map(drop)
    }

    pub fn save(&mut self, path: &Path, finish: bool) -> io::Result<()> {
        let op = if finish { "finish" } else { "save" };
        self.request(op, &note_path(path)?, 0, 0).map(drop)
    }

    pub fn copy(&mut self) -> io::Result<String> {
        self.request("copy", Path::new(""), 0, 0)
    }

    // Paths are data in a private mailbox. They never enter a terminal key stream.
    fn request(&mut self, op: &str, path: &Path, line: usize, column: usize) -> io::Result<String> {
        let dir = self.dir.path();
        self.seq += 1;
        let req = Request {
            id: self.seq,
            op,
            path,
            line,
            column,
        };
        let request = dir.join("request");
        let reply = dir.join("reply");
        fs::write(dir.join("request.tmp"), serde_json::to_vec(&req)?)?;
        fs::rename(dir.join("request.tmp"), &request)?;
        let deadline =
            Instant::now() + Duration::from_millis(if op == "ready" { 3500 } else { 800 });
        while Instant::now() < deadline {
            if let Some(status) = self.child.try_wait()? {
                return Err(io::Error::other(format!(
                    "Vim exited ({status}). Check Vim 9 with +timers."
                )));
            }
            if let Ok(bytes) = fs::read(&reply) {
                let result: Reply = serde_json::from_slice(&bytes)?;
                if result.id == self.seq {
                    if !result.error.is_empty() {
                        return Err(io::Error::other(result.error));
                    }
                    return Ok(result.text);
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        let _ = fs::remove_file(request);
        Err(io::Error::other(
            "Vim is busy. Finish the current command and retry.",
        ))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
