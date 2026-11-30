# AGENTS.md

## Canonical shared instructions

This is the single canonical AI-agent guide for this repository.

- Do not add tool-specific instruction files such as `CLAUDE.md`, `CODEX.md`, `HERMES.md`, Copilot instructions, or Cursor rule files unless there is a hard technical requirement that `AGENTS.md` cannot satisfy.
- If an agent or editor supports repository instructions, point it at `AGENTS.md` rather than maintaining a parallel policy file.
- When updating agent guidance, update this file only.

## Project overview

`signal.` desktop is a native macOS menu-bar app around
[signal.boringcode.dev](https://signal.boringcode.dev). The popover renders the feed with
native iced widgets from the site's JSON API; there is no webview anywhere. The app ships
as `boring-signal.app` from GitHub releases and the Homebrew tap.

## Repo layout

- `src/` — the Rust crate: iced application, tray, placement/mask, API client, views.
- `src/views/` — feed, article preview, and settings views.
- `src/macos.rs`, `src/windows.rs`, `src/linux.rs`, `src/platform.rs` — OS edges behind
  a common interface (activation, mask, login item).
- `assets/` — `icon.icns` (app icon) and `tray.png` (embedded menu-bar template icon).
- `packaging/Info.plist`, `scripts/bundle-macos.sh` — macOS bundle assembly.
- `tests/fixtures/` — recorded API payloads that pin the wire contract.
- `docs/` — `DESIGN.md`, `IMPLEMENTATION-PLAN.md`; `docs/archive/` holds the retired
  webview design and plan.
- `.github/workflows/` — CI and tagged releases.

## Build & run

```bash
cargo run
```

Point the app at a local web instance with:

```bash
SIGNAL_DESKTOP_URL=http://127.0.0.1:8788 cargo run
```

The macOS app requires macOS 14 or newer. Windows and Linux compile against stubs;
packaging for them is out of scope.

## Test & verify

```bash
cargo fmt --check
cargo clippy -- -D warnings
cargo test
scripts/bundle-macos.sh   # macOS .app
```

Run the relevant verification before calling work complete. Any change to workflows,
release configuration, versions, or the settings UI should also get a local bundle build.

## Architecture constraints

- There is no webview. API payloads are parsed into typed structs and rendered as text.
- Only `http(s)` URLs are ever handed to the OS opener; non-`http(s)` URLs are ignored.
- Unknown API fields and missing optionals must not crash the client; unparsable bodies
  become a rendered error state.
- Keep macOS-specific behavior (`macos.rs`, the `CAShapeLayer` mask, `SMAppService`)
  isolated so other platforms still build.
- Do not make the desktop repo depend on `../boring-signal` at build time.
- Preserve the single-instance guard and the window show/hide/focus behavior.
- Keep the popover shape constants (420×650, 10px pointer, 12px radius) in one place.

## Naming, versions, and release

- Product name is `boring-signal`; the bundle identifier remains
  `dev.boringcode.signal-desktop` so login-item identity persists.
- Keep the version in sync across `Cargo.toml` and `Cargo.lock`; update the settings
  screenshot version too.
- Keep direct dependencies pinned to exact versions; update them deliberately.
- A `v*` tag runs `.github/workflows/release.yml`, builds the macOS bundle, publishes the
  release, and dispatches the Homebrew tap update.
- The Homebrew cask lives in `boringcode-dev/homebrew-tap` as
  `boring-signal-desktop`; the future CLI formula will use `boring-signal`.

## Code style

- Rust: `rustfmt` and `clippy -D warnings`.
- Prefer narrow, explicit diffs over broad rewrites.
- No separate formatter or linter is configured for anything else.

## Security considerations

- Treat API content as untrusted: parse it into typed structs, render as text, never as
  markup or code.
- Only `http(s)` URLs may be handed to the OS opener.
- Do not log, generate, or store secrets, tokens, or credentials.
- The Homebrew dispatch token is an Actions secret in this repo; never commit it.
- Release builds are unsigned and unnotarized; do not add Gatekeeper bypasses.
  See `SECURITY.md`.

## Docs policy

- Keep the README, `docs/DESIGN.md`, and `docs/IMPLEMENTATION-PLAN.md` accurate.
- Update installation, release, and security docs when behavior changes.
- `docs/archive/` is a historical record only; do not point readers at retired
  implementations.

## Commit / PR conventions

Conventional Commits (`feat:`, `fix:`, `chore:`, `docs:`, ...). Open a PR, wait
for green checks, and squash-merge.
