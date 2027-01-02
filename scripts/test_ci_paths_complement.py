"""Complement checks P0-P4, P0b and P1c for `.github/ci-paths.yml` (plan of record:
docs/plans/2026-12-scoped-local-ci-pr-a-filter-file-complement.md, 4.4 and 5.1). P3 (a) and P5
(docs/plans/2026-12-scoped-local-ci-pr-b-local-scope.md, 4.7) live in `scripts/test_ci_scope_graph.py`,
which imports the helpers it shares with this file.

The population is `git ls-files -z`: every tracked path. Each path is either hit by the filter
(`rust` / `config`) or listed in `NOT_CARGO_INPUT` with a reason, exactly one of the two; a new
path stays red here until it is classified. The tables below are the only place a classification
is written; they use the filter's own two pattern forms and the same `matches`.

HOW TO FIX A RED P1 (a tracked file was added under `scripts/`, `.config/`, `.github/` or the
repository root): add the file to `NOT_CARGO_INPUT` below with a reason if cargo's result cannot
depend on it, otherwise add it to `.github/ci-paths.yml` (and, if only one of the two keys hits it,
to `RUST_ONLY` / `CONFIG_ONLY`). `.claude/**`, `docs/**` and `crates/**` need no row.

Every check is a pure function over its inputs, so the red cases below run on synthetic inputs and
the live tree is read by one test per check. The one process started is `git ls-files`
(P5, in `test_ci_scope_graph.py`, starts it once per member pathspec). Pin layer:
this file is outside it (it imports `ci_paths`, which is not a pin-layer helper) and does not read
`GATES`; it derives the gated jobs from ci.yml's `if:` lines (P3) and reads the E4 constants of
`scripts/test_python_suites_ci.py` as a literal with `ast` (P0b).
"""

from __future__ import annotations

import ast
import functools
import posixpath
import re
import subprocess
import tomllib
import unittest
from pathlib import Path

from ci_paths import irregular, matches, read_filters_file
from rust_lex import UnterminatedSpan, rust_spans

REPO = Path(__file__).resolve().parents[1]
FILTER_FILE = ".github/ci-paths.yml"
CI_YML = ".github/workflows/ci.yml"
PIN_TEST = "scripts/test_python_suites_ci.py"

# ----------------------------------------------------------------------------------------------
# The classification tables.

# Tracked paths cargo's result cannot depend on. (entry, reason); entries are the filter's two forms.
# `<dir>/**` entries must have no `*.rs` or `Cargo.toml` anywhere under them (P1c (b)).
NOT_CARGO_INPUT = (
    (".claude/**", "skills and tools; read by the ungated `trip-wires` / `tools` jobs. No cargo entry point under it (P1c)"),
    ("docs/**", "documents, plan memos, the `docs/plans/` suites (`tools`). No cargo entry point under it (P1c)"),
    ("scripts/ci-lock.sh", "launcher of the local CI lock; no cargo result depends on it"),
    ("scripts/ci-scope.sh", "launcher of the local CI scope decision; no cargo result depends on it"),
    ("scripts/ci-sweep.sh", "local sweep; not read by a gated GitHub job"),
    ("scripts/ci_target_dir.py", "refuses a local CI run whose cargo build directory is outside the worktree; no GitHub job calls it"),
    ("scripts/ci_lock.py", "the local CI lock"),
    ("scripts/ci_scope.py", "the local CI scope decision; it decides which cargo tasks run, it is not an input of one (its controls run in the ungated `tools-test`)"),
    ("scripts/ci_change_set.py", "the local change set (the choice of crates for `mise run doc`, the input of the scope decision); it selects, it is not an input of one (its controls run in the ungated `tools-test`)"),
    ("scripts/ci_paths.py", "reader and matcher of the filter file (read by `tools`)"),
    ("scripts/gate_changes.py", "the change check of the gate files (`tools`)"),
    ("scripts/ci_paths_replay.json", "fixture of test_ci_paths.py (S3)"),
    ("scripts/python-suites.sh", "entry point of the `tools` job and `tools-test`"),
    ("scripts/python_pin.py", "Python pin reader (`tools`)"),
    ("scripts/python_pin_testing.py", "helper of the Python pin suite (`tools`)"),
    ("scripts/python_suites_driver.py", "driver of the Python suites (`tools`)"),
    ("scripts/python_suites_fixtures.py", "fixtures of the Python suites (`tools`)"),
    ("scripts/dom_write_check.py", "checks external DOM writes against the inventory (`tools`)"),
    ("scripts/dom_write_check.txt", "reviewed external DOM writes read by dom_write_check.py (`tools`)"),
    ("scripts/python_suites_guard.py", "offline guard of the Python suites (`tools`)"),
    ("scripts/python_suites_readers.py", "workflow / mise readers of the Python suites (`tools`)"),
    ("scripts/rust_lex.py", "the one Rust scanner (comments, strings, char literals), read by `test_ci_paths_complement.py` and `.claude/tools/render_constructs_ratchet.py` (`tools`)"),
    ("scripts/site_list.py", "the rule and the writer of gate G3's list of sites (`tools`)"),
    ("scripts/test_ci_change_set.py", "suite for the local change set's CLI and `scripts/doc-changed.sh` (`tools`)"),
    ("scripts/test_ci_lock.py", "suite for the local CI lock (`tools`)"),
    ("scripts/test_ci_paths.py", "suite: filter grammar, matcher, replay (`tools`)"),
    ("scripts/test_ci_paths_complement.py", "this suite (`tools`)"),
    ("scripts/test_dom_write_check.py", "suite for the external DOM write inventory (`tools`)"),
    ("scripts/test_fixture_boundary.py", "Python tests for `scripts/check-fixture-boundary.sh` (`tools`)"),
    ("scripts/test_gate_changes.py", "suite for the change check of the gate files (`tools`)"),
    ("scripts/test_gate_files.py", "suite for the form rules of the gate files (`tools`)"),
    ("scripts/test_gate_results.py", "suite for the comparison of the test results with the gate table (`tools`)"),
    ("scripts/test_ci_scope.py", "suite for the local CI scope decision (`tools`)"),
    ("scripts/test_ci_scope_mise_note.py", "suite for the local mise version note (`tools`)"),
    ("scripts/test_ci_scope_graph.py", "suite for the local mise graph and scope checks, P3 (a) and P5 (`tools`)"),
    ("scripts/test_ci_target_dir.py", "suite for the local build-directory check (`tools`)"),
    ("scripts/test_python_pin.py", "suite (`tools`)"),
    ("scripts/test_python_suites_ci.py", "suite (`tools`)"),
    ("scripts/test_python_suites_driver.py", "suite (`tools`)"),
    ("scripts/test_python_suites_gates.py", "suite (`tools`)"),
    ("scripts/test_python_suites_interrupt.py", "suite (`tools`)"),
    ("scripts/test_python_suites_member.py", "suite (`tools`)"),
    ("scripts/test_python_suites_regime.py", "suite (`tools`)"),
    ("scripts/test_python_suites_sched.py", "suite (`tools`)"),
    ("scripts/test_site_list.py", "suite for gate G3's list of sites (`tools`)"),
    ("scripts/test_tracked_tool_config.py", "suite (`tools`)"),
    ("scripts/tracked_tool_config.py", "tracked tool config reader (`tools`)"),
    ("scripts/trip-wires.sh", "entry point of the ungated `trip-wires` job"),
    (".github/dependabot.yml", "Dependabot's configuration; not part of any build"),
    (".gitignore", "documentation of what git ignores; no cargo input"),
    (".plan-z1b-consume-delta.md", "a document; no `crates/` literal reads it (P4)"),
    ("AGENTS.md", "a document; no `crates/` literal reads it (P4)"),
    ("CLAUDE.md", "a document; no `crates/` literal reads it (P4)"),
    ("CONTRIBUTING.md", "a document; no `crates/` literal reads it (P4)"),
    ("LICENSE", "a document; no `crates/` literal reads it (P4)"),
    ("README.md", "a document; no `crates/` literal reads it (P4)"),
    ("SECURITY.md", "a document; no `crates/` literal reads it (P4)"),
)

