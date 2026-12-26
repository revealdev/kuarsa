//! Native rendering of sanitized CommonMark and GFM documents.
use crate::{appearance::*, App, Message};
use iced::widget::{
    button, container, image, operation, rich_text, row, scrollable, sensor, svg, text, Column, Row,
    Space,
};
use iced::{border, font, Alignment, Element, Fill, Font, Task};
use kuarsa::notebook::Notebook;
use kuarsa_markdown::{decode, local, Document, Element as Node};
use std::{io, path::PathBuf};

type View<'a> = Element<'a, Message>;

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    uri: String,
    wiki: bool,
}

#[derive(Debug, Clone)]
pub enum Input {
    Link(Link),
    Height(usize, f32),
    Browser,
}

pub struct Reader {
    doc: Document,
    root: PathBuf,
    note: String,
    heights: Vec<f32>,
    preview: Option<tempfile::TempDir>,
}

impl App {
    pub fn reader_input(&mut self, input: Input) -> io::Result<Task<Message>> {
        let Some(reader) = &mut self.reading else {
            return Ok(Task::none());
        };
        match input {
            Input::Height(i, height) => {
                if let Some(slot) = reader.heights.get_mut(i) {
                    *slot = height;
                }
            }
            Input::Browser => {
                let dir = tempfile::tempdir()?;
                let path = dir.path().join("Kuarsa.html");
                let html = reader.doc.browser_html(reader.root.clone(), reader.note.clone());
                std::fs::write(&path, html)?;
                open::that(path)?;
                reader.preview = Some(dir);
                self.panel = None;
            }
            Input::Link(Link { uri, wiki }) => {
                if let Some(fragment) = uri.strip_prefix('#') {
                    let anchor = decode(fragment);
                    let index = reader
                        .doc
                        .blocks
                        .iter()
                        .position(|n| n.contains_id(&anchor))
                        .unwrap_or(0);
                    let y = reader.heights[..index].iter().sum::<f32>() + 16.0 * index as f32;
                    return Ok(operation::scroll_to(
                        "article",
                        operation::AbsoluteOffset { x: 0., y },
                    ));
                }
                if wiki {
                    return self.handle(Message::Follow(decode(&uri)));
                }
                if uri.starts_with("https://")
                    || uri.starts_with("http://")
                    || uri.starts_with("mailto:")
                {
                    open::that(uri)?;
                } else if let Some(path) = local(&reader.root, &reader.note, &uri) {
                    let root = reader.root.canonicalize()?;
                    let relative = path
                        .strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                    if relative.to_ascii_lowercase().ends_with(".md") {
                        return self.handle(Message::Select(relative, 0));
                    }
                    return Err(io::Error::other("This link is not a Markdown note."));
                } else {
                    return Err(io::Error::other("Link is missing or outside this vault."));
                }
            }
        }
        Ok(Task::none())
    }
}

impl Reader {
    pub fn new(book: &Notebook) -> Self {
        let doc = Document::parse(&book.editor.content.text());
        Self {
            heights: vec![0.; doc.blocks.len()],
            doc,
            root: book.prefs.root.clone(),
            note: book.prefs.note.clone(),
            preview: None,
        }
    }

