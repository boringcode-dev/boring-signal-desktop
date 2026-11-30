use iced::keyboard;
use iced::window::{self, Event as WindowEvent, Id as WindowId, Mode};
use iced::{Element, Subscription, Task};
use tray_icon::TrayIcon;

use crate::client::Api;
use crate::platform;
use crate::position;
use crate::single_instance::{self, InstanceError, InstanceGuard};
use crate::state::AppState;
use crate::store::Store;
use crate::tray;
use crate::views::feed::{Feed, FeedMsg};
use crate::views::preview::{PreviewMsg, PreviewState};
use crate::views::settings::{SettingsMsg, SettingsView};

#[cfg(target_os = "macos")]
pub const POPOVER_H: f64 = 650.0;
#[cfg(not(target_os = "macos"))]
pub const POPOVER_H: f64 = 640.0;
pub const POPOVER_W: f64 = 420.0;
#[cfg(target_os = "macos")]
pub const SETTINGS_H: f64 = 320.0;
#[cfg(not(target_os = "macos"))]
pub const SETTINGS_H: f64 = 310.0;
pub const POINTER_H: f64 = 10.0;
#[cfg(target_os = "macos")]
pub const CORNER_RADIUS: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Feed,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowState {
    pub view: View,
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowAction {
    Show(View),
    Hide,
}

#[derive(Clone, Debug)]
pub enum Message {
    Show,
    ExternalShow,
    ToggleSettings,
    Feed(FeedMsg),
    Preview(PreviewMsg),
    Settings(SettingsMsg),
    Key(keyboard::Event),
    SystemTheme(iced::theme::Mode),
    Window(WindowId, WindowEvent),
    MaskApplied(Result<(), String>),
}

pub struct App {
    pub window: WindowState,
    pub window_action: Option<WindowAction>,
    pub api: Api,
    pub freshness: AppState,
    pub system_dark: bool,
    pub feed: Feed,
    pub preview: Option<PreviewState>,
    pub settings: SettingsView,
    blur_hidden_at: Option<std::time::Instant>,
    window_id: Option<WindowId>,
    tray: Option<TrayIcon>,
    _guard: Option<InstanceGuard>,
}

impl App {
    pub fn new() -> (App, Task<Message>) {
        #[cfg(target_os = "macos")]
        crate::macos::set_accessory_policy();

        if let Err(error) = platform::migrate_launch_agent() {
            eprintln!("launch-agent migration: {error}");
        }

        let guard = match single_instance::acquire() {
            Ok(guard) => Some(guard),
            Err(InstanceError::AlreadyRunning) => std::process::exit(0),
            Err(error) => {
                eprintln!("single-instance guard failed: {error}");
                None
            }
        };

        let sender = crate::wake_channel();
        if let Some(guard) = &guard {
            single_instance::spawn_show_receiver(guard, sender.clone());
        }

        let tray = match tray::init(sender) {
            Ok(tray) => Some(tray),
            Err(error) => {
                eprintln!("tray icon failed: {error}");
                std::process::exit(1);
            }
        };

        let base = Api::base_url();
        let api = Api::new(base.clone());
        let store = match Store::new() {
            Ok(store) => store,
            Err(error) => {
                eprintln!("state store unavailable: {error}");
                Store::at(std::env::temp_dir().join("boring-signal-state.json"))
            }
        };
        let stored = store.load();
        let mut settings = SettingsView::new();
        settings.interests = stored.interests.clone();
        settings.interests_text = stored.interests.join(", ");
        let mut feed = Feed::new(
            api.clone(),
            store,
            stored.theme,
            stored.density,
            crate::views::feed::filter_seed(&stored),
        );
        let initial = Task::batch([
            feed.update(FeedMsg::Refresh).map(Message::Feed),
            iced::system::theme().map(Message::SystemTheme),
        ]);

        let app = App {
            window: WindowState {
                view: View::Feed,
                visible: false,
            },
            window_action: None,
            api,
            freshness: AppState::new(base),
            system_dark: false,
            feed,
            preview: None,
            settings,
            blur_hidden_at: None,
            window_id: None,
            tray,
            _guard: guard,
        };
        (app, initial)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::window::events().map(|(id, event)| Message::Window(id, event)),
            iced::system::theme_changes().map(Message::SystemTheme),
            Subscription::run(crate::wake_stream),
            iced::keyboard::listen().map(Message::Key),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let mut extra = Task::none();

        match message {
            Message::Feed(FeedMsg::OpenSettings) => {
                return self.show_settings();
            }
            Message::Feed(FeedMsg::OpenPreview(url)) => {
                if !self.feed.article_preview {
                    return self
                        .feed
                        .update(FeedMsg::OpenExternal(url))
                        .map(Message::Feed);
                }
                let record = self
                    .feed
                    .update(FeedMsg::OpenPreview(url.clone()))
                    .map(Message::Feed);
                let preview = self.open_preview(url);
                return Task::batch([record, preview]);
            }
            Message::Feed(feed_message) => {
                return self.feed.update(feed_message).map(Message::Feed);
            }
            Message::Preview(PreviewMsg::ToggleBookmark(url)) => {
                let _ = self.feed.update(FeedMsg::ToggleBookmark(url.clone()));
                if let Some(preview) = &mut self.preview {
                    preview.bookmarked = self.feed.is_bookmarked(&url);
                }
                return Task::none();
            }
            Message::Preview(PreviewMsg::Close) => {
                self.preview = None;
                return Task::none();
            }
            Message::Preview(preview_message) => {
                if let Some(preview) = &mut self.preview {
                    return preview.update(preview_message).map(Message::Preview);
                }
                return Task::none();
            }
            Message::Settings(SettingsMsg::Close) => {
                self.window.visible = false;
                self.freshness.mark_hidden();
                return self.apply(WindowAction::Hide);
            }
            Message::Settings(SettingsMsg::Quit) => return iced::exit(),
            Message::Settings(settings_message) => {
                let internal = self
                    .settings
                    .update(settings_message.clone())
                    .map(Message::Settings);
                match settings_message {
                    SettingsMsg::SetTheme(theme) => self.feed.set_theme(theme),
                    SettingsMsg::SetDensity(density) => self.feed.set_density(density),
                    SettingsMsg::SetArticlePreview(enabled) => {
                        self.feed.set_article_preview(enabled)
                    }
                    SettingsMsg::SetMermaid(enabled) => self.feed.set_mermaid(enabled),
                    SettingsMsg::SetBookmarks(enabled) => {
                        return Task::batch([
                            internal,
                            self.feed.set_bookmarks_enabled(enabled).map(Message::Feed),
                        ]);
                    }
                    SettingsMsg::ToggleSourceEnabled(source) => {
                        let task = self
                            .feed
                            .update(FeedMsg::ToggleSourceEnabled(source))
                            .map(Message::Feed);
                        self.settings.enabled_sources = self.feed.enabled_sources.clone();
                        return Task::batch([internal, task]);
                    }
                    SettingsMsg::SaveInterests => {
                        let interests =
                            crate::views::settings::parse_interests(&self.settings.interests_text);
                        self.settings.interests = interests.clone();
                        self.feed.set_interests(interests);
                    }
                    _ => {}
                }
                return internal;
            }
            Message::Key(event) => return self.on_key(event),
            Message::SystemTheme(mode) => {
                self.system_dark = mode == iced::theme::Mode::Dark;
                self.feed.system_dark = self.system_dark;
                return Task::none();
            }
            Message::Window(id, event) => return self.on_window_event(id, event),
            Message::MaskApplied(Ok(())) => return Task::none(),
            Message::MaskApplied(Err(error)) => {
                eprintln!("failed to apply popover mask: {error}");
                return Task::none();
            }
            Message::Show => {
                if self.window.visible && self.window.view == View::Feed {
                    self.window.visible = false;
                    self.freshness.mark_hidden();
                    self.window_action = Some(WindowAction::Hide);
                } else {
                    // A click that lands right after the blur-hide must not
                    // flip the popover back open.
                    if within_blur_grace(self.blur_hidden_at.take(), std::time::Instant::now()) {
                        return Task::none();
                    }
                    if !self.window.visible && self.freshness.take_should_reload() {
                        self.preview = None;
                        extra = self.feed.update(FeedMsg::Refresh).map(Message::Feed);
                    }
                    self.window.view = View::Feed;
                    self.window.visible = true;
                    self.window_action = Some(WindowAction::Show(View::Feed));
                }
            }
            Message::ExternalShow => {
                if self.window.visible && self.window.view == View::Feed {
                    return Task::none();
                }
                if !self.window.visible && self.freshness.take_should_reload() {
                    self.preview = None;
                    extra = self.feed.update(FeedMsg::Refresh).map(Message::Feed);
                }
                self.window.view = View::Feed;
                self.window.visible = true;
                self.window_action = Some(WindowAction::Show(View::Feed));
            }
            Message::ToggleSettings => {
                if self.window.visible && self.window.view == View::Settings {
                    self.window.visible = false;
                    self.freshness.mark_hidden();
                    self.window_action = Some(WindowAction::Hide);
                } else {
                    self.window.view = View::Settings;
                    self.window.visible = true;
                    self.window_action = Some(WindowAction::Show(View::Settings));
                    extra = Task::batch([
                        Task::future(async {
                            Message::Settings(SettingsMsg::LoginItemResult(
                                platform::login_status().map_err(|error| error.to_string()),
                            ))
                        }),
                        self.api
                            .version()
                            .map(|result| Message::Settings(SettingsMsg::VersionLoaded(result))),
                    ]);
                }
            }
        }

        let window_task = match self.window_action.take() {
            Some(action) => self.apply(action),
            None => Task::none(),
        };
        Task::batch([extra, window_task])
    }

    pub fn view(&self) -> Element<'_, Message> {
        if let Some(preview) = &self.preview {
            return preview
                .view(self.feed.theme, self.system_dark, self.feed.mermaid)
                .map(Message::Preview);
        }
        match self.window.view {
            View::Feed => self.feed.view().map(Message::Feed),
            View::Settings => self
                .settings
                .view(self.feed.theme, self.feed.density, self.system_dark)
                .map(Message::Settings),
        }
    }

    fn show_settings(&mut self) -> Task<Message> {
        self.settings.sources = self.feed.sources.clone();
        self.settings.enabled_sources = self.feed.enabled_sources.clone();
        self.settings.bookmarks_enabled = self.feed.bookmarks_enabled;
        self.settings.article_preview = self.feed.article_preview;
        self.settings.mermaid = self.feed.mermaid;
        self.settings.interests = self.feed.interests.clone();
        self.window.view = View::Settings;
        self.window.visible = true;
        let window_task = self.apply(WindowAction::Show(View::Settings));
        Task::batch([
            window_task,
            Task::future(async {
                Message::Settings(SettingsMsg::LoginItemResult(
                    platform::login_status().map_err(|error| error.to_string()),
                ))
            }),
            self.api
                .version()
                .map(|result| Message::Settings(SettingsMsg::VersionLoaded(result))),
        ])
    }

    fn open_preview(&mut self, url: String) -> Task<Message> {
        let mut preview = PreviewState::new(self.api.clone());
        preview.bookmarked = self.feed.is_bookmarked(&url);
        let task = preview.open(url);
        self.preview = Some(preview);
        task.map(Message::Preview)
    }

    fn on_key(&mut self, event: keyboard::Event) -> Task<Message> {
        let keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            ..
        } = event
        else {
            return Task::none();
        };

        if self.preview.is_some() {
            self.preview = None;
            return Task::none();
        }
        if self.feed.search_open {
            return self.feed.update(FeedMsg::ToggleSearch).map(Message::Feed);
        }
        if !self.feed.search.is_empty() || !self.feed.submitted_search.is_empty() {
            return self.feed.update(FeedMsg::ClearSearch).map(Message::Feed);
        }
        if self.window.visible {
            self.window.visible = false;
            self.freshness.mark_hidden();
            return self.apply(WindowAction::Hide);
        }
        Task::none()
    }

    fn on_window_event(&mut self, id: WindowId, event: WindowEvent) -> Task<Message> {
        match event {
            WindowEvent::Opened { .. } => {
                self.window_id = Some(id);
                let (width, height) = self.size();
                window::run(id, move |window| {
                    platform::apply_mask(window, width, height)
                })
                .map(Message::MaskApplied)
            }
            WindowEvent::CloseRequested => {
                self.window.visible = false;
                self.freshness.mark_hidden();
                window::set_mode(id, Mode::Hidden)
            }
            WindowEvent::Unfocused if !cfg!(debug_assertions) && self.window.visible => {
                self.window.visible = false;
                self.blur_hidden_at = Some(std::time::Instant::now());
                self.freshness.mark_hidden();
                window::set_mode(id, Mode::Hidden)
            }
            _ => Task::none(),
        }
    }

    fn apply(&self, action: WindowAction) -> Task<Message> {
        let Some(id) = self.window_id else {
            return Task::none();
        };
        match action {
            WindowAction::Show(view) => {
                let (width, height) = size_of(view);
                platform::activate_app();
                let placement = self.placement(view);
                let mut tasks = vec![
                    window::resize::<Message>(id, iced::Size::new(width as f32, height as f32)),
                    window::set_mode::<Message>(id, Mode::Windowed),
                    window::gain_focus::<Message>(id),
                    window::run(id, move |window| {
                        platform::apply_mask(window, width, height)
                    })
                    .map(Message::MaskApplied),
                ];
                if let Some((x, y)) = placement {
                    tasks.push(window::move_to::<Message>(
                        id,
                        iced::Point::new(x as f32, y as f32),
                    ));
                }
                Task::batch(tasks)
            }
            WindowAction::Hide => window::set_mode(id, Mode::Hidden),
        }
    }

    fn size(&self) -> (f64, f64) {
        size_of(self.window.view)
    }

    fn placement(&self, view: View) -> Option<(i32, i32)> {
        let tray = self.tray.as_ref().and_then(position::tray_rect);
        let anchor = tray
            .map(|rect| {
                (
                    f64::from(rect.x) + f64::from(rect.w) / 2.0,
                    f64::from(rect.y),
                )
            })
            .unwrap_or((0.0, 0.0));
        let monitor = position::monitor_rect(anchor)?;
        let (width, height) = size_of(view);
        Some(position::place_popover(
            tray,
            None,
            (width as u32, height as u32),
            monitor,
        ))
    }
}

fn within_blur_grace(hidden_at: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    hidden_at
        .map(|at| now.saturating_duration_since(at) < std::time::Duration::from_millis(200))
        .unwrap_or(false)
}

fn size_of(view: View) -> (f64, f64) {
    match view {
        View::Feed => (POPOVER_W, POPOVER_H),
        View::Settings => (POPOVER_W, SETTINGS_H),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn blur_grace_swallows_a_click_right_after_blur() {
        let now = Instant::now();
        assert!(within_blur_grace(
            Some(now - Duration::from_millis(50)),
            now
        ));
        assert!(!within_blur_grace(
            Some(now - Duration::from_millis(500)),
            now
        ));
        assert!(!within_blur_grace(None, now));
    }
}
