"""P3 (a) and P5 of the scoped local CI (plan:
docs/plans/2026-12-scoped-local-ci-pr-b-local-scope.md, 4.7): the local `mise.toml` graph and scope checks.

They sit apart from PR-a's path-filter complement (`test_ci_paths_complement.py`, P0-P4) so neither file
crosses the 1000-line rule; the helpers they share with it (`named_paths`, `_hit`, `_read_live`, the
tracked-path listing) are imported from it, not copied. Every check is a pure function over its inputs; the
live tree is read by `TestLiveScope`.
"""

from __future__ import annotations

import ast
import functools
import re
import tomllib
import unittest

from test_ci_paths_complement import (
    REPO,
    _hit,
    _no_reason,
    _read_live,
    drop_comments,
    live_filters,
    named_paths,
    tracked_paths,
)

# ----------------------------------------------------------------------------------------------
# The classification tables.

# P3 (a): the gated local tasks (`mise.toml` task -> the filter key that gates it). `scripts/ci_scope.py`
# (`GATED`) holds the same task names; `scripts/test_ci_scope.py` (S8b) ties the two together. This
# module does not import `ci_scope`: it starts processes, which a check of the live tree does not need.
GATED_TASKS = {"ci-rust": "rust", "deny": "config"}
MISE_FILE = "mise.toml"

# P3 (a): a path a gated local task names that its key does not hit. (path, reason)
LOCAL_GATED_NOT_INPUT = (
    ("scripts/ci_change_set.py", "the change set `scripts/doc-changed.sh` reads to choose which crates to document; it selects, it is not an input of any cargo result. A filter entry would run GitHub's `check` for a change that checks nothing there (the same reason as `scripts/ci_scope.py`'s, which is in the complement's allow list)"),
    (".tool-versions", "named by `scripts/doc-changed.sh`'s go-full list (every project config file mise 2026.12.5 reads) only to widen a doc that `ci-rust` already runs; the `rust` list does not hit it, and this PR does not change the filter file. A filter entry is a decision for the CI filter, not for the doc launcher"),
    ("scripts/ci-sweep.sh", "the sweep after `ci-rust`'s cargo tasks; it prunes `target/` and cannot change a cargo result. A filter entry would run GitHub's `check` for a change that checks nothing there (plan R7)"),
)

# P5: the members each ungated task runs, by git pathspec (`mise.toml` task -> pathspec). `trip-wires`:
# `.claude/tools/*-trip-wire.sh` is the glob `scripts/trip-wires.sh` runs; the wider glob is wide so a future
# sourced helper is still in the population. `tools-test`: `scripts/python_suites_driver.py`'s MEMBER_PATHSPEC.
UNGATED_MEMBERS = {
    "trip-wires": ":(glob)**/*trip-wire*.sh",
    "tools-test": ":(glob)**/test_*.py",
}
DRIVER = "scripts/python_suites_driver.py"
DRIVER_PATHSPEC_LINE = 'MEMBER_PATHSPEC = ":(glob)**/test_*.py"'


# ----------------------------------------------------------------------------------------------
# `mise.toml` for P3 (a) and P5: one loader and one closure, so the two checks read the file the same way.
# `scripts/python_suites_readers.py` (`mise_problems`, pin layer) is a third reader of the same file: the pin
# layer cannot import this module, and it reads a text its caller hands it, so it does not share the loader.


class MiseError(Exception):
    """`mise.toml` is not TOML, or has no `[tasks]` table."""


def load_mise_tasks(text):
    """The `tasks` table of a `mise.toml` text; anything else is a `MiseError`."""
    try:
        doc = tomllib.loads(text)
    except tomllib.TOMLDecodeError as e:
        raise MiseError("mise.toml does not parse: %s" % e)
    tasks = doc.get("tasks")
    if not isinstance(tasks, dict):
        raise MiseError("[tasks] is not a table")
    return tasks


