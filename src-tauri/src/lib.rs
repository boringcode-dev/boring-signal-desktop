mod chrome;
#[cfg(target_os = "macos")]
mod chrome_macos;
pub mod navigation;
mod state;
mod tray;
mod window;

use navigation::app_url_from_env;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_url = app_url_from_env(std::env::var("SIGNAL_DESKTOP_URL").ok().as_deref());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_app, _argv, _cwd| {}))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(state::AppState::new(app_url.clone()))
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            window::create_main_window(app.handle(), app_url.clone())?;
            tray::setup_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                window::hide_window(window.app_handle());
            }
            tauri::WindowEvent::Focused(false) if !cfg!(debug_assertions) => {
                window::hide_window(window.app_handle());
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
