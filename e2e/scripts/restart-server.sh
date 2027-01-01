#!/bin/sh
# `sh scripts/restart-server.sh` (from e2e/, #6015): stops the E2E server this script started last and starts
# the release build afresh, then waits for it to answer. It is flake-hunt.mjs's `--before-each` for a
# networked spec: what a server counts in its memory (the lobby codes an account tried this hour) outlives a
# reseed, and CI boots a server per job. Build it first: `cargo build --release -p jackioh-server`.
#
#   node scripts/flake-hunt.mjs 54 --before-each 'sh scripts/restart-server.sh'
#
# Two hunts on one machine each name theirs and take a port of their own (#8031), the specs pointed at it:
#
#   HUNT_NAME=a PORT=8801 E2E_API_URL=http://localhost:8801 E2E_WS_URL=ws://localhost:8801/ws/match \
#     node scripts/flake-hunt.mjs 54 --before-each 'sh scripts/restart-server.sh'
#
# The server's log and pid are kept in artifacts/flake-hunt/ (artifacts/flake-hunt/servers/<HUNT_NAME>/ for a
# named hunt). The pid file also holds the process's start time, and a pid is stopped only while the same
# process still runs it (#8031): a pid the system gave to another process since, or one it cannot tell
# about (no /proc), is left alone, named on stderr. A server it did not start is left alone too, and the
# script fails rather than hunt against that one.
set -eu

cd "$(dirname "$0")/.."

PORT=${PORT:-8787}
# Seconds it waits for the server to answer /healthz: a release server listens in under one.
BOOT_SECONDS=30
# Tenths of a second it waits for its old server to exit once told to stop.
STOP_TENTHS=100
BIN=../target/release/jackioh-server
HUNT_NAME=${HUNT_NAME:-}
KEPT=artifacts/flake-hunt
if [ -n "$HUNT_NAME" ]; then
  case "$HUNT_NAME" in
    *[!A-Za-z0-9._-]* | . | ..)
      echo "restart-server: HUNT_NAME may hold only letters, digits, '.', '_' and '-'" >&2
      exit 1
      ;;
  esac
  KEPT=artifacts/flake-hunt/servers/$HUNT_NAME
fi

if [ ! -x "$BIN" ]; then
  echo "restart-server: $BIN is not built (cargo build --release -p jackioh-server)" >&2
  exit 1
fi
mkdir -p "$KEPT"

# The start time of process $1 in clock ticks since boot (/proc/<pid>/stat's 22nd field, counted past the
# command's closing parenthesis, which may hold spaces), or nothing when it cannot be read.
started() {
  [ -r "/proc/$1/stat" ] || return 0
  sed 's/^.*) //' "/proc/$1/stat" 2>/dev/null | cut -d ' ' -f 20
}

if [ -f "$KEPT/server.pid" ]; then
  OLD=
  OLD_START=
  read -r OLD OLD_START <"$KEPT/server.pid" || true
  case "$OLD" in
    '' | *[!0-9]*) echo "restart-server: $KEPT/server.pid names no pid; left alone" >&2 ;;
    *)
      if [ ! -d /proc/self ]; then
        echo "restart-server: pid $OLD in $KEPT/server.pid cannot be told to be this script's server (no /proc); left alone" >&2
      elif [ -d "/proc/$OLD" ]; then
        if [ -n "$OLD_START" ] && [ "$(started "$OLD")" = "$OLD_START" ]; then
          kill "$OLD" 2>/dev/null || true
          WAITED=0
          while kill -0 "$OLD" 2>/dev/null; do
            WAITED=$((WAITED + 1))
            if [ "$WAITED" -ge "$STOP_TENTHS" ]; then
              echo "restart-server: its server, pid $OLD, did not stop" >&2
              exit 1
            fi
            sleep 0.1
          done
        else
          echo "restart-server: pid $OLD in $KEPT/server.pid is not this script's server (or cannot be told); left alone" >&2
        fi
      fi
      ;;
  esac
fi

# Guest play as .github/actions/e2e-shard has it, with Cloudflare's published test keys (README.md, Guest play).
GUEST_PLAY=on TURNSTILE_SITE_KEY=1x00000000000000000000AA TURNSTILE_SECRET_KEY=1x0000000000000000000000000000000AA \
  PUBLIC_ORIGINS=http://localhost:5173,http://example.com \
  PORT=$PORT E2E=1 nohup "$BIN" >"$KEPT/server.log" 2>&1 &
NEW=$!
echo "$NEW $(started "$NEW")" >"$KEPT/server.pid"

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
if ! kill -0 "$NEW" 2>/dev/null; then
  echo "restart-server: the server did not stay up (is another one on :$PORT?); see e2e/$KEPT/server.log" >&2
  exit 1
fi