# Hit by `rust` and not by `config` (and the reverse), with the reason it is not in the other key.
RUST_ONLY = (
    (".rustfmt.toml", "rustfmt's config; neither the dependency graph nor a license"),
    ("clippy.toml", "read by the Clippy steps of `check` and `feature-profiles`. It defines neither the dependency graph nor a license"),
    (".config/nextest.toml", "nextest's profile; read by the `check` job's nextest step only"),
    ("scripts/check-fixture-boundary.sh", "run by the `check` job; `deny`'s closure never names it (P3)"),
    ("scripts/doc-changed.sh", "the entry of the local `doc` task (a gated task, P3 (a)); `deny` runs no mise task and reads neither the script nor what it builds"),
    ("gates/**", "the files of the exit gates, compared with the results of the `check` job; neither the dependency graph nor a license"),
    ("scripts/gate_files.py", "read by the comparison step of `check`; neither the dependency graph nor a license"),
    ("scripts/gate_results.py", "the comparison step of `check`; neither the dependency graph nor a license"),
    (".tool-versions", "the Python pin `check` installs from; neither the dependency graph nor a license"),
)
CONFIG_ONLY = (
    ("deny.toml", "cargo-deny's config; `check` and `feature-profiles` do not read it"),
)

# P4: a literal that climbs out of `crates/` anyway, with the reason it is acceptable. (path, literal, reason)
P4_ALLOW = ()

# ----------------------------------------------------------------------------------------------
# Population.


class ListingError(Exception):
    """`git ls-files` failed or listed nothing: a population of 0 is red, never 'all classified'."""


def parse_ls_files(returncode, stdout):
    if returncode != 0:
        raise ListingError("git ls-files exited %d" % returncode)
    paths = [p.decode("utf-8", "surrogateescape") for p in stdout.split(b"\0") if p]
    if not paths:
        raise ListingError("git ls-files listed no path")
    return paths


def tracked_paths(*pathspec):
    r = subprocess.run(["git", "-C", str(REPO), "ls-files", "-z", "--", *pathspec], capture_output=True, check=False)
    return parse_ls_files(r.returncode, r.stdout)


def live_filters():
    return read_filters_file(REPO / FILTER_FILE)


def _hit(entries, path):
    return any(matches(e, path) for e in entries)


# ----------------------------------------------------------------------------------------------
# P0, P0b.


def p0_problems(paths):
    """P0: a tracked name `irregular` names is a name on which `matches` may disagree with dorny."""
    return ["tracked path %r is irregular: `matches` is not known to agree with dorny on it" % p for p in paths if irregular(p)]


def _literal_assignment(tree, name):
    for node in tree.body:
        if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == name for t in node.targets):
            return ast.literal_eval(node.value)
    raise LookupError(name)


