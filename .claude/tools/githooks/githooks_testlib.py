"""Shared fixtures of the git-hook tests (not a suite member: the name does not match test_*.py; loaded by path like
isolated_git.py). Scratch (repository + bare remote + linked worktree, T4), Base.row (cases and one-line mutants, §4.6)
and the constants the test_githooks*.py files use.

Every case builds its own scratch repository, bare remote and linked worktree inside an isolated_git.Sandbox (T4) and
runs real `git push` / `git commit`. The in-tree scripts are committed as the scratch's origin/main (T5). Ref-rule and
commit-rule rows run the script under test as the hook directly; the shim rows install the shim. rustfmt is the
sandbox's stub (T3); the ratchet on the scratch's origin/main is STUB_RATCHET (records its argv, exits STUB_RATCHET_EXIT).
Beside it origin/main carries the pin file and the live reader (`pin_tree`), and `python3` in a child is the githooks fake
(PYTHON3_FAKE, first on the scratch's PATH) in front of the pin helper's fake on the pin (python-pin PR-2a plan §6).

A row is: cases (control = expected to pass, bad = expected to be rejected with the rule's tag in stderr) and mutants.
A mutant is a one-line text replacement in a copy of the script; the harness asserts the replaced text occurs exactly
once, runs the named case on the copy and asserts the case's verdict flips.
"""
import importlib.util
import json
import os
import re
import shlex
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TOP = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


iso = load(os.path.join(HERE, "isolated_git.py"), "isolated_git_under_test")
H = load(os.path.join(TOP, "scripts/python_pin_testing.py"), "python_pin_testing_for_githooks")
READER, PIN_FILE = "scripts/python_pin.py", ".tool-versions"
READER_TEXT, PIN_TEXT = read(os.path.join(TOP, READER)), read(os.path.join(TOP, PIN_FILE))
PIN = load(os.path.join(TOP, READER), "python_pin_for_githooks").parse_pin(PIN_TEXT)
PIN_DOTTED = "%d.%d.%d" % PIN
NAMES = ("pre-push", "pre-commit", "shim.sh", "install.sh")
SCRIPTS = {n: read(os.path.join(HERE, n)) for n in NAMES}
ISO_TEXT = read(os.path.join(HERE, "isolated_git.py"))
MISE_RUN = re.search(r"^\[tasks\.install-githooks\]\n(?:[^\[\n].*\n)*?run = '([^'\n]*)'$",
                     read(os.path.join(TOP, "mise.toml")), re.M).group(1)
GH = ".claude/tools/githooks/"
RATCHET = ".claude/tools/ecs_mission_ratchet.py"
ALLOW = ".claude/tools/ecs-mission-allowlist.tsv"
LINE = "matches Chro" "me here"  # in two pieces: the ratchet scans this file
PATHSPEC_VARS = ("GIT_LITERAL_PATHSPECS", "GIT_GLOB_PATHSPECS", "GIT_NOGLOB_PATHSPECS", "GIT_ICASE_PATHSPECS")
STUB_RATCHET = (
    "import os, sys\n"
    "log = os.environ.get('STUB_RATCHET_LOG')\n"
    "if log:\n"
    "    with open(log, 'a') as f:\n"
    "        f.write(' '.join(sys.argv[1:]) + '\\n')\n"
    "sys.exit(int(os.environ.get('STUB_RATCHET_EXIT', '0')))\n"
)
# The githooks fake `python3` (PR-2a plan §6): appends [argv[0]] + argv to its log, writes the second `python3` of H11
# into cfg["second"] while it runs the reader, then execs the helper's fake by its link's path, the argv unchanged.
PYTHON3_FAKE = r'''import json
import os
import sys

here = os.path.dirname(os.path.abspath(sys.argv[0]))
with open(os.path.join(here, "githooks_python3.json")) as f:
    cfg = json.load(f)
argv = sys.argv[1:]
with open(os.path.join(here, "githooks_python3.log"), "a") as f:
    f.write(json.dumps([sys.argv[0]] + argv) + "\n")
if cfg.get("second") and any(a.endswith("python_pin.py") for a in argv):
    second = os.path.join(cfg["second"], "python3")
    with open(second, "w") as f:
        f.write('#!/bin/sh\necho "$0 $*" >> "%s"\nexit 1\n' % os.path.join(cfg["second"], "second.log"))
    os.chmod(second, 0o755)
os.execv(cfg["helper"], [cfg["helper"]] + argv)
'''
# The external commands the pre-push hook runs, beside its text (H3's sandbox bin with no python3 links exactly these).
HOOK_EXTERNALS = ("git", "sh", "bash", "mktemp", "mkdir", "rm")
REJECT_ALL = 'echo "elidex pre-push [test]: this copy rejects everything" >&2\nexit 1\n'
GOOD, BAD, UNPARSABLE = "fn main() {}\n", "fn main(){}\n", "fn main() {\n"
EDITION_2018_ONLY = 'fn f() {\n    m!(z"x");\n}\n'


