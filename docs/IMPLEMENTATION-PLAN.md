# signal. Desktop Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a macOS menu-bar app that shows the live `signal.` feed in a tray-anchored popover, using Tauri v2 so Windows and Linux stay possible.

**Architecture:** A Tauri v2 app with no local frontend. A programmatically created borderless `WebviewWindow` loads `https://signal.boringcode.dev`; Rust owns the tray, window placement, external-link routing, and staleness reload. There are no web-app changes and no native storage.

**Tech Stack:** Rust (edition 2021), Tauri v2 with the `tray-icon` and `image-png` features, `tauri-plugin-opener`, `tauri-plugin-positioner`, `tauri-plugin-autostart`, the `url` crate, and Node only to run the pinned `@tauri-apps/cli`.

**Spec:** `/Users/eddie/code/boringcode-dev/boring-signal-desktop/docs/DESIGN.md`

## Global Constraints

- Repo root: `/Users/eddie/code/boringcode-dev/boring-signal-desktop`; branch `main`; Conventional Commits.
- Production URL is exactly `https://signal.boringcode.dev`; `SIGNAL_DESKTOP_URL` may override it only with an `http`/`https` URL that has a host.
- Window: 420×640 logical, borderless, always-on-top, non-resizable, shadow on, label `main`.
- Staleness threshold: 600 seconds. Quick reopen keeps page state; a later reopen reloads.
- Tray: left-click always toggles the window; right-click always opens the menu with `reload`, `open`, `autostart`, `quit`.
- Only `http`/`https` URLs ever reach the OS opener. No IPC is exposed to remote content (`withGlobalTauri` false, no remote-domain IPC).
- macOS uses `ActivationPolicy::Accessory` (no Dock icon). All other behavior must stay cross-platform.
- Escape-to-close, offline caching, notifications, signing, notarization, and auto-update are out of scope.
- No edits to `../boring-signal`; no changes to its API or CORS policy.
- Every Rust task ends with `cargo fmt --check`, `cargo clippy -- -D warnings`, and `cargo test`.
- Tauri v2 only. Use the APIs named in this plan (`WebviewUrl::External`, `on_navigation`, `on_new_window`, `TrayIconBuilder`, `Position::TrayBottomCenter`).

## Review Focus

1. **Cross-origin link click** — exactly one browser window opens and the app stays on the feed (no in-app navigation, no double-open). Task 3 manual check.
2. **Freshness on reopen** — a quick tray toggle preserves an open preview/search/scroll; a reopen after more than 10 minutes reloads. Task 5 manual check.
3. **Offline launch and recovery** — with no network the window shows the WebView error, and tray Reload recovers after connectivity returns. Task 6 manual check.
4. **Secondary display or screen edge** — the popover is fully visible under the tray icon. Task 4 unit test plus manual check.
5. **Launch at Login accuracy** — the checkbox reflects the actual login item, and disabling removes it. Task 6 manual check (never enable autostart from a dev build).

---

### Task 1: Scaffold the Tauri v2 App and Smoke-Test the WebView

**Files:**
- Create: `.gitignore`
- Create: `package.json`
- Create: `README.md`
- Create: `ui/index.html`
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/build.rs`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/capabilities/default.json`
- Create: `src-tauri/src/main.rs`
- Create: `src-tauri/src/lib.rs`
- Create: `src-tauri/icons/*` (generated, plus committed source images)

**Interfaces:**
- Consumes: none.
- Produces: `signal_desktop_lib::run()`, the `main` window label, and a buildable `signal.app`.

- [ ] **Step 1: Initialize the repository**

```bash
cd /Users/eddie/code/boringcode-dev/boring-signal-desktop
git init -b main
```

Write `.gitignore`:

```gitignore
node_modules/
src-tauri/target/
.DS_Store
```

- [ ] **Step 2: Write `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/build.rs`**

`package.json`:

```json
{
  "name": "signal-desktop",
  "private": true,
  "version": "0.1.0",
  "scripts": {
    "tauri": "tauri",
    "dev": "tauri dev",
    "build": "tauri build",
    "build:app": "tauri build --bundles app"
  }
}
```

`src-tauri/Cargo.toml`:

