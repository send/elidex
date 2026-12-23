"""Readers for `.github/workflows/ci.yml` and `mise.toml` (slice A-iii; python-pin PR-1).

Used only by `test_python_suites_ci.py` (which also pins the `changes` job and the path-filter file,
`gate_problems`, and the record of the real dorny run, `e4_problems`) and `test_python_suites_gates.py`
(the jobs that end with the comparison,
`gate_job_problems` and `nextest_problems`). `ci.yml` is read as text (no stdlib YAML parser exists
on any version): the YAML reader models a stated subset and raises `ReaderError` naming the line
on anything else inside the regions it reads; its grammar is stated on the reader. `mise.toml` is
read with `tomllib`, which every interpreter the driver admits has. Not a set member, no tests,
no entry point.
"""

from __future__ import annotations

import datetime
import re
import tomllib

class ReaderError(Exception):
    """An unmodelled construct inside a region the pins read: red, naming the line."""

    def __init__(self, lineno, why, text):
        super().__init__("line %d: %s: %r" % (lineno, why, text))
        self.lineno = lineno


class YScalar(str):
    lineno = 0
    style = "plain"  # plain | quoted | block | null


class YMap(dict):
    lineno = 0


class YSeq(list):
    lineno = 0


def _scalar(value, lineno, style):
    s = YScalar(value)
    s.lineno = lineno
    s.style = style
    return s


_YKEY = re.compile(r"""^(?:"([^"\\]*)"|'([^']*)'|([A-Za-z0-9_][A-Za-z0-9_.-]*))[ ]*:(?=[ ]|$)""")
_BLOCK_HEADER = re.compile(r"^[|>][+-]?$")
_BAD_PLAIN_START = set("&*!{}[]|>'\"%@`,#")


def _key(km):
    """The key text of a `_YKEY` match, whichever alternative matched."""
    return next(g for g in km.groups() if g is not None)


