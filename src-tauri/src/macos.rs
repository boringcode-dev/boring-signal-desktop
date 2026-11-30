use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEvent, NSScreen, NSView};
use objc2_core_graphics::CGMutablePath;
use objc2_quartz_core::CAShapeLayer;
use tauri::{AppHandle, WebviewWindow};

use crate::chrome::{mask_segments, PathSegment};

/// The mouse location in global top-left logical points. Used to resolve which
/// display a menu-bar click belongs to when displays have different scales.
pub fn cursor_location() -> Option<(f64, f64)> {
    let mtm = MainThreadMarker::new()?;
    let location = NSEvent::mouseLocation();
    let screens = NSScreen::screens(mtm);
    let primary = screens.firstObject()?;
    let height = primary.frame().size.height;
    Some((location.x, height - location.y))
}

/// Makes the Accessory app active before showing the popover. Without this,
/// the window can be shown without becoming key, and the focus-loss handler
/// hides it immediately.
pub fn activate_app(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        if let Some(mtm) = MainThreadMarker::new() {
            NSApplication::sharedApplication(mtm).activate();
        }
    });
}

/// Masks the webview's host view to the popover shape. A layer mask is
/// viewport-fixed (unlike CSS clip-path, which scrolls with the page) and
/// clips top-layer content such as dialog backdrops.
pub fn apply_mask(window: &WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    let view_ptr = window.ns_view().map_err(|error| error.to_string())?;
    if view_ptr.is_null() {
        return Err("null NSView".to_string());
    }
    let view = unsafe { &*view_ptr.cast::<NSView>() };
    view.setWantsLayer(true);
    let layer = view
        .layer()
        .ok_or_else(|| "NSView has no layer".to_string())?;

    let path = CGMutablePath::new();
    unsafe {
        for segment in mask_segments(width, height) {
            match segment {
                PathSegment::Move(x, y) => {
                    CGMutablePath::move_to_point(Some(&path), std::ptr::null(), x, y)
                }
                PathSegment::Line(x, y) => {
                    CGMutablePath::add_line_to_point(Some(&path), std::ptr::null(), x, y)
                }
                PathSegment::Quad(cx, cy, x, y) => CGMutablePath::add_quad_curve_to_point(
                    Some(&path),
                    std::ptr::null(),
                    cx,
                    cy,
                    x,
                    y,
                ),
                PathSegment::Close => CGMutablePath::close_subpath(Some(&path)),
            }
        }

        let shape = CAShapeLayer::new();
        shape.setPath(Some(&path));
        shape.setFrame(layer.bounds());
        layer.setMask(Some(&shape));
    }

    Ok(())
}
