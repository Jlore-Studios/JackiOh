"""bot/conflicted_paths.py (#6050): the conflicted paths of the bots' merges of `main`, counted from
their journals by path and by item, inside the window only, and the revise runs by reason."""

from __future__ import annotations

import importlib.util
import io
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
_SPEC = importlib.util.spec_from_file_location("conflicted_paths", REPO_ROOT / "bot" / "conflicted_paths.py")
assert _SPEC and _SPEC.loader
conflicted_paths = importlib.util.module_from_spec(_SPEC)
sys.modules[_SPEC.name] = conflicted_paths
_SPEC.loader.exec_module(conflicted_paths)

ROW = "| 2 | 10:00 | merge | bring the branch up to date with `main` |  | {} |"
REVISE = "| 3 | 10:00 | revise (`opus`) | revise the pull request ({}); `main` merged | 4.4 min | done |"

JOURNAL_A = "\n".join([
    "# Journal of #1",
    "## 2026-10-01 10:00 UTC · revise #11 · `claude-1` · approved",
    ROW.format("conflicts in 1 file(s): old.rs"),
    REVISE.format("conflict"),
    "## 2026-11-10 10:00 UTC · revise #11 · `claude-1` · approved",
    ROW.format("conflicts in 2 file(s): a.rs, spec/b.md"),
    REVISE.format("conflict"),
    "## 2026-11-11 10:00 UTC · revise #11 · `claude-1` · approved",
    ROW.format("clean"),
    REVISE.format("ci"),
])
JOURNAL_B = "\n".join([
    "## 2026-11-12 09:00 UTC · review #12 · `claude-2` · reviewed",
    ROW.format("conflicts in 3 file(s): a.rs, c.ts, cut/off/pa…"),
])


class ConflictedPaths(unittest.TestCase):
    def count(self) -> "conflicted_paths.Count":
        count = conflicted_paths.Count()
        count.add("1.md", JOURNAL_A, "2026-11-08")
        count.add("2.md", JOURNAL_B, "2026-11-08")
        return count

    def test_counts_paths_by_merge_and_item_inside_the_window(self) -> None:
        count = self.count()
        self.assertEqual(count.merges, 2)
        self.assertEqual(count.paths["a.rs"], 2)
        self.assertEqual(count.items["a.rs"], {"1.md", "2.md"})
        self.assertEqual(count.paths["spec/b.md"], 1)
        self.assertNotIn("old.rs", count.paths)

    def test_a_cut_list_drops_its_cut_name(self) -> None:
        count = self.count()
        self.assertEqual(count.cut, 1)
        self.assertEqual(count.paths["c.ts"], 1)
        self.assertFalse(any(p.startswith("cut/") for p in count.paths))

    def test_revisions_by_reason_and_the_share_of_conflicts(self) -> None:
        count = self.count()
        self.assertEqual(dict(count.revisions), {"conflict": 1, "ci": 1})
        report = count.report(conflicted_paths.TOP)
        self.assertIn("conflicts 50%", report)
        self.assertIn("| 1 | 2 | 2 | `a.rs` |", report)

    def test_main_reads_a_directory(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "1.md").write_text(JOURNAL_A, "utf-8")
            out = io.StringIO()
            with redirect_stdout(out):
                conflicted_paths.main(["--dir", tmp, "--since", "2026-11-08", "--top", "1"])
        self.assertIn("`a.rs`", out.getvalue())
        self.assertNotIn("`spec/b.md`", out.getvalue())


if __name__ == "__main__":
    unittest.main()
