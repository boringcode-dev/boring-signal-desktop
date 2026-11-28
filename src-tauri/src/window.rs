use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::navigation::{classify_navigation, Navigation};

pub const MAIN_WINDOW: &str = "main";

pub fn create_main_window(app: &AppHandle, app_url: Url) -> tauri::Result<WebviewWindow> {
    let navigation_app = app.clone();
    let navigation_origin = app_url.clone();
    let new_window_app = app.clone();
    let new_window_origin = app_url.clone();

    WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::External(app_url))
        .title("signal.")
        .inner_size(420.0, 640.0)
        .decorations(false)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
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
        .build()
}

pub fn open_external(app: &AppHandle, url: &Url) {
    if let Err(error) = app.opener().open_url(url.as_str(), None::<&str>) {
        eprintln!("failed to open external URL: {error}");
    }
}
