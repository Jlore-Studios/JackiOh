#!/usr/bin/env python3
"""ci.yml's Rust tests, compiled once per build and run where the shards are (#6040).

    python3 .github/ci/rust_tests.py build <archive>   in `rust (build tests <build>)`: the binaries
                                                       check, `cargo test --no-run` for each part,
                                                       the doc tests, the parts the build runs
                                                       itself (`run`), and <archive> (a .tar.zst of
                                                       the other parts' binaries and the manifest)
    python3 .github/ci/rust_tests.py run               in `rust (test <job>)`, once the archive is
                                                       unpacked at the workspace's root: each part's
                                                       binaries, or its shard of their tests
    python3 .github/ci/rust_tests.py path <target>     once unpacked too: where the integration test
                                                       binary <target> is, for a script that runs it
                                                       itself (crates/server/tests/db/run.sh, #9802)

`build` and `run` read the matrix entry's `parts` from $PARTS (.github/ci/matrix.py's `rust_test_build` or
`rust_test`) and the `changes` job's outputs from $SCOPES, and do only the parts whose
scripts/ci-scope.sh line (`rust_<scope>`) is not exactly `false`. `build` prints `built=true` to
$GITHUB_OUTPUT when it wrote the archive, else `built=false`: nothing was in scope, or every part in
scope ran in the build (rust-test.toml's `run = true`, #8349), so no job has binaries to download.

Whichever ran tests then checks that they left apps/web/src/wire/ as it is committed (V20): the
export tests write the web's generated types and constants there.

`run` runs a binary as `cargo test` does: in its package's directory, with the variables cargo sets
for a test (CARGO, CARGO_MANIFEST_DIR, CARGO_PKG_NAME and the rest below), and the filters after the
part's ` -- `. A test binary carries paths from compile time (`env!("CARGO_MANIFEST_DIR")`,
`env!("CARGO_BIN_EXE_jackioh")`, `env!("CARGO")`), so the archive is a tar of paths relative to the
workspace's root, unpacked at the root it was built at: the manifest records that root and `run`
refuses any other. A tar keeps the file modes an artifact upload drops. The bins the tests start
(`target/debug/jackioh`, for `CARGO_BIN_EXE_jackioh`) are in it beside them, and `build` fails when a
package's integration tests are packed without its bins. Every binary runs even when one fails, as
`cargo test --no-fail-fast` would.

A build compiles each crate once: `build` fails when a part compiles a crate an earlier part of the
build already compiled with other features (`compiled_again`), which cargo does when two parts
select packages differently (#6040).

What still compiles, and where (#6040): the doc tests, in `build`, which has the toolchain, the
registry and a warm target/; and the two tests of crates/scans/tests/acceptance.rs that run cargo
themselves, in the `rust (test …)` job that runs them, which keeps the pinned toolchain for it and
no Rust cache: `cargo clippy --offline` on a scratch crate with no dependency, into a target
directory of its own, and `cargo metadata --no-deps --offline`, which compiles nothing. Neither reads
the registry. (crates/tools/tests/pool_probe.rs runs `cargo test` only in tests marked
`#[ignore = "daily: …"]`, which no `rust (test …)` job runs.)

Python's standard library only, as on GitHub's runners; bot/tests/test_ci_matrix.py tests it.
"""

import importlib.util
import json
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
#: Where the archive's manifest sits, under the workspace's target directory.
MANIFEST = Path("target") / "ci-tests" / "manifest.json"
#: What the engine's and the server's export tests write (V20, SURFACE §5.1).
WIRE = "apps/web/src/wire"
#: `cargo test` flags that pick targets: a part with none of them runs its packages' doc tests too.
TARGET_FLAGS = {"--lib", "--bin", "--bins", "--test", "--tests", "--example", "--examples", "--bench",
                "--benches", "--all-targets", "--doc"}

_spec = importlib.util.spec_from_file_location("ci_matrix", Path(__file__).resolve().parent / "matrix.py")
matrix = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(matrix)


def split(test):
    """A part's `test` as its cargo arguments and its filters (what follows ` -- `)."""
    if " -- " in f" {test} ":
        cargo, _, filters = f" {test} ".partition(" -- ")
        return cargo.split(), filters.split()
    return test.split(), []


def wanted(parts, scopes):
    """The parts whose scripts/ci-scope.sh line is not exactly `false`: a doubt runs the part."""
    return [part for part in parts if scopes.get(f"rust_{part['scope']}") != "false"]