```toml
[package]
name = "signal-desktop"
version = "0.1.0"
description = "signal. menu-bar reader"
edition = "2021"

[lib]
name = "signal_desktop_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["tray-icon", "image-png"] }
tauri-plugin-autostart = "2"
tauri-plugin-opener = "2"
tauri-plugin-positioner = { version = "2", features = ["tray-icon"] }
url = "2"

[profile.release]
codegen-units = 1
lto = true
opt-level = "s"
panic = "abort"
strip = true
```

`src-tauri/build.rs`:

```rust
fn main() {
    tauri_build::build()
}
```

- [ ] **Step 3: Write the Tauri config, capability, and UI placeholder**

`src-tauri/tauri.conf.json`:

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "signal",
  "version": "0.1.0",
  "identifier": "dev.boringcode.signal-desktop",
  "build": {
    "frontendDist": "../ui"
  },
  "app": {
    "windows": [],
    "withGlobalTauri": false,
    "security": {
      "csp": null
    }
  },
  "bundle": {
    "active": true,
    "targets": "all",
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ]
  }
}
```

`src-tauri/capabilities/default.json`:

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "Default capability for the signal desktop window",
  "windows": ["main"],
  "permissions": ["core:default"]
}
```

`ui/index.html` (bundler placeholder; the app never displays it):

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <title>signal.</title>
  </head>
  <body>
    signal. desktop shell placeholder.
  </body>
</html>
```

- [ ] **Step 4: Install the pinned Tauri CLI**

```bash
npm install --save-dev @tauri-apps/cli@^2
```

Expected: `package.json` gains a `devDependencies` entry and `package-lock.json` is created. Commit the lockfile.

- [ ] **Step 5: Write the smoke-test window**

`src-tauri/src/main.rs`:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    signal_desktop_lib::run();
}
```

`src-tauri/src/lib.rs`:

```rust
use tauri::{WebviewUrl, WebviewWindowBuilder};

const PRODUCTION_URL: &str = "https://signal.boringcode.dev";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let url = PRODUCTION_URL.parse().expect("valid production URL");
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("signal.")
                .inner_size(420.0, 640.0)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 6: Generate app icons and the tray source**

```bash
mkdir -p src-tauri/icons
cp ../boring-signal/web-static/icon-512.png src-tauri/icons/source.png
sips -z 1024 1024 src-tauri/icons/source.png --out src-tauri/icons/source-1024.png
npx tauri icon src-tauri/icons/source-1024.png
```

Expected: `src-tauri/icons/` contains `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.icns`, `icon.ico`, and mobile variants. Keep `source.png` and `source-1024.png`; the README will record provenance in Task 6.

- [ ] **Step 7: Format and lint**

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: format check passes, clippy reports no warnings, and `cargo test` reports 0 tests.

- [ ] **Step 8: Smoke-test in development**

```bash
npm run dev
```

Expected: a 420×640 window opens and shows the signal feed. Stop with Ctrl+C.

- [ ] **Step 9: Smoke-test the release bundle**

```bash
npm run build:app
open src-tauri/target/release/bundle/macos/signal.app
```

Expected: the `.app` launches and shows the same feed. Quit it.

- [ ] **Step 10: Commit**

```bash
git add -A
git commit -m "chore: scaffold tauri desktop app"
```

---

### Task 2: Add the URL Navigation Policy

**Files:**
- Create: `src-tauri/src/navigation.rs`
- Modify: `src-tauri/src/lib.rs` (add `pub mod navigation;`)

**Interfaces:**
- Consumes: none.
- Produces:
  - `navigation::PRODUCTION_URL: &str`
  - `navigation::Navigation` — `Internal | External | Ignore`
  - `navigation::app_url_from_env(value: Option<&str>) -> url::Url`
  - `navigation::classify_navigation(target: &url::Url, app_url: &url::Url) -> Navigation`

- [ ] **Step 1: Write the failing tests and stubs**

Create `src-tauri/src/navigation.rs` with this skeleton (including the test module below):

```rust
use url::Url;

pub const PRODUCTION_URL: &str = "https://signal.boringcode.dev";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Navigation {
    Internal,
    External,
    Ignore,
}

pub fn app_url_from_env(_value: Option<&str>) -> Url {
    unimplemented!()
}

