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
npm run release -- --bundles app
app="src-tauri/target/release/bundle/macos/PrismDisplay.app"
if [[ -n "${PRISM_NOTARY_PROFILE:-}" ]]; then
  codesign --verify --strict --deep "$app"
  codesign -dv --verbose=4 "$app" 2>&1 | grep '^Authority=Developer ID Application:'
  ditto -c -k --keepParent "$app" "$work/application.zip"
  xcrun notarytool submit "$work/application.zip" --keychain-profile "$PRISM_NOTARY_PROFILE" --wait
  xcrun stapler staple "$app"
  xcrun stapler validate "$app"
fi
version=$(node -p "require('./package.json').version")
case "$(uname -m)" in
    arm64) arch=aarch64 ;;
    x86_64) arch=x64 ;;
    *) exit 1 ;;
esac
dest="src-tauri/target/release/bundle/dmg"
mkdir -p "$dest" "$work/mount"
image="$dest/PrismDisplay_${version}_${arch}.dmg"
"$work/env/bin/dmgbuild" -s packaging/layout.py "PrismDisplay" "$image"
if [[ -n "${PRISM_NOTARY_PROFILE:-}" ]]; then
  codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$image"
  xcrun notarytool submit "$image" --keychain-profile "$PRISM_NOTARY_PROFILE" --wait
  xcrun stapler staple "$image"
  xcrun stapler validate "$image"
  spctl --assess --type open --context context:primary-signature "$image"
fi
hdiutil attach -nobrowse -readonly -mountpoint "$work/mount" "$image"
trap 'hdiutil detach "$work/mount"' EXIT
"$work/env/bin/python" packaging/verify.py "$work/mount"