def task_closure(tasks, roots):
    """({task: its `run` string, or None for an aggregate}, problems) for `roots` and every task their
    `depends` reach.

    A task whose naming of paths cannot be read is a problem, never skipped: `run` that is not a string
    (an array, whose `{ task = ... }` steps are not `depends` edges), `file`, `run_windows`, `depends`
    that is not a list of strings, `depends_post`, and a name that is not a table of `tasks`. A task with
    no `run`, no `file` and no `run_windows` is an aggregate (`depends` only): it names nothing, and its
    `depends` are followed."""
    runs, problems, seen, todo = {}, [], set(), sorted(roots)
    while todo:
        name = todo.pop()
        if name in seen:
            continue
        seen.add(name)
        t = tasks.get(name)
        if not isinstance(t, dict):
            problems.append("task %r is not a table of mise.toml [tasks] (a missing name or a file task cannot be read)" % name)
            continue
        bad = False
        for key in ("file", "run_windows", "depends_post"):
            if key in t:
                problems.append("task %r has `%s`: the paths it names cannot be read" % (name, key))
                bad = True
        run = t.get("run")
        if "run" in t and not isinstance(run, str):
            problems.append("task %r has a `run` that is not a string (%s): the paths it names cannot be read" % (name, type(run).__name__))
            bad = True
        deps = t.get("depends", [])
        if not isinstance(deps, list) or not all(isinstance(d, str) for d in deps):
            problems.append("task %r has `depends` that is not a list of strings" % name)
            deps, bad = [], True
        if not bad:
            runs[name] = run if "run" in t else None
        todo.extend(d for d in deps if d not in seen)
    return runs, problems


# ----------------------------------------------------------------------------------------------
# P3 (a): a gated local task reads only paths its key matches.


def p3a_closure(runs, tracked, read):
    """{tracked path: where it was named} for the `run` strings of one closure, and, transitively, the
    text of each `.sh` / `.py` they name (whole-line comments dropped, each file once). The name
    recognition is `named_paths`, the function P3 uses."""
    names, seen, queue = {}, set(), []
    for task, run in sorted(runs.items()):
        if run:
            queue.append(("mise.toml [tasks.%s]" % task, drop_comments(run)))
    while queue:
        src, t = queue.pop()
        for p in sorted(named_paths(t, tracked)):
            names.setdefault(p, src)
            if p.endswith((".sh", ".py")) and p not in seen:
                seen.add(p)
                queue.append((p, drop_comments(read(p))))
    return names


def p3a_problems(mise_text, filters, tracked, read, gated=GATED_TASKS, allow=LOCAL_GATED_NOT_INPUT):
    """P3 (a): every tracked path a gated local task names is hit by its key's entries, or listed in `allow`
    with a reason; an `allow` entry no gated task names (or one its key already hits) is dead."""
    try:
        tasks = load_mise_tasks(mise_text)
    except MiseError as e:
        return [str(e)]
    out = _no_reason(allow, "LOCAL_GATED_NOT_INPUT")
    allowed = {p for p, _ in allow}
    named = set()
    for task, key in sorted(gated.items()):
        if key not in filters:
            out.append("task %s is gated on `%s`, which the filter does not define" % (task, key))
            continue
        # `mise.toml` defines the task, so every gated task reads it: its key must hit it.
        if not _hit(filters[key], MISE_FILE):
            out.append("task %s (key %s) is defined in %s, which the %s list does not hit" % (task, key, MISE_FILE, key))
        runs, problems = task_closure(tasks, [task])
        out += problems
        for p, src in sorted(p3a_closure(runs, tracked, read).items()):
            named.add(p)
            if p in allowed and _hit(filters[key], p):
                out.append("LOCAL_GATED_NOT_INPUT entry %r is hit by the %s list: remove it from the allow list" % (p, key))
            elif p not in allowed and not _hit(filters[key], p):
                out.append("task %s (key %s) names %r (in %s), which the %s list does not hit and LOCAL_GATED_NOT_INPUT does not allow" % (task, key, p, src, key))
    for p in sorted(allowed - named):
        out.append("LOCAL_GATED_NOT_INPUT entry %r is named by no gated task: a dead entry would pre-allow a future path" % p)
    return out


# ----------------------------------------------------------------------------------------------
# P5: the ungated local tasks use neither cargo nor `target/` (tier 2).

