use iced::widget::{button, column, container, row, scrollable, text, text_input, toggler, Space};
use iced::{Alignment, Border, Element, Length, Padding, Task};

use crate::client::ApiError;
use crate::opener;
use crate::platform::{self, LoginItemStatus};
use crate::theme::{palette, DensityKey, Palette, ThemeKey};

pub const FEED_URL: &str = "https://signal.boringcode.dev";
pub const GITHUB_URL: &str = "https://github.com/boringcode-dev/boring-signal-desktop";
pub const DEVELOPER_URL: &str = "https://boringcode.dev";
pub const DEVELOPER_EMAIL: &str = "hi@boringcode.dev";

#[cfg(target_os = "macos")]
const TOP_PAD: u16 = crate::app::POINTER_H as u16;
#[cfg(not(target_os = "macos"))]
const TOP_PAD: u16 = 12;

#[derive(Debug, Clone)]
pub enum SettingsMsg {
    InterestsChanged(String),
    SaveInterests,
    SetTheme(ThemeKey),
    SetDensity(DensityKey),
    ToggleLoginItem(bool),
    LoginItemResult(Result<LoginItemStatus, String>),
    OpenLoginItems,
    OpenExternal(String),
    VersionLoaded(Result<String, ApiError>),
    Quit,
}

pub struct SettingsView {
    pub login: LoginItemStatus,
    pub version: Option<String>,
    pub interests: Vec<String>,
    pub interests_text: String,
}

impl SettingsView {
    pub fn new() -> SettingsView {
        SettingsView {
            login: LoginItemStatus {
                enabled: false,
                needs_approval: false,
            },
            version: None,
            interests: Vec::new(),
            interests_text: String::new(),
        }
    }

    pub fn update(&mut self, message: SettingsMsg) -> Task<SettingsMsg> {
        match message {
            SettingsMsg::ToggleLoginItem(enabled) => Task::future(async move {
                SettingsMsg::LoginItemResult(
                    platform::set_login_item(enabled).map_err(|error| error.to_string()),
                )
            }),
            SettingsMsg::SetTheme(_) | SettingsMsg::SetDensity(_) => Task::none(),
            SettingsMsg::SaveInterests => Task::none(),
            SettingsMsg::InterestsChanged(value) => {
                self.interests_text = value;
                Task::none()
            }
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
            SettingsMsg::Quit => Task::none(),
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
            text("signal.").size(22).color(palette.text),
            Space::new().width(Length::Fill),
            text(version).size(11).color(palette.muted),
        ]
        .align_y(Alignment::Center);

        let mut startup = column![row![
            column![
                text("Open on startup").size(13).color(palette.text),
                text("Launch signal. when you log in.")
                    .size(11)
                    .color(palette.muted),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            login_toggle(self.login.enabled),
        ]
        .align_y(Alignment::Center),]
        .spacing(6);

        if self.login.needs_approval {
            startup = startup.push(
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
            startup = startup.push(
                text("Login items are only supported on macOS.")
                    .size(11)
                    .color(palette.muted),
            );
        }

        let appearance = column![
            text("Appearance").size(13).color(palette.text),
            labeled_choices(
                "Theme",
                palette,
                vec![
                    (
                        "Light",
                        theme == ThemeKey::Paper,
                        SettingsMsg::SetTheme(ThemeKey::Paper),
                    ),
                    (
                        "Dark",
                        theme == ThemeKey::Ink,
                        SettingsMsg::SetTheme(ThemeKey::Ink),
                    ),
                ],
            ),
            labeled_choices(
                "Density",
                palette,
                vec![
                    (
                        "Comfortable",
                        density == DensityKey::Comfortable,
                        SettingsMsg::SetDensity(DensityKey::Comfortable),
                    ),
                    (
                        "Compact",
                        density == DensityKey::Compact,
                        SettingsMsg::SetDensity(DensityKey::Compact),
                    ),
                ],
            ),
        ]
        .spacing(6);

        let personalization = column![
            text("Personalization").size(13).color(palette.text),
            text("Interests, separated by commas. Powers the For you filter.")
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
        .spacing(6);

        let about = column![
            text("About").size(13).color(palette.text),
            text("A tiny menu-bar reader for engineering and research signals.")
                .size(11)
                .color(palette.muted),
            link("signal.boringcode.dev", FEED_URL, palette),
            link("GitHub repository", GITHUB_URL, palette),
            link("boringcode.dev", DEVELOPER_URL, palette),
            text(DEVELOPER_EMAIL).size(11).color(palette.muted),
        ]
        .spacing(6);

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

        let content = column![
            title,
            section(startup, palette),
            section(appearance, palette),
            section(personalization, palette),
            section(about, palette),
            footer
        ]
        .spacing(12);

        container(scrollable(content))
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
}

fn section<'a>(
    content: impl Into<Element<'a, SettingsMsg>>,
    palette: Palette,
) -> Element<'a, SettingsMsg> {
    container(content)
        .width(Length::Fill)
        .padding(10)
        .style(move |_| container::Style {
            background: Some(palette.surface.into()),
            border: Border {
                color: palette.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        })
        .into()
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

fn labeled_choices<'a>(
    label: &'a str,
    palette: Palette,
    options: Vec<(&'a str, bool, SettingsMsg)>,
) -> Element<'a, SettingsMsg> {
    let mut choices = row![
        text(label).size(11).color(palette.muted),
        Space::new().width(Length::Fixed(8.0)),
    ]
    .align_y(Alignment::Center);

    for (name, active, message) in options {
        choices = choices.push(choice(name, active, message, palette));
    }

    choices.into()
}

fn choice<'a>(
    label: &'a str,
    active: bool,
    message: SettingsMsg,
    palette: Palette,
) -> Element<'a, SettingsMsg> {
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

#[cfg(test)]
mod tests {
    use super::*;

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
