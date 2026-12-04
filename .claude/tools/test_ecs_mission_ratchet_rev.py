"""Tests for `ecs_mission_ratchet.py --rev` (docs/plans/2026-11-agent-neutral-git-guards-p1a.md §4.5, §6).
Split from test_ecs_mission_ratchet.py by scenario: the fixtures shared with it (the loaded modules, `mutant_module`,
`passes`) are imported from it by path, not copied. Every run is a child process on isolated_git.Sandbox (T4) in the
hook's call shape (python-pin PR-2a plan, docs/plans/2026-12-python-pin-pr2a-prepush-ratchet-launch.md §4.5): a path
launch, `python3 -I <tree>/.claude/tools/ecs_mission_ratchet.py --rev <sha>`, the tree written by `launch` (the ratchet
text under test, with the pin file and the live reader at their tracked paths)."""
import contextlib
import importlib.util
import inspect
import io
import os
import signal
import subprocess
import tempfile
import time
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
mutated_source, mutant_module, passes = base.mutated_source, base.mutant_module, base.passes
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
    """Sandbox repository for `--rev` (T4): commits carry the ratchet module (`src`), its allowlist and `files`.
    `run(rev)` is the hook's call shape in a child process: `launch`'s path launch, `python3 -I <tree>/... --rev <rev>`.
    The text is `m`'s (the real module's, or a mutant's SRC_TEXT)."""

    def __init__(self, m, files=None, src=None, rows=(), ratchet=True, object_format=None):
        self.m, self.sb = m, iso.Sandbox(__file__)
        self.root = self.sb.init(self.sb.path("repo"), object_format=object_format)
        self.put_files(files or {})
        if ratchet:
            self.add_ratchet(src, rows)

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

    def add_ratchet(self, src=None, rows=()):
        self.put_files({mod.RATCHET_REL: _src() if src is None else src,
                        ALLOW_REL: "# header\n" + "".join(r + "\n" for r in rows)})

    def run(self, rev, cwd=None, env=None):
        return self.sb.run(launch(self.sb, _text(self.m), rev), cwd or self.root, env=env)

    def close(self):
        self.sb.close()


def _text(m):  # the ratchet text a `--rev` run of module `m` launches: a mutant's source, else the real one
    return getattr(m, "SRC_TEXT", None) or _src()


def _src_with(old, new):
    return mutated_source([(old, new)])


def _rev(m, fn, **kw):
    r = RevRepo(m, **kw)
    try:
        return bool(fn(r))
    finally:
        r.close()


def sc_rev_tree(m):  # the committed tree is judged, not the files on disk
    def f(r):
        ok_sha = r.commit("clean")
        r.write("a.md", LINE + "\n")  # working tree only
        rc, out, _ = r.run(ok_sha)
        if not (rc == 0 and "ok (0 allowlisted" in out):
            return False
        r.put("a.md", LINE + "\n")
        bad_sha = r.commit("mention")
        r.write("a.md", "ok\n")  # removed from the working tree only
        rc, out, _ = r.run(bad_sha)
        return rc == 1 and "new untagged browser mention: a.md:1" in out
    return _rev(m, f, files={"a.md": "ok\n"})


def sc_rev_classifier(m):  # <sha>'s classifier denies an extra word and <sha>'s allowlist rows cover it
    row = "N\t-\ta.md\tmatches Zorblax here"
    src = _src_with("Ser" "vo|Lady" "bird)", "Ser" "vo|Lady" "bird|Zorblax)")  # in pieces: the ratchet scans this file
    def f(r):
        rc, out, _ = r.run(r.commit())
        return rc == 0 and "ok (1 allowlisted" in out
    return _rev(m, f, files={"a.md": "matches Zorblax here\n"}, src=src, rows=[row])


def sc_rev_selffiles(m):  # <sha>'s SELF_FILES names a fixture full of engine names
    src = _src_with('"ecs_mission_fixtures.json"))', '"ecs_mission_fixtures.json", "extra_fixture.txt"))')
    def f(r):
        rc, out, _ = r.run(r.commit())
        return rc == 0 and "ok (0 allowlisted" in out
    return _rev(m, f, files={".claude/tools/extra_fixture.txt": "Chro" "me and Gec" "ko here\n"}, src=src)


