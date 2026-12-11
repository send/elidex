"""Set member, smoke form of T5 (scripts/tracked_tool_config.py; kept shape: docs/plans/2026-12-tooling-review.md §1 row I): the
check accepts a known-good config (the live tracked tree, and an in-memory `mise.toml` with no `python`) and rejects one
that names `python` where it may not (clause 4). The per-clause controls and mutants are not kept.

Plan of record: docs/plans/2026-10-python-pin-pr0-tracked-mise-config.md (sections 4.3 and 6).
Tier (PM 1662/1668 (4)): (2) -- the check keeps a second Python spelling out of mise config; CI's other jobs still run.
AI-guard: from <incidents: #586, #601>; review on 2027-03-09.

Outside the pin layer (plan D2): imports neither python_suites_fixtures nor python_suites_readers.
The file list is this member's own `git ls-files -z`, stdout only (plan D3): stderr is piped
separately and any stderr byte is a failure, never data.
"""

import atexit
import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import tracked_tool_config as t  # noqa: E402

REPO = os.path.dirname(HERE)
HELPER = "scripts/python_pin_testing.py"
_spec = importlib.util.spec_from_file_location("python_pin_testing_under_tool_config", os.path.join(REPO, *HELPER.split("/")))
H = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(H)
with open(os.path.join(REPO, ".tool-versions"), "rb") as _f:
    PIN_BYTES = _f.read()  # a malformed live pin reds every fixture world, which is the right answer


# The listing (plan section 4.3).


def checked_z_output(argv, returncode, stdout, stderr):
    if returncode != 0 or stderr:
        raise AssertionError(
            "%r exited %d with stderr: %s" % (list(argv), returncode, stderr.decode("utf-8", "replace"))
        )
    return [r for r in stdout.decode("utf-8", "surrogateescape").split("\0") if r]


_ISO_ROOT = []


def _without_git_env():
    """The environment of the member's git children: the helper's isolated MISE_* state (no MISE_* of
    the caller, the five isolated ones set) with the outer PATH kept (`keep_path=True`: a directory
    holding both `mise` and `git` must not take `git` away), minus GIT_*, so a mise shim named `git`
    reached through the outer PATH cannot write the user's mise state. One root for the process
    lifetime."""
    if not _ISO_ROOT:
        _ISO_ROOT.append(os.path.realpath(tempfile.mkdtemp(prefix="tracked-tool-config-mise-")))
        atexit.register(shutil.rmtree, _ISO_ROOT[0], True)
    env = H.isolated_mise_env(_ISO_ROOT[0], keep_path=True)
    env = {k: v for k, v in env.items() if not k.startswith("GIT_")}
    env.update(MISE_OFFLINE="1", MISE_AUTO_INSTALL="false")
    return env


def git_z(root, *args, run=subprocess.run):
    argv = ["git", "-C", root] + list(args)
    r = run(
        argv,
        env=_without_git_env(),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=600,
    )
    return checked_z_output(argv, r.returncode, r.stdout, r.stderr)


def tracked_paths(root):
    return sorted(set(git_z(root, "ls-files", "-z")))


def memory_read(files):
    def read(path):
        if path not in files:
            raise t.Unclassifiable("missing")
        return files[path]

    return read


def pinned(tracked, read):
    """The valid world: `tracked` plus the root pin file, and a `read` that answers it with the live bytes."""
    tracked = list(tracked)
    if t.ROOT_PIN not in tracked:
        tracked.append(t.ROOT_PIN)

    def read_pinned(path):
        if path == t.ROOT_PIN:
            return PIN_BYTES
        return read(path)

    return tracked, read_pinned


def probs(files, extra=()):
    """problems() over in-memory files {path: text-or-bytes}; `extra` = more tracked paths.

    Built on `pinned` unless `files` name the root pin file themselves.
    """
    data = {p: (v.encode("utf-8") if isinstance(v, str) else v) for p, v in files.items()}
    tracked, read = list(data) + list(extra), memory_read(data)
    if t.ROOT_PIN not in data:
        tracked, read = pinned(tracked, read)
    return t.problems(tracked, read)


def mise_probs(text, tracked=()):
    return probs({"mise.toml": text}, extra=tracked)


class TrackedToolConfigSmoke(unittest.TestCase):
    def test_the_live_tracked_tree_is_accepted(self):
        listed = tracked_paths(REPO)
        self.assertIn("mise.toml", listed)
        self.assertEqual(t.problems(listed, t.worktree_reader(REPO)), [])

    def test_a_config_without_python_is_accepted(self):
        self.assertEqual(mise_probs('[tools]\nnode = "20"\n'), [])

    def test_python_where_it_may_not_be_is_rejected(self):  # T5 clause 4
        for text in ('[tools]\npython = "3.12"\n', "python.compile = true\n"):
            with self.subTest(text=text):
                found = mise_probs(text)
                self.assertEqual(len(found), 1, found)
                self.assertTrue(found[0].startswith("T5 clause 4: mise.toml:"), found)


if __name__ == "__main__":
    unittest.main()
