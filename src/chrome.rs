use crate::app::{CORNER_RADIUS, POINTER_H};

const ARROW_WIDTH: f64 = 18.0;

/// A path command in the window's bottom-left coordinate space, consumed by the
/// macOS layer mask. Kept platform-free so the shape is unit-tested.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Close,
}

pub fn mask_segments(width: f64, height: f64) -> Vec<PathSegment> {
    let top = height - POINTER_H;
    let center = width / 2.0;
    let arrow_left = center - ARROW_WIDTH / 2.0;
    let arrow_right = center + ARROW_WIDTH / 2.0;
    let right = width - CORNER_RADIUS;
    let inner_top = top - CORNER_RADIUS;
    let inner_bottom = CORNER_RADIUS;
    vec![
        PathSegment::Move(CORNER_RADIUS, top),
        PathSegment::Line(arrow_left, top),
        PathSegment::Line(center, height),
        PathSegment::Line(arrow_right, top),
        PathSegment::Line(right, top),
        PathSegment::Quad(width, top, width, inner_top),
        PathSegment::Line(width, inner_bottom),
        PathSegment::Quad(width, 0.0, right, 0.0),
        PathSegment::Line(CORNER_RADIUS, 0.0),
        PathSegment::Quad(0.0, 0.0, 0.0, inner_bottom),
        PathSegment::Line(0.0, inner_top),
        PathSegment::Quad(0.0, top, CORNER_RADIUS, top),
        PathSegment::Close,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_matches_the_popover_shape() {
        assert_eq!(
            mask_segments(420.0, 650.0),
            vec![
                PathSegment::Move(12.0, 640.0),
                PathSegment::Line(201.0, 640.0),
                PathSegment::Line(210.0, 650.0),
                PathSegment::Line(219.0, 640.0),
                PathSegment::Line(408.0, 640.0),
                PathSegment::Quad(420.0, 640.0, 420.0, 628.0),
                PathSegment::Line(420.0, 12.0),
                PathSegment::Quad(420.0, 0.0, 408.0, 0.0),
                PathSegment::Line(12.0, 0.0),
                PathSegment::Quad(0.0, 0.0, 0.0, 12.0),
                PathSegment::Line(0.0, 628.0),
                PathSegment::Quad(0.0, 640.0, 12.0, 640.0),
                PathSegment::Close,
            ]
        );
    }

    #[test]
    fn settings_mask_uses_its_own_size() {
        let segments = mask_segments(420.0, 320.0);
        assert_eq!(segments[0], PathSegment::Move(12.0, 320.0 - POINTER_H));
        assert!(segments.contains(&PathSegment::Line(210.0, 320.0)));
    }
}
