"""Isolation by construction for tests that run git, bash and gh (T4 of
docs/plans/2026-11-agent-neutral-git-guards-p1a.md). Not a suite member: test_githooks*.py
(P1a) and the merge-pr tests (P1b) load it by path.

A Sandbox owns one temp dir. Every process it starts gets:
  HOME                 a fresh dir inside the sandbox      XDG_CONFIG_HOME  its `.config`
  GIT_CONFIG_GLOBAL    /dev/null      GIT_CONFIG_NOSYSTEM  1
  GIT_ALLOW_PROTOCOL   file           (git refuses every other transport)
  every inherited GIT_* variable dropped; a fixed author / committer identity
  PATH                 the sandbox's stub dir first: stub `gh`, `ssh` (both fail, offline) and
                       `rustfmt` (RUSTFMT_STUB, the CLI shape of rustfmt 1.10.0; the stub's own
                       docstring says which parts the memo's §3.2 holds), and `python3` = the
                       running interpreter
Before a command runs in a repository, the sandbox checks it and REFUSES (raises IsolationError,
an AssertionError: the test fails, never skips) when its common dir equals the real repository's
-- the checkout holding the test file, `git rev-parse --path-format=absolute --git-common-dir`
computed with the GIT_* variables removed -- or lies outside the sandbox's temp dir. It checks
the cwd and every repository the command names besides: `git -C <dir>`, `--git-dir`, a GIT_DIR in
the call's env, and a local-path `git push` target.
"""
import os
import shutil
import subprocess
import sys
import tempfile


class IsolationError(AssertionError):
    """A repository the sandbox must not touch (the test fails, it does not skip)."""


# The caller's shell state reaches no sandboxed bash: a startup file (BASH_ENV, ENV), a trace fd whose unset closes it
# on bash 5 (BASH_XTRACEFD) or an exported function (BASH_FUNC_*). A test that wants one supplies its own.
SHELL_STATE = ("BASH_ENV", "ENV", "BASH_XTRACEFD")


def clean_env():
    """os.environ without any GIT_* variable and without the caller's shell state (SHELL_STATE, BASH_FUNC_*)."""
    return {k: v for k, v in os.environ.items()
            if not k.startswith(("GIT_", "BASH_FUNC_")) and k not in SHELL_STATE}


def common_dir(path, env):
    """Absolute, symlink-resolved common dir of the repository at `path`, or raise IsolationError."""
    p = subprocess.run(
        ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
        cwd=path, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True,
    )
    if p.returncode != 0 or not p.stdout.strip():
        raise IsolationError("cannot resolve the common dir of %r: %s" % (path, p.stderr.strip()))
    return os.path.realpath(p.stdout.strip())


def real_common_dir(anchor_file):
    """The common dir of the checkout that holds `anchor_file` (the test file), GIT_* removed."""
    return common_dir(os.path.dirname(os.path.abspath(anchor_file)), clean_env())


def assert_isolated(path, root, real_common, env):
    """Raise IsolationError unless the repository at `path` is a sandbox repository."""
    common = common_dir(path, env)
    if common == real_common:
        raise IsolationError("refusing the real repository (common dir %s)" % common)
    if os.path.commonpath([common, root]) != root:
        raise IsolationError("refusing %s: its common dir %s is outside the sandbox %s" % (path, common, root))


def named_repos(argv, cwd, env):
    """The repositories a git command names besides its cwd (absolute paths): -C <dir>, --git-dir,
    GIT_DIR, a local-path push target."""
    out = [env["GIT_DIR"]] if env.get("GIT_DIR") else []
    args = list(argv[1:]) if os.path.basename(argv[0]) == "git" else []
    while args and args[0].startswith("-"):
        a = args.pop(0)
        if a == "-C" and args:
            out.append(args.pop(0))
        elif a == "--git-dir" and args:
            out.append(args.pop(0))
        elif a.startswith("--git-dir="):
            out.append(a[len("--git-dir="):])
        elif a in ("-c", "--exec-path", "--namespace", "--work-tree") and args:
            args.pop(0)
    if args[:1] == ["push"]:
        rest = [a for a in args[1:] if not a.startswith("-")]
        target = rest[0][len("file://"):] if rest and rest[0].startswith("file://") else (rest[0] if rest else "")
        if target and os.path.isdir(os.path.join(cwd, target)):
            out.append(target)
    return [os.path.join(cwd, p) for p in out]