def p0b_problems(paths, pin_text):
    """P0b: no tracked path is hit by a pattern E4 expects to be true.

    E4 (`scripts/test_python_suites_ci.py`) measures dorny's true answers on paths its probe commit
    adds. dorny on `pull_request` matches the PR's changed-file list from the API, not the tracked
    tree, so the premise is that the redo PR's own change set touches no path a true probe matches,
    apart from the probe commit's own additions. By induction no matching path can be tracked on main,
    so none can later be modified or deleted. The constants
    are read as literals with `ast` (never imported); one that is absent, not a literal, or
    inconsistent is red, not 'no probe'."""
    try:
        tree = ast.parse(pin_text)
        expected = _literal_assignment(tree, "E4_EXPECTED")
        probes = _literal_assignment(tree, "E4_PROBES")
        info = _literal_assignment(tree, "E4_INFO_PROBE")
    except (SyntaxError, LookupError, ValueError) as e:
        return ["cannot read the E4 constants from %s: %s: %s" % (PIN_TEST, type(e).__name__, e)]
    if not (isinstance(expected, dict) and isinstance(probes, dict) and isinstance(info, dict)):
        return ["E4_EXPECTED / E4_PROBES / E4_INFO_PROBE are not all dicts"]
    if set(expected) != set(probes):
        return ["E4_PROBES keys %s differ from E4_EXPECTED keys %s" % (sorted(probes), sorted(expected))]
    if not isinstance(info.get("pattern"), str):
        return ["E4_INFO_PROBE has no string `pattern`"]
    patterns = [(k, probes[k]) for k in sorted(probes) if expected[k] is True] + [("info", info["pattern"])]
    out = []
    for name, pattern in patterns:
        for p in paths:
            if matches(pattern, p):
                out.append("E4 probe %s (%r) is hit by tracked path %r: the probe would be true without its commit" % (name, pattern, p))
    return out


# ----------------------------------------------------------------------------------------------
# P1, P1c, P2.


_NO_GATING_KEY = "the filter lacks the `rust` or `config` key"


def _gating(filters):
    """The two keys that gate jobs, or None when either is missing."""
    if "rust" not in filters or "config" not in filters:
        return None
    return filters["rust"], filters["config"]


def _no_reason(table, name):
    return ["%s entry %r has no reason" % (name, entry) for entry, reason in table if not reason.strip()]


def p1_problems(paths, filters, not_cargo):
    """P1: every path is hit by the filter or by `NOT_CARGO_INPUT`, exactly one of the two."""
    out = _no_reason(not_cargo, "NOT_CARGO_INPUT")
    patterns = [e for e, _ in not_cargo]
    keys = _gating(filters)
    if keys is None:
        return out + [_NO_GATING_KEY]
    gating = keys[0] + keys[1]  # only these two keys gate jobs; any other key is not a classification
    for p in paths:
        in_filter = _hit(gating, p)
        in_table = _hit(patterns, p)
        if not in_filter and not in_table:
            out.append("path %r is unclassified: add it to NOT_CARGO_INPUT in %s (or to %s if cargo can depend on it)" % (p, "scripts/test_ci_paths_complement.py", FILTER_FILE))
        elif in_filter and in_table:
            out.append("path %r is hit by the filter AND by NOT_CARGO_INPUT: classified twice" % p)
    for entry in patterns:
        if not any(matches(entry, p) for p in paths):
            out.append("NOT_CARGO_INPUT entry %r matches no tracked path (a stale entry would pre-classify a future path)" % entry)
    return out


def p1c_members_problems(cargo_text):
    """P1c (a): every `[workspace] members` entry starts with `crates/` (globs kept as written)."""
    try:
        doc = tomllib.loads(cargo_text)
    except tomllib.TOMLDecodeError as e:
        return ["root Cargo.toml does not parse: %s" % e]
    ws = doc.get("workspace")
    members = ws.get("members") if isinstance(ws, dict) else None
    if not isinstance(members, list) or not members or not all(isinstance(m, str) for m in members):
        return ["root Cargo.toml has no [workspace] members list of strings"]
    return ["workspace member %r is outside crates/" % m for m in members if not m.startswith("crates/")]


def p1c_prefix_problems(paths, not_cargo):
    """P1c (b): under a `<dir>/**` NOT_CARGO_INPUT entry there is no `*.rs` and no `Cargo.toml`."""
    out = []
    for entry, _ in not_cargo:
        if not entry.endswith("/**"):
            continue
        for p in paths:
            if matches(entry, p) and (p.endswith(".rs") or posixpath.basename(p) == "Cargo.toml"):
                out.append("%r is a cargo input under the not-a-cargo-input prefix %r" % (p, entry))
    return out


def p2_problems(paths, filters, rust_only, config_only):
    """P2: each path the filter hits in one key only is in that key's table, and no other path is."""
    keys = _gating(filters)
    if keys is None:
        return [_NO_GATING_KEY]
    rust_pats, config_pats = keys
    out = _no_reason(rust_only, "RUST_ONLY") + _no_reason(config_only, "CONFIG_ONLY")
    r_pats = [e for e, _ in rust_only]
    c_pats = [e for e, _ in config_only]
    cell = {p: (_hit(rust_pats, p), _hit(config_pats, p)) for p in paths}
    for p in paths:
        want_r, want_c = cell[p] == (True, False), cell[p] == (False, True)
        if want_r != _hit(r_pats, p):
            out.append("path %r: %s RUST_ONLY" % (p, "missing from" if want_r else "wrongly in"))
        if want_c != _hit(c_pats, p):
            out.append("path %r: %s CONFIG_ONLY" % (p, "missing from" if want_c else "wrongly in"))
    for pats, name, want in ((r_pats, "RUST_ONLY", (True, False)), (c_pats, "CONFIG_ONLY", (False, True))):
        for entry in pats:
            if not any(matches(entry, p) and cell[p] == want for p in paths):
                out.append("%s entry %r is stale: no tracked path in that cell matches it" % (name, entry))
    return out


# ----------------------------------------------------------------------------------------------
# P3: a gated job reads only paths its key matches.

_JOB_HEAD = re.compile(r"^  ([A-Za-z0-9_-]+):[ ]*$")
_GATE_IF = re.compile(r"^    if:.*needs\.changes\.outputs\.([a-z][a-z0-9-]*) == 'true'")
_NAME_CHARS = frozenset("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._/-")
_DOLLAR_TAIL = re.compile(r"(?:\$[A-Za-z_][A-Za-z0-9_]*|\$\{[^{}]*\}|\$\([^()]*\))\Z")
_USES_LOCAL = re.compile(r"""uses:\s*['"]?\./([^'"\s]+)""")


