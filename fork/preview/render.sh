#!/bin/bash
# Render the preview ring to a PNG with no window: one frame drawn offscreen, just the ring's
# own pixels, with alpha. Needs fork/preview/openlogi-overlay-preview, an openlogi-overlay built
# with --features ring-preview. No screen-recording access needed; nothing shows on screen.
#
#   render.sh keypad <out.png> [light|dark] [hover slot|Center|-] [held]
#   render.sh rose   <out.png> [light|dark] [dx,dy|-] [held|click] [hover slot]
#
# keypad: the hover slot (TopRight, Bottom, ...) draws bracketed, and pressed when held.
# rose:   dx,dy puts the pointer that far from the press point, in points, which draws the line
#         and arms a slot; "-" leaves it on the press point. "click" draws the rose left open
#         for a click, with the hover slot lit; a name ending in "+" (TopRight+) is that
#         slot's far slot.
# Environment:
#   SAMPLE=default|c11  which sample ring to draw (default: browser actions)
#   FAR=1               give the rose a sample far row
#   VIA=dx,dy           a point the rose's pointer passed first (a hold that left the hub)
#   SIZE=w,h PRESS=x,y  the rose's canvas and its press point within it (560,380 and 150,150)
# Slot images load from the config directory's ring-icons folder; set XDG_CONFIG_HOME to
# render with a known set. Hard kill timer: the process never outlives 8 s.
set -u
D="$(cd "$(dirname "$0")" && pwd)"
BIN="$D/openlogi-overlay-preview"
[ -x "$BIN" ] || { echo "no preview binary at $BIN"; exit 1; }
[ $# -ge 2 ] || { sed -n '2,8p' "$0"; exit 1; }
SHAPE="$1"; OUT="$2"; APPEARANCE="${3:-}"
case "$OUT" in /*) ;; *) OUT="$PWD/$OUT" ;; esac
ROSE=0; POINTER=""; HOVER=""; HELD=0; CLICK=0
case "$SHAPE" in
  keypad)
    HOVER="${4:-}"; [ "$HOVER" = - ] && HOVER=""
    [ "${5:-}" = held ] && HELD=1 ;;
  rose)
    ROSE=1
    POINTER="${4:-}"; [ "$POINTER" = - ] && POINTER=""
    [ "${5:-}" = held ] && HELD=1
    [ "${5:-}" = click ] && CLICK=1
    HOVER="${6:-}" ;;
  *) echo "first argument is keypad or rose"; exit 1 ;;
esac
OPENLOGI_RING_PREVIEW="${SAMPLE:-default}" OPENLOGI_RING_PREVIEW_ROSE="$ROSE" \
  OPENLOGI_RING_PREVIEW_POINTER="$POINTER" OPENLOGI_RING_PREVIEW_VIA="${VIA:-}" \
  OPENLOGI_RING_PREVIEW_HELD="$HELD" OPENLOGI_RING_PREVIEW_CLICK="$CLICK" \
  OPENLOGI_RING_PREVIEW_HOVER="$HOVER" OPENLOGI_RING_PREVIEW_APPEARANCE="$APPEARANCE" \
  OPENLOGI_RING_PREVIEW_FAR="${FAR:-}" OPENLOGI_RING_PREVIEW_SIZE="${SIZE:-560,380}" \
  OPENLOGI_RING_PREVIEW_PRESS="${PRESS:-150,150}" OPENLOGI_RING_PREVIEW_PNG="$OUT" \
  "$BIN" >"$OUT.log" 2>&1 &
PID=$!
( sleep 8; kill -9 "$PID" 2>/dev/null ) >/dev/null 2>&1 &   # hard self-termination
WATCHDOG=$!
wait "$PID" 2>/dev/null
kill "$WATCHDOG" 2>/dev/null
grep -E "wrote|could not|gone" "$OUT.log" | tail -1
grep -q "^wrote" "$OUT.log" && /bin/rm -f "$OUT.log"
