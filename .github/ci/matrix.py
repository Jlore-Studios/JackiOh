#!/usr/bin/env python3
"""ci.yml's sharded jobs (#3072): the `rust-test` matrix, the web unit, e2e smoke and fuzz slice shard
lists, and which tests one shard of a `rust-test` group runs.

    python3 .github/ci/matrix.py matrix          `<output>=<json>` lines for the `changes` job's
                                                 $GITHUB_OUTPUT: rust_test, web_unit_shards,
                                                 e2e_smoke_shards and fuzz_slice_shards
    python3 .github/ci/matrix.py shard <k> <K>   the test names of shard k of K, one a line, from
                                                 `cargo test … -- --list --format terse` on stdin
    python3 .github/ci/matrix.py jobs <event> <lines>
                                                 `jobs=<n>`: how many jobs that do work the run will
                                                 hold past the `changes` job, from the `<name>=<value>`
                                                 lines it wrote (its scope and the matrices); the
                                                 runner gate budgets by it (#6038)

The groups are .github/ci/rust-test.toml's, which only people change; the counts are
scripts/ci-shards.toml's, which the night bot may change too, because no count can skip a test: a
name lands in exactly one shard for any K, by a hash of the name alone. Python's standard library
only (tomllib, 3.11 and later), as on GitHub's runners; bot/tests/test_ci_matrix.py tests it.
"""

import fnmatch
import json
import sys
import tomllib
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GROUPS = ".github/ci/rust-test.toml"
COUNTS = "scripts/ci-shards.toml"
# The most jobs one count may make: each costs a runner, and the repository's runners are shared by
# every job of every run.
MAX_SHARDS = 8
# scripts/ci-shards.toml's tables past `rust-test`, each with the one count it holds.
COUNT_TABLES = {"web": "unit", "e2e": "smoke", "fuzz": "slice"}


# ci.yml's jobs that `expected_jobs` counts, and those it leaves out: `changes`, the gate, the
# summaries and the merge queue's cancels take a runner for seconds, and `e2e-component` runs only on
# a person's dispatch. WorkflowTests holds the two to ci.yml's jobs, so a job added there is counted.
COUNTED = {
    "rust-lint", "rust-test", "rust-build", "rust-checks", "rust-fuzz-slice", "rust-base-build",
    "rust-classify", "wasm", "wasm-c", "web-build", "web-check", "web-unit", "web-promote",
    "bot-selftest", "e2e-smoke-shard", "db-suite", "db-deploy-deps", "db-deploy-crates",
    "db-deploy-image", "db-deploy-boot",
}
NOT_COUNTED = {
    "changes", "gate", "rust", "web", "e2e-smoke", "db", "e2e-component", "queue-cancel-rust",
    "queue-cancel-web", "queue-cancel-e2e-smoke", "queue-cancel-db", "queue-cancel-bot-selftest",
    "queue-supersede",
}
# db-suite's matrix, by scope line, and db-deploy-boot's count (ci.yml).
DB_SUITES = ("sql", "store")
DEPLOY_BOOTS = 2


class Bad(Exception):
    """A group or a count the generator refuses; its message says which file and what."""


def load(root, path):
    with open(Path(root) / path, "rb") as file:
        return tomllib.load(file)


def count(value, where):
    if type(value) is not int or not 1 <= value <= MAX_SHARDS:
        raise Bad(f"{COUNTS}: {where} = {value!r}: a count is a whole number from 1 to {MAX_SHARDS}")
    return value


def targets(root, group, pattern):
    """The test targets the group's manifest declares (`[[test]]`) that match `pattern`, in its order."""
    manifest = group.get("manifest")
    if not manifest:
        raise Bad(f"{GROUPS}: {group['group']}: the pattern {pattern} needs the group's `manifest`")
    found = [test["name"] for test in load(root, manifest).get("test", [])
             if fnmatch.fnmatchcase(test["name"], pattern)]
    if not found:
        raise Bad(f"{GROUPS}: {group['group']}: no test target of {manifest} matches {pattern}")
    return found


def jobs(root, group):
    """(name, test) for each job of the group before sharding: one per target its `tests` matches."""
    pattern = group.get("tests")
    if pattern is None:
        return [(group["group"], group["test"])]
    if not pattern.endswith("*") or "*" in pattern[:-1]:
        raise Bad(f"{GROUPS}: {group['group']}: `tests` is a name prefix and one trailing `*`, not {pattern}")
    prefix = pattern[:-1]
    return [(group["group"] + target[len(prefix):].replace("_", " "), group["test"].replace("{test}", target))
            for target in targets(root, group, pattern)]


def binaries(root, group):
    """The group's `binaries`, each pattern in it replaced by the targets it matches."""
    words = []
    for word in group.get("binaries", "").split():
        words += targets(root, group, word) if "*" in word else [word]
    return " ".join(words)