def split_workflow(text):
    """(top-level lines before `jobs:`, {job: its lines}); a job starts at a 2-space key line."""
    lines = text.split("\n")
    at = lines.index("jobs:")
    jobs, cur = {}, None
    for ln in lines[at + 1 :]:
        m = _JOB_HEAD.match(ln)
        if m:
            cur = m.group(1)
            jobs[cur] = [ln]
        elif cur is not None:
            jobs[cur].append(ln)
    return lines[:at], jobs


def gated_jobs(text):
    """{job: key} for each job whose own `if:` is gated on `needs.changes.outputs.<key> == 'true'`."""
    _, jobs = split_workflow(text)
    out = {}
    for name, lines in jobs.items():
        for ln in lines:
            m = _GATE_IF.match(ln)
            if m:
                out[name] = m.group(1)
                break
    return out


def drop_comments(text):
    return "\n".join(l for l in text.split("\n") if not l.lstrip().startswith("#"))


def _boundary_before(text, i):
    if i == 0 or text[i - 1] not in _NAME_CHARS:
        return True
    if text[i - 1] == "/":
        if i >= 2 and text[i - 2] in ".}":
            return True
        return _DOLLAR_TAIL.search(text[max(0, i - 1 - 300) : i - 1]) is not None
    return False


def named_paths(text, tracked):
    """The tracked paths `text` names: bounded after by a non-name character, and before by one, by
    `./`, `}/` (an expression), or `/` after a shell variable or command substitution."""
    out = set()
    for p in tracked:
        start = 0
        while True:
            i = text.find(p, start)
            if i < 0:
                break
            start = i + 1
            j = i + len(p)
            if j < len(text) and text[j] in _NAME_CHARS:
                continue
            if _boundary_before(text, i):
                out.add(p)
                break
    return out


def job_closure(job, text, tracked, read):
    """(named tracked paths with where they came from, problems) for one gated job.

    The text is the workflow's top-level part and the job's lines without whole-line comments,
    widened with each local action's file and each named `.sh` / `.py`, transitively, each file once.
    Ungated jobs' text is never read."""
    top, jobs = split_workflow(text)
    tracked_set = set(tracked)
    queue = [("%s (job %s)" % (CI_YML, job), drop_comments("\n".join(top + jobs[job])))]
    seen, names, problems = set(), {}, []
    while queue:
        src, t = queue.pop()
        for ln in t.split("\n"):
            if "uses:" in ln and "./" in ln and not _USES_LOCAL.search(ln):
                problems.append("job %s: a `uses:` line names `./` but is not read as a local action (%s): %r" % (job, src, ln.strip()))
        for m in _USES_LOCAL.finditer(t):
            d = m.group(1).rstrip("/")
            found = [d + "/" + n for n in ("action.yml", "action.yaml") if d + "/" + n in tracked_set]
            if not found:
                problems.append("job %s: `uses: ./%s` has no tracked action.yml or action.yaml (%s)" % (job, d, src))
                continue
            ap = found[0]
            names.setdefault(ap, src)
            if ap not in seen:
                seen.add(ap)
                queue.append((ap, drop_comments(read(ap))))
        for p in sorted(named_paths(t, tracked)):
            names.setdefault(p, src)
            if p.endswith((".sh", ".py")) and p not in seen:
                seen.add(p)
                queue.append((p, drop_comments(read(p))))
    return names, problems


def p3_problems(text, filters, tracked, read, closures=None):
    """P3: for each gated job, every tracked path its closure names is hit by its key's entries.
    `closures` ({job: job_closure result}) lets a caller that already measured them reuse the result."""
    out = []
    for job, key in sorted(gated_jobs(text).items()):
        if key not in filters:
            out.append("job %s is gated on `%s`, which the filter does not define" % (job, key))
            continue
        names, problems = closures[job] if closures and job in closures else job_closure(job, text, tracked, read)
        out += problems
        for p, src in sorted(names.items()):
            if not _hit(filters[key], p):
                out.append("job %s (key %s) reads %r (named in %s), which the %s list does not hit" % (job, key, p, src, key))
    return out


# ----------------------------------------------------------------------------------------------
# P4: `crates/` does not read outside `crates/`.

_INCLUDE_BEFORE = re.compile(r"\binclude(?:_bytes|_str)?!\s*\(\s*(?:concat!\s*\(\s*)?\Z")
_PATH_ATTR_BEFORE = re.compile(r"#\[[^\]\n]*\bpath\s*=\s*\Z")


def rust_literals(text):
    """[(literal text as written, line, the 200 characters before it)] of every string literal
    (plain, byte, C, raw) outside comments and doc comments; a char literal or lifetime is not one.
    The scan is `rust_lex.rust_spans`; a text with an unterminated span yields the literals before it."""
    try:
        spans = rust_spans(text)
    except UnterminatedSpan as e:
        spans = e.spans
    out = []
    for kind, start, end in spans:
        if kind == "string":
            lit = text[start + 1 : end - 1]
        elif kind == "raw_string":
            q = text.index('"', start)
            lit = text[q + 1 : end - 1 - len(text[start:q].lstrip("bcr"))]
        else:
            continue
        out.append((lit, text.count("\n", 0, start) + 1, text[max(0, start - 200) : start]))
    return out


def climb(literal):
    """Net number of levels the literal climbs, left to right: `..` is -1, a `.` or empty segment or
    a segment with `{`, `}` or `$` (a placeholder, taken to stand for a base) is 0, any other is +1;
    the answer is the lowest depth reached, negated (0 if never below the start)."""
    depth = low = 0
    for seg in literal.split("/"):
        if seg == "..":
            depth -= 1
        elif seg in ("", ".") or any(c in seg for c in "{}$"):
            continue
        else:
            depth += 1
        low = min(low, depth)
    return -low


def _toml_strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for v in value.values():
            yield from _toml_strings(v)
    elif isinstance(value, list):
        for v in value:
            yield from _toml_strings(v)


