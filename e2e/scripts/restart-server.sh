#!/bin/sh
# `sh scripts/restart-server.sh` (from e2e/, #6015): stops the E2E server this script started last and starts
# the release build afresh, then waits for it to answer. It is flake-hunt.mjs's `--before-each` for a
# networked spec: what a server counts in its memory (the lobby codes an account tried this hour) outlives a
# reseed, and CI boots a server per job. Build it first: `cargo build --release -p jackioh-server`.
#
#   node scripts/flake-hunt.mjs 54 --before-each 'sh scripts/restart-server.sh'
#
# The server's log and pid are kept in artifacts/flake-hunt/. A server it did not start is left alone, and
# the script fails rather than hunt against that one.
set -eu

cd "$(dirname "$0")/.."

PORT=8787
# Seconds it waits for the server to answer /healthz: a release server listens in under one.
BOOT_SECONDS=30
BIN=../target/release/jackioh-server
KEPT=artifacts/flake-hunt

if [ ! -x "$BIN" ]; then
  echo "restart-server: $BIN is not built (cargo build --release -p jackioh-server)" >&2
  exit 1
fi
mkdir -p "$KEPT"

if [ -f "$KEPT/server.pid" ]; then
  OLD=$(cat "$KEPT/server.pid")
  kill "$OLD" 2>/dev/null || true
  while kill -0 "$OLD" 2>/dev/null; do sleep 0.1; done
fi

E2E=1 nohup "$BIN" >"$KEPT/server.log" 2>&1 &
echo $! >"$KEPT/server.pid"

WAITED=0
until curl -sf -o /dev/null "http://localhost:$PORT/healthz"; do
  WAITED=$((WAITED + 1))
  if [ "$WAITED" -ge "$BOOT_SECONDS" ]; then
    echo "restart-server: no answer on :$PORT after $BOOT_SECONDS s; see e2e/$KEPT/server.log" >&2
    exit 1
  fi
  sleep 1
done
# Another server already on the port answers /healthz too, while this one failed to bind and is gone.
if ! kill -0 "$(cat "$KEPT/server.pid")" 2>/dev/null; then
  echo "restart-server: the server did not stay up (is another one on :$PORT?); see e2e/$KEPT/server.log" >&2
  exit 1
fi
