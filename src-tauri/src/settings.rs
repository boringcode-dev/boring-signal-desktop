use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::state::AppState;
use crate::window::{MAIN_WINDOW, SETTINGS_WINDOW};

pub const GITHUB_URL: &str = "https://github.com/boringcode-dev/boring-signal-desktop";
pub const DEVELOPER_URL: &str = "https://boringcode.dev";
pub const DEVELOPER_EMAIL: &str = "hi@boringcode.dev";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    pub version: String,
    pub autostart: bool,
    pub feed_url: String,
    pub github_url: String,
    pub developer_url: String,
    pub developer_email: String,
}

fn is_settings_window(label: &str) -> bool {
    label == SETTINGS_WINDOW
}

fn ensure_settings(window: &WebviewWindow) -> Result<(), String> {
    if is_settings_window(window.label()) {
        Ok(())
    } else {
        Err("settings commands are only available from the settings window".to_string())
    }
}

fn allowed_open_url(raw: &str) -> Option<Url> {
    let url = Url::parse(raw.trim()).ok()?;
    if matches!(url.scheme(), "http" | "https") && url.host().is_some() {
        Some(url)
    } else {
        None
    }
}

#[tauri::command]
pub fn get_settings(window: WebviewWindow, app: AppHandle) -> Result<SettingsPayload, String> {
    ensure_settings(&window)?;
    Ok(SettingsPayload {
        version: app.package_info().version.to_string(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        feed_url: app.state::<AppState>().app_url.to_string(),
        github_url: GITHUB_URL.to_string(),
        developer_url: DEVELOPER_URL.to_string(),
        developer_email: DEVELOPER_EMAIL.to_string(),
    })
}

#[tauri::command]
pub fn set_autostart(window: WebviewWindow, app: AppHandle, enabled: bool) -> Result<bool, String> {
    ensure_settings(&window)?;
    let manager = app.autolaunch();
    if enabled {
        manager.enable()
    } else {
        manager.disable()
    }
    .map_err(|error| error.to_string())?;
    Ok(manager.is_enabled().unwrap_or(enabled))
}

#[tauri::command]
pub fn reload_feed(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    ensure_settings(&window)?;
    let main = app
        .get_webview_window(MAIN_WINDOW)
        .ok_or_else(|| "feed window is not available".to_string())?;
    main.reload().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_url(window: WebviewWindow, app: AppHandle, url: String) -> Result<(), String> {
    ensure_settings(&window)?;
    let url = allowed_open_url(&url).ok_or_else(|| "url must be http(s)".to_string())?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn hide_settings(window: WebviewWindow) -> Result<(), String> {
    ensure_settings(&window)?;
    window.hide().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn quit_app(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    ensure_settings(&window)?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_settings_window_may_run_settings_commands() {
        assert!(is_settings_window("settings"));
        assert!(!is_settings_window("main"));
        assert!(!is_settings_window(""));
    }

    #[test]
    fn only_http_urls_can_be_opened() {
        assert!(
            allowed_open_url("https://github.com/boringcode-dev/boring-signal-desktop").is_some()
        );
        assert!(allowed_open_url("http://127.0.0.1:8788").is_some());
        assert!(allowed_open_url("ftp://example.com").is_none());
        assert!(allowed_open_url("file:///etc/passwd").is_none());
        assert!(allowed_open_url("javascript:alert(1)").is_none());
        assert!(allowed_open_url("not a url").is_none());
    }
}
