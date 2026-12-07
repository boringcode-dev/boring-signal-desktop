pub const MAIN_WIDTH: f64 = 420.0;
#[cfg(target_os = "macos")]
pub const MAIN_HEIGHT: f64 = 650.0;
#[cfg(not(target_os = "macos"))]
pub const MAIN_HEIGHT: f64 = 640.0;
pub const MAIN_ZOOM: f64 = 0.9;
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

// The site pads `.footer-actions` 0.5rem above and below the View more
// button, but drops the page body's bottom padding when the site footer is
// hidden there. Give the page body the site's own section-gap bottom space
// and drop the row's bottom padding, so the button stays centred between the
// divider and the window edge and pages without the row still close with the
// same space.
//
// With the site footer hidden, the notifications page would end on the last
// entry's bottom rule. Drop it unless View more follows, where it divides the
// list from the button exactly as on the feed.
pub fn css() -> String {
    #[cfg(target_os = "macos")]
    {
        format!(
            "html {{\n  background-color: var(--bg) !important;\n}}\n\
             .site-footer {{\n  display: none !important;\n}}\n\
             .page-body {{\n  padding-bottom: max(0.5rem, env(safe-area-inset-bottom)) !important;\n}}\n\
             .footer-actions {{\n  padding-bottom: 0 !important;\n}}\n\
             .notifications-body:not(.has-more) .notifications-list > .briefing-entry:last-child {{\n  \
             border-bottom: none !important;\n}}\n\
             html::after {{\n  content: \"\";\n  position: fixed;\n  top: 0;\n  \
             left: 0;\n  right: 0;\n  height: {arrow}px;\n  background: var(--bg);\n  \
             z-index: 2147483646;\n  pointer-events: none;\n}}\n\
             .signal-desktop-border {{\n  position: fixed;\n  inset: 0;\n  \
             width: 100%;\n  height: 100%;\n  pointer-events: none;\n  \
             z-index: 2147483647;\n}}\n\
             .signal-desktop-border path {{\n  fill: none;\n  \
             stroke: color-mix(in srgb, var(--border, rgba(127, 127, 127, 0.4)) 72%, transparent);\n  \
             stroke-width: 2;\n  stroke-linejoin: round;\n}}\n\
             body {{\n  background-color: transparent !important;\n  \
             padding-top: {arrow}px !important;\n}}\n\
             @media (max-width: 900px) {{\n  .preview-panel-header {{\n    \
             padding-top: calc(max(var(--preview-panel-padding, 0.75rem), env(safe-area-inset-top)) + 12px) !important;\n  }}\n}}",
            arrow = ARROW_HEIGHT
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        "html {\n  background-color: var(--bg) !important;\n}\n\
         .site-footer {\n  display: none !important;\n}\n\
         .page-body {\n  padding-bottom: max(0.5rem, env(safe-area-inset-bottom)) !important;\n}\n\
         .footer-actions {\n  padding-bottom: 0 !important;\n}\n\
         .notifications-body:not(.has-more) .notifications-list > .briefing-entry:last-child {\n  \
         border-bottom: none !important;\n}"
            .to_string()
    }
}

/// The mask shape as an SVG `d` attribute in top-left coordinates.
#[cfg(target_os = "macos")]
fn svg_path(width: f64, height: f64) -> String {
    let mut path = String::new();
    for segment in mask_segments(width, height) {
        if !path.is_empty() {
            path.push(' ');
        }
        match segment {
            PathSegment::Move(x, y) => {
                path.push_str(&format!("M{x} {}", height - y));
            }
            PathSegment::Line(x, y) => {
                path.push_str(&format!("L{x} {}", height - y));
            }
            PathSegment::Quad(cx, cy, x, y) => {
                path.push_str(&format!("Q{cx} {} {x} {}", height - cy, height - y));
            }
            PathSegment::Close => path.push('Z'),
        }
    }
    path
}

/// A fixed SVG overlay that strokes the popover outline with the page's own
/// border colour, so the window edge matches whichever site theme is active.
/// The stroke's outer half is clipped by the window mask, leaving a hairline.
/// `preserveAspectRatio="none"` keeps it aligned under page zoom.
#[cfg(target_os = "macos")]
fn border_svg(width: f64, height: f64) -> String {
    format!(
        r#"<svg id="signal-desktop-border" class="signal-desktop-border" aria-hidden="true" focusable="false" viewBox="0 0 {width} {height}" preserveAspectRatio="none"><path d="{path}" /></svg>"#,
        path = svg_path(width, height)
    )
}

fn base_script(width: f64, height: f64) -> String {
    #[cfg(target_os = "macos")]
    let border = border_svg(width, height);
    #[cfg(not(target_os = "macos"))]
    let border = {
        let _ = (width, height);
        String::new()
    };

    format!(
        r#"(() => {{
  const css = `{css}`;
  const border = `{border}`;
  const injectStyle = () => {{
    if (document.getElementById("signal-desktop-chrome")) return;
    const style = document.createElement("style");
    style.id = "signal-desktop-chrome";
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  }};
  const injectBorder = () => {{
    if (!border || !document.body) return;
    if (document.getElementById("signal-desktop-border")) return;
    document.body.insertAdjacentHTML("beforeend", border);
  }};
  const start = () => {{
    injectStyle();
    injectBorder();
  }};
  if (document.documentElement) injectStyle();
  if (document.body) injectBorder();
  else document.addEventListener("DOMContentLoaded", start, {{ once: true }});
}})();"#,
        css = css(),
        border = border
    )
}