def sc_rev_no_ratchet(m):
    def f(r):
        c0 = r.commit("before")
        r.add_ratchet()
        c1 = r.commit("adds the ratchet")
        r.git("update-ref", "refs/remotes/origin/main", c1)
        r.git("rm", "-q", mod.RATCHET_REL)
        c2 = r.commit("deletes it")
        rc0, out0, _ = r.run(c0)
        rc2, out2, _ = r.run(c2)
        return (rc0 == 0 and "no ratchet at %s (before %s)" % (c0, c1) in out0
                and rc2 == 1 and "deleted" in out2)
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


def sc_rev_error(m):
    def syntax(r):
        rc, out, err = r.run(r.commit())
        return rc == 3 and out == "" and "SyntaxError" in err
    def returns_2(r):
        rc, out, err = r.run(r.commit())
        return rc == 3 and "returned 2" in err
    def bad_rev(r):
        r.commit()
        return r.run("no-such-rev")[0] == 3
    return (_rev(m, syntax, src=_src() + "\nthis is not python(\n")
            and _rev(m, returns_2, src=_src() + "\ndef main(argv):\n    return 2\n")
            and _rev(m, bad_rev))


def sc_rev_symlink(m):  # a tracked symlink to a file holding a mention: both modes report the same lines
    def f(r):
        os.symlink("real.md", os.path.join(r.root, "link.md"))
        r.git("add", "link.md")
        rc, out, _ = r.run(r.commit())
        wt = mod.check(r.root, os.path.join(r.root, ALLOW_REL))
        return (rc == 1 and any("link.md:1" in l for l in wt) and out.splitlines() == wt)
    return _rev(m, f, files={"real.md": LINE + "\n"})


def sc_rev_interface(m):  # <sha>'s module lacks `tracked_files`
    src = _src_with("def tracked_files(repo_root):", "def tracked_files_renamed(repo_root):")
    def f(r):
        rc, out, err = r.run(r.commit())
        return rc == 3 and "tracked_files" in err
    return _rev(m, f, src=src)


def _before_and_after(r):  # c0 predates the ratchet, c1 adds it and is origin/main; returns (c0, c1)
    c0 = r.commit("before")
    r.add_ratchet()
    c1 = r.commit("adds the ratchet")
    r.git("update-ref", "refs/remotes/origin/main", c1)
    return c0, c1


def sc_rev_where(m):  # from a worktree subdirectory and from a bare clone: the verdict of the worktree root
    def f(r):
        c0, c1 = _before_and_after(r)
        sub, bare = os.path.join(r.root, "d"), r.sb.path("bare.git")
        os.makedirs(sub)
        r.sb.run(["git", "clone", "-q", "--bare", r.root, bare], r.sb.root, repo=False)
        r.sb.git(bare, "update-ref", "refs/remotes/origin/main", c1)
        return all(r.run(rev)[0] == rc and len({r.run(rev, cwd=w)[:2] for w in (r.root, sub, bare)}) == 1
                   for rev, rc in ((c0, 0), (c1, 1)))
    return _rev(m, f, files={"a.md": LINE + "\n"}, ratchet=False)


def sc_rev_attributes(m):  # no attribute setup of the pushing repository reaches the checkout
    def f(r):
        sha, enc, attrs = r.commit(), "*.md working-tree-encoding=UTF-16LE\n", os.path.join(r.sb.home, "attrs")
        cfg = {"GIT_CONFIG_GLOBAL": os.path.join(r.sb.home, "gitconfig")}  # the one global file git reads in the sandbox
        xdg = os.path.join(r.sb.home, ".config", "git", "attributes")
        os.makedirs(os.path.dirname(xdg))
        want = r.run(sha)[:2]
        groups = ([(os.path.join(r.root, ".gitattributes"), enc)],  # untracked, at the worktree root
                  [(os.path.join(r.root, ".git", "info", "attributes"), enc)],
                  [(cfg["GIT_CONFIG_GLOBAL"], "[core]\n\tattributesFile = %s\n" % attrs), (attrs, enc)],
                  [(xdg, enc)])  # git's default global attributes file, read when core.attributesFile is unset
        for group in groups:
            for path, text in group:
                with open(path, "w") as fh:
                    fh.write(text)
            same = r.run(sha, env=cfg)[:2] == want
            for path, _ in group:
                os.remove(path)
            if not same:
                return False
        return want[0] == 1
    return _rev(m, f, files={"a.md": LINE + "\n"})


