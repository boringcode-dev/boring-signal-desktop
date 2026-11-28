use url::Url;

pub struct AppState {
    pub app_url: Url,
}

impl AppState {
    pub fn new(app_url: Url) -> Self {
        Self { app_url }
    }
}
