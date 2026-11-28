pub const WINDOW_WIDTH: f64 = 420.0;
pub const WINDOW_HEIGHT: f64 = 650.0;

const CORNER_RADIUS: f64 = 12.0;
const ARROW_WIDTH: f64 = 18.0;
const ARROW_HEIGHT: f64 = 10.0;

/// A path command in the webview's bottom-left coordinate space, consumed by
/// the macOS layer mask. Kept platform-free so the shape is unit-tested.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Close,
}

pub fn mask_segments() -> Vec<PathSegment> {
    let top = WINDOW_HEIGHT - ARROW_HEIGHT;
    let center = WINDOW_WIDTH / 2.0;
    let arrow_left = center - ARROW_WIDTH / 2.0;
    let arrow_right = center + ARROW_WIDTH / 2.0;
    let right = WINDOW_WIDTH - CORNER_RADIUS;
    let inner_top = top - CORNER_RADIUS;
    let inner_bottom = CORNER_RADIUS;
    vec![
        PathSegment::Move(CORNER_RADIUS, top),
        PathSegment::Line(arrow_left, top),
        PathSegment::Line(center, WINDOW_HEIGHT),
        PathSegment::Line(arrow_right, top),
        PathSegment::Line(right, top),
        PathSegment::Quad(WINDOW_WIDTH, top, WINDOW_WIDTH, inner_top),
        PathSegment::Line(WINDOW_WIDTH, inner_bottom),
        PathSegment::Quad(WINDOW_WIDTH, 0.0, right, 0.0),
        PathSegment::Line(CORNER_RADIUS, 0.0),
        PathSegment::Quad(0.0, 0.0, 0.0, inner_bottom),
        PathSegment::Line(0.0, inner_top),
        PathSegment::Quad(0.0, top, CORNER_RADIUS, top),
        PathSegment::Close,
    ]
}

pub fn css() -> String {
    format!(
        "html {{\n  background-color: var(--bg) !important;\n}}\n\
         html::after {{\n  content: \"\";\n  position: fixed;\n  top: 0;\n  \
         left: 0;\n  right: 0;\n  height: {arrow}px;\n  background: var(--bg);\n  \
         z-index: 2147483647;\n  pointer-events: none;\n}}\n\
         body {{\n  background-color: transparent !important;\n  \
         padding-top: {arrow}px !important;\n}}",
        arrow = ARROW_HEIGHT
    )
}

pub fn initialization_script() -> String {
    format!(
        r#"(() => {{
  const css = `{css}`;
  const inject = () => {{
    if (document.getElementById("signal-desktop-chrome")) return;
    const style = document.createElement("style");
    style.id = "signal-desktop-chrome";
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  }};
  if (document.documentElement) inject();
  else document.addEventListener("DOMContentLoaded", inject, {{ once: true }});
}})();"#,
        css = css()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_matches_the_popover_shape() {
        assert_eq!(
            mask_segments(),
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
    fn css_covers_the_pointer_strip_and_offsets_content() {
        let css = css();
        assert!(css.contains("background-color: var(--bg) !important"));
        assert!(css.contains("html::after"));
        assert!(css.contains("height: 10px"));
        assert!(css.contains("padding-top: 10px !important"));
    }

    #[test]
    fn chrome_script_injects_the_style_at_document_start() {
        let script = initialization_script();
        assert!(script.contains("signal-desktop-chrome"));
        assert!(script.contains("document.head || document.documentElement"));
        assert!(script.contains("DOMContentLoaded"));
    }
}
