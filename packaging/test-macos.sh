#!/bin/bash
# Run on an isolated Mac runner with no other PrismDisplay instance.
set -euo pipefail
dmg="$1"
version="$2"
test "$(uname -m)" = "$3"
work=$(mktemp -d)
mount="$work/mount"
installed="$work/PrismDisplay.app"
mkdir "$mount"
shasum -a 256 "$dmg"
hdiutil verify "$dmg"
hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$dmg"
trap 'hdiutil detach "$mount"' EXIT
test "$(readlink "$mount/Applications")" = /Applications
ditto "$mount/PrismDisplay.app" "$installed"
hdiutil detach "$mount"
trap - EXIT
plist="$installed/Contents/Info.plist"
plutil -lint "$plist"
test "$(plutil -extract CFBundleShortVersionString raw "$plist")" = "$version"
test "$(plutil -extract CFBundleIdentifier raw "$plist")" = com.prismdisplay.desktop
binary="$installed/Contents/MacOS/$(plutil -extract CFBundleExecutable raw "$plist")"
test -x "$binary"
lipo -info "$binary"
lipo "$binary" -verify_arch arm64 x86_64
codesign --verify --strict --deep --all-architectures --verbose=2 "$installed"
open -n "$installed"
for i in {1..20}; do
  pid=$(pgrep -x prism-display || true)
  if [[ -n "$pid" ]]; then break; fi
  sleep 1
done
[[ "$pid" =~ ^[0-9]+$ ]]
lsof -a -p "$pid" "$binary"
trap 'kill -TERM "$pid" 2>/dev/null || true' EXIT
sleep 6
kill -0 "$pid"
lsof -nP -a -p "$pid" -iTCP:48972 -sTCP:LISTEN
lsof -nP -a -p "$pid" -iUDP:48972
echo "Verified universal $version on $(uname -m): installed signature, launch, TCP and UDP"
