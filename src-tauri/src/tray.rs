use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

use crate::window::{remember_tray_anchor, toggle_settings, toggle_window};

#[cfg(target_os = "macos")]
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray.png");
#[cfg(not(target_os = "macos"))]
const TRAY_ICON: &[u8] = include_bytes!("../icons/32x32.png");

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id("main")
        .icon(tauri::image::Image::from_bytes(TRAY_ICON)?)
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip("signal.")
        .on_tray_icon_event(|tray, event| match &event {
            TrayIconEvent::Click {
                rect,
                button,
                button_state,
                ..
            } => {
                remember_tray_anchor(tray.app_handle(), rect);
                if *button_state == MouseButtonState::Up {
                    match button {
                        MouseButton::Left => toggle_window(tray.app_handle()),
                        MouseButton::Right => toggle_settings(tray.app_handle()),
                        _ => {}
                    }
                }
            }
            TrayIconEvent::Enter { rect, .. }
            | TrayIconEvent::Move { rect, .. }
            | TrayIconEvent::Leave { rect, .. } => {
                remember_tray_anchor(tray.app_handle(), rect);
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}
