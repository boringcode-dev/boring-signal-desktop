pub mod navigation;
mod window;

use navigation::app_url_from_env;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_url = app_url_from_env(std::env::var("SIGNAL_DESKTOP_URL").ok().as_deref());

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            window::create_main_window(app.handle(), app_url.clone())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
