use std::collections::HashMap;

use iced::widget::image::Handle;
use iced::widget::{button, column, container, image, row, scrollable, text};
use iced::{Alignment, Border, Element, Font, Length, Padding, Task};
use url::Url;

use crate::client::{Api, ApiError, Block, BlockKind, PreviewResponse, Segment};
use crate::icons;
use crate::opener;
use crate::style;
use crate::theme::{palette, Palette, ThemeKey};

#[cfg(target_os = "macos")]
const TOP_PAD: u16 = crate::app::POINTER_H as u16;
#[cfg(not(target_os = "macos"))]
const TOP_PAD: u16 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewStatus {
    Loading,
    Ready,
    Failed,
}

#[derive(Debug, Clone)]
pub enum ImageStatus {
    Loading,
    Loaded(Handle),
    Failed,
}

#[derive(Debug, Clone)]
pub enum PreviewMsg {
    Loaded(Result<PreviewResponse, ApiError>),
    Close,
    OpenExternal(String),
    ImageLoaded(String, Result<Handle, String>),
    ToggleBookmark(String),
}

pub struct PreviewState {
    pub api: Api,
    pub response: Option<PreviewResponse>,
    pub status: PreviewStatus,
    pub images: HashMap<String, ImageStatus>,
    pub bookmarked: bool,
    error: Option<String>,
}

impl PreviewState {
    pub fn new(api: Api) -> PreviewState {
        PreviewState {
            api,
            response: None,
            status: PreviewStatus::Loading,
            images: HashMap::new(),
            bookmarked: false,
            error: None,
        }
    }

    pub fn open(&mut self, url: String) -> Task<PreviewMsg> {
        self.status = PreviewStatus::Loading;
        self.response = None;
        self.images.clear();
        self.error = None;
        self.api.preview(&url).map(PreviewMsg::Loaded)
    }

    pub fn update(&mut self, message: PreviewMsg) -> Task<PreviewMsg> {
        match message {
            PreviewMsg::Loaded(Ok(response)) => {
                self.status = PreviewStatus::Ready;
                let srcs: Vec<String> = response
                    .blocks
                    .iter()
                    .filter(|block| block.kind == BlockKind::Image)
                    .filter_map(|block| block.src.clone())
                    .filter(|src| !self.images.contains_key(src))
                    .collect();
                let mut tasks = Vec::new();
                for src in srcs {
                    self.images.insert(src.clone(), ImageStatus::Loading);
                    let api = self.api.clone();
                    let key = src.clone();
                    tasks.push(api.image(&src).map(move |result| {
                        PreviewMsg::ImageLoaded(
                            key.clone(),
                            result
                                .map(Handle::from_bytes)
                                .map_err(|error| error.to_string()),
                        )
                    }));
                }
                self.response = Some(response);
                Task::batch(tasks)
            }
            PreviewMsg::Loaded(Err(error)) => {
                self.status = PreviewStatus::Failed;
                self.response = None;
                self.error = Some(error.to_string());
                Task::none()
            }
            PreviewMsg::ImageLoaded(src, result) => {
                let status = match result {
                    Ok(handle) => ImageStatus::Loaded(handle),
                    Err(_) => ImageStatus::Failed,
                };
                self.images.insert(src, status);
                Task::none()
            }
            PreviewMsg::OpenExternal(url) => {
                if let Err(error) = opener::open_external(&url) {
                    eprintln!("failed to open external URL: {error}");
                }
                Task::none()
            }
            PreviewMsg::Close | PreviewMsg::ToggleBookmark(_) => Task::none(),
        }
    }

    pub fn view(
        &self,
        theme: ThemeKey,
        system_dark: bool,
        mermaid_enabled: bool,
    ) -> Element<'_, PreviewMsg> {
        let palette = palette(crate::theme::resolve(theme, system_dark));

        let header = row![icon_button(icons::lucide::x(), PreviewMsg::Close, palette)]
            .spacing(style::GAP_SM);

