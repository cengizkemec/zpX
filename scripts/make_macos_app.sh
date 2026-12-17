#!/usr/bin/env bash
# Builds a minimal macOS .app bundle around a compiled zpX binary.
# Usage: scripts/make_macos_app.sh <binary> <output.app> <version>
set -euo pipefail

if [ "$#" -lt 3 ]; then
    echo "usage: $0 <binary> <output.app> <version>" >&2
    exit 2
fi

BIN="$1"
APP="$2"
VERSION="$3"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/zpX"
chmod +x "$APP/Contents/MacOS/zpX"
cp "$ROOT/assets/app.icns" "$APP/Contents/Resources/app.icns"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>zpX</string>
    <key>CFBundleDisplayName</key>
    <string>zpX</string>
    <key>CFBundleIdentifier</key>
    <string>com.cengizkemec.zpx</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleExecutable</key>
    <string>zpX</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleIconFile</key>
    <string>app.icns</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.utilities</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

# Strip extended attributes that would break signing, then apply an ad-hoc
# signature so Apple Silicon accepts the bundle (not notarized).
xattr -cr "$APP" 2>/dev/null || true
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || codesign --force --sign - "$APP"
echo "created $APP (v$VERSION)"