# Built by concatenation: P5 reads the string constants of every `test_*.py`, this file included, and a
# literal `cargo` or `target/` here would be a hit on the predicate's own source.
CG = "car" + "go"
TG = "tar" + "get"
_CARGO_WORD = re.compile(r"(?<![A-Za-z0-9_-])cargo(?![A-Za-z0-9_-])")
_CARGO_SUB = re.compile(r"(?<![A-Za-z0-9_-])cargo-[A-Za-z0-9]")  # a `cargo-<sub>` binary word, e.g. cargo-sweep
_CARGO_VAR = re.compile(r"\$\{?CARGO(?![A-Za-z0-9_])")  # `$CARGO`, `${CARGO}`
_CARGO_TARGET_DIR = re.compile(r"CARGO_TARGET_DIR")
_TARGET_DIR = re.compile(r"(?<![A-Za-z0-9_.-])target/")
_MISE_RUN = re.compile(r"(?<![A-Za-z0-9_-])mise\s+run(?![A-Za-z0-9_-])")
# `target` as a path segment directly after a shell variable root (`"$root/target"`, `${ROOT}/target`), not after any word.
_VAR_TARGET = re.compile(r"\$\{?[A-Za-z_][A-Za-z0-9_]*\}?/" + TG + r"(?![A-Za-z0-9_.-])")
_SHELL_PATTERNS = (_CARGO_WORD, _CARGO_SUB, _CARGO_VAR, _CARGO_TARGET_DIR, _TARGET_DIR, _VAR_TARGET, _MISE_RUN)


def p5_shell_hits(text):
    """[(line number, line)] of a shell text's non-comment lines that name `cargo` (as a word, a `cargo-<sub>`
    word, `$CARGO` or `CARGO_TARGET_DIR`), a `target/`, a `<$var>/target` segment, or `mise run`."""
    return [
        (n, l.strip())
        for n, l in enumerate(text.split("\n"), 1)
        if not l.lstrip().startswith("#") and any(pat.search(l) for pat in _SHELL_PATTERNS)
    ]


def p5_python_hits(text):
    """[(line number, constant)] of the string constants of a Python text that look like a cargo call or a
    `target` directory. Constants, not lines: a fixture string that merely contains `cargo` is not one."""
    out = []
    for node in ast.walk(ast.parse(text)):
        if isinstance(node, ast.Constant) and isinstance(node.value, str):
            v = node.value
            cargo = v == CG or v.startswith(CG + " ")
            target = v in (TG, TG + "/") or v.startswith(TG + "/") or ("/" + TG + "/") in v or v.endswith("/" + TG)
            if cargo or target:
                out.append((node.lineno, v))
    return out


def p5_population(mise_text, tracked, ls, members=UNGATED_MEMBERS):
    """({path: why it is in the population}, problems) for P5.

    The ungated tasks are `ci-run.depends` without `ci-gated`. Each one's entry script is read from its `run`
    (`bash <tracked path>`, nothing else); its members come from `ls(pathspec)` over the pathspec in
    `members`. No literal names an entry: the `run` strings of `mise.toml` do."""
    try:
        tasks = load_mise_tasks(mise_text)
    except MiseError as e:
        return {}, [str(e)]
    graph = tasks.get("ci-run")
    deps = graph.get("depends") if isinstance(graph, dict) else None
    if not isinstance(deps, list) or not all(isinstance(d, str) for d in deps):
        return {}, ["[tasks.ci-run].depends is not a list of strings"]
    roots = [d for d in deps if d != "ci-gated"]
    runs, out = task_closure(tasks, roots)
    for extra in sorted(set(runs) - set(roots)):
        out.append("ungated task %r is reached through `depends` of an ungated task: list it in ci-run.depends or move it" % extra)
    tracked_set = set(tracked)
    population = {}
    for task in sorted(roots):
        if task not in members:
            out.append("ungated task %r has no row in UNGATED_MEMBERS: add the pathspec of the files it runs" % task)
            continue
        if task not in runs:
            continue
        words = (runs[task] or "").split()
        if len(words) != 2 or words[0] != "bash" or words[1] not in tracked_set:
            out.append("ungated task %r: its `run` %r is not `bash <tracked path>`, so its entry script cannot be read" % (task, runs[task]))
            continue
        population[words[1]] = "entry of %s" % task
        found = ls(members[task])
        if not found:
            out.append("ungated task %r: pathspec %r lists no file" % (task, members[task]))
        for f in found:
            population.setdefault(f, "member of %s" % task)
    return population, out


