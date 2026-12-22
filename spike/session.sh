#!/usr/bin/env bash
# Spike session runner. Starts: notification observer, PSS/CPU sampler, and one engine.
# Logs: spike/logs/<tag>-engine.log, -notif.log, -mem.csv  (all redacted; see spike/README.md)
# Profiles: ~/.cache/whatsapp-spike/profiles/<profile> (outside the repo; deleted at the end of the spike)
# Usage: spike/session.sh <tag> <cef|cef-alloy|qt|webkit> [extra engine args...]
set -euo pipefail
cd "$(dirname "$0")"
TAG=$1; ENGINE=$2; shift 2
PROFILES=${SPIKE_PROFILE_ROOT:-$HOME/.cache/whatsapp-spike/profiles}
mkdir -p logs "$PROFILES"
export SPIKE_DOWNLOAD_DIR=$HOME/.cache/whatsapp-spike/downloads
case $ENGINE in
  cef)       CMD=(env LD_LIBRARY_PATH=$HOME/.local/share/cef cef/target/release/spike-cef --profile-dir=$PROFILES/cef "$@"); MATCH='spike-cef' ;;
  cef-alloy) CMD=(env LD_LIBRARY_PATH=$HOME/.local/share/cef cef/target/release/spike-cef --profile-dir=$PROFILES/cef --use-alloy-style "$@"); MATCH='spike-cef' ;;
  qt)        CMD=(qt/.venv/bin/python -I qt/spike_qt.py --profile-dir=$PROFILES/qt "$@"); MATCH='spike_qt.py|QtWebEngineProcess' ;;
  webkit)    CMD=(webkit/target/release/spike-webkit --profile-dir=$PROFILES/webkit "$@"); MATCH='spike-webkit|WebKitWebProcess|WebKitNetworkProcess|WebKitGPUProcess' ;;
  *) echo "unknown engine"; exit 2 ;;
esac
echo "# session $TAG engine=$ENGINE start_epoch=$(date +%s.%N)" | tee logs/$TAG-engine.log
python3 -I notif-observer.py > logs/$TAG-notif.log 2>&1 & OBS=$!
python3 -I ../bench/psmem.py --match "$MATCH" --interval 5 --samples 100000 > logs/$TAG-mem.csv 2>&1 & MEM=$!
trap 'kill $OBS $MEM 2>/dev/null || true' EXIT
"${CMD[@]}" 2>&1 | grep --line-buffered -v -E "^\s*$" | grep --line-buffered -E "^\[|ERROR|FATAL|Check failed" >> logs/$TAG-engine.log
echo "# session end_epoch=$(date +%s.%N)" >> logs/$TAG-engine.log
