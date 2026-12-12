"""The db jobs' image pull (scripts/pull-image.sh, #6611): a Docker Hub outage fails no job while the
same image can still be pulled, from Docker Hub on a later round or from its mirror, tagged with Docker
Hub's name, and every workflow's `docker pull` goes through it. The script runs against a stand-in for
`docker` that fails each registry for as many calls as a table says."""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

#: The repository's root, two directories above this file (bot/tests/).
REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPT = REPO_ROOT / "scripts" / "pull-image.sh"
WORKFLOWS = REPO_ROOT / ".github" / "workflows"

#: The stand-in: logs each call to $FAKE_LOG as one line; `docker pull <ref>` fails while
#: $FAKE_FAILS (JSON: {registry: calls}) has calls left for its registry ("hub" or "mirror", or -1
#: for every call), with the error #6611's run printed; `docker tag` always succeeds.
FAKE = r"""#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
with open(os.environ["FAKE_LOG"], "a") as log:
    log.write(" ".join(args) + "\n")
if args[0] == "pull":
    registry = "mirror" if args[1].startswith("mirror.gcr.io/") else "hub"
    state = os.environ["FAKE_STATE"]
    fails = json.load(open(state)) if os.path.exists(state) else json.loads(os.environ.get("FAKE_FAILS", "{}"))
    left = fails.get(registry, 0)
    if left:
        fails[registry] = left - 1 if left > 0 else left
        json.dump(fails, open(state, "w"))
        sys.stderr.write("Error response from daemon: failed to fetch oauth token: 504 Gateway Timeout\n")
        sys.exit(1)
sys.exit(0)
"""


class PullImage(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp(prefix="pull-image-"))
        self.addCleanup(shutil.rmtree, self.dir, True)
        bin_dir = self.dir / "bin"
        bin_dir.mkdir()
        docker = bin_dir / "docker"
        docker.write_text(FAKE, encoding="utf-8")
        docker.chmod(0o755)
        self.bin = bin_dir
        self.log = self.dir / "log.txt"
        self.log.touch()

    def pull(self, image="postgres:16", fails=None, waits="0 0 0"):
        env = dict(os.environ)
        env.update({
            "PATH": f"{self.bin}{os.pathsep}{env['PATH']}",
            "FAKE_LOG": str(self.log),
            "FAKE_STATE": str(self.dir / "state.json"),
            "FAKE_FAILS": json.dumps(fails or {}),
            "PULL_WAITS": waits,
        })
        result = subprocess.run(["sh", str(SCRIPT), image], env=env, capture_output=True, text=True, timeout=60)
        return result, self.log.read_text(encoding="utf-8").splitlines()

    def test_a_pull_that_works_is_one_call(self):
        result, calls = self.pull()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(calls, ["pull postgres:16"])

    def test_6611_docker_hub_down_pulls_the_mirror_and_tags_it_with_docker_hubs_name(self):
        result, calls = self.pull(fails={"hub": -1})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(calls, [
            "pull postgres:16",
            "pull mirror.gcr.io/library/postgres:16",
            "tag mirror.gcr.io/library/postgres:16 postgres:16",
        ])

    def test_a_namespaced_image_keeps_its_namespace_on_the_mirror(self):
        result, calls = self.pull(image="bitnami/redis:7", fails={"hub": -1})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("pull mirror.gcr.io/bitnami/redis:7", calls)
        self.assertEqual(calls[-1], "tag mirror.gcr.io/bitnami/redis:7 bitnami/redis:7")

    def test_both_down_for_a_while_tries_again_until_one_answers(self):
        result, calls = self.pull(fails={"hub": 2, "mirror": -1})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(calls, ["pull postgres:16", "pull mirror.gcr.io/library/postgres:16"] * 2 + ["pull postgres:16"])
        self.assertEqual(result.stderr.count("trying again"), 2)

    def test_both_down_through_every_round_fails_and_names_the_image(self):
        result, calls = self.pull(fails={"hub": -1, "mirror": -1}, waits="0 0")
        self.assertEqual(result.returncode, 1)
        # One round, then one for each wait: three, each Docker Hub then the mirror, and no tag.
        self.assertEqual(calls, ["pull postgres:16", "pull mirror.gcr.io/library/postgres:16"] * 3)
        self.assertIn("could not pull postgres:16 from Docker Hub or mirror.gcr.io/library/postgres:16", result.stderr)

    def test_the_default_waits_are_three_rounds_after_the_first(self):
        text = SCRIPT.read_text(encoding="utf-8")
        self.assertIn("waits=${PULL_WAITS-5 15 45}", text)

    def test_6611_every_workflow_pulls_images_through_the_script(self):
        pulls = []
        raw = []
        for workflow in sorted(WORKFLOWS.glob("*.yml")):
            for number, line in enumerate(workflow.read_text(encoding="utf-8").splitlines(), 1):
                if line.lstrip().startswith("#"):
                    continue
                where = f"{workflow.name}:{number}"
                if re.search(r"\bdocker pull\b", line):
                    raw.append(where)
                if "scripts/pull-image.sh" in line:
                    pulls.append(where)
        self.assertEqual(raw, [], "pull images with `sh scripts/pull-image.sh <image>`, which outlasts a Docker Hub outage (#6611)")
        # The db jobs' three: ci.yml's suites and deploy boots, and super.yml's db job.
        self.assertGreaterEqual(len(pulls), 3, pulls)


if __name__ == "__main__":
    unittest.main()
