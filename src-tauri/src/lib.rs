pub mod navigation;

use tauri::{WebviewUrl, WebviewWindowBuilder};

const PRODUCTION_URL: &str = "https://signal.boringcode.dev";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let url = PRODUCTION_URL.parse().expect("valid production URL");
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("signal.")
                .inner_size(420.0, 640.0)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