def mutate(text, old, new):
    n = text.count(old)
    if n != 1:
        raise AssertionError("mutant anchor occurs %d times (must be exactly once): %r" % (n, old))
    return text.replace(old, new)


class Scratch(object):
    """repo (main worktree, branch main) + remote.git (bare) + wt (linked worktree, branch wtb).
    origin/main = base0 (README only) + one commit holding `files` (default: the in-tree scripts,
    the stub ratchet, .rustfmt.toml edition 2021, src/a.rs formatted)."""

    def __init__(self, sb, name, files=None):
        self.sb = sb
        self.root = sb.path(name)
        os.makedirs(self.root)
        self.remote = sb.init(os.path.join(self.root, "remote.git"), bare=True)
        self.repo = sb.init(os.path.join(self.root, "repo"))
        self.hooks = os.path.join(self.repo, ".git", "hooks")
        self.log = os.path.join(self.root, "ratchet.log")
        self.tmpd = os.path.join(self.root, "tmp")  # the children's TMPDIR: the hook's temporary copy lives here (H9)
        os.makedirs(self.tmpd)
        self.helper = os.path.join(self.root, "helper-python3")  # off PATH
        H.write_fake_python3(self.helper, PIN_DOTTED)
        self.pyfake = os.path.join(self.root, "githooks-python3")
        self.python3_fake()
        self.path = self.pyfake + os.pathsep + sb.env["PATH"]
        pin_tree = H.pin_tree(os.path.join(self.root, "pin-tree"), READER_TEXT, PIN_TEXT)
        pinned = {READER: read(pin_tree), PIN_FILE: read(os.path.join(os.path.dirname(os.path.dirname(pin_tree)), PIN_FILE))}
        self.git(self.repo, "config", "extensions.worktreeConfig", "true")
        self.base0 = self.commit(self.repo, "base0", {"README": "scratch\n"}, rev=True)
        tree = {GH + n: SCRIPTS[n] for n in NAMES}
        tree.update({RATCHET: STUB_RATCHET, ".rustfmt.toml": 'edition = "2021"\n', "src/a.rs": GOOD})
        tree.update(pinned)
        tree.update(files or {})
        self.commit(self.repo, "main", {path: text for path, text in tree.items() if text is not None})
        self.git(self.repo, "remote", "add", "origin", self.remote)
        self.git(self.repo, "push", "-q", "origin", "main")
        self.wt = os.path.join(self.root, "wt")
        self.git(self.repo, "worktree", "add", "-q", "-b", "wtb", self.wt)
        sb.check(self.wt)

    def git(self, cwd, *args, **kw):
        return self.sb.git(cwd, *args, **kw).strip()

    def python3_fake(self, second=None):
        """(Re)write the githooks fake in self.pyfake; `second`: the directory H11's second `python3` goes to."""
        os.makedirs(self.pyfake, exist_ok=True)
        with open(os.path.join(self.pyfake, "githooks_python3.json"), "w") as f:
            json.dump({"helper": os.path.join(self.helper, "python3"), "second": second}, f)
        iso.Sandbox.write_exe(os.path.join(self.pyfake, "python3"), "#!%s\n%s" % (sys.executable, PYTHON3_FAKE))

    def py_log(self):
        """The githooks fake's log entries, [argv[0]] + argv each, in order (and clear it)."""
        p = os.path.join(self.pyfake, "githooks_python3.log")
        if not os.path.exists(p):
            return []
        with open(p) as f:
            out = [json.loads(line) for line in f if line.strip()]
        os.remove(p)
        return out

    def tmp_left(self):
        """What the hook left under the children's TMPDIR (H9: nothing)."""
        return os.listdir(self.tmpd)

    def isolated(self, path_head=()):
        """The env of a child that can reach the refusal (I7): the helper's MISE_* isolation, a fake `mise` (answers `[]`)
        and, after it, a sentinel `mise` where the user's would be. Returns (env, check), check() -> [problem]."""
        for k in [k for k in self.sb.env if k.startswith("MISE_")]:
            del self.sb.env[k]
        root = os.path.join(self.root, "mise-iso")
        fake, sentinel = os.path.join(self.root, "fake-mise"), os.path.join(self.root, "sentinel")
        H.write_fake_mise(fake, {"*": {"rc": 0, "stdout": "[]"}})
        H.write_sentinel(sentinel, ("mise",))
        env = {k: v for k, v in H.isolated_mise_env(root, fake_mise=fake).items() if k.startswith("MISE_")}
        env["PATH"] = os.pathsep.join(list(path_head) + [self.pyfake, fake, sentinel, self.sb.env["PATH"]])

        def check():
            calls = H.read_calls(fake)
            return failed(("the refusal never asked the fake mise", calls),
                          ("a child reached the sentinel mise: %r" % H.read_sentinel(sentinel), not H.read_sentinel(sentinel)),
                          ("a mise call was not isolated", all(not H.isolation_problems(c["environ"], root) for c in calls)))
        return env, check

    def write(self, cwd, files):
        for path, text in files.items():
            full = os.path.join(cwd, path)
            os.makedirs(os.path.dirname(full) or ".", exist_ok=True)
            with open(full, "w") as f:
                f.write(text)

    def commit(self, cwd, msg, files=None, *flags, **kw):
        """Commit (with `files` written and staged); returns the new sha only with rev=True."""
        if files:
            self.write(cwd, files)
            self.git(cwd, "add", "-A")
        self.git(cwd, "commit", "-q", "--allow-empty", "-m", msg, *flags)
        return self.git(cwd, "rev-parse", "HEAD") if kw.get("rev") else None

    def under_test(self, hook, text):
        path = os.path.join(self.root, "under-test", hook)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        iso.Sandbox.write_exe(path, text)
        return path

    def run_hook(self, path, zeros=40, env=None, bash=False):
        """Run the executable hook at `path` directly (bash=True: as `bash <path>`) with one new-ref line for the worktree's HEAD."""
        line = "refs/heads/wtb %s refs/heads/wtb %s\n" % (self.git(self.wt, "rev-parse", "HEAD"), "0" * zeros)
        return self.run((["bash"] if bash else []) + [path, "origin", self.remote], input=line, env=env)

    def force_back(self, ref):
        """Two commits, push `ref`, move the branch back one commit, force-push it: the push result."""
        self.commit(self.wt, "c1")
        self.commit(self.wt, "c2")
        rc, err = self.push(ref)
        if rc != 0:
            raise AssertionError("setup push of %s failed: %s" % (ref, err))
        self.git(self.wt, "reset", "-q", "--hard", "HEAD~1")
        return self.push("+" + ref)

    def direct(self, hook, text):
        """Install the script under test as the hook, run with bash (T5)."""
        path = self.under_test(hook, text)
        iso.Sandbox.write_exe(os.path.join(self.hooks, hook), '#!/bin/sh\nexec bash "%s" "$@"\n' % path)

    def env(self, extra=None):
        e = {"STUB_RATCHET_LOG": self.log, "PATH": self.path, "TMPDIR": self.tmpd}
        e.update(extra or {})
        return e

    def run(self, argv, cwd=None, input=None, env=None):
        rc, _, err = self.sb.run(argv, cwd or self.wt, input=input, env=self.env(env))
        return rc, err

    def push(self, *args, **kw):
        return self.run(["git", "push", "-q", "origin"] + list(args), **kw)

    def commit_rc(self, *args, **kw):
        return self.run(["git", "commit", "-q", "-m", "x"] + list(args), **kw)

    def installer(self, text=None, args=(), cwd=None):
        return self.run(["bash", "-c", text or SCRIPTS["install.sh"], "install.sh"] + list(args), cwd or self.repo)

    def remote_sha(self, ref):
        return self.git(self.remote, "rev-parse", "-q", "--verify", ref, ok=False) or None

    def calls(self):
        if not os.path.exists(self.log):
            return []
        with open(self.log) as f:
            lines = f.read().splitlines()
        os.remove(self.log)
        return lines

    def fake(self, name, body):
        d = os.path.join(self.root, "fake-" + name)
        os.makedirs(d)
        iso.Sandbox.write_exe(os.path.join(d, name), body)
        return {"PATH": d + os.pathsep + self.path}

    def fake_git(self, sub, path=None):
        """A fake `git` failing `git <sub>` (with `path`: only `git <sub> blob <commit>:<path>`)."""
        real = shutil.which("git", path=self.sb.env["PATH"])
        cond = '[ "$1" = %s ]' % sub + (' && case "$3" in *:%s) true ;; *) false ;; esac' % path if path else "")
        return self.fake("git", '#!/bin/sh\n%s && { echo "fake git: %s fails" >&2; exit 128; }\nexec "%s" "$@"\n'
                         % (cond, sub, real))

    def restricted_bin(self, omit=(), bash=None):
        """A bin holding links to HOOK_EXTERNALS only, each to what the sandbox's PATH resolves it to (no python3); `omit`:
        names left out; `bash`: the bash the link `bash` names instead."""
        d = os.path.join(self.root, "restricted-bin")
        os.makedirs(d)
        for name in HOOK_EXTERNALS:
            if name not in omit:
                target = bash if name == "bash" and bash else shutil.which(name, path=self.sb.env["PATH"])
                os.symlink(target, os.path.join(d, name))
        return d

    def hook_files(self):
        """Snapshot of the hooks dir: name -> (bytes, mode, mtime_ns)."""
        out = {}
        for n in sorted(os.listdir(self.hooks)):
            p = os.path.join(self.hooks, n)
            st = os.stat(p)
            with open(p, "rb") as f:
                out[n] = (f.read(), st.st_mode, st.st_mtime_ns)
        return out


