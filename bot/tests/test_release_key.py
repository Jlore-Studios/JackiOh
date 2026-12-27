"""The release binaries' cache key (.github/ci/release_key.py, #9544): it reads every file a binary is built
from, and none a build never opens."""

from __future__ import annotations

import importlib.util
import re
import tomllib
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / ".github" / "ci" / "release_key.py"
CI_YML = REPO_ROOT / ".github" / "workflows" / "ci.yml"

_spec = importlib.util.spec_from_file_location("ci_release_key", SCRIPT)
release_key = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(release_key)


def linked(crate, seen=None):
    """The folders of the workspace's crates `crate` links: its manifest's path dependencies, dev ones aside."""
    seen = set() if seen is None else seen
    if crate in seen:
        return seen
    seen.add(crate)
    workspace = tomllib.loads((REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["dependencies"]
    manifest = tomllib.loads((REPO_ROOT / crate / "Cargo.toml").read_text(encoding="utf-8"))
    for table in ("dependencies", "build-dependencies"):
        for name, spec in manifest.get(table, {}).items():
            spec = spec if isinstance(spec, dict) else {}
            if spec.get("workspace"):
                spec, base = workspace[name] if isinstance(workspace[name], dict) else {}, REPO_ROOT
            else:
                base = REPO_ROOT / crate
            if "path" in spec:
                linked((base / spec["path"]).resolve().relative_to(REPO_ROOT).as_posix(), seen)
    return seen


class ReleaseKeyTests(unittest.TestCase):
    def test_the_crates_are_what_each_binary_links(self):
        for binary, crates in release_key.CRATES.items():
            self.assertEqual(set(crates), linked(crates[0]), binary)

    def test_it_reads_the_sources_the_data_and_the_workspace(self):
        for path in ("Cargo.lock", "rust-toolchain.toml", "crates/engine/src/reduce.rs", "crates/cards/catalog.json",
                     "crates/cards/patches/patches.json", "crates/ai/Cargo.toml", "crates/shared/quests.json",
                     "crates/ai/tests/fixtures/yardstick-decks.json", "crates/engine/tests/golden/01.json"):
            for binary in release_key.CRATES:
                self.assertTrue(release_key.covers(binary, path), (binary, path))

    def test_it_leaves_out_what_no_build_opens(self):
        for path in ("apps/web/src/App.tsx", "crates/cards/README.md", "crates/engine/tests/rules/reduce.rs",
                     "crates/cards/tests/cross/card_text.rs", "crates/scans/src/lib.rs", "docs/architecture.md"):
            for binary in release_key.CRATES:
                self.assertFalse(release_key.covers(binary, path), (binary, path))
        self.assertFalse(release_key.covers("jackioh", "crates/server/src/main.rs"))
        self.assertFalse(release_key.covers("jackioh", "crates/cards/patches/pending/a.json"))
        self.assertFalse(release_key.covers("jackioh-server", "crates/tools/src/main.rs"))
        # The server's rules fingerprint hashes the whole patches folder.
        self.assertTrue(release_key.covers("jackioh-server", "crates/cards/patches/pending/a.json"))

    def test_the_key_changes_with_a_file_it_reads_and_only_then(self):
        rows = [("crates/engine/src/a.rs", "1"), ("crates/server/src/b.rs", "2"), ("docs/c.md", "3")]
        key = release_key.key("jackioh", rows)
        self.assertRegex(key, r"^release-jackioh-[0-9a-f]{64}$")
        self.assertEqual(key, release_key.key("jackioh", list(reversed(rows))))
        self.assertEqual(key, release_key.key("jackioh", [rows[0], ("crates/server/src/b.rs", "9"), ("docs/c.md", "9")]))
        self.assertNotEqual(key, release_key.key("jackioh", [("crates/engine/src/a.rs", "9"), *rows[1:]]))
        self.assertNotEqual(key, release_key.key("jackioh", [("crates/engine/src/a2.rs", "1"), *rows[1:]]))
        with self.assertRaises(release_key.Bad):
            release_key.key("jackioh", [("docs/c.md", "3")])

    def test_a_file_cargo_read_that_the_key_leaves_out_is_named(self):
        root = Path("/work/repo")
        tracked = {"crates/engine/src/a.rs", "crates/cards/patches/technical.json", "spec/x y.md"}
        text = ("/work/repo/target/release/jackioh: /work/repo/crates/engine/src/a.rs "
                "/work/repo/crates/cards/../../spec/x\\ y.md /work/repo/crates/cards/patches "
                "/work/repo/crates/cards/patches/technical.json /work/repo/target/release/build/out/b.rs\n\n"
                "/work/repo/crates/engine/src/a.rs:\n")
        self.assertEqual(release_key.unread("jackioh", text, tracked, root),
                         ["crates/cards/patches/technical.json", "spec/x y.md"])

    def test_the_workflow_checks_every_build_and_saves_from_main_alone(self):
        text = CI_YML.read_text(encoding="utf-8")
        job = re.search(r"^  rust-build:\n(.*?)(?=^  [a-z0-9-]+:\n)", text, re.S | re.M).group(1)
        build = job[job.index("cargo build --release"):]
        self.assertIn('python3 .github/ci/release_key.py check "$BINARY"', build[:build.index("\n      - ")])
        # One path for every save and restore: GitHub keeps a cache by its path as well as its key.
        self.assertEqual(len(re.findall(r"path: target/release/(?:jackioh|\$\{\{ matrix\.binary \}\})\n", text)), 4)
        self.assertEqual(text.count("release_key.py key jackioh \"$"), 2)


if __name__ == "__main__":
    unittest.main()
