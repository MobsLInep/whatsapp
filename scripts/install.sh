#!/usr/bin/env bash
# Install for the current user, without root. Run scripts/package.sh --no-deb first.
# Usage: scripts/install.sh [--uninstall]
set -euo pipefail
cd "$(dirname "$0")/.."
ID=io.github.MobsLInep.WhatsApp
DATA=${XDG_DATA_HOME:-$HOME/.local/share}
CONFIG=${XDG_CONFIG_HOME:-$HOME/.config}
APP=$HOME/.local/opt/whatsapp
BIN=$HOME/.local/bin/whatsapp
MENU=$DATA/applications/$ID.desktop

refresh() {
  update-desktop-database -q "$DATA/applications" 2>/dev/null || true
  gtk-update-icon-cache -qtf "$DATA/icons/hicolor" 2>/dev/null || true
}

if [ "${1:-}" = --uninstall ]; then
  rm -rf "$APP"
  rm -f "$BIN" "$MENU" "$CONFIG/autostart/$ID.desktop" "$DATA"/icons/hicolor/*/apps/"$ID.png"
  refresh
  echo "Removed. Your session is still in $DATA/whatsapp; delete that folder to log out for good."
  exit 0
fi

[ -x dist/whatsapp/whatsapp ] || { echo "Run scripts/package.sh --no-deb first." >&2; exit 1; }
if [ -e "$BIN" ] && [ "$(readlink "$BIN")" != "$APP/whatsapp" ]; then
  echo "$BIN already exists and belongs to something else; not touching it." >&2
  exit 1
fi
mkdir -p "$(dirname "$APP")" "$(dirname "$BIN")" "$DATA/applications"
# Swap folders so a running copy keeps its files until it exits.
rm -rf "$APP.new"
cp -r dist/whatsapp "$APP.new"
rm -rf "$APP"
mv "$APP.new" "$APP"
ln -sfn "$APP/whatsapp" "$BIN"
sed "s|^Exec=.*|Exec=\"$APP/whatsapp\"|" "packaging/$ID.desktop" > "$MENU"
for png in assets/icons/[0-9]*.png; do
  size=$(basename "$png" .png)
  install -Dm644 "$png" "$DATA/icons/hicolor/${size}x$size/apps/$ID.png"
done
refresh
echo "Installed. Open WhatsApp from the application menu, or run: whatsapp"
