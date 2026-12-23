# GC-1 plan: the gate table, the known-failure file, the change check and the result comparison

**Tier (PM 1662)**: tier 1 for the result comparison (§4.4), the workflow-shape pins (§4.5) and the form rules that decide which
tests are required (§4.2: F4 to F7 and F9): a defect there counts a test that did not run as green. Tier 2 for the change check
(§4.3), which only makes our own edits loud, and for the typing rules (F1 to F3, F8): their likely defect is a false red. Tier 3 for
the local half of the change check and for the wording of messages.

## §0 Status

- **Lane**: CI/tools. **Program**: `docs/plans/2026-12-m4-12-exit-gates-umbrella.md` (below: the umbrella), slice GC-1 of its §9.
  Its decisions are fixed here; this plan chooses formats, code and order. **Status**: draft 2 (2026-12-23), base `origin/main`
  `1c34a93d1`. It answers the two reviews of draft 1 (`a404effea`), mostly by removing mechanism. PR-1 landed as #1191; PR-2 is the
  pull request that carries this change.
- **What exists when GC-1 is done**: two tracked files that say what the three exit gates (security, WPT, 100 sites) assert
  and which failures are known; a check that turns a pull request red when it weakens them without saying so; and a last step
  in each leg of the `check` job that turns the job red when a test the table requires did not run or did not pass.
- **Cut**: about 1,100 changed lines with two separable parts, so **two pull requests** (§7): **PR-1** the files, their form and
  the change check; **PR-2** the comparison in `check` and the pins. Between them no row can name a test (§4.2, rule F5), so there
  is no state in which a row claims a check that nothing requires.
- **Edge-dense**: yes (§2). It is one slice of an approved umbrella, so with its own plan review it is a terminal unit
  (`.claude/skills/elidex-plan-review/SKILL.md`, *When to invoke*). No ECS surface; no file under `crates/` changes.

## §1 Principles that decide

- **One issue, one way**: one TOML reader (`tomllib`, already used by the suites), one workflow reader (`Workflow` in
  `scripts/python_suites_readers.py`), one module that knows the formats (the pins read only the `name` and
  `legs` of a job themselves, §4.5). Python in `check` follows from this: a comparison written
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
- **R** (one reader): the rows have one reader, used by every check.

| Pair | Intersection |
|---|---|
| N × A | The comparison step has no `if:`, is the last step and is not masked, so its red is the job's red (§4.5). The pin ties the matrix to the legs in the table, so a leg can leave only as a declared `leg removed` (§4.3). |
| N × P | A pull request that edits only the table still runs `check`: `gates/**` is under the `rust` key (§4.6). |
| N × K | In `check`, a failing test makes the test step red before any exemption could be read, so no known-failure line can cover a test of `check`. Rule F7 refuses such a line instead of ignoring it. |
| N × D | A test stops being required when it leaves a row, or when its row, its job or a leg goes. Each of these is a weakening (§4.3). |
| N × R | The comparison and the `tools` job read the rows with the same function. A table that breaks a form rule is red in both. |
| A × D | The change check runs in `tools`, which no filter gates, so it runs also when the filter skips `check`. |
| P × D | The old version comes from the commit's own first parent, not from a branch name that moves (§4.3). |
| K × D | A new known-failure line is itself a weakening and needs a declaration. |

## §3 Spec coverage map

**No spec surface**: CI configuration, Python tools and three data files. No web specification is touched, so the rows name this
plan's own sections (the form other CI plans use; the preflight reports the label as unmapped and exits 0).

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| none (this plan) §4.2 | form rules | F1 to F9 | `scripts/gate_files.py` (NEW) | yes | no (tracked files) |
| none (this plan) §4.3 | change check | pull request / push / local; the kinds of weakening in its table | `scripts/gate_changes.py` (NEW) | yes | no (tracked files, git history) |
| none (this plan) §4.4 | result comparison | the cases of its table | `scripts/gate_results.py` (NEW) | yes | no (a report written by the same job) |
| none (this plan) §4.5 | workflow pins | W1 to W6 | `scripts/python_suites_readers.py` | yes | no |

### §3.1 User-input touch audit

No web content and no user input. The inputs are tracked files, the job's own test report, and three values that the runner
sets (`GITHUB_ACTIONS`, `GITHUB_SHA`, `runner.os`).

