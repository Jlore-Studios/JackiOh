#!/usr/bin/env python3
"""A pull request's run of the daily tests its change can break (#6013, #6014): ci.yml's
`rust (daily tests, <part>)` jobs.

    python3 .github/ci/daily_tests.py <base> <head> [<part>]    the cargo commands, then each one run

With <part>, `ai`, `tools` or `others`, only that part's files run (PARTS, #6182): ci.yml runs the
AI's (crates/ai/) and the tools' (crates/tools/), whose compile and sweeps each take minutes, in a
job each, and every other file's in `others`. Without it, every file's.

A Rust test marked `#[ignore = "daily: …"]` runs once a day in super.yml and on no pull request, so
a change to the module it sits in, or to the test itself, merged without it and the next daily run
found the break hours later, mixed with the day's other commits. This runs, on the pull request,
the daily tests of every Rust source under crates/ that the diff `<base>...<head>` changes and that
holds one: `cargo test -p <package> <targets> -- --ignored <filters>`, with the features
super.yml's `daily tests` job builds with.

Which tests a file's are: a file that is a target's root (`tests/perf.rs`) is that target, whole;
any other is a module named for its file (`src/gate.rs` is `gate::`, `tests/ai/lethal.rs` is
`lethal::`, `tests/actor/mod.rs` is `actor::`) or by the `#[path = "…"] mod <name>;` that declares
it (crates/shared/tests/host_fuzz.rs is `host_soak::`), in its package's library and binaries when
it sits under `src/`, else in its integration tests. A filter matches anywhere in a test's path, so
`lethal::` finds `ai::lethal::…` whichever test binary declares the module, and `fuzz::` runs
`duos_fuzz::`'s daily tests too: more than the file's, never fewer. The filtered tests are listed
before they run, and a file whose tests the filters do not find fails the job: a module declared
some other way must get its case here, never a green run of nothing.

Of those, a part's job runs only what fits BUDGET_SECONDS by the times in daily-times.toml (#6114),
shortest first; the rest, and those the owner keeps off per-PR CI (#4093), it names and leaves to the
daily run. Not the pool probe's (crates/tools/tests/pool_probe.rs): its cards leg has a job of its own
(`rust (pool probe, cards k/K)`, scripts/pool-probe.sh). Python's standard library only, as on GitHub's
runners; bot/tests/test_ci_daily.py tests it.
"""

import json
import os
import re
import shlex
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
#: What marks a daily test (crates/tools/tests/acceptance.rs holds every `#[ignore]` to it).
MARK = '#[ignore = "daily:'
#: The mark as an attribute, at the start of a line: a comment or a string that quotes it (as
#: acceptance.rs's header does) holds no daily test.
MARK_LINE = re.compile(r"^[ \t]*" + re.escape(MARK), re.M)
#: The features super.yml's `daily tests` job builds with.
FEATURES = "jackioh-engine/testkit,jackioh-engine/ts"
#: The files scripts/ci-scope.sh's `daily_tests` leaves out, and why.
LEFT_OUT = {
    "crates/tools/tests/pool_probe.rs": "it rebuilds whole suites; its cards leg runs sharded on its own line (#6114)",
}
#: Each daily test's measured seconds (#6114), and the seconds of them one part's job may run: a test past
#: what is left stays daily, as does one the owner keeps off per-PR CI (#4093). One with no time yet runs.
TIMES = ROOT / ".github" / "ci" / "daily-times.toml"
BUDGET_SECONDS = 180
OWNER_HELD = "#4093"
#: ci.yml's parts of the daily tests job (#6182), each the files under its folder, and OTHERS the rest's.
#: Each runs on scripts/ci-scope.sh's `daily_tests_<part>` line, which reads the same folders, and
#: .github/ci/matrix.py's DAILY_TESTS_PARTS makes a job of each part whose line is on.
PARTS = {"ai": "crates/ai/", "tools": "crates/tools/"}
OTHERS = "others"


