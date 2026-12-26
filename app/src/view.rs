use crate::appearance::*;
use crate::{navigation::shortcut, App, Message, Panel};
use iced::widget::{
    button, center, column, container, markdown, mouse_area, opaque, row, scrollable, space, stack,
    svg, text, text_editor, text_input, toggler, tooltip, Column, Space,
};
use iced::{color, Center, Color, Element, Fill, Font};
use Message::{Command, Prompt};

type View<'a> = Element<'a, Message>;

fn label(title: &'static str, message: Message, kind: Tone) -> View<'static> {
    button(text(title).size(14))
        .on_press(message)
        .style(tone(kind))
        .padding([8, 13])
        .into()
}

fn tool(name: &str, hint: &'static str, message: Message, dark: bool) -> View<'static> {
    let control = button(icon(name, if dark { PALE } else { MUTED }))
        .style(tone(if dark { Tone::Sidebar } else { Tone::Plain }))
        .padding(8)
        .on_press(message);
    tooltip(control, text(hint).size(13), tooltip::Position::Bottom)
        .style(|_| surface(NAVY, 6.).color(WHITE))
        .into()
}

fn line() -> View<'static> {
    container(Space::new())
        .width(Fill)
        .height(1)
        .style(|_| surface(LINE, 0.))
        .into()
}

fn short(s: &str, limit: usize) -> String {
    if s.chars().count() > limit {
        format!("{}…", s.chars().take(limit - 1).collect::<String>())
    } else {
        s.into()
    }
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

impl App {
    pub fn view(&self) -> View<'_> {
        let mut workspace = row![].height(Fill);
        if !self.hidden {
            workspace = workspace.push(self.sidebar());
        }
        workspace = workspace.push(self.document());
        if let Some(panel) = self.panel {
            let dismiss = mouse_area(
                center(opaque(self.dialog(panel)))
                    .style(|_| surface(Color::from_rgba8(6, 24, 59, 0.42), 0.)),
            )
            .on_press(Message::Cancel);
            stack![workspace, opaque(dismiss)].into()
        } else {
            workspace.into()
        }
    }

    fn sidebar(&self) -> View<'_> {
        let root = self
            .book
            .prefs
            .root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Open vault");
        let brand = row![
            svg(svg::Handle::from_memory(
                include_bytes!("../assets/quartz.svg").as_slice()
            ))
            .width(29)
            .height(34),
            text("Kuarsa").size(25).font(BOLD).color(WHITE),
            space::horizontal(),
            tool("folder", "Open vault", Command("open"), true)
        ]
        .spacing(10)
        .align_y(Center);
        let search = button(
            row![
                icon("search", SKY),
                text("Search vault").size(14),
                space::horizontal(),
                text(if cfg!(target_os = "macos") {
                    "⇧⌘F"
                } else {
                    "Ctrl ⇧ F"
                })
                .size(12)
                .color(SKY)
            ]
            .spacing(10)
            .align_y(Center),
        )
        .padding([11, 13])
        .style(tone(Tone::Search))
        .on_press(Command("search"));
        let header = row![
            button(text(short(root, 18)).font(BOLD).size(14))
                .padding([7, 5])
                .style(tone(Tone::Sidebar))
                .on_press(Command("open")),
            space::horizontal(),
            tool("new", "New note", Command("new"), true),
            tool("more", "Vault actions", Prompt(Panel::Menu), true),
        ]
        .align_y(Center);
        let mut tree = Column::new().width(Fill);
        for (i, (path, folder)) in self.rows().into_iter().enumerate() {
            let active = path == self.book.prefs.note;
            let focused = self.tree == Some(i);
            let depth = path.matches('/').count().min(6);
            let mut entry = row![Space::new().width((depth * 14) as f32)]
                .spacing(8)
                .align_y(Center);
            if folder {
                entry = entry.push(
                    icon(
                        if self.collapsed.contains(&path) {
                            "right"
                        } else {
                            "down"
                        },
                        SKY,
                    )
                    .width(12)
                    .height(12),
                );
            } else {
                entry = entry.push(Space::new().width(12));
            }
            entry = entry
                .push(icon(
                    if folder { "folder" } else { "note" },
                    if active { WHITE } else { SKY },
                ))
                .push(
                    text(short(
                        if folder {
                            path.rsplit('/').next().unwrap()
                        } else {
                            stem(&path)
                        },
                        21 - 2 * depth,
                    ))
                    .size(14)
                    .wrapping(text::Wrapping::None),
                );
            let kind = if focused {
                Tone::Primary
            } else if active {
                Tone::Selected
            } else {
                Tone::Sidebar
            };
            let action = if folder {
                Message::Toggle(path)
            } else {
                Message::Select(path, 0)
            };
            tree = tree.push(
                button(entry)
                    .width(Fill)
                    .height(34)
                    .padding([8, 4])
                    .style(tone(kind))
                    .on_press(action),
            );
        }
        let footer = row![
            text("Vim mode").color(PALE).size(14),
            toggler(self.book.prefs.vim)
                .size(18)
                .on_toggle(|_| Command("vim")),
            space::horizontal(),
            tool("help", "Keyboard shortcuts", Command("help"), true),
        ]
        .align_y(Center)
        .spacing(10);
        let contents = column![
            container(column![brand, search, header].spacing(18)).padding([18, 16]),
            container(scrollable(tree).id("tree").height(Fill))
                .height(Fill)
                .padding([0, 12]),
            svg(svg::Handle::from_memory(
                include_bytes!("../assets/blue-hour.svg").as_slice()
            ))
            .width(256)
            .height(154),
            container(footer).padding([10, 20])
        ]
        .height(Fill);
        container(contents)
            .width(256)
            .height(Fill)
            .style(|_| surface(NAVY, 0.))
            .into()
    }

    fn document(&self) -> View<'_> {
        let name = &self.book.prefs.note;
        let reading = self.reading.is_some();
        let tab = |title: &'static str, glyph: &str, active: bool| {
            button(
                row![
                    icon(glyph, if active { BLUE } else { MUTED }),
                    text(title).size(14)
                ]
                .spacing(7)
                .align_y(Center),
            )
            .style(tone(if active { Tone::Active } else { Tone::Plain }))
            .padding([7, 10])
            .on_press_maybe((!active).then_some(Command("read")))
        };
        let bar = row![
            tool("sidebar", "Toggle sidebar", Command("sidebar"), false),
            tool("left", "Back", Command("back"), false),
            tool("right", "Forward", Command("forward"), false),
            label("Quick open", Command("files"), Tone::Plain),
            space::horizontal(),
            container(row![
                tab("Edit", "pen", !reading),
                tab("Read", "book", reading)
            ])
            .padding(3)
            .style(|_| surface(WHITE, 10.)),
            tool("more", "Note actions", Prompt(Panel::Menu), false),
        ]
        .spacing(3)
        .align_y(Center);
        let mut body = column![bar].spacing(14);
        if self.error.is_some() && self.panel.is_none() {
            body = body.push(self.warning());
        }
        if name.is_empty() {
            return container(
                body.push(center(
                    column![
                        text("Your notebook").font(BOLD).size(28),
                        label("Create a note", Command("new"), Tone::Primary),
                        label("Open a vault", Command("open"), Tone::Plain),
                    ]
                    .spacing(16)
                    .align_x(Center),
                )),
            )
            .padding(20)
            .width(Fill)
            .height(Fill)
            .into();
        }
        let count = self.book.vault.backlinks(name).len();
        let title = row![
            icon("note", BLUE).width(23).height(23),
            text(short(stem(name), 35))
                .size(22)
                .font(BOLD)
                .width(Fill)
                .wrapping(text::Wrapping::None),
            button(
                row![
                    icon("links", BLUE),
                    text(format!("{count} backlinks")).size(13)
                ]
                .align_y(Center)
                .spacing(7)
            )
            .on_press(Command("links"))
            .style(tone(Tone::Plain))
            .padding(8),
        ]
        .align_y(Center)
        .spacing(10);
        let editor = &self.book.editor;
        let pos = editor.content.cursor().position;
        let mut status = row![].align_y(Center).spacing(10);
        if self.book.prefs.vim {
            status = status.push(
                container(
                    text(format!("{} {}", editor.mode, editor.pending))
                        .font(Font::MONOSPACE)
                        .size(11)
                        .color(BLUE),
                )
                .padding([4, 7])
                .style(|_| surface(ICE, 5.)),
            );
        }
        status = status.push(
            text(format!("{} words", editor.words))
                .size(13)
                .color(MUTED),
        );
        if !reading {
            status = status.push(
                text(format!(
                    "Ln {}   Col {}",
                    pos.line + 1,
                    editor.content.line(pos.line).map_or(1, |l| l
                        .text
                        .get(..pos.column)
                        .unwrap_or("")
                        .chars()
                        .count()
                        + 1)
                ))
                .size(13)
                .color(MUTED),
            );
        }
        status = status.push(space::horizontal());
        if editor.changed.is_none() {
            status = status.push(icon("check", BLUE));
        }
        status = status.push(
            text(if editor.changed.is_some() {
                "Unsaved"
            } else {
                "Saved"
            })
            .size(13)
            .color(MUTED),
        );
        let sheet = container(column![
            container(title).padding([16, 24]),
            line(),
            container(self.page())
                .center_x(Fill)
                .height(Fill)
                .padding([24, 32]),
            line(),
            container(status).padding([14, 24]),
        ])
        .style(paper)
        .width(Fill)
        .height(Fill);
        container(body.push(sheet))
            .padding([18, 22])
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn page(&self) -> View<'_> {
        let editor = &self.book.editor;
        if let Some(content) = &self.reading {
            let mut style = markdown::Style::from(&theme(self));
            style.link_color = BLUE;
            let settings = markdown::Settings::with_text_size(17, style);
            let article: Element<'_, String> = markdown::view(content.items(), settings);
            let page = article.map(move |uri| {
                let index = uri
                    .strip_prefix("note:")
                    .and_then(|s| s.parse::<usize>().ok());
                let source = editor.content.text();
                let target = kuarsa::editor::links(&source)
                    .find(|(i, _, _)| Some(*i) == index)
                    .map(|(_, _, link)| Message::Follow(link.to_owned()));
                target.unwrap_or(Command("ignore"))
            });
            return scrollable(container(page).width(Fill).padding(6))
                .height(Fill)
                .into();
        }
        let vim = self.book.prefs.vim;
        let normal = vim && editor.mode != "INSERT";
        let blocked = self.panel.is_some() || self.tree.is_some();
        let input = text_editor(&editor.content)
            .id("editor")
            .placeholder("Start writing…")
            .padding(6)
            .height(Fill)
            .size(17)
            .line_height(text::LineHeight::Relative(1.58))
            .wrapping(text::Wrapping::WordOrGlyph)
            .on_action(Message::Edit)
            .highlight_with::<Syntax>((), |format, _| *format)
            .key_binding(move |press| {
                if blocked
                    || normal
                    || shortcut(&press.key, press.modifiers, normal).is_some()
                    || (vim
                        && press.key
                            == iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape))
                {
                    None
                } else {
                    text_editor::Binding::from_key_press(press)
                }
            })
            .style(|_, _| text_editor::Style {
                background: WHITE.into(),
                border: Default::default(),
                value: INK,
                placeholder: MUTED,
                selection: color!(0xc5ddff),
            });
        container(input)
            .width(Fill)
            .max_width(780)
            .height(Fill)
            .into()
    }

    fn warning(&self) -> View<'_> {
        container(
            row![
                text(self.error.as_deref().unwrap_or(""))
                    .size(14)
                    .width(Fill)
                    .color(color!(0x8a2e41)),
                label("Save a copy", Prompt(Panel::Copy), Tone::Plain),
                tool("close", "Dismiss", Message::Cancel, false)
            ]
            .spacing(6)
            .align_y(Center),
        )
        .padding(8)
        .style(|_| surface(color!(0xffedf0), 9.))
        .into()
    }

    fn dialog(&self, panel: Panel) -> View<'_> {
        use Panel::*;
        let (title, placeholder, accept) = match panel {
            Files => ("Quick open", "Type a note name or path", ""),
            Search => ("Search vault", "Search inside all notes", ""),
            Links => ("Backlinks", "Filter linked notes", ""),
            Find => ("Find in note", "Text to find", "Find"),
            New => ("New note", "Journal/Low tide", "Create"),
            Folder => ("New folder", "Folder name", "Create"),
            Copy => ("Save a copy", "New path inside your vault", "Save copy"),
            Rename => ("Rename or move", "Path inside your vault", "Move"),
            Trash => ("Move to Trash?", "", "Move to Trash"),
            Help => ("Keyboard shortcuts", "", ""),
            Menu => ("Actions", "", ""),
            Ex => ("Vim command", "w, wq, e, Ex, files, set novim", "Run"),
        };
        let header = row![
            text(title).font(BOLD).size(22),
            space::horizontal(),
            tool("close", "Close", Message::Cancel, false)
        ]
        .align_y(Center);
        let mut body = column![header].spacing(14);
        if !placeholder.is_empty() {
            body = body.push(
                text_input(placeholder, &self.query)
                    .id("query")
                    .padding(13)
                    .on_input(Message::Query),
            );
        }
        if self.error.is_some() {
            body = body.push(self.warning());
        }
        match panel {
            Search | Links | Files => {
                body = body.spacing(8);
                let hits = self.results();
                let total = hits.len();
                if hits.is_empty() {
                    body = body.push(text("No matching notes").color(MUTED).size(15));
                }
                let start = self.result.saturating_sub(3).min(total.saturating_sub(5));
                for (i, (path, line, excerpt)) in hits.into_iter().enumerate().skip(start).take(5) {
                    let active = i == self.result;
                    let mut item = column![text(short(&path, 54)).size(15).font(BOLD)].spacing(4);
                    if line != 0 {
                        item = item.push(
                            text(format!("Line {line}   {}", short(&excerpt, 53)))
                                .size(13)
                                .color(MUTED)
                                .wrapping(text::Wrapping::None),
                        );
                    }
                    body = body.push(
                        button(
                            row![icon("note", if active { BLUE } else { MUTED }), item]
                                .spacing(12)
                                .align_y(Center),
                        )
                        .padding([5, 12])
                        .width(Fill)
                        .style(tone(if active { Tone::Active } else { Tone::Plain }))
                        .on_press(Message::Select(path, line)),
                    );
                }
                let mut footer = row![
                    text("↑ ↓   Navigate      Return   Open      Esc   Close")
                        .size(13)
                        .color(MUTED),
                    space::horizontal(),
                    text(format!("{total} results")).size(13).color(MUTED)
                ]
                .align_y(Center);
                if total > 5 {
                    footer = footer
                        .push(tool("left", "Previous results", Message::MoveResult(-5), false))
                        .push(tool("right", "Next results", Message::MoveResult(5), false));
                }
                body = body.push(line()).push(footer);
            }
            Menu => {
                body = body.push(
                    row![
                        label("New note", Command("new"), Tone::Primary),
                        label("New folder", Command("folder"), Tone::Plain),
                        label("Open vault", Command("open"), Tone::Plain),
                        label("Refresh", Command("refresh"), Tone::Plain),
                    ]
                    .spacing(6),
                );
                if !self.book.prefs.note.is_empty() {
                    body = body
                        .push(line())
                        .push(text(self.book.prefs.note.as_str()).size(14).color(MUTED))
                        .push(row![
                            label("Find", Command("find"), Tone::Plain),
                            label("Save a copy", Prompt(Copy), Tone::Plain),
                            label("Rename or move", Prompt(Rename), Tone::Plain),
                            label("Move to Trash", Prompt(Trash), Tone::Plain),
                        ]);
                    #[cfg(target_os = "macos")]
                    {
                        body = body.push(label("Show in Finder", Command("reveal"), Tone::Plain));
                    }
                }
                body =
                    body.push(line())
                        .push(label("Keyboard shortcuts", Prompt(Help), Tone::Plain));
            }
            Help => {
                body = body.push(
                    text(if cfg!(target_os = "macos") {
                        "Use Command with these keys"
                    } else {
                        "Use Ctrl with these keys"
                    })
                    .color(MUTED),
                );
                for (key, action) in [
                    ("N / Shift N", "New note / folder"),
                    ("P / Shift F", "Quick open / Search vault"),
                    ("E / Shift B", "Edit or read / Backlinks"),
                    ("F / G", "Find in note / Find next"),
                    ("1 / 2", "Focus tree / editor"),
                    (",", "Toggle Vim mode"),
                ] {
                    body = body.push(row![
                        text(key).font(BOLD).width(140).color(BLUE),
                        text(action)
                    ]);
                }
                body = body.push(line()).push(text("Vim   ·   Space f f   Files     Space /   Search     Space e   Tree\nhjkl   Move     i   Insert     Esc   Normal     gf   Follow link")
                    .size(14).color(MUTED));
            }
            Trash => body = body.push(text(self.book.prefs.note.as_str())),
            _ => {}
        }
        if !accept.is_empty() {
            body = body.push(
                row![
                    space::horizontal(),
                    label("Cancel", Message::Cancel, Tone::Plain),
                    label(accept, Message::Submit, Tone::Primary)
                ]
                .spacing(8),
            );
        }
        container(scrollable(body))
            .padding(24)
            .max_width(610)
            .max_height(520)
            .width(Fill)
            .style(paper)
            .into()
    }
}
