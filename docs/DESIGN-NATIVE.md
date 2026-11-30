# signal. desktop — native (no-webview) redesign proposal

Status: approved — stack chosen: iced
Date: 2026-11-30
Author: Eddie + Claude

## Intent

Replace the WebView-based architecture of the current app with a desktop-native
implementation: the menu-bar popover renders the feed itself with native widgets —
no embedded browser anywhere — while consuming the existing `signal.` JSON API.
The product shape stays the same: menu-bar icon, popover under the icon, instant
glance at the feed, external links in the default browser, settings popover, login
item, single instance.

This proposal deliberately reverses two v1 decisions. Reimplementing the feed UI
natively was a v1 non-goal, and copying card styling into this repo was an
anti-goal ("guarantees visual drift"). The analysis below explains why both are
now acceptable, and what the webview was actually buying us.

## Current state

The shipped app (v0.3.0) is a Tauri v2 shell. The feed window loads the live site
(https://signal.boringcode.dev) in a WKWebView; there is no local feed code. Tauri
supplies everything around the webview:

- Tray icon + left/right click events
- Popover window: transparent, borderless, always-on-top, positioned under the
  tray icon (tauri-plugin-positioner, `TrayBottomCenter`), clamped to the monitor
- Hide-on-blur, app activation before show (`ActivationPolicy::Accessory`),
  `CAShapeLayer` rounded mask with pointer (macOS only)
- Single-instance guard (tauri-plugin-single-instance)
- External URL opening (tauri-plugin-opener), login item (`SMAppService` +
  migration of the 0.1.x LaunchAgent)
- Capability model: only the local `settings` window has IPC
- Feed freshness: hidden > 10 min ⇒ reload the SSR page; hidden ≤ 10 min ⇒ show
  as-is (in-page state preserved)

Non-UI logic is already clean, portable Rust: `navigation.rs` (pure URL
classification + unit tests), `state.rs` (freshness state + tests), the settings
command gating, and the `SMAppService` code.

## The web app's API surface (research findings)

The `signal.` web app is a Cloudflare Worker serving an SSR page, but the JSON
API already returns everything the popover displays — fully composed, so a
native client renders text, not logic:

| Endpoint | What it returns |
| --- | --- |
| `GET /api/items?source=&sources=&q=&limit=&offset=` | `{generated_at, source, sources, query, offset, limit, has_next, items[]}`. Each item: `{source, index, title, url, comments_url, brief, brief_prefix, brief_suffix, brief_date_iso, brief_date_kind, host}`. `limit` default 12, max 100. Edge-cached. |
| `GET /api/preview?url=…` | `{url, title, site_name, byline, published_at, reading_minutes, blocks[]}`. The worker validates the URL against known items (anti-open-proxy) and rate-limits per IP; errors carry a `reason` (`invalid_url`, `rate_limited`, `timeout`, `unexpected`, `no_content`). |
| `POST /api/personalize` | Body `{interests, source, sources, limit, offset}` → `{generated_at, personalization: "llm"\|"similarity"\|"none", has_next, items[]}`. Rate-limited. Used by the web UI today. |
| `GET /healthz` | `{status, total_items, sources: [{source, last_attempt_at, last_success_at, last_error, item_count}]}` |
| `GET /api/version` | App version string |

Preview blocks are a closed, five-kind inventory (from `core/preview.ts`):
`heading | paragraph | list | quote` as plain text or rich segments
(`{text, href?, strong?, em?, code?}`), `code` (text + language hint),
`image` (src/alt/caption/dimensions), `table` (header + string rows).
Bounded per-article (max 40k chars, max blocks, max images).

Two facts that make a native client viable with **zero web-app changes**:

1. **CORS is irrelevant.** The worker sets no CORS headers because it assumes a
   same-origin browser client. Native HTTP clients (reqwest, NSURLSession) are
   not subject to CORS at all.
2. **Cards arrive pre-composed.** Briefs, count formatting, date labels, and host
   labels are composed server-side (`buildCards` in `core/service.ts`). The
   client's job is layout and typography, which bounds the visual-drift risk.

Also relevant: client-facing responses are `private, no-store`; the worker does
its own edge caching keyed on data freshness, so a native client that refetches
on show is cheap (the same request the SSR page would make) and should follow the
app's own staleness rule rather than the web app's.

## Approaches considered

| Approach | Trade-offs | Outcome |
| --- | --- | --- |
| **SwiftUI menu-bar app** (`NSStatusItem` + nonactivating `NSPanel`, or `MenuBarExtra`) | Best macOS integration: system-managed tray positioning, dismissal, appearance, masking, `SMAppService`. `MenuBarExtra` alone is not enough: `.searchable()` is unsupported there and keyboard focus is unreliable even with `.menuBarExtraStyle(.window)` — a search-first popover needs `NSStatusItem` + `NSPanel` with `canBecomeKey` + `makeKeyAndOrderFront`. macOS-only: drops the cross-platform story that justified Tauri in v1, and the Rust shell is retired. Least code overall for a macOS-only product. | Rejected for now — macOS-only; documented as the fallback if cross-platform stops mattering |
| **iced 0.14 + `tray-icon` crate + winit** | Single-language Rust codebase, cross-platform (winit), ~5–11 MB binaries. Reuses existing Rust almost verbatim: `navigation.rs`, `state.rs`, `SMAppService` login-item code, the `CAShapeLayer` mask pattern (applied to the winit `NSView` via `raw-window-handle`), URL-policy tests. Iced has **no tray icon in core** (confirmed against the 0.14 changelog) — the `tray-icon` crate (from the Tauri team, winit-compatible) fills it, and window positioning/hide-on-blur/single-instance are hand-rolled. `cosmic-text` + the styling API are well suited to a text-dense card list. | **Chosen** |
| **egui** | Immediate-mode Rust GUI, fastest to prototype, but weaker layout/styling control for a polished card feed; same missing-tray gap. | Rejected: worse fit |
| **Slint** | Declarative DSL with good styling, but GPLv3-or-paid commercial licensing and ~21 MB binaries. | Rejected: licensing + weight |
| **Tauri v2 + local frontend calling `/api/items`** (v1's deferred option) | Still embeds a webview, so it fails the explicit "native instead of webview" requirement. | Rejected on the requirement |
| Qt / GTK Rust bindings | Heavyweight dependencies, LGPL/Qt licensing, poor fit for a 420×650 popover. | Rejected |

**Decision (2026-11-30): iced.** Cross-platform remains the requirement, as it
was for Tauri in v1, and iced keeps the codebase in one language with the
existing Rust modules reusable. SwiftUI stays on record as the macOS-only
fallback: nothing below depends on iced's widget layer in a way SwiftUI
couldn't reproduce if the app ever becomes macOS-only.

## Architecture (iced)

```
Tray icon (tray-icon crate) ──left click──▶ toggle popover window (winit, transparent,
   │                                        borderless, always-on-top, positioned
   │ right click                            under the icon, clamped to monitor)
   └──▶ settings view
                                             │
                    iced app ── reqwest ──▶ https://signal.boringcode.dev/api/items
                                            https://signal.boringcode.dev/api/preview
                                             │
                    external http(s) URLs ──▶ OS opener (default browser)
```

### Modules

| Module | Content |
| --- | --- |
| `main.rs` / `app.rs` | winit event loop + iced `Application`; window attributes (decorations false, transparent, always-on-top, skip taskbar); single-instance guard (hand-rolled: existing-instance socket / `NSWorkspace` check); hide-on-blur (disabled in debug, as today) |
| `tray.rs` | `tray-icon` status item, template icon, left/right click events |
| `position.rs` | Popover placement under the tray icon: macOS via status-item window frame; Windows via `Shell_NotifyIconGetRect` / cursor position; Linux fallback where geometry is unavailable (same caveat as v1) |
| `client.rs` | reqwest (rustls) + serde models mirroring the API payloads above; typed errors; retry surface for unreachable site |
| `views/` | Feed list (cards from API fields: title, brief line, host, comments), source filter chips, search box, pagination ("View more"), article preview (block renderer for the five block kinds + inline segments; images fetched async), settings view (About, Open on startup, Quit), theme/density handling |
| `store.rs` | Local persistence for theme, density, source selection, visited links — a JSON file in the app data directory; SQLite only if saved items grow beyond that |
| `navigation.rs` | Ported unchanged (pure URL classification + tests); external links still go through the http(s)-only opener |
| `state.rs` | Ported; the staleness rule now means "refetch `/api/items` on show" instead of "reload the SSR page" |
| `macos.rs` | Ported `ActivationPolicy::Accessory`, `CAShapeLayer` mask on the winit view, `SMAppService` login item |
| `windows.rs` / `linux.rs` | Platform stubs (square window until region-mask equivalents exist) |

### Behavior parity and improvements

- Feed freshness: hidden ≤ 10 min ⇒ reopen in-place (scroll, filters, open
  preview, theme preserved in memory); hidden > 10 min ⇒ refetch `/api/items` on
  show. Same single constant. Better than v1: the SSR snapshot + full page reload
  dance disappears; the API's edge cache makes the refetch cheap.
- Preview: `/api/preview` blocks render natively in the popover; block kinds are
  a closed inventory (above), so the renderer is bounded. Server-side rate
  limits and anti-open-proxy validation apply unchanged.
- Settings: native view replaces `ui/settings.html`. About (app version +
  `/api/version` + links), Open on startup (`SMAppService`, with the same
  LaunchAgent migration), Quit. The settings page is the last piece of web
  content in the app; after it, the repo has no webview and no HTML UI.
- Escape-to-close: now implementable — keyboard is fully ours. The v1 deferral
  ("remote page may consume the key") disappears with the remote page. Escape
  closes preview first, then search, then the popover, mirroring the site's
  behavior.
- Personalization: the API and the web UI both support it; see Scope.

### Security posture

Strictly better than v1, by construction:

- No webview ⇒ no remote script execution, ever. The entire XSS/remote-IPC
  class is eliminated; the v1 capability model (feed window has no IPC) becomes
  moot because there is no remote content at all.
- All API payloads are parsed into typed structs and rendered as text; nothing
  is interpreted as markup or code.
- Only `http(s)` URLs are ever handed to the OS opener (`navigation.rs` policy
  ported unchanged).
- No secrets, tokens, or credentials.
- Bundle identifier stays `dev.boringcode.signal-desktop` so login-item identity
  persists (the WebKit data directory becomes irrelevant).

### Scope

Native v1 targets feature parity with the shipped app: feed with source chips,
search, pagination, article preview, external links in browser, light/dark
theme, density, settings popover, login item, single-instance, freshness rule,
single-instance relaunch behavior.

Non-goals (unchanged from v1): offline reading, notifications, badges, global
hotkeys, Windows/Linux packaging (code must not block them), notarization,
auto-update, server-side work.

Personalization is deferred to a fast-follow. The API is unchanged and a
native client can call it directly, but the interests editor is a second input
surface; v1 parity targets the core reading loop first. (Recorded as a
decision, not a blocker.)

### State migration

Theme, density, and visited links currently live in the WebView's data store
(WKWebsiteDataStore), which a native app cannot read portably. Users start with
defaults once; theme/density are one-click to restore. Nothing else of
substance is in the web store — a static-JS grep of the web app found only
`signal.uiDensity` and `signal.theme` in localStorage.

## Migration path

- Same repository. When this design is approved and planned, the Tauri shell
  (`src-tauri/`, `ui/`, the Tauri CLI in `package.json`) is replaced by the
  native crate; `docs/DESIGN.md` and `docs/IMPLEMENTATION-PLAN.md` stay as the
  v1 record until the native build ships, then get updated per the docs policy
  (never point readers at retired implementations).
- Product name stays `boring-signal`, artifact stays `boring-signal.app`, so the
  Homebrew cask and release workflow names hold; `release.yml` swaps the Tauri
  CLI for the new packaging path.
- Version sync across `package.json`, `Cargo.toml`, `Cargo.lock`,
  `tauri.conf.json` simplifies to the files that remain.
- First milestone before any UI polish: tray icon + transparent popover +
  keyboard focus on macOS, proving the two riskiest hand-rolled pieces.

## Risks and open questions

- **Keyboard focus in a transparent borderless winit window.** The known-good
  macOS pattern (nonactivating `NSPanel`, `canBecomeKey`,
  `makeKeyAndOrderFront`) must be reproduced on winit. This is the biggest
  technical risk of the iced path; the SwiftUI path has it solved by the
  platform. Milestone one exists to kill this risk first.
- **Tray positioning on Windows/Linux.** Same caveat as v1; Linux may need the
  documented geometry fallback.
- **Styling parity.** A one-time port of the web CSS values (colors, spacing,
  radii) into the iced theme. Drift is bounded because all text composition is
  server-side; the site's card markup changing no longer breaks the app.
- **Preview renderer.** Largest new UI surface (five block kinds + inline
  segments), but a closed inventory.

## What is left to the builder

- A tray-icon + winit + transparent-popover spike on macOS (milestone one).
- Exact reqwest/serde models from the API payloads (shapes above).
- The block renderer and its visual style.
- Windows/Linux equivalents of the mask and positioning.
- Release-pipeline changes (no Tauri CLI).
- Signing, notarization, auto-update (unchanged later work).