def _depth(directory):
    """Depth of a directory under `crates/` (`crates` itself is 0)."""
    return len(directory.split("/")) - 1


def p4_measure(paths, read):
    """[(path, line, kind, literal, k, depth of the base)] for every literal that climbs (k >= 1).

    Base by how the literal is used (rust and cargo documentation, plan 3): the argument of an
    `include*!` or a `#[path = ...]` is resolved from the file's directory; everything else (a
    `concat!(env!("CARGO_MANIFEST_DIR"), ...)` tail, a runtime path, a build script, a `Cargo.toml`
    value) from the nearest manifest's directory."""
    manifests = {posixpath.dirname(p) for p in paths if p.startswith("crates/") and posixpath.basename(p) == "Cargo.toml"}

    def manifest_of(p):
        d = posixpath.dirname(p)
        while d and d not in manifests:
            d = posixpath.dirname(d)
        return d

    rows = []
    for p in paths:
        if not p.startswith("crates/"):
            continue
        if p.endswith(".rs"):
            for lit, line, before in rust_literals(read(p)):
                k = climb(lit)
                if not k:
                    continue
                by_file = bool(_INCLUDE_BEFORE.search(before) or _PATH_ATTR_BEFORE.search(before))
                base = posixpath.dirname(p) if by_file else manifest_of(p)
                rows.append((p, line, "file" if by_file else "manifest", lit, k, _depth(base)))
        elif posixpath.basename(p) == "Cargo.toml":
            try:
                doc = tomllib.loads(read(p))
            except tomllib.TOMLDecodeError as e:
                rows.append((p, 0, "unparsable", str(e), 10**6, 0))
                continue
            for lit in _toml_strings(doc):
                k = climb(lit)
                if k:
                    rows.append((p, 0, "manifest", lit, k, _depth(posixpath.dirname(p))))
    return rows


def p4_problems_from(rows, allow=P4_ALLOW):
    allowed = {(a, b) for a, b, _ in allow}
    return [
        "%s:%d climbs %d level(s) with %r (%s base, depth %d): out of crates/" % (p, line, k, lit, kind, d)
        for p, line, kind, lit, k, d in rows
        if k > d and (p, lit) not in allowed
    ]


def p4_problems(paths, read, allow=P4_ALLOW):
    return p4_problems_from(p4_measure(paths, read), allow)


def _read_live(path):
    return (REPO / path).read_text(encoding="utf-8")


# ----------------------------------------------------------------------------------------------
# Tests.


class TestLiveTree(unittest.TestCase):
    """The live tree is green, and each check names a known hit so green is not vacuous."""

    @classmethod
    def setUpClass(cls):
        cls.paths = tracked_paths()
        cls.filters = live_filters()
        cls.ci = _read_live(CI_YML)
        cls.read = staticmethod(functools.lru_cache(maxsize=None)(_read_live))  # shared by P3 and P4
        cls.closures = {job: job_closure(job, cls.ci, cls.paths, cls.read) for job in gated_jobs(cls.ci)}

    def test_P0_no_irregular_tracked_path(self):
        self.assertEqual(p0_problems(self.paths), [])

    def test_P0b_probe_names_are_not_tracked(self):
        self.assertEqual(p0b_problems(self.paths, _read_live(PIN_TEST)), [])

    def test_P1_every_path_is_classified_once(self):
        self.assertEqual(p1_problems(self.paths, self.filters, NOT_CARGO_INPUT), [])
        # Known hits: each side of the partition is populated.
        self.assertTrue(any(_hit(self.filters["rust"], p) for p in self.paths))
        self.assertTrue(any(_hit(self.filters["config"], p) for p in self.paths))
        self.assertTrue(any(_hit([e for e, _ in NOT_CARGO_INPUT], p) for p in self.paths))

    def test_P1c_cargo_entry_points_are_not_under_a_prefix_exclusion(self):
        text = _read_live("Cargo.toml")
        self.assertEqual(p1c_members_problems(text), [])
        self.assertEqual(p1c_prefix_problems(self.paths, NOT_CARGO_INPUT), [])
        # Known hits (the predicate is not blind): pointed at `crates/` it names the cargo inputs there,
        # and the root manifest has members.
        self.assertGreater(len(p1c_prefix_problems(self.paths, [("crates/**", "x")])), 1000)
        self.assertGreater(len(tomllib.loads(text)["workspace"]["members"]), 10)

    def test_P2_cells_have_reasons(self):
        self.assertEqual(p2_problems(self.paths, self.filters, RUST_ONLY, CONFIG_ONLY), [])

    def test_P3_gated_jobs_read_only_paths_their_key_hits(self):
        self.assertEqual(p3_problems(self.ci, self.filters, self.paths, self.read, self.closures), [])
        self.assertEqual(sorted(gated_jobs(self.ci).values()), ["config", "rust", "rust"])
        names, problems = self.closures["deny"]
        self.assertEqual(problems, [])
        # Known hit: `deny` reads the toolchain file through the toolchain action.
        self.assertIn("rust-toolchain.toml", names)
        self.assertIn(".github/actions/pinned-cargo-deny/action.yml", names)

    def test_P3_known_hit_without_the_toolchain_entries(self):
        # The filter as it was before the toolchain files joined `config`: `deny` x rust-toolchain.toml is red.
        old = dict(self.filters)
        old["config"] = [e for e in self.filters["config"] if not e.startswith("rust-toolchain")]
        got = p3_problems(self.ci, old, self.paths, self.read, self.closures)
        self.assertEqual(len(got), 1, got)
        self.assertIn("job deny", got[0])
        self.assertIn("rust-toolchain.toml", got[0])
        self.assertIn(".github/actions/pinned-rust-toolchain/action.yml", got[0])

    def test_P4_crates_does_not_read_outside_crates(self):
        rows = p4_measure(self.paths, self.read)
        self.assertEqual(p4_problems_from(rows), [])
        # Known hits: literals that climb exist, from a file base (include!) and a manifest base.
        self.assertGreater(len(rows), 20)
        self.assertTrue(any(r[0] == "crates/core/elidex-render/src/builder/tests/basic.rs" and r[2] == "file" and r[4] == 3 and r[5] == 5 for r in rows), rows[:3])
        self.assertTrue(any(r[2] == "manifest" and r[0].endswith("Cargo.toml") for r in rows))
        # doc comments are not read: a prose line of `../` in elidex-dom-api climbs 8 levels.
        self.assertFalse(any(r[0] == "crates/dom/elidex-dom-api/src/range/live.rs" for r in rows))