def part(path):
    """The part of ci.yml's daily tests job that runs `path`'s daily tests."""
    return next((name for name, folder in PARTS.items() if path.startswith(folder)), OTHERS)


def daily_files(changed, root=ROOT):
    """The changed Rust sources under crates/ that hold a daily test in the tree at `root`."""
    found = []
    for path in changed:
        if not (path.startswith("crates/") and path.endswith(".rs")) or path in LEFT_OUT:
            continue
        file = Path(root) / path
        if file.is_file() and MARK_LINE.search(file.read_text(encoding="utf-8", errors="replace")):
            found.append(path)
    return found


#: `#[path = "<file>"] mod <name>;`, the file relative to the declaring file's directory.
PATH_MOD = re.compile(r'#\[path\s*=\s*"([^"]+)"\]\s*(?:pub(?:\([a-z]+\))?\s+)?mod\s+(\w+)\s*;')


def module(path, directory, root=ROOT):
    """The name of the module `path` is in its package (`directory`): the one a `#[path]`
    declaration gives it, else its file's name, or its folder's for a `mod.rs`."""
    for source in sorted((Path(root) / directory).rglob("*.rs")):
        if "target" in source.relative_to(root).parts:
            continue
        for file, name in PATH_MOD.findall(source.read_text(encoding="utf-8", errors="replace")):
            if os.path.normpath(source.parent / file) == os.path.normpath(Path(root) / path):
                return name
    stem = Path(path).stem
    return Path(path).parent.name if stem == "mod" else stem


def owner(path, metadata, root=ROOT):
    """The package of `cargo metadata` whose directory holds `path`, the deepest one."""
    best = None
    for package in metadata["packages"]:
        directory = os.path.relpath(Path(package["manifest_path"]).parent, root)
        if path.startswith(directory + "/") and (best is None or len(directory) > len(best[0])):
            best = (directory, package)
    if best is None:
        raise SystemExit(f"daily_tests.py: {path} is in no package of the workspace")
    return best


def commands(files, metadata, root=ROOT):
    """The `cargo test` runs for `files`, each (arguments before ` -- `, filters, the files it is
    for): one per target a file is the root of, and one per package and side (`src/` or `tests/`)
    for the modules, their filters together."""
    runs = {}
    for path in files:
        directory, package = owner(path, metadata, root)
        targets = package["targets"]
        root_of = [t for t in targets if os.path.relpath(t["src_path"], root) == path]
        kinds = [kind for t in root_of for kind in t["kind"]]
        if root_of and "test" in kinds:
            key, args, filters = (package["name"], path), ["--test", root_of[0]["name"]], []
        else:
            inside = path[len(directory) + 1:]
            side = inside.split("/", 1)[0]
            if side == "src":
                args = (["--lib"] if any("lib" in t["kind"] for t in targets) else []) + \
                       (["--bins"] if any("bin" in t["kind"] for t in targets) else [])
            elif side == "tests":
                args = ["--tests"]
            else:
                raise SystemExit(f"daily_tests.py: {path} is neither under its package's src/ nor its tests/")
            # A library's or a binary's own root (src/lib.rs, src/main.rs) declares no module: every
            # daily test of the target runs.
            filters = [] if root_of else [f"{module(path, directory, root)}::"]
            key = (package["name"], side)
        run = runs.setdefault(key, {"package": package["name"], "args": args, "filters": [], "files": [],
                                    "whole": False})
        run["files"].append((path, filters[0] if filters else None))
        run["whole"] = run["whole"] or not filters
        run["filters"] += [f for f in filters if f not in run["filters"]]
    out = []
    for run in runs.values():
        cargo = ["test", "-p", run["package"], *run["args"], "--features", FEATURES]
        out.append((cargo, [] if run["whole"] else run["filters"], run["files"]))
    return out


def owner_held(paths, root=ROOT):
    """The names of the functions in `paths` whose daily mark, up to their `fn`, cites OWNER_HELD."""
    held = set()
    for path in paths:
        text = (Path(root) / path).read_text(encoding="utf-8", errors="replace")
        for mark in MARK_LINE.finditer(text):
            fn = re.compile(r"\bfn\s+(\w+)").search(text, mark.start())
            if fn and OWNER_HELD in text[mark.start():fn.start()]:
                held.add(fn.group(1))
    return held


