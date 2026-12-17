#!/usr/bin/env bash
# nimbraOO: builds a universal (Apple Silicon + Intel) app and installs it as
# /Applications/nimbraOO.app, beside the official Nimbra.app (left untouched).
# It shares Nimbra's data folder (~/Library/Application Support/Nimbra): don't run both at once.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
unset CARGO_TARGET_DIR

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

./scripts/sign-macos.sh "$OUT"
lipo -archs "$OUT/Contents/MacOS/nimbra"

rm -rf /Applications/nimbraOO.app
ditto "$OUT" /Applications/nimbraOO.app
echo "Installed /Applications/nimbraOO.app"