## §4 Design

### §4.1 The three files

A new top-level directory `gates/`, TOML, UTF-8. TOML because a row nests a list of tests, a reader exists in the standard library,
and the repository already keeps its declarations in it. Not under `docs/` or `.claude/`: both are classified as never being an input
of a cargo job (`NOT_CARGO_INPUT` in `scripts/test_ci_paths_complement.py`), which these files are. Each file starts with a comment of
a few lines that names `scripts/gate_files.py`, whose docstring is the one home of the rules.

**`gates/table.toml`** (NEW) holds two lists. One `[[job]]` per job that ends with the comparison: its `name`, and in `legs` the
runner image of each leg. A leg is the runner's own name for its system (`Linux`, `macOS`, `Windows`). PR-2 adds this entry; in PR-1
the list is empty:

```toml
[[job]]
name = "check"
legs = { Linux = "ubuntu-latest", macOS = "macos-latest", Windows = "windows-latest" }
```

A `[[job]]` that no row names claims nothing and is no error: it says how the job ends, not what is asserted. A job is a gate job
only when a row names it (umbrella §4.1).

One `[[row]]` per declared property:

| Field | Needed | Meaning |
|---|---|---|
| `gate` | yes | `G1` (security), `G2` (WPT) or `G3` (100 sites) |
| `id` | yes | G1: the invariant's number in the umbrella's §5.1. G2: the crate's name. G3: the problem ID |
| `facet` | no | tells rows with the same `gate` and `id` apart; lower-case words joined by `-` |
| `state` | yes | `live`, `pending` or `unguarded` |
| `slot` | see F4 | the ledger slot, `#11-…` |
| `checks` | see F4 | a list of `{ job, test }`; the test must pass on every leg of the job |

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
checks = [{ job = "check", test = "elidex-example layout::tests::the_cause" }]
```

A **test ID** is nextest's binary ID, one space, the test's name: the two values its report carries as `classname` and `name`. The
binary ID has three forms: the package name for the unit tests of a library; the package name, `::` and the target for an integration
test; and with the kind before the target for the others, as in `elidex-crawler::bin/elidex-crawler`. A test compiled for one system
only cannot be named yet; the first slice that needs one adds a way to say so.

**`gates/known-failures.toml`** (NEW), one `[[failure]]` per known failure: `gate`, `id`, optional `facet`, `slot`, `reason` (one
line). The state is always `known-failure`, so it is not a field. Example, in the shape G3-3 will use:

```toml
[[failure]]
gate = "G3"
id = "example-problem"
slot = "#11-<the slot of the problem>"
reason = "the menu is drawn under the page"
```

**`gates/declarations.toml`** (NEW), one `[[declaration]]` per declared weakening, by habit appended at the end: its
subject (`gate`, `id` and optional `facet` of a row or failure, or `job` alone for a `[[job]]`), `change` (the exact text the change
check prints, §4.3), `reason` (one line), `basis` (a slot, or `PM` and a decision number):

```toml
[[declaration]]
gate = "G1"
id = "I4"
facet = "credentials-header"
change = "check removed: check, elidex-js vm::host::cors::tests::cors_acac_requires_exact_true"
reason = "the test was renamed; the row names the new name"
basis = "#11-acac-exact-true-spec-alignment"
```

The umbrella's "one line" is here one table of short lines, so that all three files have one syntax.

### §4.2 Form rules (`scripts/gate_files.py`, NEW)

Pure functions over texts: `read_table`, `read_failures`, `read_declarations` and
`problems(table, failures, declarations, known_failure_gates)`. The last argument is a parameter so that each rule can be shown green
too; the live check passes the constant `KNOWN_FAILURE_GATES`, which is empty in GC-1. Each problem starts with its rule's ID.

| Rule | Red when |
|---|---|
| F1 | a file is missing, is not UTF-8 or TOML, has a key other than its lists, or an entry has an unknown key or a value of the wrong type |
| F2 | `gate` is not one of the three; `id` or `reason` is empty, has a line break or outer spaces; `facet` or `slot` has another form |
| F3 | `state` is not one of the three. For `known-failure` and `not-offered` the message names their home: the known-failure file, and the definition document of G1-1 |
| F4 | a `live` row has no check; an `unguarded` row is not G2's, has a check, or has no slot. A `pending` row may have checks, a slot, both or neither |
| F5 | a check's `job` has no `[[job]]`; its `test` is not two parts joined by one space |
| F6 | two rows have the same `gate`, `id` and `facet`; a row names the same job and test twice |
| F7 | a failure's `gate` is not in `known_failure_gates`; it has no `slot` or `reason`; two failures have the same key; a row has the same `gate` and `id` |
| F8 | a declaration names both a job and a row, or neither; it lacks `change`, `reason` or `basis`; `basis` has another form |
| F9 | a `[[job]]` has no name or the name of another one; it has no leg; a leg is not one of the three, or its image does not start with that system's `ubuntu-`, `macos-` or `windows-` |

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

**Weakenings GC-1 knows** (the umbrella's list, for the two files that exist now, and the job list). The comparison goes key by key:
the `gate`, `id` and `facet` of a row or failure, the `name` of a job. `change` is the literal text:

| `change` | When |
|---|---|
| `row removed` | a key of the old table is gone; this covers its checks. A renamed facet, and a row moved to the definition document as not offered, show as this |
| `live -> unguarded`, `pending -> unguarded` | the state of a key went down; this covers its checks, which F4 no longer allows |
| `live -> pending` | the state went down; the checks are still compared |
| `check removed: <job>, <test>` | a row that stays lost this check: one entry per check, also when another row still names the test. Renaming a test, or moving it to another job, shows as this |
| `unguarded added` | a key that is not in the old table, with the state `unguarded`, for a crate that had a row there. Renaming the facet of an `unguarded` row gives this and `row removed` |
| `known failure added` | a new key in the known-failure file |
| `job removed` | a `[[job]]` is gone; this covers its legs |
| `leg removed: <leg>` | a job that stays lost a leg. Another image for the same leg is no weakening |

**Declarations**: the new ones are the entries this change adds, counted with repeats (new list minus old list, all fields compared).
Each weakening needs exactly one new declaration with the same subject and `change`, and each new one must match a weakening. So:

- Taking out an old declaration is allowed. So a plain `git revert` of a pull request that only took something away is green; the
  history of declarations is in git.
- An edited old declaration counts as a new one, matches nothing, and is red.
- The same weakening made a second time needs its own entry, even with the same text.
- A revert that is itself a weakening by the table above, such as the revert of a renamed test or of an added row, needs its declaration.

**Output**: the base commit and how it was chosen; the number of entries on both sides; each declared weakening with its reason; for
each undeclared one, a `[[declaration]]` block to paste, with `reason` and `basis` left empty (F2 and F8 refuse them until filled). The
message says that declaring is not approval.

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

The script reads the table with `gate_files`, takes the tests that rows **of any state** assign to this job, and looks each up in
the report. A test **passed** when it appears once and its `<testcase>` has no child element other than `system-out`, `system-err`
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
| the report is missing, is not XML, or has no clean pass (setup scripts, which nextest lists as suites named `@setup-script:…`, do not count) | comparison, also when no row names a test | red |
| the job or the leg on the command line is not in the table | comparison | red |
| the table breaks a form rule | comparison, and `tools` | red |
| a test that no row names did not run | not seen by the comparison; W2 and W5 fix the command and the configuration that select tests | green |
| no row names a test of this job | comparison prints "0 required" and the number of tests in the report | green (§5) |
| the path filter skipped the job | no comparison; nothing under `rust`, so neither code nor table, changed | skipped |

**Three legs.** A required test must pass on all three. Each leg compares its own report and is red by itself, so a test that disappears
on one system alone is seen. `--leg` names the leg in the output and must be one the table lists. The matrix has `fail-fast: false`, so
one red leg does not hide the others.

**No exemption in this script.** `check` can have none (§2, N × K). The first job in which a required test may fail and the job stay
green is G2's, so G2-3 adds the exemption, the stale entry and the red when every ID is exempted, with its own result per subtest.

**An old report cannot be read as a new one**: the step runs only after the test step succeeded, nextest writes the report at the end of
such a run and fails if it cannot, and W5 fixes the path. The runner starts empty, and the cache action deletes loose files under
`target/` before it saves.

**Doc-tests** are not in the report, so a row that names one is red as "did not run". A property held only by a doc-test needs an
ordinary test.

### §4.5 Workflow-shape pins

`gate_job_problems(ci_text, table_text)` (NEW) and `nextest_problems(text)` (NEW) join `scripts/python_suites_readers.py`, next to
`gate_problems`. They read `ci.yml` with the existing `Workflow`, and the two TOML files with `tomllib`. W1 to W4 hold for each `[[job]]`:

| Pin | Red when |
|---|---|
| W1 | the job is not in `ci.yml`, or has a key outside `name`, `needs`, `if`, `timeout-minutes`, `strategy`, `runs-on`, `steps`; so `continue-on-error`, `env`, `defaults` and `container` are refused. The values of `needs` and `if` stay with `gate_problems` |
| W2 | there is not exactly one step whose `run` is `cargo nextest run --workspace --all-features --profile ci`, or it has a key other than `name` and `run` |
| W3 | the last step is not exactly the comparison: keys `name` and `run`, `run` as in §4.4 with the job's name; or the step before it is not exactly `uses: actions/setup-python@…` (any ref) with `with: {python-version-file: .tool-versions}` |
| W4 | `strategy` is not `fail-fast: false` and a matrix whose one axis, `os`, has exactly the images in the job's `legs`; or `runs-on` is not that axis; or any step has `continue-on-error` |
| W5 | `.config/nextest.toml` has a key, at any depth and in arrays of tables too, outside `profile.default.{fail-fast,test-threads,slow-timeout.period,slow-timeout.terminate-after}`, `profile.ci.fail-fast` and `profile.ci.junit.path`; or the path of `profile.ci.junit` is not `junit.xml`. The list is closed because nextest has keys that change which tests run or what counts as passed, and gains more |
| W6 | the table has no `[[job]]` named `check`; without it the pins above would hold for nothing |

The command of W2 and the matrix of W4 are those of `check`; a later gate job adds its own beside them. What an earlier step puts in the
environment and a cargo configuration are not pinned: an accident there makes the run red or touches only tests no row
names.

The pins get their own suite, `scripts/test_python_suites_gates.py` (NEW), because `scripts/test_python_suites_ci.py` has 919 lines. It
imports the reader, so it joins `PIN_FILES` in `scripts/python_suites_fixtures.py`. The rules of that list restrict what a pin file
imports, that it starts no process and which self-tests it names, not which data files it reads; the other pins read `ci.yml` the same
way. It may not import `gate_files`, whose other users would then have to be pin files too. So the reader takes `name` and `legs` from
the TOML itself, and the form of these entries stays F9's. The command string lives in the reader, not in the suite: check P5 of
`scripts/test_ci_scope_graph.py` refuses a string in a `test_*.py` that starts with a cargo call or with `target/`. For the same reason
`scripts/test_gate_results.py` imports the report's path from `gate_results`.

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
`LOCAL_GATED_NOT_INPUT` in `scripts/test_ci_scope_graph.py` loses its `.tool-versions` row, which that suite itself reports once the key
hits the path. Its live test then expects two messages, not three: the assertion on `.tool-versions` goes, and the indexes of the other
two move down by one.

### §4.7 Local runs

`mise run ci` runs the form rules, the change check and the pins through `tools-test`. It does **not** run the comparison: the local
test task uses another nextest profile and one system, and a second report would double the wiring for a net that CI closes. The cost
is that a renamed test which a row names is found in CI only.

## §5 The first version of the files, and what is green then

All three files land with their header comment and no entry; PR-2 adds the one `[[job]]`. The rows belong to G1-1 (umbrella §5.4,
§9), which decides them with the definition document; a row put in early here would make the table look like a statement about security
that nobody has made yet.

What a green run means before the first row:

- `tools`: the files follow the rules, and nothing was weakened against the first parent.
- `check`: on each leg the report was written, could be read, and holds at least one clean pass. The step prints `0 required`.
- `check` is not a gate job yet (a gate job is one that a row names), so the umbrella's rule that no gate job lands without a `live`
  row is kept. Once there are rows, going back to none is a series of `row removed`, each red without a declaration.

The empty state must not hide a broken comparison, so PR-2 shows it on the real report (§6, *On the runner*).

**How the first gate slice adds rows** (G1-1): append `[[row]]` tables. Nothing is declared, since these are additions. The edit hits
`gates/**`, so `check` runs on that pull request, and a mistyped or missing test is red on it. A lane that later lands a fix changes
its row from `pending` to `live` and adds the check in the same pull request. A slice with a new job adds its `[[job]]`, ends it
with the comparison step, and adds the reader of its result if that is not a JUnit file.

## §6 Tests: each rule shown able to fail

The depth follows the tier: full tables for the comparison, the pins and the rules that decide what is required; one table-driven case
per typing rule; one table over the kinds of change for the change check. A red case asserts the rule's ID or the `change` text, not
the wording of a message, and stands beside a green one that differs in the one point. Fixtures are texts in the shape of the real
files. Their slot IDs are real ones that the ledger holds, so that the PM's checker finds no invented ID on `main`.

| Suite | Cases |
|---|---|
| `scripts/test_gate_files.py` (NEW) | each clause of F4 to F7 and F9, F7 with a gate list that admits G2 and G3; one table each for F1, F2, F3 and F8; the live files give no problem |
| `scripts/test_gate_changes.py` (NEW) | one table over the kinds of change, each undeclared (red) and declared once (green), with the rules of cover: a removed row with two checks, a row turned `unguarded`, a removed job; `live -> pending` with a check dropped (two entries); a test taken out of one row while another names it; additions and `pending -> live` (green). Declarations: a leftover, an edited old one, a repeat of an old one with and without its own entry. On scratch git repositories: a merge commit cloned at depth 2 whose `main` parent weakened something the branch did not (green), and whose branch did (red); depth 1 (red); HEAD other than `GITHUB_SHA` (red); a `git revert` of a declared weakening (green). The shallow clones use a `file://` address, since git ignores the depth for a plain path |
| `scripts/test_gate_results.py` (NEW) | each comparison row of the table in §4.4, for a `live` and a `pending` row; no row at all; a report that holds only a setup script. The base fixture is cut from a real report of a local run, whose nextest version it names; the runner's report is not kept |
| `scripts/test_python_suites_gates.py` (NEW) | each clause of W1 to W6: an `if:` on the comparison, a step after it, a masked exit status, `continue-on-error` on the step and on the job, a leg missing on either side, a filter argument on the test command, a Python step that is missing, conditional, unpinned or not next to the comparison, a nextest key outside the list. The live files give no problem |

**On the runner** (PR-2, run IDs in its body; two commits, reverted before the final head):

1. A probe row that names a real test for all legs: green on three legs, `1 required` printed.
2. The same row with a misspelled test: all three legs red in the comparison step, and `CI result` red.

PR-1's runs show the base commit the change check chose; the body compares it with the tip of `main` at that moment. A real undeclared
weakening cannot be shown on the runner while the files are empty, so the scratch repositories carry that proof.

## §7 Order, files and sizes

Line counts are estimates of added plus changed lines.

**PR-1, the files and the change check (about 610)**

1. `gates/` with three empty files (40); `scripts/gate_files.py` (175) and its suite (110); `gates/**` in the filter, and the
   classification rows (20).
2. `scripts/gate_changes.py` (140) and its suite (120); `fetch-depth: 2` and its reason in the `tools` job (5). The comment on that
   job's `timeout-minutes` asks a PR that adds suites to measure its own run; the line is added in the same commit.

**PR-2, the comparison and the pins (about 490)**

1. `scripts/gate_results.py` (95) and its suite (130); the `junit` table in `.config/nextest.toml` (5).
2. The two steps in `check` (15); its `[[job]]` (5); the filter and classification changes of §4.6 (25).
3. The pins in `scripts/python_suites_readers.py` (75), their suite (125), the list in `scripts/python_suites_fixtures.py` and the
   header of `scripts/python-suites.sh` that names the pin files (5); a short section in `docs/architecture/tools.md` (10).

`scripts/python_suites_readers.py` goes from 789 to about 910 lines and no touched file passes 1,000, so no split comes first. The
step and its pins land in the same pull request; the order of commits is for reading.

**Cost in `check`**: one interpreter install per leg and one read of the report. Python 3.15.2, the version pinned today, is published
for the three systems (`versions-manifest.json` of `actions/python-versions`, read 2026-12-23). The slowest leg took 11 min 33 s of its
20 in run 51323160845. PR-2 records the new times.

**Cost of the filter**: the `rust` key also gates `feature-profiles` and the cargo half of the local `mise run ci`. So every edit of
`gates/**`, and every new Python pin, runs both three-system jobs, and locally the cargo tasks. A key of its own for `check` would
save this at the price of a third filter output; such edits are rare and mostly come with a change under `crates/`, so there is none.

## §8 Definition of done

- PR-1: every rule of §4.2 and §4.3 has its red and green case; the `tools` job of its final head is green and prints the first parent
  as base; `mise run ci` is green.
- PR-2: the same for §4.4 and §4.5; both probes of §6 recorded; on the final head each leg prints `0 required` and a number of tests
  above zero; `CI result` is green.
- The PM has the text of the formats before PR-1 opens. The PM's checker blocks neither pull request.

**Two open slots, read again here** (dates by PM 2750: both 2027-02-28; the ledger text is in the note that carries the formats).

`#11-aiii-gate-tamper-hardening`: its trigger (b) fires, since GC-1 changes a step of `tools` and the job `check` before it. Its threat
model stays accidents only, and GC-1 closes no item. Item (1), other steps in the `tools` job: checking out another ref is now red
through `GITHUB_SHA`; the rest stays. Item (3), mise settings: CI runs none of the new checks through mise; no change. Item (7), a suite
that removes the socket guard: the new suites open no socket, and each suite has its own process; no change. Item (15), an unclosed
quote in an earlier job: the new lines in `check` hold no quoted value, and the new pins share the reader and so its limit.

`#11-aiii-test-callable-kind-classification` (a Python test whose body never runs can count as passed): the comparison reads Rust results
and does not see this shape. It starts to matter for a gate when `tools` writes a result per test, so the slot gets a further
trigger: the plan of the first slice whose row names a test of `tools` (G1-4 or G3-3).

## §9 What GC-1 leaves, and who receives it

| Left | Receiver |
|---|---|
| the rows; the definition document with its `not-offered` lines and G1's `unguarded` line, and their format for the PM's checker | G1-1 |
| fuzz corpus, seed and least number of inputs; miri selection; allowed broker edges, each as a source of the change check | G1-2, G1-3, G1-4 |
| a `checks` entry that names a declaration file; results per subtest; for G2's known failures the exemption, the stale entry, the red when every ID is exempted, and `G2` in `KNOWN_FAILURE_GATES`; the moves from core to compat and the recorded subtests in the change check | G2-3 |
| known failures without a test (`KNOWN_FAILURE_GATES` gets `G3`); the site list and records in the change check; the row for the form check of the records | G3-3 |
| `tools` writes a result per test and ends with the comparison | the first slice whose row names a test of `tools` (G1-4 or G3-3) |
| the job's `[[job]]`, its own test command in W2 and its shape in W4 | every slice that connects a job, `tools` included |
| a way to name a test that exists on one system only | the first slice that needs one |
| reading the three files, comparing slots with the ledger | the PM's slot-homing checker |

**Limits, one line each.** The change check sees what the files say, not whether a named test still asserts the property; review does.
A push of several commits to `main` is compared with the first parent of the last one only; pull requests land as one squash commit.
One pull request that renames a test and another that adds a row naming it can both be green and leave `main` red, since the ruleset does
not ask a branch to be up to date; the run on `main` shows it. A deliberate edit of the checks themselves is not defended against, as
for the other suites. A test that no row names can disappear unseen.

## §10 Verification of this draft

- Read at `1c34a93d1`: the jobs and comments of `.github/workflows/ci.yml`; `.github/ci-paths.yml`; the readers, pins and closed lists in
  the suites named above, among them what the tests over `PIN_FILES` refuse, held against §4.5; `.config/nextest.toml` (no `junit`
  table); `mise.toml`; `scripts/ci_change_set.py`.
- Read on 2026-12-23 outside the repository: nextest's documentation of the report, the configuration and the binary ID, and the
  source that writes the report (written when the run ends; skipped tests left out by default; a killed test is a `failure`; a
  test set to pass on timeout is a success; setup scripts are suites of their own); the cleanup of the cache action; the parents of
  two open pull requests' merge commits. CI does not pin nextest's version, so PR-2's fixture names the one it was cut from.
- **Not verified, shown by PR-2's probes**: the exact ID of the example test; that `python` is the installed interpreter on the
  Windows leg; the report on the Windows leg. **Not measured**: the time the two steps add.
