#!/usr/bin/env bash
# Build the release and create dist/whatsapp/ (runnable app folder) and dist/*.deb.
# Usage: scripts/package.sh [--no-deb]
set -euo pipefail
cd "$(dirname "$0")/.."
ID=io.github.MobsLInep.WhatsApp
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP=dist/whatsapp

CEF_PATH=$(engine/fetch.sh)
export CEF_PATH
cargo build --release --locked

rm -rf "$APP"
mkdir -p "$APP"
cd target/release
cp -r whatsapp icudtl.dat ./*.pak v8_context_snapshot.bin locales \
  libvk_swiftshader.so libvulkan.so.1 vk_swiftshader_icd.json CREDITS.html "../../$APP/"
cd ../..
# The upstream library carries about 1.2 GB of debug symbols.
strip --strip-unneeded -o "$APP/libcef.so" target/release/libcef.so
mv "$APP/CREDITS.html" "$APP/CHROMIUM-CREDITS.html"
cp LICENSE "$APP/"
echo "Created $APP"
[ "${1:-}" = --no-deb ] && exit 0

ROOT=$(mktemp -d)
trap 'rm -rf "$ROOT"' EXIT
chmod 755 "$ROOT"
mkdir -p "$ROOT"/{DEBIAN,opt,usr/bin,usr/share/{applications,metainfo},etc/apparmor.d}
cp -r "$APP" "$ROOT/opt/whatsapp"
ln -s /opt/whatsapp/whatsapp "$ROOT/usr/bin/whatsapp"
cp "packaging/$ID.desktop" "$ROOT/usr/share/applications/"
cp "packaging/$ID.metainfo.xml" "$ROOT/usr/share/metainfo/"
cp packaging/apparmor "$ROOT/etc/apparmor.d/whatsapp-unofficial"
for png in assets/icons/[0-9]*.png; do
  size=$(basename "$png" .png)
  install -Dm644 "$png" "$ROOT/usr/share/icons/hicolor/${size}x$size/apps/$ID.png"
done
echo /etc/apparmor.d/whatsapp-unofficial > "$ROOT/DEBIAN/conffiles"
cat > "$ROOT/DEBIAN/control" <<EOF
Package: whatsapp
Version: $VERSION
Architecture: amd64
Maintainer: MobsLInep <MobsLInep@users.noreply.github.com>
Installed-Size: $(du -sk "$ROOT/opt" | cut -f1)
Depends: libc6 (>= 2.39), libnss3, libgbm1, libasound2t64 | libasound2, libatk-bridge2.0-0t64 | libatk-bridge2.0-0, libcups2t64 | libcups2, libgtk-3-0t64 | libgtk-3-0, libxkbcommon0, libxcomposite1, libxdamage1, libxrandr2, libdbus-1-3, xdg-utils
Section: net
Priority: optional
Homepage: https://github.com/MobsLInep/whatsapp-linux-rust
Description: Unofficial desktop client for WhatsApp Web
 Shows the official WhatsApp Web in its own window and adds a tray icon,
 desktop notifications and start at login. Not affiliated with WhatsApp or Meta.
EOF
cat > "$ROOT/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
# Older AppArmor versions do not know the abi and do not need the profile.
if [ "$1" = configure ] && command -v apparmor_parser >/dev/null; then
  apparmor_parser -r -T -W /etc/apparmor.d/whatsapp-unofficial 2>/dev/null || true
fi
EOF
chmod 755 "$ROOT/DEBIAN/postinst"
chmod -R go-w "$ROOT"
DEB="dist/whatsapp_${VERSION}_amd64.deb"
dpkg-deb --root-owner-group -Zzstd -z15 --build "$ROOT" "$DEB"
(cd dist && sha256sum "$(basename "$DEB")" > SHA256SUMS)
