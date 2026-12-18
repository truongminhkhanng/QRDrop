#!/usr/bin/env bash
set -euo pipefail
binary=$1
dist=$2
version=$3
assets="$(dirname "${BASH_SOURCE[0]}")/../crates/qrdrop-desktop/assets"
deb_version=${version/-/\~}
mkdir -p "$dist"
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/share/applications"
mkdir -p "$root/usr/share/doc/qrdrop"
mkdir -p "$root/usr/share/icons/hicolor/256x256/apps"
install -m 0755 "$binary" "$root/usr/bin/qrdrop"
install -m 0644 "$assets/NotoSans-OFL.txt" "$root/usr/share/doc/qrdrop/NotoSans-OFL.txt"
install -m 0644 "$assets/icon-256.png" "$root/usr/share/icons/hicolor/256x256/apps/qrdrop.png"
cat > "$root/DEBIAN/control" <<CONTROL
Package: qrdrop
Conflicts: qrdrop-v2
Replaces: qrdrop-v2
Version: $deb_version
Architecture: amd64
Maintainer: QRDrop
Depends: libc6 (>= 2.39), libgcc-s1, libgl1, libegl1, libglib2.0-bin, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libwayland-client0
Recommends: xdg-desktop-portal, zenity
Description: Send files over your local network
 QRDrop shares files between computers and phones over the local network.
CONTROL
cat > "$root/usr/share/applications/qrdrop.desktop" <<'DESKTOP'
[Desktop Entry]
Name=QRDrop
Comment=Send and receive files over the local network
Exec=qrdrop
Icon=qrdrop
Terminal=false
Type=Application
Categories=Network;FileTransfer;
DESKTOP
dpkg-deb --root-owner-group --build "$root" "$dist/QRDrop-Ubuntu-amd64.deb"
test "$(dpkg-deb -f "$dist/QRDrop-Ubuntu-amd64.deb" Package)" = qrdrop
mkdir "$dist/smoke"
dpkg-deb -x "$dist/QRDrop-Ubuntu-amd64.deb" "$dist/smoke"
test -s "$dist/smoke/usr/share/doc/qrdrop/NotoSans-OFL.txt"
"$dist/smoke/usr/bin/qrdrop" --version | grep -Fx "QRDrop $version"
rm -rf "$dist/smoke"