def p5_problems(mise_text, tracked, read, ls, members=UNGATED_MEMBERS):
    """P5: every file an ungated local task runs names neither cargo nor `target/`. A `.py` file is read by
    its string constants, anything else by its non-comment lines."""
    population, out = p5_population(mise_text, tracked, ls, members)
    return out + p5_file_problems(population, read)


def p5_file_problems(population, read):
    """The P5 problems of the files of a population (see `p5_problems`)."""
    out = []
    for path, why in sorted(population.items()):
        try:
            hits = p5_python_hits(read(path)) if path.endswith(".py") else p5_shell_hits(read(path))
        except SyntaxError as e:
            out.append("%s (%s) does not parse: %s" % (path, why, e))
            continue
        for n, line in hits:
            out.append("%s:%d (%s) uses cargo or target/: %r" % (path, n, why, line))
    return out


# ----------------------------------------------------------------------------------------------
# Tests.


class TestLiveScope(unittest.TestCase):
    """The live tree is green for P3 (a) and P5, and each check names a known hit so green is not vacuous."""

    @classmethod
    def setUpClass(cls):
        cls.paths = tracked_paths()
        cls.filters = live_filters()
        cls.read = staticmethod(functools.lru_cache(maxsize=None)(_read_live))

    def test_P3a_gated_local_tasks_read_only_paths_their_key_hits(self):
        mise = _read_live("mise.toml")
        self.assertEqual(p3a_problems(mise, self.filters, self.paths, self.read), [])
        tasks = load_mise_tasks(mise)
        runs, problems = task_closure(tasks, ["ci-rust"])
        self.assertEqual(problems, [])
        # Known hits: the closure reaches the aggregate `lint` (no run) and its members, and the scripts the
        # runs name, among them one only the allow list keeps green.
        self.assertIn("lint", runs)
        self.assertIsNone(runs["lint"])
        self.assertIn("lint-clippy", runs)
        names = p3a_closure(runs, self.paths, self.read)
        for p in ("scripts/doc-changed.sh", "scripts/ci_change_set.py", "scripts/check-fixture-boundary.sh", "scripts/ci-sweep.sh", "Cargo.toml"):
            self.assertIn(p, names)
        self.assertEqual(task_closure(tasks, ["deny"])[1], [])
        # The `config` list without `mise.toml` (the local `deny` is defined there) is red.
        old = dict(self.filters, config=[e for e in self.filters["config"] if e != "mise.toml"])
        got = p3a_problems(mise, old, self.paths, self.read)
        self.assertEqual(len(got), 1, got)
        self.assertIn("task deny (key config) is defined in mise.toml", got[0])
        # The filter without `scripts/doc-changed.sh` (as before PR-b) or the allow list without the sweep is red.
        old = dict(self.filters, rust=[e for e in self.filters["rust"] if e != "scripts/doc-changed.sh"])
        got = p3a_problems(mise, old, self.paths, self.read)
        self.assertEqual(len(got), 1, got)
        self.assertIn("scripts/doc-changed.sh", got[0])
        got = p3a_problems(mise, self.filters, self.paths, self.read, allow=())
        self.assertEqual(len(got), 3, got)
        self.assertIn(".tool-versions", got[0])
        self.assertIn("scripts/ci-sweep.sh", got[1])
        self.assertIn("scripts/ci_change_set.py", got[2])
        # The same without the change set's entry: the module `scripts/doc-changed.sh` names is red.
        got = p3a_problems(mise, self.filters, self.paths, self.read, allow=tuple(e for e in LOCAL_GATED_NOT_INPUT if e[0] != "scripts/ci_change_set.py"))
        self.assertEqual(len(got), 1, got)
        self.assertIn("scripts/ci_change_set.py", got[0])

    def test_P5_ungated_tasks_use_neither_cargo_nor_target(self):
        mise = _read_live("mise.toml")
        population, problems = p5_population(mise, self.paths, tracked_paths)
        self.assertEqual(problems, [])
        self.assertEqual(p5_file_problems(population, self.read), [])
        # Known hits: the entries are derived from `mise.toml`, and the members are listed.
        self.assertEqual(population["scripts/trip-wires.sh"], "entry of trip-wires")
        self.assertEqual(population["scripts/python-suites.sh"], "entry of tools-test")
        # Every wire the driver requires is a member (not a count: the tooling review's C3 cut the K2
        # wire's eight harness files, and a floor sized to them went red on the cut).
        m = re.search(r'^REQUIRED_WIRES="([^"]*)"', self.read("scripts/trip-wires.sh"), re.M)
        self.assertIsNotNone(m, "scripts/trip-wires.sh has no REQUIRED_WIRES block")
        required = m.group(1).split()
        self.assertTrue(required)
        for w in required:
            self.assertEqual(population.get(".claude/tools/" + w), "member of trip-wires", w)
        # A known member, not a count (a floor goes red when a suite is cut to a smoke): this file runs as
        # a tools-test member, so the pathspec must list it.
        self.assertEqual(population.get("scripts/test_ci_scope_graph.py"), "member of tools-test")
        # The predicate is not blind: it names the cargo lines of the two gated scripts.
        self.assertEqual([n for n, _ in p5_shell_hits(self.read("scripts/ci-sweep.sh"))], [17, 18, 19, 23, 24])
        self.assertEqual([n for n, _ in p5_shell_hits(self.read("scripts/doc-changed.sh"))], [51, 57, 84, 103])  # 84: the go-full list names `.cargo/config`
        # The tools-test pathspec is the driver's own.
        self.assertIn(DRIVER_PATHSPEC_LINE, self.read(DRIVER).split("\n"))
        self.assertEqual(DRIVER_PATHSPEC_LINE, 'MEMBER_PATHSPEC = "%s"' % UNGATED_MEMBERS["tools-test"])


