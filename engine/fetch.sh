#!/usr/bin/env bash
# Download the engine that engine/build.sh made, check it against engine/SHA256,
# and print the folder to use as CEF_PATH.
set -euo pipefail
cd "$(dirname "$0")"
VERSION=$(tr -d '[:space:]' < VERSION)
SHA=$(tr -d '[:space:]' < SHA256)
NUMBER=${VERSION%%+*}
NAME=cef_binary_${VERSION}_linux64_minimal
CACHE=${WHATSAPP_ENGINE_DIR:-$HOME/.cache/whatsapp-engine}
ROOT=$CACHE/${SHA:0:12}
DIR=$ROOT/$NUMBER/cef_linux_x86_64 # the layout cef-rs expects

if [ ! -f "$DIR/archive.json" ]; then
  mkdir -p "$CACHE"
  tar=$CACHE/$NAME.tar.bz2
  if ! echo "$SHA  $tar" | sha256sum --status -c 2> /dev/null; then
    echo "Downloading the web engine (164 MB)" >&2
    curl -fL --retry 5 --retry-all-errors -C - -o "$tar.part" \
      "https://github.com/MobsLInep/whatsapp-linux-rust/releases/download/engine-$NUMBER/${NAME//+/%2B}.tar.bz2" >&2
    echo "$SHA  $tar.part" | sha256sum --status -c || { rm "$tar.part"; echo "The engine download is damaged; try again." >&2; exit 1; }
    mv "$tar.part" "$tar"
  fi
  rm -rf "$ROOT"
  mkdir -p "$ROOT/unpack" "$DIR"
  tar -xjf "$tar" --strip-components=1 -C "$ROOT/unpack"
  (cd "$ROOT/unpack" && mv Release/* Resources/* include cmake libcef_dll CMakeLists.txt CREDITS.html "$DIR/")
  rm -rf "$ROOT/unpack"
  echo "{\"type\":\"minimal\",\"name\":\"$NAME.tar.bz2\",\"sha1\":\"$(sha1sum "$tar" | cut -d' ' -f1)\"}" > "$DIR/archive.json"
fi
echo "$ROOT"