        let body: Element<'_, PreviewMsg> = match self.status {
            PreviewStatus::Loading => text("Loading…").color(palette.muted).into(),
            PreviewStatus::Failed => text(
                self.error
                    .as_deref()
                    .unwrap_or("Couldn't load this preview."),
            )
            .color(palette.muted)
            .into(),
            PreviewStatus::Ready => {
                let Some(response) = &self.response else {
                    return container(text("Loading…")).into();
                };
                match &response.reason {
                    Some(reason) => text(reason_message(reason)).color(palette.muted).into(),
                    None => self.article(response, palette, mermaid_enabled),
                }
            }
        };

        container(column![header, scrollable(body).height(Length::Fill)].spacing(style::GAP_MD))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(style::page_padding(f32::from(TOP_PAD)))
            .style(move |_| container::Style {
                background: Some(palette.bg.into()),
                text_color: Some(palette.text),
                ..container::Style::default()
            })
            .into()
    }

    fn article<'a>(
        &'a self,
        response: &'a PreviewResponse,
        palette: Palette,
        mermaid_enabled: bool,
    ) -> Element<'a, PreviewMsg> {
        let mut article = column![].spacing(style::GAP_LG);

        if let Some(title) = &response.title {
            article = article.push(
                text(title)
                    .size(21)
                    .font(crate::theme::display_font())
                    .color(palette.text),
            );
        }

        let byline = byline_line(
            response.byline.as_deref(),
            response.published_at.as_deref(),
            response.reading_minutes,
        );
        if !byline.is_empty() {
            article = article.push(
                text(byline)
                    .size(style::FONT_META + 0.5)
                    .color(palette.muted),
            );
        }

        if let Some(site) = response.site_name.as_deref() {
            article = article.push(text(site).size(style::FONT_META + 0.5).color(palette.muted));
        }

        if is_http(&response.url) {
            let saved = self.bookmarked;
            article = article.push(
                row![
                    button(text("Open in browser").size(12).color(palette.accent))
                        .on_press(PreviewMsg::OpenExternal(response.url.clone()))
                        .padding([6, 10])
                        .style(move |_, status| {
                            let hovered =
                                matches!(status, button::Status::Hovered | button::Status::Pressed);
                            button::Style {
                                background: Some(
                                    if hovered {
                                        palette.surface_raised
                                    } else {
                                        palette.surface
                                    }
                                    .into(),
                                ),
                                text_color: palette.accent,
                                border: Border {
                                    color: palette.border,
                                    width: 1.0,
                                    radius: style::RADIUS_MD.into(),
                                },
                                ..button::Style::default()
                            }
                        }),
                    tinted_icon_button(
                        icons::lucide::bookmark(),
                        PreviewMsg::ToggleBookmark(response.url.clone()),
                        if saved { palette.accent } else { palette.muted },
                        palette,
                    ),
                ]
                .spacing(style::GAP_XS)
                .align_y(Alignment::Center),
            );
        }

        for block in &response.blocks {
            if let Some(element) = block_element(block, &self.images, palette, mermaid_enabled) {
                article = article.push(element);
            }
        }

        article.into()
    }
}

fn icon_button<'a>(
    glyph: iced::widget::Text<'a>,
    message: PreviewMsg,
    palette: Palette,
) -> Element<'a, PreviewMsg> {
    button(icons::icon(glyph, 15.0))
        .on_press(message)
        .width(Length::Fixed(style::CONTROL_H))
        .height(Length::Fixed(style::CONTROL_H))
        .padding([10.0, 10.0])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered {
                    Some(palette.accent_soft.into())
                } else {
                    None
                },
                text_color: if hovered { palette.text } else { palette.muted },
                border: Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: style::PILL.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}

fn tinted_icon_button<'a>(
    glyph: iced::widget::Text<'a>,
    message: PreviewMsg,
    tint: iced::Color,
    palette: Palette,
) -> Element<'a, PreviewMsg> {
    button(icons::icon_colored(glyph, 15.0, tint))
        .on_press(message)
        .width(Length::Fixed(style::CONTROL_H))
        .height(Length::Fixed(style::CONTROL_H))
        .padding([10.0, 10.0])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if hovered {
                    Some(palette.accent_soft.into())
                } else {
                    None
                },
                text_color: tint,
                border: Border {
                    color: iced::Color::TRANSPARENT,
                    width: 0.0,
                    radius: style::PILL.into(),
                },
                ..button::Style::default()
            }
        })
        .into()
}

pub fn is_mermaid(block: &Block) -> bool {
    block.kind == BlockKind::Code
        && block
            .language
            .as_deref()
            .map(|language| language.eq_ignore_ascii_case("mermaid"))
            .unwrap_or(false)
}

pub fn mermaid_fallback_text() -> &'static str {
    "mermaid diagram (rendered on the web)"
}

