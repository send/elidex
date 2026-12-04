#!/usr/bin/env python3
"""Whole-tree ratchet for the ECS-mission browser-mention rule (CI `tools` job).

The classifier below (BROWSER, GENERIC, TAG, TOOL_NAMES, UA_STRIP, is_browser_hit,
line_denied) mirrors ~/.claude/hooks/ecs-mission-guard.py in behaviour (same patterns and branches;
the text need not be identical). The two change together;
test_ecs_mission_ratchet.py compares them when the hook file is present.

The hook only sees Write/Edit tool calls. This ratchet reads every tracked file and
compares the lines the classifier denies against `ecs-mission-allowlist.tsv`
(one row per occurrence). The allowlist only shrinks (PM 433), with two command-only exceptions (PM 855, 857): rows are appended only through `--add-new`, which itself refuses lines the base classifier already denies; existing rows may move to a heavier class (T/D) only through `--relabel`, which keeps the row count. Both take a class T or D and a slot; the PR body lists the rows and the command. Every other row change is a deletion.
The lexical classifier is a floor, not the population (a paraphrase, or a phrase split across lines, is not caught); the population is covered by the recurring ledger slot `#11-ecs-mission-concept-sweep`.
Not scanned: the allowlist (its rows would each be a hit for themselves) and SELF_FILES (this
module, its test, its fixtures), which hold the classifier's vocabulary and deny examples by
construction (class N); scanning them would make every fixture edit an allowlist addition.
Every other tracked file is scanned unless it is binary by git's own rule (a NUL byte in the first
8000 bytes); bytes that are not UTF-8 are decoded with U+FFFD replacement, so an encoding slip does
not exempt a file. A binary without such a NUL is read as text and can produce a hit. A tracked
path that is not a readable regular file in the working tree (deleted, a dangling or directory
symlink, a gitlink) is skipped: there is no content to classify.
Line unit: rows are keyed and numbered by '\n'-separated lines (as git and editors count), and a
line is a hit when any of its str.splitlines() segments is denied, which is the unit the hook
classifies (so a tag behind a CR, form feed or U+2028 does not cover a mention in another segment).
Edits that narrow what the ratchet catches (adding an allowlist row, moving a row's class to a
lighter one or dropping / misdirecting a T/D row's slot, adding a path to SELF_FILES, narrowing the
classifier) are invisible to it; elidex-review
axes.md Axis 2 sub-check 2d (authority source) grades them.
Slot ids are checked for shape only (`#11-<kebab>`); that each one exists in the defer ledger is
checked by the PM's periodic ledger check, not here (an in-repo registry would duplicate the ledger).

`--rev <sha>` (check only; combines with no other flag) judges `<sha>`'s tree instead of the working tree, and
every verdict input comes from `<sha>`: the running copy only materialises `<sha>`'s tree in a temp dir (a
checkout's worth, symlinks as symlinks, made through a temp bare git dir that borrows the repository's objects and runs
in an allowlisted environment (`_materialise_env`) and in the repository's own object format: of the caller's
environment only PATH, HOME, TMPDIR and the locale pass; the global and system config and attributes, the attribute
source and every other GIT_* variable are blocked), loads `<sha>`'s own copy of this module from there, overrides exactly two
locators in it (`repo_root_of`, `tracked_files`) and runs its `main([])`. So `<sha>`'s classifier, `SELF_FILES` and
allowlist decide, and nothing is read relative to `__file__` (the pre-push hook launches a temporary copy). Exit 0 ok, or no
ratchet at `<sha>` because it was cut before the ratchet reached refs/remotes/origin/main; 1 findings, or the branch
deleted the ratchet, or `<sha>` has no ratchet and shares no history with origin/main; 2 usage; 3 error (materialising, loading, a missing interface name, any exception or a return
value other than 0 / 1 from `<sha>`'s code). The temp dir is removed on every exit, SIGTERM and SIGHUP included, on the main thread (the hook's case).

Usage: python3 .claude/tools/ecs_mission_ratchet.py [--prune | --add-new <spec.tsv> | --relabel <spec.tsv> | --rev <sha>]
The base of --add-new is always origin/main (not choosable from the command line); its sha is printed.
"""
import collections
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import traceback