    pub fn view(&self) -> View<'_> {
        let mut body = Column::new().spacing(16).width(Fill).padding(6);
        for (i, block) in self.doc.blocks.iter().enumerate() {
            body = body.push(
                sensor(self.block(block))
                    .on_show(move |s| Message::Reader(Input::Height(i, s.height)))
                    .on_resize(move |s| Message::Reader(Input::Height(i, s.height)))
                    .anticipate(1_000_000),
            );
        }
        scrollable(body).id("article").height(Fill).into()
    }

    fn group<'a>(&'a self, nodes: &'a [Node], size: u16, style: Style) -> View<'a> {
        let mut body = Column::new().spacing(9).width(Fill);
        let mut spans = Vec::new();
        for node in nodes {
            let linked_image = node.tag == "a"
                && node.children.len() == 1
                && node.children[0].tag == "img";
            if linked_image || is_block(&node.tag) {
                if !spans.is_empty() {
                    body = body.push(paragraph(std::mem::take(&mut spans), size));
                }
                if linked_image {
                    let link = node.href.clone().map(|uri| {
                        Message::Reader(Input::Link(Link { uri, wiki: node.wiki }))
                    });
                    body = body.push(
                        button(self.block(&node.children[0]))
                            .style(tone(Tone::Plain))
                            .padding(0)
                            .on_press_maybe(link),
                    );
                } else {
                    body = body.push(self.block(node));
                }
            } else if !node.tag.is_empty() || !node.value.trim().is_empty() || !spans.is_empty() {
                inline(node, style.clone(), &mut spans);
            }
        }
        if !spans.is_empty() {
            body = body.push(paragraph(spans, size));
        }
        body.into()
    }

    fn block<'a>(&'a self, node: &'a Node) -> View<'a> {
        let plain = Style::default();
        match node.tag.as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let size = match node.tag.as_str() {
                    "h1" => 32,
                    "h2" => 25,
                    "h3" => 21,
                    "h4" => 19,
                    _ => 17,
                };
                self.group(
                    &node.children,
                    size,
                    Style {
                        bold: true,
                        ..plain
                    },
                )
            }
            "hr" => container(Space::new())
                .width(Fill)
                .height(1)
                .style(|_| surface(LINE, 0.))
                .into(),
            "pre" => container(
                scrollable(
                    text(node.text().trim_end_matches('\n').to_owned())
                        .font(Font::MONOSPACE)
                        .size(15)
                        .wrapping(text::Wrapping::None),
                )
                .direction(scrollable::Direction::Horizontal(Default::default())),
            )
            .width(Fill)
            .padding(16)
            .style(|_| surface(ICE, 9.))
            .into(),
            "blockquote" => container(self.group(&node.children, 17, plain))
                .padding(16)
                .width(Fill)
                .style(|_| surface(ICE, 9.))
                .into(),
            "ol" | "ul" => {
                let mut list = Column::new().spacing(8).width(Fill);
                for (i, item) in node.children.iter().filter(|n| n.tag == "li").enumerate() {
                    let marker = if node.tag == "ol" {
                        format!("{}.", node.start.saturating_add(i))
                    } else if item.children.iter().any(|n| n.tag == "input") {
                        String::new()
                    } else {
                        "•".into()
                    };
                    list = list.push(row![
                        text(marker).width(32).font(BOLD).color(BLUE).size(17),
                        self.group(&item.children, 17, Style::default())
                    ]);
                }
                list.into()
            }
            "table" => {
                let mut table = Column::new().width(Fill);
                for tr in node
                    .children
                    .iter()
                    .flat_map(|n| n.children.iter())
                    .filter(|n| n.tag == "tr")
                {
                    let mut cells = Row::new().width(Fill);
                    for cell in tr
                        .children
                        .iter()
                        .filter(|n| matches!(n.tag.as_str(), "th" | "td"))
                    {
                        let header = cell.tag == "th";
                        let align = match cell.align.as_str() {
                            "right" => Alignment::End,
                            "center" => Alignment::Center,
                            _ => Alignment::Start,
                        };
                        let mut spans = vec![];
                        inline(
                            cell,
                            Style {
                                bold: header,
                                ..Default::default()
                            },
                            &mut spans,
                        );
                        cells = cells.push(
                            container(paragraph(spans, 15))
                                .width(Fill)
                                .align_x(align)
                                .padding(10)
                                .style(move |_| {
                                    surface(if header { ICE } else { WHITE }, 0.)
                                        .border(border::rounded(0).width(1).color(LINE))
                                }),
                        );
                    }
                    table = table.push(cells);
                }
                table.into()
            }
            "img" => {
                let src = node.href.as_deref().unwrap_or("");
                if let Some(path) = local(&self.root, &self.note, src) {
                    if path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("svg"))
                    {
                        return svg(svg::Handle::from_path(path))
                            .width(Fill)
                            .height(280)
                            .into();
                    }
                    return image(image::Handle::from_path(path)).width(Fill).into();
                }
                let alt = if node.value.is_empty() {
                    "Open image"
                } else {
                    &node.value
                };
                let link = Link {
                    uri: src.into(),
                    wiki: false,
                };
                paragraph(
                    vec![text::Span::new(alt).link(link).color(BLUE).underline(true)],
                    16,
                )
            }
            "p" | "li" | "section" | "div" | "details" | "summary" | "article" | "figure"
            | "figcaption" | "address" => self.group(&node.children, 17, plain),
            _ => {
                let mut spans = vec![];
                inline(node, plain, &mut spans);
                paragraph(spans, 17)
            }
        }
    }
}

