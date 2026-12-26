use kuarsa_modal::Vim;

#[test]
fn unicode_and_preferred_column() {
    let mut vim = Vim::default();
    let text = "a👩‍💻b\nx\n123";
    let e = vim.key(Some(text), 1, "x");
    assert_eq!((e.start, e.length), (1, 5));
    let down = vim.key(Some(text), 6, "j");
    assert_eq!(down.cursor, 8);
    assert_eq!(vim.key(None, down.cursor, "j").cursor, 12);
}

#[test]
fn leader_and_cancel() {
    let mut vim = Vim::default();
    for (key, action) in [
        (" ", ""),
        ("f", ""),
        ("f", "files"),
        (" ", ""),
        ("/", "search"),
        (" ", ""),
        ("e", "tree"),
        (" ", ""),
        ("esc", ""),
        ("i", ""),
    ] {
        assert_eq!(vim.key(None, 0, key).action, action);
    }
    assert_eq!(vim.key(None, 0, "esc").mode, "NORMAL");
}

#[test]
fn operator_count_and_visual() {
    let mut vim = Vim::default();
    vim.key(Some("hi you\nnext\nlast"), 0, "2");
    vim.key(None, 0, "d");
    let e = vim.key(None, 0, "d");
    assert_eq!((e.start, e.length, e.insert), (0, 12, Some(String::new())));
    vim.key(None, 1, "v");
    assert_eq!(vim.key(None, 1, "l").length, 2);
    let cut = vim.key(None, 1, "c");
    assert_eq!((cut.start, cut.length, cut.mode.as_str()), (1, 2, "INSERT"));
}

#[test]
fn word_and_line_motions() {
    let mut vim = Vim::default();
    vim.key(Some("one two\nthree"), 0, "d");
    assert_eq!(vim.key(None, 0, "w").length, 4);
    assert_eq!(vim.key(None, 0, "G").cursor, 8);
    vim.key(None, 8, "g");
    assert_eq!(vim.key(None, 8, "g").cursor, 0);
    assert_eq!(vim.key(None, 0, "o").cursor, 8);
}

#[test]
fn change_inner_word_without_eating_spaces() {
    let mut vim = Vim::default();
    vim.key(Some("a blue sky"), 4, "c");
    vim.key(None, 4, "i");
    let change = vim.key(None, 4, "w");
    assert_eq!((change.start, change.length), (2, 4));
    assert_eq!(change.mode, "INSERT");
    vim.key(Some("a blue sky"), 2, "esc");
    vim.key(None, 2, "d");
    vim.key(None, 2, "a");
    let delete = vim.key(None, 2, "w");
    assert_eq!((delete.start, delete.length), (2, 5));
}
