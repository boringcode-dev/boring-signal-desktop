use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSScreen, NSView};
use objc2_core_graphics::{CGDisplayBounds, CGGetActiveDisplayList};
use objc2_quartz_core::CAShapeLayer;
use raw_window_handle::RawWindowHandle;
use smappservice_rs::{AppService, ServiceStatus, ServiceType};

use crate::chrome::{mask_segments, PathSegment};
use crate::platform::{LoginItemError, LoginItemStatus};
use crate::position::Rect;

/// Makes the Accessory app active before showing the popover. Without this,
/// the window can be shown without becoming key, and the focus-loss handler
/// hides it immediately.
pub fn activate_app() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    NSApplication::sharedApplication(mtm).activate();
}

/// A menu-bar app has no Dock tile; `LSUIElement` covers bundled builds, this
/// covers `cargo run`.
pub fn set_accessory_policy() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
}

pub fn main_screen_scale() -> f64 {
    let Some(mtm) = MainThreadMarker::new() else {
        return 1.0;
    };
    NSScreen::mainScreen(mtm)
        .map(|screen| screen.backingScaleFactor())
        .unwrap_or(1.0)
}

/// The bounds, in points and global top-left coordinates, of the display
/// containing `point`.
pub fn display_bounds(point: (f64, f64)) -> Option<Rect> {
    let mut count: u32 = 0;
    unsafe {
        CGGetActiveDisplayList(0, std::ptr::null_mut(), &mut count);
    }
    if count == 0 {
        return None;
    }

    let mut displays = vec![0u32; count as usize];
    let mut found: u32 = 0;
    let error = unsafe { CGGetActiveDisplayList(count, displays.as_mut_ptr(), &mut found) };
    if error != objc2_core_graphics::CGError(0) {
        return None;
    }
    displays.truncate(found as usize);

    let mut fallback = None;
    for display in displays {
        let bounds = CGDisplayBounds(display);
        let rect = Rect {
            x: bounds.origin.x.round() as i32,
            y: bounds.origin.y.round() as i32,
            w: bounds.size.width.round() as u32,
            h: bounds.size.height.round() as u32,
        };
        let inside = point.0 >= f64::from(rect.x)
            && point.0 < f64::from(rect.x + rect.w as i32)
            && point.1 >= f64::from(rect.y)
            && point.1 < f64::from(rect.y + rect.h as i32);
        if inside {
            return Some(rect);
        }
        fallback.get_or_insert(rect);
    }
    fallback
}

/// Masks the window's content view to the popover shape. A layer mask is
/// viewport-fixed and clips every layer the view draws.
pub fn apply_mask(
    window: &dyn iced::window::Window,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let handle = window.window_handle().map_err(|error| error.to_string())?;
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return Err("window is not backed by AppKit".to_string());
    };
    let view_ptr = appkit.ns_view.as_ptr().cast::<NSView>();
    if view_ptr.is_null() {
        return Err("null NSView".to_string());
    }
    let view = unsafe { &*view_ptr };
    view.setWantsLayer(true);
    let layer = view
        .layer()
        .ok_or_else(|| "NSView has no layer".to_string())?;

    let path = objc2_core_graphics::CGMutablePath::new();
    // `mask_segments` is in bottom-left coordinates while the window's content
    // layer is top-left, so the path is flipped vertically here.
    let flip = |y: f64| height - y;
    unsafe {
        for segment in mask_segments(width, height) {
            match segment {
                PathSegment::Move(x, y) => objc2_core_graphics::CGMutablePath::move_to_point(
                    Some(&path),
                    std::ptr::null(),
                    x,
                    flip(y),
                ),
                PathSegment::Line(x, y) => objc2_core_graphics::CGMutablePath::add_line_to_point(
                    Some(&path),
                    std::ptr::null(),
                    x,
                    flip(y),
                ),
                PathSegment::Quad(cx, cy, x, y) => {
                    objc2_core_graphics::CGMutablePath::add_quad_curve_to_point(
                        Some(&path),
                        std::ptr::null(),
                        cx,
                        flip(cy),
                        x,
                        flip(y),
                    )
                }
                PathSegment::Close => {
                    objc2_core_graphics::CGMutablePath::close_subpath(Some(&path))
                }
            }
        }

        let shape = CAShapeLayer::new();
        shape.setPath(Some(&path));
        shape.setFrame(layer.bounds());
        layer.setMask(Some(&shape));
    }

    Ok(())
}

fn login_service() -> AppService {
    AppService::new(ServiceType::MainApp)
}

pub fn login_status() -> Result<LoginItemStatus, LoginItemError> {
    let status = login_service().status();
    Ok(LoginItemStatus {
        enabled: status == ServiceStatus::Enabled,
        needs_approval: status == ServiceStatus::RequiresApproval,
    })
}

pub fn set_login_item(enabled: bool) -> Result<LoginItemStatus, LoginItemError> {
    let service = login_service();

    if enabled {
        if let Err(error) = service.register() {
            let status = service.status();
            if matches!(
                status,
                ServiceStatus::NotRegistered | ServiceStatus::NotFound
            ) {
                return Err(LoginItemError::Os {
                    message: error.to_string(),
                });
            }
        }
    } else {
        let _ = service.unregister();
    }

    login_status()
}

/// One-time upgrade from the v0.1.x LaunchAgent to `SMAppService`. The old
/// agent is removed only after the modern login item is registered.
pub fn migrate_launch_agent() -> Result<(), LoginItemError> {
    if cfg!(debug_assertions) {
        return Ok(());
    }
    let Some(home) = dirs::home_dir() else {
        return Ok(());
    };
    let plist = home
        .join("Library")
        .join("LaunchAgents")
        .join("boring-signal.plist");
    if !plist.exists() {
        return Ok(());
    }

    let service = login_service();
    let status = service.status();
    if matches!(
        status,
        ServiceStatus::NotRegistered | ServiceStatus::NotFound
    ) && service.register().is_err()
    {
        return Err(LoginItemError::Os {
            message: "could not register the login item".to_string(),
        });
    }

    std::fs::remove_file(&plist).map_err(|error| LoginItemError::Os {
        message: error.to_string(),
    })
}

pub fn open_login_items_pane() {
    AppService::open_system_settings_login_items();
}
