"""Smoke test of `ecs_mission_ratchet.py --rev`, the pre-push hook's way of calling the ratchet (docs/plans/2026-11-agent-neutral-git-guards-p1a.md
§4.5; kept shape: docs/plans/2026-12-tooling-review.md §1 row F2): one known red and one known green on a scratch repository, run
as a child process in the hook's call shape (`python3 -I <tree>/.claude/tools/ecs_mission_ratchet.py --rev <sha>`, the tree
written by `launch`). The scenario x mutant matrix of `--rev` is not kept; the ratchet itself is tested in
test_ecs_mission_ratchet.py (tier (1)).
Tier (PM 1662/1668 (4)): (2) -- the hook is an early net; CI runs the ratchet again.
AI-guard: from <incidents: #609, #810>; review on 2027-03-09.
"""
import importlib.util
import os
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOP = os.path.dirname(os.path.dirname(HERE))


def _load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


base = _load(os.path.join(HERE, "test_ecs_mission_ratchet.py"), "ecs_ratchet_tests_shared")
mod, iso, LINE, _src = base.mod, base.iso, base.LINE, base._src
ALLOW_REL = ".claude/tools/ecs-mission-allowlist.tsv"
pin_testing = _load(os.path.join(TOP, "scripts/python_pin_testing.py"), "python_pin_testing_for_rev")


def _read(rel):
    with open(os.path.join(TOP, rel), encoding="utf-8") as f:
        return f.read()


READER_TEXT, PIN_TEXT = _read("scripts/python_pin.py"), _read(".tool-versions")



def launch(sb, text, rev):
    """The one launch helper (PR-2a plan §4.5): writes a fresh tree under the sandbox root -- outside the repository and
    outside any TMPDIR a case watches -- holding `text` at the ratchet's tracked path and the live reader and pin file at
    theirs (`pin_tree`); returns the hook's argv for it."""
    tree = tempfile.mkdtemp(prefix="launch-", dir=sb.root)
    pin_testing.pin_tree(tree, READER_TEXT, PIN_TEXT)
    path = os.path.join(tree, mod.RATCHET_REL)
    os.makedirs(os.path.dirname(path))
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    return ["python3", "-I", path, "--rev", rev]


class RevRepo:
    """Sandbox repository for `--rev` (T4): commits carry the ratchet module, its allowlist and `files`.
    `run(rev)` is the hook's call shape in a child process: `launch`'s path launch, `python3 -I <tree>/... --rev <rev>`."""

    def __init__(self, files=None):
        self.sb = iso.Sandbox(__file__)
        self.root = self.sb.init(self.sb.path("repo"))
        self.put_files(files or {})
        self.add_ratchet()

    def git(self, *args, **kw):
        return self.sb.git(self.root, *args, **kw).strip()

    def write(self, name, data):
        p = os.path.join(self.root, name)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w") as f:
            f.write(data)

    def put_files(self, files):
        for name, data in files.items():
            self.write(name, data)
        if files:
            self.git("add", "--", *files)

    def put(self, name, data):
        self.put_files({name: data})

    def commit(self, msg="c"):
        self.git("commit", "-q", "--allow-empty", "-m", msg)
        return self.git("rev-parse", "HEAD")

    def add_ratchet(self):
        self.put_files({mod.RATCHET_REL: _src(), ALLOW_REL: "# header\n"})

    def run(self, rev):
        return self.sb.run(launch(self.sb, _src(), rev), self.root)

    def close(self):
        self.sb.close()


class RevSmoke(unittest.TestCase):
    def setUp(self):
        self.r = RevRepo({"a.md": "ok\n"})
        self.addCleanup(self.r.close)

    def test_clean_commit_is_green(self):
        rc, out, _ = self.r.run(self.r.commit("clean"))
        self.assertEqual(rc, 0, out)
        self.assertIn("ok (0 allowlisted", out)

    def test_new_untagged_browser_name_is_red(self):  # the committed tree is judged, not the files on disk
        self.r.put("a.md", LINE + "\n")
        bad = self.r.commit("mention")
        self.r.write("a.md", "ok\n")  # removed from the working tree only
        rc, out, _ = self.r.run(bad)
        self.assertEqual(rc, 1, out)
        self.assertIn("new untagged browser mention: a.md:1", out)


if __name__ == "__main__":
    unittest.main()
