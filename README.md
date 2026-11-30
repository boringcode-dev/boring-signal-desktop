<h1>
  signal&thinsp;.
</h1>

<p>
  <strong>A tiny, native menu-bar reader for engineering and research signals.</strong>
</p>

<p>
  <img src="https://img.shields.io/badge/iced-0.14-1B4B54" alt="iced 0.14" />
  <img src="https://img.shields.io/badge/Rust-stable-000000?logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/macOS-14%2B-000000?logo=apple" alt="macOS 14+" />
  <a href="https://github.com/boringcode-dev/boring-signal-desktop/actions/workflows/ci.yml"><img src="https://github.com/boringcode-dev/boring-signal-desktop/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI" /></a>
  <img src="https://img.shields.io/badge/License-MIT-yellow.svg" alt="License: MIT" />
</p>

<p>
  <code>signal.</code> desktop is a menu-bar app that renders the
  <a href="https://signal.boringcode.dev">signal.</a> feed with native widgets. There is no
  embedded browser: clicking the menu-bar icon opens a rounded popover with the feed,
  right-clicking opens settings, and links open in your default browser.
</p>

---

## Screenshots

| Feed | Settings | Preview |
| --- | --- | --- |
| <img src="docs/assets/feed.png" alt="signal desktop feed popover" width="250" /> | <img src="docs/assets/settings.png" alt="signal desktop settings" width="250" /> | <img src="docs/assets/preview.png" alt="signal desktop article preview" width="250" /> |

---

## Install

Requires macOS 14 (Sonoma) or newer on Apple Silicon.

### Homebrew

Homebrew 7 requires trusting the third-party tap before loading the cask:

```bash
brew tap boringcode-dev/tap
brew trust boringcode-dev/tap
brew install --cask boringcode-dev/tap/boring-signal-desktop
```

The app is installed as `/Applications/boring-signal.app`. Upgrade with:

```bash
brew upgrade --cask boring-signal-desktop
```

Uninstall with `brew uninstall --cask boring-signal-desktop`; add `--zap` to
remove the app's data as well.

### Direct download

Download `boring-signal.app.zip` from
[Releases](https://github.com/boringcode-dev/boring-signal-desktop/releases),
unzip it, and copy **boring-signal.app** to Applications.

The builds are not notarized. If macOS blocks the first launch, approve it in
System Settings → Privacy & Security, or run:

```bash
xattr -dr com.apple.quarantine "/Applications/boring-signal.app"
```

---

## Features

- **Menu-bar first** — no Dock icon, no app-switcher entry; lives in the menu bar.
- **Rounded popover with a pointer** — a native `CAShapeLayer` mask shapes the macOS window.
- **Native feed** — the web app's card anatomy (index, serif titles, source marks, hairlines,
  skeleton loading), source filters, on-demand search, and pagination from the JSON API;
  no webview anywhere.
- **Six themes plus Auto** — Ink, Paper, Sepia, Terminal, Glacier, and Ember, or follow the
  macOS appearance; density switches between comfortable and compact.
- **Article preview** — headings, paragraphs, lists, quotes, code, images, tables, and rich
  text render in the popover; failures show a readable reason. Mermaid fences show their
  source with a label (the web app renders the diagram).
- **Bookmarks** — save from a card or the preview and read them from the Saved filter.
- **Personalization** — add interests in Settings and read the For you filter, captioned with
  how the list was picked.
- **Source configuration** — choose which sources feed the All and For you views.
- **Fast access** — left-click toggles the feed; right-click toggles settings.
- **Keyboard** — Escape closes the preview, then the search, then hides the popover; Enter
  submits search.
- **Sensible freshness** — reopening within 10 minutes keeps the feed exactly as left;
  reopening after a longer gap refetches it.
- **Link hygiene** — only `http(s)` links leave the app; same-origin links open the preview.
- **Single instance** — launching the app again never creates a second tray icon.
- **Tiny footprint** — roughly 5 MB binary, no bundled Chromium.
- **Cross-platform code** — Windows and Linux compile against platform stubs; packaging for
  them stays out of scope.

---

## Tech stack