BROWSER = re.compile(
    r"(?<![A-Za-z0-9_])(Chromium|Chrome|Blink|V8|Firefox|Gecko|SpiderMonkey|Safari|WebKit|JSC|JavaScriptCore|Servo|Ladybird)(?![A-Za-z0-9_])",
    re.I)
GENERIC = re.compile(
    r"(?<![A-Za-z0-9_])(?:all browsers|every browser|browsers do|major browsers|other engines|production[- ]engine|like browsers|browser behaviou?r|real browsers|browsers? (?:accept|reject)s?)(?![A-Za-z0-9_])",
    re.I)
TAG = re.compile(r"\[(?:spec|evidence|compat|contrast|history)\]", re.I)
TOOL_NAMES = ("mcp__claude-in-chrome", "claude-in-chrome", "Claude-in-Chrome", "ChromeDriver", "chromedriver")
# UA strings are stripped from a line (like TOOL_NAMES) before it is checked; the rest is still checked:
# a quoted value starting with Mozilla/5.0, an unquoted Mozilla/5.0 plus its run of UA tokens, and the
# header name User-Agent plus a following ":" and UA-token run. Anything not recognised stays and is checked.
_UA_TOK = r"(?:[A-Za-z][A-Za-z0-9_.+-]*/[0-9][A-Za-z0-9_.+-]*|\([^()]*\))"
_UA_RUN = r"(?:\s+" + _UA_TOK + r")*"
UA_STRIP = (
    re.compile(r"([\"'`])\s*Mozilla/5\.0.*?\1"),
    re.compile(r"Mozilla/5\.0" + _UA_RUN),
    re.compile(r"User-Agent(?:\s*:\s*" + _UA_TOK + _UA_RUN + r")?", re.I),
)

CLASSES = "SECTDN"
LIGHT = ("S", "E", "C", "N")  # the classes --relabel may move to T/D (a tuple: exact membership, not substring)
ADD_CLASSES = ("T", "D")  # the only classes --add-new may append (a tuple: "" or "TD" is not a member)
SLOT = re.compile(r"^#11-[a-z0-9]+(?:-[a-z0-9]+)*$")
DEFAULT_ALLOWLIST = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ecs-mission-allowlist.tsv")
SELF_FILES = tuple(".claude/tools/" + n for n in (
    "ecs_mission_ratchet.py", "test_ecs_mission_ratchet.py", "ecs_mission_fixtures.json"))

REMEDY = (
    "Tag the line per CLAUDE.md 至上命題 bullet 3 ([spec] / [evidence] / [compat] / [contrast] / [history]), "
    "or rewrite it without the engine name. Adding an allowlist row is not a remedy: the allowlist only shrinks. "
    "Inside /// and //! doc comments write the tag as a code span (`[evidence]`): rustdoc reads a bare [evidence] "
    "as an intra-doc link and -D warnings fails."
)


def is_browser_hit(m, line):
    """Apply the N-class exceptions to one BROWSER match."""
    w = m.group(0)
    s, e = m.span()
    low = w.lower()
    nxt = line[e:e + 1]
    prev = line[s - 1:s] if s else ""
    if low == "chrome":
        if w in ("Chrome", "CHROME"):
            return True
        return nxt == "/"  # lowercase: only chrome/<ver>; the boundary rejects a following letter/digit/_
    if low == "blink":
        return w != "blink"
    if low == "webkit":
        if prev == "-" and nxt == "-":
            return False
        if w == "webkit" or w == "Webkit":
            return prev != "-"  # -webkit-* vendor prefix (a following "_" is rejected by the boundary)
        return True
    return True


