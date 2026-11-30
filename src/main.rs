// Scaffold interfaces for later tasks in this plan land before their consumers.
#![allow(dead_code)]

mod app;
mod chrome;
mod client;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod navigation;
mod opener;
mod paths;
mod platform;
mod position;
mod single_instance;
mod state;
mod store;
mod theme;
mod tray;
mod views;
#[cfg(target_os = "windows")]
mod windows;

use std::sync::Mutex;

use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use iced::window;
use iced::Color;

use app::{App, Message, POPOVER_H, POPOVER_W};
use theme::ThemeKey;
use tray::TrayEvent;

/// Cross-thread wake-ups from the tray icon and the single-instance socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserEvent {
    Tray(TrayEvent),
    Show,
}

static WAKES: Mutex<Option<UnboundedReceiver<UserEvent>>> = Mutex::new(None);

pub(crate) fn wake_channel() -> UnboundedSender<UserEvent> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded::<UserEvent>();
    if let Ok(mut slot) = WAKES.lock() {
        *slot = Some(receiver);
    }
    sender
}

pub(crate) fn wake_stream() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel::<Message>(
        64,
        |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
            use iced::futures::{SinkExt, StreamExt};

            let receiver = WAKES.lock().ok().and_then(|mut slot| slot.take());
            let Some(mut receiver) = receiver else {
                return;
            };
            while let Some(event) = receiver.next().await {
                let message = match event {
                    UserEvent::Tray(TrayEvent::LeftClick) | UserEvent::Show => Message::Show,
                    UserEvent::Tray(TrayEvent::RightClick) => Message::ToggleSettings,
                };
                if output.send(message).await.is_err() {
                    break;
                }
            }
        },
    )
}

fn window_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(POPOVER_W as f32, POPOVER_H as f32),
        visible: false,
        resizable: false,
        decorations: false,
        transparent: true,
        level: window::Level::AlwaysOnTop,
        ..window::Settings::default()
    }
}

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(|_: &App| String::from("signal."))
        .theme(|app: &App| match app.feed.theme {
            ThemeKey::Light => iced::Theme::Light,
            ThemeKey::Dark => iced::Theme::Dark,
        })
        .style(|_: &App, _: &iced::Theme| iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: Color::WHITE,
        })
        .subscription(|app: &App| app.subscription())
        .window(window_settings())
        .exit_on_close_request(false)
        .run()
}
