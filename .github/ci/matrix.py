#!/usr/bin/env python3
"""ci.yml's sharded jobs (#3072): the `rust-test-build` and `rust-test` matrices (#6040), the web unit,
e2e smoke and fuzz slice shard lists, and which tests one shard of a `rust-test` group runs.

    python3 .github/ci/matrix.py matrix          `<output>=<json>` lines for the `changes` job's
                                                 $GITHUB_OUTPUT: rust_test_build, rust_test,
                                                 web_unit_shards, e2e_smoke_shards and
                                                 fuzz_slice_shards
    python3 .github/ci/matrix.py shard <k> <K>   the test names of shard k of K, one a line, from
                                                 `cargo test … -- --list --format terse` on stdin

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


def slug(name):
    """A name as an artifact's: letters, digits and dashes."""
    return "-".join("".join(c if c.isalnum() else " " for c in name).split())


def rust_test(root, builds, groups, counts):
    """The `rust-test-build` and `rust-test` matrices (#6040). Each build compiles its groups' test
    binaries once and uploads them; each `rust-test` job downloads one build's and runs its parts.
    A group's part is one per target its `tests` matches. A group of count 1 runs in the job its `job`
    names (its own name by default) beside the other groups that name it; a group of count K above 1
    runs each of its parts in K jobs of its own, `<part> k/K`, each the tests whose names hash to it.
    The doc tests and the binaries check run in the build, with the group's first part."""
    known = {}
    for build in builds:
        if build["build"] in known:
            raise Bad(f"{GROUPS}: two builds have the name {build['build']}")
        known[build["build"]] = build
    built = {}
    jobs_ = {}
    sharded = set()
    for group in groups:
        build = group.get("build")
        if build not in known:
            raise Bad(f"{GROUPS}: {group['group']}: `build` names no [[build]]: {build!r}")
        total = count(counts.get(group["group"], 1), f'rust-test."{group["group"]}"')
        for index, (name, test) in enumerate(jobs(root, group)):
            first = index == 0
            built.setdefault(build, []).append({
                "name": name,
                "scope": group["scope"],
                "test": test,
                "doc": group.get("doc", "") if first else "",
                "binaries": binaries(root, group) if first else "",
            })
            for shard in range(1, total + 1):
                job = group.get("job", group["group"]) if total == 1 else f"{name} {shard}/{total}"
                entry = jobs_.setdefault(job, {"group": job, "build": build, "artifact": slug(build), "parts": []})
                if entry["build"] != build:
                    raise Bad(f"{GROUPS}: the job {job} runs parts of two builds, {entry['build']} and {build}")
                if (total > 1 or job in sharded) and entry["parts"]:
                    raise Bad(f"{GROUPS}: two jobs would have the name {job}")
                if total > 1:
                    sharded.add(job)
                entry["parts"].append({"name": name, "scope": group["scope"], "test": test,
                                       "shard": shard, "shards": total})
    names = [group["group"] for group in groups]
    unknown = sorted(set(counts) - set(names))
    if unknown:
        raise Bad(f"{COUNTS}: [rust-test] names no group of {GROUPS}: {', '.join(unknown)}")
    idle = sorted(set(known) - set(built))
    if idle:
        raise Bad(f"{GROUPS}: no group names the build {', '.join(idle)}")
    seen = [part["name"] for parts in built.values() for part in parts]
    twice = sorted({name for name in seen if seen.count(name) > 1})
    if twice:
        raise Bad(f"{GROUPS}: two jobs would have the name {', '.join(twice)}")
    build_entries = []
    for build in builds:
        parts = built[build["build"]]
        build_entries.append({
            "build": build["build"],
            "artifact": slug(build["build"]),
            "cache": build["cache"],
            "lines": " ".join(dict.fromkeys(f"rust_{part['scope']}" for part in parts)),
            "parts": parts,
        })
    run_entries = []
    for entry in jobs_.values():
        entry["lines"] = " ".join(dict.fromkeys(f"rust_{part['scope']}" for part in entry["parts"]))
        run_entries.append(entry)
    return build_entries, run_entries


def outputs(root=ROOT):
    """Every output of the `matrix` command, by name."""
    loaded = load(root, GROUPS)
    groups = loaded["group"]
    counts = load(root, COUNTS)
    unknown = sorted(set(counts) - {"rust-test", *COUNT_TABLES})
    if unknown:
        raise Bad(f"{COUNTS}: no job reads the table {', '.join(unknown)}")
    build, run = rust_test(root, loaded.get("build", []), groups, counts.get("rust-test", {}))
    out = {"rust_test_build": build, "rust_test": run}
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
    ci.yml runs a group's doc tests whole in its build (`rust_tests.py build`)."""
    names = set()
    for line in lines:
        line = line.rstrip("\n")
        if line.endswith(": test") and " " not in line[: -len(": test")]:
            names.add(line[: -len(": test")])
    return [name for name in sorted(names) if zlib.crc32(name.encode()) % total == k - 1]


def main(argv):
    if argv[1:2] == ["matrix"] and len(argv) == 2:
        values = outputs()
        for name, value in values.items():
            print(f"{name}={json.dumps(value, separators=(',', ':'))}")
        # What the run will hold, for its log: stdout is $GITHUB_OUTPUT's.
        for job in values["rust_test_build"]:
            print(f"rust (build tests {job['build']})", file=sys.stderr)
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
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv))
    except Bad as error:
        print(f"matrix.py: {error}", file=sys.stderr)
        sys.exit(1)
