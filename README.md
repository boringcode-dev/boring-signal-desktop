# signal. desktop

A personal macOS menu-bar reader for [signal.](https://signal.boringcode.dev), built with Tauri v2. Clicking the menu-bar icon opens the live feed in a tray-anchored popover. External links open in the default browser.

The app has no local frontend: a borderless `WebviewWindow` loads the production site, so the feed, themes, filters, search, article preview, and saved items are exactly the web app's.

## Prerequisites

- macOS (developed and tested on macOS 27.2)
- Node.js 20+
- Rust stable and the Apple Command Line Tools (`xcode-select --install`)

A full Xcode installation is not required to build or run the app.

## Commands

```bash
npm install
npm run dev          # development build with devtools
npm run build:app    # release .app only
npm run build        # release .app and .dmg
```

Release artifacts:

- `src-tauri/target/release/bundle/macos/signal.app`
- `src-tauri/target/release/bundle/dmg/`

## Install

```bash
cp -R src-tauri/target/release/bundle/macos/signal.app /Applications/
open /Applications/signal.app
```

If the app was moved between machines as a download and macOS quarantines it:

```bash
xattr -dr com.apple.quarantine /Applications/signal.app
```

## Configuration

`SIGNAL_DESKTOP_URL` overrides the feed URL at launch. It must be an `http` or `https` URL with a host; anything else falls back to production.

```bash
SIGNAL_DESKTOP_URL=http://127.0.0.1:8788 npm run dev
```

## Behavior

- Left-click the tray icon toggles the popover; right-click opens the menu.
- The popover is a rounded panel with a pointer to the tray icon. It uses a native layer mask, so the shape stays fixed while the feed scrolls.
- Menu: Reload, Open in Browser, Launch at Login, Quit.
- Launching the app again exits the second instance immediately; there is only ever one tray icon.
- Same-origin navigation stays in the app; every other `http(s)` link opens in the default browser. Popups are denied and routed the same way.
- Reopening within 10 minutes preserves the page exactly as left (open preview, search, scroll). Reopening after more than 10 minutes reloads the feed.
- No Dock icon and no app-switcher entry; macOS uses `ActivationPolicy::Accessory`.
- Web-app state (theme, density, visible sources, preview/bookmark settings, visited links, saved items) persists in the WebView data store across launches.

## Known limitations

- Unsigned and unnotarized; personal use only.
- No auto-update, offline reading, notifications, or Escape-to-close.
- Do not enable Launch at Login from `npm run dev`: it registers the debug binary in `~/Library/LaunchAgents` instead of the installed app.
- The window implementation is a standard Tauri `WebviewWindow`. If the search field cannot receive keystrokes on a given machine under the Accessory activation policy, the documented fallback is a `tauri-nspanel`-backed panel; it is not in use today.

## Icon provenance

The app icon is derived from `web-static/icon-512.png` in [boringcode-dev/boring-signal](https://github.com/boringcode-dev/boring-signal) (MIT). The tray art is derived from the same signal logo as black-on-transparent template art.

## Development checks

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Docs

- [docs/DESIGN.md](docs/DESIGN.md)
- [docs/IMPLEMENTATION-PLAN.md](docs/IMPLEMENTATION-PLAN.md)
