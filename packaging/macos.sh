#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
work=$(mktemp -d)
python3 -m venv "$work/env"
"$work/env/bin/python" -m pip install --disable-pip-version-check dmgbuild==1.6.7
swift packaging/background.swift packaging/install.png
if [[ -n "${PRISM_NOTARY_PROFILE:-}" ]]; then
  : "${APPLE_SIGNING_IDENTITY:?Set the Developer ID Application identity in your keychain}"
fi
if [[ "${1:-}" == "--assemble" ]]; then
  # Both inputs come from native builds of this commit in the same CI run.
  ditto -x -k "$2/arm64.zip" "$work"
  app="$work/PrismDisplay.app"
  exe="$app/Contents/MacOS/prism-display"
  lipo -create "$exe" "$2/x86_64" -output "$work/universal"
  install -m 755 "$work/universal" "$exe"
else
  npm run release -- --target universal-apple-darwin --bundles app
  app="src-tauri/target/universal-apple-darwin/release/bundle/macos/PrismDisplay.app"
fi
export PRISM_APP="$app"
lipo "$app/Contents/MacOS/prism-display" -verify_arch arm64 x86_64
# Seal the final bundle after merging slices. Ad hoc signing only checks integrity.
if [[ -n "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  codesign --force --timestamp --options runtime --sign "$APPLE_SIGNING_IDENTITY" "$app"
else
  codesign --force --sign - "$app"
fi
codesign --verify --strict --deep --all-architectures --verbose=2 "$app"
if [[ -n "${PRISM_NOTARY_PROFILE:-}" ]]; then
  codesign --verify --strict --deep "$app"
  codesign -dv --verbose=4 "$app" 2>&1 | grep '^Authority=Developer ID Application:'
  ditto -c -k --keepParent "$app" "$work/application.zip"
  xcrun notarytool submit "$work/application.zip" --keychain-profile "$PRISM_NOTARY_PROFILE" --wait
  xcrun stapler staple "$app"
  xcrun stapler validate "$app"
fi
version=$(node -p "require('./package.json').version")
dest="src-tauri/target/release/bundle/dmg"
mkdir -p "$dest" "$work/mount"
image="$dest/PrismDisplay_${version}_universal.dmg"
"$work/env/bin/dmgbuild" -s packaging/layout.py "PrismDisplay" "$image"
if [[ -n "${PRISM_NOTARY_PROFILE:-}" ]]; then
  codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$image"
  xcrun notarytool submit "$image" --keychain-profile "$PRISM_NOTARY_PROFILE" --wait
  xcrun stapler staple "$image"
  xcrun stapler validate "$image"
  spctl --assess --type open --context context:primary-signature "$image"
fi
hdiutil verify "$image"
hdiutil attach -nobrowse -readonly -mountpoint "$work/mount" "$image"
trap 'hdiutil detach "$work/mount"' EXIT
"$work/env/bin/python" packaging/verify.py "$work/mount"
codesign --verify --strict --deep --all-architectures "$work/mount/PrismDisplay.app"
