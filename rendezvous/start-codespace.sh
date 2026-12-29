#!/usr/bin/env bash
# Starts rendezvous in a Codespace, makes its port public and prints the URL to
# share. Runs in the foreground so its log lines keep the Codespace awake while
# people use it (RENDEZVOUS.md section 3). Ctrl+C stops it.
set -euo pipefail
cd "$(dirname "$0")"
PORT="${PORT:-8787}"
export PORT

[ -d node_modules ] || npm ci --omit=dev

node src/main.ts &
SERVER=$!
trap 'kill $SERVER 2>/dev/null' EXIT

if [ -n "${CODESPACE_NAME:-}" ]; then
  sleep 1
  if gh codespace ports visibility "$PORT:public" -c "$CODESPACE_NAME" >/dev/null 2>&1; then
    URL="wss://${CODESPACE_NAME}-${PORT}.${GITHUB_CODESPACES_PORT_FORWARDING_DOMAIN:-app.github.dev}"
    echo
    echo "  Rendezvous is up. Share this address with players and arena hosts:"
    echo
    echo "      $URL"
    echo
  else
    echo "Could not make port $PORT public. In the PORTS tab, right-click port $PORT"
    echo "and choose Port Visibility > Public, then share its address with wss:// in front."
  fi
else
  echo "Not in a Codespace: rendezvous is at ws://localhost:$PORT"
fi

wait $SERVER