pub fn classify_navigation(_target: &Url, _app_url: &Url) -> Navigation {
    unimplemented!()
}
```

Then append this test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    fn url(raw: &str) -> Url {
        Url::parse(raw).unwrap()
    }

    #[test]
    fn defaults_to_production_url() {
        assert_eq!(app_url_from_env(None).as_str(), PRODUCTION_URL);
        assert_eq!(app_url_from_env(Some("not a url")).as_str(), PRODUCTION_URL);
        assert_eq!(app_url_from_env(Some("ftp://example.com")).as_str(), PRODUCTION_URL);
    }

    #[test]
    fn accepts_local_http_override() {
        assert_eq!(app_url_from_env(Some("http://127.0.0.1:8788")).as_str(), "http://127.0.0.1:8788/");
    }

    #[test]
    fn same_origin_is_internal() {
        let app = url("https://signal.boringcode.dev");
        assert_eq!(classify_navigation(&url("https://signal.boringcode.dev/?source=github"), &app), Navigation::Internal);
        assert_eq!(classify_navigation(&url("https://signal.boringcode.dev/static/style.css?v=1"), &app), Navigation::Internal);
    }

    #[test]
    fn other_origins_are_external() {
        let app = url("https://signal.boringcode.dev");
        assert_eq!(classify_navigation(&url("https://github.com/boringcode-dev"), &app), Navigation::External);
        assert_eq!(classify_navigation(&url("https://signal.boringcode.dev:8443/"), &app), Navigation::External);
        assert_eq!(classify_navigation(&url("http://signal.boringcode.dev/"), &app), Navigation::External);
        assert_eq!(classify_navigation(&url("https://news.ycombinator.com/item?id=1"), &app), Navigation::External);
    }

    #[test]
    fn non_http_schemes_are_ignored() {
        let app = url("https://signal.boringcode.dev");
        assert_eq!(classify_navigation(&url("mailto:hi@boringcode.dev"), &app), Navigation::Ignore);
        assert_eq!(classify_navigation(&url("about:blank"), &app), Navigation::Ignore);
        assert_eq!(classify_navigation(&url("file:///etc/passwd"), &app), Navigation::Ignore);
    }
}
```

Add `pub mod navigation;` to `src-tauri/src/lib.rs`.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cargo test --manifest-path src-tauri/Cargo.toml navigation
```

Expected: FAIL, with test panics from `not implemented`.

- [ ] **Step 3: Implement the policy**

`app_url_from_env` trims the value, parses it, keeps only `http`/`https` URLs with a host, and otherwise returns `PRODUCTION_URL`. `classify_navigation` returns `Ignore` for any non-`http(s)` scheme, `Internal` when `target.origin() == app_url.origin()`, and `External` otherwise.

- [ ] **Step 4: Run the tests to verify they pass**

```bash
cargo test --manifest-path src-tauri/Cargo.toml navigation
```

Expected: PASS (5 tests).

- [ ] **Step 5: Format, lint, and commit**

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
git add src-tauri/src/navigation.rs src-tauri/src/lib.rs
git commit -m "feat: add desktop URL navigation policy"
```

---

### Task 3: Load the Feed and Route Links

**Files:**
- Create: `src-tauri/src/window.rs`
- Modify: `src-tauri/src/lib.rs` (replace the smoke window; use `navigation`)

**Interfaces:**
- Consumes: `navigation::{app_url_from_env, classify_navigation, Navigation}`.
- Produces:
  - `window::MAIN_WINDOW: &str`
  - `window::create_main_window(app: &AppHandle, app_url: Url) -> tauri::Result<WebviewWindow>`
  - `window::open_external(app: &AppHandle, url: &Url)`

- [ ] **Step 1: Implement `src-tauri/src/window.rs`**

```rust
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::navigation::{classify_navigation, Navigation};

pub const MAIN_WINDOW: &str = "main";

pub fn create_main_window(app: &AppHandle, app_url: Url) -> tauri::Result<WebviewWindow> {
    let navigation_app = app.clone();
    let navigation_origin = app_url.clone();
    let new_window_app = app.clone();
    let new_window_origin = app_url.clone();

    WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::External(app_url))
        .title("signal.")
        .inner_size(420.0, 640.0)
        .decorations(false)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .on_navigation(move |url| match classify_navigation(url, &navigation_origin) {
            Navigation::Internal => true,
            Navigation::External => {
                open_external(&navigation_app, url);
                false
            }
            Navigation::Ignore => false,
        })
        .on_new_window(move |url, _features| {
            if matches!(
                classify_navigation(&url, &new_window_origin),
                Navigation::Internal | Navigation::External
            ) {
                open_external(&new_window_app, &url);
            }
            NewWindowResponse::Deny
        })
        .build()
}

pub fn open_external(app: &AppHandle, url: &Url) {
    if let Err(error) = app.opener().open_url(url.as_str(), None::<&str>) {
        eprintln!("failed to open external URL: {error}");
    }
}
```