class _YamlSubset:
    """Block-style YAML, the subset GitHub workflows in this repository use.

    Modelled: block mappings and sequences (`- ` items, incl. a sequence at
    its parent key's indent); keys that are plain `[A-Za-z0-9_][A-Za-z0-9_.-]*`
    or single-line quoted; values that are plain scalars on one line, quoted
    scalars closed on the same line, one-line flow sequences of such scalars,
    or block scalars with header `|` `>` `|-` `>-` `|+` `>+` (the body is text).
    Full-line and trailing ` #` comments. Everything else -- anchors, aliases,
    tags, explicit `?` keys, merge keys `<<`, flow mappings, multi-line flow
    or quoted or plain scalars, indentation indicators, tabs, duplicate keys,
    nested `- -` -- raises ReaderError naming the line (fail closed)."""

    def __init__(self, lines):
        self.lines = lines  # [(lineno, raw)]
        self.i = 0

    def _peek(self):
        while self.i < len(self.lines):
            lineno, raw = self.lines[self.i]
            content = raw.lstrip(" ")
            if not content.strip() or content.startswith("#"):
                self.i += 1
                continue
            if raw[: len(raw) - len(content)].count("\t") or content.startswith("\t"):
                raise ReaderError(lineno, "tab indentation", raw)
            return lineno, len(raw) - len(content), content.rstrip("\n").rstrip()
        return None

    @staticmethod
    def _is_item(content):
        return content == "-" or content.startswith("- ")

    def parse(self):
        p = self._peek()
        if p is None:
            return None
        node = self.block()
        rest = self._peek()
        if rest is not None:
            lineno, _, content = rest
            raise ReaderError(lineno, "unexpected indentation", content)
        return node

    def block(self):
        lineno, ind, content = self._peek()
        return self.seq(ind) if self._is_item(content) else self.mapping(ind)

    def mapping(self, indent, first=None):
        m = YMap()
        if first is not None:
            m.lineno = first[2]
            self._entry(m, indent, *first)
        while True:
            p = self._peek()
            if p is None or p[1] < indent:
                break
            lineno, ind, content = p
            if ind > indent:
                raise ReaderError(lineno, "unexpected indentation", content)
            if self._is_item(content):
                break
            km = _YKEY.match(content)
            if km is None:
                raise ReaderError(lineno, "unmodelled key-position construct", content)
            self.i += 1
            if not m:
                m.lineno = lineno
            key = _key(km)
            self._entry(m, indent, key, content[km.end():], lineno)
        return m

    def _entry(self, m, indent, key, rest, lineno):
        if key in m:
            raise ReaderError(lineno, "duplicate key %r" % key, key)
        m[key] = self.value(rest, indent, lineno)

    def value(self, rest, indent, lineno):
        v = rest.strip(" ")
        if v == "" or v.startswith("#"):
            p = self._peek()
            if p is not None and p[1] > indent:
                return self.block()
            if p is not None and p[1] == indent and self._is_item(p[2]):
                return self.seq(indent)
            return _scalar("", lineno, "null")
        if v[0] in "|>":
            header = v.split(" #", 1)[0].strip()
            if not _BLOCK_HEADER.match(header):
                raise ReaderError(lineno, "unmodelled block-scalar header", v)
            body = []
            while self.i < len(self.lines):
                ln, raw = self.lines[self.i]
                c = raw.lstrip(" ")
                if c.strip() and len(raw) - len(c) <= indent:
                    break
                body.append(raw)
                self.i += 1
            return _scalar("\n".join(body), lineno, "block")
        node = self.inline(v, lineno)
        p = self._peek()
        if p is not None and p[1] > indent:
            raise ReaderError(p[0], "unmodelled continuation", p[2])
        return node

    @staticmethod
    def _quoted(s, lineno):
        """s starts with a quote; return (value, rest)."""
        q = s[0]
        i = 1
        out = []
        while i < len(s):
            c = s[i]
            if q == "'" and c == "'":
                if s[i + 1 : i + 2] == "'":
                    out.append("'")
                    i += 2
                    continue
                return "".join(out), s[i + 1 :]
            if q == '"' and c == "\\":
                if s[i + 1 : i + 2] in ('"', "\\"):
                    out.append(s[i + 1])
                    i += 2
                    continue
                raise ReaderError(lineno, "unmodelled escape", s)
            if q == '"' and c == '"':
                return "".join(out), s[i + 1 :]
            out.append(c)
            i += 1
        raise ReaderError(lineno, "quoted scalar not closed on its line", s)

    @staticmethod
    def _tail_ok(rest):
        r = rest.strip(" ")
        return r == "" or r.startswith("#")

    def inline(self, v, lineno):
        if v[0] in "'\"":
            val, rest = self._quoted(v, lineno)
            if not self._tail_ok(rest):
                raise ReaderError(lineno, "text after a quoted scalar", v)
            return _scalar(val, lineno, "quoted")
        if v[0] == "[":
            return self.flow_seq(v, lineno)
        if v[0] in _BAD_PLAIN_START or v[:2] in ("- ", "? ", ": ") or v in ("-", "?", ":"):
            raise ReaderError(lineno, "unmodelled value-position construct", v)
        text = v
        cut = re.search(r"[ ]#", text)
        if cut:
            text = text[: cut.start()]
        text = text.rstrip(" ")
        if ": " in text or text.endswith(":"):
            raise ReaderError(lineno, "mapping indicator inside a plain scalar", v)
        return _scalar(text, lineno, "plain")

    def flow_seq(self, v, lineno):
        s = YSeq()
        s.lineno = lineno
        body = v[1:]
        after_item = False
        while True:
            body = body.lstrip(" ")
            if body.startswith("]"):
                if s and not after_item:
                    raise ReaderError(lineno, "trailing comma in a flow sequence", v)
                if not self._tail_ok(body[1:]):
                    raise ReaderError(lineno, "text after a flow sequence", v)
                return s
            if body == "" or body.startswith("#"):
                raise ReaderError(lineno, "flow sequence not closed on its line", v)
            if body[0] in "'\"":
                val, body = self._quoted(body, lineno)
                s.append(_scalar(val, lineno, "quoted"))
            else:
                m = re.match(r"[^,\]\[{}#'\"&*!|>%@`:]+", body)
                if m is None or not m.group(0).strip():
                    raise ReaderError(lineno, "unmodelled flow-sequence item", v)
                s.append(_scalar(m.group(0).strip(), lineno, "plain"))
                body = body[m.end():]
            after_item = True
            body = body.lstrip(" ")
            if body.startswith(","):
                body = body[1:]
                after_item = False
            elif not body.startswith("]"):
                raise ReaderError(lineno, "unmodelled flow-sequence syntax", v)

    def seq(self, indent):
        s = YSeq()
        while True:
            p = self._peek()
            if p is None or p[1] < indent:
                break
            lineno, ind, content = p
            if ind > indent:
                raise ReaderError(lineno, "unexpected indentation", content)
            if not self._is_item(content):
                break
            self.i += 1
            if not s:
                s.lineno = lineno
            rest = content[1:]
            pad = len(rest) - len(rest.lstrip(" "))
            rest = rest.lstrip(" ")
            col = indent + 1 + pad
            if rest == "" or rest.startswith("#"):
                p2 = self._peek()
                if p2 is not None and p2[1] > indent:
                    s.append(self.block())
                else:
                    s.append(_scalar("", lineno, "null"))
                continue
            if self._is_item(rest):
                raise ReaderError(lineno, "unmodelled nested compact sequence", content)
            km = _YKEY.match(rest)
            if km is not None:
                key = _key(km)
                s.append(self.mapping(col, first=(key, rest[km.end():], lineno)))
            else:
                s.append(self.value(rest, indent, lineno))
        return s


