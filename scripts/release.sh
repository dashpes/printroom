#!/bin/sh
# Build Printroom as a universal app, sign it with the Developer ID
# certificate, notarize it, and write the zip for the GitHub release.
set -eu
cd "$(dirname "$0")/.."

# The release must be the committed source. A change that is not in a
# commit would ship with a signature, and the tag would not match the app.
if [ -n "$(git status --porcelain)" ]; then
  echo "The working tree has changes. Commit them first." >&2
  exit 1
fi

# The team ID selects the certificate. A keychain can hold the
# certificates of more than one team.
team=2SGBXBM6J8
version=$(node -p 'require("./src-tauri/tauri.conf.json").version')
identity=$(security find-identity -v -p codesigning |
  awk -F'"' -v team="($team)" '/Developer ID Application/ && index($2, team) { print $2; exit }')
if [ -z "$identity" ]; then
  echo "The keychain has no Developer ID Application certificate for team $team." >&2
  exit 1
fi

# The binary keeps the source paths of the crates for panic messages.
# The remap writes ~ in place of the home directory.
APPLE_SIGNING_IDENTITY="$identity" \
RUSTFLAGS="--remap-path-prefix=$HOME=~" \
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
