use iced::widget::{svg, Text};
use iced::{Color, Element};

use crate::theme::Palette;

pub use iced_fonts::lucide;

pub fn icon<'a>(glyph: Text<'a>, size: f32) -> Text<'a> {
    glyph.size(size)
}

pub fn icon_colored<'a>(glyph: Text<'a>, size: f32, color: Color) -> Text<'a> {
    glyph.size(size).color(color)
}

pub fn source_icon<'a, Message: 'a>(
    source: &str,
    palette: Palette,
) -> Option<Element<'a, Message>> {
    // GitHub's mark is monochrome and must follow the theme; the other two
    // carry their own brand colors.
    let (bytes, tinted): (&'static [u8], bool) = match source {
        "hackernews" => (
            include_bytes!("../assets/source-icons/hackernews.svg"),
            false,
        ),
        "github" => (include_bytes!("../assets/source-icons/github.svg"), true),
        "huggingface" => (
            include_bytes!("../assets/source-icons/huggingface.svg"),
            false,
        ),
        _ => return None,
    };

    let widget = svg(svg::Handle::from_memory(bytes))
        .width(iced::Length::Fixed(14.0))
        .height(iced::Length::Fixed(14.0));

    Some(if tinted {
        widget
            .style(move |_, _| svg::Style {
                color: Some(palette.text),
            })
            .into()
    } else {
        widget.into()
    })
}