def selects_targets(cargo):
    return any(arg.split("=", 1)[0] in TARGET_FLAGS for arg in cargo)


def artifacts(lines):
    """From `cargo test --no-run --message-format=json` lines: the test binaries, each with what `run`
    needs, and every other executable (the bins integration tests start), in the order cargo built them."""
    tests, others = [], []
    for line in lines:
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        if message.get("reason") != "compiler-artifact" or not message.get("executable"):
            continue
        if message["profile"]["test"]:
            tests.append({
                "executable": message["executable"],
                "manifest_path": message["manifest_path"],
                "package": message["package_id"],
                "target": message["target"]["name"],
                "kind": message["target"]["kind"][0],
            })
        else:
            others.append(message["executable"])
    return tests, others


def compiled(lines):
    """From `cargo test --no-run --message-format=json` lines: every library and binary cargo compiled
    or found fresh (not a build script), by its package, target, kinds and profile, each with the
    feature sets it was compiled with."""
    found = {}
    for line in lines:
        if not line.startswith("{"):
            continue
        message = json.loads(line)
        if message.get("reason") != "compiler-artifact" or "custom-build" in message["target"]["kind"]:
            continue
        key = (message["package_id"], message["target"]["name"], tuple(message["target"]["kind"]),
               json.dumps(message["profile"], sort_keys=True))
        found.setdefault(key, set()).add(tuple(sorted(message.get("features") or [])))
    return found


def compiled_again(seen, found):
    """What a part compiled (`found`) that the build's earlier parts (`seen`) had compiled with other
    features: (package, target, these features, the earlier ones), each a second compile of a crate
    the build already holds. Cargo unifies a crate's features over the packages one command selects,
    so `-p jackioh-tools` alone builds the engine without the `ts` that the workspace's selection turns
    on, and then every crate above the engine twice (#6040: 3m 45s of every `rust (build tests tools)`)."""
    again = []
    for key, sets in found.items():
        if key in seen:
            for features in sorted(sets - seen[key]):
                again.append((key[0], key[1], features, sorted(seen[key])))
    return sorted(again)


def package(package_id, metadata):
    """The package `package_id` names in `cargo metadata`, for its name and version."""
    for found in metadata["packages"]:
        if found["id"] == package_id:
            return found
    raise SystemExit(f"rust_tests.py: cargo metadata has no package {package_id}")


def check_binaries(part, metadata):
    """The crate's test binaries are the ones its groups run (.github/ci/rust-test.toml's `binaries`)."""
    crate, *named = part["binaries"].split()
    for found in metadata["packages"]:
        if found["name"] == crate:
            have = sorted(t["name"] for t in found["targets"] if t["kind"] not in (["lib"], ["custom-build"]))
            if have != sorted(named):
                print(f"::error::{crate} has the test binaries {' '.join(have)} but .github/ci/rust-test.toml's "
                      f"groups run {' '.join(sorted(named))}: give a new one a group, or a name its group's "
                      "pattern matches")
                return False
            return True
    print(f"::error::.github/ci/rust-test.toml names the crate {crate}, which cargo metadata does not hold")
    return False


def missing_bins(tests, others, metadata, root=None):
    """The bins a packed integration test may start (`CARGO_BIN_EXE_<name>`, which cargo sets for a
    package's integration tests to each of its bins) that are not among `others`, the executables
    cargo built beside the tests: `target/debug/<name>`, relative to the workspace's root."""
    root = Path(root or ROOT)
    have = {os.path.relpath(path, root) for path in others}
    missing = []
    for test in tests:
        if test["kind"] != "test":
            continue
        for target in package(test["package"], metadata)["targets"]:
            path = str(Path("target") / "debug" / target["name"])
            if target["kind"] == ["bin"] and path not in have and path not in missing:
                missing.append(path)
    return missing


def cargo(args):
    print(f"$ cargo {shlex.join(args)}", flush=True)
    return subprocess.run(["cargo", *args], cwd=ROOT).returncode == 0