- [ ] **Step 2: Wire it into `src-tauri/src/lib.rs`**

Replace the smoke-test setup with:

```rust
pub mod navigation;
mod window;

use navigation::app_url_from_env;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_url = app_url_from_env(std::env::var("SIGNAL_DESKTOP_URL").ok().as_deref());

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            window::create_main_window(app.handle(), app_url.clone())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: Format, lint, and test**

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: clean.

- [ ] **Step 4: Verify navigation manually**

Run `npm run dev`, then check:

1. The feed renders with web styling; source filters, search, and theme switching still work in-app.
2. Click a card title. The default browser opens the article, and the app window stays on the feed.
3. Click the footer GitHub link. The browser opens GitHub; the app stays put.
4. Click `View more`. It loads in-app.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/window.rs src-tauri/src/lib.rs
git commit -m "feat: load the signal feed in a desktop window"
```

---

### Task 4: Add the Tray, Window Lifecycle, and Placement

**Files:**
- Create: `src-tauri/src/state.rs`
- Create: `src-tauri/src/tray.rs`
- Create: `src-tauri/icons/tray-source.svg`
- Create: `src-tauri/icons/tray.png`
- Modify: `src-tauri/src/window.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `window::{create_main_window, MAIN_WINDOW}`, `navigation::app_url_from_env`.
- Produces:
  - `state::AppState::new(app_url: Url) -> AppState` with public `app_url: Url`
  - `window::show_window(app: &AppHandle)`
  - `window::hide_window(app: &AppHandle)`
  - `window::toggle_window(app: &AppHandle)`
  - `window::clamp_position(desired, window_size, monitor_position, monitor_size) -> PhysicalPosition<i32>`
  - `tray::setup_tray(app: &AppHandle) -> tauri::Result<()>`

- [ ] **Step 1: Write the failing clamp tests**

Append to `src-tauri/src/window.rs` (with `clamp_position` stubbed as `unimplemented!()` for now):

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_fitting_window_alone() {
        let position = PhysicalPosition::new(100, 50);
        assert_eq!(clamp_position(position, PhysicalSize::new(420, 640), PhysicalPosition::new(0, 0), PhysicalSize::new(1000, 800)), position);
    }

    #[test]
    fn clamps_overflowing_window() {
        assert_eq!(
            clamp_position(PhysicalPosition::new(900, 700), PhysicalSize::new(420, 640), PhysicalPosition::new(0, 0), PhysicalSize::new(1000, 800)),
            PhysicalPosition::new(580, 160)
        );
    }

    #[test]
    fn clamps_to_negative_origin_monitor() {
        assert_eq!(
            clamp_position(PhysicalPosition::new(-2000, -100), PhysicalSize::new(420, 640), PhysicalPosition::new(-1920, 0), PhysicalSize::new(1920, 1080)),
            PhysicalPosition::new(-1920, 0)
        );
    }
}
```

Add `use tauri::{PhysicalPosition, PhysicalSize};` to the top-level imports of `window.rs`.

- [ ] **Step 2: Run the tests to verify they fail, then implement**

```bash
cargo test --manifest-path src-tauri/Cargo.toml clamp
```

Expected: FAIL (`not implemented`).

Implement:

```rust
pub fn clamp_position(
    desired: PhysicalPosition<i32>,
    window_size: PhysicalSize<u32>,
    monitor_position: PhysicalPosition<i32>,
    monitor_size: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    let max_x = (monitor_position.x + monitor_size.width as i32 - window_size.width as i32)
        .max(monitor_position.x);
    let max_y = (monitor_position.y + monitor_size.height as i32 - window_size.height as i32)
        .max(monitor_position.y);
    PhysicalPosition::new(
        desired.x.min(max_x).max(monitor_position.x),
        desired.y.min(max_y).max(monitor_position.y),
    )
}

fn clamp_to_monitor(window: &WebviewWindow) {
    let (Ok(Some(monitor)), Ok(position), Ok(size)) = (
        window.current_monitor(),
        window.outer_position(),
        window.outer_size(),
    ) else {
        return;
    };
    let clamped = clamp_position(position, size, *monitor.position(), *monitor.size());
    if clamped != position {
        let _ = window.set_position(clamped);
    }
}
```