pub fn initialization_script() -> String {
    base_script(SETTINGS_WIDTH, SETTINGS_HEIGHT)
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

// WebKit drops anchor `target="_blank"` activations before the navigation
// delegate in this embedded webview, so those clicks never reach the Rust
// policy. Retarget http(s) links to the current frame: the navigation handler
// then sends same-origin URLs in-WebView and everything else to the browser.
const LINK_TARGET_SCRIPT: &str = r#"(() => {
  addEventListener("click", (event) => {
    if (event.defaultPrevented) return;
    const target = event.target;
    if (!(target instanceof Element)) return;
    const link = target.closest("a[target]");
    if (!link) return;
    const name = link.getAttribute("target");
    if (!name || name === "_self" || name === "_top") return;
    const url = new URL(link.href, location.href);
    if (url.protocol !== "http:" && url.protocol !== "https:") return;
    link.setAttribute("target", "_self");
  }, true);
})();"#;

/// The feed window gets two extra click policies on top of the chrome style:
/// with article preview disabled, any card click navigates to the article URL;
/// and new-window links are retargeted so the Rust navigation handler sees
/// them. Both end in the default browser only for external URLs.
pub fn feed_initialization_script() -> String {
    format!(
        "{}\n{}\n{}",
        base_script(MAIN_WIDTH, MAIN_HEIGHT),
        CARD_CLICK_SCRIPT,
        LINK_TARGET_SCRIPT
    )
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
    fn css_centres_the_view_more_button() {
        let css = css();
        assert!(css.contains(".footer-actions"));
        assert!(css.contains("padding-bottom: 0 !important"));
        assert!(css.contains(".page-body"));
        assert!(css.contains("padding-bottom: max(0.5rem, env(safe-area-inset-bottom)) !important"));
    }

    #[test]
    fn css_drops_the_closing_notification_rule_without_view_more() {
        let css = css();
        assert!(css.contains(
            ".notifications-body:not(.has-more) .notifications-list > .briefing-entry:last-child"
        ));
        assert!(css.contains("border-bottom: none !important"));
    }

    #[test]
    fn feed_script_navigates_cards_when_preview_is_disabled() {
        let script = feed_initialization_script();
        assert!(script.contains(".item-card"));
        assert!(script.contains("is-article-preview-enabled"));
        assert!(!initialization_script().contains(".item-card"));
    }

    #[test]
    fn feed_script_retargets_new_window_links() {
        let script = feed_initialization_script();
        assert!(script.contains("a[target]"));
        assert!(script.contains(r#"link.setAttribute("target", "_self")"#));
        assert!(script.contains(r#"url.protocol !== "http:""#));
        assert!(!initialization_script().contains("a[target]"));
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

    #[cfg(target_os = "macos")]
    #[test]
    fn svg_path_traces_the_mask_shape() {
        assert_eq!(
            svg_path(MAIN_WIDTH, MAIN_HEIGHT),
            "M12 10 L201 10 L210 0 L219 10 L408 10 Q420 10 420 22 L420 638 \
             Q420 650 408 650 L12 650 Q0 650 0 638 L0 22 Q0 10 12 10 Z"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn border_svg_matches_the_window_size() {
        let svg = border_svg(SETTINGS_WIDTH, SETTINGS_HEIGHT);
        assert!(svg.contains(r#"id="signal-desktop-border""#));
        assert!(svg.contains(&format!(
            r#"viewBox="0 0 {SETTINGS_WIDTH} {SETTINGS_HEIGHT}""#
        )));
        assert!(svg.contains(r#"preserveAspectRatio="none""#));
        assert!(svg.contains("M12 10"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn css_draws_a_themed_border_and_clears_the_arrow() {
        let css = css();
        assert!(css.contains(".signal-desktop-border"));
        assert!(css.contains("stroke: color-mix(in srgb, var(--border"));
        assert!(css.contains("z-index: 2147483647"));
        assert!(css.contains("z-index: 2147483646"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn css_pushes_the_preview_header_below_the_arrow() {
        let css = css();
        assert!(css.contains("@media (max-width: 900px)"));
        assert!(css.contains(".preview-panel-header"));
        assert!(css.contains("padding-top: calc(max(var(--preview-panel-padding"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn chrome_script_appends_the_border_overlay() {
        let script = initialization_script();
        assert!(script.contains("signal-desktop-border"));
        assert!(script.contains(r#"insertAdjacentHTML("beforeend", border)"#));
        assert!(script.contains(&format!(
            r#"viewBox="0 0 {SETTINGS_WIDTH} {SETTINGS_HEIGHT}""#
        )));

        let feed = feed_initialization_script();
        assert!(feed.contains(&format!(r#"viewBox="0 0 {MAIN_WIDTH} {MAIN_HEIGHT}""#)));
    }
}
