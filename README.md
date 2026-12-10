<h1>
  <img alt="signal logo" src="ui/signal.svg" width="70" valign="middle">
  &nbsp;signal&thinsp;.
</h1>

<p>
  <strong>A tiny, native menu-bar reader for engineering and research signals.</strong>
</p>

<p>
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/Rust-stable-000000?logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/macOS-14%2B-000000?logo=apple" alt="macOS 14+" />
  <img src="https://img.shields.io/badge/Windows-10%2B-0078D6?logo=windows" alt="Windows 10+" />
  <img src="https://img.shields.io/badge/Linux-x64-FCC624?logo=linux&logoColor=black" alt="Linux x64" />
  <a href="https://github.com/boringcode-dev/boring-signal-desktop/actions/workflows/ci.yml"><img src="https://github.com/boringcode-dev/boring-signal-desktop/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI" /></a>
  <img src="https://img.shields.io/badge/License-MIT-yellow.svg" alt="License: MIT" />
</p>

<p>
  <code>signal.</code> desktop is a small Tauri v2 shell around
  <a href="https://signal.boringcode.dev">signal.</a>. Clicking the menu-bar icon opens the
  live feed in a rounded popover; right-clicking opens settings. There is no duplicated
  feed UI to maintain: the popover renders the real site, and external links open in your
  default browser.
</p>

---

## Screenshots

| Feed | Settings |
| --- | --- |
| <img src="docs/assets/feed.png" alt="signal desktop feed popover" width="380" /> | <img src="docs/assets/settings.png" alt="signal desktop settings" width="380" /> |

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
remove the app's local web data as well.

