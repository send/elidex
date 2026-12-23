# GC-1 plan: the gate table, the known-failure file, the change check and the result comparison

**Tier (PM 1662)**: tier 1 for the result comparison (§4.4), the workflow-shape pins (§4.5) and the form rules that decide which
tests are required (§4.2): a defect there counts a test that did not run as green. Tier 2 for the change check (§4.3): it
stops no wrong test result, it only makes our own edits loud, and its likely defect is a false red. Tier 3 for its local half and
for the wording of messages.

## §0 Status

- **Lane**: CI/tools. **Program**: `docs/plans/2026-12-m4-12-exit-gates-umbrella.md` (below: the umbrella), slice GC-1 of its §9.
  Its decisions are fixed here; this plan chooses formats, code and order. **Status**: draft 1 (2026-12-23), base `origin/main`
  `1c34a93d1`. Nothing is implemented.
- **What exists when GC-1 is done**: two tracked files that say what the three exit gates (security, WPT, 100 sites) assert
  and which failures are known; a check that turns a pull request red when it weakens them without saying so; and a last step
  in each leg of the `check` job that turns the job red when a test the table requires did not run or did not pass.
- **Cut**: about 1,250 changed lines with two separable parts, so **two pull requests** (§7): **PR-1** the files, their form and
  the change check; **PR-2** the comparison in `check` and the pins. Between them no row can name a test (§4.2, rule F5), so there
  is no state in which a row claims a check that nothing requires.
- **Edge-dense**: yes (§2). It is one slice of an approved umbrella, so with its own plan review it is a terminal unit
  (`.claude/skills/elidex-plan-review/SKILL.md`, *When to invoke*). No ECS surface; no file under `crates/` changes.

## §1 Principles that decide

- **One issue, one way**: one TOML reader (`tomllib`, already used by the suites), one workflow reader (`Workflow` in
  `scripts/python_suites_readers.py`), one module that knows the formats. Python in `check` follows from this: a comparison written
  in Rust would be a second reader of the same table.
- **Fail closed**: what is not understood (an unknown key, state, job or report element) is red, never skipped.
- **Nothing without a reader**: a field or rule that only a later slice would read is left to that slice, by name (§9).

## §2 Coupled invariants

Letters N, A, P, K are the umbrella's §2. Two more are this slice's own.

- **N**: a required test that did not complete and pass is red, on every leg that must run it.
- **A**: the only required context is `CI result`, which counts a skipped job as passed.
- **P**: the verdict depends only on the commit and what it pins.
- **K**: a known failure has one route, a line of one file with a ledger slot.
- **D** (declaration): a weakening is red unless the same pull request declares it.
- **R** (one reader): each file has one reader, used by every check.

| Pair | Intersection |
|---|---|
| N × A | The comparison step has no `if:`, is the last step and is not masked, so its red is the job's red (§4.5). A leg removed from the matrix would remove its comparison, so the pin fixes the matrix. |
| N × P | A pull request that edits only the table still runs `check`: `gates/**` is under the `rust` key (§4.6). |
| N × K | In `check`, a failing test makes the test step red before any exemption could be read, so no known-failure line can cover a test of `check`. Rule F7 refuses such a line instead of ignoring it. |
| N × D | Taking a test out of a row is the one way to un-require it. It shows up as `check removed` (§4.3), leg by leg. |
| N × R | The comparison and the `tools` job read the table with the same function. A table that breaks a form rule is red in both. |
| A × D | The change check runs in `tools`, which no filter gates, so it runs also when the filter skips `check`. |
| P × D | The old version comes from the commit's own first parent, not from a branch name that moves (§4.3). |
| K × D | A new known-failure line is itself a weakening and needs a declaration. |

## §3 Spec coverage map

