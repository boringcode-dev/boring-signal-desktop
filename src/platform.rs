use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoginItemStatus {
    pub enabled: bool,
    pub needs_approval: bool,
}

#[allow(dead_code)]
#[derive(Debug)]
pub enum LoginItemError {
    Unsupported,
    Os { message: String },
}

impl fmt::Display for LoginItemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoginItemError::Unsupported => write!(f, "only supported on macOS"),
            LoginItemError::Os { message } => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for LoginItemError {}

#[cfg(target_os = "macos")]
pub use crate::macos::{
    activate_app, apply_mask, login_status, migrate_launch_agent, open_login_items_pane,
    set_login_item,
};

#[cfg(target_os = "windows")]
pub use crate::windows::{
    activate_app, apply_mask, login_status, migrate_launch_agent, open_login_items_pane,
    set_login_item,
};

#[cfg(all(unix, not(target_os = "macos")))]
pub use crate::linux::{
    activate_app, apply_mask, login_status, migrate_launch_agent, open_login_items_pane,
    set_login_item,
};
