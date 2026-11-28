mod chrome;
#[cfg(target_os = "macos")]
mod macos;
pub mod navigation;
mod settings;
mod state;
mod tray;
mod window;

use navigation::app_url_from_env;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_url = app_url_from_env(std::env::var("SIGNAL_DESKTOP_URL").ok().as_deref());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            window::show_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(state::AppState::new(app_url.clone()))
        .invoke_handler(tauri::generate_handler![
            settings::get_settings,
            settings::set_autostart,
            settings::open_login_items,
            settings::open_url,
            settings::hide_settings,
            settings::quit_app,
        ])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            window::create_main_window(app.handle(), app_url.clone())?;
            settings::migrate_legacy_autostart(app.handle());
            window::create_settings_window(app.handle())?;
            tray::setup_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                if window.label() == window::MAIN_WINDOW {
                    window::hide_window(window.app_handle());
                } else {
                    let _ = window.hide();
                }
            }
            tauri::WindowEvent::Focused(false) if !cfg!(debug_assertions) => {
                if window.label() == window::MAIN_WINDOW {
                    window::hide_window(window.app_handle());
                } else if window.label() == window::SETTINGS_WINDOW {
                    let _ = window.hide();
                }
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
