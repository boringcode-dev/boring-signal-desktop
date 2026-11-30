use iced::widget::{container, Space};
use iced::{Element, Length, Padding};

use crate::theme::Palette;

/// Metrics ported from the web app's CSS at a 16 px root.
pub const CONTROL_H: f32 = 35.0;
pub const GAP_XS: f32 = 4.0;
pub const GAP_SM: f32 = 7.2;
pub const GAP_MD: f32 = 8.8;
pub const GAP_LG: f32 = 12.8;

pub const RADIUS_SM: f32 = 5.1;
pub const RADIUS_MD: f32 = 8.8;
pub const RADIUS_LG: f32 = 10.0;
pub const PILL: f32 = 999.0;

pub const PAGE_PAD_X: f32 = 10.0;
pub const PAGE_PAD_BOTTOM: f32 = 9.0;

pub const CARD_PAD_TOP: f32 = 13.4;
pub const CARD_PAD_SIDE: f32 = 5.6;
pub const CARD_PAD_BOTTOM: f32 = 14.4;
pub const INDEX_COL: f32 = 37.6;
pub const CARD_GAP: f32 = 5.8;

pub const FONT_TITLE: f32 = 19.0;
pub const FONT_HEADING: f32 = 17.0;
pub const FONT_BODY: f32 = 14.0;
pub const FONT_BRIEF: f32 = 14.0;
pub const FONT_META: f32 = 11.5;
pub const FONT_MONO: f32 = 10.5;

pub fn page_padding(top: f32) -> Padding {
    Padding {
        top,
        right: PAGE_PAD_X,
        bottom: PAGE_PAD_BOTTOM,
        left: PAGE_PAD_X,
    }
}

pub fn hairline<'a, Message: 'a>(palette: Palette) -> Element<'a, Message> {
    container(Space::new().height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(palette.border.into()),
            ..container::Style::default()
        })
        .into()
}