- **UI:** Rust, [iced](https://iced.rs) 0.14 (winit) with `tray-icon`
- **Data:** the public `signal.` JSON API over reqwest/rustls, serde models
- **macOS:** objc2 (`CAShapeLayer` mask, `NSApplication`), `SMAppService` login item
- **Packaging:** `scripts/bundle-macos.sh` assembles `boring-signal.app`
- **CI/CD:** GitHub Actions, automated release on `v*` tags

---

## Architecture

```text
Tray icon (tray-icon) ── left click ──▶ toggle popover (winit window)
   │ right click                         feed ⇄ preview, settings
   └──▶ settings
                    iced ── reqwest ──▶ https://signal.boringcode.dev/api/…
                    external http(s) ──▶ OS opener (default browser)
```

- `src/main.rs` builds the iced application, the window, and the wake-channel subscription
  that carries tray and single-instance events into the app.
- `src/app.rs` owns window actions (show/hide/focus/resize/position/mask) and the freshness
  rule; `src/views/` holds the feed, preview, and settings views.
- `src/client.rs` is the typed API client; `src/theme.rs` and `src/store.rs` hold the palette
  and the JSON state store.
- `src/navigation.rs` and `src/state.rs` are pure, tested modules ported from v1.
- `src/tray.rs`, `src/position.rs`, `src/single_instance.rs`, `src/platform.rs` and the
  `macos.rs`/`windows.rs`/`linux.rs` modules cover the OS edges.

The app parses every payload into typed structs and renders it as text; nothing from the
network is interpreted as markup or code.

---

## Getting started

### Prerequisites

- macOS 14 or newer
- Rust stable
- Apple Command Line Tools (`xcode-select --install`)

### Run locally

```bash
cargo run
```

Use `SIGNAL_DESKTOP_URL` to point at a local signal. instance:

```bash
SIGNAL_DESKTOP_URL=http://127.0.0.1:8788 cargo run
```

### Build

```bash
scripts/bundle-macos.sh          # target/release/boring-signal.app
```

Install a local build:

```bash
cp -R target/release/boring-signal.app /Applications/
open /Applications/boring-signal.app
```

---

## Settings

Right-click the tray icon to open settings. It provides:

- **Open on startup** — registers signal. as a modern macOS login item (`SMAppService`).
  If macOS requires approval, the panel shows **Open** next to the approval note and
  opens System Settings → Login Items.
- **About** — app and server version, signal.boringcode.dev, GitHub repository,
  boringcode.dev, and contact details.
- **Quit signal.** — exits the app.

Register the login item from the installed app, not from a `cargo run` binary.

---

## CI/CD

- **CI** (`.github/workflows/ci.yml`) runs on pushes and pull requests:
  - formatting, clippy, and tests on Ubuntu
  - tests, a release build, and the app bundle on macOS
  - `cargo check` on Windows
- **Release** (`.github/workflows/release.yml`) runs on `v*` tags:
  - builds and zips `boring-signal.app`
  - publishes a GitHub release with the changelog and the app zip
  - dispatches `boring-signal-release` to the Homebrew tap

The Homebrew dispatch requires a `HOMEBREW_TAP_TOKEN` repository secret: a
fine-grained personal access token with **Contents: Read and write** on
[`boringcode-dev/homebrew-tap`](https://github.com/boringcode-dev/homebrew-tap).
Without it, the release logs a warning and skips the tap update.

Release builds are unsigned and unnotarized.

---

## Known limitations

- Unsigned and unnotarized; these are personal-use builds.
- The rounded pointer chrome is macOS-only; Windows and Linux use a square window.
- `boring-signal.app` is built for Apple Silicon (`aarch64`).
- Windows and Linux packaging is out of scope.
- Mermaid diagrams render as labelled source blocks; rendering them needs a browser engine.
- No auto-update, offline reading, or notifications.

---

## Icon provenance

The app icon is derived from `web-static/icon-512.png` in
[boringcode-dev/boring-signal](https://github.com/boringcode-dev/boring-signal) (MIT). The
tray and app icons live in `assets/`.

## Docs

- [docs/DESIGN.md](docs/DESIGN.md)
- [docs/IMPLEMENTATION-PLAN.md](docs/IMPLEMENTATION-PLAN.md)
- [docs/archive/](docs/archive/) — the retired webview design and plan

## License

MIT — see [LICENSE](LICENSE).
