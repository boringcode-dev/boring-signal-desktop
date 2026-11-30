# Native UI Parity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bring the desktop popover to the web app's look and feature set: six themes + Auto, brand header, web-shaped cards/chips/search, bookmarks, visited state, skeletons, tabbed settings, and personalization.

**Architecture:** A resolved-theme palette model shared by every view; a small set of shared UI primitives (header, chips, icon buttons) used by the feed; feed state grows a single-selected `Filter` and submitted-search model; the store grows bookmarks/interests/toggles with migration; the client gains `POST /api/personalize`.

**Tech Stack:** Rust, iced 0.14, reqwest/rustls, serde, cosmic-text fonts.

**Spec:** `docs/superpowers/specs/2026-11-30-native-ui-parity-design.md`

## Global Constraints

- No webview; payloads typed, rendered as text.
- Only `http(s)` URLs reach the OS opener.
- macOS-first; Windows/Linux stubs keep compiling under `cargo check`.
- Palette literals come from the web CSS custom properties; no `../boring-signal` build dependency.
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` stay clean.
- Existing persisted state files (`theme: "light"|"dark"`) must keep loading.

## Review Focus

1. **Old state files** — a file written by the shipped build (`theme: "dark"`, `density: "compact"`) must still load; a parse failure must not wipe density or visited.
2. **Saved filter with zero bookmarks** — renders the web's "No saved articles yet…" copy, never a blank or spinner.
3. **For-you degradation** — `personalization: "none"` or a network failure must show the normal feed with a caption/error, never an empty screen.
4. **Visited/bookmark after refresh** — saved and visited state must survive a refetch and a relaunch.
5. **Mermaid fences in previews** — must render the labelled fallback block, never raw unformatted text buried in a paragraph.

---

### Task 1: Theme system and state migration

**Files:**
- Modify: `src/theme.rs`, `src/store.rs`, `src/app.rs`, `src/main.rs`, `src/views/*.rs` (call sites)
- Test: inline tests in `src/theme.rs`, `src/store.rs`

**Interfaces:**
- Produces: `pub enum ThemeKey { Auto, Ink, Paper, Sepia, Terminal, Glacier, Ember }` (Default = Auto, `Serialize` lowercase, `Deserialize` accepting `"light"`→Paper and `"dark"`→Ink aliases); `pub fn label(self) -> &'static str`, `pub fn description(self) -> &'static str`, `pub fn is_dark(self) -> bool`, `pub fn resolve(preference: ThemeKey, system_dark: bool) -> ThemeKey`; `pub struct Palette { bg, bg_top, surface, surface_raised, border, border_strong, text, muted, accent, accent_soft, danger, warning: Color }`; `pub fn palette(theme: ThemeKey) -> Palette` (resolved key). `app::App` gains `pub system_dark: bool` and uses `theme::resolve` at paint time.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn auto_resolves_with_the_system() {
    assert_eq!(resolve(ThemeKey::Auto, true), ThemeKey::Ink);
    assert_eq!(resolve(ThemeKey::Auto, false), ThemeKey::Paper);
    assert_eq!(resolve(ThemeKey::Sepia, true), ThemeKey::Sepia);
}

#[test]
fn every_theme_has_a_distinct_background() {
    let keys = [Ink, Paper, Sepia, Terminal, Glacier, Ember];
    let bgs: std::collections::HashSet<_> = keys.iter().map(|k| format!("{:?}", palette(*k).bg)).collect();
    assert_eq!(bgs.len(), keys.len());
}

#[test]
fn old_theme_values_still_parse() {
    assert_eq!(serde_json::from_str::<ThemeKey>("\"light\"").unwrap(), ThemeKey::Paper);
    assert_eq!(serde_json::from_str::<ThemeKey>("\"dark\"").unwrap(), ThemeKey::Ink);
    assert_eq!(serde_json::from_str::<ThemeKey>("\"sepia\"").unwrap(), ThemeKey::Sepia);
    assert!(serde_json::from_str::<ThemeKey>("\"banana\"").is_err());
}
```

- [ ] **Step 2: Run `cargo test`** — expect FAIL (missing variants/functions).

- [ ] **Step 3: Implement** the enum, aliases, `resolve`, and the twelve palette tokens with the literals from the web CSS (`--bg`, `--bg-top`, `--surface`, `--surface-raised`, `--border`, `--border-strong`, `--text`, `--muted`, `--accent`, `--accent-soft`, `--danger`, `--warning`). Rename existing `card`/`card_hover` call sites to `surface`/`surface_raised`. Wire `system_dark` from `iced::system::theme()` in `subscription()` and store it in `App`.

- [ ] **Step 4: Run `cargo test` / `cargo clippy -- -D warnings`** — expect PASS.

- [ ] **Step 5: Commit** — `git add -A && git commit -m "feat: six-theme palette system with auto resolution"`.

---

### Task 2: Feed chrome — brand header, chips, expanding search

**Files:**
- Modify: `src/views/feed.rs`
- Test: inline helpers in `src/views/feed.rs`

**Interfaces:**
- Produces: `pub enum Filter { All, Source(String), Saved, ForYou }` with `Default = All`; `pub fn filter_for_chip(current: &Filter, chip: Chip) -> Filter` (selecting the active source returns to `All`); `pub enum Chip { Source(String), Saved, ForYou }`; `pub fn source_mark(source: &str) -> &'static str` (`"hackernews"→"HN"`, `"github"→"GH"`, `"huggingface"→"HF"`, else uppercase first two letters); `Feed` gains `pub filter: Filter`, `pub search_open: bool`, `pub submitted_search: String`, `pub system_dark: bool`; `FeedMsg` gains `SetFilter(Filter)`, `ToggleSearch`, `SearchSubmitted`, `ClearSearch`, `Refresh`, `OpenSettings`. `Feed::view` composes: header row (brand "signal." serif + accent dot, refresh icon, settings icon), controls row (chips + search toggle), search field (only when open, placeholder "Search title, summary, author, host", clear button), list, "View more".

- [ ] **Step 1: Write failing tests** for `filter_for_chip` (source chip toggles back to All; Saved/ForYou set their filter) and `source_mark` (the three known sources; fallback takes two uppercase letters), and `response_matches` continues to guard submitted search.

- [ ] **Step 2: Run `cargo test`** — expect FAIL.

- [ ] **Step 3: Implement** the header, chips (mono uppercase, active = accent text on `accent_soft`, source marks in a rounded tile), the search toggle + field + clear, and request wiring: requests fire on submit, filter change, and view-more; typing alone does not fetch. Escape closes/clears search first (existing order), then the preview, then hides.

- [ ] **Step 4: Run `cargo test` + `cargo clippy`** — expect PASS.

- [ ] **Step 5: Commit** — `feat: brand header, segmented filters, and expanding search`.

---

### Task 3: Web-shaped cards, visited state, skeletons

**Files:**
- Modify: `src/views/feed.rs`, `src/theme.rs` (style helpers if needed)
- Test: inline helpers in `src/views/feed.rs`

**Interfaces:**
- Produces: `pub fn card_meta(item: &Item) -> String` (web brief line, unchanged); `pub fn is_visited(visited: &[String], url: &str) -> bool`; `Feed` gains `pub visited: Vec<String>` (already held privately — make it `pub` for view). Card renders: mono accent `index.`, serif title (Palatino) with visited dimming, host row with `source_mark` + host + bookmark button, hairline bottom border, hover/focus left-accent gradient (approximated with `accent_soft` background and a 2px accent left border). Loading with no items renders six skeleton rows.

- [ ] **Step 1: Write failing tests** for `is_visited` (exact match only, empty list) and the skeleton row count constant (`SKELETON_ROWS == 6`).

- [ ] **Step 2: Run `cargo test`** — expect FAIL.

- [ ] **Step 3: Implement** the card and skeleton widgets; remove the boxed-card style. `cargo test`, `clippy`.

- [ ] **Step 4: Commit** — `feat: web-shaped cards with visited state and skeletons`.

---

### Task 4: Bookmarks and the Saved filter

**Files:**
- Modify: `src/store.rs`, `src/views/feed.rs`, `src/views/preview.rs`, `src/app.rs`
- Test: inline tests in `src/store.rs` and `src/views/feed.rs`

**Interfaces:**
- Produces: `pub struct Bookmark { pub url: String, pub title: String, pub source: String, pub host: String }`; `StoredState` gains `bookmarks: Vec<Bookmark>` (default empty), `bookmarks_enabled: bool` (default true), `article_preview: bool` (default true), `mermaid: bool` (default true), `interests: Vec<String>` (default empty). `pub fn toggle_bookmark(bookmarks: &mut Vec<Bookmark>, item: &Item) -> bool` (returns saved state, newest first, cap 500 — dropping the oldest). `FeedMsg::ToggleBookmark(String)`, `PreviewMsg::ToggleBookmark` (via a callback-free store handle on `Feed`).

- [ ] **Step 1: Write failing tests** for `toggle_bookmark` (add, remove, newest-first order, cap drops oldest) and for the Saved filter rendering "No saved articles yet." when empty (test the pure `saved_empty_copy()` helper).

- [ ] **Step 2: Run `cargo test`** — expect FAIL.

- [ ] **Step 3: Implement** the store fields, bookmark toggle on cards and preview, and the Saved filter list (from the store, newest first, no request); persist on every toggle.

- [ ] **Step 4: Run tests + clippy, then Commit** — `feat: bookmarks with a saved filter`.

---

### Task 5: Personalization (For-you and interests)

**Files:**
- Modify: `src/client.rs`, `src/store.rs`, `src/views/feed.rs`, `src/views/settings.rs`, `src/app.rs`
- Test: inline tests in `src/client.rs` and `src/views/settings.rs`

**Interfaces:**
- Produces: `pub struct PersonalizeResponse { pub generated_at: Option<String>, pub personalization: Option<String>, pub has_next: bool, #[serde(default)] pub items: Vec<Item> }`; `Api::personalize(&self, query: ItemsQuery, interests: &[String]) -> Task<Result<PersonalizeResponse, ApiError>>` (POST `{interests, source, sources, limit, offset}`); `pub fn parse_interests(raw: &str) -> Vec<String>` (one per line, trimmed, de-duplicated case-insensitively, max 20, drops empties); `pub fn personalization_caption(value: Option<&str>) -> Option<&'static str>` (`llm`→"Picked by the model", `similarity`→"Picked by similarity", `none`/other→"No personalization available").

- [ ] **Step 1: Write failing tests** for `items_url`-style body construction (assert serialized body contains interests/source/sources/limit/offset), `parse_interests` (trim, dedupe, cap 20), and `personalization_caption`.

- [ ] **Step 2: Run `cargo test`** — expect FAIL.

- [ ] **Step 3: Implement** the endpoint, the interests textarea (one per line) in Settings → Reading, the For-you chip path in `Feed::update` (captioned status line from `personalization_caption`), and persist interests on submit.

- [ ] **Step 4: Run tests + clippy, then Commit** — `feat: personalization with an interests editor and for-you filter`.

---

### Task 6: Tabbed settings — Appearance, Reading, Sources

**Files:**
- Modify: `src/views/settings.rs`, `src/app.rs`
- Test: inline tests in `src/views/settings.rs`

**Interfaces:**
- Produces: `pub enum SettingsTab { Appearance, Reading, Sources }` (Default Appearance); `SettingsMsg` gains `SetTab(SettingsTab)`, `SetTheme(ThemeKey)`, `SetDensity(DensityKey)`, `SetArticlePreview(bool)`, `SetMermaid(bool)`, `SetBookmarks(bool)`, `SaveInterests(String)`, `SourcesLoaded(Vec<String>)`. Appearance renders the theme grid (swatch tile + label + description, active = accent border) and the density pair; Reading renders preview/mermaid/bookmarks toggles and the interests editor; Sources lists the healthz sources with enable checkboxes (`Feed.sources`). Startup, About, Quit stay.

- [ ] **Step 1: Write failing tests** for the theme grid model (`pub fn theme_choices() -> [(ThemeKey, &'static str, &'static str); 7]` — Auto included, labels `Auto/Ink/Paper/Sepia/Terminal/Glacier/Ember`, descriptions `Follows device/Dark/Light/Warm/High contrast/Cool light/Warm dark`) and for toggled flags persisting via `Store`.

- [ ] **Step 2: Run `cargo test`** — expect FAIL.

- [ ] **Step 3: Implement** the tabs, panels, and persistence; App passes `system_dark` through so the preview of Auto resolves.

- [ ] **Step 4: Run tests + clippy, then Commit** — `feat: tabbed settings with appearance, reading, and sources`.

---

### Task 7: Preview typography, bookmark, and Mermaid fallback

**Files:**
- Modify: `src/views/preview.rs`, `src/client.rs` (Block already has `language`)
- Test: inline tests in `src/views/preview.rs`

**Interfaces:**
- Produces: `pub fn is_mermaid(block: &Block) -> bool` (kind Code and `language` equals `"mermaid"` case-insensitively); `pub fn mermaid_fallback_text() -> &'static str` ("mermaid diagram (rendered on the web)"); `PreviewMsg::ToggleBookmark`; the reader panel uses the serif display font for the title and headings, mono for code, `accent_soft` for inline code, and renders the Mermaid fallback block when `is_mermaid`.

- [ ] **Step 1: Write failing tests** for `is_mermaid` (true for mermaid fences, false for rust fences and non-code blocks) and the fallback label.

- [ ] **Step 2: Run `cargo test`** — expect FAIL.

- [ ] **Step 3: Implement** the typography, bookmark button (state from `Feed`/store via App), and the fallback block (bordered, mono source, muted label).

- [ ] **Step 4: Run tests + clippy, then Commit** — `feat: reader-style preview with bookmarks and a mermaid fallback`.

---

### Task 8: Side-by-side verification and docs

**Files:**
- Modify: `README.md` (features list), `docs/DESIGN.md` (status note if needed), `docs/assets/feed.png`, `docs/assets/settings.png`, `docs/assets/preview.png` (new)
- Test: manual, against the live web app

- [ ] **Step 1: Run the full verification block** — `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `scripts/bundle-macos.sh`.
- [ ] **Step 2: Walk the app against the web app** for: all seven theme choices, density, chips + Saved + For-you, submitted search + clear, bookmark add/remove/relaunch, visited dimming, skeletons on cold load, preview typography + mermaid fallback + "Open in browser", settings tabs, and Escape ordering.
- [ ] **Step 3: Capture fresh screenshots** (feed in two themes, settings, preview) and update the README feature list.
- [ ] **Step 4: Commit and push** — `docs: refresh screenshots and feature list for UI parity` and `git push`.
