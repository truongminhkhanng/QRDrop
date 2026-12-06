#!/usr/bin/env bash
set -euo pipefail
binary=$1
dist=$2
version=$3
packaging_dir="$(dirname "${BASH_SOURCE[0]}")"
font_license="$packaging_dir/../crates/qrdrop-desktop/assets/NotoSans-OFL.txt"
icon="$packaging_dir/../crates/qrdrop-desktop/assets/icon.icns"
bundle_version=${version%%[-+]*}
mkdir -p "$dist"
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
app="$root/QRDrop V2.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 0755 "$binary" "$app/Contents/MacOS/QRDrop"
install -m 0644 "$font_license" "$app/Contents/Resources/NotoSans-OFL.txt"
install -m 0644 "$icon" "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>QRDrop V2</string>
  <key>CFBundleDisplayName</key><string>QRDrop V2</string>
  <key>CFBundleIdentifier</key><string>com.qrdrop.app.v2</string>
  <key>CFBundleExecutable</key><string>QRDrop</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$bundle_version</string>
  <key>CFBundleVersion</key><string>$bundle_version</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSLocalNetworkUsageDescription</key><string>QRDrop uses the local network to send and receive files.</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
ln -s /Applications "$root/Applications"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
hdiutil create -volname "QRDrop V2" -srcfolder "$root" -format UDZO "$dist/QRDrop-V2-macOS-arm64.dmg"
mkdir "$dist/mount"
hdiutil attach -readonly -nobrowse -mountpoint "$dist/mount" "$dist/QRDrop-V2-macOS-arm64.dmg"
trap 'hdiutil detach "$dist/mount" || true; rm -rf "$root"' EXIT
"$dist/mount/QRDrop V2.app/Contents/MacOS/QRDrop" --version | grep -Fx "QRDrop $version"
hdiutil detach "$dist/mount"
rmdir "$dist/mount"
trap 'rm -rf "$root"' EXIT
