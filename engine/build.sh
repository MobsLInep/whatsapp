#!/usr/bin/env bash
# Builds the web engine (CEF, linux64 "minimal" distribution) from the official
# sources with H.264 and AAC, which WhatsApp uses for GIFs, videos and status
# updates and which the prebuilt CEF archives leave out.
#
# A build takes most of a day and a GitHub job may run six hours, so
# .github/workflows/engine.yml runs these stages in a chain of jobs that hand the
# half-built tree to each other:
#   prepare | fetch | restore | build | distrib | save
#
# The method and parts of this script come from https://github.com/KodeinKoders/BoCEFwPC
# and the projects it builds on; see engine/LICENSE.
set -euo pipefail

VERSION=$(tr -d '[:space:]' < "$(dirname "$0")/VERSION")
CHROMIUM=${VERSION##*+chromium-}
BRANCH=$(cut -d. -f3 <<< "$CHROMIUM")
COMMIT=${VERSION#*+g}; COMMIT=${COMMIT%%+*}

WORK=${CEF_WORK:-$HOME/cef}
SRC=$WORK/chromium/src
CONFIG=Release_GN_x64
OUT=$SRC/out/$CONFIG
NINJA=$SRC/third_party/ninja/ninja
TARGETS=(cefsimple chrome_sandbox) # what CEF's own Linux builds compile
STATE=$RUNNER_TEMP/state
DIST=$RUNNER_TEMP/dist
export PATH=$WORK/depot_tools:$PATH DEBIAN_FRONTEND=noninteractive CEF_INSTALL_SYSROOT=amd64

DEFINES="is_official_build=true use_sysroot=true is_cfi=false symbol_level=0 treat_warnings_as_errors=false"
DEFINES="$DEFINES proprietary_codecs=true ffmpeg_branding=Chrome"
# Compiled only when the codecs are really on.
CODECS=(libavcodec/h264dec.c libavcodec/aac/aacdec_float.c)

fail() { echo "::error::$*"; exit 1; }

# Free disk space, and work on the disk that has the most of it.
prepare() {
  sudo rm -rf /usr/share/dotnet /usr/local/lib/android /usr/local/share/boost /usr/local/share/chromium \
    /usr/local/share/powershell /usr/share/swift /opt/ghc /usr/local/.ghcup /opt/microsoft /opt/google /opt/az \
    /usr/local/julia* /usr/local/lib/node_modules
  sudo docker image prune --all --force > /dev/null || true
  local dir=$HOME/cef
  if mountpoint -q /mnt && (($(df -k --output=avail /mnt | tail -1) > $(df -k --output=avail / | tail -1))); then
    dir=/mnt/cef
  fi
  sudo mkdir -p "$dir" && sudo chown "$(id -u):$(id -g)" "$dir"
  echo "CEF_WORK=$dir" >> "$GITHUB_ENV"
  df -h / /mnt || true
}

build_deps() {
  sudo "$SRC/build/install-build-deps.sh" --no-prompt --no-chromeos-fonts --no-arm --no-nacl
}

# Check out CEF and Chromium with CEF's own tool, apply CEF's patches, configure.
fetch() {
  curl -fsSL -o "$WORK/automate-git.py" \
    "https://raw.githubusercontent.com/chromiumembedded/cef/$BRANCH/tools/automate/automate-git.py"
  python3 "$WORK/automate-git.py" --download-dir="$WORK" --depot-tools-dir="$WORK/depot_tools" \
    --branch="$BRANCH" --checkout="$COMMIT" --no-chromium-history --with-pgo-profiles --x64-build \
    --no-debug-build --no-build --no-distrib
  rm -rf "$WORK/cef" # src/cef is the copy that is built
  local actual
  actual=$(python3 "$SRC/cef/tools/cef_version.py" current)
  [ "$actual" = "$VERSION" ] || fail "checked out CEF $actual, not $VERSION"
  build_deps
  (cd "$SRC/cef" && GN_DEFINES="$DEFINES" GN_OUT_CONFIGS=$CONFIG python3 tools/gclient_hook.py)
  cat "$OUT/args.gn"
  # A mistake here would otherwise show up a day later.
  local c
  for c in "${CODECS[@]}"; do
    grep -rqsF --include='*.ninja' "third_party/ffmpeg/$c" "$OUT/obj/third_party/ffmpeg" || fail "$c is not in the build"
  done
}

# Run ninja until 300 minutes into the job; the next job carries on from there.
build() {
  export DEPOT_TOOLS_UPDATE=0
  local budget=$((JOB_START + 300 * 60 - $(date +%s))) rc=0
  if ((budget < 600)); then echo "status=running" >> "$GITHUB_OUTPUT"; return; fi
  NINJA_STATUS="[%p %f/%t %e] " timeout --signal=TERM --kill-after=600 "$budget" \
    "$NINJA" -C "$OUT" -j "$(nproc)" "${TARGETS[@]}" || rc=$?
  df -h "$WORK"
  case $rc in
    0) echo "status=finished" >> "$GITHUB_OUTPUT" ;;
    124) echo "status=running" >> "$GITHUB_OUTPUT" ;;
    *) fail "ninja failed with exit code $rc" ;;
  esac
}

distrib() {
  export DEPOT_TOOLS_UPDATE=0
  local c name=cef_binary_${VERSION}_linux64_minimal
  for c in "${CODECS[@]}"; do
    [ -n "$(find "$OUT/obj/third_party/ffmpeg" -name "$(basename "$c" .c).o" -print -quit)" ] || fail "$c was not compiled"
  done
  mkdir -p "$WORK/distrib" "$DIST"
  (cd "$SRC/cef/tools" && CEF_ARCHIVE_FORMAT=tar.bz2 python3 make_distrib.py --output-dir="$WORK/distrib" \
    --ninja-build --x64-build --minimal --no-symbols --no-docs)
  mv "$WORK/distrib/$name.tar.bz2" "$DIST/"
  cp "$OUT/args.gn" "$DIST/$name.args.gn"
  (cd "$DIST" && sha256sum "$name.tar.bz2" | tee "$name.tar.bz2.sha256")
}

# Pack the tree, deleting files as they are packed: there is no room for both.
save() {
  mkdir -p "$STATE"
  tar -C "$(dirname "$WORK")" --remove-files -cf - "$(basename "$WORK")" | zstd -q -T0 -10 --long=27 |
    split -b 1024m - "$STATE/tree.tar.zst.part-"
  (cd "$STATE" && sha256sum tree.* > SHA256SUMS)
  du -sh "$STATE"
}

restore() {
  (cd "$STATE" && sha256sum --quiet -c SHA256SUMS)
  local part
  for part in "$STATE"/tree.*; do cat "$part"; rm "$part"; done | zstd -d -q --long=27 | tar -C "$(dirname "$WORK")" -xf -
  build_deps
}

case ${1:-} in
  prepare | fetch | restore | build | distrib | save) "$1" ;;
  *) echo "usage: $0 prepare|fetch|restore|build|distrib|save" >&2; exit 2 ;;
esac