# ----------------------------------------------------------------------------------------------
# Synthetic cases for the shared loader and closure, P3 (a) and P5.


def mise_doc(**tasks):
    """A mise.toml text: each keyword is a task, its value the table's body (TOML lines)."""
    return "".join("[tasks.%s]\n%s\n\n" % (name.replace("_", "-"), body) for name, body in tasks.items())


class TestSharedMiseReader(unittest.TestCase):
    def test_loader(self):
        self.assertEqual(load_mise_tasks(mise_doc(a='run = "x"')), {"a": {"run": "x"}})
        for bad in ("[tasks", "x = 1\n", "tasks = 1\n"):
            with self.assertRaises(MiseError, msg=bad):
                load_mise_tasks(bad)

    def test_closure_follows_depends_and_reads_aggregates(self):
        tasks = load_mise_tasks(mise_doc(top='depends = ["agg"]', agg='depends = ["leaf-a", "leaf-b"]', leaf_a='run = "bash scripts/a.sh"', leaf_b='run = "%s x"' % CG))
        runs, problems = task_closure(tasks, ["top"])
        self.assertEqual(problems, [])
        self.assertEqual(runs, {"top": None, "agg": None, "leaf-a": "bash scripts/a.sh", "leaf-b": CG + " x"})

    def test_unreadable_forms_are_named(self):
        for body, why in (
            ('run = ["bash scripts/x.sh"]', "`run` that is not a string"),
            ('run = [{ task = "y" }]', "`run` that is not a string"),
            ('file = "scripts/x.sh"', "`file`"),
            ('run = "x"\nrun_windows = "y"', "`run_windows`"),
            ('run = "x"\ndepends_post = ["y"]', "`depends_post`"),
            ('run = "x"\ndepends = [{ task = "y" }]', "`depends` that is not a list of strings"),
            ('run = "x"\ndepends = "y"', "`depends` that is not a list of strings"),
        ):
            tasks = load_mise_tasks(mise_doc(top='depends = ["t"]', t=body))
            runs, problems = task_closure(tasks, ["top"])
            self.assertEqual(len(problems), 1, (body, problems))
            self.assertIn("'t'", problems[0])
            self.assertIn(why.split("`")[1] if why.startswith("`") else why, problems[0], body)
        runs, problems = task_closure(load_mise_tasks(mise_doc(top='depends = ["nope"]')), ["top"])
        self.assertEqual(len(problems), 1)
        self.assertIn("'nope'", problems[0])
        # a `[[tasks.x]]` array is not a table either
        self.assertEqual(len(task_closure(load_mise_tasks('[[tasks.t]]\nrun = "x"\n'), ["t"])[1]), 1)