def build(archive, parts, scopes):
    parts = wanted(parts, scopes)
    output = os.environ.get("GITHUB_OUTPUT")
    if not parts:
        print("nothing these groups' tests read changed (scripts/ci-scope.sh), so nothing is built")
        if output:
            with open(output, "a", encoding="utf-8") as file:
                file.write("built=false\n")
        return True
    metadata = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1"], cwd=ROOT,
                                         check=True, capture_output=True, text=True).stdout)
    ok = True
    manifest = {"root": str(ROOT), "parts": {}, "packages": {}}
    keep = []
    seen = {}
    for part in parts:
        if part.get("binaries"):
            ok = check_binaries(part, metadata) and ok
        args, _ = split(part["test"])
        print(f"$ cargo test --no-run {shlex.join(args)}", flush=True)
        compiling = subprocess.run(["cargo", "test", "--no-run", "--message-format=json-render-diagnostics", *args],
                                   cwd=ROOT, stdout=subprocess.PIPE, text=True)
        if compiling.returncode != 0:
            print(f"::error::{part['name']}: its tests do not compile")
            ok = False
            continue
        tests, others = artifacts(compiling.stdout.splitlines())
        found = compiled(compiling.stdout.splitlines())
        for package_id, target, features, before in compiled_again(seen, found):
            print(f"::error::{part['name']}: cargo compiled {package_id}'s {target} again, with the features "
                  f"[{', '.join(features)}], after an earlier part of this build compiled it with "
                  f"{' or '.join('[' + ', '.join(f) + ']' for f in before)}: a build compiles each crate once "
                  "only when its parts select packages alike, since cargo unifies features over the "
                  "selection (.github/ci/rust-test.toml, #6040)")
            ok = False
        for key, sets in found.items():
            seen.setdefault(key, set()).update(sets)
        for path in missing_bins(tests, others, metadata):
            print(f"::error::{part['name']}: cargo built its integration tests without {path}, which they start")
            ok = False
        manifest["parts"][part["name"]] = tests
        for test in tests:
            found = package(test["package"], metadata)
            manifest["packages"][test["package"]] = {"name": found["name"], "version": found["version"]}
            print(f"  {test['kind']} {test['target']}: {test['executable']}")
        if not part.get("run"):
            keep += [test["executable"] for test in tests] + others
    # The doc tests compile as they run, so they run here: a part's `doc`, or, for a part that picks
    # no target, its packages' own, under its filters, as `cargo test` with no target flag runs them.
    for part in parts:
        if part["name"] not in manifest["parts"]:
            continue
        args, filters = split(part["test"])
        if part.get("doc"):
            ok = cargo(["test", "--doc", *part["doc"].split()]) and ok
        elif not selects_targets(args):
            ok = cargo(["test", "--doc", *args, "--", *filters]) and ok
    path = ROOT / MANIFEST
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(manifest, indent=1), encoding="utf-8")
    here = [part for part in parts if part.get("run") and part["name"] in manifest["parts"]]
    if here:
        ok = run(here, scopes) and ok
        ok = wire_committed() and ok
    if not ok:
        return False
    if all(part.get("run") for part in parts):
        print("every part ran here, so there is no archive")
        if output:
            with open(output, "a", encoding="utf-8") as file:
                file.write("built=false\n")
        return True
    files = sorted({os.path.relpath(file, ROOT) for file in keep} | {str(MANIFEST)})
    listed = Path(archive).with_suffix(".list")
    listed.write_text("".join(f"{file}\n" for file in files), encoding="utf-8")
    pack = f"tar -cf - -C {shlex.quote(str(ROOT))} -T {shlex.quote(str(listed))} | zstd -q -T0 -3 -o {shlex.quote(archive)}"
    subprocess.run(["bash", "-o", "pipefail", "-c", pack], check=True)
    print(f"packed {len(files)} files into {archive}, {Path(archive).stat().st_size // 1_000_000} MB")
    if output:
        with open(output, "a", encoding="utf-8") as file:
            file.write("built=true\n")
    return True


def environment(test, packages):
    """What cargo sets for a test binary it runs (the Cargo book, "Environment variables Cargo sets
    for crates"), which a test may read at run time."""
    manifest = Path(test["manifest_path"])
    found = packages[test["package"]]
    major, minor, patch = (found["version"].split("-", 1)[0].split(".") + ["0", "0"])[:3]
    env = dict(os.environ)
    env.update({
        "CARGO_MANIFEST_DIR": str(manifest.parent),
        "CARGO_MANIFEST_PATH": str(manifest),
        "CARGO_PKG_NAME": found["name"],
        "CARGO_PKG_VERSION": found["version"],
        "CARGO_PKG_VERSION_MAJOR": major,
        "CARGO_PKG_VERSION_MINOR": minor,
        "CARGO_PKG_VERSION_PATCH": patch,
        "CARGO_CRATE_NAME": test["target"].replace("-", "_"),
    })
    if test["kind"] == "bin":
        env["CARGO_BIN_NAME"] = test["target"]
    real = shutil.which("rustup") and subprocess.run(["rustup", "which", "cargo"], cwd=ROOT,
                                                     capture_output=True, text=True)
    if real and real.returncode == 0:
        env["CARGO"] = real.stdout.strip()
    elif shutil.which("cargo"):
        env["CARGO"] = shutil.which("cargo")
    return env


