#!/bin/bash
# gui-shot.sh <dark|light> <open spec> <name> [extra seconds]
# Launch the preview GUI binary against a config COPY (see preview-config.sh), wait for its
# windows, capture each one window-only, then close it and prove it is gone.
#   open spec: home | settings:<page> | device:<index>:<tab>   (OPENLOGI_PREVIEW_OPEN)
# Requires: $D/openlogi-desktop-preview (a release build of openlogi-desktop), $D/windows (swiftc windows.swift),
# and $D/cfg/{dark,light}/openlogi/config.toml from preview-config.sh.
set -uo pipefail
D="$(cd "$(dirname "$0")" && pwd)"
MODE="$1"; SPEC="$2"; NAME="$3"; EXTRA="${4:-0}"
OUT="$D/shots"; mkdir -p "$OUT"
BIN="$D/openlogi-desktop-preview"
[ -x "$BIN" ] || { echo "no preview binary at $BIN"; exit 1; }
[ -f "$D/cfg/$MODE/openlogi/config.toml" ] || { echo "no config copy for $MODE"; exit 1; }

XDG_CONFIG_HOME="$D/cfg/$MODE" OPENLOGI_PREVIEW_OPEN="$SPEC" OPENLOGI_LOG="${OPENLOGI_LOG:-info}" \
  "$BIN" > "$OUT/$NAME.log" 2>&1 &
PID=$!
( sleep $((25 + EXTRA)); kill -9 "$PID" 2>/dev/null ) >/dev/null 2>&1 &   # hard self-termination; stdout detached so a pipe reader never waits on it
WATCHDOG=$!
sleep $((4 + EXTRA))
"$D/windows" pid "$PID" > "$OUT/$NAME.windows.json"
N=0
while IFS= read -r line; do
  ID=$(echo "$line" | python3 -I -c 'import json,sys; w=json.load(sys.stdin); print(w["id"])')
  BUILTIN=$(echo "$line" | python3 -I -c 'import json,sys; w=json.load(sys.stdin); print("yes" if w["display_builtin"] else "no")')
  TITLE=$(echo "$line" | python3 -I -c 'import json,sys; w=json.load(sys.stdin); print(w["name"])')
  [ "$BUILTIN" = yes ] || { echo "window $ID ($TITLE) is NOT on the built-in display: $line"; continue; }
  N=$((N+1))
  screencapture -x -o -l "$ID" "$OUT/$NAME.$N.png" && echo "captured $NAME.$N.png  <- $TITLE ($line)"
done < "$OUT/$NAME.windows.json"
[ "$N" -gt 0 ] || echo "NO WINDOWS captured for $NAME; see $OUT/$NAME.log"
kill "$PID" 2>/dev/null; sleep 0.5; kill -9 "$PID" 2>/dev/null; sleep 0.3
kill "$WATCHDOG" 2>/dev/null
if kill -0 "$PID" 2>/dev/null; then echo "STILL RUNNING $PID"; exit 1; fi
LEFT=$("$D/windows" pid "$PID" | wc -l | tr -d ' ')
echo "closed $NAME (pid $PID gone, $LEFT windows left)"
