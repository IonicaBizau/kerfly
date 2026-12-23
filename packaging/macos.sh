#!/bin/bash
# Builds dist/Kerfly.app from the release binary (or from the binary given as $1).
set -euo pipefail
cd "$(dirname "$0")/.."
bin=${1:-target/release/kerfly}
app=dist/Kerfly.app
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/kerfly"
set=$(mktemp -d)/kerfly.iconset; mkdir -p "$set"
for n in 16 32 128 256; do
  sips -z $n $n assets/kerfly.png --out "$set/icon_${n}x${n}.png" >/dev/null
  sips -z $((n*2)) $((n*2)) assets/kerfly.png --out "$set/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$app/Contents/Resources/kerfly.icns"
cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Kerfly</string>
<key>CFBundleIdentifier</key><string>app.kerfly.Kerfly</string>
<key>CFBundleExecutable</key><string>kerfly</string>
<key>CFBundleIconFile</key><string>kerfly</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
codesign --force --deep -s - "$app"
echo "$app"
