#!/usr/bin/env python3
"""The cache key of a release binary: a hash of everything it is built from (#9544).

    python3 .github/ci/release_key.py key <binary> [<rev>]   `release-<binary>-<hash>` for the tree of <rev>
                                                             (HEAD by default)
    python3 .github/ci/release_key.py check <binary> [<target>]
                                                             after a build into <target> (`target` by
                                                             default): fail when Cargo read a file of the
                                                             repository the key leaves out

`rust (release build <binary>)` restores the binary by this key and builds it only on a miss, as `web (wasm
module)` does the browser's (#6032); `rust (base build)` and the fuzz slice find the base's binary by the key
of the base's tree. Only a push to main saves one, the ref whose cache every run can read. The key is git's
own hashes of the files, so a rev's costs one `git ls-tree` and no old file's contents.

A file the key leaves out would let a change to it reuse the binary of before, so every build that misses
runs `check` over the files Cargo recorded for the binary (`target/release/<binary>.d`), and CRATES is held
to the manifests by bot/tests/test_release_key.py. Python's standard library only.
"""

import hashlib
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

#: Part of every key: raise it when ci.yml's build command or its profile changes, which no hashed file says.
VERSION = "1"

#: What every binary is compiled with.
WORKSPACE = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml")

#: The folders of the crates each binary links, its own first. A crate's folder holds its data too.
GAME = ("crates/engine", "crates/cards", "crates/ai", "crates/run", "crates/shared")
CRATES = {
    "jackioh": ("crates/tools", "crates/wasm/core", *GAME),
    "jackioh-server": ("crates/server", *GAME),
}

#: What no build of the binary reads, though it sits in one of its crates: a path, or a folder ending in `/`.
UNREAD = {
    "jackioh": (
        "crates/cards/patches/pending/",
        "crates/cards/patches/technical.json",
        "crates/tools/comment-density.json",
        "crates/tools/fuzz-corpus/",
        "crates/tools/perf-corpus/",
    ),
    # The server's build.rs hashes all of crates/cards/patches/ into its rules' fingerprint.
    "jackioh-server": (),
}
#: A crate's tests are no build's, but for the records and boards its commands compile in.
TESTS = re.compile(r"^crates/(?:wasm/)?[a-z]+/tests/(?!fixtures/|golden/)")
#: The names of files no crate compiles in.
UNREAD_NAMES = ("README.md", "clippy.toml")


class Bad(Exception):
    """An answer the script cannot give; its message says why."""


def under(path, places):
    return any(path.startswith(place) if place.endswith("/") else path == place for place in places)


def covers(binary, path):
    """Whether `binary`'s key reads the repository's file `path`."""
    if path in WORKSPACE:
        return True
    if not under(path, tuple(f"{crate}/" for crate in CRATES[binary])):
        return False
    return (path.rsplit("/", 1)[-1] not in UNREAD_NAMES and not under(path, UNREAD[binary])
            and not TESTS.match(path))


def tree(rev, root=ROOT):
    """(path, blob hash) of each file of `rev`."""
    out = subprocess.run(["git", "ls-tree", "-r", "-z", rev], cwd=root, check=True, capture_output=True).stdout
    rows = []
    for row in out.decode("utf-8").split("\0"):
        if row:
            meta, path = row.split("\t", 1)
            rows.append((path, meta.split()[2]))
    return rows


def key(binary, rows):
    read = sorted(f"{path} {blob}" for path, blob in rows if covers(binary, path))
    if not read:
        raise Bad(f"no file of {binary} in the tree")
    return f"release-{binary}-{hashlib.sha256(chr(10).join([VERSION, *read]).encode()).hexdigest()}"


def recorded(text):
    """The paths of a Cargo `.d` file's first rule, its escaped spaces read."""
    rule = text.split("\n", 1)[0].split(":", 1)[-1]
    return [path.replace("\0", " ") for path in rule.replace("\\ ", "\0").split()]


def unread(binary, text, tracked, root=ROOT):
    """The repository's files Cargo read for `binary` that its key leaves out. A folder Cargo watches for a
    build script names no file, and a file git does not track (a build script's output) is made from others."""
    found = set()
    for path in recorded(text):
        relative = os.path.relpath(os.path.normpath(os.path.join(root, path)), root)
        if relative in tracked and not covers(binary, relative):
            found.add(relative)
    return sorted(found)


def main(argv):
    if len(argv) not in (3, 4) or argv[1] not in ("key", "check") or argv[2] not in CRATES:
        print(__doc__, file=sys.stderr)
        return 2
    command, binary = argv[1], argv[2]
    if command == "key":
        print(key(binary, tree(argv[3] if len(argv) == 4 else "HEAD")))
        return 0
    file = Path(argv[3] if len(argv) == 4 else "target") / "release" / f"{binary}.d"
    missed = unread(binary, file.read_text(encoding="utf-8"), {path for path, _ in tree("HEAD")})
    if missed:
        raise Bad(f"{binary} is built from files its cache key leaves out, so a change to one would reuse the binary "
                  f"of before: take each out of UNREAD, or add its folder to CRATES: {', '.join(missed)}")
    print(f"{binary}'s cache key reads every file it was built from")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv))
    except (Bad, OSError, subprocess.CalledProcessError) as error:
        print(f"release_key.py: {error}", file=sys.stderr)
        sys.exit(1)