class Workflow:
    """Reads `ci.yml`'s workflow-level `on:` block and named job regions.

    Region bounds come from a raw scan: top-level keys are lines at indent 0,
    jobs are the lines at the indent of the first key under `jobs:`; comment
    and blank lines never bound a region. Only the regions asked for are
    parsed, with `_YamlSubset`. A top-level line that is not a modelled key,
    a top-level key outside `WORKFLOW_KEYS` (an allowlist: `defaults:` would
    change how a `run:` is interpreted), or a line at job indent that is not a
    modelled key, is red."""

    def __init__(self, text):
        self.lines = list(enumerate(text.splitlines(), 1))
        self.top = {}
        order = []
        for idx, (lineno, raw) in enumerate(self.lines):
            if not raw.strip() or raw.lstrip(" ").startswith("#") or raw[0] == " ":
                continue
            km = _YKEY.match(raw)
            if km is None:
                raise ReaderError(lineno, "unmodelled top-level construct", raw)
            key = _key(km)
            if key in self.top:
                raise ReaderError(lineno, "duplicate top-level key %r" % key, raw)
            if key not in WORKFLOW_KEYS:
                raise ReaderError(lineno, "workflow-level key %r is not in the allowlist" % key, raw)
            self.top[key] = idx
            order.append(idx)
        self.top_end = {}
        for a, b in zip(order, order[1:] + [len(self.lines)]):
            self.top_end[a] = b
        self.jobs = {}
        if "jobs" in self.top:
            start, end = self.top["jobs"], self.top_end[self.top["jobs"]]
            first_raw = self.lines[start][1]
            head = _YKEY.match(first_raw)
            if head is None:
                raise ReaderError(self.lines[start][0], "unmodelled jobs: line", first_raw)
            if head.end() < len(first_raw.split(" #")[0].rstrip()):
                raise ReaderError(self.lines[start][0], "jobs: must be a block mapping", first_raw)
            job_indent = None
            heads = []
            for idx in range(start + 1, end):
                lineno, raw = self.lines[idx]
                c = raw.lstrip(" ")
                if not c.strip() or c.startswith("#"):
                    continue
                ind = len(raw) - len(c)
                if job_indent is None:
                    job_indent = ind
                if ind < job_indent:
                    raise ReaderError(lineno, "unexpected dedent under jobs:", raw)
                if ind == job_indent:
                    km = _YKEY.match(c)
                    if km is None:
                        raise ReaderError(lineno, "unmodelled job-position construct", raw)
                    name = _key(km)
                    if name in self.jobs:
                        raise ReaderError(lineno, "duplicate job %r" % name, raw)
                    heads.append((name, idx))
                    self.jobs[name] = None
            bounds = [h[1] for h in heads] + [end]
            for (name, idx), stop in zip(heads, bounds[1:]):
                self.jobs[name] = (idx, stop)

    def _parse(self, a, b):
        node = _YamlSubset(self.lines[a:b]).parse()
        return node

    def on(self):
        if "on" not in self.top:
            raise ReaderError(0, "no workflow-level on: block", "")
        idx = self.top["on"]
        node = self._parse(idx, self.top_end[idx])
        if not isinstance(node, dict):
            raise ReaderError(0, "empty workflow-level on: block", "")
        return node["on"]

    def env(self):
        """The workflow-level `env:` mapping, or None when absent."""
        if "env" not in self.top:
            return None
        idx = self.top["env"]
        return self._parse(idx, self.top_end[idx])["env"]

    def job(self, name):
        """The job's parsed mapping, or None when the job is absent."""
        span = self.jobs.get(name)
        if span is None:
            return None
        node = self._parse(*span)
        if not isinstance(node, dict):
            raise ReaderError(0, "empty job %r" % name, "")
        return node[name]


DRIVER_REL = "scripts/python-suites.sh"
DRIVER_ARGVS = (
    ["bash", DRIVER_REL],
    ["sh", DRIVER_REL],
    [DRIVER_REL],
    ["./" + DRIVER_REL],
    ["mise", "run", "tools-test"],
)
# The allowlists. Each admits what today's ci.yml uses; the two step allowlists
# also admit inert labels whether or not a step uses them (`name` / `id` on both,
# `timeout-minutes` on the driver step). Any other key is red, so a key that could mask the driver's exit or alter its shell / Python
# (job `defaults:` / `env:` / `continue-on-error`, workflow `defaults:`,
# `needs` / `if`, BASH_ENV, PYTHON*, proxy variables, ...) is refused without
# being named.
WORKFLOW_KEYS = {"name", "on", "concurrency", "permissions", "env", "jobs"}
TOOLS_JOB_KEYS = {"name", "runs-on", "timeout-minutes", "steps"}
WORKFLOW_ENV_KEYS = {"CARGO_TERM_COLOR", "CARGO_INCREMENTAL"}  # neither touches the shell or Python
DRIVER_STEP_KEYS = {"name", "id", "run", "timeout-minutes"}
SETUP_STEP_KEYS = {"name", "id", "uses", "with"}
PIN_FILE_INPUT = "python-version-file"
PIN_FILE = ".tool-versions"


def driver_is_command(cmd):
    """D1: the driver is the whole command -- argv[0], or the argument after
    bash / sh -- with no shell syntax at all (so nothing can mask its exit)."""
    return cmd.split() in DRIVER_ARGVS


def job_key_problems(job):
    """D1 / Q8: every job key outside the `tools` job's allowlist."""
    return ["job key %r is not in the tools-job allowlist" % k for k in sorted(set(job) - TOOLS_JOB_KEYS)]