The builds are not notarized, and the DMG carries the download quarantine
marker, so the first launch may fail with a "damaged" warning that offers to
move the app to the Trash. Remove the marker as described under
[Direct download](#direct-download) and launch again.

### Direct download

Download `boring-signal_<version>_aarch64.dmg` from
[Releases](https://github.com/boringcode-dev/boring-signal-desktop/releases),
open the DMG, and copy **boring-signal.app** to Applications.

The builds are not notarized. If macOS blocks the first launch, approve it in
System Settings → Privacy & Security, or run:

```bash
xattr -dr com.apple.quarantine "/Applications/boring-signal.app"
```

---

## Features

- **Menu-bar first** — no Dock icon, no app-switcher entry; lives in the menu bar.
- **Rounded popover with a pointer** — a native `CAShapeLayer` mask shapes the macOS window
  and stays fixed while the feed scrolls.
- **The real signal. UI** — cards, themes, filters, search, article preview, and saved items
  are the web app's, loaded live from `https://signal.boringcode.dev`.
- **Fast access** — left-click toggles the feed; right-click toggles settings.
- **Card clicks** — with article preview off, clicking anywhere on a card opens the article
  in your default browser.
- **Settings surface** — open on startup (a modern macOS login item), quit, app version,
  site/GitHub/developer links.
- **Sensible freshness** — reopening within 10 minutes keeps the page exactly as left;
  reopening after a longer gap reloads the SSR feed.
- **Link hygiene** — only `http(s)` links leave the app; same-origin navigation stays inside.
- **Single instance** — launching the app again never creates a second tray icon.
- **Tiny footprint** — roughly 3.5 MB, using the system WebView; no bundled Chromium.
- **Cross-platform builds** — CI builds macOS, Windows, and Linux artifacts from one
  codebase. The rounded pointer chrome is currently macOS-only; other platforms use a
  square window.

---

## Tech stack

- **Shell:** Tauri v2, Rust
- **Feed UI:** the existing server-rendered signal. site in the system WebView
- **Settings UI:** local HTML/CSS with a small esbuild-bundled `@tauri-apps/api` script
- **Packaging:** Tauri bundler (`.app`/`.dmg`, NSIS/MSI, `.deb`/`.AppImage`)
- **CI/CD:** GitHub Actions, automated release on `v*` tags

---

## Architecture

```text
core shell
  main window ── WebView ── https://signal.boringcode.dev
  settings window ── local HTML + IPC commands
  tray icon ── left: toggle feed, right: toggle settings
```

- `src-tauri/src/window.rs` creates both popovers, positions them under the tray, and
  manages show/hide/focus behavior.
- `src-tauri/src/tray.rs` wires the tray icon events.
- `src-tauri/src/settings.rs` exposes the settings commands. Every command is gated to the
  `settings` window label, so the remote feed page cannot invoke them.
- `src-tauri/src/chrome.rs` and `macos.rs` define and apply the popover shape.
- `src-tauri/src/navigation.rs` is a pure, tested URL policy for link routing.
- `ui/` contains the local settings page and its build source; `ui/settings.js` is generated
  by `npm run build:ui` before dev/build.

The feed window has no Tauri IPC capability; only the local settings window can invoke
commands. No changes are made to the signal. web repository.

---

## Getting started

### Prerequisites

- macOS 14 or newer for the macOS popover chrome
- Node.js 20+
- Rust stable
- Apple Command Line Tools (`xcode-select --install`) for the macOS build

A full Xcode installation is not required.

### Run locally

```bash
npm install
npm run dev
```

`npm run dev` builds the settings script, compiles the Rust app, and launches the tray app.
Use `SIGNAL_DESKTOP_URL` to point at a local signal. instance:

```bash
SIGNAL_DESKTOP_URL=http://127.0.0.1:8788 npm run dev
```

### Build

```bash
npm run build:app   # macOS .app only
npm run build       # all platform bundles for the current OS
```

Artifacts land in `src-tauri/target/release/bundle/`.

### Install a local build

```bash
cp -R src-tauri/target/release/bundle/macos/boring-signal.app /Applications/
open /Applications/boring-signal.app
```

---

## Settings

Right-click the tray icon to open settings. It provides:

- **Open on startup** — registers signal. as a modern macOS login item (`SMAppService`).
  If macOS requires approval, the panel shows **Open** next to the approval note and
  opens System Settings → Login Items.
- **About** — app version, signal.boringcode.dev, GitHub repository, boringcode.dev, and
  contact details.
- **Quit signal.** — exits the app.

Do not enable **Open on startup** from `npm run dev`; the debug build falls back to the
legacy LaunchAgent and would register the debug binary rather than the installed app.

---

## CI/CD

- **CI** (`.github/workflows/ci.yml`) runs on pushes and pull requests:
  - formatting, clippy, and tests on Ubuntu
  - app builds on macOS, Windows, and Linux
- **Release** (`.github/workflows/release.yml`) runs on `v*` tags:
  - builds macOS, Windows, and Linux bundles
  - publishes a GitHub release with generated release notes and all artifacts
  - dispatches `boring-signal-release` to the Homebrew tap

The Homebrew dispatch requires a `HOMEBREW_TAP_TOKEN` repository secret: a
fine-grained personal access token with **Contents: Read and write** on
[`boringcode-dev/homebrew-tap`](https://github.com/boringcode-dev/homebrew-tap).
Without it, the release logs a warning and skips the tap update.

Release builds are unsigned. macOS users may need the quarantine command above; Windows
SmartScreen may warn on first launch.

---

## Known limitations

- Unsigned and unnotarized; these are personal-use builds.
- The rounded pointer chrome is macOS-only; Windows and Linux use a square window.
- No auto-update, offline reading, or notifications.
- The remote feed intentionally has no Tauri IPC access; app settings live in the local
  settings window.
- The macOS build targets Apple Silicon (`aarch64`).

---

## Icon provenance

The app icon is derived from `web-static/icon-512.png` in
[boringcode-dev/boring-signal](https://github.com/boringcode-dev/boring-signal) (MIT). The
tray and settings logo are derived from the same signal mark.

## Docs

- [docs/DESIGN.md](docs/DESIGN.md)
- [docs/IMPLEMENTATION-PLAN.md](docs/IMPLEMENTATION-PLAN.md)

## License

MIT — see [LICENSE](LICENSE).