class TestP3a(unittest.TestCase):
    TRACKED = ["Cargo.toml", "deny.toml", "mise.toml", "scripts/a.sh", "scripts/b.sh", "scripts/c.sh", "scripts/sweep.sh", "x/y.py"]
    FILTERS = {"rust": ["Cargo.toml", "scripts/a.sh", "mise.toml"], "config": ["Cargo.toml", "deny.toml", "mise.toml"]}
    ALLOW = (("scripts/sweep.sh", "a sweep"),)

    def mise(self, **extra):
        tasks = dict(
            ci_rust='depends = ["lint", "step"]\nrun = "bash scripts/sweep.sh"',
            lint='depends = ["lint-x"]',
            lint_x='run = "cargo clippy"',
            step='run = "bash scripts/a.sh"',
            deny='run = "cargo deny check"',
        )
        tasks.update(extra)
        return mise_doc(**tasks)

    def p3a(self, mise=None, files=None, filters=None, allow=ALLOW, tracked=None):
        files = files or {}
        return p3a_problems(mise or self.mise(), filters or self.FILTERS, tracked or self.TRACKED, lambda p: files.get(p, ""), allow=allow)

    def test_green(self):
        self.assertEqual(self.p3a(), [])
        # a comment-only line names nothing; a cycle terminates
        self.assertEqual(self.p3a(files={"scripts/a.sh": "# bash scripts/b.sh\nbash scripts/a.sh\n"}), [])

    def test_reds(self):
        got = self.p3a(self.mise(step='run = "bash scripts/b.sh"'))  # a name in a run string
        self.assertEqual(len(got), 1, got)
        self.assertIn("scripts/b.sh", got[0])
        got = self.p3a(self.mise(lint_x='run = "bash scripts/b.sh"'))  # two levels down the depends
        self.assertEqual(len(got), 1, got)
        got = self.p3a(files={"scripts/a.sh": "bash scripts/b.sh\n"})  # a script's text
        self.assertEqual(len(got), 1, got)
        self.assertIn("(in scripts/a.sh)", got[0])
        got = self.p3a(files={"scripts/a.sh": "bash scripts/c.sh\n", "scripts/c.sh": "cat x/y.py\n"})  # three levels
        self.assertEqual(len(got), 2, got)
        # the gated key decides: deny reading a rust-only script is red, ci-rust reading it is not
        self.assertEqual(len(self.p3a(self.mise(deny='run = "bash scripts/a.sh"'))), 1)

    def test_mise_toml_is_read_by_every_gated_task(self):
        # `mise.toml` defines the task: each gated task's key must hit it.
        for key in ("rust", "config"):
            filters = dict(self.FILTERS, **{key: [e for e in self.FILTERS[key] if e != "mise.toml"]})
            got = self.p3a(filters=filters)
            self.assertEqual(len(got), 1, (key, got))
            self.assertIn("mise.toml", got[0])
            self.assertIn("(key %s)" % key, got[0])

    def test_allow_list_discipline(self):
        got = self.p3a(allow=())
        self.assertEqual(len(got), 1, got)
        self.assertIn("scripts/sweep.sh", got[0])
        got = self.p3a(allow=self.ALLOW + (("scripts/c.sh", "nobody names it"),))
        self.assertEqual(len(got), 1, got)
        self.assertIn("dead entry", got[0])
        got = self.p3a(allow=(("scripts/sweep.sh", " "),))
        self.assertEqual(len(got), 1, got)
        self.assertIn("no reason", got[0])
        got = self.p3a(filters=dict(self.FILTERS, rust=self.FILTERS["rust"] + ["scripts/sweep.sh"]))
        self.assertEqual(len(got), 1, got)
        self.assertIn("remove it from the allow list", got[0])

    def test_form_reds_in_the_second_level(self):
        for step in ('run = ["bash scripts/a.sh"]', 'run = [{ task = "z" }]', 'file = "scripts/a.sh"', 'run = "x"\nrun_windows = "y"',
                     'run = "x"\ndepends = [{ task = "z" }]', 'run = "x"\ndepends_post = ["z"]'):
            got = self.p3a(self.mise(step=step))
            self.assertEqual(len(got), 1, (step, got))
            self.assertIn("'step'", got[0])
        got = self.p3a(self.mise(step='depends = ["no-such"]'))
        self.assertEqual(len(got), 1, got)
        self.assertIn("'no-such'", got[0])

    def test_aggregate_tasks(self):
        # live shape: `lint` has no run and no file; green. Its depends are followed: a name under it is read.
        self.assertEqual(self.p3a(), [])
        got = self.p3a(self.mise(lint_x='run = "bash scripts/c.sh"'))
        self.assertEqual(len(got), 1, got)
        self.assertIn("scripts/c.sh", got[0])

    def test_name_boundaries_are_p3s(self):
        for run in ('bash ./scripts/b.sh', 'bash "$root/scripts/b.sh"', 'bash "${ROOT}/scripts/b.sh"'):
            self.assertEqual(len(self.p3a(self.mise(step='run = "%s"' % run.replace('"', '\\"')))), 1, run)
        for run in ("bash xscripts/b.sh", "bash scripts/b.sh.bak"):
            self.assertEqual(self.p3a(self.mise(step='run = "%s"' % run)), [], run)

    def test_unparsable_mise_toml(self):
        self.assertEqual(len(self.p3a(mise="[tasks")), 1)