class TestListing(unittest.TestCase):
    def test_listing_failure_and_empty_are_red(self):
        self.assertEqual(parse_ls_files(0, b"a\0b/c\0"), ["a", "b/c"])
        with self.assertRaises(ListingError):
            parse_ls_files(128, b"a\0")
        with self.assertRaises(ListingError):
            parse_ls_files(0, b"")


class TestSyntheticRed(unittest.TestCase):
    """Red cases on synthetic inputs, one per rule, each beside a green near-miss."""

    FILTERS = {"rust": ["crates/**", "Cargo.toml", "scripts/b.sh", "mise.toml"], "config": ["crates/**", "Cargo.toml", "deny.toml"]}

    def test_P0_irregular(self):
        self.assertEqual(p0_problems(["a/b", "crates/.x/y"]), [])
        self.assertEqual(len(p0_problems(["crates/./x", "a\nb", "a//b"])), 3)

    def test_P0b(self):
        pin = (
            'E4_EXPECTED = {"t": True, "f": False}\n'
            'E4_PROBES = {"t": "ci-paths-probe/**", "f": "ci-paths-prob/**"}\n'
            'E4_INFO_PROBE = {"name": "n", "pattern": "e4-newline-probe/**", "file": "x"}\n'
        )
        self.assertEqual(p0b_problems(["ci-paths-prob/x", "a"], pin), [])  # the false probe's near name is fine
        self.assertEqual(len(p0b_problems(["ci-paths-probe/plain.txt"], pin)), 1)
        self.assertEqual(len(p0b_problems(["e4-newline-probe/x"], pin)), 1)
        # false-probe patterns are not P0b's: a false probe the PR touched would show up as a mismatch at the redo.
        self.assertEqual(p0b_problems(["ci-paths-prob/x"], pin), [])
        # unreadable constants are red, not "no probe"
        self.assertEqual(len(p0b_problems([], pin.replace("E4_EXPECTED", "OTHER"))), 1)
        self.assertEqual(len(p0b_problems([], pin.replace('"t": "ci-paths-probe/**", ', ""))), 1)
        self.assertEqual(len(p0b_problems([], pin.replace('{"t": True, "f": False}', "dict(t=True, f=False)"))), 1)
        self.assertEqual(len(p0b_problems([], "E4_EXPECTED = (")), 1)

    def test_P1(self):
        table = [("docs/**", "doc"), ("a.md", "doc")]
        self.assertEqual(p1_problems(["Cargo.toml", "docs/x", "a.md"], self.FILTERS, table), [])
        self.assertEqual(len(p1_problems(["Cargo.toml", "docs/x", "a.md", "new.sh"], self.FILTERS, table)), 1)  # unclassified
        self.assertEqual(len(p1_problems(["Cargo.toml", "docs/x", "a.md"], self.FILTERS, table + [("Cargo.toml", "x")])), 1)  # twice
        self.assertEqual(len(p1_problems(["Cargo.toml", "docs/x"], self.FILTERS, table)), 1)  # a.md entry is dead
        self.assertEqual(len(p1_problems(["Cargo.toml", "docs/x", "a.md"], self.FILTERS, [("docs/**", "doc"), ("a.md", " ")])), 1)  # no reason

    def test_P1_only_the_gating_keys_classify(self):
        table = [("docs/**", "doc")]
        filters = dict(self.FILTERS, x=["extra/**"])
        # a key that gates no job does not classify `extra/f`
        self.assertEqual(len(p1_problems(["Cargo.toml", "docs/x", "extra/f"], filters, table)), 1)
        # a filter without `config` (or `rust`) is red, not silently green
        self.assertEqual(len(p1_problems(["Cargo.toml", "docs/x"], {"rust": ["Cargo.toml"]}, table)), 1)
        self.assertEqual(len(p1_problems(["Cargo.toml", "docs/x"], {"config": ["Cargo.toml"]}, table)), 1)

    def test_P2_missing_gating_key_is_red(self):
        paths = ["Cargo.toml", "deny.toml"]
        # a filter without `config` (or `rust`) is a returned problem, not a raise and not empty
        self.assertEqual(p2_problems(paths, {"rust": ["Cargo.toml"]}, [], []), [_NO_GATING_KEY])
        self.assertEqual(p2_problems(paths, {"config": ["Cargo.toml"]}, [], []), [_NO_GATING_KEY])

    def test_P1c(self):
        ok = '[workspace]\nmembers = ["crates/a", "crates/b/*"]\n'
        self.assertEqual(p1c_members_problems(ok), [])
        self.assertEqual(len(p1c_members_problems('[workspace]\nmembers = ["crates/a", "tools/x"]\n')), 1)
        self.assertEqual(len(p1c_members_problems("[workspace]\n")), 1)
        self.assertEqual(len(p1c_members_problems("[package]\nname = 'x'\n")), 1)
        table = [("docs/**", "doc"), (".claude/**", "tools")]
        self.assertEqual(p1c_prefix_problems(["docs/x.md", "crates/a/x.rs"], table), [])
        self.assertEqual(len(p1c_prefix_problems(["docs/x/build.rs"], table)), 1)
        self.assertEqual(len(p1c_prefix_problems([".claude/y/Cargo.toml"], table)), 1)
        self.assertEqual(len(p1c_prefix_problems(["docs/a/b/c.rs"], table)), 1)  # nested, not just directly under
        self.assertEqual(p1c_prefix_problems(["docs/Cargo.toml.orig", "docs/x.rs.md"], table), [])

    def test_P2(self):
        paths = ["Cargo.toml", "mise.toml", "deny.toml", "crates/a/x.rs"]
        self.assertEqual(p2_problems(paths, self.FILTERS, [("mise.toml", "r")], [("deny.toml", "c")]), [])
        self.assertEqual(len(p2_problems(paths, self.FILTERS, [], [("deny.toml", "c")])), 1)  # missing from RUST_ONLY
        self.assertEqual(len(p2_problems(paths, self.FILTERS, [("mise.toml", "r"), ("Cargo.toml", "r")], [("deny.toml", "c")])), 2)  # both-cell path in a table: wrongly in, and stale
        self.assertEqual(len(p2_problems(paths, self.FILTERS, [("mise.toml", "")], [("deny.toml", "c")])), 1)  # no reason
        self.assertEqual(len(p2_problems(paths, self.FILTERS, [("mise.toml", "r"), ("scripts/b.sh", "r")], [("deny.toml", "c")])), 1)  # stale entry
        self.assertEqual(len(p2_problems(paths, self.FILTERS, [("mise.toml", "r"), ("deny.toml", "r")], [("deny.toml", "c")])), 2)  # wrong key's table

    # ---- P3 ----

    CI_HEAD = "name: CI\nenv:\n  X: 1\n\njobs:\n"

    def ci(self, deny_steps, extra=""):
        return (
            self.CI_HEAD
            + "  deny:\n    needs: changes\n    if: needs.changes.outputs.config == 'true' || github.event_name == 'push'\n    steps:\n"
            + deny_steps
            + "\n  tools:\n    steps:\n      - run: cat .tool-versions scripts/b.sh\n"
            + extra
        )

    P3_PATHS = ["Cargo.toml", "deny.toml", "scripts/a.sh", "scripts/b.sh", "scripts/c.sh", "x/action.yml", "mise.toml", ".tool-versions", "src/scripts/b.sh"]
    P3_FILTERS = {"rust": ["Cargo.toml", "scripts/b.sh", "scripts/a.sh", "mise.toml"], "config": ["Cargo.toml", "deny.toml", "scripts/a.sh"]}

    def p3(self, steps, files=None, filters=None, paths=None, extra=""):
        files = files or {}
        return p3_problems(self.ci(steps, extra), filters or self.P3_FILTERS, paths or self.P3_PATHS, lambda p: files.get(p, ""))

    def test_P3_green_near_misses(self):
        self.assertEqual(self.p3("      - run: cargo deny check\n"), [])
        # ungated job's names (`.tool-versions`, `scripts/b.sh`) are not read; a comment-only mention is not a name
        self.assertEqual(self.p3("      # runs scripts/b.sh someday\n      - run: bash scripts/a.sh\n", {"scripts/a.sh": "echo hi\n# scripts/c.sh\n"}), [])
        # a cycle terminates
        self.assertEqual(self.p3("      - run: bash scripts/a.sh\n", {"scripts/a.sh": "bash scripts/a.sh\n"}), [])
        # `src/scripts/b.sh` is a tracked path, but "scripts/b.sh" after a letter-and-slash is not a name of the root one
        self.assertEqual(self.p3("      - run: cat src/scripts/b.sh\n", paths=self.P3_PATHS, filters={"rust": [], "config": ["src/scripts/b.sh"]}), [])

    def test_P3_reds(self):
        got = self.p3("      - run: bash scripts/b.sh\n")  # b.sh is rust-only, deny reads it (known hit, the first draft's gap)
        self.assertEqual(len(got), 1, got)
        self.assertIn("scripts/b.sh", got[0])
        # a local action's text, two levels
        got = self.p3("      - uses: ./x\n", {"x/action.yml": "runs:\n  steps:\n    - run: bash scripts/b.sh\n"},
                      filters={"rust": ["scripts/b.sh"], "config": ["x/action.yml"]})
        self.assertEqual(len(got), 1, got)
        self.assertIn("named in x/action.yml", got[0])
        # a script's text, two and three levels
        got = self.p3("      - run: bash scripts/a.sh\n", {"scripts/a.sh": "bash scripts/b.sh\n"})
        self.assertEqual(len(got), 1, got)
        got = self.p3("      - run: bash scripts/a.sh\n", {"scripts/a.sh": "bash scripts/c.sh\n", "scripts/c.sh": "cat mise.toml\n"},
                      filters={"rust": ["mise.toml", "scripts/c.sh"], "config": ["scripts/a.sh", "scripts/c.sh"]})
        self.assertEqual(len(got), 1, got)
        self.assertIn("mise.toml", got[0])
        # an executable line with a trailing comment is still read (only whole-line comments are dropped)
        got = self.p3("      - run: bash scripts/b.sh  # why\n")
        self.assertEqual(len(got), 1, got)
        # the action's file is missing both ways
        got = self.p3("      - uses: ./y\n", paths=self.P3_PATHS)
        self.assertEqual(len(got), 1, got)
        self.assertIn("no tracked action.yml", got[0])
        # quoted local actions are read (a missing action file is red), and an unread `./` line is red
        for q in ("'", '"'):
            got = self.p3("      - uses: %s./y%s\n" % (q, q), paths=self.P3_PATHS)
            self.assertEqual(len(got), 1, got)
            self.assertIn("no tracked action.yml", got[0])
        got = self.p3("      - uses: ./\n", paths=self.P3_PATHS)
        self.assertEqual(len(got), 1, got)
        self.assertIn("not read as a local action", got[0])

    def test_P3_name_boundaries(self):
        for step in (
            '      - run: bash ./scripts/b.sh\n',
            "      - run: ${{ github.workspace }}/scripts/b.sh\n",
            '      - run: bash "$root/scripts/b.sh"\n',
            '      - run: bash "${ROOT}/scripts/b.sh"\n',
            '      - run: bash "$(git rev-parse --show-toplevel)/scripts/b.sh"\n',
        ):
            self.assertEqual(len(self.p3(step)), 1, step)
        # Not names: a longer name, a letter before, a name char after.
        for step in ("      - run: bash xscripts/b.sh\n", "      - run: bash scripts/b.sh.bak\n", "      - run: bash scripts/b.shx\n"):
            self.assertEqual(self.p3(step), [], step)

    def test_P3_gate_is_read_from_the_if_line(self):
        self.assertEqual(gated_jobs(self.ci("      - run: x\n")), {"deny": "config"})
        # a step-level `if:` does not gate the job
        text = self.CI_HEAD + "  j:\n    steps:\n      - if: needs.changes.outputs.rust == 'true'\n        run: x\n"
        self.assertEqual(gated_jobs(text), {})

    # ---- P4 ----

    P4_PATHS = ["crates/a/b/Cargo.toml", "crates/a/b/src/lib.rs", "crates/a/b/tests/deep/x.rs"]

    def p4(self, files, paths=None):
        base = {"crates/a/b/Cargo.toml": '[package]\nname = "b"\n', "crates/a/b/src/lib.rs": "", "crates/a/b/tests/deep/x.rs": ""}
        base.update(files)
        return p4_problems(paths or self.P4_PATHS, lambda p: base[p])

    def test_P4_reds_and_greens(self):
        deep = "crates/a/b/tests/deep/x.rs"
        # runtime literal from the manifest base (depth 2): 3 climbs is out, 2 is the boundary (green)
        self.assertEqual(len(self.p4({deep: 'fn f() { open("../../../docs/x"); }'})), 1)
        self.assertEqual(self.p4({deep: 'fn f() { open("../../docs/x"); }'}), [])
        # include_bytes! resolves from the file (depth 4): a 3-level climb is fine, even though from the manifest it would not be
        self.assertEqual(self.p4({deep: 'static B: &[u8] = include_bytes!("../../../x");'}), [])
        self.assertEqual(len(self.p4({deep: 'static B: &[u8] = include_bytes!("../../../../../../x");'})), 1)
        # `concat!(env!("CARGO_MANIFEST_DIR"), ...)` is manifest-based
        self.assertEqual(len(self.p4({deep: 'include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../x"))'})), 1)
        self.assertEqual(self.p4({deep: 'include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../x"))'}), [])
        # #[path = ...]
        self.assertEqual(self.p4({deep: '#[path = "../../../m.rs"]\nmod m;'}), [])
        # Cargo.toml `path =`
        self.assertEqual(len(self.p4({"crates/a/b/Cargo.toml": '[dependencies]\nx = { path = "../../../x" }\n'})), 1)
        self.assertEqual(self.p4({"crates/a/b/Cargo.toml": '[dependencies]\nx = { path = "../../x" }\n'}), [])
        # net climb, not the longest run of `..`: ../../x/../../y is 3
        self.assertEqual(len(self.p4({deep: 'fn f() { open("../../x/../../y"); }'})), 1)
        self.assertEqual(self.p4({deep: 'fn f() { open("a/../b/../../c"); }'}), [])
        # a placeholder segment does not move the depth: "{}/../../../x" climbs 3
        self.assertEqual(len(self.p4({deep: 'fn f() { open("{}/../../../x"); }'})), 1)
        # comments and doc comments are not read; nested block comments close correctly
        text = '// "../../../a"\n/// "../../../b"\n//! "../../../c"\n/* "../../../d" /* "../../../e" */ "../../../f" */\nfn g() {}\n'
        self.assertEqual(self.p4({deep: text}), [])
        self.assertEqual(len(self.p4({deep: text + 'const S: &str = "../../../real";'})), 1)
        # raw strings, a char literal, a lifetime
        self.assertEqual(len(self.p4({deep: "const S: &str = r#\"../../../x\"#;"})), 1)
        self.assertEqual(self.p4({deep: "fn f<'a>(x: &'a str) -> char { '\"' }\nconst Z: &str = \"ok\";"}), [])
        # an unparsable manifest is red
        self.assertEqual(len(self.p4({"crates/a/b/Cargo.toml": "[package"})), 1)
        # an allow entry silences exactly its (path, literal)
        rows = p4_problems(self.P4_PATHS, lambda p: {"crates/a/b/tests/deep/x.rs": 'f("../../../a"); f("../../../b");'}.get(p, ""),
                           allow=(("crates/a/b/tests/deep/x.rs", "../../../a", "why"),))
        self.assertEqual(len(rows), 1)
        self.assertIn("../../../b", rows[0])

    def test_climb(self):
        for lit, k in (("../x", 1), ("a/../x", 0), ("../../x/../../y", 3), ("{}/../../../x", 3), ("$D/../x", 1), ("./x", 0), ("", 0), ("..", 1), ("x/y/..", 0)):
            self.assertEqual(climb(lit), k, lit)

    def test_rust_literals_lines(self):
        lits = rust_literals('let a = "x";\n// "no"\nlet b = br#"y"z"#;\nlet c = b"w";\n')
        self.assertEqual([(l, n) for l, n, _ in lits], [("x", 1), ('y"z', 3), ("w", 4)])

    def test_rust_literals_unterminated_keeps_the_literals_before_it(self):
        for text in ('f("a");\nlet s = "open', 'f("a");\nlet s = r#"open', 'f("a");\n/* open'):
            with self.assertRaises(UnterminatedSpan) as cm:
                rust_spans(text)
            self.assertEqual(cm.exception.line, 2)
            self.assertEqual([lit for lit, _, _ in rust_literals(text)], ["a"])


if __name__ == "__main__":
    unittest.main()