RUSTFMT_STUB = r'''
"""Stub rustfmt: the CLI shape of rustfmt 1.10.0, not its formatter.
Held in the memo's §3.2 (measured there): stdin in, formatted text out; --check on stdin prints a diff and
exits 0; --config-path <dir> reads the edition from <dir>/.rustfmt.toml; no config -> edition 2015, under
which `async fn` is a parse error (exit 1).
Measured with rustfmt 1.10.0-stable on 2026-11-28, not held in §3.2 (re-run, R=~/.cargo/bin/rustfmt; dir a
holds rustfmt.toml with edition = "2021", dir c holds .rustfmt.toml with edition = "2015"):
  printf 'async fn f() {}\n' | $R --config-path a                # exit 0: rustfmt.toml is read too
  printf 'async fn f() {}\n' | $R --config-path c --edition 2021 # exit 0: --edition overrides the config
  printf 'fn f() {\n    m!(z"x");\n}\n' | $R --edition 2021       # exit 1 (reserved prefix); --edition 2018: exit 0
  printf 'fn main() {\n' | $R --edition 2021                      # exit 1 (unclosed delimiter)
Parse model: unbalanced braces; `async fn` under 2015; a reserved prefix (`z"x"`) under 2021 (the model is for
the fixtures: string literals with inner words are outside it).
Formatting model: `){` -> `) {`, trailing whitespace removed. STUB_RUSTFMT_BROKEN=1 mimics a mise
shim in an untrusted checkout: every invocation prints a trust error and exits 1."""
import os, re, sys
if os.environ.get("STUB_RUSTFMT_BROKEN") == "1":
    sys.stderr.write("mise ERROR Config files are not trusted.\n")
    sys.exit(1)
args = sys.argv[1:]
if args == ["--version"]:
    print("rustfmt 1.10.0-stub")
    sys.exit(0)
check, edition, cfg = False, None, None
while args:
    a = args.pop(0)
    if a == "--check":
        check = True
    elif a == "--edition":
        edition = args.pop(0)
    elif a == "--config-path":
        cfg = args.pop(0)
    else:
        sys.stderr.write("stub rustfmt: unsupported argument %r\n" % a)
        sys.exit(2)
if edition is None:
    edition = "2015"
    if cfg is not None:
        cands = [cfg] if os.path.isfile(cfg) else [os.path.join(cfg, n) for n in (".rustfmt.toml", "rustfmt.toml")]
        for c in cands:
            if os.path.isfile(c):
                m = re.search(r'^\s*edition\s*=\s*"(\d+)"', open(c).read(), re.M)
                if m:
                    edition = m.group(1)
                break
text = sys.stdin.read()
err = None
if text.count("{") != text.count("}"):
    err = "error: this file contains an unclosed delimiter"
elif edition == "2015" and re.search(r"\basync\s+fn\b", text):
    err = "error: `async fn` is not permitted in Rust 2015"
elif int(edition) >= 2021 and re.search(r'(?<![\w"])(?!(?:r|b|br|c|cr)")[A-Za-z_]\w*"', text):
    err = "error: prefix is unknown"
if err:
    sys.stderr.write(err + "\n\n")  # like rustfmt's: a blank line ends the message
    sys.exit(1)
out = "".join(l.rstrip() + "\n" for l in text.replace("){", ") {").splitlines())
if check:
    if out != text:
        sys.stdout.write("Diff in <stdin>:1:\n-" + text + "+" + out)
    sys.exit(0)
sys.stdout.write(out)
'''

