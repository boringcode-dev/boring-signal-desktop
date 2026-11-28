pub const MAIN_WIDTH: f64 = 420.0;
#[cfg(target_os = "macos")]
pub const MAIN_HEIGHT: f64 = 650.0;
#[cfg(not(target_os = "macos"))]
pub const MAIN_HEIGHT: f64 = 640.0;
pub const SETTINGS_WIDTH: f64 = 420.0;
#[cfg(target_os = "macos")]
pub const SETTINGS_HEIGHT: f64 = 320.0;
#[cfg(not(target_os = "macos"))]
pub const SETTINGS_HEIGHT: f64 = 310.0;

#[cfg(target_os = "macos")]
const CORNER_RADIUS: f64 = 12.0;
#[cfg(target_os = "macos")]
const ARROW_WIDTH: f64 = 18.0;
#[cfg(target_os = "macos")]
const ARROW_HEIGHT: f64 = 10.0;

/// A path command in the webview's bottom-left coordinate space, consumed by
/// the macOS layer mask. Kept platform-free so the shape is unit-tested.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Close,
}

#[cfg(target_os = "macos")]
pub fn mask_segments(width: f64, height: f64) -> Vec<PathSegment> {
    let top = height - ARROW_HEIGHT;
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

pub fn css() -> String {
    #[cfg(target_os = "macos")]
    {
        format!(
            "html {{\n  background-color: var(--bg) !important;\n}}\n\
             .site-footer {{\n  display: none !important;\n}}\n\
             html::after {{\n  content: \"\";\n  position: fixed;\n  top: 0;\n  \
             left: 0;\n  right: 0;\n  height: {arrow}px;\n  background: var(--bg);\n  \
             z-index: 2147483647;\n  pointer-events: none;\n}}\n\
             body {{\n  background-color: transparent !important;\n  \
             padding-top: {arrow}px !important;\n}}",
            arrow = ARROW_HEIGHT
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        "html {\n  background-color: var(--bg) !important;\n}\n\
         .site-footer {\n  display: none !important;\n}"
            .to_string()
    }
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

const CARD_CLICK_SCRIPT: &str = r#"(() => {
  const root = document.documentElement;
  const previewEnabled = () => root.classList.contains("is-article-preview-enabled");
  addEventListener("click", (event) => {
    if (previewEnabled()) return;
    const target = event.target;
    if (!(target instanceof Element)) return;
    const card = target.closest(".item-card");
    if (!card) return;
    if (target.closest("button")) return;
    const link = card.querySelector(".item-title a");
    if (!link || !link.href) return;
    event.preventDefault();
    event.stopPropagation();
    location.href = link.href;
  }, true);
})();"#;

/// The feed window gets an extra click policy: with article preview disabled,
/// any card click navigates to the article URL, which the Rust navigation
/// handler turns into a default-browser open. With preview enabled the site's
/// own preview handler keeps control.
pub fn feed_initialization_script() -> String {
    format!("{}\n{}", initialization_script(), CARD_CLICK_SCRIPT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn mask_matches_the_popover_shape() {
        assert_eq!(
            mask_segments(MAIN_WIDTH, MAIN_HEIGHT),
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

    #[cfg(target_os = "macos")]
    #[test]
    fn settings_mask_uses_its_own_size() {
        let segments = mask_segments(SETTINGS_WIDTH, SETTINGS_HEIGHT);
        assert_eq!(segments[0], PathSegment::Move(12.0, SETTINGS_HEIGHT - 10.0));
        assert!(segments.contains(&PathSegment::Line(SETTINGS_WIDTH / 2.0, SETTINGS_HEIGHT)));
    }

    #[test]
    fn css_hides_the_site_footer() {
        let css = css();
        assert!(css.contains(".site-footer"));
        assert!(css.contains("display: none !important"));
    }

    #[test]
    fn feed_script_navigates_cards_when_preview_is_disabled() {
        let script = feed_initialization_script();
        assert!(script.contains(".item-card"));
        assert!(script.contains("is-article-preview-enabled"));
        assert!(!initialization_script().contains(".item-card"));
    }

    #[cfg(target_os = "macos")]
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