fn is_block(tag: &str) -> bool {
    matches!(
        tag,
        "p" | "blockquote"
            | "img"
            | "pre"
            | "ul"
            | "ol"
            | "table"
            | "div"
            | "li"
            | "hr"
            | "section"
            | "details"
            | "summary"
            | "article"
            | "figure"
            | "figcaption"
            | "address"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
    )
}

#[derive(Default, Clone)]
struct Style {
    bold: bool,
    italic: bool,
    code: bool,
    strike: bool,
    underline: bool,
    small: bool,
    link: Option<Link>,
}

fn inline<'a>(node: &'a Node, mut style: Style, spans: &mut Vec<text::Span<'a, Link>>) {
    let value = match node.tag.as_str() {
        "" => {
            if style.code {
                node.value.clone()
            } else {
                node.value.replace('\n', " ")
            }
        }
        "br" => "\n".into(),
        "input" if node.checked => "☑  ".into(),
        "input" => "☐  ".into(),
        "img" => node.value.clone(),
        tag => {
            match tag {
                "b" | "strong" => style.bold = true,
                "em" | "i" => style.italic = true,
                "code" | "kbd" | "samp" | "tt" => style.code = true,
                "del" | "s" | "strike" => style.strike = true,
                "u" | "ins" => style.underline = true,
                "small" | "sup" | "sub" => style.small = true,
                "a" => {
                    style.link = node.href.as_ref().map(|uri| Link {
                        uri: uri.clone(),
                        wiki: node.wiki,
                    })
                }
                _ => {}
            }
            for child in &node.children {
                inline(child, style.clone(), spans);
            }
            return;
        }
    };
    let mut font = if style.code {
        Font::MONOSPACE
    } else {
        Font::DEFAULT
    };
    if style.bold {
        font.weight = font::Weight::Bold;
    }
    if style.italic {
        font.style = font::Style::Italic;
    }
    let mut span = text::Span::new(value)
        .font(font)
        .strikethrough(style.strike)
        .underline(style.underline);
    if style.code {
        span = span.background(ICE).color(INK).padding(2);
    }
    if style.small {
        span = span.size(13);
    }
    if let Some(link) = style.link {
        span = span.link(link).color(BLUE);
    }
    spans.push(span);
}

fn paragraph(spans: Vec<text::Span<'_, Link>>, size: u16) -> View<'_> {
    rich_text(spans)
        .size(f32::from(size))
        .line_height(text::LineHeight::Relative(1.45))
        .on_link_click(|link| Message::Reader(Input::Link(link)))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_images_and_links_stay_inside_the_vault() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("vault");
        std::fs::create_dir_all(root.join("notes"))?;
        std::fs::write(root.join("blue sky.png"), b"sky")?;
        std::fs::write(temp.path().join("private.png"), b"private")?;
        let note = "notes/sea.md";
        assert!(local(&root, note, "../blue%20sky.png").is_some());
        assert!(local(&root, note, "%2E%2E/../private.png").is_none());
        let doc = Document::parse("![sky](../blue%20sky.png) ![outside](../../private.png)");
        let preview = doc.browser_html(root, note.into());
        assert!(preview.contains("data:image/png;base64,c2t5"));
        assert!(!preview.contains("cHJpdmF0ZQ=="));
        Ok(())
    }
}