pub fn reason_message(reason: &str) -> &'static str {
    match reason {
        "rate_limited" => "signal. is rate-limited right now — try again shortly.",
        "no_content" => "No readable content for this article.",
        "invalid_url" => "That link can't be previewed.",
        "timeout" => "The preview timed out.",
        _ => "Couldn't load this preview.",
    }
}

pub fn byline_line(
    byline: Option<&str>,
    published_at: Option<&str>,
    minutes: Option<u32>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(byline) = byline {
        parts.push(byline.to_string());
    }
    if let Some(published_at) = published_at {
        parts.push(short_date(published_at));
    }
    if let Some(minutes) = minutes {
        parts.push(format!("{minutes} min read"));
    }
    parts.join(" · ")
}

fn short_date(value: &str) -> String {
    match value.split_once('T') {
        Some((date, _)) => date.to_string(),
        None => value.to_string(),
    }
}

fn is_http(url: &str) -> bool {
    Url::parse(url)
        .map(|url| matches!(url.scheme(), "http" | "https"))
        .unwrap_or(false)
}

pub fn segment_elements<'a>(segments: &'a [Segment], palette: Palette) -> Element<'a, PreviewMsg> {
    let mut content = row![].spacing(0);

    for segment in segments {
        let mut span = text(&segment.text)
            .size(style::FONT_BODY)
            .color(palette.text);
        if segment.code == Some(true) {
            span = span.font(Font::MONOSPACE).color(palette.accent);
        } else if segment.strong == Some(true) {
            span = span.font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::DEFAULT
            });
        } else if segment.em == Some(true) {
            span = span.font(Font {
                style: iced::font::Style::Italic,
                ..Font::DEFAULT
            });
        }

        if let Some(href) = segment.href.as_deref().filter(|href| is_http(href)) {
            content = content.push(
                button(span)
                    .on_press(PreviewMsg::OpenExternal(href.to_string()))
                    .padding(0)
                    .style(move |_, _| button::Style {
                        background: None,
                        text_color: palette.accent,
                        ..button::Style::default()
                    }),
            );
        } else {
            content = content.push(span);
        }
    }

    content.wrap().into()
}

pub fn block_element<'a>(
    block: &'a Block,
    images: &'a HashMap<String, ImageStatus>,
    palette: Palette,
    mermaid_enabled: bool,
) -> Option<Element<'a, PreviewMsg>> {
    let rich = if block.segments.is_empty() {
        None
    } else {
        Some(segment_elements(&block.segments, palette))
    };

    let element: Element<'a, PreviewMsg> = match block.kind {
        BlockKind::Unknown => return None,
        BlockKind::Heading => text(block.text.as_deref().unwrap_or(""))
            .size(style::FONT_HEADING)
            .font(crate::theme::display_font())
            .color(palette.text)
            .into(),
        BlockKind::Paragraph => rich.unwrap_or_else(|| {
            text(block.text.as_deref().unwrap_or(""))
                .size(style::FONT_BODY)
                .color(palette.text)
                .into()
        }),
        BlockKind::List => rich.unwrap_or_else(|| {
            text(block.text.as_deref().unwrap_or(""))
                .size(style::FONT_BODY)
                .color(palette.text)
                .into()
        }),
        BlockKind::Quote => {
            let body: Element<'a, PreviewMsg> = rich.unwrap_or_else(|| {
                text(block.text.as_deref().unwrap_or(""))
                    .size(style::FONT_BODY)
                    .color(palette.muted)
                    .into()
            });
            container(body)
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 10.0,
                })
                .style(move |_| container::Style {
                    border: Border {
                        color: palette.border_strong,
                        width: 2.0,
                        radius: 0.0.into(),
                    },
                    ..container::Style::default()
                })
                .into()
        }
        BlockKind::Code if is_mermaid(block) && mermaid_enabled => {
            let mut fallback = column![].spacing(4);
            if !block.text.as_deref().unwrap_or("").trim().is_empty() {
                fallback = fallback.push(
                    text(block.text.as_deref().unwrap_or(""))
                        .font(Font::MONOSPACE)
                        .size(11)
                        .color(palette.muted),
                );
            }
            fallback = fallback.push(
                text(mermaid_fallback_text())
                    .size(10)
                    .color(palette.warning),
            );
            container(fallback)
                .padding(8)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(palette.surface.into()),
                    border: Border {
                        color: palette.border,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..container::Style::default()
                })
                .into()
        }
        BlockKind::Code => container(
            text(block.text.as_deref().unwrap_or(""))
                .font(Font::MONOSPACE)
                .size(11)
                .color(palette.text),
        )
        .padding(8)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(palette.surface.into()),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: style::RADIUS_LG.into(),
            },
            ..container::Style::default()
        })
        .into(),
        BlockKind::Image => {
            let mut body = column![].spacing(4);
            match block.src.as_deref().and_then(|src| images.get(src)) {
                Some(ImageStatus::Loaded(handle)) => {
                    body = body.push(image(handle.clone()).width(Length::Fill));
                }
                Some(ImageStatus::Failed) | Some(ImageStatus::Loading) | None => {
                    body = body.push(
                        text(block.alt.as_deref().unwrap_or("Image"))
                            .size(12)
                            .color(palette.muted),
                    );
                }
            }
            if let Some(caption) = &block.caption {
                body = body.push(text(caption).size(11).color(palette.muted));
            }
            body.into()
        }
        BlockKind::Table => {
            let mut table = column![].spacing(4);
            if !block.header.is_empty() {
                table = table.push(table_row(&block.header, palette));
            }
            for row_cells in &block.rows {
                table = table.push(table_row(row_cells, palette));
            }
            container(table)
                .padding(8)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(palette.surface.into()),
                    border: Border {
                        color: palette.border,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..container::Style::default()
                })
                .into()
        }
    };

    Some(element)
}

