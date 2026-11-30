use iced::widget::{button, column, container, row, scrollable, text, text_input, toggler, Space};
use iced::{Alignment, Border, Element, Length, Padding, Task};

use crate::client::ApiError;
use crate::icons;
use crate::opener;
use crate::platform::{self, LoginItemStatus};
use crate::style;
use crate::theme::{palette, DensityKey, Palette, ThemeKey};

pub const FEED_URL: &str = "https://signal.boringcode.dev";
pub const GITHUB_URL: &str = "https://github.com/boringcode-dev/boring-signal-desktop";
pub const DEVELOPER_URL: &str = "https://boringcode.dev";
pub const DEVELOPER_EMAIL: &str = "hi@boringcode.dev";

#[cfg(target_os = "macos")]
const TOP_PAD: u16 = crate::app::POINTER_H as u16;
#[cfg(not(target_os = "macos"))]
const TOP_PAD: u16 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Appearance,
    Reading,
    Sources,
}

#[derive(Debug, Clone)]
pub enum SettingsMsg {
    Close,
    SetTab(SettingsTab),
    InterestsChanged(String),
    SaveInterests,
    SetTheme(ThemeKey),
    SetDensity(DensityKey),
    SetArticlePreview(bool),
    SetMermaid(bool),
    SetBookmarks(bool),
    ToggleSourceEnabled(String),
    ToggleLoginItem(bool),
    LoginItemResult(Result<LoginItemStatus, String>),
    OpenLoginItems,
    OpenExternal(String),
    VersionLoaded(Result<String, ApiError>),
    Quit,
}

pub struct SettingsView {
    pub tab: SettingsTab,
    pub login: LoginItemStatus,
    pub version: Option<String>,
    pub interests: Vec<String>,
    pub interests_text: String,
    pub bookmarks_enabled: bool,
    pub article_preview: bool,
    pub mermaid: bool,
    pub sources: Vec<String>,
    pub enabled_sources: Vec<String>,
}

impl SettingsView {
    pub fn new() -> SettingsView {
        SettingsView {
            tab: SettingsTab::Appearance,
            login: LoginItemStatus {
                enabled: false,
                needs_approval: false,
            },
            version: None,
            interests: Vec::new(),
            interests_text: String::new(),
            bookmarks_enabled: true,
            article_preview: true,
            mermaid: true,
            sources: Vec::new(),
            enabled_sources: Vec::new(),
        }
    }

    pub fn update(&mut self, message: SettingsMsg) -> Task<SettingsMsg> {
        match message {
            SettingsMsg::Close => Task::none(),
            SettingsMsg::SetTab(tab) => {
                self.tab = tab;
                Task::none()
            }
            SettingsMsg::InterestsChanged(value) => {
                self.interests_text = value;
                Task::none()
            }
            SettingsMsg::SetArticlePreview(enabled) => {
                self.article_preview = enabled;
                Task::none()
            }
            SettingsMsg::SetMermaid(enabled) => {
                self.mermaid = enabled;
                Task::none()
            }
            SettingsMsg::SetBookmarks(enabled) => {
                self.bookmarks_enabled = enabled;
                Task::none()
            }
            SettingsMsg::ToggleSourceEnabled(source) => {
                crate::views::feed::toggle_enabled_source(
                    &mut self.enabled_sources,
                    &source,
                    &self.sources,
                );
                Task::none()
            }
            SettingsMsg::ToggleLoginItem(enabled) => Task::future(async move {
                SettingsMsg::LoginItemResult(
                    platform::set_login_item(enabled).map_err(|error| error.to_string()),
                )
            }),
            SettingsMsg::LoginItemResult(result) => {
                match result {
                    Ok(status) => self.login = status,
                    Err(error) => eprintln!("login item: {error}"),
                }
                Task::none()
            }
            SettingsMsg::OpenLoginItems => {
                platform::open_login_items_pane();
                Task::none()
            }
            SettingsMsg::VersionLoaded(result) => {
                match result {
                    Ok(version) => self.version = Some(version),
                    Err(error) => eprintln!("server version: {error}"),
                }
                Task::none()
            }
            SettingsMsg::OpenExternal(url) => {
                if let Err(error) = opener::open_external(&url) {
                    eprintln!("failed to open external URL: {error}");
                }
                Task::none()
            }
            SettingsMsg::SetTheme(_)
            | SettingsMsg::SetDensity(_)
            | SettingsMsg::SaveInterests
            | SettingsMsg::Quit => Task::none(),
        }
    }

