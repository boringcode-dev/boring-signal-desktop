# Security Policy

## Supported versions

Security fixes target the current `main` branch and the latest tagged desktop
release. Older releases and older Homebrew cask versions are not supported.

## Reporting a vulnerability

Please report suspected vulnerabilities by emailing
[hi@boringcode.dev](mailto:hi@boringcode.dev) instead of using the public issue
tracker. Include:

- a description of the issue
- steps to reproduce it
- the affected app version or commit
- the potential impact or a proof of concept

We will acknowledge the report within 48 hours and work to resolve it. Do not
include live secrets or credentials in a report.

## Scope

In scope:

- the Tauri shell: windows, tray, single-instance guard, login item, and popover mask
- isolation of the remote feed window and its lack of Tauri IPC access
- the local settings window and its label-gated commands
- external URL handling and the OS opener policy
- release artifacts and the checksums used by the Homebrew cask
- release and Homebrew dispatch workflows

Out of scope:

- the `signal.` web app, Cloudflare Worker, and D1 data — report those to
  [boringcode-dev/boring-signal](https://github.com/boringcode-dev/boring-signal)
- upstream feed content and parsers
- macOS, WKWebView, or Homebrew vulnerabilities
- the expected Gatekeeper warning for unsigned, unnotarized builds

## Security posture

- Remote content is untrusted: no `withGlobalTauri`, no remote-domain IPC, and no
  capability for the feed window.
- Only the local settings window has a capability; every native command checks
  the invoking window label.
- Only `http(s)` URLs are passed to the OS opener.
- No secrets, tokens, or credentials are stored in source control or logs. The
  Homebrew dispatch token is an Actions secret.
- Tauri capabilities are kept to the minimum needed by settings.
- Release artifacts and Homebrew cask checksums should be verified before use.

## Disclosure timeline

We aim to:

1. acknowledge receipt within 48 hours
2. reproduce and investigate the issue
3. develop and test a fix
4. publish a fixed release and update the Homebrew cask
5. notify the reporter of the resolution

This is a small personal project, so timelines are best-effort. We appreciate
responsible disclosure and will credit reporters unless they prefer to remain
anonymous.