ASSIGN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=")
HOOK_TEXT_RULE = "the PR-2a plan's §4.2 constraint on the hook's text ('The hook's text')"


def _dollar_quote(text):
    """Whether `text` holds bash's $'...' form outside quotes."""
    sq = dq = esc = False
    for i, c in enumerate(text):
        if esc:
            esc = False
        elif sq:
            sq = c != "'"
        elif c == "\\":
            esc = True
        elif dq:
            dq = c != '"'
        elif c == "'":
            sq = True
        elif c == '"':
            dq = True
        elif c == "$" and text[i + 1:i + 2] == "'":
            return True
    return False


def xtrace_problems(err, nonce, py, logged, restart):
    """H11's xtrace check (PR-2a plan §6): [(key, message)] for bash's trace in `err` (PS4 '+<nonce> '); empty = pass.
    py: the absolute path of python3 resolved before the push; logged: the githooks fake's entries ([argv[0]] + argv);
    restart: the words the hook's restart passes after `-p` (the traced file <T> and the hook's two arguments)."""
    mark = re.compile(r"\++" + re.escape(nonce) + " ")
    lines = err.split("\n")
    out, cmds, i = [], [], 0
    while i < len(lines):
        m = mark.search(lines[i])
        i += 1
        if not m:
            continue
        text = lines[i - 1][m.end():]
        words = None
        while True:
            if _dollar_quote(text):
                out.append(("dollar-quote", "a $'...' word in the trace %r: %s" % (text, HOOK_TEXT_RULE)))
                break
            try:
                words = shlex.split(text)
                break
            except ValueError:
                if i < len(lines) and not mark.search(lines[i]):
                    text += "\n" + lines[i]
                    i += 1
                    continue
                if "python3" in text:
                    out.append(("unsplit", "a trace line naming python3 does not split: %r" % text))
                break
        if words is None:
            continue
        if any(ord(c) < 32 or ord(c) == 127 for w in words for c in w):
            out.append(("control", "a traced word holds a newline or other control character in %r: %s" % (text, HOOK_TEXT_RULE)))
            continue
        lead = 0
        while lead < len(words) and ASSIGN.match(words[lead]):
            lead += 1
        cmds.append((lead, [w.split("=", 1)[1] if ASSIGN.match(w) else w for w in words]))
    probe = [v for _, v in cmds if v == ["command", "-v", "python3"]]
    if len(probe) != 1:
        out.append(("a", "(a): %d traced commands are `command -v python3`, not exactly one" % len(probe)))
    for _, v in cmds:
        if v != ["command", "-v", "python3"]:
            for w in v:
                if os.path.basename(w) == "python3" and w != py:
                    out.append(("b", "(b): the traced word %r is not %s, in %r: %s" % (w, py, v, HOOK_TEXT_RULE)))
    runs = [v[lead:] for lead, v in cmds if v[lead:lead + 1] == [py]]
    if not runs or runs != logged:
        out.append(("c", "(c): the traced runs of %s %r are not the fake's log %r" % (py, runs, logged)))
    if ["exit", "0"] not in [v for _, v in cmds]:
        out.append(("d", "(d): the trace holds no `exit 0`"))
    # (e): the restart (step 0), traced as `builtin exec <bash> -p <T> <remote> <url>`, once, before (a)'s command.
    starts = [(n, v[i + 3:]) for n, (_, v) in enumerate(cmds) for i in range(len(v) - 2)
              if v[i] == "exec" and v[i + 1].startswith("/") and v[i + 2] == "-p"]
    first = next((n for n, (_, v) in enumerate(cmds) if v == ["command", "-v", "python3"]), None)
    if len(starts) != 1:
        out.append(("e", "(e): %d traced commands hold `exec <absolute path> -p`, not exactly one (the hook's restart)" % len(starts)))
    elif starts[0][1] != list(restart) or first is None or starts[0][0] > first:
        out.append(("e", "(e): the restart passes %r, not %r, or is not traced before `command -v python3`" % (starts[0][1], list(restart))))
    return out


