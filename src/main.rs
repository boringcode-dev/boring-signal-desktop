// Scaffold interfaces for later tasks in this plan land before their consumers.
#![allow(dead_code)]

mod app;

use app::{App, POPOVER_H, POPOVER_W};
use iced::window;
use iced::Color;

/// Cross-thread wake-ups from the tray icon and the single-instance socket.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserEvent {
    Show,
}

fn window_settings() -> window::Settings {
    window::Settings {
        size: iced::Size::new(POPOVER_W as f32, POPOVER_H as f32),
        visible: true,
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
        .theme(|_: &App| iced::Theme::Dark)
        .style(|_: &App, _: &iced::Theme| iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: Color::WHITE,
        })
        .window(window_settings())
        .exit_on_close_request(false)
        .run()
}