**No spec surface**: CI configuration, Python tools and three data files. No web specification is touched, so the rows name this
plan's own sections (the form other CI plans use; the preflight reports the label as unmapped and exits 0).

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| none (this plan) §4.2 | form rules | F1 to F8 | `scripts/gate_files.py` (NEW) | yes | no (tracked files) |
| none (this plan) §4.3 | change check | pull request / push / local; the kinds of weakening in its table | `scripts/gate_changes.py` (NEW) | yes | no (tracked files, git history) |
| none (this plan) §4.4 | result comparison | the cases of its table | `scripts/gate_results.py` (NEW) | yes | no (a report written by the same job) |
| none (this plan) §4.5 | workflow pins | W1 to W5 | `scripts/python_suites_readers.py` | yes | no |

### §3.1 User-input touch audit

No web content and no user input. The inputs are tracked files, the job's own test report, and three values that the runner
sets (`GITHUB_ACTIONS`, `GITHUB_SHA`, `runner.os`).

## §4 Design

### §4.1 The three files

A new top-level directory `gates/`, TOML, UTF-8. TOML because a row nests a list of tests, a reader exists in the standard library,
and the repository already keeps its declarations in it. Not under `docs/` or `.claude/`: both are classified as never being an input
of a cargo job (`NOT_CARGO_INPUT` in `scripts/test_ci_paths_complement.py`), which these files are. Each file starts with a comment of
a few lines that names `scripts/gate_files.py`, whose docstring is the one home of the rules.

**`gates/table.toml`** (NEW), one `[[row]]` per declared property:

| Field | Needed | Meaning |
|---|---|---|
| `gate` | yes | `G1` (security), `G2` (WPT) or `G3` (100 sites) |
| `id` | yes | G1: the invariant's number in the umbrella's §5.1. G2: the crate's name. G3: the problem ID |
| `facet` | no | tells rows with the same `gate` and `id` apart; lower-case words joined by `-` |
| `state` | yes | `live`, `pending` or `unguarded` |
| `slot` | see F4 | the ledger slot, `#11-…` |
| `checks` | see F4 | a list of `{ job, test, legs }`; `legs` only for a test that does not run on every leg |

One example row per gate (illustrations, not the content of the first version, which is empty: §5):

```toml
[[row]]
gate = "G1"
id = "I4"
facet = "credentials-header"
state = "live"
slot = "#11-acac-exact-true-spec-alignment"
checks = [
  { job = "check", test = "elidex-js vm::host::cors::tests::cors_acac_requires_exact_true" },
]

[[row]]
gate = "G2"
id = "elidex-example"
state = "unguarded"
slot = "#11-<the slot of the gap>"

[[row]]
gate = "G3"
id = "example-problem"
state = "live"
checks = [{ job = "check", test = "elidex-example layout::tests::the_cause", legs = ["Linux"] }]
```

A **test ID** is nextest's binary ID, one space, the test's name: the two values its report carries as `classname` and `name`. The
binary ID is the package name for unit tests and `package::target` for an integration test. A **leg** is the runner's own name for its
system: `Linux`, `macOS`, `Windows`.

**`gates/known-failures.toml`** (NEW), one `[[failure]]` per known failure: `gate`, `id`, optional `facet`, `slot`, `reason` (one
line). The state is always `known-failure`, so it is not a field. Example, in the shape G3-3 will use:

```toml
[[failure]]
gate = "G3"
id = "example-problem"
slot = "#11-<the slot of the problem>"
reason = "the menu is drawn under the page"
```

**`gates/declarations.toml`** (NEW), one `[[declaration]]` per declared weakening, appended at the end and never edited afterwards:
`gate`, `id`, optional `facet`, `change` (the exact text the change check prints, §4.3), `reason` (one line), `basis` (a slot, or
`PM` and a decision number):

```toml
[[declaration]]
gate = "G1"
id = "I4"
facet = "credentials-header"
change = "check removed: check, elidex-js vm::host::cors::tests::cors_acac_requires_exact_true"
reason = "the test was renamed; the row names the new name"
basis = "#11-acac-exact-true-spec-alignment"
```

The umbrella calls a declaration "one line". Here it is one table of short lines, so that all three files have one syntax.

### §4.2 Form rules (`scripts/gate_files.py`, NEW)