OFFLINE_STUB = "#!/bin/sh\necho \"$(basename \"$0\"): stub (tests are offline)\" >&2\nexit %d\n"


class Sandbox(object):
    """One temp dir, its stubs and its environment. Use as a context manager or call close()."""

    def __init__(self, anchor_file):
        self.real_common = real_common_dir(anchor_file)
        self.root = os.path.realpath(tempfile.mkdtemp(prefix="elidex-githooks-"))
        self.home = os.path.join(self.root, "home")
        self.bin = os.path.join(self.root, "stub-bin")
        os.makedirs(self.home)
        os.makedirs(self.bin)
        self.write_exe(os.path.join(self.bin, "gh"), OFFLINE_STUB % 1)
        self.write_exe(os.path.join(self.bin, "ssh"), OFFLINE_STUB % 255)
        stub = os.path.join(self.root, "rustfmt_stub.py")
        with open(stub, "w") as f:
            f.write(RUSTFMT_STUB)
        self.write_exe(os.path.join(self.bin, "rustfmt"), '#!/bin/sh\nexec "%s" "%s" "$@"\n' % (sys.executable, stub))
        os.symlink(sys.executable, os.path.join(self.bin, "python3"))
        env = clean_env()
        env.update({
            "HOME": self.home, "XDG_CONFIG_HOME": os.path.join(self.home, ".config"), "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_ALLOW_PROTOCOL": "file", "PATH": self.bin + os.pathsep + env.get("PATH", ""),
            "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.invalid",
            "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.invalid",
        })
        self.env = env
        self._checked = set()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def close(self):
        shutil.rmtree(self.root, ignore_errors=True)

    @staticmethod
    def write_exe(path, text):
        with open(path, "w") as f:
            f.write(text)
        os.chmod(path, 0o755)

    def path(self, *parts):
        return os.path.join(self.root, *parts)

    def check(self, repo):
        """Refuse a repository outside the sandbox or equal to the real one (IsolationError)."""
        key = os.path.realpath(repo)
        if key not in self._checked:
            assert_isolated(key, self.root, self.real_common, self.env)
            self._checked.add(key)

    def run(self, argv, cwd, input=None, env=None, repo=True):
        """Run argv in cwd under the sandbox env (+ `env`); cwd is checked first (repo=False: cwd must
        only lie inside the sandbox, for `git init` / `git clone`).
        Returns (returncode, stdout, stderr) as text."""
        if repo:
            self.check(cwd)
        elif os.path.commonpath([os.path.realpath(cwd), self.root]) != self.root:
            raise IsolationError("refusing to run in %s: outside the sandbox %s" % (cwd, self.root))
        full = dict(self.env)
        full.update(env or {})
        for named in named_repos(argv, cwd, full):
            self.check(named)
        p = subprocess.run(argv, cwd=cwd, env=full, input=input, stdout=subprocess.PIPE,
                           stderr=subprocess.PIPE, universal_newlines=True)
        return p.returncode, p.stdout, p.stderr

    def git(self, cwd, *args, **kw):
        """Run git in a checked repository; raise on a non-zero exit unless ok=False. Returns stdout."""
        ok = kw.pop("ok", True)
        rc, out, err = self.run(["git"] + list(args), cwd, **kw)
        if ok and rc != 0:
            raise RuntimeError("git %s failed (%d) in %s: %s" % (" ".join(args), rc, cwd, err))
        return out

    def init(self, path, bare=False, object_format=None):
        """`git init` a new repository inside the sandbox (in `object_format`, e.g. sha256, when given), then check it."""
        os.makedirs(path)
        self.run(["git", "init", "-q", "-b", "main"] + (["--bare"] if bare else []) + (["--object-format=" + object_format] if object_format else []), path, repo=False)
        self.check(path)
        return path