def line_denied(line):
    """Return 'deny' | 'tagged' | None."""
    clean = line
    for rx in UA_STRIP:
        clean = rx.sub(" ", clean)
    for t in TOOL_NAMES:
        clean = clean.replace(t, " ")
    if not (any(is_browser_hit(m, clean) for m in BROWSER.finditer(clean)) or GENERIC.search(clean)):
        return None
    if TAG.search(clean):
        return "tagged"
    return "deny"


def normalise(line):
    return " ".join(line.split())


def denied(line):
    """A '\n'-line is a hit when any splitlines() segment (the hook's unit) is denied."""
    return any(line_denied(seg) == "deny" for seg in line.splitlines())


_LOCAL_ENV = None
PATHSPEC_VARS = ("GIT_LITERAL_PATHSPECS", "GIT_GLOB_PATHSPECS", "GIT_NOGLOB_PATHSPECS", "GIT_ICASE_PATHSPECS")


def git_env():
    """os.environ minus git's repository-locating variables (`git rev-parse --local-env-vars`),
    so a hook's GIT_DIR / GIT_INDEX_FILE cannot redirect the ratchet to another repo or index, and
    minus the pathspec-magic variables, which change what a pathspec matches (or make ls-tree refuse it)."""
    global _LOCAL_ENV
    if _LOCAL_ENV is None:
        clean = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        _LOCAL_ENV = set(subprocess.run(["git", "rev-parse", "--local-env-vars"], check=True,
                                        capture_output=True, text=True, env=clean).stdout.split())
    return {k: v for k, v in os.environ.items() if k not in _LOCAL_ENV and k not in PATHSPEC_VARS}


def _materialise_env(gdir=None, index=None):
    """The environment of `--rev`'s three materialisation commands (git init --bare, read-tree, checkout-index) and of
    nothing else: an allowlist, not git_env() minus a list. From the caller it keeps PATH, HOME, TMPDIR and the locale
    variables (HOME so that a git reached through a HOME-dependent shim, asdf / mise style, still runs). The caller's
    global config and attributes stay out through `GIT_CONFIG_GLOBAL=/dev/null` and, in checkout-index,
    `-c core.attributesFile=/dev/null` (HOME makes ~/.gitconfig and the default XDG files findable, so these two are
    what block them); GIT_CONFIG_NOSYSTEM / GIT_ATTR_NOSYSTEM keep the system files out where the sandbox cannot."""
    env = {k: os.environ[k] for k in ("PATH", "HOME", "TMPDIR", "LANG", "LC_ALL", "LC_CTYPE") if k in os.environ}
    env.update(GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_NOSYSTEM="1", GIT_ATTR_NOSYSTEM="1")
    if gdir is not None:
        env["GIT_DIR"] = gdir
    if index is not None:
        env["GIT_INDEX_FILE"] = index
    return env


def _rev_git(args, cwd, env=None):
    """git with `env` (default git_env()): (returncode, stdout bytes, stderr text)."""
    p = subprocess.run(["git"] + args, cwd=cwd, capture_output=True, env=env if env is not None else git_env())
    return p.returncode, p.stdout, p.stderr.decode("utf-8", "replace")


def _git(args, cwd):
    rc, out, err = _rev_git(args, cwd)
    if rc:
        raise subprocess.CalledProcessError(rc, ["git"] + args, out, err.encode("utf-8", "replace"))
    return out


def tracked_files(repo_root):
    out = _git(["ls-files", "-z"], repo_root)
    return sorted(p.decode("utf-8", "surrogateescape") for p in out.split(b"\0") if p)


def iter_texts(repo_root, exclude=()):
    """Yield (path, text) for every tracked regular file without a NUL in its first 8000 bytes."""
    for path in tracked_files(repo_root):
        if path in exclude:
            continue
        full = os.path.join(repo_root, path)
        try:
            if not os.path.isfile(full):
                continue
            with open(full, "rb") as f:
                raw = f.read()
        except OSError:
            continue
        if b"\0" in raw[:8000]:
            continue
        text = raw.decode("utf-8", "replace")
        yield path, text


