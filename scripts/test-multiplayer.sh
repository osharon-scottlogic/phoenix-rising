#!/usr/bin/env bash
# End-to-end multiplayer test (RENDEZVOUS.md): starts a rendezvous with dev
# sign-in, a headless arena, and a probe player that finds the arena, joins it
# over WebRTC and flies; then joins again through the game's Join screen.
# Needs node, godot and the WebRTC extension (scripts/fetch-webrtc.sh). Exits non-zero on failure.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
GODOT="${GODOT:-godot}"
PORT="${PORT:-18787}"
URL="ws://127.0.0.1:$PORT"
LOGS="$(mktemp -d)"
PIDS=()
cleanup() {
  for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null || true; done
  wait 2>/dev/null || true
}
trap cleanup EXIT

[ -d "$ROOT/rendezvous/node_modules" ] || (cd "$ROOT/rendezvous" && npm ci --silent)
(cd "$ROOT/rendezvous" && PORT=$PORT RENDEZVOUS_DEV_AUTH=1 exec node src/main.ts) >"$LOGS/rendezvous.log" 2>&1 &
PIDS+=($!)
for _ in $(seq 50); do grep -q listening "$LOGS/rendezvous.log" && break; sleep 0.1; done

"$GODOT" --headless --path "$ROOT/godot" res://arena/arena.tscn -- \
  --rendezvous "$URL" --name "Test arena" --scenario first-flight --token dev:arena \
  >"$LOGS/arena.log" 2>&1 &
PIDS+=($!)

status=0
"$GODOT" --headless --path "$ROOT/godot" -s res://tests/e2e/join_probe.gd -- --rendezvous "$URL" \
  2>&1 | tee "$LOGS/probe.log" || true
grep -q "probe: PASS" "$LOGS/probe.log" || status=1

# The same join, through the game's own menus and into a remote flight.
PHOENIX_DEV_TOKEN=dev:menu-player "$GODOT" --headless --path "$ROOT/godot" \
  -s res://tests/e2e/join_screen_probe.gd -- --rendezvous "$URL" 2>&1 | tee "$LOGS/menu-probe.log" || true
grep -q "probe: PASS" "$LOGS/menu-probe.log" || status=1

if [ $status -ne 0 ]; then
  echo "--- rendezvous log"; cat "$LOGS/rendezvous.log"
  echo "--- arena log"; cat "$LOGS/arena.log"
fi
exit $status
