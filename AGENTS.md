# AGENTS.md

## Canonical shared instructions

This is the single canonical AI-agent guide for this repository.

- Do not add tool-specific instruction files such as `CLAUDE.md`, `CODEX.md`, `HERMES.md`, Copilot instructions, or Cursor rule files unless there is a hard technical requirement that `AGENTS.md` cannot satisfy.
- If an agent or editor supports repository instructions, point it at `AGENTS.md` rather than maintaining a parallel policy file.
- When updating agent guidance, update this file only.

## Project overview

`signal.` desktop is a Tauri v2 menu-bar app around
[signal.boringcode.dev](https://signal.boringcode.dev). The feed window loads the
live site; the settings window is a local HTML page. The app ships as
`boring-signal.app` from GitHub releases and the Homebrew tap.

## Repo layout

- `src-tauri/` — Rust/Tauri shell: windows, tray, navigation, settings, macOS chrome.
- `src-tauri/capabilities/default.json` — Tauri capabilities; settings window only.
- `ui/` — local settings page. `ui/settings-src.js` is bundled to `ui/settings.js`
  by `npm run build:ui`; the generated file is ignored.
- `docs/` — `DESIGN.md`, `IMPLEMENTATION-PLAN.md`, and screenshots.
- `.github/workflows/` — CI and tagged releases.

## Build & run

```bash
npm install
npm run dev
```

`npm run dev` and `npm run build` run `npm run build:ui` first. Point the feed at
a local web instance with:

```bash
SIGNAL_DESKTOP_URL=http://127.0.0.1:8788 npm run dev
```

The macOS app requires macOS 14 or newer.

## Test & verify

```bash
npm run build:ui
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm run build:app   # macOS .app
npm run build       # all bundles for the current OS
```

Run the relevant verification before calling work complete. Any change to
workflows, release configuration, versions, or the settings UI should also get a
local build.

## Architecture constraints

- The remote feed window must have no Tauri capability and no IPC access.
- Only the local settings window has a capability; every command must stay gated
  to the `settings` window label.
- Keep navigation structural: same-origin URLs stay in the WebView, other
  `http(s)` URLs go to the OS opener, and non-`http(s)` URLs never open externally.
- Do not duplicate the feed UI locally; the feed comes from the live site.
- Keep macOS-specific behavior (`macos.rs`, activation policy, `CAShapeLayer`
  mask) isolated so other platforms still build.
- Do not make the desktop repo depend on `../boring-signal` at build time.
- Preserve the single-instance guard and the window hide/focus behavior.

## Naming, versions, and release

- Product name is `boring-signal`; the bundle identifier remains
  `dev.boringcode.signal-desktop` so WebKit data and login-item identity persist.
- Keep the version in sync across `package.json`, `package-lock.json`,
  `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and
  `src-tauri/tauri.conf.json`; update the settings screenshot version too.
- Keep direct npm dependencies pinned to exact versions; update them deliberately.
- A `v*` tag runs `.github/workflows/release.yml`, builds macOS/Windows/Linux
  bundles, publishes the release, and dispatches the Homebrew tap update.
- The Homebrew cask lives in `boringcode-dev/homebrew-tap` as
  `boring-signal-desktop`; the future CLI formula will use `boring-signal`.

## Code style

- Rust: `rustfmt` and `clippy -D warnings`.
- JavaScript/CSS/HTML: 2-space indent, double quotes in JS, match existing style.
  No separate formatter or linter is configured.
- Prefer narrow, explicit diffs over broad rewrites.

## Security considerations

- Treat remote content as untrusted: no `withGlobalTauri`, no remote-domain IPC,
  and no capability for the feed window.
- Only `http(s)` URLs may be handed to the OS opener.
- Do not log, generate, or store secrets, tokens, or credentials.
- The Homebrew dispatch token is an Actions secret in this repo; never commit it.
- Release builds are unsigned and unnotarized; do not add Gatekeeper bypasses.
  See `SECURITY.md`.

## Docs policy

- Keep the README, `docs/DESIGN.md`, and `docs/IMPLEMENTATION-PLAN.md` accurate.
- Update installation, release, and security docs when behavior changes.
- Do not point readers at retired or alternate implementations.

## Commit / PR conventions

Conventional Commits (`feat:`, `fix:`, `chore:`, `docs:`, ...). Open a PR, wait
for green checks, and squash-merge.
