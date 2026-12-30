#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked
out="${CARGO_TARGET_DIR:-target}/release"
app="$out/Phaseglass.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# Replace the executable atomically so an older running instance keeps its image.
# Keep the Cargo binary intact for local profiling. Only discard local symbols
# from the distribution copy, before signing the completed bundle.
xcrun strip -x -o "$app/Contents/MacOS/Phaseglass.new" "$out/phaseglass"
mv -f "$app/Contents/MacOS/Phaseglass.new" "$app/Contents/MacOS/Phaseglass"
# Cargo's display ID depends on the checkout directory name.
version=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c '
import json, sys
packages = json.load(sys.stdin)["packages"]
print(next(p["version"] for p in packages if p["name"] == "phaseglass"))
')
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>local.phaseglass.optics</string>
<key>CFBundleName</key><string>Phaseglass</string>
<key>CFBundleExecutable</key><string>Phaseglass</string>
<key>CFBundleIconFile</key><string>Phaseglass.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>1</string>
<key>LSMinimumSystemVersion</key><string>26.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>CFBundleURLTypes</key><array><dict>
<key>CFBundleURLName</key><string>local.phaseglass.experiment</string>
<key>CFBundleURLSchemes</key><array><string>phaseglass</string></array>
<key>CFBundleTypeRole</key><string>Viewer</string>
</dict></array>
<key>CFBundleDocumentTypes</key><array><dict>
<key>CFBundleTypeName</key><string>Optical bench</string>
<key>CFBundleTypeExtensions</key><array><string>ron</string></array>
<key>CFBundleTypeRole</key><string>Editor</string>
<key>LSHandlerRank</key><string>Alternate</string>
</dict></array>
</dict></plist>
PLIST
# Keep Home instant and offline without shipping the full website catalog.
for image in bench-newton-s-prism simulation-gr-kerr study-dendrite study-nebula; do
  cp "site/media/previews/$image.webp" "$app/Contents/Resources/"
done
# AppKit displays this resource in the standard About panel.
printf '{\\rtf1\\ansi\\qc\\fs26 %s}' "$(paste -sd ' ' assets/description.txt)" > "$app/Contents/Resources/Credits.rtf"
mkdir -p "$out/Phaseglass.iconset"
xcrun swift scripts/icon.swift "$out/Phaseglass.iconset"
iconutil -c icns "$out/Phaseglass.iconset" -o "$app/Contents/Resources/Phaseglass.icns"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
printf 'Built %s\n' "$app"

# Keep the download and its inventory together for static hosting.
ditto -c -k --norsrc --zlibCompressionLevel 9 --keepParent "$app" site/Phaseglass.zip
python3 scripts/package-size.py site/Phaseglass.zip "$version"
cargo run --release --locked --example homepage -- "$@"