fn table_row<'a>(cells: &'a [String], palette: Palette) -> Element<'a, PreviewMsg> {
    let mut cells_row = row![].spacing(10);
    for cell in cells {
        cells_row = cells_row.push(
            text(cell)
                .size(12)
                .color(palette.text)
                .width(Length::FillPortion(1)),
        );
    }
    cells_row.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeKey;
    use std::collections::HashMap;

    fn block(kind: BlockKind) -> Block {
        Block {
            kind,
            text: Some("text".to_string()),
            segments: Vec::new(),
            language: None,
            src: None,
            alt: None,
            caption: None,
            width: None,
            height: None,
            header: Vec::new(),
            rows: Vec::new(),
        }
    }

    #[test]
    fn reason_message_covers_all_reasons() {
        let reasons = [
            "rate_limited",
            "no_content",
            "invalid_url",
            "timeout",
            "unexpected",
        ];
        let messages: Vec<&str> = reasons
            .iter()
            .map(|reason| reason_message(reason))
            .collect();
        assert!(messages.iter().all(|message| !message.is_empty()));
        for (index, message) in messages.iter().enumerate() {
            for other in messages.iter().skip(index + 1) {
                assert_ne!(message, other);
            }
        }
        assert_eq!(reason_message("banana"), reason_message("unexpected"));
    }

    #[test]
    fn mermaid_fences_are_detected_case_insensitively() {
        let mut code = block(BlockKind::Code);
        code.language = Some("mermaid".to_string());
        assert!(is_mermaid(&code));

        code.language = Some("Mermaid".to_string());
        assert!(is_mermaid(&code));

        code.language = Some("rust".to_string());
        assert!(!is_mermaid(&code));

        assert!(!is_mermaid(&block(BlockKind::Paragraph)));
        assert_eq!(
            mermaid_fallback_text(),
            "mermaid diagram (rendered on the web)"
        );
    }

    #[test]
    fn block_element_unknown_is_none() {
        let images = HashMap::new();
        let palette = crate::theme::palette(ThemeKey::Paper);

        assert!(block_element(&block(BlockKind::Unknown), &images, palette, true).is_none());
        for kind in [
            BlockKind::Heading,
            BlockKind::Paragraph,
            BlockKind::List,
            BlockKind::Quote,
            BlockKind::Code,
            BlockKind::Image,
            BlockKind::Table,
        ] {
            assert!(block_element(&block(kind), &images, palette, true).is_some());
        }
    }

    #[test]
    fn byline_line_joins_present_parts() {
        assert_eq!(
            byline_line(Some("Jane"), Some("2026-11-30"), Some(4)),
            "Jane · 2026-11-30 · 4 min read"
        );
        assert_eq!(byline_line(None, None, None), "");
        assert_eq!(byline_line(None, Some("2026-11-30"), None), "2026-11-30");
        assert_eq!(
            byline_line(None, Some("2026-11-29T00:00:00.000Z"), None),
            "2026-11-29"
        );
    }
}
