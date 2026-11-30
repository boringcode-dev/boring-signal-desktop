# Native Menu-Bar App (iced) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the Tauri/WebView shell with a native iced menu-bar app at feature parity with v0.3.0, consuming the existing `signal.` JSON API, with no webview anywhere.

**Architecture:** A native Rust crate at the repo root. A hand-owned winit `EventLoop` drives `iced_winit::program::State` (the iced `integration_winit` example pattern) so the loop owns the window — visibility, position, focus — and holds the proxy the tray and the single-instance socket send events through. `tray-icon` supplies the status item; `reqwest` (rustls) + serde models consume the API; macOS specifics (Accessory activation, `CAShapeLayer` mask, `SMAppService` login item) stay in `macos.rs`; Windows/Linux compile against no-op stubs. The Tauri shell (`src-tauri/`, `ui/`, `package.json`) stays untouched until Task 9 swaps it out.

**Tech Stack:** Rust (edition 2021), iced 0.14.0 (features `tokio`, `image`), iced_winit 0.14.1, winit 0.30.13, tray-icon 0.27.0, reqwest 0.12 (`rustls-tls`, `json`), serde 1 / serde_json 1, url 2, open 5.4.5, dirs 7.0.0, raw-window-handle 0.6; macOS: objc2 0.6 + objc2-app-kit 0.3 + objc2-core-graphics 0.3 + objc2-quartz-core 0.3, smappservice-rs 0.1.3. Versions pinned in `Cargo.lock`.

**Spec:** `docs/DESIGN-NATIVE.md` (renamed to `docs/DESIGN.md` in Task 9).

## Global Constraints

- Popover 420×650 on macOS, 420×640 elsewhere; 10px pointer strip above the 640px content; settings 420×320 (420×310 off macOS); 12px corner radius + upward pointer via `CAShapeLayer` mask (macOS only); square window on Windows/Linux.
- Window: `decorations false`, transparent, always-on-top, skip taskbar, not resizable, created hidden; hide-on-blur disabled in debug builds.
- Feed freshness: single constant `STALE_AFTER = 600s`; hidden ≤10 min reopen in-place, >10 min refetch `/api/items` on show.
- Navigation policy ported verbatim from v1: same-origin http(s) internal, other http(s) external via OS opener, everything else ignored — only http(s) URLs ever reach the opener.
- API base = production origin `https://signal.boringcode.dev`; `SIGNAL_DESKTOP_URL` env override must parse as http(s) or fall back to production.
- Product name `boring-signal`; bundle id `dev.boringcode.signal-desktop`; artifact `boring-signal.app`; unsigned and unnotarized releases — no Gatekeeper bypasses.
- macOS 14+; Windows/Linux must compile (stub modules); packaging for them stays out of scope.
- No webview; API payloads parsed into typed structs and rendered as text; no secrets, tokens, or credentials anywhere.
- `cargo fmt --check` and `cargo clippy -- -D warnings` clean; no `unwrap()`/`expect()` in production paths; Conventional Commits.
- Out of scope: personalization (fast-follow), offline reading, notifications, badges, hotkeys, notarization, auto-update, server-side work.

## Review Focus

