# signal. desktop — native UI parity design

Status: proposed
Date: 2026-11-30
Author: Eddie + Claude

## Intent

The native port shipped with a plausible but different UI from the web app. This pass brings
the popover to the web app's look and feature set so both surfaces share one mental model:
same six themes, same card anatomy, same settings surface, same reading loop.

## Goals

- Six themes plus Auto (Ink, Paper, Sepia, Terminal, Glacier, Ember; Auto follows macOS).
- Brand header: serif "signal." with the accent dot, refresh, settings.
- Cards matching the web: mono accent index, serif title, source mark beside the host,
  bookmark toggle, hover/focus left-accent treatment, visited dimming, skeleton loading.
- Segmented mono/uppercase source filters with source marks and a Saved filter.
- Search that expands from an icon, with "Search title, summary, author, host" and a clear
  button, on the web's behaviour (submit-time query, Escape closes).
- Bookmarks: save from cards and the preview, Saved filter, 500-item cap, persisted.
- Reader-style preview typography: serif headings, display title, quote/code/table styling,
  bookmark button, "Open in browser".
- Settings with Appearance / Reading / Sources tabs: theme grid with swatches, density,
  article-preview and Mermaid toggles, bookmark enablement, source list, interests editor.
- Personalization: interests editor, a For-you filter calling `POST /api/personalize`, and
  the `llm`/`similarity`/`none` result surfaced as the feed's status line.

## Non-goals

- Web-only chrome: install/update prompts, connection indicator, service-worker refresh,
  site footer, share dialogs, mobile safe-area handling.
- Account sync: bookmarks, interests, and visited links stay local.

## Constraints

- No webview anywhere. Payloads stay typed and render as text.
- Only `http(s)` URLs reach the OS opener.
- macOS-first; Windows/Linux stubs keep compiling.
- Single source of truth for palette tokens; no dependency on `../boring-signal` at build time.

## Approaches

### Themes

A single `ThemeKey` enum grows to `Auto, Ink, Paper, Sepia, Terminal, Glacier, Ember`.
`Palette` grows to the web's token set: `bg`, `bg_top`, `surface`, `surface_raised`,
`border`, `border_strong`, `text`, `muted`, `accent`, `accent_soft`, `danger`, `warning`.
Auto resolves through `iced::system::theme()` at boot and its change subscription. The value
is persisted as the preference (including `auto`); the resolved theme is what paints.

### Typography

Titles use a serif display face through cosmic-text: `Font::Name("Palatino")` with
`Family` fallback to the system serif; the web's stack (Iowan/Palatino/Georgia) degrades to
Palatino on macOS. Mono labels and the index use `Font::MONOSPACE`. Sizes convert the web's
rem scale at a 16 px base; line heights are set from the CSS ratios.

### Source marks (instead of SVG icons)

The web ships per-source SVG icons. Rasterising SVG in iced means adding a rasterizer
dependency for three small marks; instead each source renders as a rounded monogram tile
(`HN`, `GH`, `HF`) tinted with `accent_soft`, sized to the control height. This is a
deliberate native adaptation, documented in the design so it does not read as a drift bug.

### Mermaid

A real Mermaid renderer needs a browser engine; a webview is forbidden by the design and a
Rust implementation does not exist. Mermaid fences therefore render as a styled code block
labelled "mermaid diagram (rendered on the web)" with the diagram source, and the existing
"Open in browser" affordance remains the path to the rendered diagram. The Reading toggle
exists and switches this fallback on and off to match the web's setting.

### Personalization

`POST /api/personalize` with `{interests, source, sources, limit, offset}` is added to the
client. The interests editor lives in Settings → Reading and stores one interest per line
(trimmed, de-duplicated, capped at 20, matching the web's input). A "For you" chip requests
the personalization endpoint; the response's `personalization` field (`llm`, `similarity`,
`none`) renders as a small caption so a degraded result is visible rather than silent.

### Bookmarks and visited

`StoredState` grows `bookmarks: Vec<Bookmark>` (`url`, `title`, `source`, `host`, saved-at
order newest first, cap 500) and `bookmarks_enabled: bool`. The Saved chip lists persisted
bookmarks without a request; removing the last bookmark or disabling bookmarks restores the
feed. Visited URLs (already stored) now dim titles like `a:visited`.

### Settings

A tabbed view (Appearance / Reading / Sources) replaces the single column: the theme grid
with CSS-like swatch previews, density, preview + Mermaid toggles, bookmarks toggle, the
source list, and the interests editor. Startup, About and Quit stay as they are, with
Appearance gaining "Auto".

## Parts touched

- `theme.rs` — seven theme keys, the full palette token set, resolved-theme helper.
- `views/feed.rs` — header, chips, search, cards, skeletons, Saved, For-you, visited.
- `views/preview.rs` — reader typography, bookmark button, mermaid fallback, status caption.
- `views/settings.rs` — tabs, theme grid, reading toggles, sources, interests.
- `store.rs` — bookmarks, interests, toggles, theme preference; migration from the old file.
- `client.rs` — `personalize` request and models; error reasons surfaced.
- `app.rs` — system-theme subscription, new settings/feed wiring.

## Left to the builder

Exact spacing and type-scale tuning against the live web app, and the palette literals for
the five new themes (ported from the web CSS custom properties).
