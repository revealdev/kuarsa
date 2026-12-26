use kuarsa_modal::{Session, LEADER};
use std::{
    fs, io,
    time::{Duration, Instant},
};

fn wait(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "Vim did not reach expected state"
        );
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

#[test]
fn host_navigation_keeps_registers_and_checks_hidden_edits() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let first = dir.path().join("Notes.md");
    let second = dir.path().join("Tide pools.md");
    fs::write(&first, "[[Tide pools|shore]]\n")?;
    fs::write(&second, "sea\n")?;
    let mut vim = Session::launch(dir.path(), &first, 1, 3)?;
    vim.send(b"gf")?;
    wait(|| {
        vim.events()
            .unwrap()
            .iter()
            .any(|event| event.0 == "follow:Tide pools|shore")
    });
    vim.send(b"\"ayy:echo 'yanked'\r")?;
    wait(|| vim.screen().contents().contains("yanked"));
    vim.open(&second, 1)?;
    vim.send(b"\"ap")?;
    wait(|| vim.copy().is_ok_and(|s| s.contains("shore")));
    vim.open(&first, 1)?;
    assert!(vim.save(&first, true).is_err());
    assert_eq!(fs::read_to_string(&second)?, "sea\n");
    Ok(())
}

#[test]
fn block_insert_undo_and_redo() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("block.md");
    fs::write(&file, "a\nb\nc\n")?;
    let mut vim = Session::launch(dir.path(), &file, 1, 1)?;
    vim.send(b"\x16jI#\x1b")?;
    wait(|| vim.copy().is_ok_and(|s| s == "#a\n#b\nc\n"));
    vim.send(b"u")?;
    wait(|| vim.copy().is_ok_and(|s| s == "a\nb\nc\n"));
    vim.send(b"\x12")?;
    wait(|| vim.copy().is_ok_and(|s| s == "#a\n#b\nc\n"));
    vim.save(&file, true)?;
    assert_eq!(fs::read_to_string(file)?, "#a\n#b\nc\n");
    Ok(())
}

#[cfg(unix)]
#[test]
fn directory_aliases_are_equivalent_but_replaced_notes_are_not() -> io::Result<()> {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir()?;
    let root = dir.path().join("vault");
    let alias = dir.path().join("alias");
    fs::create_dir(&root)?;
    symlink(&root, &alias)?;
    let file = root.join("walk.md");
    fs::write(&file, "lake\n")?;
    let mut vim = Session::launch(&alias, &alias.join("walk.md"), 1, 1)?;
    vim.send(b"Iblue \x1b")?;
    wait(|| vim.copy().is_ok_and(|s| s == "blue lake\n"));
    vim.save(&file, false)?;
    assert_eq!(fs::read_to_string(&file)?, "blue lake\n");

    vim.send(b"Ia \x1b")?;
    wait(|| vim.copy().is_ok_and(|s| s == "a blue lake\n"));
    let original = dir.path().join("original.md");
    fs::rename(&file, &original)?;
    symlink(&original, &file)?;
    assert!(vim.save(&alias.join("walk.md"), true).is_err());
    assert_eq!(fs::read_to_string(original)?, "blue lake\n");
    Ok(())
}
