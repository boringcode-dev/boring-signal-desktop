use tray_icon::TrayIcon;

use crate::app::POINTER_H;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

pub fn tray_rect(icon: &TrayIcon) -> Option<Rect> {
    let rect = icon.rect()?;
    let scale = scale_factor();
    let logical = rect.position.to_logical::<f64>(scale);
    let size = rect.size.to_logical::<f64>(scale);
    Some(Rect {
        x: logical.x.round() as i32,
        y: logical.y.round() as i32,
        w: size.width.round().max(0.0) as u32,
        h: size.height.round().max(0.0) as u32,
    })
}

/// The monitor under `point`, in global top-left coordinates.
#[cfg(target_os = "macos")]
pub fn monitor_rect(point: (f64, f64)) -> Option<Rect> {
    crate::macos::display_bounds(point)
}

#[cfg(not(target_os = "macos"))]
pub fn monitor_rect(_point: (f64, f64)) -> Option<Rect> {
    None
}

pub fn place_popover(
    anchor: Option<Rect>,
    cursor: Option<(f64, f64)>,
    win: (u32, u32),
    monitor: Rect,
) -> (i32, i32) {
    let (anchor_x, anchor_y, anchor_w, anchor_h) = match anchor {
        Some(rect) => (
            f64::from(rect.x),
            f64::from(rect.y),
            f64::from(rect.w),
            f64::from(rect.h),
        ),
        None => match cursor {
            Some((x, y)) => (x, y, 0.0, 0.0),
            None => (
                f64::from(monitor.x) + f64::from(monitor.w) / 2.0,
                f64::from(monitor.y + monitor.h as i32),
                0.0,
                0.0,
            ),
        },
    };

    let win_w = f64::from(win.0);
    let win_h = f64::from(win.1);
    let min_x = f64::from(monitor.x);
    let min_y = f64::from(monitor.y);
    let max_x = (min_x + f64::from(monitor.w) - win_w).max(min_x);
    let max_y = (min_y + f64::from(monitor.h) - win_h).max(min_y);

    let x = (anchor_x + anchor_w / 2.0 - win_w / 2.0)
        .min(max_x)
        .max(min_x);
    let y = (anchor_y + anchor_h - POINTER_H).min(max_y).max(min_y);
    (x.round() as i32, y.round() as i32)
}

#[cfg(target_os = "macos")]
fn scale_factor() -> f64 {
    crate::macos::main_screen_scale()
}

#[cfg(not(target_os = "macos"))]
fn scale_factor() -> f64 {
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(x: i32, y: i32, w: u32, h: u32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn centers_under_the_tray_and_clamps_to_the_left_edge() {
        assert_eq!(
            place_popover(
                Some(Rect {
                    x: 100,
                    y: 0,
                    w: 30,
                    h: 24
                }),
                None,
                (420, 650),
                monitor(0, 0, 1440, 900)
            ),
            (0, 14)
        );
    }

    #[test]
    fn clamps_to_the_monitors_right_edge() {
        assert_eq!(
            place_popover(
                Some(Rect {
                    x: 1400,
                    y: 0,
                    w: 30,
                    h: 24
                }),
                None,
                (420, 650),
                monitor(0, 0, 1440, 900)
            ),
            (1440 - 420, 14)
        );
    }

    #[test]
    fn clamps_to_the_bottom_edge_by_sliding_up() {
        assert_eq!(
            place_popover(
                Some(Rect {
                    x: 600,
                    y: 800,
                    w: 30,
                    h: 24
                }),
                None,
                (420, 650),
                monitor(0, 0, 1440, 900)
            ),
            (405, 900 - 650)
        );
    }

    #[test]
    fn anchors_at_the_cursor_without_a_tray_rect() {
        assert_eq!(
            place_popover(
                None,
                Some((500.0, 300.0)),
                (420, 650),
                monitor(0, 0, 1440, 900)
            ),
            (500 - 210, 900 - 650)
        );
    }

    #[test]
    fn falls_back_to_the_monitors_bottom_center() {
        assert_eq!(
            place_popover(None, None, (420, 650), monitor(0, 0, 1440, 900)),
            (1440 / 2 - 210, 900 - 650)
        );
    }

    #[test]
    fn keeps_the_pointer_overlapping_the_icon() {
        let placed = place_popover(
            Some(Rect {
                x: 600,
                y: 0,
                w: 30,
                h: 24,
            }),
            None,
            (420, 650),
            monitor(0, 0, 1440, 900),
        );
        assert_eq!(placed.1, 24 - POINTER_H as i32);
    }
}
