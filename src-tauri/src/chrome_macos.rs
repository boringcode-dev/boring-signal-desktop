use objc2_app_kit::NSView;
use objc2_core_graphics::CGMutablePath;
use objc2_quartz_core::CAShapeLayer;
use tauri::WebviewWindow;

use crate::chrome::{mask_segments, PathSegment};

/// Masks the webview's host view to the popover shape. A layer mask is
/// viewport-fixed (unlike CSS clip-path, which scrolls with the page) and
/// clips top-layer content such as dialog backdrops.
pub fn apply_mask(window: &WebviewWindow) -> Result<(), String> {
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
        for segment in mask_segments() {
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