Run `cargo test --manifest-path src-tauri/Cargo.toml clamp` again; expected PASS (3 tests).

- [ ] **Step 3: Add show, hide, and toggle**

Add to `src-tauri/src/window.rs`:

```rust
pub fn show_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    let _ = window.move_window(Position::TrayBottomCenter);
    clamp_to_monitor(&window);
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn hide_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.hide();
    }
}

pub fn toggle_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide_window(app);
    } else {
        show_window(app);
    }
}
```

Add imports: `use tauri::Manager;` and `use tauri_plugin_positioner::{Position, WindowExt};`. Change the builder to `.visible(false)` so the tray is the only way to open it.

- [ ] **Step 4: Create `src-tauri/src/state.rs`**

```rust
use url::Url;

pub struct AppState {
    pub app_url: Url,
}

impl AppState {
    pub fn new(app_url: Url) -> Self {
        Self { app_url }
    }
}
```

- [ ] **Step 5: Create `src-tauri/src/tray.rs`**

```rust
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_positioner::on_tray_event;

use crate::state::AppState;
use crate::window::{toggle_window, MAIN_WINDOW};

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let reload = MenuItem::with_id(app, "reload", "Reload", true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open in Browser", true, None::<&str>)?;
    let separator_one = PredefinedMenuItem::separator(app)?;
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "Launch at Login",
        true,
        app.autolaunch().is_enabled().unwrap_or(false),
        None::<&str>,
    )?;
    let separator_two = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit signal.", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&reload, &open, &separator_one, &autostart, &separator_two, &quit],
    )?;

    let autostart_item = autostart.clone();
    TrayIconBuilder::with_id("main")
        .icon(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/tray.png"
        ))?)
        .icon_as_template(true)
        .tooltip("signal.")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            on_tray_event(tray.app_handle(), &event);
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_window(tray.app_handle());
            }
        })
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "reload" => {
                if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                    let _ = window.reload();
                }
            }
            "open" => {
                let url = app.state::<AppState>().app_url.clone();
                let _ = app.opener().open_url(url.as_str(), None::<&str>);
            }
            "autostart" => {
                let manager = app.autolaunch();
                let next = !manager.is_enabled().unwrap_or(false);
                let changed = if next {
                    manager.enable()
                } else {
                    manager.disable()
                };
                if changed.is_ok() {
                    let _ = autostart_item.set_checked(next);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
```

- [ ] **Step 6: Create the tray icon**

Write `src-tauri/icons/tray-source.svg` — a transparent background with black signal arcs, adapted from the web favicon:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <circle cx="18" cy="46" r="5" fill="#000000"/>
  <path d="M14 28a22 22 0 0 1 22 22" fill="none" stroke="#000000" stroke-linecap="round" stroke-width="7"/>
  <path d="M14 16a34 34 0 0 1 34 34" fill="none" stroke="#000000" stroke-linecap="round" stroke-width="7"/>
</svg>
```

Generate a PNG and copy a high-resolution result to the embedded tray asset:

```bash
npx tauri icon src-tauri/icons/tray-source.svg -o src-tauri/icons/tray-out
cp src-tauri/icons/tray-out/128x128.png src-tauri/icons/tray.png
rm -rf src-tauri/icons/tray-out
```

Verify `tray.png` has transparency and a black mark on a transparent background.

- [ ] **Step 7: Wire the app lifecycle in `src-tauri/src/lib.rs`**

```rust
pub mod navigation;
mod state;
mod tray;
mod window;

