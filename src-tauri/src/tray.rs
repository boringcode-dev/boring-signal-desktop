use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_positioner::on_tray_event;

use crate::state::AppState;
use crate::window::{toggle_window, MAIN_WINDOW};

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let reload = MenuItem::with_id(app, "reload", "Reload", true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open in Browser", true, None::<&str>)?;
    let separator_one = PredefinedMenuItem::separator(app)?;
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "Launch at Login",
        true,
        app.autolaunch().is_enabled().unwrap_or(false),
        None::<&str>,
    )?;
    let separator_two = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit signal.", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &reload,
            &open,
            &separator_one,
            &autostart,
            &separator_two,
            &quit,
        ],
    )?;

    let autostart_item = autostart.clone();
    TrayIconBuilder::with_id("main")
        .icon(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/tray.png"
        ))?)
        .icon_as_template(true)
        .tooltip("signal.")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            on_tray_event(tray.app_handle(), &event);
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_window(tray.app_handle());
            }
        })
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "reload" => {
                if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                    let _ = window.reload();
                }
            }
            "open" => {
                let url = app.state::<AppState>().app_url.clone();
                let _ = app.opener().open_url(url.as_str(), None::<&str>);
            }
            "autostart" => {
                let manager = app.autolaunch();
                let next = !manager.is_enabled().unwrap_or(false);
                let changed = if next {
                    manager.enable()
                } else {
                    manager.disable()
                };
                if changed.is_ok() {
                    let _ = autostart_item.set_checked(next);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
