#!/bin/sh
# One command for the busy-board frame probe (issue #3605): builds `jackioh` and the e2e client,
# serves the client with `vite preview` on :4173 and runs spec 50 against it, printing each
# phase's numbers. `--json` prints the same report as one JSON object per phase (`probeJson`, as
# spec 25's `shots`). The spec, not this script, judges the run: a phase over its p95 or
# long-task budget fails it, naming the constant, and so does the `input` phase's game when
# `jackioh`'s fold of its log hashes another state than the browser's.
#
#   pnpm --dir e2e probe:frames
#   pnpm --dir e2e probe:frames -- --json
#   PORT=4191 pnpm --dir e2e probe:frames   # beside another preview, each on its own port
set -eu

JSON=0
for arg in "$@"; do
  case "$arg" in
    # pnpm passes its own `--` separator through (`probe:frames -- --json`).
    --) ;;
    --json) JSON=1 ;;
    *)
      echo "usage: sh scripts/frame-probe.sh [--json]" >&2
      exit 2
      ;;
  esac
done

# Whatever directory the probe runs from, the paths below stay relative to e2e/.
cd "$(dirname "$0")/.."

PORT=${PORT:-4173}
KEPT=artifacts/frame-probe
PID_FILE=$KEPT/preview.pid

# The start time of process $1 in clock ticks since boot (/proc/<pid>/stat's 22nd field, counted past the
# command's closing parenthesis, which may hold spaces), or nothing when it cannot be read.
started() {
  [ -r "/proc/$1/stat" ] || return 0
  sed 's/^.*) //' "/proc/$1/stat" 2>/dev/null | cut -d ' ' -f 20
}

# Whether process $1 descends from process $2, walking /proc's parent links. Any answer
# but yes — no /proc, a vanished link, a chain that never meets $2 — counts as no.
descends_from() {
  [ -d /proc/self ] || return 1
  child=$1
  ancestor=$2
  while [ -n "$child" ] && [ "$child" != 0 ]; do
    if [ "$child" = "$ancestor" ]; then return 0; fi
    [ -r "/proc/$child/stat" ] || return 1
    child=$(sed 's/^.*) //' "/proc/$child/stat" 2>/dev/null | cut -d ' ' -f 2)
    case "$child" in '' | *[!0-9]*) return 1 ;; esac
  done
  return 1
}

# The direct children of process $1, one pid a line: the preview's server without lsof.
children_of() {
  [ -d /proc/self ] || return 0
  for stat in /proc/[0-9]*/stat; do
    [ -r "$stat" ] || continue
    pid=${stat#/proc/}
    pid=${pid%/stat}
    case "$pid" in *[!0-9]*) continue ;; esac
    if [ "$(sed 's/^.*) //' "$stat" 2>/dev/null | cut -d ' ' -f 2)" = "$1" ]; then
      echo "$pid"
    fi
  done
}

# Refuse to build when the port already listens: the minutes-long client build is the cost
# this saves, and building first and killing after is how the probe used to take down a
# stranger's preview (#8147). A listener means exit 2 naming the holder, never a kill.
if command -v lsof >/dev/null 2>&1; then
  holders="$(lsof -tiTCP:"$PORT" -sTCP:LISTEN 2>/dev/null || true)"
  if [ -n "$holders" ]; then
    echo "frame-probe: :$PORT already listens (holder pid $holders); stop that preview or rerun with PORT=<free>" >&2
    exit 2
  fi
elif curl -sf "http://localhost:$PORT/" >/dev/null 2>&1; then
  echo "frame-probe: :$PORT already answers, and lsof is missing so the holder cannot be named; stop that preview or rerun with PORT=<free>" >&2
  exit 2
fi

mkdir -p "$KEPT"
LOG="$PWD/$KEPT/preview-$PORT-$$.log"

# Spec 50 folds its game with the root's target/release/jackioh (e2e/support/tasks/replay.ts), so
# build it there, whatever CARGO_TARGET_DIR says; cargo rebuilds a stale one.
(cd .. && cargo build --release -p jackioh-tools --target-dir target)
pnpm --dir ../apps/web build:e2e

pnpm --dir ../apps/web exec vite preview --port "$PORT" --strictPort >"$LOG" 2>&1 &
PREVIEW_PID=$!
PREVIEW_START=$(started "$PREVIEW_PID")
echo "$PREVIEW_PID $PREVIEW_START" >"$PID_FILE"

# Stop only this run's own preview: the recorded pid while its /proc start time still
# matches, and the port's listeners while they descend from it. Anything else on the port
# is a stranger's and is left alone, named on stderr (#8147). The pid and start time come
# from this run's own launch, not the pid file: two probes on different ports share that
# file, and reading it here could stop the other probe.
stop_preview() {
  if [ -z "${PREVIEW_PID:-}" ]; then return 0; fi
  if [ ! -d /proc/self ]; then
    echo "frame-probe: pid $PREVIEW_PID cannot be told to be this run's preview (no /proc); left alone" >&2
    return 0
  fi
  if [ ! -d "/proc/$PREVIEW_PID" ] || [ -z "${PREVIEW_START:-}" ] || [ "$(started "$PREVIEW_PID")" != "$PREVIEW_START" ]; then
    echo "frame-probe: pid $PREVIEW_PID is not this run's preview (or cannot be told); left alone" >&2
    return 0
  fi
  # The pid above is pnpm's wrapper: stop the server under it first, while the parent
  # links still tell it is ours — without lsof these are the only server pids told apart.
  children_of "$PREVIEW_PID" | while IFS= read -r child; do
    kill "$child" 2>/dev/null || true
  done
  if command -v lsof >/dev/null 2>&1; then
    lsof -tiTCP:"$PORT" -sTCP:LISTEN 2>/dev/null | while IFS= read -r listener; do
      case "$listener" in '' | *[!0-9]*) continue ;; esac
      if descends_from "$listener" "$PREVIEW_PID"; then
        kill "$listener" 2>/dev/null || true
      else
        echo "frame-probe: listener pid $listener on :$PORT is not this run's preview; left alone" >&2
      fi
    done
  fi
  kill "$PREVIEW_PID" 2>/dev/null || true
}
trap stop_preview EXIT INT TERM

i=0
while [ "$i" -lt 60 ]; do
  if curl -sf "http://localhost:$PORT/" >/dev/null; then break; fi
  i=$((i + 1))
  sleep 1
done
if ! curl -sf "http://localhost:$PORT/" >/dev/null; then
  echo "frame-probe: no answer on :$PORT after 60 s; see $LOG" >&2
  exit 1
fi

if [ "$JSON" -eq 1 ]; then
  # shellcheck disable=SC2086
  E2E_BASE_URL="http://localhost:$PORT" pnpm exec cypress run --browser chrome --spec cypress/e2e/50-busy-board-frames.cy.ts --expose probeJson=1
else
  E2E_BASE_URL="http://localhost:$PORT" pnpm exec cypress run --browser chrome --spec cypress/e2e/50-busy-board-frames.cy.ts
fi