def env_problems(env):
    """D1: every workflow-level `env:` key outside the allowlist (None = no `env:`)."""
    if env is None:
        return []
    if not isinstance(env, YMap):
        return ["workflow env is not a mapping"]
    return ["workflow env key %r is not in the allowlist" % k for k in sorted(set(env) - WORKFLOW_ENV_KEYS)]


def driver_step_index(job):
    """Q6: index of the credited driver step, or None."""
    if not isinstance(job, YMap) or job_key_problems(job):
        return None
    steps = job.get("steps")
    if not isinstance(steps, YSeq):
        return None
    for i, st in enumerate(steps):
        if (
            isinstance(st, YMap)
            and "run" in st
            and not set(st) - DRIVER_STEP_KEYS
            and _plain(st["run"])
            and driver_is_command(st["run"])
        ):
            return i
    return None


TOOLS_RUNS_ON = "ubuntu-24.04"


# What a step before the driver may not do: change where `python3` comes from or what the pin says.
PRE_DRIVER_USES = ("actions/checkout", "actions/setup-python")
PRE_DRIVER_RUN_MARKERS = (".tool-versions", "GITHUB_PATH", "GITHUB_ENV")


def before_driver_problems(steps, di):
    """Every step before the driver: `uses:` only checkout / setup-python (owner/repo compared
    case-insensitively), and no `run:` that names the pin file, $GITHUB_PATH or $GITHUB_ENV."""
    out = []
    for i, st in enumerate(steps):
        if i >= di:
            break
        if not isinstance(st, YMap):
            out.append("step %d before the driver is not a mapping" % i)
            continue
        uses = st.get("uses")
        if uses is not None:
            repo = str(uses).split("@", 1)[0].lower()
            if repo not in PRE_DRIVER_USES:
                out.append("step %d before the driver uses %s: only checkout and setup-python may precede it" % (i, uses))
        run = st.get("run")
        if run is not None:
            for marker in PRE_DRIVER_RUN_MARKERS:
                if marker.lower() in str(run).lower():
                    out.append("step %d before the driver has a run: naming %s (it may change the pin or the interpreter on PATH)" % (i, marker))
    return out


def setup_problems(job, di):
    """I1 x I3: the one leg reads the pin only through `python-version-file`, on the pinned image.

    Red unless: exactly one step whose `uses` starts `actions/setup-python@` exists in the whole
    job (a second one is a second spelling of the interpreter), it precedes the credited driver
    step, its keys are within SETUP_STEP_KEYS, its `with` is a mapping whose key set is exactly
    {python-version-file} and whose value is the plain or quoted scalar `.tool-versions`; and
    `runs-on` is exactly TOOLS_RUNS_ON (`ubuntu-latest` moves between images; the manifest serves builds per image)."""
    problems = []
    if job.get("runs-on") != TOOLS_RUNS_ON:
        problems.append("runs-on is not exactly %s" % TOOLS_RUNS_ON)
    steps = job.get("steps")
    found = []
    if isinstance(steps, YSeq):
        found = [
            i for i, st in enumerate(steps) if isinstance(st, YMap) and str(st.get("uses", "")).lower().startswith("actions/setup-python@")
        ]
    if not found:
        return problems + ["no actions/setup-python step in the job"]
    if len(found) != 1:
        return problems + ["%d actions/setup-python steps: exactly one is allowed (a second is a second spelling of the interpreter)" % len(found)]
    if di is None:
        return problems + ["no credited driver step to follow the actions/setup-python step"]
    if found[0] > di:
        return problems + ["the actions/setup-python step does not precede the driver step"]
    problems += before_driver_problems(steps, di)
    setup = steps[found[0]]
    if set(setup) - SETUP_STEP_KEYS:
        problems.append("the actions/setup-python step has keys outside %s: %s" % (sorted(SETUP_STEP_KEYS), sorted(set(setup) - SETUP_STEP_KEYS)))
    with_ = setup.get("with")
    if not isinstance(with_, YMap) or set(with_) != {PIN_FILE_INPUT}:
        problems.append("the actions/setup-python `with` is not exactly the one key %s" % PIN_FILE_INPUT)
    else:
        val = with_[PIN_FILE_INPUT]
        if not (_plain(val) and str(val) == PIN_FILE):
            problems.append("%s is not exactly the scalar %s" % (PIN_FILE_INPUT, PIN_FILE))
    return problems


def _one_trigger_problems(on, name):
    if not isinstance(on, YMap) or name not in on:
        return ["on: has no %s mapping" % name]
    t = on[name]
    if not isinstance(t, YMap) or set(t) != {"branches"}:
        return ["%s keys are not exactly branches" % name]
    if not (isinstance(t["branches"], YSeq) and list(t["branches"]) == ["main"]):
        return ["%s branches is not exactly [main]" % name]
    return []


def trigger_problems(on):
    """Q8: pull_request and push each carry exactly branches: [main] and nothing
    that narrows them."""
    return _one_trigger_problems(on, "pull_request") + _one_trigger_problems(on, "push")


def tools_problems(text):
    wf = Workflow(text)
    problems = trigger_problems(wf.on())
    job = wf.job("tools")
    if not isinstance(job, YMap) or not job:
        return problems + ["tools job absent or empty"]
    problems += env_problems(wf.env())
    problems += job_key_problems(job)
    di = driver_step_index(job)
    if di is None:
        problems.append("no run: step executes the driver")
    problems += setup_problems(job, di)
    return problems


