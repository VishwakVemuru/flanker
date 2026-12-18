#!/bin/bash
# Builds Flanker.app and Flanker.dmg on a Mac (GitHub's Mac machines run this for every change).
set -euo pipefail
cd "$(dirname "$0")"
OUT=build; APP=$OUT/Flanker.app
rm -rf "$OUT"; mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
# one program for both Apple Silicon and Intel Macs
for a in arm64 x86_64; do
  swiftc -O -target "$a-apple-macos13" main.swift -o "$OUT/flanker-$a" -framework AppKit -framework WebKit -framework CoreLocation
done
lipo -create "$OUT/flanker-arm64" "$OUT/flanker-x86_64" -output "$APP/Contents/MacOS/Flanker"
# the same interface as the Windows version, plus the ad-block rules made from the same lists
cp -R ../flanker/ui "$APP/Contents/Resources/ui"
cp -R Resources/rules Resources/youtube.js "$APP/Contents/Resources/"
mkdir "$OUT/Flanker.iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s icon.png --out "$OUT/Flanker.iconset/icon_${s}x${s}.png" >/dev/null
  sips -z $((s*2)) $((s*2)) icon.png --out "$OUT/Flanker.iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$OUT/Flanker.iconset" -o "$APP/Contents/Resources/Flanker.icns"
cp Info.plist "$APP/Contents/Info.plist"
# a free "ad-hoc" signature: every Mac app needs one to run at all
codesign --force --deep -s - "$APP"
mkdir "$OUT/dmg"; cp -R "$APP" "$OUT/dmg/"; ln -s /Applications "$OUT/dmg/Applications"
hdiutil create -volname Flanker -srcfolder "$OUT/dmg" -ov -format UDZO "$OUT/Flanker.dmg"
ls -la "$OUT/Flanker.dmg"
