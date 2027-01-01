#!/usr/bin/env python3
"""super.yml's shard counts and time limits (#6079, R6079000), from scripts/super-limits.toml.

    python3 .github/ci/super_limits.py   `<output>=<json>` lines for the `limits` job's
                                         $GITHUB_OUTPUT: fuzz_shards, gate_shards, e2e_shards and
                                         component_shards (each `[1, …, K]`), minutes (job id to
                                         `timeout-minutes`) and daily_tests_minutes (leg key to it)

The numbers are the file's, which the night bot may change too; the names and the bounds are this
script's, which only people change. It refuses a table or a name it does not know, a name the file
leaves out, and a number outside its bounds, so `limits` fails before any job reads a limit that is
not there. Python's standard library only (tomllib, 3.11 and later), as on GitHub's runners;
bot/tests/test_super_limits.py tests it and holds super.yml to it.
"""

import json
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LIMITS = "scripts/super-limits.toml"
# The most jobs one count may make: each is a job on the repository's shared runners for as long as
# it runs, and the largest today is e2e's 8.
MAX_SHARDS = 12
# GitHub's own limit for a job on a hosted runner, in minutes: a larger `timeout-minutes` is cut to it.
MAX_MINUTES = 360
# Each sharded job of super.yml, by its id, and the output that carries its shard list.
SHARDS = {"fuzz": "fuzz_shards", "gate-shard": "gate_shards", "e2e": "e2e_shards", "component": "component_shards"}
# Every job of super.yml whose time limit the file holds, by its id.
MINUTES = ("rust-build", "wasm", "fuzz", "gate-shard", "gate", "coverage", "e2e", "component", "web-extra",
           "notebooks", "db")
# `daily tests`'s legs, by their `key` in super.yml's matrix.
DAILY_TESTS = ("ai", "crates", "cards", "tools", "pool-probe-cards", "pool-probe-ai", "pool-probe-server",
               "pool-probe-tools", "pool-probe-shared")
# The file's tables: its name, the names it holds, what a value is called and the most it may be.
TABLES = (
    ("shards", tuple(SHARDS), "a count", MAX_SHARDS),
    ("minutes", MINUTES, "a time limit in minutes", MAX_MINUTES),
    ("daily-tests-minutes", DAILY_TESTS, "a time limit in minutes", MAX_MINUTES),
)
# super.yml's jobs that state their own `timeout-minutes`: `limits` cannot read its own output, the
# schedule's `daily` runs where `limits` skips, `report` must run when `limits` failed, and
# `run-line` follows `report`. Each is one short script that runs no test.
OWN_MINUTES = ("limits", "daily", "report", "run-line")


class Bad(Exception):
    """A table, a name or a number the script refuses; its message says which and what."""


def table(loaded, name, names, what, most):
    held = loaded.get(name)
    if not isinstance(held, dict):
        raise Bad(f"{LIMITS}: no table [{name}]")
    unknown = sorted(set(held) - set(names))
    if unknown:
        raise Bad(f"{LIMITS}: [{name}] names nothing super.yml reads: {', '.join(unknown)}")
    missing = [key for key in names if key not in held]
    if missing:
        raise Bad(f"{LIMITS}: [{name}] has no {', '.join(missing)}")
    for key in names:
        value = held[key]
        if type(value) is not int or not 1 <= value <= most:
            raise Bad(f"{LIMITS}: [{name}] {key} = {value!r}: {what} is a whole number from 1 to {most}; "
                      f"past {most}, ask a person (.github/ci/super_limits.py)")
    return {key: held[key] for key in names}


def outputs(root=ROOT):
    """Every output of the command, by name."""
    with open(Path(root) / LIMITS, "rb") as file:
        loaded = tomllib.load(file)
    unknown = sorted(set(loaded) - {name for name, *_ in TABLES})
    if unknown:
        raise Bad(f"{LIMITS}: no job reads the table {', '.join(unknown)}")
    shards, minutes, daily_tests = (table(loaded, *entry) for entry in TABLES)
    out = {output: list(range(1, shards[job] + 1)) for job, output in SHARDS.items()}
    out["minutes"] = minutes
    out["daily_tests_minutes"] = daily_tests
    return out


def main(argv):
    if len(argv) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    for name, value in outputs().items():
        print(f"{name}={json.dumps(value, separators=(',', ':'))}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv))
    except Bad as error:
        print(f"super_limits.py: {error}", file=sys.stderr)
        sys.exit(1)
