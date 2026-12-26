#!/bin/sh
# Runs a command in a cgroup of its own, held under the machine's memory (bot/README.md, "When a run
# outgrows its runner").
#
#   sh bot/own-cgroup.sh <command> [args…]
#
# A hosted runner's agent and everything its job starts seem to share one systemd service. When the kernel kills
# any process of a service for lack of memory, systemd stops the whole service (OOMPolicy=stop, its
# default): the agent gets SIGTERM, GitHub reports the runner lost, and no result, log or artifact is
# kept. In here the kernel kills the biggest process of the job alone (a rustc, a test binary): that one
# command fails with SIGKILL and the run goes on, and the agent keeps the memory it needs.
#
# Without sudo or cgroup v2 it says so and runs the command as it is.
set -u

# What is left to the agent and the system.
RESERVE_MIB=2048
# `cargo clippy --workspace --all-targets` alone takes about 14 GiB, so where the image brings no swap (its AWS
# machines) the cap would kill what fits today.
SWAP_MIB=4096

total=$(awk '/^MemTotal:/ { print int($2 / 1024) }' /proc/meminfo)
swap=$(awk '/^SwapTotal:/ { print $2 }' /proc/meminfo)

if [ "$swap" = 0 ]; then
  # shellcheck disable=SC2016 # The inner shell reads its own arguments.
  sudo -n sh -euc 'fallocate -l "$1M" "$2"; chmod 600 "$2"; mkswap "$2" >/dev/null; swapon "$2"' \
    sh "$SWAP_MIB" /night-bot.swap || echo "::warning::own-cgroup: no swap was added"
fi

# The limit is written before this shell moves in, and `exec` keeps its id, so the command starts inside.
# shellcheck disable=SC2016 # As above.
if sudo -n sh -euc 'mkdir -p "$1"; echo "$2M" >"$1/memory.max"; echo "$3" >"$1/cgroup.procs"' \
  sh /sys/fs/cgroup/night-bot "$((total - RESERVE_MIB))" "$$"; then
  echo "own-cgroup: at most $((total - RESERVE_MIB)) of $total MiB, beside the runner's agent"
else
  echo "::warning::own-cgroup: no cgroup of its own, so running out of memory stops the runner"
fi
exec "$@"
