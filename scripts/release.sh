#!/bin/sh
# Build Printroom as a universal app, sign it with the Developer ID
# certificate, notarize it, and write the zip for the GitHub release.
set -eu
cd "$(dirname "$0")/.."

version=$(node -p 'require("./src-tauri/tauri.conf.json").version')
identity=$(security find-identity -v -p codesigning |
  awk -F'"' '/Developer ID Application/ { print $2; exit }')
if [ -z "$identity" ]; then
  echo "The keychain has no Developer ID Application certificate." >&2
  exit 1
fi

APPLE_SIGNING_IDENTITY="$identity" \
  npm run tauri build -- --target universal-apple-darwin --bundles app

app=src-tauri/target/universal-apple-darwin/release/bundle/macos/Printroom.app
zip=src-tauri/target/Printroom-$version-universal.zip

# Apple notarizes a zip, but the ticket is stapled to the app. Thus the
# script makes the zip two times: one for Apple, one for the release.
rm -f "$zip"
ditto -c -k --keepParent "$app" "$zip"
xcrun notarytool submit "$zip" --keychain-profile notary --wait
xcrun stapler staple "$app"
rm "$zip"
ditto -c -k --keepParent "$app" "$zip"

spctl --assess --type execute --verbose "$app"
echo "$zip"
shasum -a 256 "$zip"