use navigation::app_url_from_env;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_url = app_url_from_env(std::env::var("SIGNAL_DESKTOP_URL").ok().as_deref());

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(state::AppState::new(app_url.clone()))
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            window::create_main_window(app.handle(), app_url.clone())?;
            tray::setup_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                window::hide_window(window.app_handle());
            }
            tauri::WindowEvent::Focused(false) if !cfg!(debug_assertions) => {
                window::hide_window(window.app_handle());
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 8: Format, lint, and test**

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: clean, including the three clamp tests.

- [ ] **Step 9: Verify the tray manually in development**

Run `npm run dev`, then check:

1. A monochrome template icon appears in the menu bar; there is no Dock icon.
2. Left-click the icon: the popover opens under it and the feed has focus.
3. Type in the search field. **If keystrokes do not register**, apply the focus contingency below.
4. Left-click the icon again: the popover hides.
5. Right-click the icon: the menu shows exactly Reload, Open in Browser, Launch at Login, Quit.
6. Reload reloads the page; Open in Browser opens the site and leaves the popover.
7. Clicking an external card link still opens the browser and leaves the app on the feed.

**Focus contingency:** if the search field cannot receive keystrokes under `ActivationPolicy::Accessory`, keep the policy but create the window as an `NSPanel`-backed panel with `can_become_key_window` through `tauri-nspanel` (macOS-only `#[cfg]` path); do not switch to `Regular`, which flashes a Dock icon. Record whichever path was used in the README.

- [ ] **Step 10: Commit**

```bash
git add src-tauri/src/state.rs src-tauri/src/tray.rs src-tauri/src/window.rs src-tauri/src/lib.rs src-tauri/icons/tray-source.svg src-tauri/icons/tray.png
git commit -m "feat: add menu-bar tray and popover lifecycle"
```

---

### Task 5: Reload When the Popover Is Stale

**Files:**
- Modify: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/window.rs`

**Interfaces:**
- Consumes: `AppState`, `window::{show_window, hide_window}`.
- Produces:
  - `state::STALE_AFTER: Duration` (600 seconds)
  - `state::is_stale(hidden_at: Instant, now: Instant, threshold: Duration) -> bool`
  - `AppState::mark_hidden(&self)`
  - `AppState::take_should_reload(&self) -> bool`

- [ ] **Step 1: Write the failing tests and stubs**

Add to `src-tauri/src/state.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::PRODUCTION_URL;
    use std::time::{Duration, Instant};

    fn app_url() -> Url {
        Url::parse(PRODUCTION_URL).unwrap()
    }

    #[test]
    fn stale_boundary() {
        let now = Instant::now();
        assert!(!is_stale(
            now - Duration::from_secs(599),
            now,
            STALE_AFTER
        ));
        assert!(is_stale(now - Duration::from_secs(600), now, STALE_AFTER));
    }

    #[test]
    fn take_should_reload_clears_state() {
        let state = AppState {
            app_url: app_url(),
            hidden_at: Mutex::new(Some(Instant::now() - STALE_AFTER)),
        };
        assert!(state.take_should_reload());
        assert!(!state.take_should_reload());
    }
}
```

Add `pub const STALE_AFTER: Duration = Duration::from_secs(600);`, the `hidden_at: Mutex<Option<Instant>>` field, `mark_hidden`, `take_should_reload`, and `is_stale` with `unimplemented!()` bodies. Import `PRODUCTION_URL` from `crate::navigation` in the test module.

- [ ] **Step 2: Run the tests to verify they fail**

```bash
cargo test --manifest-path src-tauri/Cargo.toml state
```

Expected: FAIL (`not implemented`).

- [ ] **Step 3: Implement the freshness state**

```rust
pub fn is_stale(hidden_at: Instant, now: Instant, threshold: Duration) -> bool {
    now.saturating_duration_since(hidden_at) >= threshold
}

impl AppState {
    pub fn mark_hidden(&self) {
        *self.hidden_at.lock().expect("hidden_at lock") = Some(Instant::now());
    }