TOOLS_TEST_RUN = "bash " + DRIVER_REL
CI_RUN_TASK = "ci-run"
CI_RUN = "bash scripts/ci-lock.sh mise run " + CI_RUN_TASK
CI_TASK_KEYS = {"description", "run"}
# `ci-full` is `ci` with the scope decision fixed: the same `run`, plus the one env entry.
CI_FULL_TASK_KEYS = {"description", "env", "run"}
CI_FULL_ENV = {"ELIDEX_CI_SCOPE": "full"}
# The members of the graph task: the two ungated tasks and the gated half's entry. No `depends_post`: the
# sweep is the `run` of `ci-rust` (inside the lock, after the cargo tasks), not a task after the graph.
CI_RUN_TASK_KEYS = {"description", "depends", "hide"}
CI_RUN_REQUIRED = ("tools-test", "trip-wires", "ci-gated")
CI_GATED_TASK_KEYS = {"description", "hide", "run"}
CI_GATED_RUN = "bash scripts/ci-scope.sh"
CI_RUST_TASK_KEYS = {"description", "hide", "depends", "wait_for", "run"}
CI_RUST_RUN = "bash scripts/ci-sweep.sh"
CI_RUST_WAIT_FOR = ["deny"]
TOOLS_TEST_TASK_KEYS = {"description", "run"}
# The mise release the graph's nested `mise run`, `depends`, `wait_for` and the SIGTERM sent on a
# failure were measured on (plan docs/plans/2026-12-scoped-local-ci-pr-b-local-scope.md, 4.4, E1). A PR
# that raises it measures those again on the new release (E1 (d), (e), (e2), (e3), (f)) and says so in its
# body.
MISE_MIN_VERSION = "2026.12.5"


def _str_list(value):
    """True when `value` is a list of strings (the shape of a mise `depends` / `wait_for`)."""
    return isinstance(value, list) and all(isinstance(d, str) for d in value)


def _task_table(tasks, name, allowed, problems, run=None):
    """`tasks[name]` when it is a table, else None; each defect is appended: a key outside `allowed`, and
    (when `run` is given) a `run` that is not exactly `run`."""
    t = tasks.get(name)
    label = "[tasks.%s]" % name
    if not isinstance(t, dict):
        problems.append("%s is not a table" % label)
        return None
    for k in sorted(set(t) - allowed):
        problems.append("%s has key %r outside %s" % (label, k, sorted(allowed)))
    if run is not None and t.get("run") != run:
        problems.append("%s.run is not the string %r" % (label, run))
    return t


def mise_problems(text):
    """Q4 / N7 / N9 over parsed `mise.toml`: the path `[tasks.ci]` -> `[tasks.ci-run]` ->
    `[tasks.tools-test]`, and the tasks the scoped local CI adds around it.

    `min_version` is the string MISE_MIN_VERSION. `tasks` is a table; `tasks.ci` a table with keys
    within CI_TASK_KEYS whose `run` is exactly CI_RUN (the lock wrapper running `mise run ci-run`: a
    `ci` that keeps `depends`, names another task, skips the wrapper or passes `--lock-file` is red);
    `tasks.ci-full` a table with keys within CI_FULL_TASK_KEYS, the same `run`, and `env` exactly
    CI_FULL_ENV (a second graph, or any other value, is red); `tasks[CI_RUN_TASK]` a table with keys
    within CI_RUN_TASK_KEYS (so no `depends_post`) whose `depends` is a list of strings containing
    CI_RUN_REQUIRED -- the task CI_RUN names and the table checked come from the one constant;
    `tasks.ci-gated` a table with keys within CI_GATED_TASK_KEYS whose `run` is exactly CI_GATED_RUN;
    `tasks.ci-rust` a table with keys within CI_RUST_TASK_KEYS, `run` exactly CI_RUST_RUN, `wait_for`
    exactly CI_RUST_WAIT_FOR and `depends` a non-empty list of strings (its members are not pinned: a
    member removed only makes the local net coarser); `tasks.tools-test` a table with keys within
    TOOLS_TEST_TASK_KEYS (an allowlist: `sources`, `outputs`, `env`, `dir` and any future key are red,
    naming it -- mise would skip a task on unchanged `sources`) whose `run` is exactly TOOLS_TEST_RUN.
    The remaining step of the path -- the launcher and wrapper running their command and returning its
    status -- is not visible in TOML; `scripts/test_ci_lock.py` (T2, T7) holds it. A TOML syntax error
    is one problem naming tomllib's message. The install settings are not this reader's (the T5 member
    asserts them, W2)."""
    try:
        doc = tomllib.loads(text)
    except tomllib.TOMLDecodeError as e:
        return ["mise.toml does not parse: %s" % e]
    problems = []
    if doc.get("min_version") != MISE_MIN_VERSION:
        problems.append("mise.toml `min_version` is not the string %r (a table form or another value is red)" % MISE_MIN_VERSION)
    tasks = doc.get("tasks")
    if not isinstance(tasks, dict):
        return problems + ["[tasks] is not a table"]
    _task_table(tasks, "ci", CI_TASK_KEYS, problems, run=CI_RUN)
    full = _task_table(tasks, "ci-full", CI_FULL_TASK_KEYS, problems, run=CI_RUN)
    if full is not None and full.get("env") != CI_FULL_ENV:
        problems.append("[tasks.ci-full].env is not exactly %r" % CI_FULL_ENV)
    name = "[tasks.%s]" % CI_RUN_TASK
    cr = _task_table(tasks, CI_RUN_TASK, CI_RUN_TASK_KEYS, problems)
    if cr is not None:
        deps = cr.get("depends")
        if not (_str_list(deps) and all(r in deps for r in CI_RUN_REQUIRED)):
            problems.append("%s.depends is not a list of strings containing %s" % (name, ", ".join('"%s"' % r for r in CI_RUN_REQUIRED)))
    _task_table(tasks, "ci-gated", CI_GATED_TASK_KEYS, problems, run=CI_GATED_RUN)
    rust = _task_table(tasks, "ci-rust", CI_RUST_TASK_KEYS, problems, run=CI_RUST_RUN)
    if rust is not None:
        if rust.get("wait_for") != CI_RUST_WAIT_FOR:
            problems.append("[tasks.ci-rust].wait_for is not exactly %r" % CI_RUST_WAIT_FOR)
        deps = rust.get("depends")
        if not (_str_list(deps) and deps):
            problems.append("[tasks.ci-rust].depends is not a non-empty list of strings")
    _task_table(tasks, "tools-test", TOOLS_TEST_TASK_KEYS, problems, run=TOOLS_TEST_RUN)
    return problems


