use iced::widget::{center, column, container, text, text_input};
use iced::window::{self, Event as WindowEvent, Id as WindowId, Mode};
use iced::{Element, Subscription, Task};
use tray_icon::TrayIcon;
use winit::dpi::PhysicalPosition;

use crate::platform;
use crate::position;
use crate::single_instance::{self, InstanceError, InstanceGuard};
use crate::tray;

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
    Focus,
    Position(PhysicalPosition<i32>),
}

#[derive(Clone, Debug)]
pub enum Message {
    Show,
    ToggleSettings,
    Hide,
    Quit,
    SearchChanged(String),
    Window(WindowId, WindowEvent),
    MaskApplied(Result<(), String>),
}

pub struct App {
    pub window: WindowState,
    pub window_action: Option<WindowAction>,
    window_id: Option<WindowId>,
    tray: Option<TrayIcon>,
    guard: Option<InstanceGuard>,
    scratch: String,
}

impl App {
    pub fn new() -> (App, Task<Message>) {
        #[cfg(target_os = "macos")]
        crate::macos::set_accessory_policy();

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

        let app = App {
            window: WindowState {
                view: View::Feed,
                visible: false,
            },
            window_action: None,
            window_id: None,
            tray,
            guard,
            scratch: String::new(),
        };
        (app, Task::none())
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::window::events().map(|(id, event)| Message::Window(id, event)),
            Subscription::run(crate::wake_stream),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Window(id, event) => return self.on_window_event(id, event),
            Message::SearchChanged(value) => {
                self.scratch = value;
                return Task::none();
            }
            Message::MaskApplied(Ok(())) => return Task::none(),
            Message::MaskApplied(Err(error)) => {
                eprintln!("failed to apply popover mask: {error}");
                return Task::none();
            }
            Message::Quit => return iced::exit(),
            Message::Show => {
                if self.window.visible && self.window.view == View::Feed {
                    self.window.visible = false;
                    self.window_action = Some(WindowAction::Hide);
                } else {
                    self.window.view = View::Feed;
                    self.window.visible = true;
                    self.window_action = Some(WindowAction::Show(View::Feed));
                }
            }
            Message::ToggleSettings => {
                if self.window.visible && self.window.view == View::Settings {
                    self.window.visible = false;
                    self.window_action = Some(WindowAction::Hide);
                } else {
                    self.window.view = View::Settings;
                    self.window.visible = true;
                    self.window_action = Some(WindowAction::Show(View::Settings));
                }
            }
            Message::Hide => {
                self.window.visible = false;
                self.window_action = Some(WindowAction::Hide);
            }
        }

        match self.window_action.take() {
            Some(action) => self.apply(action),
            None => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let label = match self.window.view {
            View::Feed => "feed",
            View::Settings => "settings",
        };
        container(center(
            column![
                text("signal.").size(28),
                text(label),
                text_input("Search", &self.scratch).on_input(Message::SearchChanged),
            ]
            .spacing(12)
            .width(320),
        ))
        .width(iced::Length::Fill)
        .height(iced::Length::Fill)
        .style(|_| container::Style {
            background: Some(iced::Background::Color(iced::Color::from_rgb(
                0.12, 0.12, 0.14,
            ))),
            ..container::Style::default()
        })
        .into()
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
                window::set_mode(id, Mode::Hidden)
            }
            WindowEvent::Unfocused if !cfg!(debug_assertions) && self.window.visible => {
                self.window.visible = false;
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
            WindowAction::Focus => window::gain_focus(id),
            WindowAction::Position(position) => {
                window::move_to(id, iced::Point::new(position.x as f32, position.y as f32))
            }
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

fn size_of(view: View) -> (f64, f64) {
    match view {
        View::Feed => (POPOVER_W, POPOVER_H),
        View::Settings => (POPOVER_W, SETTINGS_H),
    }
}
