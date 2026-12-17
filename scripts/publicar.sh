#!/bin/sh
# Compila nimbraOO universal, lo firma con el certificado de este Mac, lo instala en
# /Applications y publica el feed de actualizaciones en el repo público nivvoo-apps,
# como el resto de la suite (fileOO, langOO, rdOO, passOO).
#
# Uso: scripts/publicar.sh ["notas de la versión"]
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
APP=nimbraOO
NOTAS="${1:-}"

./scripts/mod-install-macos.sh

DIST="target/bundle-universal"
PLIST="$DIST/$APP.app/Contents/Info.plist"
VERSION=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$PLIST")
BUILD=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$PLIST")
ZIP="$DIST/$APP-latest.zip"
JSON="$DIST/$APP-latest.json"
rm -f "$ZIP"
ditto -c -k --sequesterRsrc --keepParent "$DIST/$APP.app" "$ZIP"
SHA=$(shasum -a 256 "$ZIP" | awk '{print $1}')
SIZE=$(stat -f%z "$ZIP")

python3 - "$JSON" "$APP" "$VERSION" "$BUILD" "$SHA" "$SIZE" "$NOTAS" <<'PY'
import json, sys
out, app, version, build, sha, size, notes = sys.argv[1:]
with open(out, "w") as f:
    json.dump({"name": app, "version": version, "build": build,
               "url": f"{app}-latest.zip", "file": f"{app}-latest.zip",
               "sha256": sha, "size": int(size), "notes": notes},
              f, indent=2, ensure_ascii=False)
    f.write("\n")
PY

REPO="$(mktemp -d)/nivvoo-apps"
git clone -q --depth 1 https://github.com/imr7997rmi/nivvoo-apps.git "$REPO"
cp "$ZIP" "$JSON" "$REPO/"
cd "$REPO"
git add "$APP-latest.zip" "$APP-latest.json"
if git diff --cached --quiet; then
  echo "Sin cambios que publicar"
else
  git commit -q -m "$APP $VERSION ($BUILD)"
  git push -q origin HEAD:main
  echo "Publicado $APP $VERSION ($BUILD)"
  echo "  https://raw.githubusercontent.com/imr7997rmi/nivvoo-apps/main/$APP-latest.zip"
fi
rm -rf "$(dirname "$REPO")"