def scan(repo_root, exclude=()):
    hits = []
    for path, text in iter_texts(repo_root, exclude):
        for i, line in enumerate(text.split("\n"), 1):
            if denied(line):
                hits.append((path, i, normalise(line)))
    return hits


def _rel(repo_root, p):
    """Repo-relative path of p; the directory is resolved (symlinked checkout), the file name is not
    (a tracked symlink is listed by git under its own name)."""
    full = os.path.join(os.path.realpath(os.path.dirname(os.path.abspath(p))), os.path.basename(p))
    return os.path.relpath(full, os.path.realpath(repo_root)).replace(os.sep, "/")


def parse_tsv(text):
    """-> list of (lineno, fields) for every non-comment non-blank line (1-based, '\n'-numbered)."""
    return [(i, raw.split("\t")) for i, raw in enumerate(text.split("\n"), 1)
            if not raw.startswith("#") and raw.strip()]


def read_allowlist(path):
    try:
        with open(path, encoding="utf-8") as f:
            return parse_tsv(f.read())
    except FileNotFoundError:
        return []


def write_allowlist(path, comment_lines, rows):
    """The one allowlist writer: comment lines, then rows (field lists) stably sorted by (path, text)."""
    body = ["\t".join(r) for r in sorted(rows, key=lambda r: (r[2], r[3]))]
    with open(path, "w", encoding="utf-8") as f:
        f.write("\n".join(list(comment_lines) + body) + "\n")


def _comments(path):
    with open(path, encoding="utf-8") as f:
        return [l for l in f.read().split("\n") if l.startswith("#")]


def _shape_errs(rows):
    """The column-count errors of `malformed`: a writer refuses to rewrite an allowlist that has any."""
    return ["allowlist line %d: malformed row (need 4 TAB-separated columns, got %d)" % (n, len(f))
            for n, f in rows if len(f) != 4]


def malformed(rows):
    errs = _shape_errs(rows)
    prev = None
    for n, f in rows:
        if len(f) != 4:
            continue
        cls, slot, path, text = f
        if cls not in list(CLASSES):
            errs.append("allowlist line %d: unknown class %r (expected one of %s)" % (n, cls, ",".join(CLASSES)))
        if cls in ("T", "D") and slot == "-":
            errs.append("allowlist line %d: class %s row must carry a slot" % (n, cls))
        elif slot != "-" and not SLOT.match(slot):
            errs.append("allowlist line %d: bad slot shape %r (expected '-' or '#11-<kebab>')" % (n, slot))
        if not path:
            errs.append("allowlist line %d: empty path" % n)
        if not text:
            errs.append("allowlist line %d: empty text" % n)
        elif text != normalise(text) or not denied(text):
            errs.append("allowlist line %d: text is not a normalised deny line under the classifier" % n)
        key = (path, text)
        if prev is not None and key < prev:
            errs.append("allowlist line %d: rows must be sorted by (path, text)" % n)
        prev = key
    return errs


def _diff(repo_root, allowlist_path):
    hits = scan(repo_root, exclude=SELF_FILES + (_rel(repo_root, allowlist_path),))
    rows = read_allowlist(allowlist_path)
    tree = collections.defaultdict(list)
    for p, ln, t in hits:
        tree[(p, t)].append(ln)
    al = collections.defaultdict(list)
    for n, f in rows:
        if len(f) == 4:
            al[(f[2], f[3])].append(n)
    new = []
    stale = []
    for key in sorted(set(tree) | set(al)):
        t, a = tree.get(key, []), al.get(key, [])
        if len(t) > len(a):
            new.extend((key[0], ln, key[1]) for ln in t[len(a):])
        elif len(a) > len(t):
            stale.extend((n, key) for n in a[len(t):])
    return rows, new, stale


def check(repo_root, allowlist_path):
    return errors(*_diff(repo_root, allowlist_path))


