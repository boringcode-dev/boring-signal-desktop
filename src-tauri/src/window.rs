use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, LogicalPosition, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::chrome;
use crate::navigation::{classify_navigation, Navigation};
use crate::state::{AppState, TrayAnchor};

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
    position_under_tray(app, &window, chrome::MAIN_WIDTH, chrome::MAIN_HEIGHT);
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
    position_under_tray(
        app,
        &window,
        chrome::SETTINGS_WIDTH,
        chrome::SETTINGS_HEIGHT,
    );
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

/// Converts a tray event rect into a logical anchor, resolving the scale of
/// the monitor under the icon.
pub fn remember_tray_anchor(app: &AppHandle, rect: &tauri::Rect) {
    let anchor = match rect.position {
        tauri::Position::Physical(position) => {
            let x = position.x as f64;
            let y = position.y as f64;
            let scale = scale_for_cursor(app)
                .or_else(|| {
                    app.monitor_from_point(x, y)
                        .ok()
                        .flatten()
                        .map(|monitor| monitor.scale_factor())
                })
                .or_else(|| {
                    app.primary_monitor()
                        .ok()
                        .flatten()
                        .map(|monitor| monitor.scale_factor())
                })
                .unwrap_or(1.0);
            let size = rect.size.to_logical::<f64>(scale);
            Some(TrayAnchor {
                x: x / scale,
                y: y / scale,
                width: size.width,
                height: size.height,
            })
        }
        tauri::Position::Logical(position) => {
            let size = rect.size.to_logical::<f64>(1.0);
            Some(TrayAnchor {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            })
        }
    };

    if let Some(anchor) = anchor {
        app.state::<AppState>().set_tray_anchor(anchor);
    }
}

/// Places the popover directly below the tray icon, clamped to its monitor.
pub fn position_under_tray(app: &AppHandle, window: &WebviewWindow, width: f64, height: f64) {
    let frames: Vec<(f64, f64, f64, f64)> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(monitor_frame)
        .collect();

    let target = app
        .state::<AppState>()
        .tray_anchor()
        .and_then(|anchor| {
            frame_for_anchor(anchor, &frames).map(|frame| {
                place_under_anchor(
                    (anchor.x, anchor.y, anchor.width, anchor.height),
                    (width, height),
                    frame,
                )
            })
        })
        .or_else(|| {
            app.primary_monitor().ok().flatten().map(|monitor| {
                let frame = monitor_frame(&monitor);
                (frame.0 + frame.2 - width, frame.1)
            })
        });

    if let Some((x, y)) = target {
        let _ = window.set_position(LogicalPosition::new(x, y));
    }
}

fn monitor_frame(monitor: &tauri::Monitor) -> (f64, f64, f64, f64) {
    let scale = monitor.scale_factor();
    let position = monitor.position().to_logical::<f64>(scale);
    let size = monitor.size().to_logical::<f64>(scale);
    (position.x, position.y, size.width, size.height)
}

#[cfg(target_os = "macos")]
fn scale_for_cursor(app: &AppHandle) -> Option<f64> {
    let cursor = crate::macos::cursor_location()?;
    let frames: Vec<(f64, f64, f64, f64, f64)> = app
        .available_monitors()
        .ok()?
        .iter()
        .map(|monitor| {
            let (x, y, width, height) = monitor_frame(monitor);
            (x, y, width, height, monitor.scale_factor())
        })
        .collect();
    scale_for_point(cursor, &frames)
}

#[cfg(not(target_os = "macos"))]
fn scale_for_cursor(_app: &AppHandle) -> Option<f64> {
    None
}

#[cfg(target_os = "macos")]
fn scale_for_point(point: (f64, f64), frames: &[(f64, f64, f64, f64, f64)]) -> Option<f64> {
    frames.iter().find_map(|(x, y, width, height, scale)| {
        let inside =
            point.0 >= *x && point.0 <= *x + *width && point.1 >= *y && point.1 <= *y + *height;
        inside.then_some(*scale)
    })
}

fn frame_for_anchor(
    anchor: TrayAnchor,
    frames: &[(f64, f64, f64, f64)],
) -> Option<(f64, f64, f64, f64)> {
    frames.iter().copied().find(|(x, y, width, height)| {
        anchor.x >= *x && anchor.x <= *x + *width && anchor.y >= *y && anchor.y <= *y + *height
    })
}

fn place_under_anchor(
    anchor: (f64, f64, f64, f64),
    window: (f64, f64),
    monitor: (f64, f64, f64, f64),
) -> (f64, f64) {
    let (anchor_x, anchor_y, anchor_width, anchor_height) = anchor;
    let (window_width, window_height) = window;
    let (monitor_x, monitor_y, monitor_width, monitor_height) = monitor;

    let x = (anchor_x + anchor_width / 2.0 - window_width / 2.0)
        .min(monitor_x + monitor_width - window_width)
        .max(monitor_x);
    let y = (anchor_y + anchor_height)
        .min(monitor_y + monitor_height - window_height)
        .max(monitor_y);
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(x: f64) -> TrayAnchor {
        TrayAnchor {
            x,
            y: 0.0,
            width: 24.0,
            height: 39.0,
        }
    }

    #[test]
    fn centers_under_the_tray() {
        assert_eq!(
            place_under_anchor(
                (1400.0, 0.0, 24.0, 39.0),
                (420.0, 650.0),
                (0.0, 0.0, 1800.0, 1169.0)
            ),
            (1202.0, 39.0)
        );
    }

    #[test]
    fn clamps_to_the_monitor_right_edge() {
        assert_eq!(
            place_under_anchor(
                (1780.0, 0.0, 24.0, 39.0),
                (420.0, 650.0),
                (0.0, 0.0, 1800.0, 1169.0)
            ),
            (1380.0, 39.0)
        );
    }

    #[test]
    fn finds_the_monitor_under_the_anchor() {
        let frames = [(0.0, 0.0, 1800.0, 1169.0), (1800.0, -108.0, 2560.0, 1440.0)];
        assert_eq!(frame_for_anchor(anchor(2700.0), &frames), Some(frames[1]));
        assert_eq!(frame_for_anchor(anchor(900.0), &frames), Some(frames[0]));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn resolves_the_scale_of_the_screen_under_the_cursor() {
        let frames = [
            (0.0, 0.0, 1800.0, 1169.0, 2.0),
            (1800.0, -108.0, 2560.0, 1440.0, 1.0),
        ];
        assert_eq!(scale_for_point((1396.0, 20.0), &frames), Some(2.0));
        assert_eq!(scale_for_point((2400.0, 20.0), &frames), Some(1.0));
        assert_eq!(scale_for_point((5000.0, 20.0), &frames), None);
    }

    #[test]
    fn anchors_on_a_secondary_monitor() {
        assert_eq!(
            place_under_anchor(
                (2700.0, 0.0, 24.0, 39.0),
                (420.0, 650.0),
                (1800.0, -108.0, 2560.0, 1440.0)
            ),
            (2502.0, 39.0)
        );
    }
}
