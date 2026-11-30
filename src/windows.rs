pub fn activate_app() {}

pub fn apply_mask(
    _window: &dyn iced::window::Window,
    _width: f64,
    _height: f64,
) -> Result<(), String> {
    Ok(())
}

use crate::platform::{LoginItemError, LoginItemStatus};

pub fn login_status() -> Result<LoginItemStatus, LoginItemError> {
    Err(LoginItemError::Unsupported)
}

pub fn set_login_item(_enabled: bool) -> Result<LoginItemStatus, LoginItemError> {
    Err(LoginItemError::Unsupported)
}

pub fn migrate_launch_agent() -> Result<(), LoginItemError> {
    Ok(())
}

pub fn open_login_items_pane() {}