Pure functions over texts: `read_table`, `read_failures`, `read_declarations` and `problems(table, failures, declarations)`, plus two
constants. `JOBS` (NEW) lists the jobs whose last step is the comparison, each with its runner images and legs; it is empty in PR-1,
and PR-2 adds `check`:

```python
JOBS = {"check": {"ubuntu-latest": "Linux", "macos-latest": "macOS", "windows-latest": "Windows"}}
KNOWN_FAILURE_GATES = ()  # G2-3 adds "G2", G3-3 adds "G3", each with the check that finds a stale line
```

| Rule | Red when |
|---|---|
| F1 | a file is missing, is not UTF-8 or TOML, has a key other than its one list, or an entry has an unknown key or a value of the wrong type |
| F2 | `gate` is not one of the three; `id` or `reason` is empty, has a line break or outer spaces; `facet` or `slot` has another form |
| F3 | `state` is not one of the three. For `known-failure` and `not-offered` the message names their home: the known-failure file, and the definition document of G1-1 |
| F4 | a `live` row has no check; an `unguarded` row is not G2's, has a check, or has no slot. A `pending` row may have checks, a slot, both or neither |
| F5 | a check's `job` is not in `JOBS`; its `test` is not two parts joined by one space; `legs` is empty, repeats a leg, names one the job does not have, or names all of them (leaving `legs` out says that) |
| F6 | two rows have the same `gate`, `id` and `facet`; a row names the same job and test twice |
| F7 | a failure's `gate` is not in `KNOWN_FAILURE_GATES`; `slot` or `reason` is missing; two lines have the same key; a row of the table has the same `gate` and `id` |
| F8 | a declaration lacks a field other than `facet`, or `basis` has another form |

**The umbrella's "a row that names a check that does not exist is red" is held in two halves.** The job half is F5, in `tools`. The
test half is the comparison: only a build knows which tests exist, and `tools` has no Rust toolchain. No edit escapes both, because
an edit of the table always runs `check` (§4.6).

G1 stays out of `KNOWN_FAILURE_GATES` for good (umbrella §4.3). G2 and G3 enter with the check that notices a stale line of theirs;
until then a line would exempt something that nothing watches, so any line is red.

### §4.3 The change check (`scripts/gate_changes.py`, NEW)

