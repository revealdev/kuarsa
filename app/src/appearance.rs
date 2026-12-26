use iced::advanced::text::highlighter::{Format, Highlighter};
use iced::widget::{button, container, svg};
use iced::{border, color, font, theme::Palette, Color, Font, Shadow, Theme, Vector};
use std::ops::Range;

pub const NAVY: Color = color!(0x102349);
pub const HOVER: Color = color!(0x203d70);
pub const SKY: Color = color!(0x9bcaff);
pub const PALE: Color = color!(0xd4e5ff);
pub const BLUE: Color = color!(0x245fdc);
pub const ICE: Color = color!(0xeff5ff);
pub const INK: Color = color!(0x172f56);
pub const MUTED: Color = color!(0x52698e);
pub const LINE: Color = color!(0xd7e4f7);
pub const WHITE: Color = Color::WHITE;
pub const BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..Font::DEFAULT
};

pub fn theme(_: &crate::App) -> Theme {
    Theme::custom(
        "Blue hour",
        Palette {
            background: ICE,
            text: INK,
            primary: BLUE,
            ..Palette::LIGHT
        },
    )
}

pub fn surface(bg: Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(bg.into()),
        border: border::rounded(radius),
        ..Default::default()
    }
}

pub fn paper(_: &Theme) -> container::Style {
    container::Style {
        border: border::rounded(15).width(1).color(LINE),
        shadow: Shadow {
            color: Color::from_rgba8(24, 62, 134, 0.08),
            offset: Vector::new(0.0, 5.0),
            blur_radius: 20.0,
        },
        ..surface(WHITE, 15.0)
    }
}

#[derive(Clone, Copy)]
pub enum Tone {
    Plain,
    Active,
    Sidebar,
    Selected,
    Primary,
    Search,
}

pub fn tone(kind: Tone) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, fg) = match kind {
            Tone::Plain if hover => (ICE, BLUE),
            Tone::Plain => (Color::TRANSPARENT, MUTED),
            Tone::Active => (color!(0xdfeaff), BLUE),
            Tone::Sidebar if hover => (HOVER, WHITE),
            Tone::Sidebar => (Color::TRANSPARENT, PALE),
            Tone::Search => (if hover { HOVER } else { color!(0x1a3462) }, PALE),
            Tone::Selected => (color!(0x295fd0), WHITE),
            Tone::Primary => (if hover { color!(0x194cbe) } else { BLUE }, WHITE),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: border::rounded(8),
            ..Default::default()
        }
    }
}

pub fn icon(name: &str, color: Color) -> iced::widget::Svg<'static> {
    let path = match name {
        "search" => "M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0zM15 15l6 6",
        "new" => "M12 5v14M5 12h14",
        "folder" => {
            "M2 6a2 2 0 0 1 2-2h5l3 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2zM3 10h18"
        }
        "note" => "M5 2h9l5 5v15H5zM14 2v6h5M9 12h6M9 16h4",
        "sidebar" => "M3 4h18v16H3zM9 4v16",
        "left" => "M15 5l-7 7 7 7",
        "right" => "M9 5l7 7-7 7",
        "down" => "M5 9l7 7 7-7",
        "book" => "M12 6Q8 3 2 5v14q6-2 10 1 4-3 10-1V5q-6-2-10 1v14",
        "pen" => "M4 16L17 3l4 4-13 13-5 1zM14 6l4 4",
        "links" => "M9 8l3-3a5 5 0 0 1 7 7l-3 3M15 16l-3 3a5 5 0 1 1-7-7l3-3M8 16l8-8",
        "check" => "M4 12l5 5L20 6",
        "help" => "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0zM9 9a3 3 0 1 1 4 3q-1 1-1 2M12 17h.1",
        "close" => "M6 6l12 12M18 6L6 18",
        "more" => "M5 12h.5M12 12h.5M19 12h.5",
        _ => "",
    };
    let svg_text = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" fill="none" stroke="rgb({},{},{})" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
        (color.r * 255.) as u8,
        (color.g * 255.) as u8,
        (color.b * 255.) as u8,
        if name == "more" { 3.2 } else { 1.8 }
    );
    svg(svg::Handle::from_memory(svg_text.into_bytes()))
        .width(17)
        .height(17)
}

pub struct Syntax(usize);

impl Highlighter for Syntax {
    type Settings = ();
    type Highlight = Format<Font>;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Format<Font>)>;

    fn new(_: &()) -> Self {
        Self(0)
    }
    fn update(&mut self, _: &()) {
        self.0 = 0;
    }
    fn current_line(&self) -> usize {
        self.0
    }
    fn change_line(&mut self, line: usize) {
        self.0 = line;
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.0 += 1;
        let mut spans = Vec::new();
        let mut mark = |range, color, font| {
            spans.push((
                range,
                Format {
                    color: Some(color),
                    font,
                },
            ));
        };
        if line.starts_with('#') {
            let n = line.bytes().take_while(|&c| c == b'#').count();
            mark(0..n, color!(0x6697ed), Some(BOLD));
            if n < line.len() {
                mark(n..line.len(), if n == 1 { INK } else { BLUE }, Some(BOLD));
            }
        } else {
            if line.starts_with("- ") || line.starts_with("> ") {
                mark(0..1, BLUE, Some(BOLD));
            }
            for (start, end, _) in kuarsa::editor::links(line) {
                mark(start..end, BLUE, Some(BOLD));
            }
        }
        spans.into_iter()
    }
}
