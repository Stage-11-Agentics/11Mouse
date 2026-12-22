#!/bin/bash
# Run the window_churn example and count the GPUI views and Metal layers its
# closed windows left behind. Usage: window-churn.sh <binary> [rounds]
# A healthy build prints GPUIView=1 CAMetalLayer=1 at any round count: the one survivor is the
# last window, still tearing down. A leaking build prints one of each per round.
set -euo pipefail
BIN="$1"
ROUNDS="${2:-20}"
OUT="$(mktemp)"
"$BIN" "$ROUNDS" >"$OUT" 2>/dev/null &
CHILD=$!
for _ in $(seq 1 100); do
  grep -q '^READY' "$OUT" && break
  sleep 0.2
done
sleep 1.5
HEAP="$(/usr/bin/heap "$CHILD" 2>/dev/null || true)"
kill "$CHILD" 2>/dev/null || true
count() { awk -v c="$1" '$4 == c { n += $1 } END { print n + 0 }' <<<"$HEAP"; }
echo "rounds=$ROUNDS GPUIView=$(count GPUIView) CAMetalLayer=$(count CAMetalLayer)"
/bin/rm -f "$OUT"
