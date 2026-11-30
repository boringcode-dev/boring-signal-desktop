use std::fmt;
use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Deserializer, Serialize};

use crate::paths;
use crate::theme::{DensityKey, ThemeKey};

#[derive(Debug)]
pub enum StoreError {
    Io(io::Error),
    Serialize(serde_json::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io(error) => write!(f, "{error}"),
            StoreError::Serialize(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for StoreError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    pub source: String,
    pub host: String,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredState {
    #[serde(default, deserialize_with = "lenient_theme")]
    pub theme: ThemeKey,
    #[serde(default, deserialize_with = "lenient_density")]
    pub density: DensityKey,
    /// Legacy filter seed; superseded by `filter_source`.
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub filter_source: Option<String>,
    #[serde(default)]
    pub visited: Vec<String>,
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    #[serde(default = "default_true")]
    pub bookmarks_enabled: bool,
    #[serde(default = "default_true")]
    pub article_preview: bool,
    #[serde(default = "default_true")]
    pub mermaid: bool,
    #[serde(default)]
    pub interests: Vec<String>,
    #[serde(default)]
    pub enabled_sources: Vec<String>,
}

fn lenient_theme<'de, D>(deserializer: D) -> Result<ThemeKey, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value.as_str().and_then(ThemeKey::parse).unwrap_or_default())
}

fn lenient_density<'de, D>(deserializer: D) -> Result<DensityKey, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value
        .as_str()
        .and_then(DensityKey::parse)
        .unwrap_or_default())
}

impl Default for StoredState {
    fn default() -> Self {
        StoredState {
            theme: ThemeKey::default(),
            density: DensityKey::Comfortable,
            sources: Vec::new(),
            filter_source: None,
            visited: Vec::new(),
            bookmarks: Vec::new(),
            bookmarks_enabled: true,
            article_preview: true,
            mermaid: true,
            interests: Vec::new(),
            enabled_sources: Vec::new(),
        }
    }
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new() -> Result<Store, StoreError> {
        let dir = paths::app_data_dir()
            .map_err(|error| StoreError::Io(io::Error::other(error.to_string())))?;
        Ok(Store {
            path: dir.join("state.json"),
        })
    }

    pub fn at(path: PathBuf) -> Store {
        Store { path }
    }

    pub fn load(&self) -> StoredState {
        match fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(state) => state,
                Err(error) => {
                    eprintln!("state file unreadable, using defaults: {error}");
                    StoredState::default()
                }
            },
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    eprintln!("state file unreadable, using defaults: {error}");
                }
                StoredState::default()
            }
        }
    }

    pub fn save(&self, state: &StoredState) -> Result<(), StoreError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(StoreError::Io)?;
        }
        let bytes = serde_json::to_vec_pretty(state).map_err(StoreError::Serialize)?;
        let temp = self.path.with_extension("json.tmp");
        fs::write(&temp, bytes).map_err(StoreError::Io)?;
        fs::rename(&temp, &self.path).map_err(StoreError::Io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let mut path = std::env::temp_dir();
        path.push(format!(
            "boring-signal-{name}-{}-{nanos}",
            std::process::id()
        ));
        path
    }

    #[test]
    fn store_round_trip() {
        let dir = temp_dir("roundtrip");
        let store = Store::at(dir.join("state.json"));
        let state = StoredState {
            theme: ThemeKey::Ink,
            density: DensityKey::Compact,
            sources: vec!["hackernews".to_string()],
            visited: vec!["https://example.com".to_string()],
            ..StoredState::default()
        };

        store.save(&state).expect("save");
        assert_eq!(store.load(), state);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn store_missing_file_loads_defaults() {
        let dir = temp_dir("missing");
        let store = Store::at(dir.join("state.json"));

        assert_eq!(store.load(), StoredState::default());
        assert_eq!(store.load().theme, ThemeKey::Auto);
    }

    #[test]
    fn store_corrupt_file_loads_defaults() {
        let dir = temp_dir("corrupt");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("state.json");
        std::fs::write(&path, "not json").expect("write");

        assert_eq!(Store::at(path).load(), StoredState::default());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unknown_theme_keeps_the_rest_of_the_state() {
        let dir = temp_dir("lenient-theme");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("state.json");
        std::fs::write(
            &path,
            r#"{"theme":"banana","density":"compact","sources":["github"],"visited":["v"],"bookmarks":[{"url":"u","title":"t","source":"s","host":"h"}],"interests":["rust"]}"#,
        )
        .expect("write");

        let state = Store::at(path).load();
        assert_eq!(state.theme, ThemeKey::Auto);
        assert_eq!(state.density, DensityKey::Compact);
        assert_eq!(state.sources, vec!["github".to_string()]);
        assert_eq!(state.visited, vec!["v".to_string()]);
        assert_eq!(state.bookmarks.len(), 1);
        assert_eq!(state.interests, vec!["rust".to_string()]);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn store_unknown_theme_loads_defaults() {
        let dir = temp_dir("unknown");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("state.json");
        std::fs::write(&path, r#"{"theme":"banana"}"#).expect("write");

        assert_eq!(Store::at(path).load().theme, StoredState::default().theme);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn store_save_creates_parent_dirs() {
        let dir = temp_dir("nested");
        let store = Store::at(dir.join("a").join("b").join("state.json"));

        store
            .save(&StoredState::default())
            .expect("save creates dirs");
        assert!(dir.join("a").join("b").join("state.json").is_file());

        let _ = std::fs::remove_dir_all(dir);
    }
}