# ---------------------------------------------------------------------------------------------
# The path filter: the `changes` job, the gated jobs, `.github/ci-paths.yml` (plan of record:
# docs/plans/2026-12-scoped-local-ci-pr-a-filter-file-complement.md, 4.5).

# The jobs a `changes` output gates (job -> output) and the jobs that run unconditionally. Every job of
# ci.yml is `changes`, `ci-result`, one of these, or red: a new job is classified before it can merge.
GATES = {"check": "rust", "feature-profiles": "rust", "deny": "config"}
UNGATED = ("trip-wires", "tools")
FILTER_FILE = ".github/ci-paths.yml"
CHANGES_JOB = "changes"
# The job-level keys of `changes`: a job-level `if:` or `continue-on-error` would skip every gated job
# while `ci-result` stays green, so no other key is accepted.
CHANGES_JOB_KEYS = {"name", "runs-on", "outputs", "steps"}
DORNY_USES = re.compile(r"dorny/paths-filter@([0-9a-f]{40})")
E4_RECORD_KEYS = {"sha", "tag", "run_id", "date", "log_sha", "observed", "info_newline"}


def _gate_if(output):
    return "needs.changes.outputs.%s == 'true' || github.event_name == 'push'" % output


def _plain(v):
    return isinstance(v, YScalar) and v.style in ("plain", "quoted")


def _is(value, text):
    return _plain(value) and str(value) == text


DORNY_PREFIX = "dorny/paths-filter@"


def _dorny_match(step):
    return DORNY_USES.fullmatch(str(step["uses"]))


def dorny_sha(text):
    """The commit SHA of the `changes` job's `dorny/paths-filter` step, or None when it is not
    exactly `dorny/paths-filter@<40 lowercase hex>`."""
    try:
        job = Workflow(text).job(CHANGES_JOB)
    except ReaderError:
        return None
    steps = job.get("steps") if isinstance(job, YMap) else None
    if not isinstance(steps, YSeq):
        return None
    for st in steps:
        if isinstance(st, YMap) and str(st.get("uses", "")).startswith(DORNY_PREFIX):
            m = _dorny_match(st)
            return m.group(1) if m else None
    return None


def _changes_problems(job):
    out = []
    for k in sorted(set(job) - CHANGES_JOB_KEYS):
        out.append("changes: job-level key %r is outside %s" % (k, sorted(CHANGES_JOB_KEYS)))
    steps = job.get("steps")
    if not isinstance(steps, YSeq) or len(steps) != 2 or not all(isinstance(s, YMap) for s in steps):
        return out + ["changes: `steps` is not exactly two steps (checkout, dorny/paths-filter)"]
    first, second = steps
    if set(first) != {"uses"} or not str(first["uses"]).startswith("actions/checkout@"):
        out.append("changes: step 1 is not exactly `uses: actions/checkout@...`")
    if set(second) != {"uses", "id", "with"}:
        out.append("changes: step 2 keys are not exactly uses, id, with")
        return out
    if _dorny_match(second) is None:
        out.append("changes: step 2 `uses` is not `dorny/paths-filter@<40 lowercase hex commit SHA>`: %r" % str(second["uses"]))
    if str(second["id"]) != "filter":
        out.append("changes: step 2 `id` is not `filter`")
    with_ = second["with"]
    if not isinstance(with_, YMap) or set(with_) != {"filters"}:
        out.append("changes: `with` keys are not exactly `filters`")
    elif not (isinstance(with_["filters"], YScalar) and with_["filters"].style == "plain" and str(with_["filters"]) == FILTER_FILE):
        out.append("changes: `filters` is not the plain scalar %s (an inline list is red)" % FILTER_FILE)
    return out


