#!/usr/bin/env bash
# Assembles boring-signal.app from the release binary. Unsigned and
# unnotarized on purpose (see SECURITY.md). The artifact name stays
# boring-signal.app so the Homebrew cask keeps working.
set -euo pipefail

cd "$(dirname "$0")/.."

cargo build --release

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app="target/release/boring-signal.app"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/boring-signal "$app/Contents/MacOS/boring-signal"
cp assets/icon.icns "$app/Contents/Resources/icon.icns"
sed "s/__VERSION__/$version/g" packaging/Info.plist > "$app/Contents/Info.plist"

echo "built $app ($version)"