def errors(rows, new, stale):
    errs = malformed(rows)
    for p, ln, t in new:
        errs.append("new untagged browser mention: %s:%d: %s" % (p, ln, t))
    if new:
        errs.append(REMEDY)
    for n, (p, t) in sorted(stale):
        errs.append("stale allowlist row (line %d, the mention was fixed, moved or tagged; delete the row, "
                    "or run with --prune): %s: %s" % (n, p, t))
    return errs


def prune(repo_root, allowlist_path):
    """Rewrite the allowlist dropping only stale rows. Never adds. -> (dropped, post-prune diff)."""
    rows, new, stale = _diff(repo_root, allowlist_path)
    drop = {n for n, _ in stale}
    if not drop or _shape_errs(rows):  # a malformed row blocks the write; `errors` reports it
        return 0, (rows, new, stale)
    write_allowlist(allowlist_path, _comments(allowlist_path), [f for n, f in rows if n not in drop])
    return len(drop), (read_allowlist(allowlist_path), new, [])


def base_denied(repo_root, rev):
    """`denied` of the classifier committed at `rev`; raises if unreadable (an unknown base accepts nothing)."""
    ns = {"__name__": "ecs_ratchet_base", "__file__": rev}
    exec(compile(_git(["show", rev + ":.claude/tools/ecs_mission_ratchet.py"], repo_root).decode("utf-8"), rev, "exec"), ns)
    return ns["denied"]


def add_new(repo_root, allowlist_path, spec_rows, base="origin/main"):
    """Append rows for lines that are new hits now and that the classifier at `base` did not deny.
    All-or-nothing. -> (errs, added rows).
    Each spec row is class, slot, path, line_no (1-based, '\\n'-numbered). "New hit" is _diff's `new`."""
    try:
        was_denied = base_denied(repo_root, base)
    except Exception as e:
        return ["base %s unreadable (%s); nothing accepted" % (base, type(e).__name__)], []
    rows, new, _ = _diff(repo_root, allowlist_path)
    shape = _shape_errs(rows)
    if shape:
        return shape + ["allowlist has malformed rows; nothing written"], []
    text_at = {(p, ln): t for p, ln, t in new}
    existing = collections.Counter((f[2], f[3]) for _, f in rows)
    at_base = {}
    used = collections.Counter()
    named = set()
    errs = []
    added = []
    for n, f in spec_rows:
        where = "spec line %d" % n
        if len(f) != 4:
            errs.append("%s: need 4 TAB-separated columns (class, slot, path, line_no), got %d" % (where, len(f)))
            continue
        cls, slot, path, ln_s = f
        if cls not in ADD_CLASSES:
            errs.append("%s: class %r rejected: only T or D rows can be added; S/E/C/N are fixed by tag or rewrite, not rows" % (where, cls))
            continue
        if not SLOT.match(slot):
            errs.append("%s: bad slot %r: T/D rows need a '#11-<kebab>' slot" % (where, slot))
            continue
        ln = _parse_ln(ln_s)
        if ln is None:
            errs.append("%s: bad line_no %r (need an integer >= 1)" % (where, ln_s))
            continue
        if (path, ln) not in text_at:
            errs.append("%s: %s:%s is not a new hit (not denied, not scanned, out of range, or already covered)" % (where, path, ln))
            continue
        if (path, ln) in named:
            errs.append("%s: %s:%s is named twice" % (where, path, ln))
            continue
        named.add((path, ln))
        key = (path, text_at[(path, ln)])
        if not denied(key[1]):
            errs.append("%s: %s:%s: normalised text is not itself denied by the classifier (the row would be malformed)" % (where, path, ln))
            continue
        if was_denied(_line_of(repo_root, path, ln)):
            errs.append("%s: not newly denied by this classifier change (base %s already denies it, or it is not denied now)" % (where, base))
            continue
        if path not in at_base:
            at_base[path] = _base_texts(repo_root, base, path)
        if at_base[path] is None or not at_base[path][key[1]] - existing[key] - used[key] > 0:
            errs.append("%s: line not present at base %s: new text must be tagged or rewritten, not allowlisted" % (where, base))
            continue
        used[key] += 1
        added.append([cls, slot, path, key[1]])
    if errs:
        return errs, []
    write_allowlist(allowlist_path, _comments(allowlist_path), [f for _, f in rows] + added)
    return [], ["\t".join(r) for r in sorted(added, key=lambda r: (r[2], r[3]))]