def sc_rev_replace(m):  # a replace ref on the commit changes neither its paths nor its ancestry
    def f(r):
        clean = r.commit("clean")
        r.put("a.md", LINE + "\n")
        bad = r.commit("mention")
        r.git("replace", bad, clean)
        return r.run(bad)[0] == 1
    return _rev(m, f)


def sc_rev_showsig(m):  # log.showSignature=true: gpg's lines do not stand in for the commit id
    def f(r):
        gpg = r.sb.path("fake-gpg")
        iso.Sandbox.write_exe(gpg, "#!/bin/sh\ncat >/dev/null\necho 'gpg: Good signature from fake' >&2\n"
                              "echo '[GNUPG:] GOODSIG 0123456789ABCDEF fake'\n"
                              "echo '[GNUPG:] VALIDSIG 0123456789ABCDEF 2026-01-01 1 0 4 0 1 8 00 0123456789ABCDEF'\n")
        r.git("config", "gpg.program", gpg)
        r.git("config", "log.showSignature", "true")
        c0 = r.commit("before")
        r.add_ratchet()
        r.commit("adds the ratchet")
        raw = r.git("cat-file", "commit", "HEAD")
        head, _, msg = raw.partition("\n\n")
        signed = head + "\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n fake\n -----END PGP SIGNATURE-----\n\n" + msg + "\n"
        c1 = r.git("hash-object", "-t", "commit", "-w", "--stdin", input=signed)
        r.git("update-ref", "refs/remotes/origin/main", c1)
        if "gpg: Good signature" not in r.git("log", "-1", "--show-signature", "--format=%H", c1):
            return False  # the fixture does not show a signature
        rc, out, _ = r.run(c0)
        return rc == 0 and "(before %s)" % c1 in out
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


def sc_rev_pathspec_env(m):  # pathspec-magic variables in the caller's environment change nothing
    def f(r):
        c0, _ = _before_and_after(r)
        return all(r.run(c0, env={v: "1"})[0] == 0 for v in mod.PATHSPEC_VARS)
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


def sc_rev_graft(m):  # PM 1240: info/grafts cannot hide the commit that added the ratchet from a branch that deleted it
    def f(r):
        c0, _ = _before_and_after(r)
        r.git("rm", "-q", mod.RATCHET_REL)
        c2 = r.commit("deletes it")
        if r.run(c2)[0] != 1:
            return False
        os.makedirs(os.path.join(r.root, ".git", "info"), exist_ok=True)
        with open(os.path.join(r.root, ".git", "info", "grafts"), "w") as fh:
            fh.write("%s %s\n" % (c2, c0))  # c2's only parent becomes c0, which predates the ratchet: followed, A is no longer its ancestor and the verdict flips to "before"
        rc, out, _ = r.run(c2)
        return rc == 1 and "deleted" in out
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


def sc_rev_orphan(m):  # PM 1240 Q4: an orphan without the ratchet shares no history with origin/main: reject, not "before it"
    def f(r):
        c0, _ = _before_and_after(r)
        o = r.git("commit-tree", r.git("mktree", input=""), "-m", "orphan")
        rc, out, _ = r.run(o)
        rc0, out0, _ = r.run(c0)
        return (rc == 1 and "no ratchet at %s, which shares no history with origin/main" % o in out
                and rc0 == 0 and "(before " in out0)
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