1. **API payload drift** — the worker adds or renames a field, or omits an optional one; the client must not crash on extra/absent fields, and must render a usable error rather than panic. (Pinned by Task 4 tests 2–3, Task 7 test 2.)
2. **Remote content carrying non-http(s) URLs** — an item URL, `comments_url`, or segment `href` that isn't http(s) must be ignored, never handed to the OS opener. (Pinned by Task 3's ported tests, Task 6 test 5, Task 7's segment-href decision.)
3. **Preview failures** — `rate_limited`, `no_content`, `timeout`, `invalid_url`: each reason renders its message, Close still works, no retry storm. (Pinned by Task 4 test 5, Task 7 test 1.)
4. **Empty and end-of-feed states** — zero items and the last page (`has_next=false`) must render Empty / no-op on View more, not blank or spin forever. (Pinned by Task 6 tests 4.)
5. **Tray click while visible / activation races** — left-click while the popover is open must hide it (not refocus); activation must precede show or hide-on-blur closes instantly; debug builds never hide-on-blur. (Pinned by Task 2's manual gate.)

---

## File Structure

Native crate at the repo root (Task 1 creates it; `src-tauri/` is untouched until Task 9):

```
Cargo.toml                 # package boring-signal-desktop, [[bin]] name = "boring-signal"
assets/                    # icon.icns + tray.png copied from src-tauri/icons/
src/
├── main.rs                # winit event loop + iced_winit wiring + window actions (Tasks 1–2)
├── app.rs                 # App state, top-level Message, update/view (grows across tasks)
├── tray.rs                # tray-icon status item, left/right click events (Task 2)
├── position.rs            # pure popover placement + clamping (Task 2)
├── chrome.rs              # ported: popover mask geometry (Task 2)
├── single_instance.rs     # socket-based guard + show signal (Task 2)
├── paths.rs               # app data dir + instance socket path (Task 2)
├── macos.rs               # activation, focus, mask, login item (Tasks 2, 8)
├── windows.rs / linux.rs  # no-op stubs (Tasks 2, 8)
├── platform.rs            # cfg re-export of macos/windows/linux (Task 2)
├── navigation.rs          # ported verbatim (Task 3)
├── state.rs               # ported verbatim (Task 3)
├── client.rs              # reqwest + serde models (Task 4)
├── theme.rs               # ThemeKey, DensityKey, Palette (Task 5)
├── store.rs               # JSON persistence (Task 5)
├── opener.rs              # http(s)-only OS opener (Task 6)
└── views/
    ├── mod.rs
    ├── feed.rs            # feed cards, chips, search, pagination (Task 6)
    ├── preview.rs         # article block renderer (Task 7)
    └── settings.rs        # About, login item, Quit (Task 8)
```

---

### Task 1: Native crate scaffold + window shell

**Files:**
- Create: `Cargo.toml` (repo root), `src/main.rs`, `src/app.rs`
- Create: `assets/icon.icns`, `assets/tray.png` (copied from `src-tauri/icons/`)
- Test: none — verified by build + run

**Interfaces:**
- Consumes: nothing.
- Produces (used by every later task):
  - `src/app.rs`: constants `POPOVER_W: f64 = 420.0`, `POPOVER_H: f64 = 650.0` on macOS else `640.0`, `SETTINGS_H: f64 = 320.0` on macOS else `310.0`, `POINTER_H: f64 = 10.0`, `CORNER_RADIUS: f64 = 12.0`; `pub enum View { Feed, Settings }`; `pub struct WindowState { pub view: View, pub visible: bool }`; `pub enum WindowAction { Show(View), Hide, Focus, Position(PhysicalPosition<i32>) }`; `pub enum Message { Show, ToggleSettings, Hide, Quit }`; `pub struct App { pub window: WindowState, pub window_action: Option<WindowAction> }` with `App::new() -> (App, iced::Task<Message>)`, `App::update(&mut self, Message) -> iced::Task<Message>`, `App::view(&self) -> Element<'_, Message>`.
  - `src/main.rs`: `pub enum UserEvent { Tray(tray::TrayEvent), Show }` (tray variant compiled from Task 2 on).
  - Root `Cargo.toml` with the full pinned dependency set: `iced = { version = "0.14.0", features = ["tokio", "image"] }`, `iced_winit = "0.14.1"`, `winit = "0.30.13"`, `tray-icon = "0.27.0"`, `reqwest = { version = "0.12", default-features = false, features = ["rustls-tls", "json"] }`, `url = "2"`, `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`, `open = "5.4.5"`, `dirs = "7.0.0"`, `raw-window-handle = "0.6"`; `[target.'cfg(target_os = "macos")'.dependencies]` `objc2 = "0.6"`, `objc2-app-kit = "0.3"`, `objc2-core-graphics = "0.3"`, `objc2-quartz-core = "0.3"`, `smappservice-rs = "0.1.3"`. Package `boring-signal-desktop` v0.3.0, `[[bin]] name = "boring-signal"`, carry over v1's `[profile.release]`. Later tasks add no dependencies.

- [ ] **Step 1: Scaffold the crate**

Write the root `Cargo.toml` exactly per the Interfaces block; copy `src-tauri/icons/icon.icns` → `assets/icon.icns` and `src-tauri/icons/tray.png` → `assets/tray.png`. Do not touch `src-tauri/`, `ui/`, `package.json`, or `.github/workflows/` until Task 9 — the v1 CI must keep passing while the native crate lands.

- [ ] **Step 2: Implement `src/main.rs` + `src/app.rs` with the integration pattern**

Follow the iced `integration_winit` example of the pinned 0.14 source (grep the iced repo for `program::State::new` if the example path moved): create `winit::event_loop::EventLoop::<UserEvent>::with_user_event()`, build the `Window` via `WindowBuilder::new()` with `with_decorations(false)`, `with_transparent(true)`, `with_always_on_top(true)`, `with_skip_taskbar(true)`, `with_inner_size(LogicalSize::new(POPOVER_W, POPOVER_H))`, `with_resizable(false)` and, on macOS, `WindowAttributesExtMacOS::with_activation_policy(ActivationPolicy::Accessory)`. Feed `WindowEvent`/`RedrawRequested`/`AboutToWait` to the `program::State` as the example does.

This task's deliverable is visible, so start with `with_visible(true)` and a centered "signal." text in `App::view()`; Task 2 switches to created-hidden + tray-driven.

The window-action channel: after each `state.update(...)`, the loop reads `App.window_action` through the state's program accessor, applies it to the owned `Window` (`Show` → `set_visible(true)`; `Hide` → `set_visible(false)`; `Focus` → macOS `platform::focus_popover`, no-op elsewhere; `Position(p)` → `set_outer_position(p)`), then clears it. If the pinned `iced_winit` exposes no program accessor, the loop keeps its own copy of the last `WindowAction` by having `App::update` write into an `Arc<Mutex<Option<WindowAction>>>` shared with the loop — either way the loop owns the window and the app only stashes intents.

`Message::Show` toggles `window.visible` and stashes `WindowAction::Show(View::Feed)`/`Hide`; `ToggleSettings` does the same for `View::Settings`; `Hide` hides; `Quit` exits the loop. `App::update` returns `iced::Task::none()`.

- [ ] **Step 3: Verify the shell builds clean and runs**

Run: `cargo fmt --check && cargo clippy -- -D warnings && cargo build`
Expected: all clean; `cargo run` shows a transparent, borderless, always-on-top 420×650 window with "signal." centered and no Dock icon.

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml Cargo.lock src assets
git commit -m "feat: scaffold native iced crate with winit window shell"
```

---

### Task 2: Milestone one — tray, position, mask, focus, single instance, hide-on-blur

Milestone one exists to kill the two riskiest hand-rolled pieces first (keyboard focus in a transparent borderless window; tray integration). Its manual gate is the task's definition of done.

**Files:**
- Create: `src/tray.rs`, `src/position.rs`, `src/chrome.rs`, `src/single_instance.rs`, `src/paths.rs`, `src/macos.rs`, `src/windows.rs`, `src/linux.rs`, `src/platform.rs`
- Modify: `src/main.rs` (UserEvent plumbing, tray init, show-receiver thread, blur handler, window-action application), `src/app.rs` (window created hidden; scratch `TextInput` in the view to prove focus)
- Test: inline tests in `src/position.rs`; ported tests in `src/chrome.rs`

**Interfaces:**
- Consumes: Task 1 (`WindowAction`, `Message`, `POPOVER_W`, `POPOVER_H`, `SETTINGS_H`, `POINTER_H`, `CORNER_RADIUS`).
- Produces:
  - `src/tray.rs`: `pub enum TrayEvent { LeftClick, RightClick }`; `pub fn init(proxy: EventLoopProxy<UserEvent>, icon_path: &Path) -> Result<TrayIcon, TrayError>`.
  - `src/position.rs`: `pub struct Rect { pub x: i32, pub y: i32, pub w: u32, pub h: u32 }`; `pub fn tray_rect() -> Option<Rect>` (macOS: the status item's button window frame in screen coordinates; `None` elsewhere or when unavailable); `pub fn place_popover(anchor: Option<Rect>, cursor: Option<(f64, f64)>, win: (u32, u32), monitor: Rect) -> (i32, i32)`.
  - `src/chrome.rs`: ported verbatim from `src-tauri/src/chrome.rs` — `pub enum PathSegment { Move(f64, f64), Line(f64, f64), Quad(f64, f64, f64, f64), Close }` and `pub fn mask_segments(width: f64, height: f64) -> Vec<PathSegment>`, with its tests.
  - `src/single_instance.rs`: `pub struct InstanceGuard` (holds the bound listener); `pub enum InstanceError { AlreadyRunning, Io(std::io::Error) }`; `pub fn acquire() -> Result<InstanceGuard, InstanceError>`; `pub fn request_show() -> Result<(), InstanceError>`; `pub fn spawn_show_receiver(guard: &InstanceGuard, proxy: EventLoopProxy<UserEvent>) -> std::thread::JoinHandle<()>`. On non-Unix targets all three are no-ops returning `Ok` (must still compile).
  - `src/paths.rs`: `pub fn app_data_dir() -> Result<PathBuf, PathsError>` (`dirs::data_dir()/boring-signal`, creating it); `pub fn instance_socket_path() -> Result<PathBuf, PathsError>` (`app_data_dir()/instance.sock`).
  - `src/platform.rs` re-exports `macos`/`windows`/`linux` by `cfg`; all three expose `pub fn activate_app()`, `pub fn focus_popover(window: &winit::window::Window)`, `pub fn apply_mask(window: &winit::window::Window, width: f64, height: f64) -> Result<(), String>` — macOS implements them, Windows/Linux are no-ops.

- [ ] **Step 1: Write the failing placement tests in `src/position.rs`**

```rust
// centered under the tray, pointer strip overlapping the icon
place_popover(Some(Rect{x:100,y:0,w:30,h:24}), None, (420,650), monitor(0,0,1440,900)) == (100+15-210, 0+24-10)
// clamped to the monitor's right edge
place_popover(Some(Rect{x:1400,y:0,w:30,h:24}), None, (420,650), monitor(0,0,1440,900)) == (1440-420, 14)
// clamped to the bottom edge (window slides up)
place_popover(Some(Rect{x:600,y:800,w:30,h:24}), None, (420,650), monitor(0,0,1440,900)) == (585, 900-650)
// no tray rect: anchor at the cursor
place_popover(None, Some((500.0,300.0)), (420,650), monitor(0,0,1440,900)) == (500-210, 300-10)
// no tray rect, no cursor: bottom-center of the monitor
place_popover(None, None, (420,650), monitor(0,0,1440,900)) == (1440/2-210, 900-650)
```

Placement formula: `x = clamp(anchor.x + anchor.w/2 − win.w/2, monitor.x, monitor.x + monitor.w − win.w)`; `y = clamp(anchor.y + anchor.h − POINTER_H, monitor.y, monitor.y + monitor.h − win.h)`; the cursor/monitor fallback anchors are the cursor point and the monitor's bottom-center respectively.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test`
Expected: FAIL — `place_popover` not defined.

- [ ] **Step 3: Implement `place_popover` + `tray_rect` in `src/position.rs`, and port `chrome.rs`**

`tray_rect` on macOS reads the status-item button window frame via objc2 (the status item's `button.window().frame()` converted to screen coordinates); `place_popover` is the formula above. Copy `src-tauri/src/chrome.rs` verbatim (it has no cross-module imports).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test`
Expected: PASS (placement tests + ported mask-geometry tests).

- [ ] **Step 5: Implement `paths.rs`, `single_instance.rs`, `tray.rs`, `macos.rs`, platform stubs, and the main-loop wiring**

- `single_instance.rs`: `acquire()` binds a `std::os::unix::net::UnixListener` at `instance_socket_path()`; on `ErrorKind::AddrInUse` it calls `request_show()` (connect, write `"show\n"`, return) and returns `Err(AlreadyRunning)`; main exits 0 on `AlreadyRunning` (second instance exits, first shows the popover — v1 parity). `spawn_show_receiver` accepts on the listener in a thread and sends `UserEvent::Show` per connection.
- `tray.rs`: `TrayIconBuilder` with `with_icon(Image::from_path("assets/tray.png"))`, `with_tooltip("signal.")`, and macOS template rendering. Primary attempt: menu-less icon on macOS, mapping `TrayIconEvent::Click { button }` — Left → `UserEvent::Tray(LeftClick)`, Right → `UserEvent::Tray(RightClick)` (LeftClick → `Message::Show`, RightClick → `Message::ToggleSettings`). If the milestone gate shows macOS never delivers raw clicks, fall back to a two-item menu (`Open signal.` / `Settings…`) via `MenuEvent` ids 0/1; record which shipped in the commit message.
- `macos.rs`: `activate_app()` ports v1's `NSApplication::sharedApplication().activate()`; `focus_popover` resolves the window's `NSView` via `window.raw_window_handle()` (`RawWindowHandle::AppKit(..).ns_view`), gets its `NSWindow`, calls `makeKeyAndOrderFront`; `apply_mask` ports v1's `apply_mask` from `src-tauri/src/macos.rs` exactly — `setWantsLayer(true)`, `CGMutablePath` from `chrome::mask_segments(width, height)`, `CAShapeLayer` with `setPath`/`setFrame`/`setMask`.
- Main loop: show order is activation-first — `platform::activate_app()` → `set_visible(true)` → `platform::focus_popover(&window)` — so hide-on-blur cannot fire immediately. `WindowEvent::Focused(false)` → `Message::Hide`, skipped when `cfg!(debug_assertions)`. After `apply_mask` succeeds once, apply on show with the current popover size.
- `src/app.rs`: window now created with `with_visible(false)`; `App::view()` renders the feed/settings placeholder plus a scratch `iced::widget::TextInput` so the focus gate is provable; tray init failure is fatal: `eprintln!` + `std::process::exit(1)`.

- [ ] **Step 6: Manual gate — milestone one is done only when every item passes**

Run: `cargo run` then `cargo run --release` (a second launch from a second terminal to test single-instance).

- [ ] tray icon appears; no Dock icon
- [ ] left-click shows the popover under the icon; left-click again hides it (toggle, not refocus)
- [ ] right-click toggles the settings view (same popover, settings placeholder)
- [ ] clicking outside hides the popover; opening one view closes the other
- [ ] **typing in the scratch TextInput works without first clicking the popover** — the risk gate
- [ ] mask shows 12px rounded corners + upward pointer against light and dark desktop backgrounds
- [ ] launching the app again exits the second process and shows the feed popover in the first
- [ ] debug build does not hide on blur; release build does

- [ ] **Step 7: Commit**

```bash
git add src assets
git commit -m "feat: tray, popover placement, mask, focus, and single instance on the native shell"
```

---

### Task 3: Port `navigation.rs` and `state.rs` verbatim

**Files:**
- Create: `src/navigation.rs`, `src/state.rs` (copied from `src-tauri/src/`, tests included)
- Test: the ported inline `#[cfg(test)]` modules

**Interfaces:**
- Consumes: nothing.
- Produces (v1 signatures, unchanged):
  - `src/navigation.rs`: `pub const PRODUCTION_URL: &str = "https://signal.boringcode.dev"`; `pub enum Navigation { Internal, External, Ignore }`; `pub fn app_url_from_env(value: Option<&str>) -> Url`; `pub fn classify_navigation(target: &Url, app_url: &Url) -> Navigation`.
  - `src/state.rs`: `pub const STALE_AFTER: Duration = Duration::from_secs(600)`; `pub struct AppState { pub app_url: Url, hidden_at: Mutex<Option<Instant>> }` with `pub fn new(app_url: Url) -> Self` (starts marked hidden), `pub fn mark_hidden(&self)`, `pub fn take_should_reload(&self) -> bool`; `pub fn is_stale(hidden_at: Instant, now: Instant, threshold: Duration) -> bool`.

- [ ] **Step 1: Copy both files from `src-tauri/src/` to `src/`**

Exact copy — including `state.rs`'s use of `Instant` (with `saturating_duration_since`). Do not "fix" `Instant` into `SystemTime`: the port is defined as an exact copy, and both modules are self-contained (no `crate::` imports to adjust).

- [ ] **Step 2: Run the ported tests**

Run: `cargo test`
Expected: PASS — v1's navigation tests (`defaults_to_production_url`, `accepts_local_http_override`, `same_origin_is_internal`, `other_origins_are_external`, `non_http_schemes_are_ignored`) and freshness tests (`stale_boundary`, `take_should_reload_clears_state`, `app_starts_hidden_since_launch`).

- [ ] **Step 3: Commit**

```bash
git add src/navigation.rs src/state.rs
git commit -m "feat: port URL classification and freshness state from the Tauri shell"
```

---

### Task 4: `client.rs` — reqwest + serde models

**Files:**
- Create: `src/client.rs`
- Create: `tests/fixtures/items.json`, `tests/fixtures/preview.json` (recorded live, see step 1)
- Test: inline tests in `src/client.rs` reading the fixtures

**Interfaces:**
- Consumes: `navigation::app_url_from_env` (Task 3).
- Produces (exact names for later tasks):
  - `#[derive(Clone)] pub struct Api { http: reqwest::Client, base: Url }` with `pub fn new(app_url: Url) -> Api` (user agent `format!("boring-signal/{}", env!("CARGO_PKG_VERSION"))`), `pub fn base_url() -> Url` (`app_url_from_env` over `SIGNAL_DESKTOP_URL`), `pub fn items(&self, query: ItemsQuery) -> iced::Task<Result<ItemsResponse, ApiError>>`, `pub fn preview(&self, url: &str) -> iced::Task<Result<PreviewResponse, ApiError>>`, `pub fn image(&self, url: &str) -> iced::Task<Result<Vec<u8>, ApiError>>`, `pub fn version(&self) -> iced::Task<Result<String, ApiError>>`, and `pub fn items_url(&self, query: &ItemsQuery) -> Url` (public for tests).
  - `pub struct ItemsQuery { pub source: Option<String>, pub sources: Vec<String>, pub q: Option<String>, pub limit: u16, pub offset: u32 }`.
  - `pub struct ItemsResponse { pub generated_at: Option<String>, pub source: Option<String>, pub sources: Vec<String>, pub query: Option<String>, pub offset: u32, pub limit: u16, pub has_next: bool, pub items: Vec<Item> }`.
  - `pub struct Item { pub source: String, pub index: u64, pub title: String, pub url: String, pub comments_url: Option<String>, pub brief: String, pub brief_prefix: Option<String>, pub brief_suffix: Option<String>, pub brief_date_iso: Option<String>, pub brief_date_kind: Option<String>, pub host: String }`.
  - `pub struct PreviewResponse { pub url: String, pub title: Option<String>, pub site_name: Option<String>, pub byline: Option<String>, pub published_at: Option<String>, pub reading_minutes: Option<u32>, pub blocks: Vec<Block>, pub reason: Option<String> }`.
  - `pub struct Block { pub kind: BlockKind, pub text: Option<String>, pub segments: Vec<Segment>, pub language: Option<String>, pub src: Option<String>, pub alt: Option<String>, pub caption: Option<String>, pub width: Option<u32>, pub height: Option<u32>, pub header: Vec<String>, pub rows: Vec<Vec<String>> }`.
  - `pub enum BlockKind { Heading, Paragraph, List, Quote, Code, Image, Table, #[serde(other)] Unknown }`.
  - `pub struct Segment { pub text: String, pub href: Option<String>, pub strong: Option<bool>, pub em: Option<bool>, pub code: Option<bool> }`.
  - `pub enum ApiError { Network(reqwest::Error), Http { status: u16, reason: Option<String> }, Deserialize(serde_json::Error), InvalidUrl }`.
- Serde policy (the whole plan's tolerance for drift): unknown fields ignored everywhere; `#[serde(default)]` on every Vec/Option field; the required string/number fields (`Item.source/index/title/url/brief/host`, `ItemsResponse.offset/limit/has_next`, `Block.kind`) failing means `ApiError::Deserialize` → the feed renders its error state, never a panic.
- Error mapping: 2xx → parse the expected type; HTTP ≥400 → attempt to parse the body as the expected type anyway — a `PreviewResponse` with `reason` set (e.g. a 429 with `"reason":"rate_limited"`) is returned as `Ok` so the view can render the reason; a body that doesn't parse → `ApiError::Http { status, reason: None }`; connection/timeout errors → `ApiError::Network`; unparseable request URL → `ApiError::InvalidUrl`. Query building: `base.join("/api/items")` with `source`, repeated `sources` pairs, `q`, `limit`, `offset` appended only when set/non-empty.

- [ ] **Step 1: Record the fixtures**

Run against the live API and commit the prettified output as `tests/fixtures/items.json` (plain `GET /api/items`) and `tests/fixtures/preview.json` (`GET /api/preview?url=` with a real item URL from the items response). The fixture is the contract: later tasks' renderers are built against it.

- [ ] **Step 2: Write the failing tests**

1. `parse_items_fixture` — `items.json` deserializes; every field of `items[0]` matches the fixture, including `comments_url`/`brief_prefix`/`brief_suffix`/`brief_date_iso` presence.
2. `parse_items_missing_optionals` — a hand-written minimal body (only required fields) parses with all Optionals `None` and all Vecs empty.
3. `parse_items_extra_fields` — extra unknown fields at top level and inside items are ignored.
4. `parse_preview_fixture` — `preview.json` deserializes; it contains at least one block of each of the five real kinds and one rich segment with `href`/`strong` set; assert those.
5. `preview_error_body_with_reason_is_ok` — the JSON `{"url":"u","blocks":[],"reason":"rate_limited"}` returned by a mocked 429 response maps to `Ok` with `reason == Some("rate_limited")` (mock via a local `httpmock`-style stub is unnecessary: the mapping is behind a `fn decode_preview(body: &[u8], status: u16) -> Result<PreviewResponse, ApiError>` helper, public for tests — test that function directly).
6. `items_url_builds_query` — `items_url` for a query with `q="rust"`, `sources=["hn","lobsters"]`, `page`-derived `offset=12`, `limit=12` has exactly those query pairs, with `sources` repeated.

- [ ] **Step 3: Run tests to verify they fail**

Run: `cargo test`
Expected: FAIL — `Api`, `ItemsQuery`, `Block` undefined.

- [ ] **Step 4: Implement `src/client.rs`**

Models and `Api` exactly per the Interfaces block, including the `decode_preview` helper and `items_url`.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src/client.rs tests/fixtures
git commit -m "feat: add typed API client and models with recorded fixtures"
```

---

### Task 5: `theme.rs` + `store.rs`

**Files:**
- Create: `src/theme.rs`, `src/store.rs`
- Test: inline tests in both files

**Interfaces:**
- Consumes: `paths::app_data_dir` (Task 2).
- Produces:
  - `src/theme.rs`: `pub enum ThemeKey { Light, Dark }`; `pub enum DensityKey { Comfortable, Compact }`; `pub struct Palette { pub bg: Color, pub card: Color, pub card_hover: Color, pub text: Color, pub muted: Color, pub accent: Color, pub border: Color }`; `pub fn palette(theme: ThemeKey) -> Palette`. Values are a one-time port of the web app's card colors (the hex values behind its CSS custom properties) as literals with a provenance comment; no dependency on `../boring-signal` at build time.
  - `src/store.rs`: `pub struct Store { path: PathBuf }` with `pub fn new() -> Result<Store, StoreError>` (path = `app_data_dir()/state.json`), `pub fn at(path: PathBuf) -> Store` (tests), `pub fn load(&self) -> StoredState`, `pub fn save(&self, state: &StoredState) -> Result<(), StoreError>`; `pub struct StoredState { pub theme: ThemeKey, pub density: DensityKey, pub sources: Vec<String>, pub visited: Vec<String> }`; `pub enum StoreError { Io(std::io::Error), Serialize(serde_json::Error) }`.
  - Serialization shape: `{"theme":"dark","density":"compact","sources":[...],"visited":[...]}` with `ThemeKey`/`DensityKey` serialized lowercase (`serde(rename_all = "lowercase")`). `load()` returns defaults (Light, Comfortable, empty vecs) for a missing file, a parse failure, or an unknown theme string — whole-file failure means defaults, by design.

- [ ] **Step 1: Write the failing tests**

1. `palette_light_and_dark_differ` — `palette(Light).bg != palette(Dark).bg` and both accents are distinct.
2. `store_round_trip` — save → load returns the same state, using `Store::at` on a tempdir path.
3. `store_missing_file_loads_defaults` — `load()` on a nonexistent path returns defaults without error.
4. `store_corrupt_file_loads_defaults` — a file containing `not json` returns defaults.
5. `store_unknown_theme_loads_defaults` — `{"theme":"sepia"}` returns `ThemeKey::Light`.
6. `store_save_creates_parent_dirs` — saving into a nested tempdir path that doesn't exist yet succeeds.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test`
Expected: FAIL — `palette`, `Store` undefined.

- [ ] **Step 3: Implement `src/theme.rs` and `src/store.rs`**

Per the Interfaces block; `load()` reads the file, maps failures to defaults, and logs the failure reason to stderr (never a dialog).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/theme.rs src/store.rs
git commit -m "feat: add iced palette and JSON state store"
```

---

### Task 6: Feed view + opener

**Files:**
- Create: `src/views/mod.rs`, `src/views/feed.rs`, `src/opener.rs`
- Modify: `src/app.rs` (wire `Api`, `Store`, `AppState`, `Feed`; extend `Message`)
- Test: inline tests in `src/views/feed.rs` and `src/opener.rs`

**Interfaces:**
- Consumes: `client::{Api, ItemsQuery, ItemsResponse, Item, ApiError}` (Task 4); `store::{Store, StoredState}` and `theme::{ThemeKey, DensityKey, Palette}` (Task 5); `navigation::classify_navigation` and `state::{AppState, STALE_AFTER}` (Task 3); `app::Message` (Task 1).
- Produces:
  - `src/opener.rs`: `pub enum OpenerError { NonHttpUrl, Io(std::io::Error) }`; `pub fn open_external(url: &str) -> Result<(), OpenerError>` — scheme must be exactly `http` or `https`, then `open::that(url)`; callers log `Err` to stderr and never show a dialog (v1 failure behavior). Split the pure check for tests: `fn opener_url(url: &str) -> Result<&str, OpenerError>`.
  - `src/views/feed.rs`: `pub enum FeedStatus { Loading, Ready, Empty, Error }`; `pub struct Feed { pub api: Api, pub store: Store, pub status: FeedStatus, pub items: Vec<Item>, pub sources: Vec<String>, pub search: String, pub active_sources: Vec<String>, pub page: u32, pub has_next: bool, pub theme: ThemeKey, pub density: DensityKey }` with `pub fn new(api: Api, store: Store, theme: ThemeKey, density: DensityKey, sources: Vec<String>) -> Feed` (initial status `Loading`); `pub fn update(&mut self, msg: FeedMsg) -> iced::Task<FeedMsg>`; `pub fn view(&self) -> Element<'_, FeedMsg>`; `pub enum FeedMsg { Refresh, ItemsLoaded(Result<ItemsResponse, ApiError>), SearchChanged(String), ToggleSource(String), ViewMore, OpenPreview(String), OpenExternal(String) }`.
  - Pure decision helpers (the testable core): `pub fn brief_text(prefix: Option<&str>, brief: &str, suffix: Option<&str>) -> String` (concat in that order); `pub fn items_query(search: &str, sources: &[String], page: u32, limit: u16) -> ItemsQuery` (`offset = page * limit`, `q` set only when search is non-empty, `source` always `None`); `pub fn toggled_sources(current: &[String], source: &str) -> Vec<String>` (add when absent, remove when present); `pub fn merge_items(items: &mut Vec<Item>, response: ItemsResponse, page: u32) -> FeedStatus` (page 0 replaces the list and takes `response.sources`; page > 0 appends; empty list → `Empty`, else `Ready`).
  - Card behavior: the card is one `Button` (custom style: `Palette.card`, `card_hover` on hover) → `OpenPreview(item.url)` after `classify_navigation` — `Navigation::Ignore` means no-op, anything else opens the preview. A separate small "comments" `Button` with `comments_url` → `OpenExternal`. `brief_text` + `brief_date_iso` render as the card's sub-lines.
  - State effects in `update`: `Refresh`/`ToggleSource` fire `Api::items(items_query(..))` and reset `page = 0`; `ViewMore` fires only when `has_next`, else no-op; `ItemsLoaded` runs `merge_items`; `OpenPreview`/`OpenExternal` record the URL into `store.visited` (dedup-push, cap 200) and `store.save` (log-only on error), then `OpenExternal` calls `open_external`.
  - `src/app.rs` wiring: `App` gains `pub freshness: AppState`, `pub api: Api`, `pub feed: Feed`, and the `Message` variants `Feed(FeedMsg)`, `Refresh`, `OpenExternal(String)`. `App::new` builds `Api::new(Api::base_url())`, `Store::new()` (defaults on error), `AppState::new(base_url)`, and `Feed::new` from the loaded state, returning a `Task::perform(Api::items(..), ..)` for the first load. `Message::Show` on a hidden window runs the freshness rule first: `freshness.take_should_reload()` true → fire `FeedMsg::Refresh` before showing; false → show in-place. `Message::Hide` calls `freshness.mark_hidden()`. Task 1's placeholder TextInput is replaced by the feed search field (`FeedMsg::SearchChanged`).

- [ ] **Step 1: Write the failing tests**

1. `brief_text_composes_prefix_and_suffix` — `("", "b", "")` → `"b"`; `("A: ", "b", " (x)")` → `"A: b (x)"`; `("A: ", "b", None)` → `"A: b"`.
2. `items_query_builds_paged_query` — page 0 → `offset=0`; page 2, limit 12 → `offset=24`; empty search → `q=None`; `["hn"]` sources pass through; default limit is 12.
3. `toggled_sources_adds_then_removes` — `toggled_sources(&["hn"], "lobsters") == ["hn","lobsters"]`; toggling `"hn"` again removes it.
4. `merge_items_replaces_on_page_zero_and_appends_after` — page 0 with 12 items replaces and returns `Ready`; page 1 with 12 more appends (24 total); page 0 with an empty list returns `Empty`.
5. `opener_rejects_non_http` — `opener_url("mailto:x@y")` and `opener_url("file:///etc/passwd")` → `Err(NonHttpUrl)`; `opener_url("https://example.com")` and `opener_url("http://example.com")` → `Ok`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test`
Expected: FAIL — helpers undefined.

- [ ] **Step 3: Implement `src/opener.rs` and `src/views/feed.rs`**

Per the Interfaces block; `view` renders: source chips (a `Button` per entry in `feed.sources`, active ones highlighted via `Palette.accent`, `ToggleSource` on press), the search `TextInput`, the card list in a `Scrollable` (comfortable vs compact controls card padding), and a "View more" `Button` visible only when `has_next` (disabled while `status == Loading`). `Empty` renders a muted "Nothing here." text; `Error` renders the message plus a retry `Button` → `Refresh`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test`
Expected: PASS.

- [ ] **Step 5: Wire `src/app.rs` and verify the feed by hand**

Run: `cargo run`

- [ ] cards show title, host, brief, date; chips filter (a toggle refetches); search filters; "View more" appends a page and disappears at the end
- [ ] empty result (search for nonsense) shows "Nothing here."; stopping the network shows the error state and retry works
- [ ] clicking a card opens the preview shell (Task 7 fills it in); a card's comments link and any external URL open in the default browser, the popover stays up
- [ ] hide ≤ 10 min and reopen: search text and filters preserved, no refetch; hide > 10 min (temporarily lower `STALE_AFTER` for the test, then revert): reopen refetches

- [ ] **Step 6: Commit**

```bash
git add src/views src/opener.rs src/app.rs
git commit -m "feat: render the feed with source chips, search, and pagination"
```

---

### Task 7: Preview renderer + Escape handling

**Files:**
- Create: `src/views/preview.rs`
- Modify: `src/app.rs` (preview state, `Message` variants, Escape subscription)
- Test: inline tests in `src/views/preview.rs`

**Interfaces:**
- Consumes: `client::{Api, PreviewResponse, Block, BlockKind, Segment, ApiError}` (Task 4); `theme::{ThemeKey, Palette}` (Task 5); `opener::open_external` (Task 6); `app::Message` (Task 1).
- Produces:
  - `src/views/preview.rs`: `pub struct PreviewState { pub api: Api, pub response: Option<PreviewResponse>, pub status: PreviewStatus, pub images: std::collections::HashMap<String, ImageStatus> }` with `pub fn new(api: Api) -> PreviewState`; `pub fn open(&mut self, url: String) -> iced::Task<PreviewMsg>`; `pub enum PreviewStatus { Loading, Ready, Failed }`; `pub enum ImageStatus { Loading, Loaded(iced::widget::image::Handle), Failed }`; `pub enum PreviewMsg { Loaded(Result<PreviewResponse, ApiError>), Close, OpenExternal(String), ImageLoaded(String, Result<iced::widget::image::Handle, String>) }`; `pub fn view(&self) -> Element<'_, PreviewMsg>`.
  - Pure helpers: `pub fn reason_message(reason: &str) -> &'static str` — `"rate_limited"` → "signal. is rate-limited right now — try again shortly.", `"no_content"` → "No readable content for this article.", `"invalid_url"` → "That link can't be previewed.", `"timeout"` → "The preview timed out.", `"unexpected"` → "Couldn't load this preview.", anything else → the `"unexpected"` message; `pub fn byline_line(byline: Option<&str>, published_at: Option<&str>, minutes: Option<u32>) -> String` (join present parts with " · ", minutes as "N min read", empty string when none); `pub fn block_element(block: &Block, images: &HashMap<String, ImageStatus>) -> Option<Element<'_, PreviewMsg>>` — `None` for `BlockKind::Unknown`, `Some` for the other seven; `pub fn segment_elements(segments: &[Segment]) -> Element<'_, PreviewMsg>`.
  - Renderer decisions: rich blocks (`segments` non-empty) win over `text`; a segment with `href` renders as a small link-styled `Button` → `OpenExternal(href)` after the http(s) check (non-http(s) hrefs render as plain text — Review Focus 2); `strong`/`em`/`code` set font weight/style/family; `Code` renders in a monospace, `Palette.border`-bordered container; `Image` fetches via `Api::image` into `Handle::from_bytes`, cached in `images` by src (reuse on re-render, retry on `Failed`); `Table` renders `header` + rows as a grid of `Text`s; `Heading`/`Paragraph`/`List`/`Quote` map to styled text (quote indented + muted). Header shows `site_name` (or `title`) bold, then `byline_line`, then an "Open in browser" `Button` → `OpenExternal(response.url)` after the http(s) check. `reason` present → the `reason_message` text instead of blocks, Close still available; `status == Loading` → "Loading…" text.
  - `src/app.rs`: `App` gains `pub preview: Option<PreviewState>` and `Message` variants `Preview(PreviewMsg)`, `OpenPreview(String)` (feed card → `preview = Some(PreviewState::new(api.clone()))` + `open(url)`), `ClosePreview`. Escape subscription: `iced::keyboard::on_key_press` in `App::new` — `Key::Escape` → preview open ? `ClosePreview` : search non-empty ? `Feed(SearchChanged(String::new()))` : `Hide` (the site's own ordering: preview first, then search, then close).

- [ ] **Step 1: Write the failing tests**

1. `reason_message_covers_all_reasons` — each of the five exact reason strings maps to its own message (assert all five differ and are non-empty); `"banana"` maps to the `"unexpected"` message.
2. `block_element_unknown_is_none` — a `Block` with `kind: BlockKind::Unknown` returns `None`; minimal blocks of each of the other seven kinds return `Some`.
3. `byline_line_joins_present_parts` — `(Some("Jane"), Some("2026-11-30"), Some(4))` → `"Jane · 2026-11-30 · 4 min read"`; `(None, None, None)` → `""`; `(None, Some("2026-11-30"), None)` → `"2026-11-30"`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test`
Expected: FAIL — helpers undefined.

- [ ] **Step 3: Implement `src/views/preview.rs` and the app wiring**

Per the Interfaces block.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test`
Expected: PASS.

- [ ] **Step 5: Verify the preview by hand**

Run: `cargo run`

- [ ] opening a card from the feed renders title, byline line, and blocks for several articles — each of the five block kinds seen at least once, a rich-segment link opens externally, an image loads
- [ ] a rate-limited or no-content preview (hammer the API, or a URL the worker rejects) shows its reason message; Close and Escape still work
- [ ] Escape order: with preview open → closes preview; with search text → clears search; otherwise → hides the popover
- [ ] hiding while a preview is open and reopening within 10 min keeps the preview; after > 10 min the feed refreshes and the preview closes

- [ ] **Step 6: Commit**

```bash
git add src/views/preview.rs src/app.rs
git commit -m "feat: render article previews natively and add Escape handling"
```

---

### Task 8: Settings view + login item + platform completion

**Files:**
- Create: `src/views/settings.rs`
- Modify: `src/macos.rs` (login item — port v1's `SMAppService` code from `src-tauri/src/lib.rs`), `src/windows.rs`/`src/linux.rs` (login-item stubs), `src/app.rs` (settings wiring), `src/main.rs` (`platform::migrate_launch_agent()` at startup, macOS only, log-only on error)
- Test: none — OS-bound; manual checklist

**Interfaces:**
- Consumes: `client::{Api, ApiError}` (Task 4); `app::Message` (Task 1); platform modules (Task 2).
- Produces:
  - `src/views/settings.rs`: `pub struct SettingsView { pub login: LoginItemStatus, pub version: Option<String> }` with `pub fn new() -> SettingsView` (login = `LoginItemStatus { enabled: false, needs_approval: false }` until queried); `pub enum SettingsMsg { Close, ToggleLoginItem(bool), LoginItemResult(Result<LoginItemStatus, String>), OpenExternal(String), VersionLoaded(Result<String, ApiError>), Quit }`; `pub fn view(&self) -> Element<'_, SettingsMsg>`.
  - Platform modules (via `platform.rs`): `pub struct LoginItemStatus { pub enabled: bool, pub needs_approval: bool }`; `pub enum LoginItemError { Unsupported, Os { message: String } }`; `pub fn login_status() -> Result<LoginItemStatus, LoginItemError>`; `pub fn set_login_item(enabled: bool) -> Result<LoginItemStatus, LoginItemError>`; `pub fn migrate_launch_agent() -> Result<(), LoginItemError>`; `pub fn open_login_items_pane()` (macOS: `NSWorkspace` opens the System Settings → Login Items deep link; stubs: no-op).
  - macOS semantics (ported from v1 `lib.rs`): `set_login_item` uses `smappservice-rs` 0.1 `SMAppService::main_app()`, register/unregister, reports `needs_approval` when the OS requires it; `migrate_launch_agent` removes the 0.1.x LaunchAgent plist only after the modern item registers successfully (exact plist name and approval-reporting behavior from the v1 code). Windows/Linux: `set_login_item`/`login_status` return `Err(LoginItemError::Unsupported)` and the toggle renders disabled with "macOS only" hint.
  - Settings content (copy and links ported from `ui/settings.html` — read it before Task 9 deletes it): About — app version from `env!("CARGO_PKG_VERSION")` plus `/api/version` once `VersionLoaded` lands, links to signal.boringcode.dev, the GitHub repository, boringcode.dev, and the contact email (each → `OpenExternal` after the http(s) check); "Open on startup" toggle → `ToggleLoginItem`; when `needs_approval`, a "Open Login Items in System Settings" `Button` → `open_login_items_pane()`; Quit `Button` → `SettingsMsg::Quit` → `iced::exit()`.
  - `src/app.rs`: `App` gains `pub settings: SettingsView` and `Message::Settings(SettingsMsg)`; `ToggleSettings` opening the settings view fires `login_status()` and `Api::version()` tasks. Opening one view still closes the other (Task 2 invariant).

- [ ] **Step 1: Implement the platform login-item code**

Port v1's `SMAppService` code into `macos.rs` (adapting `AppHandle` to no handle), add the stubs, and call `migrate_launch_agent()` from `main.rs` startup.

- [ ] **Step 2: Implement `src/views/settings.rs` and the app wiring**

Per the Interfaces block, with the exact copy and links from `ui/settings.html`.

- [ ] **Step 3: Verify the settings by hand**

Run: `cargo run` (twice — release build for the login-item check)

- [ ] right-click shows settings; left-click closes it; Escape and click-outside close it; opening settings closes the feed popover
- [ ] About shows `0.3.0` (the crate version) and, once loaded, the server version; all four links open in the default browser
- [ ] "Open on startup" registers the login item; toggling off removes it; a fresh machine/denied-approval path shows the System Settings shortcut; the 0.1.x LaunchAgent plist is removed once the modern item registers
- [ ] Quit exits the app (menu-bar icon disappears)
- [ ] Windows/Linux stub path: `cargo check` on those targets still compiles (CI covers this; locally, at minimum the code paths are behind `cfg`)

- [ ] **Step 4: Commit**

```bash
git add src/views/settings.rs src/macos.rs src/windows.rs src/linux.rs src/app.rs src/main.rs
git commit -m "feat: replace the settings page with a native view and port the login item"
```

---

### Task 9: Swap the Tauri shell out — packaging, release, docs

**Files:**
- Delete: `src-tauri/`, `ui/`, `package.json`, `package-lock.json`
- Create: `packaging/Info.plist`, `scripts/bundle-macos.sh`
- Modify: `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `README.md`, `AGENTS.md`, `docs/assets/settings.png`
- Rename: `docs/DESIGN-NATIVE.md` → `docs/DESIGN.md`; `docs/IMPLEMENTATION-PLAN-NATIVE.md` → `docs/IMPLEMENTATION-PLAN.md`; move the v1 docs to `docs/archive/DESIGN-v1-webview.md` and `docs/archive/IMPLEMENTATION-PLAN-v1.md` (the docs policy: never point readers at retired implementations)
- Test: full verification block below

**Interfaces:**
- Consumes: the finished crate (Tasks 1–8).
- Produces: the shippable repo — native crate at root, `boring-signal.app` from `scripts/bundle-macos.sh`, updated workflows and docs.

- [ ] **Step 1: Bump the version to 0.4.0**

`Cargo.toml` + `Cargo.lock` (the only version files that remain). Replace `docs/assets/settings.png` with a screenshot of the native settings view showing 0.4.0.

- [ ] **Step 2: Write `packaging/Info.plist` and `scripts/bundle-macos.sh`**

Info.plist: `CFBundleIdentifier = dev.boringcode.signal-desktop`, `CFBundleName = boring-signal`, `CFBundleExecutable = boring-signal`, `CFBundleShortVersionString`/`CFBundleVersion` substituted by the script from `cargo metadata`'s package version, `LSMinimumSystemVersion = 14.0`, `LSUIElement = true`, `CFBundleIconFile = icon` (icns in Resources), `NSHighResolutionCapable = true`. The script: `cargo build --release`, assemble `boring-signal.app/Contents/{MacOS/boring-signal, Resources/icon.icns, Info.plist}` — no codesign step, per SECURITY.md (unsigned, unnotarized; no Gatekeeper bypasses). Note in the script header: release artifact stays `boring-signal.app` so the Homebrew cask holds.

- [ ] **Step 3: Rewrite the workflows**

`ci.yml`: ubuntu job (`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`), macos job (`cargo test`, `cargo build --release`, `scripts/bundle-macos.sh`), windows job (`cargo check`). `release.yml`: on `v*` tag — macOS runner builds the bundle, zips `boring-signal.app.zip`, `gh release create` with generated notes, then the Homebrew tap dispatch unchanged (the dispatch token stays an Actions secret — never committed). Native v1 ships a macOS artifact only; Windows/Linux packaging stays a non-goal, and the workflow drops those bundle steps with a comment saying so.

- [ ] **Step 4: Delete the Tauri shell and update the docs**

Delete `src-tauri/`, `ui/`, `package.json`, `package-lock.json` in one commit. Perform the doc renames/moves above; update `README.md` (build/run = `cargo run`, `SIGNAL_DESKTOP_URL` note, icon provenance note now points at `assets/`, Homebrew/install sections unchanged) and `AGENTS.md` (repo layout, build & run, test & verify sections — the remaining verification block below; keep the capability-model and webview-security bullets replaced by the native equivalents: no webview, http(s)-only opener, no secrets, macOS specifics isolated, single-instance preserved). Adjust `docs/DESIGN.md`'s title/status lines ("Design (native)" / "Implemented in v0.4.0").

- [ ] **Step 5: Run the full verification block**

```bash
cargo fmt --check
cargo clippy -- -D warnings
cargo test
scripts/bundle-macos.sh
```

Then the whole-app manual pass on the built `boring-signal.app`:

- [ ] launch: tray icon appears, no Dock icon; second launch exits and shows the existing popover
- [ ] left/right click toggle feed/settings under the icon; click-outside hides; opening one closes the other
- [ ] feed: cards, chips, search, pagination, freshness rule (10 min in-place / refetch)
- [ ] preview: all five block kinds seen, external links open in the browser, reasons render, Escape ordering
- [ ] settings: About version 0.4.0 + links, login item registers and reports approval, Quit exits
- [ ] theme/density/visited state persists across quit and relaunch
- [ ] debug build does not hide on blur

- [ ] **Step 6: Commit and open the PR**

```bash
git add -A
git commit -m "feat: replace the Tauri shell with the native iced app and release path"
```

Open the PR, wait for green checks, squash-merge.