def relabel(repo_root, allowlist_path, spec_rows):
    """Move existing rows to class T or D with a slot; never changes the row count. All-or-nothing.
    Spec rows: class, slot, path, line_no. -> (errs, ["old -> new", ...])."""
    rows, _, _ = _diff(repo_root, allowlist_path)
    shape = _shape_errs(rows)
    if shape:
        return shape + ["allowlist has malformed rows; nothing written"], []
    rows = [(n, list(f)) for n, f in rows]
    errs, moved = [], []
    for n, f in spec_rows:
        where = "spec line %d" % n
        if len(f) != 4 or f[0] not in ADD_CLASSES or not SLOT.match(f[1]) or _parse_ln(f[3]) is None:
            errs.append("%s: need class T or D, a '#11-<kebab>' slot, path, line_no" % where)
            continue
        cls, slot, path, ln = f
        text = _line_of(repo_root, path, _parse_ln(ln))
        if text is None or not denied(text):
            errs.append("%s: %s:%s is not a denied line now" % (where, path, ln))
            continue
        hit = next((i for i, (_, r) in enumerate(rows) if r[2] == path and r[3] == normalise(text) and r[0] in LIGHT), None)
        if hit is None:
            errs.append("%s: no allowlist row of class S/E/C/N for %s:%s (T/D rows are never moved)" % (where, path, ln))
            continue
        old = "\t".join(rows[hit][1])
        rows[hit][1][:2] = [cls, slot]
        moved.append("%s -> %s" % (old, "\t".join(rows[hit][1])))
    if errs:
        return errs, []
    write_allowlist(allowlist_path, _comments(allowlist_path), [r for _, r in rows])
    return [], moved


def _parse_ln(s):
    """A 1-based line number from spec text, or None (int() rejects what isdigit() accepts, e.g. '\u00b2')."""
    try:
        n = int(s)
    except ValueError:
        return None
    return n if n >= 1 else None


def _line_of(repo_root, path, ln):
    """The raw '\n'-line `ln` (1-based) of the file as `scan` reads it (bytes, no newline translation)."""
    if ln < 1:
        return None
    try:
        with open(os.path.join(repo_root, path), "rb") as f:
            return f.read().decode("utf-8", "replace").split("\n")[ln - 1]
    except (OSError, IndexError):
        return None


def _base_texts(repo_root, rev, path):
    """Counter of normalised line texts of `path` as committed at `rev`, or None if it is not there."""
    try:
        blob = _git(["show", "%s:%s" % (rev, path)], repo_root)
    except Exception:
        return None
    return collections.Counter(normalise(l) for l in blob.decode("utf-8", "replace").split("\n"))


def repo_root_of(path):
    return _git(["rev-parse", "--show-toplevel"], path).decode("utf-8", "surrogateescape").strip()


RATCHET_REL = ".claude/tools/ecs_mission_ratchet.py"
INTERFACE = ("main", "repo_root_of", "tracked_files", "DEFAULT_ALLOWLIST")  # what `--rev` needs of <sha>'s module


class _RevError(Exception):
    pass


class _Signalled(SystemExit):
    """SIGTERM / SIGHUP during `--rev`: unwinds through the `finally` that removes the temp dir."""


def _on_signal(signum, _frame):
    raise _Signalled(128 + signum)


def _rev_fail(reason):
    lines = [l.strip() for l in str(reason).splitlines() if l.strip()]
    print("ecs-mission-ratchet --rev: error: " + (lines[-1] if lines else "unknown"), file=sys.stderr)
    return 3


