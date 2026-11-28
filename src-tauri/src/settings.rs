use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::state::AppState;
use crate::window::SETTINGS_WINDOW;

pub const GITHUB_URL: &str = "https://github.com/boringcode-dev/boring-signal-desktop";
pub const DEVELOPER_URL: &str = "https://boringcode.dev";
pub const DEVELOPER_EMAIL: &str = "hi@boringcode.dev";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutostartState {
    pub enabled: bool,
    pub needs_approval: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    pub version: String,
    pub autostart: bool,
    pub autostart_needs_approval: bool,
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

#[cfg(target_os = "macos")]
fn autostart_state(app: &AppHandle) -> AutostartState {
    if cfg!(debug_assertions) {
        return AutostartState {
            enabled: app.autolaunch().is_enabled().unwrap_or(false),
            needs_approval: false,
        };
    }
    use smappservice_rs::{AppService, ServiceStatus, ServiceType};
    let status = AppService::new(ServiceType::MainApp).status();
    AutostartState {
        enabled: status == ServiceStatus::Enabled,
        needs_approval: status == ServiceStatus::RequiresApproval,
    }
}

#[cfg(not(target_os = "macos"))]
fn autostart_state(app: &AppHandle) -> AutostartState {
    AutostartState {
        enabled: app.autolaunch().is_enabled().unwrap_or(false),
        needs_approval: false,
    }
}

fn set_plugin_autostart(app: &AppHandle, enabled: bool) -> Result<AutostartState, String> {
    let manager = app.autolaunch();
    if enabled {
        manager.enable()
    } else {
        manager.disable()
    }
    .map_err(|error| error.to_string())?;
    Ok(AutostartState {
        enabled: manager.is_enabled().unwrap_or(enabled),
        needs_approval: false,
    })
}

#[cfg(target_os = "macos")]
fn set_smappservice_autostart(app: &AppHandle, enabled: bool) -> Result<AutostartState, String> {
    use smappservice_rs::{AppService, ServiceStatus, ServiceType};

    let manager = app.autolaunch();
    let service = AppService::new(ServiceType::MainApp);

    if enabled {
        if let Err(error) = service.register() {
            let status = service.status();
            if matches!(
                status,
                ServiceStatus::NotRegistered | ServiceStatus::NotFound
            ) {
                return Err(error.to_string());
            }
        }
    } else {
        let _ = service.unregister();
        let _ = manager.disable();
    }

    let status = service.status();
    if matches!(
        status,
        ServiceStatus::Enabled | ServiceStatus::RequiresApproval
    ) {
        // The modern login item now owns startup; drop the old LaunchAgent.
        let _ = manager.disable();
    }

    Ok(AutostartState {
        enabled: status == ServiceStatus::Enabled,
        needs_approval: status == ServiceStatus::RequiresApproval,
    })
}

#[tauri::command]
pub fn get_settings(window: WebviewWindow, app: AppHandle) -> Result<SettingsPayload, String> {
    ensure_settings(&window)?;
    let autostart = autostart_state(&app);
    Ok(SettingsPayload {
        version: app.package_info().version.to_string(),
        autostart: autostart.enabled,
        autostart_needs_approval: autostart.needs_approval,
        feed_url: app.state::<AppState>().app_url.to_string(),
        github_url: GITHUB_URL.to_string(),
        developer_url: DEVELOPER_URL.to_string(),
        developer_email: DEVELOPER_EMAIL.to_string(),
    })
}

#[tauri::command]
pub fn set_autostart(
    window: WebviewWindow,
    app: AppHandle,
    enabled: bool,
) -> Result<AutostartState, String> {
    ensure_settings(&window)?;
    #[cfg(target_os = "macos")]
    {
        if cfg!(debug_assertions) {
            set_plugin_autostart(&app, enabled)
        } else {
            set_smappservice_autostart(&app, enabled)
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        set_plugin_autostart(&app, enabled)
    }
}

#[tauri::command]
pub fn open_login_items(window: WebviewWindow) -> Result<(), String> {
    ensure_settings(&window)?;
    #[cfg(target_os = "macos")]
    {
        smappservice_rs::AppService::open_system_settings_login_items();
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Login Items settings are only available on macOS".to_string())
    }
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

/// One-time upgrade from the v0.1.x LaunchAgent to SMAppService. The old
/// agent is removed only after the modern login item is registered.
#[cfg(target_os = "macos")]
pub fn migrate_legacy_autostart(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    use smappservice_rs::{AppService, ServiceStatus, ServiceType};

    let manager = app.autolaunch();
    if !manager.is_enabled().unwrap_or(false) {
        return;
    }
    let service = AppService::new(ServiceType::MainApp);
    let status = service.status();
    if matches!(
        status,
        ServiceStatus::NotRegistered | ServiceStatus::NotFound
    ) && service.register().is_err()
    {
        return;
    }
    let _ = manager.disable();
}

#[cfg(not(target_os = "macos"))]
pub fn migrate_legacy_autostart(_app: &AppHandle) {}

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