def failed(*checks):
    """The messages of the (message, condition) pairs whose condition is false."""
    return [msg for msg, cond in checks if not cond]


def ok(result, expect):
    """result: (rc, stderr) or (rc, stderr, extra). extra lists the case's own side conditions that
    failed; non-empty means the verdict was not reached (a control and a bad case both fail).
    expect None: passed (rc 0). expect a tag: rejected (rc != 0) with the tag in stderr."""
    rc, err = result[:2]
    if len(result) > 2 and result[2]:
        return False
    return rc == 0 if expect is None else (rc != 0 and expect in err)


def describe(result):
    extra = result[2] if len(result) > 2 else []
    return "rc=%d%s\n%s" % (result[0], "".join("; " + m for m in extra), result[1])


class Base(object):  # a mixin: each member file defines its own `Base(lib.Base, unittest.TestCase)`
    def setUp(self):
        self.sb = iso.Sandbox(__file__)
        self.addCleanup(self.sb.close)
        self.n = 0

    def scratch(self, files=None):
        self.n += 1
        return Scratch(self.sb, "s%d" % self.n, files)

    def row(self, text, cases, mutants, materialise=None):
        """text: the text under test. cases: name -> (fn(subject) -> (rc, stderr[, extra]), expect).
        mutants: (old, new, case name or tuple of names); each is a one-line replacement in `text`.
        subject = materialise(text) when given (else the text itself)."""
        make = materialise or (lambda t: t)
        for name, (fn, expect) in sorted(cases.items()):
            res = fn(make(text))
            self.assertTrue(ok(res, expect), "%s: expected %s, got %s" % (name, expect or "pass", describe(res)))
        for old, new, names in mutants:
            mutant = mutate(text, old, new)
            for name in (names,) if isinstance(names, str) else names:
                fn, expect = cases[name]
                res = fn(make(mutant))
                self.assertFalse(ok(res, expect), "mutant %r survived case %s (%s)" % (new, name, describe(res)))