def rust_test(root, groups, counts):
    """The `rust-test` matrix: every group's jobs, each in its shards. The doc tests and the binaries
    check go to the group's first job only."""
    entries = []
    for group in groups:
        total = count(counts.get(group["group"], 1), f'rust-test."{group["group"]}"')
        for index, (name, test) in enumerate(jobs(root, group)):
            for shard in range(1, total + 1):
                first = index == 0 and shard == 1
                entries.append({
                    "group": name if total == 1 else f"{name} {shard}/{total}",
                    "scope": group["scope"],
                    "cache": group["cache"],
                    "test": test,
                    "doc": group.get("doc", "") if first else "",
                    "binaries": binaries(root, group) if first else "",
                    "shard": shard,
                    "shards": total,
                })
    names = [group["group"] for group in groups]
    unknown = sorted(set(counts) - set(names))
    if unknown:
        raise Bad(f"{COUNTS}: [rust-test] names no group of {GROUPS}: {', '.join(unknown)}")
    seen = [entry["group"] for entry in entries]
    twice = sorted({name for name in seen if seen.count(name) > 1})
    if twice:
        raise Bad(f"{GROUPS}: two jobs would have the name {', '.join(twice)}")
    return entries


def outputs(root=ROOT):
    """Every output of the `matrix` command, by name."""
    groups = load(root, GROUPS)["group"]
    counts = load(root, COUNTS)
    unknown = sorted(set(counts) - {"rust-test", *COUNT_TABLES})
    if unknown:
        raise Bad(f"{COUNTS}: no job reads the table {', '.join(unknown)}")
    out = {"rust_test": rust_test(root, groups, counts.get("rust-test", {}))}
    for table, key in COUNT_TABLES.items():
        held = counts.get(table, {})
        extra = sorted(set(held) - {key})
        if extra:
            raise Bad(f"{COUNTS}: [{table}] holds only `{key}`, not {', '.join(extra)}")
        if key not in held:
            raise Bad(f"{COUNTS}: [{table}] has no `{key}`")
        out[f"{table}_{key}_shards"] = list(range(1, count(held[key], f"{table}.{key}") + 1))
    return out


def shard(k, total, lines):
    """The names of shard k of `total` among a terse test list's `<name>: test` lines, sorted: a name
    lands in the shard its CRC-32 says, so every name lands in exactly one shard for any total. A doc
    test's name holds spaces (`src/lib.rs - f (line 3)`), which no other test's path does, and cargo
    splits what it hands rustdoc on spaces, so none can be run by name: they are left out here, and
    ci.yml runs a group's doc tests whole in its shard 1."""
    names = set()
    for line in lines:
        line = line.rstrip("\n")
        if line.endswith(": test") and " " not in line[: -len(": test")]:
            names.add(line[: -len(": test")])
    return [name for name in sorted(names) if zlib.crc32(name.encode()) % total == k - 1]


def expected_jobs(lines, event):
    """How many jobs that do work a run of `event` holds past `changes`, from the `<name>=<value>`
    lines `changes` wrote, each counted as ci.yml's `if:` reads its lines: `== 'true'` where the job
    asks for it, else anything but an exact `false`. A `rust-test` or `db-suite` job whose own line
    is `false` ends in seconds and is not counted."""
    def on(name):
        return lines.get(name) == "true"

    def not_off(name):
        return lines.get(name) != "false"

    def shards(name):
        return len(json.loads(lines.get(name) or "[]"))

    bot = 1 if not_off("bot") else 0
    if not on("full"):
        return bot
    pull = event == "pull_request"
    n = bot + (1 if on("clippy") else 0) + 2 + 1  # rust-lint; rust-build's two; rust-checks
    n += sum(1 for job in json.loads(lines.get("rust_test") or "[]") if not_off(f"rust_{job['scope']}"))
    if pull:
        n += 2  # rust-base-build, rust-classify
    elif on("rust_tools_wasm"):
        n += shards("fuzz_slice_shards")
    if on("web") or on("e2e"):
        n += 3  # wasm, wasm-c, web-build
    if on("web"):
        n += 1 + shards("web_unit_shards") + (1 if not_off("web_promote") else 0)
    if on("e2e"):
        n += shards("e2e_smoke_shards")
    if on("db"):
        n += sum(1 for scope in DB_SUITES if not_off(f"db_{scope}"))
    if on("db_deploy"):
        n += 3 + DEPLOY_BOOTS
    return n


def main(argv):
    if argv[1:2] == ["matrix"] and len(argv) == 2:
        values = outputs()
        for name, value in values.items():
            print(f"{name}={json.dumps(value, separators=(',', ':'))}")
        # What the run will hold, for its log: stdout is $GITHUB_OUTPUT's.
        for job in values["rust_test"]:
            print(f"rust (test {job['group']})", file=sys.stderr)
        print(f"web (unit k/{len(values['web_unit_shards'])}), e2e smoke (k/{len(values['e2e_smoke_shards'])}), "
              f"rust (fuzz slice k/{len(values['fuzz_slice_shards'])})", file=sys.stderr)
        return 0
    if argv[1:2] == ["shard"] and len(argv) == 4 and argv[2].isdigit() and argv[3].isdigit():
        k, total = int(argv[2]), int(argv[3])
        if not 1 <= k <= total <= MAX_SHARDS:
            raise Bad(f"shard {k} of {total}: k runs from 1 to its total, at most {MAX_SHARDS}")
        for name in shard(k, total, sys.stdin):
            print(name)
        return 0
    if argv[1:2] == ["jobs"] and len(argv) == 4:
        lines = {}
        for line in Path(argv[3]).read_text(encoding="utf-8").splitlines():
            name, sep, value = line.partition("=")
            if sep:
                lines[name] = value
        print(f"jobs={expected_jobs(lines, argv[2])}")
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv))
    except Bad as error:
        print(f"matrix.py: {error}", file=sys.stderr)
        sys.exit(1)
