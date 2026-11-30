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

- the native app: window handling, tray, single-instance guard, login item, and popover mask
- API payload parsing and rendering of untrusted feed content
- external URL handling and the OS opener policy
- release artifacts and the checksums used by the Homebrew cask
- release and Homebrew dispatch workflows

Out of scope:

- the `signal.` web app, Cloudflare Worker, and D1 data — report those to
  [boringcode-dev/boring-signal](https://github.com/boringcode-dev/boring-signal)
- upstream feed content and parsers
- macOS, iced, or Homebrew vulnerabilities
- the expected Gatekeeper warning for unsigned, unnotarized builds

## Security posture

- There is no webview: no remote script ever executes inside the app.
- API payloads are parsed into typed structs and rendered as text, never as
  markup or code.
- Only `http(s)` URLs are passed to the OS opener.
- No secrets, tokens, or credentials are stored in source control or logs. The
  Homebrew dispatch token is an Actions secret.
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
