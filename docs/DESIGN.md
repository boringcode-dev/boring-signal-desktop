# signal. desktop — Design

Status: draft for approval
Date: 2026-11-28
Author: Eddie + Claude

## Intent

A personal menu-bar app for `signal.` (https://signal.boringcode.dev). Clicking the
menu-bar icon opens a popover with the current feed, visually identical to the web
app. It should feel like an instant glance at the feed from the menu bar, without a
browser tab.

Tauri v2 is the chosen platform because the desktop app should be able to grow to
Windows and Linux later without a second UI implementation.

## Why Tauri

- Uses the OS WebView (WKWebView on macOS, WebView2 on Windows, WebKitGTK on Linux),
  so a v1 app ships around 5 MB instead of Electron's ~200 MB.
- Cross-platform tray, window, and packaging support.
- Rust backend is available later for native affordances (notifications, global
  shortcuts, offline cache) if the app outgrows the web view.
- The web app's own UI can be reused as-is, so there is no second styling surface
  to keep in sync.

## Goals

- Menu-bar-only app: no Dock icon, no app switcher entry.
- Left-click the tray icon toggles a popover anchored under the icon.
- The popover shows the real `signal.` UI: same cards, themes, filters, search,
  article preview, and saved items, because it loads the actual site.
- Clicking an external link (a card title, comments, GitHub link, etc.) opens the
  default browser, not the app window.
- Closing (clicking outside or pressing the tray icon again) is instant. Quick
  toggles preserve in-page state such as an open preview or a theme selection;
  reopening after a long gap reloads the feed (see Feed freshness). Escape-to-close
  is deferred (see Navigation policy).
- Persist web-app state (theme, settings, bookmarks, visited links) across launches
  through the WebView's own data store.
- Build and run on a machine with only Apple Command Line Tools (no full Xcode).
- Keep macOS-specific code isolated so Windows/Linux work can land later without
  rework.

## Non-goals (v1)

- Reimplementing the feed UI natively (cards, filters, search, preview).
- Offline reading, notifications, badge counts, or global hotkeys.
- Shipping Windows/Linux builds (the code must not block them; packaging is later).
- App Store distribution, notarization, auto-update, or release automation.
- Any change to the web app repository, its API, or its CORS policy.
- Server-side API work of any kind.

## Anti-goals

- Copying `style.css` or card markup into this repo. That guarantees visual drift.
- Bundling a browser engine.
- Exposing Tauri IPC to the remote page, or enabling remote-domain IPC access.
- Making the desktop repo depend on files in `../boring-signal` at build time.
- Adding a frontend framework for v1. The window loads a URL; there is no local UI
  to build.

## Approaches considered

| Approach | Outcome |
| --- | --- |
| Swift + `NSStatusItem` + `WKWebView` shell | Smallest bundle (~1–2 MB) and exact web parity, but macOS-only. Rejected because cross-platform is a stated requirement. |
| Native SwiftUI/AppKit menu-bar list | Best runtime cost, but requires reimplementing cards, themes, and states, and invites visual drift. Rejected. |
| Tauri v2 tray app loading the live site | Exact parity, ~5 MB, cross-platform tray/window support. **Chosen.** |
| Tauri v2 with a local compact feed frontend calling `/api/items` | Full control and offline capability, but duplicates card markup and loses the web app's search/preview features unless we rebuild them. Deferred to a possible v2, not v1. |

## Architecture

### Shape

```
Tray icon ──left click──▶ toggle borderless window (positioned under icon)
   │                          │
   │ right click              ▼
   └──▶ menu            WebView → https://signal.boringcode.dev
                              │
                              ├─ internal navigation stays in the app
                              └─ external / new-window URLs → default browser
```

The app is a Tauri v2 application with no local frontend in v1. The main window is
created programmatically in Rust with `WebviewUrl::External`, which is required to
attach `on_navigation` and `on_new_window` handlers.

### Window behavior

- Transparent borderless windows (`decorations: false`, `transparent(true)`, no
  shadow). The feed is 420×650 (420×640 off macOS): a 10px pointer strip above
  640px of content. The settings window is 420×320 (420×310 off macOS). On macOS a
  native `CAShapeLayer` mask on each webview's host view provides the rounded (12px)
  popover shape and the upward pointer. The mask is viewport-fixed, so it survives
  scrolling and clips dialog backdrops; the page is offset 10px and a fixed top band
  keeps content out of the pointer.
- `always_on_top(true)`, `skip_taskbar(true)`, not resizable.
- Created hidden at startup; the tray click shows the relevant window, positions it
  under the tray icon, clamps it to the tray's monitor, and focuses it. Tray events
  report the icon rect in the screen's physical pixels, so the shell resolves the
  cursor's display before converting to logical points; on mixed-scale setups the
  physical point alone is ambiguous. The app is activated first so the Accessory app
  actually becomes key; otherwise hide-on-blur would close the popover immediately.
- Launching the app again, for example from Finder while Launch at Login is active,
  exits the second instance and shows the existing feed popover instead of adding a
  second tray icon (tauri-plugin-single-instance).
- Any click that moves focus out of the app hides the window. Hide-on-blur is
  disabled in debug builds so the inspector/dev workflow is usable.
- Tray icon is a monochrome template image so macOS renders it correctly in light
  and dark menu bars. Left-click toggles the feed window; right-click toggles the
  settings window.
- On macOS, set `ActivationPolicy::Accessory` in setup so no Dock icon is shown.
  The activation policy and the layer mask are the macOS-specific behaviors; the
  mask is the only piece Windows/Linux would need to replace with an equivalent
  region mask.

### Settings

Right-clicking the tray icon toggles a second transparent popover, `settings`, with
the same rounded mask. It is a local page (`ui/settings.html`) and the only window
with a Tauri capability; its script is bundled with esbuild and calls app commands
that are all gated to the `settings` window label.

- **Open on startup** registers the app as a modern macOS login item through
  `SMAppService.mainApp` (Windows/Linux keep tauri-plugin-autostart). The old
  LaunchAgent from 0.1.x is migrated once at launch, and is removed only after the
  modern item registers. If macOS requires approval, the panel reports it and
  offers a shortcut to System Settings → Login Items.
- **About** shows the app version and links to signal.boringcode.dev, the GitHub
  repository, boringcode.dev, and the contact email.
- **Quit signal.** exits the app.
- Escape, or clicking outside, hides settings; opening one popover hides the other.

The remote feed window has no IPC capability and cannot invoke any native command.

### Feed freshness

The page is an SSR snapshot, and the site itself does not refresh feed data when the
popover is shown. The app records when the popover was hidden and applies one rule:

- Hidden for 10 minutes or less: reopen without reloading, preserving an open
  article preview, search text, scroll position, and theme.
- Hidden for more than 10 minutes: reload the WebView as part of showing it, so the
  SSR page fetches the current feed. A wall-clock comparison also covers
  wake-from-sleep.
- A popover left open for hours is not refreshed automatically; the site's in-page
  refresh control covers that case.

The 10-minute threshold is a single constant. Reloading is a page reload, so the
web app's own caching and behavior apply unchanged.

### Navigation policy

One pure function classifies every URL interception:

- Internal: same origin as the configured app URL → allow in the WebView.
- External: any `http`/`https` URL on another origin → open with
  `tauri-plugin-opener` and deny navigation in the app.
- Ignore: anything else (custom schemes, `about:blank`, etc.) → deny silently or
  route according to platform defaults; never open non-`http(s)` URLs externally
  without an explicit allow list.

`on_new_window` denies every popup and routes new-window `http(s)` URLs through the
same external-open path. This covers `target="_blank"` links, which the web app uses
for card titles, footer links, and the "Open source" actions. All current
`target="_blank"` usages point at external URLs, so routing every new window
externally does not break a same-origin flow today. `on_navigation` applies the same
policy to top-level navigations.

The desktop chrome also hides the site's `.site-footer`, so **View more** is the
last item, and injects a card-click policy: with article preview disabled, clicking
anywhere on a card navigates to its article URL, which the navigation policy opens
in the default browser. With preview enabled, the site's own preview handler keeps
the click.

Escape-to-close is deferred. The page uses Escape to close the article preview,
clear search, and dismiss dialogs, but the preview handler does not call
`preventDefault`, so a remote-page listener cannot reliably tell whether the page
already consumed the key. A selector-based workaround would couple the app to the
site's DOM. V1 closes on click-outside and tray-click only; Escape can return later
if the page exposes an explicit signal.

### Persistence

The app uses the WebView's default persistent data store. The web app already keeps
theme, density, visible sources, preview/bookmark settings, visited links, and saved
items in `localStorage`; all of it persists in the app's WebKit data directory,
separate from Safari's. No native storage is introduced in v1.

### Configuration

- Production URL is the built-in default: `https://signal.boringcode.dev`.
- `SIGNAL_DESKTOP_URL` environment variable overrides it at launch, so the app can
  point at `http://127.0.0.1:8788` during local web development. The value must be
  `http(s)`; invalid values fall back to production.
- No settings file, no user-facing URL configuration.

### Failure behavior

- Window loads with the WebView's network state. If the site is unreachable, the
  window shows the WebView's error surface; reopening after the staleness threshold,
  or the site's own refresh control, retries. A polished offline/error page is out of
  scope for v1.
- A failed external open is logged to stderr and otherwise ignored (no dialogs).

### Security posture

- Remote content is treated as untrusted: no `withGlobalTauri`, no remote-domain IPC,
  and no capability for the feed window.
- Only the local settings window has a Tauri capability, and every app command it
  can call checks the invoking window label.
- Only `http(s)` URLs are ever handed to the OS opener.
- No secrets, tokens, or credentials are handled by the desktop app.

## Repository

```
boring-signal-desktop/
├── package.json                 # pinned CLI + esbuild; dev/build/build:ui scripts
├── README.md
├── LICENSE
├── docs/
│   ├── DESIGN.md
│   ├── IMPLEMENTATION-PLAN.md
│   └── assets/
├── ui/
│   ├── settings.html
│   ├── settings.css
│   ├── settings-src.js          # bundled to ui/settings.js at build time
│   └── signal.svg
├── .github/workflows/
│   ├── ci.yml
│   └── release.yml
└── src-tauri/
    ├── Cargo.toml               # tauri v2, tray-icon feature, single-instance
    ├── build.rs
    ├── tauri.conf.json          # window defaults, bundle identity, icons
    ├── capabilities/
    │   └── default.json         # settings window only
    ├── icons/                   # app icons + tray template icon
    └── src/
        ├── main.rs
        ├── lib.rs               # builder, setup, window events, commands
        ├── navigation.rs        # pure URL classification + unit tests
        ├── state.rs             # freshness state + unit tests
        ├── window.rs            # popovers, placement, mask application
        ├── tray.rs              # left/right tray events
        ├── settings.rs          # settings commands + label/URL tests
        ├── chrome.rs            # popover CSS and mask geometry
        └── macos.rs             # NSApplication activation, cursor location, mask
```

The repo is independent of `../boring-signal`. Icon source art is copied once from
the web repo and committed here with a provenance note in the README.

## Tooling and build

- Tauri v2 (current stable), Rust with `rustfmt` and `clippy -D warnings`.
- `@tauri-apps/cli` and `esbuild` pinned as dev dependencies; `npm run dev` and
  `npm run build` run `npm run build:ui` first.
- Local builds produce unsigned bundles; releases are built by GitHub Actions for
  macOS, Windows, and Linux. Signing/notarization is still a later project.
- No full Xcode required: Tauri's bundler uses Command Line Tools plus `codesign`.
  This is verified in the first milestone, before UI polish.

## Verification

Automated:

- `cargo test` covers URL classification, monitor clamping, freshness state, settings
  command authorization, and opener URL validation.
- `cargo fmt --check` and `cargo clippy -- -D warnings`.
- GitHub Actions CI verifies on Ubuntu and builds the app on macOS, Windows, and
  Linux; a `v*` tag publishes the three platform bundles with generated release
  notes.

Manual, on the built app:

1. Launch: tray icon appears, Dock has no signal icon.
2. Left-click tray: feed popover opens under the icon with web styling.
3. Right-click tray: settings popover opens under the icon; left-click closes it.
4. Filters, search, theme switch, article preview, and saved items behave as on the
   web.
5. Click a card title and a footer GitHub link: both open in the default browser and
   the app window stays on the feed.
6. Freshness: hide briefly and reopen with a preview open — it is still open; hide
   longer than the threshold (temporarily lowered for the test) and reopen — the
   feed reloads.
7. Click outside closes the open popover; opening one popover closes the other.
8. Settings shows the version; Open on startup registers the macOS login item and
   reports any approval requirement; links open in the browser; Quit exits.
9. Launching the app again exits the second process and shows the feed popover.
10. Quit and relaunch: theme and other web settings persist.
11. With article preview off, clicking a card opens the article in the default
    browser; with preview on, the site's preview opens instead.

## Risks and open questions

- **Keyboard focus in a borderless Tauri window.** The search field and settings
  controls need text input. The app now activates itself before showing a window;
  verify keyboard input in both popovers.
- **`on_new_window` support.** Available on desktop targets in Tauri v2; verify
  behavior for `target="_blank"` in WKWebView early, since the web app relies on it.
- **Escape-to-close.** Deferred for the remote feed because the web app does not give
  a reliable page-consumed signal. The local settings page closes on Escape.
- **Positioning across displays.** Menu-bar icons live on displays with different
  backing scales; the tray rect is physical, so the shell resolves the cursor's
  display and converts to logical points before clamping to that monitor's frame.
- **Site changes.** The app depends on the site's origin and its use of
  `target="_blank"`, not on DOM structure. The navigation policy is intentionally
  structural, not selector-based, to stay resilient.
- **Cross-platform chrome.** The native layer mask is macOS-only; Windows/Linux build
  and run with a square window until an equivalent region mask is added.

## What is left to the builder

- Tray icon artwork refinement and the Linux tray-position fallback where geometry
  may be unavailable.
- A Windows/Linux equivalent of the macOS layer mask.
- Signing, notarization, and auto-update.