**Where**: a tracked suite, `scripts/test_gate_changes.py` (NEW), whose live test runs the check on the repository. That is how a
Python check enters the `tools` job (the job's comment in `ci.yml`), and `mise run tools-test` then runs it locally as well.

**Compared with what**: the new version is the working tree. The old one depends on where the check runs.

| Where | Old version | Red instead of a comparison |
|---|---|---|
| pull request, in CI | first parent of HEAD. HEAD is the merge commit GitHub makes for the run, and its first parent is `main` as merged | HEAD is not `GITHUB_SHA`; the parent cannot be read |
| push to `main`, in CI | first parent of HEAD, that is `main` before the squash commit | same |
| local | merge base with `origin/main` (`merge_base` in `scripts/ci_change_set.py`) | never: when there is no usable base the run prints why and passes, since CI is the gate |

`GITHUB_ACTIONS` tells the first two from the third. The umbrella says "the PR's merge base". The first parent is the merge base of the
tested commit with the `main` it was merged into. The branch's older fork point would blame the pull request for what `main` changed
since. Read on 2026-12-23 with `gh api`: the merge commit of #1180 has the parents `553b5ff97` (then the tip of `main`) and the branch
head, in this order, while the pull request's recorded base was still the older `1c34a93d1`.

The checkout of `tools` gets `fetch-depth: 2`; today it has depth 1 and no parent. No pin guards this setting: without it the parent
cannot be read and the check is red. The `GITHUB_SHA` comparison catches a checkout of another ref.

A file absent from the old version counts as empty, so its entries are additions. `git ls-tree` decides absence; a failing git command
or an old file that is not TOML is red.

**Weakenings GC-1 knows** (the umbrella's list, for the two files that exist now). `change` is the literal text:

| `change` | When |
|---|---|
| `row removed` | a key of the old table is gone. A renamed facet, and a row moved to the definition document as not offered, show as this |
| `live -> pending`, `live -> unguarded`, `pending -> unguarded` | the state of a key went down |
| `unguarded added` | a new `unguarded` row for a crate that had a row in the old table |
| `check removed: <job>, <test>` or `check removed: <job>, <test> on <leg>` | a combination of job, test and leg required before is not required now. Renaming a test, moving it to another job and narrowing `legs` are all this one rule; the second form is used when other legs stay |
| `known failure added` | a new key in the known-failure file |

**Declarations**: the old list must be the beginning of the new one, so an old declaration is never edited, moved or removed; what
follows it is what this change declares. Every weakening needs one declaration with the same `gate`, `id`, `facet` and `change`, and
every new declaration must match one weakening, so a leftover is red too. Two pull requests that append at once meet in an
ordinary git conflict.

**Output**: the base commit and how it was chosen; the number of rows, failures and declarations on both sides; each declared weakening
with its reason; for each undeclared one, a `[[declaration]]` block to paste, with `reason` and `basis` left empty (F2 and F8 refuse
them until filled). The message says that declaring is not approval.

**Later inputs**: the comparison is a list of sources, each a path, a reader and a function from old and new to weakenings. A slice
that adds a coverage input adds one entry (§9). No entry is written here for a file that does not exist.

### §4.4 The result comparison (`scripts/gate_results.py`, NEW)

`.config/nextest.toml` gets `[profile.ci.junit]` with `path = "junit.xml"`; nextest then writes
`target/nextest/ci/junit.xml` when a run ends. Two steps are added at the end of `check`, after every existing one, so that no cargo
step sees another Python:

```yaml
      - uses: actions/setup-python@v7
        with:
          python-version-file: .tool-versions

      - name: Compare the results with the gate table
        run: python scripts/gate_results.py --job check --leg ${{ runner.os }}
```

The script reads the table with `gate_files`, takes the tests that rows **of any state** assign to this job and leg, and looks each up
in the report. A test **passed** when it appears once and its `<testcase>` has no child element other than `system-out`, `system-err`
or `properties`. This list of harmless children is closed, so a failure, an error, a skip, a rerun and an element nextest invents later
are all "not passed".

| Case | Where it shows | `check` |
|---|---|---|
| any test fails, or is killed by nextest's time limit | the test step fails; the comparison does not run | red |
| the run is killed, or a leg reaches the job's time limit | the leg does not end in success | red |
| a required test passed | comparison | green |
| a required test is not in the report: renamed, deleted, `#[ignore]`d, compiled out on this leg, filtered out, its crate not built | comparison: "did not run" | red |
| a required test failed at first and passed on a retry | comparison: "not a clean pass" | red |
| a required test appears twice | comparison | red |
| the report is missing, is not XML, or has no test at all | comparison, also when no row names a test | red |
| the table breaks a form rule | comparison, and `tools` | red |
| a test that no row names did not run | not seen by the comparison; W2 and W5 fix the command and the configuration that select tests | green |
| no row names a test of this job and leg | comparison prints "0 required" and the number of tests in the report | green (§5) |
| the path filter skipped the job | no comparison; nothing under `rust`, so neither code nor table, changed | skipped |

**Three legs.** Each leg compares its own report and is red by itself. The matrix has `fail-fast: false`, so one red leg does not hide
the others. Without `legs`, a test must pass on all three; so a test compiled for one system only must say so in its row, and a test
that disappears on one system alone is seen.

**No exemption in this script.** The umbrella's rule that a job is red when every required test is exempted cannot come up in
`check` (§2, N × K). The first job in which a required test may fail and the job stay green is G2's. G2-3 adds the exemption, the stale
entry and the "every ID exempted" rule to this script, together with its own result per subtest.

**An old report cannot be read as a new one**: the step runs only after the test step succeeded, nextest writes the report at the end of
such a run and fails if it cannot, and W5 keeps the path fixed.

**Doc-tests** are not in the report, so a row that names one is red as "did not run". A property held only by a doc-test needs an
ordinary test.

### §4.5 Workflow-shape pins

`gate_job_problems(text, jobs)` (NEW) and `nextest_problems(text)` (NEW) join `scripts/python_suites_readers.py`, next to
`gate_problems`, on the existing `Workflow` reader; `.config/nextest.toml` is read with `tomllib`. For each job of `JOBS`:

| Pin | Red when |
|---|---|
| W1 | the job has a key outside `name`, `needs`, `if`, `timeout-minutes`, `strategy`, `runs-on`, `steps`; so `continue-on-error`, `env`, `defaults` and `container` are refused. The values of `needs` and `if` stay with `gate_problems` |
| W2 | there is not exactly one step whose `run` is `cargo nextest run --workspace --all-features --profile ci`, or it has a key other than `name` and `run` |
| W3 | the last step is not exactly the comparison: keys `name` and `run`, `run` as in §4.4 with the job's name |
| W4 | `strategy` is not `fail-fast: false` and a matrix whose one axis, `os`, equals the images of `JOBS`; or `runs-on` is not that axis; or any step has `continue-on-error` |
| W5 | in `.config/nextest.toml`: the path of `profile.ci.junit` is not `junit.xml`; a `store` table exists; or a key `default-filter` or `on-timeout` appears at any depth. `default-filter` selects fewer tests; `on-timeout` can count a killed test as passed, and the report would not show it |

The test command of W2 belongs to `check`; a later gate job adds its own command beside it.

The pins get their own suite, `scripts/test_python_suites_gates.py` (NEW), because `scripts/test_python_suites_ci.py` has 919 lines. It
imports the reader, so it joins `PIN_FILES` in `scripts/python_suites_fixtures.py`. That list is closed under imports, and its members
may not start processes, so the suite does not import `gate_files`; it reads `JOBS` as a literal with `ast`, as check P0b of
`scripts/test_ci_paths_complement.py` does with the constants of a pin file. The command string lives in the reader, not in the
suite: check P5 of `scripts/test_ci_scope_graph.py` refuses a string that starts with a cargo call in a `test_*.py`.

### §4.6 Path filter and classification tables

| Path | `.github/ci-paths.yml`, key `rust` | Table in `scripts/test_ci_paths_complement.py` | In |
|---|---|---|---|
| `gates/**` | added | `RUST_ONLY` | PR-1 |
| `scripts/gate_files.py` | added in PR-2, when `check` runs it | `NOT_CARGO_INPUT` in PR-1, `RUST_ONLY` in PR-2 | both |
| `scripts/gate_results.py` | added | `RUST_ONLY` | PR-2 |
| `.tool-versions` | added: `check` now installs from it, so a new Python pin runs `check` | moves from `NOT_CARGO_INPUT` to `RUST_ONLY` | PR-2 |
| `scripts/gate_changes.py` and the new suites | no | `NOT_CARGO_INPUT` | each with its file |

Check P3 of that suite, which says that a gated job reads only paths its key matches, follows paths written out in full, not a Python
import. So the docstring of `gate_results.py` names `scripts/gate_files.py`, and `gate_files.py` names no path outside the `rust` list.
`LOCAL_GATED_NOT_INPUT` in `scripts/test_ci_scope_graph.py` loses its `.tool-versions` row, which that suite itself calls dead once the
key hits the path; one of its tests counts the rows and changes from three to two.

### §4.7 Local runs

`mise run ci` runs the form rules, the change check and the pins through `tools-test`. It does **not** run the comparison: the local
test task uses another nextest profile and one system, and a second report would double the wiring for a net that CI closes. The cost
is that a renamed test which a row names is found in CI only.

## §5 The first version of the files, and what is green then

All three files land with their header comment and no entry. The rows belong to G1-1 (umbrella §5.4, §9), which decides them with the
definition document; a row put in early here would make the table look like a statement about security that nobody has made yet.

What a green run means before the first row:

- `tools`: the files follow the rules, and nothing was weakened against the first parent.
- `check`: on each leg the report was written, could be read, and holds at least one test. The step prints `0 required`.
- `check` is not a gate job yet (a gate job is one that a row names), so the umbrella's rule that no gate job lands without a `live`
  row is kept. Once there are rows, going back to none is a series of `row removed`, each red without a declaration.

The empty state must not hide a broken comparison, so PR-2 shows it on the real report (§6, *On the runner*).

**How the first gate slice adds rows** (G1-1): append `[[row]]` tables. Nothing is declared, since these are additions. The edit hits
`gates/**`, so `check` runs on that pull request, and a mistyped or missing test is red on it. A lane that later lands a fix changes
its row from `pending` to `live` and adds the check in the same pull request. A slice with a new job adds the job to `JOBS`, ends it
with the comparison step, and adds the reader of its result if that is not a JUnit file.

## §6 Tests: each rule shown able to fail

Fixtures are texts in the shape of the real files. Slot IDs in fixtures are real ones that the ledger holds, so that the PM's
checker finds no invented ID on `main`. Every red case stands beside a green one that differs in the one point.

| Suite | Red cases |
|---|---|
| `scripts/test_gate_files.py` (NEW) | each clause of F1 to F8, by its message; the live files give no problem |
| `scripts/test_gate_changes.py` (NEW) | on old and new texts: each `change` undeclared, with the wrong key, with the wrong text; one leg of three removed; a leftover declaration; an old declaration edited, moved, removed. Green: additions, `pending -> live`, `unguarded -> live`, each weakening declared. On scratch git repositories: a real merge commit whose `main` parent weakened something the branch did not (green) and whose branch did (red); a squash commit; a shallow clone of depth 1 (red) and of depth 2 (green); HEAD other than `GITHUB_SHA`; a file absent from the old version; an old file that is not TOML; a local clone without `origin/main` (passes and says so) |
| `scripts/test_gate_results.py` (NEW) | each comparison row of the table in §4.4, for a `live` and a `pending` row; `legs` on the named leg and on another one; no row and an empty report. The base fixture is cut from a real report of the PR's own run and names nextest's version |
| `scripts/test_python_suites_gates.py` (NEW) | each clause of W1 to W5: an `if:` on the comparison, a step after it, a masked exit status, `continue-on-error` on the step and on the job, a missing leg, a filter argument on the test command, `default-filter` in an override. The live `ci.yml` and `.config/nextest.toml` give no problem |

**On the runner** (PR-2, run IDs in its body; two commits, reverted before the final head):

1. A probe row that names a real test for all legs: green on three legs, `1 required` printed.
2. The same row with a misspelled test: all three legs red in the comparison step, and `CI result` red.

PR-1's runs show the base commit the change check chose; the body compares it with the tip of `main` at that moment. A real undeclared
weakening cannot be shown on the runner while the files are empty, so the scratch repositories carry that proof.

## §7 Order, files and sizes

Line counts are estimates of added plus changed lines.

**PR-1, the files and the change check (about 740)**

1. `gates/` with three empty files (45); `scripts/gate_files.py` (190) and its suite (150); `gates/**` in the filter, and the
   classification rows (20).
2. `scripts/gate_changes.py` (150) and its suite (180); `fetch-depth: 2` and its reason in the `tools` job (6). The comment on that
   job's `timeout-minutes` asks a PR that adds suites to measure its own run; the line is added in the same commit.

**PR-2, the comparison and the pins (about 520)**

1. `scripts/gate_results.py` (100) and its suite (140); the `junit` table in `.config/nextest.toml` (6).
2. The two steps in `check` (15); `check` in `JOBS`; the filter and classification changes of §4.6 (25).
3. The pins in `scripts/python_suites_readers.py` (75), their suite (135), the list in `scripts/python_suites_fixtures.py` and the
   header of `scripts/python-suites.sh` that names the pin files (5); a short section in `docs/architecture/tools.md` (12).

`scripts/python_suites_readers.py` goes from 789 to about 865 lines and no touched file passes 1,000, so no split comes first. The
step and its pins land in the same pull request; the order of commits is for reading.

**Cost in `check`**: one interpreter install per leg and one read of the report. Python 3.15.2, the version pinned today, is published
for the three systems (`versions-manifest.json` of `actions/python-versions`, read 2026-12-23). The slowest leg took 11 min 33 s of its
20 in run 51323160845. PR-2 records the new times.

## §8 Definition of done

- PR-1: every rule of §4.2 and §4.3 has its red and green case; the `tools` job of its final head is green and prints the first parent
  as base; `mise run ci` is green.
- PR-2: the same for §4.4 and §4.5; both probes of §6 recorded; on the final head each leg prints `0 required` and a number of tests
  above zero; `CI result` is green.
- The PM has the text of the formats before PR-1 opens. The PM's checker blocks neither pull request.

**Two open slots whose date was moved to this plan**, read again:

- `#11-aiii-gate-tamper-hardening` (ways a deliberate edit can hide the `tools` job): GC-1 closes none of its items and opens none. Of
  item (1), a checkout of another ref is now red through `GITHUB_SHA`. The slot stays open with its threat model, accidents only.
- `#11-aiii-test-callable-kind-classification` (a Python test whose body never runs can count as passed): the comparison reads Rust
  results only and does not see this shape. It matters when `tools` itself becomes a gate job, so G3-3's plan decides it.

## §9 What GC-1 leaves, and who receives it

| Left | Receiver |
|---|---|
| the rows; the definition document with its `not-offered` lines and G1's `unguarded` line, and their format for the PM's checker | G1-1 |
| fuzz corpus, seed and least number of inputs; miri selection; allowed broker edges, each as a source of the change check; each job in `JOBS` with its own test command in W2 | G1-2, G1-3, G1-4 |
| a `checks` entry that names a declaration file; results per subtest; known failures of G2: exemption, stale entry, "every ID exempted"; the moves from core to compat and the recorded subtests in the change check | G2-3 |
| known failures without a test (`KNOWN_FAILURE_GATES` gets `G3`); the site list and records in the change check; the row for the form check of the records, which names a test of `tools`, so `tools` must then write a result per test and end with the comparison | G3-3 |
| reading the three files, comparing slots with the ledger | the PM's slot-homing checker |

**Limits, one line each.** The change check sees what the files say, not whether a named test still asserts the property; review does.
A push of several commits to `main` is compared with the first parent of the last one only; pull requests land as one squash commit.
A deliberate edit of the checks themselves is not defended against, as for the other suites. A test that no row names can disappear
unseen.

## §10 Answers to the questions the inputs left open

| Question | Answer |
|---|---|
| Can the pins see a step that runs the tests but selects fewer? | Partly, and they need not carry it alone. W2 fixes the whole command and W5 refuses `default-filter`. Whatever the cause, a required test that did not run is red in the comparison |
| Which job reads that a known failure now passes? | The gate job that runs the test, in its comparison. `check` can have none. G2-3 builds it for its job; a G3 line has no test and is stale when its slot closes, which the PM's checker sees |
| Does the local `mise run ci` run the comparison? | No (§4.7). The form rules, the change check and the pins do run |

## §11 Verification of this draft

- Read at `1c34a93d1`: the jobs and comments of `.github/workflows/ci.yml`; `.github/ci-paths.yml`; the readers, pins and closed lists in
  the suites named above; `.config/nextest.toml` (no `junit` table); `mise.toml`; `scripts/ci_change_set.py`. `#[ignore` occurs on 53
  lines under `crates/` (`git grep -c '#\[ignore' -- crates`, summed, verified 2026-12-23).
- Read on 2026-12-23 outside the repository: nextest's documentation of the report, the configuration and the binary ID, and the
  source that writes the report (written when the run ends; skipped tests left out by default; a killed test is a `failure`; a
  test set to pass on timeout is a success); the parents of two open pull requests' merge commits.
- **Not verified, shown by PR-2's probes**: the exact ID of the example test; that `python` is the installed interpreter on the
  Windows leg; the report on the Windows leg. **Not measured**: the time the two steps add.
