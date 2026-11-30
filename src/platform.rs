#[cfg(target_os = "macos")]
pub use crate::macos::{activate_app, apply_mask};

#[cfg(target_os = "windows")]
pub use crate::windows::{activate_app, apply_mask};

#[cfg(all(unix, not(target_os = "macos")))]
pub use crate::linux::{activate_app, apply_mask};
