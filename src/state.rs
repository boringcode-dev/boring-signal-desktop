use std::sync::Mutex;
use std::time::{Duration, Instant};
use url::Url;

pub const STALE_AFTER: Duration = Duration::from_secs(600);

#[allow(dead_code)]
pub struct AppState {
    pub app_url: Url,
    hidden_at: Mutex<Option<Instant>>,
}

impl AppState {
    pub fn new(app_url: Url) -> Self {
        Self {
            app_url,
            hidden_at: Mutex::new(Some(Instant::now())),
        }
    }

    pub fn mark_hidden(&self) {
        *self.hidden_at.lock().expect("hidden_at lock") = Some(Instant::now());
    }

    pub fn take_should_reload(&self) -> bool {
        self.hidden_at
            .lock()
            .expect("hidden_at lock")
            .take()
            .map(|hidden_at| is_stale(hidden_at, Instant::now(), STALE_AFTER))
            .unwrap_or(false)
    }
}

pub fn is_stale(hidden_at: Instant, now: Instant, threshold: Duration) -> bool {
    now.saturating_duration_since(hidden_at) >= threshold
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::PRODUCTION_URL;
    use std::time::{Duration, Instant};

    fn app_url() -> Url {
        Url::parse(PRODUCTION_URL).unwrap()
    }

    #[test]
    fn stale_boundary() {
        let now = Instant::now();
        assert!(!is_stale(now - Duration::from_secs(599), now, STALE_AFTER));
        assert!(is_stale(now - Duration::from_secs(600), now, STALE_AFTER));
    }

    #[test]
    fn take_should_reload_clears_state() {
        let state = AppState {
            app_url: app_url(),
            hidden_at: Mutex::new(Some(Instant::now() - STALE_AFTER)),
        };
        assert!(state.take_should_reload());
        assert!(!state.take_should_reload());
    }

    #[test]
    fn app_starts_hidden_since_launch() {
        let state = AppState::new(app_url());
        assert!(state.hidden_at.lock().expect("hidden_at lock").is_some());
    }
}