def sc_rev_materialise(m):  # nothing of the caller's environment or global config reaches the materialisation: same verdict and bytes
    src = _src() + ("\ndef main(argv):\n    import os\n"
                   "    with open(os.path.join(repo_root_of('.'), 'b.txt'), 'rb') as f:\n        d = f.read()\n"
                   "    print(repr(d))\n    return 0 if d == b'x\\ny\\n' else 1\n")
    def f(r):
        r.put(".gitattributes", "*.txt text eol=crlf\n")
        attrs = r.commit("attributes")  # <sha>'s parent; <sha>'s own tree has no .gitattributes, so only the caller can bring it in
        r.git("rm", "-q", "--cached", ".gitattributes")
        sha = r.commit("tree")
        gl, hg = os.path.join(r.sb.home, "gitconfig"), os.path.join(r.sb.home, ".gitconfig")
        want = r.run(sha)[:2]
        callers = ({"GIT_ATTR_SOURCE": attrs},  # attribute source from the environment
                   {"GIT_CONFIG_GLOBAL": gl, "_cfg": "[attr]\n\ttree = %s\n" % attrs},  # attr.tree in the global config
                   {"GIT_CONFIG_GLOBAL": gl, "_cfg": "[core]\n\tautocrlf = true\n"},  # CRLF conversion from the global config
                   {"GIT_DEFAULT_HASH": "sha256"},  # the object format `git init` would pick from the environment
                   {"GIT_CONFIG_GLOBAL": gl, "_cfg": "[init]\n\tdefaultObjectFormat = sha256\n"},  # ... and from the global config
                   {"_cfg": "[core]\n\tautocrlf = true\n", "_at": hg})  # ~/.gitconfig, found through HOME when GIT_CONFIG_GLOBAL is unset
        if want[0] != 0:
            return False
        for env in callers:
            env = dict(env)
            at = env.pop("_at", gl)
            if "_cfg" in env:
                with open(at, "w") as fh:
                    fh.write(env.pop("_cfg"))
            same = r.run(sha, env=env)[:2] == want
            if os.path.exists(at):
                os.remove(at)
            if not same:
                return False
        return True
    return _rev(m, f, files={"b.txt": "x\ny\n"}, src=src)


def sc_rev_env_home(m):  # a HOME-dependent git shim must still run: HOME is in the materialisation environment
    saved, os.environ["HOME"] = os.environ.get("HOME"), "/home/x"
    try:
        return m._materialise_env().get("HOME") == "/home/x" and m._materialise_env("g", "i").get("HOME") == "/home/x"
    finally:
        if saved is None:
            del os.environ["HOME"]
        else:
            os.environ["HOME"] = saved


def sc_rev_sha256(m):  # a sha256 repository: the materialisation uses the repository's object format
    def f(r):
        rc, out, _ = r.run(r.commit("clean"))  # the clean verdict
        if not (rc == 0 and "ok (0 allowlisted" in out):
            return False
        r.put("a.md", LINE + "\n")
        rc, out, _ = r.run(r.commit("mention"))  # and the committed tree is the one read
        return rc == 1 and "new untagged browser mention: a.md:1" in out
    return _rev(m, f, files={"a.md": "ok\n"}, object_format="sha256")


def sc_rev_cwd_gone(m):  # the cwd was removed: exit 3, not a traceback read as a finding
    old, gone, err = os.getcwd(), tempfile.mkdtemp(), io.StringIO()
    os.chdir(gone)
    os.rmdir(gone)
    try:
        with contextlib.redirect_stderr(err):
            return m.run_rev("HEAD") == 3 and "error:" in err.getvalue()
    finally:
        os.chdir(old)