def gate_problems(text, filter_text):
    """G1 (shape: steps, SHA form, `with`, `outputs`), G2 (every job classified; each gated job's
    `needs` and `if` exact; ungated jobs have neither) and G3 (the filter file's keys equal the gate
    outputs), over ci.yml's text and the filter file's text. The SHA's agreement with the record of
    the real run is `e4_problems`."""
    try:
        wf = Workflow(text)
    except ReaderError as e:
        return ["ci.yml: %s" % e]
    out = []
    try:
        names = list(wf.jobs)
        known = {CHANGES_JOB, "ci-result"} | set(GATES) | set(UNGATED)
        for n in names:
            if n not in known:
                out.append("job %r is not classified (GATES / UNGATED / changes / ci-result)" % n)
        for n in sorted(known - set(names)):
            out.append("job %r is absent" % n)
        for n, output in GATES.items():
            job = wf.job(n)
            if not isinstance(job, YMap):
                continue
            if not _is(job.get("needs"), CHANGES_JOB):
                out.append("job %s: `needs` is not exactly `changes`" % n)
            if not _is(job.get("if"), _gate_if(output)):
                out.append("job %s: `if` is not exactly %r" % (n, _gate_if(output)))
        for n in UNGATED:
            job = wf.job(n)
            if isinstance(job, YMap):
                for k in ("needs", "if"):
                    if k in job:
                        out.append("job %s is ungated but has `%s`" % (n, k))
        ch = wf.job(CHANGES_JOB)
        if isinstance(ch, YMap):
            out += _changes_problems(ch)
            outs = ch.get("outputs")
            want = {o: "${{ steps.filter.outputs.%s }}" % o for o in set(GATES.values())}
            if not isinstance(outs, YMap) or {k: str(v) for k, v in outs.items()} != want:
                out.append("changes: `outputs` is not exactly %s" % want)
    except ReaderError as e:
        out.append("ci.yml: %s" % e)
    try:
        node = _YamlSubset(list(enumerate(filter_text.splitlines(), 1))).parse()
    except ReaderError as e:
        return out + ["%s: %s" % (FILTER_FILE, e)]
    keys = set(node) if isinstance(node, YMap) else set()
    if keys != set(GATES.values()):
        out.append("%s keys %s differ from the gate outputs %s" % (FILTER_FILE, sorted(keys), sorted(set(GATES.values()))))
    return out


def e4_problems(text, record, expected):
    """G1 (b): the `changes` job's dorny SHA equals the SHA of the recorded real run, and the record
    has the whole shape (`log_sha` = `sha`, `observed` = `expected`, a positive `run_id`, an ISO date)."""
    sha = dorny_sha(text)
    out = []
    if sha is None:
        out.append("ci.yml has no `dorny/paths-filter@<40 hex>` step in `changes`")
    if not isinstance(record, dict) or set(record) != E4_RECORD_KEYS:
        keys = sorted(record) if isinstance(record, dict) else type(record).__name__
        return out + ["DORNY_E4_RUN keys %s are not exactly %s" % (keys, sorted(E4_RECORD_KEYS))]
    if record["sha"] != sha:
        out.append("DORNY_E4_RUN sha %r is not the SHA in ci.yml (%r): run E4 again and record it" % (record["sha"], sha))
    if record["log_sha"] != record["sha"]:
        out.append("DORNY_E4_RUN log_sha %r is not its sha %r" % (record["log_sha"], record["sha"]))
    run_id = record["run_id"]
    if not (isinstance(run_id, int) and not isinstance(run_id, bool) and run_id > 0):
        out.append("DORNY_E4_RUN run_id %r is not a positive int" % (run_id,))
    date = record["date"]
    try:
        datetime.date.fromisoformat(date)
    except (TypeError, ValueError):
        out.append("DORNY_E4_RUN date %r is not an ISO 8601 date" % (date,))
    if not (isinstance(record["tag"], str) and record["tag"]):
        out.append("DORNY_E4_RUN tag is empty")
    if record["info_newline"] not in (True, False, None):
        out.append("DORNY_E4_RUN info_newline is not True, False or None")
    obs = record["observed"]
    if not (isinstance(obs, dict) and all(isinstance(v, bool) for v in obs.values())) or obs != expected:
        out.append("DORNY_E4_RUN observed %r differs from E4_EXPECTED %r" % (record["observed"], expected))
    return out


# ---------------------------------------------------------------------------------------------
# Each `[[job]]` of the gate table is a job that ends with the comparison of its test results (plan of
# record: docs/plans/2026-12-gc1-gate-table-and-known-failures.md, 4.5). Only `name` and `legs` of a job
# are read here; the form of the table is `gate_files`'s.

GATE_JOB_KEYS = {"name", "needs", "if", "timeout-minutes", "strategy", "runs-on", "steps"}
GATE_TEST_RUN = "cargo nextest run --workspace --all-features --profile ci"
GATE_COMPARE_RUN = "python scripts/gate_results.py --job %s --leg ${{ runner.os }}"