def execute(test, args, packages, **kwargs):
    return subprocess.run([test["executable"], *args], cwd=Path(test["manifest_path"]).parent,
                          env=environment(test, packages), **kwargs)


def unpacked():
    """The manifest of the archive unpacked here, refused at any root but the one it was built at."""
    manifest = json.loads((ROOT / MANIFEST).read_text(encoding="utf-8"))
    if manifest.get("root") != str(ROOT):
        raise SystemExit(f"rust_tests.py: the binaries were built at {manifest.get('root')} and are unpacked at "
                         f"{ROOT}: they carry paths from compile time, so they run only where they were built")
    return manifest


def binary(target):
    """The unpacked integration test binary `target`'s path."""
    found = {test["executable"] for tests in unpacked()["parts"].values() for test in tests
             if test["kind"] == "test" and test["target"] == target}
    if len(found) != 1:
        raise SystemExit(f"rust_tests.py: the archive holds {len(found)} test binaries named {target}, not one")
    return found.pop()


def run(parts, scopes):
    for part in parts:
        if scopes.get(f"rust_{part['scope']}") == "false":
            print(f"rust_{part['scope']}=false: nothing {part['name']}'s tests read changed, so it is skipped")
    parts = wanted(parts, scopes)
    if not parts:
        return True
    manifest = unpacked()
    failed = []
    for part in parts:
        if part["name"] not in manifest["parts"]:
            raise SystemExit(f"rust_tests.py: the build compiled no binaries for {part['name']}")
        _, filters = split(part["test"])
        k, total = part["shard"], part["shards"]
        print(f"::group::{part['name']}" + (f" {k}/{total}" if total > 1 else ""), flush=True)
        ran = 0
        for test in manifest["parts"][part["name"]]:
            label = f"{test['kind']} {test['target']} ({os.path.relpath(test['executable'], ROOT)})"
            if total > 1:
                listing = execute(test, [*filters, "--list", "--format", "terse"], manifest["packages"],
                                  stdout=subprocess.PIPE, text=True, check=True).stdout
                names = matrix.shard(k, total, listing.splitlines())
                listed = sum(1 for line in listing.splitlines() if line.endswith(": test"))
                print(f"     Running {label}: shard {k} of {total}, {len(names)} of its {listed} tests", flush=True)
                if not names:
                    continue
                args = ["--exact", *names]
            else:
                print(f"     Running {label}", flush=True)
                args = filters
            ran += 1
            if execute(test, args, manifest["packages"]).returncode != 0:
                failed.append(f"{part['name']}: {label}")
        print("::endgroup::", flush=True)
        print(f"{part['name']}: {ran} binaries run")
    for name in failed:
        print(f"::error::{name} failed")
    return not failed


def wire_committed():
    """V20: the web's generated types and constants are what the Rust exports."""
    changed = subprocess.run(["git", "status", "--porcelain", "--", WIRE], cwd=ROOT, check=True,
                             capture_output=True, text=True).stdout
    if not changed:
        return True
    print(f"::error::{WIRE}/ differs from what the Rust generates. Regenerate it with `cargo test --workspace "
          "--features jackioh-engine/testkit,jackioh-engine/ts` and commit the result.")
    print(changed, flush=True)
    subprocess.run(["git", "--no-pager", "diff", "--stat", "--", WIRE], cwd=ROOT)
    return False


def main(argv):
    parts = json.loads(os.environ.get("PARTS", "[]"))
    scopes = json.loads(os.environ.get("SCOPES") or "{}")
    if argv[1:2] == ["build"] and len(argv) == 3:
        return 0 if build(argv[2], parts, scopes) else 1
    if argv[1:] == ["run"]:
        passed = run(parts, scopes)
        return 0 if wire_committed() and passed else 1
    if argv[1:2] == ["path"] and len(argv) == 3:
        print(binary(argv[2]))
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