def run_rev(rev):
    """`--rev`: see the module docstring. Orchestrates only; every verdict input is <sha>'s own."""
    old = {}
    try:
        for sig in (signal.SIGTERM, signal.SIGHUP):
            old[sig] = signal.signal(sig, _on_signal)
    except ValueError:  # not the main thread: no handler, the temp dir is still removed on every other exit
        pass
    try:
        return _run_rev(rev, os.getcwd())
    except _Signalled:
        raise
    except _RevError as e:
        return _rev_fail(e)
    except (Exception, SystemExit) as e:  # <sha>'s code: a traceback must not read as a finding (exit 1)
        return _rev_fail("".join(traceback.format_exception_only(type(e), e)))
    finally:
        for sig, handler in old.items():
            if handler is not None:
                signal.signal(sig, handler)


def _run_rev(rev, cwd):
    def git(args, env=None, at=cwd):  # every `--rev` git call: replace refs and grafts ignored (they change what <sha> names)
        return _rev_git(args, at, dict(git_env() if env is None else env, GIT_NO_REPLACE_OBJECTS="1", GIT_GRAFT_FILE="/dev/null/grafts"))

    rc, out, err = git(["rev-parse", "--absolute-git-dir", "--path-format=absolute", "--git-common-dir"])
    lines = out.decode("utf-8", "surrogateescape").split("\n")
    if rc or len(lines) < 2 or not lines[1]:
        raise _RevError("not inside a git repository: " + err)
    common = lines[1]
    rc, out, err = git(["rev-parse", "--verify", "--quiet", rev + "^{commit}"])
    sha = out.decode("ascii", "replace").strip()
    if rc or not sha:
        raise _RevError("cannot resolve %s to a commit: %s" % (rev, err))
    rc, out, err = git(["ls-tree", "--full-tree", sha, "--", RATCHET_REL])
    if rc:
        raise _RevError("git ls-tree %s failed: %s" % (sha, err))
    if not out.strip():
        rc, out, err = git(["log", "--no-show-signature", "--reverse", "--diff-filter=A", "--format=%H", "refs/remotes/origin/main", "--", ":(top)" + RATCHET_REL])
        added = out.decode("ascii", "replace").split("\n")[0].strip()
        if rc or not re.fullmatch(r"[0-9a-f]{40}([0-9a-f]{24})?", added):
            raise _RevError("no ratchet at %s and the commit that added it is unknown: %s" % (sha, err or added))
        rc, out, err = git(["merge-base", sha, "refs/remotes/origin/main"])
        if rc == 1 and not out.strip():  # no common ancestor at all: an orphan, which no ratchet ever preceded
            print("ecs-mission-ratchet: no ratchet at %s, which shares no history with origin/main" % sha)
            return 1
        if rc:
            raise _RevError("git merge-base %s refs/remotes/origin/main failed: %s" % (sha, err))
        ancestry, _, err = git(["merge-base", "--is-ancestor", added, sha])
        if ancestry == 1:
            print("ecs-mission-ratchet: no ratchet at %s (before %s)" % (sha, added))
            return 0
        if ancestry == 0:
            print("ecs-mission-ratchet: no ratchet at %s, which contains %s, where it was added: the branch deleted it" % (sha, added))
            return 1
        raise _RevError("git merge-base --is-ancestor failed: " + err)
    tmp = tempfile.mkdtemp(prefix="ecs-ratchet-rev-")
    try:
        tdir = os.path.join(tmp, "tree")
        gdir = os.path.join(tmp, "g")
        os.mkdir(tdir)
        # A bare git dir of our own, in the repository's object format, whose objects are the repository's: the three
        # materialisation commands run in `_materialise_env()` (an allowlist), so only <sha>'s .gitattributes (read from
        # the temp index) shapes the checkout. Every other `--rev` git call stays on git_env(): it needs the user's
        # global config (safe.directory).
        rc, fmt, err = git(["rev-parse", "--show-object-format"])
        fmt = fmt.decode("ascii", "replace").strip()
        if rc or not fmt:
            raise _RevError("git rev-parse --show-object-format failed: " + err)
        rc, _, err = git(["init", "--bare", "-q", "--template=", "--object-format=" + fmt, gdir], _materialise_env(), tmp)
        if rc:
            raise _RevError("git init failed: " + err)
        os.makedirs(os.path.join(gdir, "objects", "info"), exist_ok=True)
        with open(os.path.join(gdir, "objects", "info", "alternates"), "wb") as f:
            f.write(os.path.join(common, "objects").encode("utf-8", "surrogateescape") + b"\n")
        env = _materialise_env(gdir, os.path.join(tmp, "index"))
        for name, args in (("read-tree", ["read-tree", sha]),
                           ("checkout-index", ["--work-tree=" + tdir, "-c", "core.attributesFile=/dev/null", "checkout-index", "-a", "--prefix=" + tdir + os.sep])):
            rc, _, err = git(args, env, tdir)
            if rc:
                raise _RevError("git %s failed: %s" % (name, err))
        rc, out, err = git(["ls-tree", "-r", "-z", "--name-only", "--full-tree", sha])
        if rc:
            raise _RevError("git ls-tree -r failed: " + err)
        paths = sorted(p.decode("utf-8", "surrogateescape") for p in out.split(b"\0") if p)
        path = os.path.join(tdir, *RATCHET_REL.split("/"))
        ns = {"__name__": "ecs_ratchet_rev", "__file__": path}
        with open(path, "rb") as f:
            exec(compile(f.read().decode("utf-8"), path, "exec"), ns)
        missing = [n for n in INTERFACE if n not in ns]
        if missing:
            raise _RevError("the ratchet at %s lacks %s" % (sha, ", ".join(missing)))
        ns["repo_root_of"] = lambda _p: tdir
        ns["tracked_files"] = lambda _root: paths
        rv = ns["main"]([])
        if type(rv) is int and rv in (0, 1):
            return rv
        raise _RevError("the ratchet at %s returned %r (expected 0 or 1)" % (sha, rv))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main(argv):
    mode = argv[0] if argv else None
    if not (argv == [] or argv == ["--prune"] or (len(argv) == 2 and mode in ("--add-new", "--relabel", "--rev"))) \
            or (mode == "--rev" and argv[1].startswith("-")):
        print("usage: ecs_mission_ratchet.py [--prune | --add-new <spec.tsv> | --relabel <spec.tsv> | --rev <sha>]", file=sys.stderr)
        return 2
    if mode == "--rev":
        return run_rev(argv[1])
    root = repo_root_of(os.path.dirname(os.path.abspath(__file__)))
    if mode in ("--add-new", "--relabel"):
        with open(argv[1], encoding="utf-8") as f:
            spec = parse_tsv(f.read())
        errs, done = add_new(root, DEFAULT_ALLOWLIST, spec) if mode == "--add-new" else relabel(root, DEFAULT_ALLOWLIST, spec)
        if errs:
            print("\n".join(errs))
            print("ecs-mission-ratchet: %s rejected; nothing written" % mode)
            return 1
        if mode == "--add-new":
            print("base: origin/main = %s" % _git(["rev-parse", "origin/main"], root).decode().strip())
        for r in done:
            print(("added: " if mode == "--add-new" else "relabelled: ") + r)
        diff = _diff(root, DEFAULT_ALLOWLIST)
    elif mode == "--prune":
        n, diff = prune(root, DEFAULT_ALLOWLIST)
        if not _shape_errs(diff[0]):
            print("ecs-mission-ratchet: pruned %d stale row(s)" % n)
    else:
        diff = _diff(root, DEFAULT_ALLOWLIST)
    errs = errors(*diff)
    if errs:
        print("\n".join(errs))
        return 1
    n = len(diff[0])
    print("ecs-mission-ratchet: ok (%d allowlisted, 0 new, 0 stale)" % n)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