def choose(names, held, seconds, budget):
    """`names` split into the tests to run, the shortest measured first while `budget` lasts, and those
    left to the daily run, each (name, why); and the budget left."""
    run, left = [], []
    for name in sorted(names, key=lambda name: (seconds.get(name, 0), name)):
        took = seconds.get(name)
        if name.rsplit("::", 1)[-1] in held:
            left.append((name, f"kept off per-PR CI by the owner ({OWNER_HELD})"))
        elif took is not None and took > budget:
            left.append((name, f"{took} s on a runner, past the {budget} s left of {BUDGET_SECONDS}"))
        else:
            run.append(name)
            budget -= took or 0
    return run, left, budget


def listed(output):
    """The tests a `--list --format terse` run names."""
    return [line[: -len(": test")] for line in output.splitlines() if line.endswith(": test")]


def unmatched(files, names):
    """The files of one run, each (path, its filter or None), none of whose tests `names` holds: a
    file whose filter matched no name, or, for a file that is a whole target, no name at all."""
    return [path for path, wanted in files
            if not any(wanted is None or wanted in name for name in names)]


# A known ceiling: each run compiles its package's tests itself, as super.yml's daily job does, on a Rust
# cache of its own; the ceiling is its part's job's 60 minutes for the build and the sweeps together.
# The upgrade path is to run the test binaries ci.yml's `rust (build tests …)` jobs already pack
# (rust_tests.py) with `--ignored`, once this needs to be faster than a cold build.
def main(argv):
    wanted = argv[3] if len(argv) == 4 else None
    if len(argv) not in (3, 4) or wanted not in (None, *PARTS, OTHERS):
        print(__doc__, file=sys.stderr)
        return 2
    diff = subprocess.run(["git", "diff", "--no-renames", "--name-only", f"{argv[1]}...{argv[2]}"], cwd=ROOT,
                          check=True, capture_output=True, text=True).stdout.split("\n")
    files = [path for path in daily_files([path for path in diff if path]) if wanted in (None, part(path))]
    if not files:
        where = f" in the part `{wanted}`" if wanted else ""
        print(f"no Rust source the pull request changes{where} holds a daily test: nothing to run")
        return 0
    metadata = json.loads(subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=ROOT,
                                         check=True, capture_output=True, text=True).stdout)
    seconds = tomllib.loads(TIMES.read_text(encoding="utf-8"))["seconds"]
    budget = BUDGET_SECONDS
    ok = True
    for cargo, filters, held in commands(files, metadata):
        paths = [path for path, _ in held]
        tail = ["--", "--ignored", *filters]
        print(f"::group::{' '.join(paths)}", flush=True)
        print(f"$ cargo {shlex.join(cargo + tail)}", flush=True)
        # The names first: this compiles the tests, and a filter that finds none must not pass.
        names = subprocess.run(["cargo", *cargo, *tail, "--list", "--format", "terse"], cwd=ROOT,
                               stdout=subprocess.PIPE, text=True)
        missing = unmatched(held, listed(names.stdout)) if names.returncode == 0 else []
        if names.returncode != 0:
            print(f"::error::the daily tests of {' '.join(paths)} do not compile")
            ok = False
        elif missing:
            print(f"::error::no daily test of {' '.join(missing)} was found under {' '.join(filters) or 'its target'}: "
                  "give the file its case in .github/ci/daily_tests.py")
            ok = False
        else:
            run, left, budget = choose(listed(names.stdout), owner_held(paths), seconds, budget)
            for name, why in left:
                print(f"left to the daily run: {name}: {why}")
            if run and subprocess.run(["cargo", *cargo, "--", "--ignored", "--exact", *run], cwd=ROOT).returncode != 0:
                print(f"::error::a daily test of {' '.join(paths)} failed")
                ok = False
        print("::endgroup::", flush=True)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