class TestP5(unittest.TestCase):
    TRACKED = ["scripts/trip-wires.sh", "scripts/python-suites.sh", ".claude/tools/x-trip-wire.sh", "scripts/test_x.py", "scripts/x-suites.sh", "mise.toml"]
    LS = {
        ":(glob)**/*trip-wire*.sh": [".claude/tools/x-trip-wire.sh", "scripts/trip-wires.sh"],
        ":(glob)**/test_*.py": ["scripts/test_x.py"],
    }

    def mise(self, trip='run = "bash scripts/trip-wires.sh"', tools='run = "bash scripts/python-suites.sh"', depends='["ci-gated", "trip-wires", "tools-test"]', extra=""):
        return mise_doc(ci_run="depends = %s" % depends, trip_wires=trip, tools_test=tools, ci_gated='run = "bash scripts/ci-scope.sh"') + extra

    def p5(self, mise=None, files=None, tracked=None, ls=None):
        files = files or {}
        return p5_problems(mise or self.mise(), tracked or self.TRACKED, lambda p: files.get(p, ""), lambda spec: (ls or self.LS)[spec])

    def test_green_and_near_misses(self):
        self.assertEqual(self.p5(), [])
        files = {
            ".claude/tools/x-trip-wire.sh": "# cargo build\necho nltarget/ nlcargo-deny\nls scratch/target.txt\n",
            "scripts/test_x.py": 'FIXTURE = "run: cargo check\\n"\nTEXT = "the target of the move"\n',
        }
        self.assertEqual(self.p5(files=files), [])

    def test_shell_patterns_positive_and_negative(self):
        for hit in ("cargo-sweep --recursive", "x && cargo-sweep", 'echo "$CARGO" build', "${CARGO} test", "export CARGO_TARGET_DIR=/x",
                    "mise run ci-rust", "  mise   run deny", "x && mise run y",
                    'cd "$root/' + TG + '"', "ls ${ROOT}/" + TG, "x=$a/" + TG + " y"):
            self.assertEqual(len(p5_shell_hits(hit)), 1, hit)
        for miss in ("echo nlcargo-sweep", "echo $CARGO_HOME", "echo $CARGOS", "echo mised run", "echo premise run", "mise tasks", "# mise run x",
                     "echo mise-run", "echo mise runner",
                     "ln -s 'harmless/" + TG + "' entry", "ls $root/" + TG + ".txt", "ls $root/" + TG + "s", "ls $root/" + TG + "-x", "ls foo/" + TG):
            self.assertEqual(p5_shell_hits(miss), [], miss)

    def test_reds_in_members(self):
        cases = {
            ".claude/tools/x-trip-wire.sh": [CG + " metadata --format-version 1\n", "ls target/debug\n", "  cargo\n", CG + "-sweep\n", 'x="$CARGO"\n', "CARGO_" + TG.upper() + "_DIR=y\n", "mi" + "se run ci\n"],
            "scripts/test_x.py": ['import subprocess\nsubprocess.run(["cargo", "metadata"])\n', 'import subprocess\nsubprocess.run("cargo test", shell=True)\n',
                                  'P = "target/debug/x"\n', 'P = "a/' + TG + '/x"\n', 'P = "a/target"\n'],
            "scripts/trip-wires.sh": ["exec cargo test\n"],
            "scripts/python-suites.sh": [TG + "/x\n"],
        }
        for path, texts in cases.items():
            for t in texts:
                got = self.p5(files={path: t})
                self.assertEqual(len(got), 1, (path, t, got))
                self.assertIn(path, got[0])

    def test_entry_is_derived_from_run(self):
        for tools in ('run = "python3 scripts/python-suites.sh"', 'run = "bash scripts/python-suites.sh --x"', 'run = "bash scripts/no-such.sh"', 'run = ["bash scripts/python-suites.sh"]'):
            got = self.p5(self.mise(tools=tools))
            self.assertEqual(len(got), 1, (tools, got))
            self.assertIn("tools-test", got[0])
        # a known hit: point tools-test at a synthetic entry, and its lines are read
        got = self.p5(self.mise(tools='run = "bash scripts/x-suites.sh"'), files={"scripts/x-suites.sh": "echo ok\ncargo metadata\n"})
        self.assertEqual(len(got), 1, got)
        self.assertIn("scripts/x-suites.sh:2", got[0])
        self.assertIn("entry of tools-test", got[0])

    def test_task_table_is_closed(self):
        got = self.p5(self.mise(depends='["ci-gated", "trip-wires", "tools-test", "newbie"]', extra=mise_doc(newbie='run = "bash scripts/x-suites.sh"')))
        self.assertEqual(len(got), 1, got)
        self.assertIn("'newbie'", got[0])
        # an ungated task that has `depends` of its own
        got = self.p5(self.mise(tools='run = "bash scripts/python-suites.sh"\ndepends = ["trip-wires"]'))
        self.assertEqual(got, [])  # a root reached again is not a new task
        got = self.p5(self.mise(tools='run = "bash scripts/python-suites.sh"\ndepends = ["helper"]', extra=mise_doc(helper='run = "bash scripts/x-suites.sh"')))
        self.assertEqual(len(got), 1, got)
        self.assertIn("'helper'", got[0])
        # a pathspec that lists nothing
        got = self.p5(ls={":(glob)**/*trip-wire*.sh": [], ":(glob)**/test_*.py": ["scripts/test_x.py"]})
        self.assertEqual(len(got), 1, got)
        self.assertIn("lists no file", got[0])

    def test_shared_loader_reds_are_the_same_in_p3a_and_p5(self):
        broken = "[tasks"
        a = p3a_problems(broken, {"rust": [], "config": []}, [], lambda p: "")
        self.assertEqual(a, self.p5(mise=broken))
        self.assertEqual(len(a), 1)
        # a form red on the ungated side is the closure function's own message
        got = self.p5(self.mise(trip='run = ["bash scripts/trip-wires.sh"]'))
        self.assertEqual(len(got), 1, got)
        self.assertEqual(got[0], task_closure(load_mise_tasks(self.mise(trip='run = ["bash scripts/trip-wires.sh"]')), ["trip-wires"])[1][0])
        got = self.p5(self.mise(trip='file = "scripts/trip-wires.sh"'))
        self.assertEqual(len(got), 1, got)
        self.assertIn("`file`", got[0])


if __name__ == "__main__":
    unittest.main()
