# Make a release

`scripts/release.sh` builds the universal app and signs it. Then the script sends the app to Apple for notarization and attaches the notarization ticket to the app. Last, the script writes the zip file and shows its SHA-256 checksum.

The script stops if the working tree has changes that are not in a commit. Thus the signed app always agrees with a commit and its tag.

## Items in the keychain

The script needs these items in the login keychain:

- A "Developer ID Application" certificate for the team `2SGBXBM6J8`, and its private key. Make the certificate on developer.apple.com, in Certificates, Identifiers & Profiles.
- A notarytool profile with the name `notary`.

To make the profile, do this procedure one time:

1. Make an app-specific password on account.apple.com, in Sign-In and Security.
2. Run `xcrun notarytool store-credentials notary --apple-id <Apple ID> --team-id 2SGBXBM6J8`.
3. Type the app-specific password when the command asks for it.

## Procedure

1. Set the new version in `package.json`, `src-tauri/tauri.conf.json`, and `src-tauri/Cargo.toml`.
2. Run `npm install`, then run `cargo check` in `src-tauri`. These commands update the lock files.
3. Commit the change with the subject `Version <version>`.
4. Run `scripts/release.sh`. The script stops if Apple does not accept the app.
5. Push the commit.
6. Run `gh release create v<version> src-tauri/target/Printroom-<version>-universal.zip --title "Printroom <version>"`.
7. Update the cask in the `dashpes/homebrew-tap` repository. The README of that repository gives the procedure.

## The first build after a change to the script

The script sets `RUSTFLAGS`, so that the binary does not contain the home directory. Cargo compiles all crates again when `RUSTFLAGS` changes. Only the release script uses the directories of the universal build. Thus the normal builds stay the same.