    pub fn view(
        &self,
        theme: ThemeKey,
        density: DensityKey,
        system_dark: bool,
    ) -> Element<'_, SettingsMsg> {
        let palette = palette(crate::theme::resolve(theme, system_dark));

        let version = match &self.version {
            Some(server) => format!("{} · server {}", env!("CARGO_PKG_VERSION"), server),
            None => env!("CARGO_PKG_VERSION").to_string(),
        };

        let title = row![
            text("signal.")
                .font(crate::theme::display_font())
                .size(22)
                .color(palette.text),
            Space::new().width(Length::Fill),
            text(version).size(11).color(palette.muted),
            settings_icon_button(icons::lucide::x(), SettingsMsg::Close, palette),
        ]
        .spacing(style::GAP_SM)
        .align_y(Alignment::Center);

        let tabs = row![
            self.tab_button("Appearance", SettingsTab::Appearance, palette),
            self.tab_button("Reading", SettingsTab::Reading, palette),
            self.tab_button("Sources", SettingsTab::Sources, palette),
        ]
        .spacing(4);

        let panel: Element<'_, SettingsMsg> = match self.tab {
            SettingsTab::Appearance => self.appearance(theme, density, system_dark, palette),
            SettingsTab::Reading => self.reading(palette),
            SettingsTab::Sources => self.sources_panel(palette),
        };

        let footer = row![
            Space::new().width(Length::Fill),
            button(text("Quit signal.").size(12))
                .on_press(SettingsMsg::Quit)
                .padding([6, 10])
                .style(move |_, _| button::Style {
                    background: Some(palette.surface.into()),
                    text_color: palette.accent,
                    border: Border {
                        color: palette.border,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..button::Style::default()
                }),
        ];

        let content =
            column![title, tabs, scrollable(panel).height(Length::Fill), footer].spacing(10);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: f32::from(TOP_PAD),
                right: 14.0,
                bottom: 12.0,
                left: 14.0,
            })
            .style(move |_| container::Style {
                background: Some(palette.bg.into()),
                text_color: Some(palette.text),
                ..container::Style::default()
            })
            .into()
    }

    fn tab_button(
        &self,
        label: &'static str,
        tab: SettingsTab,
        palette: Palette,
    ) -> Element<'static, SettingsMsg> {
        let active = self.tab == tab;
        button(
            text(label)
                .size(10)
                .font(iced::Font::MONOSPACE)
                .color(if active {
                    palette.accent
                } else {
                    palette.muted
                }),
        )
        .on_press(SettingsMsg::SetTab(tab))
        .padding([7, 9])
        .style(move |_, _| button::Style {
            background: if active {
                Some(palette.accent_soft.into())
            } else {
                None
            },
            text_color: if active {
                palette.accent
            } else {
                palette.muted
            },
            border: Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: style::RADIUS_MD.into(),
            },
            ..button::Style::default()
        })
        .into()
    }

    fn appearance(
        &self,
        theme: ThemeKey,
        density: DensityKey,
        system_dark: bool,
        palette: Palette,
    ) -> Element<'_, SettingsMsg> {
        let mut grid = column![].spacing(6);
        let choices = theme_choices();
        for pair in choices.chunks(2) {
            let mut grid_row = row![].spacing(6);
            for (key, label, description) in pair {
                grid_row = grid_row.push(theme_tile(
                    *key,
                    theme == *key,
                    label,
                    description,
                    system_dark,
                    palette,
                ));
            }
            grid = grid.push(grid_row);
        }

        let density_row = row![
            text("Density").size(11).color(palette.muted),
            Space::new().width(Length::Fixed(8.0)),
            choice(
                "Comfortable",
                density == DensityKey::Comfortable,
                SettingsMsg::SetDensity(DensityKey::Comfortable),
                palette,
            ),
            choice(
                "Compact",
                density == DensityKey::Compact,
                SettingsMsg::SetDensity(DensityKey::Compact),
                palette,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        column![
            section_label("Theme", palette),
            grid,
            section_label("UI density", palette),
            density_row,
            self.startup(palette),
            self.about(palette),
        ]
        .spacing(8)
        .into()
    }

    fn reading(&self, palette: Palette) -> Element<'_, SettingsMsg> {
        column![
            toggle_row(
                "Preview articles in an article view",
                self.article_preview,
                SettingsMsg::SetArticlePreview,
                palette,
            ),
            toggle_row(
                "Render Mermaid diagrams",
                self.mermaid,
                SettingsMsg::SetMermaid,
                palette,
            ),
            toggle_row(
                "Save articles for later and show the Saved filter",
                self.bookmarks_enabled,
                SettingsMsg::SetBookmarks,
                palette,
            ),
            section_label("Interests", palette),
            text("Separated by commas. Powers the For you filter.")
                .size(11)
                .color(palette.muted),
            row![
                text_input("e.g. type systems, rust, compilers", &self.interests_text)
                    .on_input(SettingsMsg::InterestsChanged)
                    .on_submit(SettingsMsg::SaveInterests)
                    .padding(6)
                    .width(Length::Fill),
                button(text("Save").size(11).color(palette.accent))
                    .on_press(SettingsMsg::SaveInterests)
                    .padding([4, 8])
                    .style(move |_, _| button::Style {
                        background: None,
                        text_color: palette.accent,
                        ..button::Style::default()
                    }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(8)
        .into()
    }

    fn sources_panel(&self, palette: Palette) -> Element<'_, SettingsMsg> {
        if self.sources.is_empty() {
            return text("No sources reported yet.")
                .size(12)
                .color(palette.muted)
                .into();
        }

        let mut rows = column![].spacing(6);
        for source in &self.sources {
            let enabled = self.enabled_sources.is_empty() || self.enabled_sources.contains(source);
            let name = source.clone();
            rows = rows.push(
                row![
                    text(source).size(12).color(palette.text),
                    Space::new().width(Length::Fill),
                    toggler(enabled)
                        .on_toggle(move |_enabled| SettingsMsg::ToggleSourceEnabled(name.clone()))
                        .size(16),
                ]
                .align_y(Alignment::Center),
            );
        }

        column![
            section_label("Sources", palette),
            text("Choose which sources feed the All and For you views.")
                .size(11)
                .color(palette.muted),
            rows,
        ]
        .spacing(8)
        .into()
    }

    fn startup(&self, palette: Palette) -> Element<'_, SettingsMsg> {
        let mut block = column![
            section_label("Startup", palette),
            row![
                column![
                    text("Open on startup").size(12).color(palette.text),
                    text("Launch signal. when you log in.")
                        .size(11)
                        .color(palette.muted),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
                login_toggle(self.login.enabled),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(6);

        if self.login.needs_approval {
            block = block.push(
                row![
                    text("Approve signal. in System Settings → Login Items.")
                        .size(11)
                        .color(palette.muted),
                    button(text("Open").size(11))
                        .on_press(SettingsMsg::OpenLoginItems)
                        .padding([2, 6])
                        .style(move |_, _| button::Style {
                            background: None,
                            text_color: palette.accent,
                            ..button::Style::default()
                        }),
                ]
                .align_y(Alignment::Center),
            );
        }

        if !cfg!(target_os = "macos") {
            block = block.push(
                text("Login items are only supported on macOS.")
                    .size(11)
                    .color(palette.muted),
            );
        }

        block.into()
    }

    fn about(&self, palette: Palette) -> Element<'_, SettingsMsg> {
        column![
            section_label("About", palette),
            text("A tiny menu-bar reader for engineering and research signals.")
                .size(11)
                .color(palette.muted),
            link("signal.boringcode.dev", FEED_URL, palette),
            link("GitHub repository", GITHUB_URL, palette),
            link("boringcode.dev", DEVELOPER_URL, palette),
            text(DEVELOPER_EMAIL).size(11).color(palette.muted),
        ]
        .spacing(6)
        .into()
    }
}

fn settings_icon_button(
    glyph: iced::widget::Text<'static>,
    message: SettingsMsg,
    palette: Palette,
) -> Element<'static, SettingsMsg> {
    button(icons::icon(glyph, 14.0))
        .on_press(message)
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .padding([7.0, 7.0])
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

pub fn theme_choices() -> [(ThemeKey, &'static str, &'static str); 7] {
    [
        (
            ThemeKey::Auto,
            ThemeKey::Auto.label(),
            ThemeKey::Auto.description(),
        ),
        (
            ThemeKey::Ink,
            ThemeKey::Ink.label(),
            ThemeKey::Ink.description(),
        ),
        (
            ThemeKey::Paper,
            ThemeKey::Paper.label(),
            ThemeKey::Paper.description(),
        ),
        (
            ThemeKey::Sepia,
            ThemeKey::Sepia.label(),
            ThemeKey::Sepia.description(),
        ),
        (
            ThemeKey::Terminal,
            ThemeKey::Terminal.label(),
            ThemeKey::Terminal.description(),
        ),
        (
            ThemeKey::Glacier,
            ThemeKey::Glacier.label(),
            ThemeKey::Glacier.description(),
        ),
        (
            ThemeKey::Ember,
            ThemeKey::Ember.label(),
            ThemeKey::Ember.description(),
        ),
    ]
}

fn theme_tile(
    key: ThemeKey,
    active: bool,
    label: &'static str,
    description: &'static str,
    system_dark: bool,
    palette: Palette,
) -> Element<'static, SettingsMsg> {
    let swatch = crate::theme::palette(crate::theme::resolve(key, system_dark));

    let swatch_box = container(
        Space::new()
            .width(Length::Fixed(30.0))
            .height(Length::Fixed(22.0)),
    )
    .style(move |_| container::Style {
        background: Some(swatch.bg.into()),
        border: Border {
            color: swatch.accent,
            width: 1.0,
            radius: style::RADIUS_SM.into(),
        },
        ..container::Style::default()
    });

    button(
        row![
            swatch_box,
            column![
                text(label).size(11).color(palette.text),
                text(description).size(9).color(palette.muted),
            ]
            .spacing(1),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .on_press(SettingsMsg::SetTheme(key))
    .padding(10)
    .width(Length::FillPortion(1))
    .style(move |_, _| button::Style {
        background: Some(palette.surface.into()),
        text_color: palette.text,
        border: Border {
            color: if active {
                palette.accent
            } else {
                palette.border
            },
            width: if active { 2.0 } else { 1.0 },
            radius: 6.0.into(),
        },
        ..button::Style::default()
    })
    .into()
}

fn choice(
    label: &'static str,
    active: bool,
    message: SettingsMsg,
    palette: Palette,
) -> Element<'static, SettingsMsg> {
    button(
        text(label)
            .size(11)
            .color(if active { palette.bg } else { palette.muted }),
    )
    .on_press(message)
    .padding([3, 8])
    .style(move |_, _| button::Style {
        background: Some(
            if active {
                palette.accent
            } else {
                palette.surface
            }
            .into(),
        ),
        text_color: palette.text,
        border: Border {
            color: palette.border,
            width: 1.0,
            radius: 999.0.into(),
        },
        ..button::Style::default()
    })
    .into()
}

fn toggle_row(
    label: &'static str,
    value: bool,
    message: fn(bool) -> SettingsMsg,
    palette: Palette,
) -> Element<'static, SettingsMsg> {
    row![
        text(label).size(12).color(palette.text),
        Space::new().width(Length::Fill),
        toggler(value).on_toggle(message).size(16),
    ]
    .align_y(Alignment::Center)
    .into()
}

fn section_label(label: &'static str, palette: Palette) -> Element<'static, SettingsMsg> {
    text(label).size(12).color(palette.muted).into()
}

fn link<'a>(label: &'a str, url: &'a str, palette: Palette) -> Element<'a, SettingsMsg> {
    button(text(label).size(12))
        .on_press(SettingsMsg::OpenExternal(url.to_string()))
        .padding(0)
        .style(move |_, _| button::Style {
            background: None,
            text_color: palette.accent,
            ..button::Style::default()
        })
        .into()
}

fn login_toggle(enabled: bool) -> Element<'static, SettingsMsg> {
    if cfg!(target_os = "macos") {
        toggler(enabled)
            .on_toggle(SettingsMsg::ToggleLoginItem)
            .into()
    } else {
        toggler(enabled).into()
    }
}

pub fn parse_interests(raw: &str) -> Vec<String> {
    let mut interests: Vec<String> = Vec::new();
    for part in raw.split([',', '\n']) {
        let value = part.trim();
        if value.is_empty() {
            continue;
        }
        if interests
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(value))
        {
            continue;
        }
        interests.push(value.to_string());
        if interests.len() == 20 {
            break;
        }
    }
    interests
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_choices_list_all_seven_with_web_labels() {
        let choices = theme_choices();
        assert_eq!(choices.len(), 7);
        assert_eq!(choices[0], (ThemeKey::Auto, "Auto", "Follows device"));
        assert_eq!(choices[1], (ThemeKey::Ink, "Ink", "Dark"));
        assert_eq!(choices[6], (ThemeKey::Ember, "Ember", "Warm dark"));
    }

    #[test]
    fn parse_interests_trims_dedupes_and_caps() {
        assert_eq!(
            parse_interests("Type Systems, rust\n\nRUST\n types "),
            vec![
                "Type Systems".to_string(),
                "rust".to_string(),
                "types".to_string()
            ]
        );

        let raw = (0..25)
            .map(|index| format!("interest {index}"))
            .collect::<Vec<_>>()
            .join(", ");
        assert_eq!(parse_interests(&raw).len(), 20);
    }
}