def sc_rev_signals(m):  # SIGTERM / SIGHUP while <sha>'s code runs: the temp dir is removed
    # The emptiness of TMPDIR is read as cleanup only when the child reached its target: <sha>'s tree was seen before the
    # signal and the child was still running when it was sent (PR-2a plan §4.5); a child that ended early is false.
    src = _src() + "\ndef main(argv):\n    import time\n    time.sleep(60)\n"
    def f(r):
        r.add_ratchet(src)
        sha, tmpd = r.commit(), r.sb.path("tmp")
        os.makedirs(tmpd)
        for sig in (signal.SIGTERM, signal.SIGHUP):
            p = subprocess.Popen(launch(r.sb, _text(m), sha), cwd=r.root, env=dict(r.sb.env, TMPDIR=tmpd),
                                 stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            seen = False
            for _ in range(600):
                if any(os.path.exists(os.path.join(tmpd, d, "tree", mod.RATCHET_REL)) for d in os.listdir(tmpd)):
                    seen = True
                    break
                if p.poll() is not None:
                    break
                time.sleep(0.05)
            running = p.poll() is None
            p.send_signal(sig)
            p.wait(timeout=60)
            if not (seen and running) or os.listdir(tmpd):
                return False
        return True
    return _rev(m, f, files={"a.md": "ok\n"}, ratchet=False)


REV_SCENARIOS = {
    "rev_tree": sc_rev_tree, "rev_classifier": sc_rev_classifier, "rev_selffiles": sc_rev_selffiles,
    "rev_no_ratchet": sc_rev_no_ratchet, "rev_error": sc_rev_error, "rev_symlink": sc_rev_symlink,
    "rev_interface": sc_rev_interface, "rev_where": sc_rev_where, "rev_attributes": sc_rev_attributes,
    "rev_replace": sc_rev_replace, "rev_showsig": sc_rev_showsig, "rev_pathspec_env": sc_rev_pathspec_env,
    "rev_cwd_gone": sc_rev_cwd_gone, "rev_signals": sc_rev_signals, "rev_graft": sc_rev_graft,
    "rev_orphan": sc_rev_orphan, "rev_materialise": sc_rev_materialise, "rev_sha256": sc_rev_sha256,
    "rev_env_home": sc_rev_env_home,
}

# (mutant name, ((source text, replacement), ...), scenarios that must go red)
REV_MUTANTS = [
    ("--rev: files read from disk, not <sha>'s tree", (("lambda _p: tdir", "lambda _p: os.getcwd()"),), ["rev_tree"]),
    ("--rev: running module's denied set in <sha>'s namespace", (('        ns["tracked_files"] = lambda _root: paths\n', '        ns["tracked_files"] = lambda _root: paths\n        ns["denied"] = denied\n'),), ["rev_classifier"]),
    ("--rev: running module's malformed set in <sha>'s namespace", (('        ns["tracked_files"] = lambda _root: paths\n', '        ns["tracked_files"] = lambda _root: paths\n        ns["malformed"] = malformed\n'),), ["rev_classifier"]),
    ("--rev: allowlist path of the running copy", (('        ns["tracked_files"] = lambda _root: paths\n', '        ns["tracked_files"] = lambda _root: paths\n        ns["DEFAULT_ALLOWLIST"] = DEFAULT_ALLOWLIST\n'),), ["rev_classifier"]),
    ("--rev: running module's SELF_FILES set in <sha>'s namespace", (('        ns["tracked_files"] = lambda _root: paths\n', '        ns["tracked_files"] = lambda _root: paths\n        ns["SELF_FILES"] = SELF_FILES\n'),), ["rev_selffiles"]),
    ("--rev: absent ratchet always exit 0", (("if ancestry == 1:", "if True:"),), ["rev_no_ratchet"]),
    ("--rev: absent ratchet always exit 1", (("if ancestry == 1:", "if False:"), ("if ancestry == 0:", "if True:")), ["rev_no_ratchet"]),
    ("--rev: exception from <sha>'s code propagates", (("except (Exception, SystemExit) as e:", "except KeyboardInterrupt as e:"),), ["rev_error", "rev_cwd_gone"]),
    ("--rev: ls-tree of the ratchet relative to the cwd", (('["ls-tree", "--full-tree", sha, "--", RATCHET_REL]', '["ls-tree", sha, "--", RATCHET_REL]'),), ["rev_where"]),
    ("--rev: path list relative to the cwd", (('"--name-only", "--full-tree", sha]', '"--name-only", sha]'),), ["rev_where"]),
    ("--rev: log pathspec relative to the cwd", (('":(top)" + RATCHET_REL', "RATCHET_REL"),), ["rev_where"]),
    ("--rev: checkout in the cwd's work tree", (('"--work-tree=" + tdir, ', ""),), ["rev_attributes", "rev_where"]),
    ("--rev: checkout with the repository's own git dir", (("_materialise_env(gdir, ", "_materialise_env(common, "),), ["rev_attributes"]),
    ("--rev: replace refs followed", (('GIT_NO_REPLACE_OBJECTS="1", ', ""),), ["rev_replace"]),
    ("--rev: grafts followed", (('GIT_NO_REPLACE_OBJECTS="1", GIT_GRAFT_FILE="/dev/null/grafts")', 'GIT_NO_REPLACE_OBJECTS="1")'),), ["rev_graft"]),
    ("--rev: an orphan reads as an exit 3", (("if rc == 1 and not out.strip():", "if False:"),), ["rev_orphan"]),
    ("--rev: an orphan is 'before the ratchet'", (("if rc == 1 and not out.strip():", "if False:"), ('        if rc:\n            raise _RevError("git merge-base %s refs', '        if False:\n            raise _RevError("git merge-base %s refs')), ["rev_orphan"]),
    ("--rev: the materialisation inherits the caller's environment", (('    env = {k: os.environ[k] for k in ("PATH", "HOME", "TMPDIR", "LANG", "LC_ALL", "LC_CTYPE") if k in os.environ}\n    env.update(GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_NOSYSTEM="1", GIT_ATTR_NOSYSTEM="1")\n', '    env = git_env()\n'),), ["rev_materialise"]),
    ("--rev: the caller's global config reaches the materialisation", (('GIT_CONFIG_GLOBAL="/dev/null", ', ""),), ["rev_materialise"]),
    ("--rev: the caller's global attributes reach the checkout", (('"-c", "core.attributesFile=/dev/null", ', ""),), ["rev_attributes"]),
    ("--rev: HOME not kept for the materialisation", (('"PATH", "HOME", "TMPDIR"', '"PATH", "TMPDIR"'),), ["rev_env_home"]),
    ("--rev: the materialisation's git dir in the default object format", (('"--template=", "--object-format=" + fmt, gdir]', '"--template=", gdir]'),), ["rev_sha256"]),
    ("--rev: gpg lines read as the commit id", (('"log", "--no-show-signature", ', '"log", '),), ["rev_showsig"]),
    ("--rev: pathspec variables inherited", (("if k not in _LOCAL_ENV and k not in PATHSPEC_VARS}", "if k not in _LOCAL_ENV}"),), ["rev_pathspec_env"]),
    ("--rev: no signal handlers", (("old[sig] = signal.signal(sig, _on_signal)", "old[sig] = signal.getsignal(sig)"),), ["rev_signals"]),
    ("--rev: no SIGHUP handler", (("(signal.SIGTERM, signal.SIGHUP):\n            old[sig]", "(signal.SIGTERM,):\n            old[sig]"),), ["rev_signals"]),
    ("--rev: any return value passed through", (("if type(rv) is int and rv in (0, 1):", "if type(rv) is int:"),), ["rev_error"]),
    ("--rev: checkout without symlinks", (('"-c", "core.attributesFile=/dev/null", "checkout-index"', '"-c", "core.symlinks=false", "checkout-index"'),), ["rev_symlink"]),
    ("--rev: a missing interface name is 'no ratchet'", (("if missing:", "if missing:\n            return 0"),), ["rev_interface"]),
]


class Rev(unittest.TestCase):
    def test_scenarios_hold(self):
        for name, fn in REV_SCENARIOS.items():
            with self.subTest(scenario=name):
                self.assertTrue(fn(mod))

    def test_mutants_are_caught(self):
        for name, old, must_fail in REV_MUTANTS:
            m = mutant_module(old)
            for sc in must_fail:
                with self.subTest(mutant=name, scenario=sc):
                    self.assertFalse(passes(REV_SCENARIOS[sc], m))

    def test_rev_combines_with_no_other_flag(self):
        for argv in (["--rev"], ["--rev", "x", "--prune"], ["--prune", "--rev", "x"], ["--rev", "x", "--add-new", "y"],
                     ["--add-new", "x", "--rev", "y"], ["--rev", "--prune"], ["--rev", "-x"]):
            with self.subTest(argv=argv), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(mod.main(argv), 2)

    def test_rev_interface_pinned(self):  # what `--rev` needs of <sha>'s module: a rename is red here first
        self.assertEqual(tuple(mod.INTERFACE), ("main", "repo_root_of", "tracked_files", "DEFAULT_ALLOWLIST"))
        for name in mod.INTERFACE:
            with self.subTest(name=name):
                self.assertTrue(hasattr(mod, name))
        self.assertTrue(all(callable(getattr(mod, n)) for n in mod.INTERFACE if n != "DEFAULT_ALLOWLIST"))

    def test_h10_one_launch_helper(self):  # PR-2a plan §6 H10: every `--rev` run goes through `launch`
        with open(os.path.abspath(__file__), encoding="utf-8") as f:
            text = f.read()
        self.assertEqual(text.count('["python3", ' + '"-I"'), 1)  # the helper's argv, nowhere else
        self.assertEqual(text.count('"-I", ' + '"-"'), 0)
        self.assertEqual(text.count("launch(" + "r.sb, _text(m), sha)"), 1)  # sc_rev_signals
        self.assertEqual(text.count("launch(" + "self.sb, _text(self.m), rev)"), 1)  # RevRepo.run

    def test_h10_launch_tree(self):  # the helper's tree: the ratchet at the path it returns, the live reader and pin beside it
        sb = iso.Sandbox(__file__)
        self.addCleanup(sb.close)
        argv = launch(sb, "ratchet text\n", "abc")
        path = argv[2]
        self.assertEqual((argv[0], argv[1:]), ("python3", ["-I", path, "--rev", "abc"]))  # not the helper's argv literal (H10 counts it)
        self.assertTrue(path.endswith(os.sep + mod.RATCHET_REL), path)
        tree = path[:-len(mod.RATCHET_REL)]
        self.assertEqual(os.path.dirname(tree.rstrip(os.sep)), sb.root)
        for rel, want in ((mod.RATCHET_REL, "ratchet text\n"), ("scripts/python_pin.py", READER_TEXT), (".tool-versions", PIN_TEXT)):
            with self.subTest(file=rel):
                with open(os.path.join(tree, rel), encoding="utf-8") as f:
                    self.assertEqual(f.read(), want)

    def test_h10_signal_case_needs_its_target(self):  # H10's control: a ratchet that exits at once makes the case false
        class ExitsAtOnce:
            SRC_TEXT = "import sys\nsys.exit(0)\n"
        self.assertFalse(sc_rev_signals(ExitsAtOnce))
        # HM6: the case as it was before PR-2a (signal, then read TMPDIR's emptiness as cleanup) passes that child:
        # the control above is what kills it.
        src = inspect.getsource(sc_rev_signals)
        old = "            if not (seen and running) or os.listdir(tmpd):"
        self.assertEqual(src.count(old), 1)
        ns = dict(globals())
        exec(compile(src.replace(old, "            if os.listdir(tmpd):"), __file__, "exec"), ns)
        self.assertTrue(ns["sc_rev_signals"](ExitsAtOnce), "HM6 survived H10's control")

    def test_rev_removes_its_temp_dir_on_every_exit(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        for src in (None, _src() + "\nthis is not python(\n", _src() + "\ndef main(argv):\n    return 2\n"):
            r = RevRepo(mod, files={"a.md": "ok\n"}, src=src)
            self.addCleanup(r.close)
            r.run(r.commit(), env={"TMPDIR": scratch.name})
            self.assertEqual(os.listdir(scratch.name), [])


if __name__ == "__main__":
    unittest.main()
