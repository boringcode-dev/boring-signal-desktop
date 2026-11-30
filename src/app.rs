use iced::widget::{center, text};
use iced::window;
use iced::{Element, Task};
use winit::dpi::PhysicalPosition;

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Message {
    Show,
    ToggleSettings,
    Hide,
    Quit,
    WindowReady(Option<window::Id>),
}

pub struct App {
    pub window: WindowState,
    pub window_action: Option<WindowAction>,
    window_id: Option<window::Id>,
}

impl App {
    pub fn new() -> (App, Task<Message>) {
        #[cfg(target_os = "macos")]
        hide_dock_icon();

        let app = App {
            window: WindowState {
                view: View::Feed,
                visible: true,
            },
            window_action: None,
            window_id: None,
        };
        let task = window::latest().map(Message::WindowReady);
        (app, task)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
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
            Message::Quit => return iced::exit(),
            Message::WindowReady(id) => self.window_id = id,
        }

        match self.window_action.take() {
            Some(action) => apply(action, self.window_id),
            None => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        center(text("signal.").size(28)).into()
    }
}

fn apply(action: WindowAction, window_id: Option<window::Id>) -> Task<Message> {
    let Some(id) = window_id else {
        return Task::none();
    };
    match action {
        WindowAction::Show(_) => Task::batch([
            window::set_mode(id, window::Mode::Windowed),
            window::gain_focus(id),
        ]),
        WindowAction::Hide => window::set_mode(id, window::Mode::Hidden),
        WindowAction::Focus => window::gain_focus(id),
        WindowAction::Position(position) => {
            window::move_to(id, iced::Point::new(position.x as f32, position.y as f32))
        }
    }
}

/// A menu-bar app has no Dock tile; `LSUIElement` covers bundled builds, this
/// covers `cargo run`.
#[cfg(target_os = "macos")]
fn hide_dock_icon() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
}
