use tauri::webview::NewWindowResponse;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_positioner::{Position, WindowExt};
use url::Url;

use crate::chrome;
use crate::navigation::{classify_navigation, Navigation};
use crate::state::AppState;

pub const MAIN_WINDOW: &str = "main";
pub const SETTINGS_WINDOW: &str = "settings";

pub fn create_main_window(app: &AppHandle, app_url: Url) -> tauri::Result<WebviewWindow> {
    let navigation_app = app.clone();
    let navigation_origin = app_url.clone();
    let new_window_app = app.clone();
    let new_window_origin = app_url.clone();

    let window = WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::External(app_url))
        .title("signal.")
        .inner_size(chrome::MAIN_WIDTH, chrome::MAIN_HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .initialization_script(chrome::feed_initialization_script())
        .on_navigation(
            move |url| match classify_navigation(url, &navigation_origin) {
                Navigation::Internal => true,
                Navigation::External => {
                    open_external(&navigation_app, url);
                    false
                }
                Navigation::Ignore => false,
            },
        )
        .on_new_window(move |url, _features| {
            if matches!(
                classify_navigation(&url, &new_window_origin),
                Navigation::Internal | Navigation::External
            ) {
                open_external(&new_window_app, &url);
            }
            NewWindowResponse::Deny
        })
        .build()?;

    window.set_zoom(chrome::MAIN_ZOOM)?;

    #[cfg(target_os = "macos")]
    if let Err(error) = crate::macos::apply_mask(&window, chrome::MAIN_WIDTH, chrome::MAIN_HEIGHT) {
        eprintln!("failed to apply popover mask: {error}");
    }

    Ok(window)
}

pub fn create_settings_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(
        app,
        SETTINGS_WINDOW,
        WebviewUrl::App("settings.html".into()),
    )
    .title("signal. settings")
    .inner_size(chrome::SETTINGS_WIDTH, chrome::SETTINGS_HEIGHT)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .visible(false)
    .initialization_script(chrome::initialization_script())
    .build()?;

    #[cfg(target_os = "macos")]
    if let Err(error) =
        crate::macos::apply_mask(&window, chrome::SETTINGS_WIDTH, chrome::SETTINGS_HEIGHT)
    {
        eprintln!("failed to apply settings mask: {error}");
    }

    Ok(window)
}

pub fn open_external(app: &AppHandle, url: &Url) {
    if let Err(error) = app.opener().open_url(url.as_str(), None::<&str>) {
        eprintln!("failed to open external URL: {error}");
    }
}

pub fn show_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    if let Some(settings) = app.get_webview_window(SETTINGS_WINDOW) {
        let _ = settings.hide();
    }
    let should_reload = app.state::<AppState>().take_should_reload();
    let _ = window.move_window(Position::TrayBottomCenter);
    clamp_to_monitor(&window);
    #[cfg(target_os = "macos")]
    {
        crate::macos::activate_app(app);
        if let Err(error) =
            crate::macos::apply_mask(&window, chrome::MAIN_WIDTH, chrome::MAIN_HEIGHT)
        {
            eprintln!("failed to apply popover mask: {error}");
        }
    }
    let _ = window.show();
    let _ = window.set_focus();
    if should_reload {
        let _ = window.reload();
    }
}

pub fn hide_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        app.state::<AppState>().mark_hidden();
        let _ = window.hide();
    }
}

pub fn toggle_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide_window(app);
    } else {
        show_window(app);
    }
}

pub fn show_settings(app: &AppHandle) {
    let Some(window) = app.get_webview_window(SETTINGS_WINDOW) else {
        return;
    };
    if let Some(main) = app.get_webview_window(MAIN_WINDOW) {
        if main.is_visible().unwrap_or(false) {
            hide_window(app);
        }
    }
    let _ = window.move_window(Position::TrayBottomCenter);
    clamp_to_monitor(&window);
    #[cfg(target_os = "macos")]
    {
        crate::macos::activate_app(app);
        if let Err(error) =
            crate::macos::apply_mask(&window, chrome::SETTINGS_WIDTH, chrome::SETTINGS_HEIGHT)
        {
            eprintln!("failed to apply settings mask: {error}");
        }
    }
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn hide_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        let _ = window.hide();
    }
}

pub fn toggle_settings(app: &AppHandle) {
    let Some(window) = app.get_webview_window(SETTINGS_WINDOW) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide_settings(app);
    } else {
        show_settings(app);
    }
}

pub fn clamp_position(
    desired: PhysicalPosition<i32>,
    window_size: PhysicalSize<u32>,
    monitor_position: PhysicalPosition<i32>,
    monitor_size: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    let max_x = (monitor_position.x + monitor_size.width as i32 - window_size.width as i32)
        .max(monitor_position.x);
    let max_y = (monitor_position.y + monitor_size.height as i32 - window_size.height as i32)
        .max(monitor_position.y);
    PhysicalPosition::new(
        desired.x.min(max_x).max(monitor_position.x),
        desired.y.min(max_y).max(monitor_position.y),
    )
}

fn clamp_to_monitor(window: &WebviewWindow) {
    let (Ok(Some(monitor)), Ok(position), Ok(size)) = (
        window.current_monitor(),
        window.outer_position(),
        window.outer_size(),
    ) else {
        return;
    };
    let clamped = clamp_position(position, size, *monitor.position(), *monitor.size());
    if clamped != position {
        let _ = window.set_position(clamped);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_fitting_window_alone() {
        let position = PhysicalPosition::new(100, 50);
        assert_eq!(
            clamp_position(
                position,
                PhysicalSize::new(420, 640),
                PhysicalPosition::new(0, 0),
                PhysicalSize::new(1000, 800)
            ),
            position
        );
    }

    #[test]
    fn clamps_overflowing_window() {
        assert_eq!(
            clamp_position(
                PhysicalPosition::new(900, 700),
                PhysicalSize::new(420, 640),
                PhysicalPosition::new(0, 0),
                PhysicalSize::new(1000, 800)
            ),
            PhysicalPosition::new(580, 160)
        );
    }

    #[test]
    fn clamps_to_negative_origin_monitor() {
        assert_eq!(
            clamp_position(
                PhysicalPosition::new(-2000, -100),
                PhysicalSize::new(420, 640),
                PhysicalPosition::new(-1920, 0),
                PhysicalSize::new(1920, 1080)
            ),
            PhysicalPosition::new(-1920, 0)
        );
    }
}