    pub fn take_should_reload(&self) -> bool {
        self.hidden_at
            .lock()
            .expect("hidden_at lock")
            .take()
            .map(|hidden_at| is_stale(hidden_at, Instant::now(), STALE_AFTER))
            .unwrap_or(false)
    }
}
```

Update the `AppState` struct and `new` to initialize `hidden_at: Mutex::new(None)`.

- [ ] **Step 4: Wire reload into show and hide**

In `window::hide_window`, call `app.state::<AppState>().mark_hidden();` before hiding.

In `window::show_window`, capture `let should_reload = app.state::<AppState>().take_should_reload();` before showing, and after `set_focus`, call `let _ = window.reload();` when it is true.

Add `use crate::state::AppState;` to `window.rs`.

- [ ] **Step 5: Run the tests and lints**

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: PASS, including the two state tests and three clamp tests.

- [ ] **Step 6: Verify the freshness behavior manually**

Run `npm run dev`, then:

1. Open an article preview (Settings → Reading → Article preview, then click a card).
2. Hide the popover with the tray icon and reopen it immediately. The preview is still open.
3. Temporarily change `STALE_AFTER` to `Duration::from_secs(5)`, rebuild, hide the popover for at least 6 seconds, and reopen. The page reloads (preview gone, scroll reset).
4. Restore `STALE_AFTER` to `Duration::from_secs(600)` and rebuild.

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/state.rs src-tauri/src/window.rs
git commit -m "feat: reload the feed after a stale reopen"
```

---

### Task 6: Package, Document, and Run the Full Acceptance Check

**Files:**
- Modify: `README.md`

**Interfaces:**
- Consumes: everything above.
- Produces: a release `.app` and `.dmg`, and the final acceptance evidence.

- [ ] **Step 1: Expand the README**

Cover, in this order:

1. What the app is: a personal menu-bar reader that loads `https://signal.boringcode.dev`.
2. Prerequisites: macOS, Node 20+, Rust stable, Apple Command Line Tools. Note that a full Xcode install is not required.
3. Commands: `npm install`, `npm run dev`, `npm run build`, `npm run build:app`.
4. Install from the build: copy `src-tauri/target/release/bundle/macos/signal.app` to `/Applications/` and open it.
5. Quarantine note: if the app was moved between machines as a download, run `xattr -dr com.apple.quarantine /Applications/signal.app`.
6. Configuration: `SIGNAL_DESKTOP_URL` overrides the feed URL for local development (for example `http://127.0.0.1:8788`).
7. Behavior: tray toggle, right-click menu, 10-minute stale reload, external links open in the default browser, Launch at Login.
8. Known limitations: unsigned and unnotarized, no auto-update, no offline mode, no Escape-to-close, personal use only.
9. Icon provenance: `web-static/icon-512.png` from `boringcode-dev/boring-signal` (MIT), and the tray art derived from the same logo.
10. If the Task 4 focus contingency was needed, state which window implementation is in use.

- [ ] **Step 2: Build the release artifacts**

```bash
npm run build
```

Expected: `src-tauri/target/release/bundle/macos/signal.app` and a `.dmg` under `src-tauri/target/release/bundle/dmg/`. If DMG creation fails on a Command Line Tools-only machine, run `npm run build:app` and record the limitation in the README; the `.app` is the deliverable.

- [ ] **Step 3: Install and run the acceptance checklist**

```bash
cp -R src-tauri/target/release/bundle/macos/signal.app /Applications/
open /Applications/signal.app
```

Check and record each:

1. Tray icon appears; no Dock icon and no Cmd+Tab entry.
2. Left-click toggles the popover under the icon.
3. Feed renders with web styling; filters, search, theme switch, preview, and saved items work.
4. A card title and the footer GitHub link open the default browser; the app stays put.
5. Clicking outside closes the popover.
6. Reopening within 10 minutes preserves state; reopening after a longer gap reloads.
7. Quit and relaunch: theme and other web settings persist.
8. Right-click menu: Reload, Open in Browser, Launch at Login, Quit all work.
9. On a secondary display, the popover opens fully visible under that display's menu bar, including at a screen edge.

- [ ] **Step 4: Verify offline recovery**

Disable Wi-Fi, launch the app (or use tray Reload), confirm the window shows the WebView's network error, re-enable Wi-Fi, and choose tray Reload. The feed returns without quitting.

- [ ] **Step 5: Verify Launch at Login without rebooting**

In the release app, enable Launch at Login. Confirm the checkbox is checked and a login item exists:

```bash
ls ~/Library/LaunchAgents | grep -i signal
```

Disable it, confirm the checkbox clears, and the same command finds nothing. Do not enable autostart from `npm run dev`; it would register the debug binary.

- [ ] **Step 6: Final verification and commit**

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
git status --short
```

Expected: format and clippy clean, all tests pass, and no unexpected modified files after the README update.

```bash
git add README.md
git commit -m "docs: document build, install, and behavior"
```
