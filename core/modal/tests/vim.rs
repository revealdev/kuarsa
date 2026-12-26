use kuarsa_modal::{Session, LEADER};
use std::{fs, io, time::{Duration, Instant}};

fn wait(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(Instant::now() < deadline, "Vim did not reach expected state");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn real_vim_macros_substitution_splits_and_leaders() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("Field notes.md");
    fs::write(&file, "one\ntwo\nthree\n")?;
    let mut vim = Session::launch(dir.path(), &file, 1, 1)?;
    vim.resize(30, 92)?;
    vim.send(b"qqI- \x1bj0q2@q:%s/two/second/g\r:w\r")?;
    wait(|| fs::read_to_string(&file).unwrap() == "- one\n- second\n- three\n");
    vim.send(b":vsplit\r:wincmd h\r:echo winnr('$') . ' splits'\r")?;
    wait(|| vim.screen().contents().contains("2 splits"));
    vim.send(b":only\r")?;
    for &(keys, action) in LEADER {
        vim.send(format!(" {keys}").as_bytes())?;
        wait(|| vim.events().unwrap().iter().any(|e| e.0 == action));
    }
    vim.send(b":q\r")?;
    wait(|| vim.exited().unwrap());
    Ok(())
}

#[test]
fn external_change_prevents_host_save_and_keeps_recovery_text() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("sea.md");
    fs::write(&file, "sea\n")?;
    let mut vim = Session::launch(dir.path(), &file, 1, 1)?;
    vim.send("I🐚 \x1b".as_bytes())?;
    wait(|| vim.copy().is_ok_and(|s| s == "🐚 sea\n"));
    fs::write(&file, "outside\n")?;
    assert!(vim.save(&file, true).is_err());
    assert_eq!(fs::read_to_string(&file)?, "outside\n");
    assert_eq!(vim.copy()?, "🐚 sea\n");
    Ok(())
}