def _runs(step, command):
    return isinstance(step, YMap) and _is(step.get("run"), command)


def _installs_the_pin(step):
    if not (set(step) == {"uses", "with"} and str(step["uses"]).startswith("actions/setup-python@")):
        return False
    with_ = step["with"]
    return isinstance(with_, YMap) and set(with_) == {"python-version-file"} and _is(with_["python-version-file"], ".tool-versions")


def _matrix_problems(job, images):
    strategy = job.get("strategy")
    if not (isinstance(strategy, YMap) and set(strategy) == {"fail-fast", "matrix"}):
        return ["`strategy` is not exactly `fail-fast` and `matrix`"]
    out = []
    fail_fast = strategy["fail-fast"]
    if not (isinstance(fail_fast, YScalar) and fail_fast.style == "plain" and fail_fast == "false"):
        out.append("`fail-fast` is not false")
    matrix = strategy["matrix"]
    if not (isinstance(matrix, YMap) and set(matrix) == {"os"} and isinstance(matrix["os"], YSeq)
            and sorted(matrix["os"]) == sorted(images)):
        out.append("`matrix` is not the one axis `os` with the images of the table's legs %s" % sorted(images))
    return out


def _gate_job_shape(name, job, images):
    """W1 to W4 for one job."""
    if not isinstance(job, YMap):
        return ["W1: job %s is not in ci.yml" % name]
    out = ["W1: job %s: key %r is outside %s" % (name, k, sorted(GATE_JOB_KEYS)) for k in sorted(set(job) - GATE_JOB_KEYS)]
    steps = job.get("steps")
    if not (isinstance(steps, YSeq) and steps and all(isinstance(s, YMap) for s in steps)):
        return out + ["W1: job %s: `steps` is not a list of steps" % name]
    tests = [s for s in steps if _runs(s, GATE_TEST_RUN)]
    if len(tests) != 1 or set(tests[0]) - {"name", "run"}:
        out.append("W2: job %s: not exactly one step, of `name` and `run` alone, that runs %r" % (name, GATE_TEST_RUN))
    compare = GATE_COMPARE_RUN % name
    if not (_runs(steps[-1], compare) and set(steps[-1]) == {"name", "run"}):
        out.append("W3: job %s: the last step is not `name` and `run: %s`" % (name, compare))
    if not (len(steps) > 1 and _installs_the_pin(steps[-2])):
        out.append("W3: job %s: the last but one step is not exactly `actions/setup-python` reading .tool-versions" % name)
    out += ["W4: job %s: %s" % (name, p) for p in _matrix_problems(job, images)]
    if not _is(job.get("runs-on"), "${{ matrix.os }}"):
        out.append("W4: job %s: `runs-on` is not the matrix axis" % name)
    if any("continue-on-error" in s for s in steps):
        out.append("W4: job %s: a step has `continue-on-error`" % name)
    return out


def gate_job_problems(ci_text, table_text):
    """W1 to W4 for each `[[job]]` of the table over ci.yml's text, and W6 (the table has `check`)."""
    try:
        jobs = tomllib.loads(table_text).get("job", [])
        wf = Workflow(ci_text)
        out = []
        for entry in jobs:
            name = entry.get("name")
            out += _gate_job_shape(name, wf.job(name), list(entry.get("legs", {}).values()))
    except (ReaderError, tomllib.TOMLDecodeError) as e:
        return [str(e)]
    if "check" not in [entry.get("name") for entry in jobs]:
        out.append("W6: the table has no [[job]] named `check`")
    return out


# The keys the nextest configuration may have. The list is closed: nextest has keys that change which tests
# run or what counts as passed, and gains more, so a new key needs somebody to look at it.
NEXTEST_KEYS = {
    "profile.default.fail-fast",
    "profile.default.test-threads",
    "profile.default.slow-timeout.period",
    "profile.default.slow-timeout.terminate-after",
    "profile.ci.fail-fast",
    "profile.ci.junit.path",
}


def _leaves(node, path=()):
    """(path, value) for each value that holds no further key. An array of tables adds `[]` to its path."""
    if isinstance(node, dict) and node:
        for key, value in node.items():
            yield from _leaves(value, path + (key,))
    elif isinstance(node, list) and any(isinstance(v, dict) for v in node):
        for value in node:
            yield from _leaves(value, path + ("[]",))
    else:
        yield path, node


def nextest_problems(text):
    """W5 over the nextest configuration: no key outside `NEXTEST_KEYS`, and the report's path."""
    try:
        leaves = dict(_leaves(tomllib.loads(text)))
    except tomllib.TOMLDecodeError as e:
        return [str(e)]
    allowed = {tuple(key.split(".")) for key in NEXTEST_KEYS}
    out = ["W5: the key `%s` is not in NEXTEST_KEYS" % ".".join(p) for p in sorted(set(leaves) - allowed) if p]
    if leaves.get(("profile", "ci", "junit", "path")) != "junit.xml":
        out.append("W5: `profile.ci.junit.path` is not junit.xml")
    return out
