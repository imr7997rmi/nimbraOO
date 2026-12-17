#!/usr/bin/env bash
# nimbraOO: builds a universal (Apple Silicon + Intel) app and installs it as
# /Applications/nimbraOO.app, beside the official Nimbra.app (left untouched).
# It shares Nimbra's data folder (~/Library/Application Support/Nimbra): don't run both at once.
# The build number (NIMBRAOO_BUILD, also CFBundleVersion) lets the app update itself from
# the Nivvoo Apps feed (src/update.rs). Leaves the app in target/bundle-universal/.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
unset CARGO_TARGET_DIR
export NIMBRAOO_BUILD="${NIMBRAOO_BUILD:-$(date +%Y%m%d.%H%M)}"

NIMBRA_SKIP_SIGN=1 ./scripts/bundle-macos.sh
NIMBRA_SKIP_SIGN=1 NIMBRA_MAC_TARGET=x86_64-apple-darwin ./scripts/bundle-macos.sh

ARM=target/bundle/Nimbra.app
INTEL=target/bundle-x86_64-apple-darwin/Nimbra.app
OUT=target/bundle-universal/nimbraOO.app
rm -rf "$OUT"
mkdir -p "$(dirname "$OUT")"
ditto "$ARM" "$OUT"
for bin in nimbra nimbra-mcp; do
  lipo -create "$ARM/Contents/MacOS/$bin" "$INTEL/Contents/MacOS/$bin" -output "$OUT/Contents/MacOS/$bin"
done

PLIST="$OUT/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleName nimbraOO" "$PLIST"
/usr/libexec/PlistBuddy -c "Set :CFBundleDisplayName nimbraOO" "$PLIST"
/usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier com.nivvoo.nimbraoo" "$PLIST"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $NIMBRAOO_BUILD" "$PLIST"

./scripts/sign-macos.sh "$OUT"
lipo -archs "$OUT/Contents/MacOS/nimbra"

rm -rf /Applications/nimbraOO.app
ditto "$OUT" /Applications/nimbraOO.app
echo "Installed /Applications/nimbraOO.app ($NIMBRAOO_BUILD)"
