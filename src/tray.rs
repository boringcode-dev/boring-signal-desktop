use std::fmt;

use iced::futures::channel::mpsc::UnboundedSender;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::UserEvent;

const TRAY_PNG: &[u8] = include_bytes!("../assets/tray.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    LeftClick,
    RightClick,
}

#[derive(Debug)]
pub enum TrayError {
    Decode(image::ImageError),
    Icon(tray_icon::BadIcon),
    Build(tray_icon::Error),
}

impl fmt::Display for TrayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrayError::Decode(error) => write!(f, "tray icon: {error}"),
            TrayError::Icon(error) => write!(f, "tray icon: {error}"),
            TrayError::Build(error) => write!(f, "tray icon: {error}"),
        }
    }
}

impl std::error::Error for TrayError {}

fn load_icon() -> Result<Icon, TrayError> {
    let image = image::load_from_memory(TRAY_PNG)
        .map_err(TrayError::Decode)?
        .into_rgba8();
    let (width, height) = image.dimensions();
    #[cfg(target_os = "macos")]
    {
        // The artwork is @2x, matching Retina menu bars.
        Icon::from_rgba_with_scale(image.into_raw(), width, height, 2.0).map_err(TrayError::Icon)
    }
    #[cfg(not(target_os = "macos"))]
    {
        Icon::from_rgba(image.into_raw(), width, height).map_err(TrayError::Icon)
    }
}

pub fn init(sender: UnboundedSender<UserEvent>) -> Result<TrayIcon, TrayError> {
    let icon = load_icon()?;

    let builder = TrayIconBuilder::new().with_tooltip("signal.");
    #[cfg(target_os = "macos")]
    let builder = builder.with_icon_templated(icon);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.with_icon(icon);
    let tray = builder.build().map_err(TrayError::Build)?;

    std::thread::spawn(move || {
        let receiver = TrayIconEvent::receiver();
        while let Ok(event) = receiver.recv() {
            let TrayIconEvent::Click {
                button,
                button_state,
                ..
            } = event
            else {
                continue;
            };
            if button_state != MouseButtonState::Up {
                continue;
            }
            let event = match button {
                MouseButton::Left => TrayEvent::LeftClick,
                MouseButton::Right => TrayEvent::RightClick,
                MouseButton::Middle => continue,
            };
            if sender.unbounded_send(UserEvent::Tray(event)).is_err() {
                break;
            }
        }
    });

    Ok(tray)
}
