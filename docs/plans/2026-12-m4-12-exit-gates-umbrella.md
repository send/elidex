# Umbrella — M4-12 exit gates (G0): security, WPT, fixed site list, and the ECS measurement record

## §0 Status

- **Lane / owner**: CI/tools (PM 118). **Nature**: umbrella plan. It fixes what "green" and "met" mean for each gate, cuts the
  work into PR-sized slices with owners and dependencies, and leaves mechanics (file formats, runner internals, timeouts,
  job steps) to each slice's own plan. Every slice that adds a gate job or a runner passes `/elidex-plan-review` before
  implementation (CLAUDE.md, *Edge-dense work*); doc-only and data-only slices follow the normal pre-push gate.
- **Status**: draft 6 (2026-12-23), base `origin/main` `978424cb5`. Draft 3 landed as #1052 (`5e577409d`), after a Codex
  plan-review and a delta check, both REVISE and both answered in it. Draft 4 rewrote G3 after the user's decision of
  2026-12-20 (PM 2024): no copy of a site is kept, so the capture, replay and baseline design of draft 3 is withdrawn. The
  architect's structural review passed at `7292f7a16` (PM 1903) and, for draft 4, at `951619dcf` with three conditions that
  are in this text (PM 2039). Draft 5 answers the plan review of draft 4 (PM 2184). It changes what G2 covers and how core
  and compat tests count (§6), what I1 claims (§5.1), which checks must run (§4.1), what a record may say about errors
  (§7.2), and what the memory claim counts (§8.2). Draft 6 reads the text again on the later base: what `main` fixed since is
  marked in §5.3, and §7.2 follows the exception reports that landed (#1089). It answers the architect's short check of four
  rows and a focused re-review, which changed how a crate row with several guards is written (§6) and what the memory total
  holds (§8.2, PM 2750). Since draft 6 the user decided Q11 (PM 2765) and the early start of G3-1 and G3-2 (PM 2766, §9).
  The user has decided the place of Q12 (§10). Q13 and the reading in Q9 were settled by the PM (PM 2038).
  Corrected with GC-1's plan (`docs/plans/2026-12-gc1-gate-table-and-known-failures.md`): where a row's check is shown to exist
  (§4.1), and which slice builds the exemption rules and the results of `tools` (§4.1, §9 rows GC-1, G1-4, G2-3 and G3-3).
- **When this program is done**: for G1 and G2, a job with a fixed name runs on every PR that changes engine code, fails
  when a declared property regresses or when a pinned input is missing, and reaches the required check through `CI result`;
  for G3, every one of the 100 sites has a record of having been gone through, and every problem found is a test under
  `check` or a ledger slot (§7); for each gate, a tracked table states with no pending row what the gate covers and what it
  does not; beside them, a record of the quantities the design claims for ECS grows by one entry per commit on `main`.
- **Numbers**: this memo invents none. Durations, time budgets, list sizes other than the user's "100", and thresholds are
  either cited with a source or stated as unknown and owned by a slice.

## §1 Decided (not re-opened in this family)

| # | Decision | Source |
|---|---|---|
| D-a | One umbrella, owner CI/tools, order security → WPT → 100 sites; after the cargo-deny PR and the Python pin (PR-2 of the pin excepted, §1), before the K2 program | PM 118 (user, 2026-10-31); PM 2000 (user, 2026-12-20) |
| D-b | Security: a gate definition document, a short HTML-parser fuzz in CI, unimplemented items (e.g. CSP `script-src`) stated as such, external audit separate | PM 118 outline |
| D-c | WPT: how upstream WPT is ingested, test IDs declared per plugin, a new failure in the declared set turns the PR red, not 100% | PM 118 outline; `docs/design/ja/27-testing-strategy.md` §27.2 |
| D-d | 100 sites: a fixed list; each site is opened in elidex and gone through outside CI; every problem found becomes a test of our own in the repository or a ledger entry with an owner and a date; no copy of a site is kept; afterwards the tests guard it in CI | PM 118 outline; PM 2024 (user, 2026-12-20) |
| D-e | G0 also holds the place where the value of ECS is measured: a benchmark recorded continuously in CI, not pass/fail | PM 1376 (user, 2026-12-02), Q7 (a) |
| D-f | Once G0 fixes the security scope, the parked net/SW and shell/app areas get one Codex lane | PM 1376 (3) |
| D-g | Exit condition (c) is read literally; the ledger's classification and the WPT declaration are not two exemption routes | architect ruling `2026-12-02-exit-criterion-c-reading.md` r2, adopted as PM 1371 |
| D-h | A miri CI job is handed to this umbrella's security gate; its toolchain is Q3 (§10) | PM 135 |
| D-i | `#11-os-sandbox-enforcer-correctness` is homed in this umbrella's security gate; no switch to a real `PlatformSandbox` until its S1–S6 and S8 close | PM 208, PM 209 |

Readings the rules already settle (written once here, cited elsewhere by label):

- **R-bench**: PM 1376 is later and user-approved, so the sentence in `27-testing-strategy.md` §27.3.1 that a regression
  above a fixed percentage blocks the merge gives way. The measurement is a record (§8). Slice **GC-2** corrects the
  document (§9).
- **R-evidence**: the ratios against existing engines in the §27.3 table are evidence, not acceptance conditions (CLAUDE.md,
  supreme goal, basis order (3)). No gate in this program has an expected value derived from another engine's behaviour.
  GC-2 rewrites the table accordingly. The per-category pass-rate targets of §27.2.2 are not evaluated by G2 (D-c: "not 100%");
  G2 reports pass counts and gates only on new failures of core tests (§6).
- **R-x26**: the 27 `sec=y` rows of the architect's `all.verified.tsv` are input for finding the scope, not a to-do list. A
  violation of a declared invariant is fixed; a feature that is not offered is stated. A row outside the security gate, or
  stated as not offered, still counts under exit condition (c) (dependency-order X26; D-g).
- **R-name**: a gate job has a fixed `name:` and reaches the required check only through the aggregate job `CI result`
  (`.github/workflows/ci.yml`, the comment above `ci-result`; ruleset `main-protection` requires that one context — re-read
  2026-12-19 with `gh api repos/send/elidex/rulesets/13294991`: `required_status_checks` = `CI result`, enforcement active,
  no bypass actor, not strict). No gate job is added to the ruleset by name.

Entry state of the D-a prerequisites: the cargo-deny PR landed (`84d70d0e3`, #871); `CI result` landed (`2bfdc4799` #859,
`76cd80e80` #867). Of the Python pin, PR-0 (`660e594c6`, #586), PR-1 (`aa17901f5`, #601) and PR-2a (`93a7a5233`, #883) landed;
PR-2, the refusal inside each Python entry point, has not, and `#11-python-pin-program-residuals` is open. PM 1376 approved D2
(the Python pin is complete) with PR-2 in it; the user changed that one point on 2026-12-20 (PM 2000): PR-2 does not go ahead
of building the three gates into CI. D2 is met by PR-0, PR-1 and PR-2a, so no slice here waits for PR-2. PR-2 is not
cancelled: it starts when the three gates are built into CI (what that means for G3, which has no job: Q9, §10).

## §2 Coupled invariants

The program holds seven invariants at once. Each is stated in the section named; this section lists the pairs that intersect.

- **N — never vacuous** (§4.1): a gate job that ran zero checks, missed a test it requires, or lacks a pinned input fails. A
  record does not report as absent what it cannot observe (§7.2).
- **A — aggregate** (R-name): the only required context is `CI result`, which counts `skipped` as passed.
- **P — pinned inputs** (§4.2): a gate's verdict is a function of the commit and inputs pinned in the commit.
- **K — one known-failure route** (§4.3): a known failure is a ledger slot; gate files only point at it.
- **X — exit (c) is independent** (D-g): no gate file narrows what (c) counts.
- **B — basis order** (CLAUDE.md): expected values come from the spec, then from ECS principles; another engine is evidence
  only. Compat behaviour is not a core expectation (§6).
- **M — measurement is not a gate** (D-e): the ECS record never fails a PR on a measured value.

| Pair | Intersection, one line |
|---|---|
| N × A | A gate job may be skipped only by the same path-filter `if:` as `check`; every other reason for not running must surface as `failure`, because `CI result` cannot tell a filtered skip from a silent one. Inside a job the same holds per test: the result comparison (§4.1) turns a test that did not run into a `failure`. The workflow-shape tests pin each gate job's `if:`, its `needs:` membership and its comparison step. |
| N × P | A missing or hash-mismatched pinned input is a failure of the gate job, never a reduced run; a declared test ID absent from the pinned snapshot is a failure, not a skip. |
| N × K | A known-failure entry covers one assertion (a test, a WPT subtest) or one problem of the site walk-through (§7.4); the job still fails when the entries cover every test it requires. A test without a result has no assertion to exempt. G1 admits no entry (§4.3). |
| A × P | The path filter decides whether a gate job runs, and a skipped job counts as passed. So the filter lists every gate table and every pinned input: a PR that changes only a table or a manifest still runs the jobs it affects (§4.1, *Events*). |
| A × M | The recording job lives in its own workflow (§8.2), outside `ci.yml`, so no measured value can reach `CI result`; it fails only for "no record produced" (§8.3). |
| P × B | Pinned WPT files are inputs, and their assertions carry the expected side; a core ID therefore names the spec section behind it, and a tentative or non-standard test cannot be one (§6). A G3 test is written by us from the cause, with the spec section or the elidex principle as its expected side (§7.3); it holds no site content, so it needs no pinned input. No expected value is another engine's output. |
| P × M | The record stores the commit, the runner image and the toolchain version beside each value, so a step in the series can be attributed to an input change. |
| K × X | An entry in a gate's known-failure file or "not offered" list, or an `unguarded` row, changes what the gate asserts, not what (c) counts; each entry carries the slot ID so (c)'s judgment sees it, and the PM's checker compares the two sides in both directions (§4.3). Removing a test ID or a site is not an exemption either: the behaviour stays a slot, and the change declaration (§4.1) names it. |
| K × P | The gate's tables are tracked files and the change check reads their old version from the commit, so weakening one is a declared line in the PR that does it. The same holds for the inputs that decide how much a check covers: the fuzz corpus, seed and least number of inputs, the miri selection, the allowed broker edges and the recorded subtests (§4.1). |
| B × K | A site that elidex fails on stays in the list with its problem recorded; an exclusion states a fact about the site (§7.1), never that elidex fails on it. |
| X × B | "Not offered" is a statement about elidex's surface today (basis (2)), neither a decision never to offer the feature nor a claim that the spec permits the absence; the spec-side defect stays in the ledger. |
| M × B | The record compares elidex with itself over time and with a structural control (§8.2), not with another engine. |

## §3 Spec coverage map

This umbrella implements no spec algorithm. It cites spec concepts only to anchor what a gate observes; each slice's plan owns the
step-level map. Looked up with `.claude/tools/webref` (`heading`, `dfn`, `body`) on 2026-12-19 and 2026-12-20.

| Spec section | Concept | Used by | Step-level map owned by |
|---|---|---|---|
| WHATWG Fetch §4.10 CORS check (`#concept-cors-check`) | steps 6 and 7: `Access-Control-Allow-Credentials` is compared with `true` | §5.1 I4 | the net/SW lane's fix plan |
| HTML §7.1.1 Origins (`#same-origin`, `#concept-origin-opaque`) | origin comparison, opaque origin | §5.1 I3 | each owning lane's fix plan |
| HTML §7.1.5 Sandboxing (`#sandboxing-flag-set`) | sandboxing flag set | §5.1 I4, §5.2 | G1-1 |
| HTML §4.10.22.3 Form submission algorithm (`#form-submission-algorithm`) | step 4, the sandboxed forms check | §5.1 I4 | the form program's `fe4a`, `fe4b` and `fe5` |
| CSP Level 3 §6.4.2 frame-ancestors (`#directive-frame-ancestors`) | the directive | §5.1 I4 | G1-1 |
| HTML §7.7 The `X-Frame-Options` header (`#x-frame-options`) | the header's check | §5.1 I4 | G1-1 |
| Web IDL §3.3.7 [Exposed] (`#Exposed`) | on which globals an interface exists | §5.1 I6 | each owning lane's fix plan |
| Web IDL §3.3.13 [SecureContext] (`#SecureContext`) | exposure in secure contexts only | §5.1 I6 | each owning lane's fix plan |
| HTML §7.5.8 Finishing the loading process (`#completely-loaded`) | completely loaded, a fact of the document | §7.2's load heading, as what the shell does not report today; H-1's output only once a slice names a reader (§9) | the slice that names it |
| HTML §3.1.5 Reporting document loading status (`#current-document-readiness`) | readiness | §7.2: what the shell sets today, which is not completely loaded | H-1 |
| HTML §8.1.4.6 Runtime script errors (`#report-an-exception`) | report an exception | H-1's output (§9); §7.2's errors heading | H-1 (how it is reported) |

**Breadth**: 4 specs, 11 entries. Four specs reach the threshold at which a split is recommended; the work is already split
into the slices of §9, and no slice maps more than its own rows. The sections §5.2 cites for features elidex does not offer
are not counted: no slice here implements them.

## §4 Rules common to the three gates

### §4.1 Green and met

- **Gate job**: a job that a gate-table row names. It is a job the program adds, or an existing one when the check runs
  there (`check` for an ordinary test of a crate, which most checks that land with a fix are).
- **Job green** (machine-evaluated per run): every test ID that a row of any state assigns to the job completed, and passed
  or failed under a known-failure entry where the gate admits one (§4.3); at least one of those IDs is not exempted; every
  pinned input was present and matched its recorded hash; no known-failure entry is stale (its test now passes, or its slot
  ID is malformed). G2's rows assign their WPT IDs by naming the file that lists them, the declarations, of which only the
  core IDs count here (§6), and the ordinary tests that guard a crate instead by name; G3's rows name ordinary tests (§7.4).
- **Result comparison**: every gate job, `check` included, writes a machine-readable result per test, and its final step
  compares that file with the IDs the rows assign to the job. A row's state does not matter: a `pending` row whose property
  is checked only in part names the check that runs, and that check is required like any other, so it cannot stop running
  unseen. A missing file, an ID that is absent or did not complete, or a job whose every ID is exempted is `failure`. The
  existing workflow-shape tests (`scripts/python_suites_readers.py`, `scripts/test_python_suites_ci.py`) are extended to pin
  that step, its lack of a condition of its own, and the steps that run the tests, so it cannot be skipped or masked; no
  second workflow reader is written. GC-1 builds the comparison and connects `check` (its plan says how the three OS legs
  count); each later gate job connects itself. `check` can have no exemption: a failing test stops the job before the comparison.
  So G2-3, whose job is the first that can, adds the exemption, the stale entry and the red when every ID is exempted.
  The first slice whose row names a test of `tools` (G1-4 or G3-3) makes `tools` write a result per test and end with the comparison.
- **Not run is not green**: inside a gate job, "input missing", "zero tests collected", "runner could not start" and
  "timeout" are `failure`. The only skip is the path filter (N × A). A gate never moves to a schedule-only workflow to save
  time: a job that does not run on the PR cannot turn the PR red. If a slice measures a gate job as too slow for a PR, its
  plan shards the job; it does not narrow the events.
- **Events**: the events of `ci.yml` (`pull_request` to `main`, `push` to `main`), gated by the `rust` key of
  `.github/ci-paths.yml` plus the gate's own tracked inputs and tables (A × P), which the slice that creates them adds to
  that file under its grammar and complement table (`scripts/test_ci_paths_complement.py`). No second filter definition.
- **Gate table** (NEW, one tracked file for all three gates, owned by GC-1): one row per declared property — the fields of
  §4.3 and the check that asserts it (job and test ID). A `live` row always names a check; a `pending` row names one as soon
  as a check runs for part of its property. A row that names a check that does not exist is red: a job that does not, in the
  `tools` job; a test that does not, in the comparison of the job it names, since only a build knows which tests exist. A
  row is `pending` from the PR that declares the property until the PR that lands the check for all of it; one moves to
  "not offered" only by the user's call (§5.1). No slice lands a gate job whose table has no `live` row.
- **Change check** (owned by GC-1, in the `tools` job, which no path filter gates): compares the gate's tracked tables — the
  gate table, the known-failure file, the WPT declarations with their recorded subtests (§6), the site list and the site
  records (§7.2) — and the tracked inputs that decide how much a check covers — the fuzz corpus, its seed and the least
  number of inputs, the miri test selection, and the dependencies and calls the broker check allows (§9) — with their version
  at the PR's merge base, or at the first parent on a push to `main`. An old version that cannot be read is red; a table or
  input that does not exist there is an addition. The slice that adds one of them adds it to this check, in a form the check
  can compare.
  - A change that **weakens** a gate is red unless the same PR declares it: a row, declared ID or site removed; a row moved
    to `not-offered` or `unguarded` from any state; an `unguarded` line added to a crate that already has a row (§6); `live`
    back to `pending`; a check reassigned, or taken out of a row of any state; an ID moved from core to compat; a
    known-failure entry added; a recorded subtest removed; a corpus file or a test of the miri selection removed; the least
    number of fuzz inputs lowered or the seed changed; a broker edge allowed that was not; a site record removed, or a
    `problem` line taken out of one (§7.2). Strengthening additions need no declaration. An emptied table shows as removed
    rows.
  - A **declaration** is one line the PR adds to a tracked file: the ID, the change, the reason, and the slot or decision. The
    check makes a weakening loud; it does not approve it.
- **Gate met** (machine-evaluable, declared by a person): on one named `main` commit, (1) no row of that gate is `pending`, and
  for G2 every crate of the covered set has a row (§6);
  (2) in the `CI result` run of that commit, `CI result` and every gate job the rows name concluded `success` (not `skipped`);
  (3) the PM's checker (§4.3) passed for that commit against a named version of the ledger, which is not in git: its content
  hash and the date. CI/tools reports the commit and run ID; **the PM records the gate as met** with those and the ledger
  version; ending the campaign on (a)–(c) stays the user's call (PM 118). A later commit that adds a `pending` row un-meets
  the gate by construction.

### §4.2 Pinned inputs

Every gate input that is not the commit's own source is pinned by a tracked manifest (content hash per file, plus the
upstream revision). Updating an input is a PR that changes the manifest and, in the same PR, whatever known-failure
entries the update moves. A gate job uses no live network beyond what `check` already uses (checkout, toolchain, cache); any
further network service is asked of the PM, not decided as a slice detail. G3 has no pinned input: its walk-through uses the
live network and is not a gate job (§7).

### §4.3 Known failures: one place, one route

- One tracked file (NEW, owned by GC-1) holds every known failure of every gate, with one line of reason each. There is no
  per-gate skip list, no in-test `#[ignore]` for a gate test, and no outcome in a site record that sets a problem aside:
  `problem` always points at a test or at a line of this file, unless the finding
  itself was wrong (§7.4).
- The route to an exemption is the ledger slot (D-g). The file is an index of slots that a gate currently observes failing;
  it grants nothing. CI checks form, uniqueness and staleness.
- **What the PM's slot-homing checker reads** (PM 1901; the ledger lives outside the repository, so CI is not assumed to read
  it). Each line carries four fields — gate, ID, facet, state — and the slot ID (`#11-…`) as a fifth where there is one.
  States: `pending`, `live`, `known-failure`, `not-offered`, `unguarded`. `unguarded` says that the surface exists and that
  no check of the gate covers it. It has two uses: a G2 crate row (§6), and the G1 line for the parsers that I1 does not
  claim (§5.2); an invariant cannot move to it. The lines live in three places: every `pending` and `live` row and G2's crate
  rows in the gate table, N and that G1 line in the definition document (§5.2, §5.3), known failures in the known-failure
  file. The checker also reads the change declarations (§4.1), so a removed WPT ID or site still points at a slot.
  - Files to ledger: a slot on a `pending`, `known-failure`, `not-offered` or `unguarded` line must be open. A `live` line
    may carry a closed slot: the regression check stays, and the ID is history, not an exemption.
  - Ledger to files: a gate mark on the ledger row says that a line must exist; the checker follows renamed slots.
  - The PM owns the checker and the mark; GC-1 and G1-1 send the PM the formats.
- G1 admits no known-failure entry for an invariant check (R-x26: a violation is fixed). An invariant whose check cannot
  pass yet stays a `pending` row; G1 is then not met, visibly.

## §5 G1 — security gate

### §5.1 Invariants elidex declares

Each invariant is a property elidex claims of its production path, from CLAUDE.md *Security by structure* and
`docs/design/ja/08-security-model.md` §8.1–§8.2, `22-storage-cache.md` (origin isolation by structure, ADR 23).

| ID | Invariant | How CI checks it | State today |
|---|---|---|---|
| I1 | Memory and heap integrity, in three parts: (a) the HTML parser does not crash on arbitrary bytes; (b) no undefined behaviour in `unsafe` code; (c) no VM value is used after the collector freed it. The parsers of other formats are outside this claim and listed in §5.2 | (a) short HTML-parser fuzz over both tiers of `elidex-html-parser` (G1-2); (b) miri over the tests that exercise `unsafe` (G1-3, D-h); (c) rooting regression tests landed with the VM fixes | no fuzz target and no miri invocation in `.github`, `mise.toml` or `scripts` (grep for `miri` and `fuzz`: 0 hits; control `nextest`: hits in `ci.yml` and `mise.toml`) |
| I2 | The renderer side reaches network, files, clipboard, storage and permissions only through the broker, and the broker validates what the renderer sends | a structural check on the dependencies and on the calls (G1-4): a dependency rule such as `deny.toml` `[bans]` does not see `std::fs`; broker-input tests landed with the fixes, among them the tests of stages N2 and N3 of the network program (dependency-order X47). The row turns `live` only with those | unknown which renderer-side crates do I/O directly — G1-4 measures before declaring |
| I3 | The origin is the isolation key: comparisons use the origin, never its serialization; an opaque origin gets no storage and no cookies; cross-origin geometry is not exposed | behaviour tests per row, landed with each fix | 3 rows open, one fixed (§5.3) |
| I4 | A security check that elidex implements applies on every path the spec applies it to, and rejects exactly what the spec rejects | behaviour tests per row, landed with each fix. Sandboxed forms flag: one row that needs all three cells of the form program, `fe4a-sandbox-forms`, `fe4b-sandbox-no-intent` and `fe5-sandbox` (`docs/plans/2026-12-form-entry-list-umbrella.md` on `main`, #1046), `pending` until `fe5` lands. Checks that exist today without a slot: G1-1 lists them, each with a row, connected to an existing test where one covers the production path and `pending` otherwise | 1 row open, one fixed (§5.3). The forms flag holds for navigation: the one path that navigates checks it (`handle_form_submit`, `crates/shell/elidex-shell/src/content/form_input.rs`), and no test pins that path. Of the checks without a slot, at least one: CSP `frame-ancestors` and `X-Frame-Options` for iframes (`check_framing_allowed`, `crates/shell/elidex-shell/src/content/iframe/load.rs`); its parsers have unit tests (`crates/core/elidex-plugin/src/origin.rs`), and no test calls the function itself |
| I5 | A `Vm` has one World for life, and per-document state ends at one place, the document's release | the `Vm` half: the test of C1 of the unbind program (`#11-unbind-clears-held-object-state`, PM 1858), by which a `Vm` refuses to bind a second World, in release builds too; the per-document half: behaviour tests landed with the fix | 2 rows (§5.3), one per half; C1 does not close the shell's |
| I6 | A global exposes exactly the interfaces WebIDL exposes to it (`[Exposed]`, `[SecureContext]`) | a table-driven test over the installed globals, landed with the fixes | 2 rows (§5.3) |
| I7 | The shell selects no OS sandbox other than `PlatformSandbox::Unsandboxed` while `#11-os-sandbox-enforcer-correctness` is open (D-i) | a pin on the two calls of `apply_sandbox` (`crates/shell/elidex-shell/src/content/mod.rs`) plus the non-x86_64 Linux build of `elidex-sandbox` (G1-5). The per-OS policy-conformance tests PM 208 homes here land with the enforcer's fix (X22), where they can be green; they are not part of "met" (PM 1901) | holds by inspection; not pinned |
| I8–I11 | The engine enforces by default: I8 HTTPS-only; I9 third-party cookie blocking; I10 the permission gate; I11 quota and eviction (CLAUDE.md *Security by structure*) | a behaviour test per item, named once G1-1 has measured whether the item has a production path | not measured; each `pending`. For I11 the code names its own gap: the quota estimate comes from an in-memory tracker (`TODO(M4-8.5)`, `quota_estimate` in `crates/shell/elidex-shell/src/app/sw_coordinator.rs`), and a limit that follows the disk and automatic eviction are still to do (`TODO(M4-8.5)`, `crates/storage/elidex-storage-core/src/quota.rs`); G1-1 starts from these. Moving one to "not offered" is the user's call, item by item, through the PM (PM 1903) |

The existing `deny` job, the weekly `audit.yml` and `codeql.yml` stay as they are. Supply-chain advisories are covered by
`deny` on PRs; the two weekly workflows are not gate jobs (they do not run on the PR) and G1's table does not cite them.

### §5.2 Features stated as not offered

"Not offered" describes the surface today: not implemented yet. Where `08-security-model.md` describes such a feature as designed
(§8.1 the process sandbox, §8.2 CSP), the definition document says "not implemented" and the design document stays as it is.

| Feature | Slot(s) | Observable absence |
|---|---|---|
| Content Security Policy for scripts and the base URL: `script-src` with its nonces and hashes, inline handlers, `base-uri` | `#11-csp-inline-handler-enforcement`; the `base-uri` facet of `#11-document-base-url` | silent: not enforced |
| The other fetch directives of Content Security Policy (CSP Level 3 §6.1): `connect-src`, `default-src`, `font-src`, `frame-src`, `img-src`, `media-src`, `object-src`, `style-src` and the rest | `#11-csp-fetch-directives-not-implemented` (after stage N2 of the network program) | silent: not enforced |
| Subresource Integrity: the `integrity` attribute of `<script>` and `<link>` (Subresource Integrity §3.5) is reflected to scripts and compared with nothing (§3.3.4, *Do bytes match metadataList?*); the `integrity` member that `fetch()` and `Request` take (Fetch §5.4, the constructor's step 23, which sets the request's integrity metadata of Fetch §2.2.5) is not read | `#11-subresource-integrity-not-checked` (the network program, dependency-order X47) | silent: no comparison is made |
| `crossorigin` and `referrerpolicy` on `<script>`: reflected to scripts, and not read by the loader that fetches the script | `referrerpolicy`: `#11-referrer-policy`. `crossorigin`: `#11-script-crossorigin-not-implemented` | silent: the attributes have no effect on the fetch |
| Trusted Types | `#11-trusted-types` | detectable (the API is absent) |
| COEP and Integrity-Policy members of the policy container | `#11-policy-container-members` | silent: headers ignored |
| The seven sandboxing flags of HTML §7.1.5 that the flag set does not hold (`SandboxingFlagSet`, `crates/core/elidex-plugin/src/sandbox.rs`): pointer lock, automatic features, `document.domain`, orientation lock, presentation, downloads, custom protocols navigation | `#11-sandbox-flag-set-sources` | silent |
| Referrer policy sources other than the iframe attribute | `#11-referrer-policy` | silent |
| OS process sandbox | `#11-os-sandbox-enforcer-correctness` | I7 pins the absence |
| External security audit | — (D-b: separate) | — |

Two more sandboxing flags are held and not read yet: navigation, and propagation to auxiliary browsing contexts. They are not
in the table because their readers are planned: slices N2b and N8 of `docs/plans/2026-09-ibp-sandbox.md`.

`frame-ancestors` is I4's. Violation reports are `#11-csp-violation-reporting`, the CSP `sandbox` directive is slice N6
of the same sandbox plan, and `form-action` (CSP Level 3 §6.4.1), not implemented, is `#11-csp-form-action-not-implemented`.

**Not covered, which is not the same as not offered.** elidex parses CSS, images, URLs, HTTP headers and script, and no check
feeds these parsers arbitrary bytes. I1 does not claim them. The definition document carries one `unguarded` line for them,
with `#11-untrusted-parsers-without-fuzz-check` (CI/tools).

Unknown: whether site isolation (`05-process-async.md` §5.2.2) exists on the production path. G1-1 classifies it by the criteria
of §5.3 before its document lands: an invariant row with a check, or a "not offered" row with a slot.

"Not offered" rows whose absence is silent remain S-class slots under (c) (R-x26, K × X).

### §5.3 The 27 `sec=y` rows (PM 1903)

- **V**: concerns a declared invariant — a property that CLAUDE.md *Security by structure* or
  `08-security-model.md` says holds, or a check elidex implements on at least one path. A check that is missing on another
  path is a violation, not an absence: to a page author the feature looks present. It is fixed; the check lands with the fix.
- **N**: a feature with no implementation on any path, including one a design document describes but nobody has built. Stated
  in §5.2. The items CLAUDE.md lists as enforced by the engine are V even if unbuilt (I8–I11).
- **O**: not a property of isolation or integrity. Outside this gate, still counted under (c) by its class.

The population is the 27 rows as classified. Matched against the ledger by ID on 2026-12-19: one is closed since
(`#11-rsa-keygen-search-budget`); the other 26 were not, and 7 of them are ledger pointers to the file that defines the slot.
Read again on 2026-12-23 at `978424cb5`: `main` has fixed two more, marked below; G1-1 connects each to the test its fix
landed with (§5.4).

| Slot | Map | Note |
|---|---|---|
| `#11-vm-operand-rooting-by-construction` | V · I1 | VM P4 |
| `#11-vm-do-new-instance-rooting` | V · I1 | VM P4 |
| `#11-bound-dispatch-soundness-by-contract` | V · I1 | dormant (sound by a `# Safety` sentence); miri is its check (G1-3) |
| `#11-renderer-clipboard-broker` | V · I2 | class Q in the tsv; structural |
| `#11-ws-broker-protocol-validation` | V · I2 | defect is in `crates/net/elidex-net`; owner: the CS lane, one of the Codex lanes (PM 1914) |
| `#11-postmessage-target-origin-opaque-compare` | V · I3 | fixed by #1153 (`f3dbfbf89`) |
| `#11-storage-opaque-origin-securityerror` | V · I3 | |
| `#11-cookie-opaque-origin-securityerror` | V · I3 | |
| `#11-intersection-observer-cross-origin-rootbounds` | V · I3 | dormant until cross-origin iframe layout is live |
| `#11-acac-exact-true-spec-alignment` | V · I4 | Fetch §4.10; fixed by #1083 (`a06bd89b1`) |
| `#11-worker-script-mime-check` | V · I4 | the tsv notes its spec claim was not looked up; the fix plan verifies it first |
| `#11-stale-entity-across-document-swap` | V · I5 | shell-held entities; a separate defect from the row below |
| `#11-wrapper-cache-cross-dom-discriminator` | V · I5 | closed by C1 (I5), not by the agent-scoped World (B1), so (c) does not wait on B1. B1 keeps the per-realm reset and the move to components as its own requirements |
| `#11-secure-context-window-interface-gating` | V · I6 | |
| `#11-worker-scope-exposes-window-only-interfaces` | V · I6 | |
| `#11-csp-inline-handler-enforcement` | N | |
| `#11-trusted-types` | N | class L |
| `#11-policy-container-members` | N | |
| `#11-sandbox-flag-set-sources` | N | class U in the tsv |
| `#11-referrer-policy` | N | |
| `#11-os-sandbox-enforcer-correctness` | N | plus I7; eight defects, S1–S8: seven in PM 208, S8 (Linux namespaces) added by PM 209. S7, the build on other Linux architectures, was fixed by #1076 (`95962eb5c`). G1-5 checks the others again |
| `#11-form-navigation` | O | correctness of submit → navigation; the forms-flag facet is V · I4, three cells |
| `#11-document-base-url` | O | URL resolution; `base-uri` facet is N |
| `#11-domparser-full-document-parse-fidelity` | O | `sec=y` is the classifier's inference, not ledger text |
| `#11-event-handler-target-determination` | O | |
| `#11-html-fragment-serializer-conformance` | O | facets (d)(e), the serialize/parse round trip, become an invariant if elidex declares a sanitizer API |
| `#11-rsa-keygen-search-budget` | O | termination, not isolation; closed by #934 (`61a8f960`) |

Counts: V 15, N 6, O 6. A row counts once, by its Map cell; a facet with another letter is named in the Note and not counted (one V
facet, `#11-form-navigation`; one N facet, `#11-document-base-url`). I8–I11 are not among the 27 rows. The starting scope of
the Codex lane of D-f is the V and N rows in net/SW and shell/app, plus those of I8–I11 that G1-1 finds in these areas.

### §5.4 Green for G1

§4.1 states green and met; this section adds only what is G1's own. G1's part of the gate table has one row per V row, V
facet and item of I8–I11, one per security check that exists without a slot (I4), and one per other check without a slot (I1
(a), (b); I2; I7). Beside §4.1, "met" needs the definition document to list every N row and N facet, and the `unguarded` line
of §5.2. A V row turns `live` when its defect is fixed, or, if it is dormant, when its check runs;
`#11-wrapper-cache-cross-dom-discriminator` does so when C1 lands. A V row whose fix landed before the gate table exists is
connected by G1-1 to the test that fix landed with. Until then the fuzz, miri and structural jobs gate what they assert, and
the table says what is still pending.

## §6 G2 — WPT gate

- **Ingestion** (G2-1): a snapshot of upstream WPT files at one recorded upstream commit, pinned per §4.2. Only files a
  declaration needs (tests, their support files, the harness scripts) are in the snapshot; G2-1 starts from a provisional list
  of IDs, so it does not wait for G2-3. The snapshot is in-tree (PM 1901), so local `mise run ci` and CI read the same bytes
  with no extra network. Today there is no upstream WPT in the tree, no submodule, and
  `crates/tools/elidex-wpt` is a JSON harness of elidex's own format with one suite of 10 cases
  (`suites/cascade.rs`; `grep -c 'case('` gives 11 lines, one of which is the helper's `fn case(` definition).
- **Runner** (G2-2): executes upstream harness tests in elidex — page load, script execution, one result per subtest, and the
  harness status apart from them — through the shared headless load entry (H-1), in the mode the ID asks for (*Core and
  compat* below). It uses H-1's evidence that scripts ran and the exceptions H-1 hands back, so a file whose scripts never
  executed, or threw, is not read as a file with no failing subtest. The runner replaces the JSON harness in
  `crates/tools/elidex-wpt`; the cascade cases move to ordinary tests of the crate they exercise or are replaced by upstream
  IDs in the same slice, so two conformance harnesses do not coexist (*One issue, one way*).
- **Declaration** (G2-3): each crate with declared IDs (*Covered set* below) lists them in its own manifest, in the shape
  the workspace already uses for per-crate declarations read by a tool crate (`[package.metadata.elidex.feature-profiles]`,
  read by `crates/tools/elidex-feature-profiles`). The runner discovers declarations; no central list of IDs. A declaration
  may name a file; results and known-failure entries are per subtest. Beside a declared file stands the tracked list of the
  subtests it last reported, written by the runner.
- **Covered set** (CLAUDE.md *Supported-surface testing*): every crate that provides web-facing behaviour, whichever crate
  defines its handler trait, or if it has none. A rule built on the traits of `elidex-plugin` alone would miss
  `elidex-dom-api`, whose trait `DomApiHandler` is defined in `elidex-script-session`, and the HTML parser, `elidex-net` and
  `elidex-js`. Each crate of the set has a row in the gate table that says one of three things: the IDs it declares; the
  named tests that guard its surface instead; or `unguarded`, with a slot (§4.3). The named tests are IDs the row assigns to
  the job that runs them, `check` as a rule, so the result comparison (§4.1) requires them like any other. A crate whose
  surface is guarded in different ways has one line per part, told apart by the facet field; each line has one state, and an
  `unguarded` line has its own slot. Adding an `unguarded` line to a crate that already has a row is a weakening (§4.1). A
  crate of the set without a row is red once G2-3 has landed, and G2 is not met while there is one. G2-3 owns how the set is
  found from the code; a list written by hand does not count, because a new crate would not be on it.
- **Core and compat** (CLAUDE.md *Core vs compat split*): each declared ID is marked core or compat. A core ID runs with the
  compat layer off and gates the PR. A compat ID runs with it on; its result is reported and gates nothing, since compat is
  best effort. Without the mark, a test that passes only through a compat shim would count as core coverage: the shell builds
  every page in `EngineMode::BrowserCompat` today (`crates/shell/elidex-shell/src/pipeline.rs`). A test that needs
  sloppy-mode semantics is compat. Moving an ID from core to compat is a weakening (§4.1). What the core mark shows is
  limited: the test passed without any surface that is classified as legacy today. A legacy surface not classified yet stays
  on in both modes.
- **Basis of a core ID** (B): the declaration names the spec section the test asserts. A test that upstream marks as
  tentative, or that asserts non-standard behaviour, cannot be a core ID.
- **Green**: §4.1 for the core IDs, where a declared file's IDs are its recorded subtests and its harness status. A recorded
  subtest that no longer reports is an absent ID, so it is red even when the harness ends normally; a reported one that is
  not recorded is red until the PR records it; taking one off the record is a weakening (§4.1). An exemption covers one
  subtest; a harness error, an early end or a timeout cannot be exempted. A declared ID missing from the snapshot is red
  (N × P).
- **One exemption route** (D-g): the declaration states what is guarded against regression; it classifies nothing. An
  undeclared test is unguarded, not "unsupported"; a known failure inside the declared set is a slot; a removal from a
  declaration is a weakening (§4.1) and names the same slot the failure would have. The (c) judgment reads the ledger only.
- **Reported, not gated**: the results of compat IDs, and pass counts per category (R-evidence).
- **Met**: §4.1, with a row for every crate of the covered set. No pass-rate threshold (D-c): the table shows which crates are
  `unguarded`, so a small set of passing IDs cannot be read as coverage of the rest.

## §7 G3 — the 100 sites, gone through

G3 has two parts (PM 2024). The **walk-through** is done by a person or an agent, outside CI: each listed site is opened in
elidex over the live network and looked at for problems. What **CI** runs is ordinary tests in the crate that owns each
cause, under `check`, named by gate-table rows like any other row (§4.1), and a check of the records' form in the `tools`
job (§7.5). G3 has no job of its own, and nothing of a site is stored. Live sites are opened only in an isolated guest,
never on a person's own account (Q12, §10).

### §7.1 The list

The survey lists 451 + 449 sites (`crates/tools/elidex-crawler/data/sites-ja.csv`, `sites-en.csv`; `29-survey-analysis.md`
§29.1). The user's gate is 100 sites (D-d). **G3-1** fixes the selection rule and the tracked list it yields, with no site
opened:

1. candidate order: within a stratum, CSV order;
2. strata: language × category, in proportion to the survey's own distribution, with the rounding and what happens when a
   stratum runs short;
3. exclusion: a fact about the site that prevents a look — it is gone, it needs an account, its content is for adults only,
   an ordinary request that does not name elidex is refused too (the reason gives the status), or it shows nothing without an
   agreement that cannot be refused (PM 2830, PM 2843) — recorded in the list with its reason and date; the next candidate of the
   same stratum takes its place. That elidex fails on a site is never an exclusion (B × K). `robots.txt` is a ground only for
   an unattended walk by an agent (Q13).

So the list is a function of the two CSVs, the rule and the recorded exclusions. The rule reads the three columns
(`url,category,language`) and the row order, nothing else; the two files give 20 strata and share no URL. Whether CSV
order means anything was not checked; the rule does not depend on it. The slices that open sites add the exclusions they
meet; replacing a site is a weakening (§4.1), and the exclusion line is the reason its declaration gives. Of the crawler,
G3 uses the two CSVs, and `robots.rs` for an unattended walk (Q13).

### §7.2 Going through a site, and its record

**Checklist.** One fixed checklist with five headings: load, errors, layout, paint, input. Each item is a concrete action
and a concrete thing to compare, with the expected side derived as §7.3 says. G3-2 settles the items by using them on real
sites; this memo lists none. A record names the checklist version it used; a record made under an older version counts
only when the items added since have been looked at.

**Record.** One tracked file per site, in a directory G3-3 names. The walk-through writes it, outside CI. It holds no site
content — no markup, text, image or screenshot; what was seen is described in our own words. It states:

- the site (its list entry);
- per look: the elidex commit, the date, who looked, the checklist version, and what the engine printed in that run
  (below). A site that is opened again gets another look, and each outcome names the look it comes from, so the record
  always says at which commit an item was seen. G3-2 settles the shape;
- for each checklist item, one outcome: `ok`, `problem <ID>`, `not applicable <reason>`, `blocked <ID>` (the item could
  not be looked at because of that problem) or `undetermined`;
- for each `problem`, and for each suspected difference that was looked into and judged not to be one: what was done, what
  was compared, and the reason for the judgment — the spec section or the elidex principle (§7.3). A later reader can then
  see what was looked at and why it was, or was not, a problem.

**What the engine reports today** (read in the code, nothing run). The shell opens a URL in a window through `cargo run
--example hello -p elidex-shell -- <url>` (`run_url`); `https` is on that path (`elidex-net` uses rustls). Without new
code a look yields the window (paint, and input by hand) and what the shell writes to stderr: that the document failed to
load (`load_initial_document`), that an exception reached `VmInner::report_exception`, that the content thread panicked, and
lines that other code writes itself, such as those for a timer callback, a custom element reaction, an observer callback,
an unhandled promise rejection and `console`. Not available without new code: whether the document became completely loaded
(HTML §7.5.8; `dispatch_lifecycle_events` sets the readiness `complete` of HTML §3.1.5 itself and reports nothing outward),
the counts of elements, layout boxes and display-list items (fields of `PipelineResult`, read only from code), and a
screenshot. **Required** in a record are only what the shell prints today and the commit. Anything more is written where it
exists and is never required, so the walk-through waits for no new output and not for H-1, and no second way to report load
state or exceptions is built beside H-1's.

**What the errors heading may say.** Silence on stderr does not mean that no error happened. An uncaught exception in an
initial script and one in an event listener are printed since #1089 (`8baffd51c`). A subresource that fails to load is still
logged only through `tracing`, to which the shell attaches no output, and whether every other callback prints its exception
was not checked. So the errors heading never says "none". It says what was printed, and what could not be observed at that
commit. A missing report of an exception belongs to `#11-html-report-an-exception` (VM P4); a failed load of a subresource
needs an owner of its own, which G3-2 asks of the PM. A kind of error leaves the "could not be observed" part when its report
has landed.

**Gone through** (the user's decision, Q11): a site counts only when none of its items is `blocked` or `undetermined`, so a
site whose page does not load is opened again after the fix.

**Local copies.** A page may be saved while a problem is investigated: outside the repository tree, and deleted when the
test exists, or when the slot holds the reproduction in our own words. The record has one line per site for this: the date
of deletion, or that no copy was made; the form check requires it. That the file is in fact gone cannot be checked from
the repository.

### §7.3 What a problem is

By basis order (B):

1. **Spec**: the page's own markup, style or script, read from its source, requires something under a spec section, and
   elidex does something else. The record cites the section, looked up as CLAUDE.md *Spec citation* requires.
2. **elidex's principles**: a panic, a hang, a silent loss (input, a request or an error dropped without a report), or
   something elidex declares as supported not working.
3. **Evidence**: that another browser/engine shows the page differently may prompt a look; it is never the stated reason
   and is not recorded as an expected value. The record has no field for another browser's name.

A feature elidex does not offer is a problem too: its ID points at the existing slot, or a new one. When the looker cannot
derive what the spec requires, the outcome is `undetermined`, and it is settled before the site counts (Q11).

### §7.4 From a problem to a test or a slot

- **One cause, one problem ID**, however many sites show it; every record that meets the cause carries the same ID.
- **Test**: written by us, minimal, reproducing only the cause, with no copied site content; its expected side is the spec
  section or the principle (P × B). It fails before the fix and lands with it, in the crate that owns the cause (a red
  test cannot land); the fix PR shows it failing without the fix. The same PR adds the `live` gate-table row that names it
  once the gate table exists (GC-1); before that the test lands alone, and G3-3 fills the row from the record. No fix
  waits for a G3 slice.
- **Slot**, until then, or when the cause cannot be fixed soon: a ledger slot with an owner, a re-evaluation date and the
  minimal reproduction in our own words; the problem ID is a line of the known-failure file with that slot (§4.3). No
  `pending` gate-table row is made for it, since PM 2024 lets G3 be met with the slot open. Such a line has no test, which
  only G3 admits (PM 2038); the PM's checker reads it from G3-3 on. When the fix lands, the line leaves the file in the PR
  that adds the row. A line without a test cannot go stale by a passing test; it is stale when its slot closes, which the PM's
  checker sees (§4.3: the slot on such a line must be open).
- **No second route** (§4.3, K × X): a record grants nothing. A `problem` outcome whose ID is neither a `live` row nor a
  known-failure line is red in the form check (§7.5); a line that no record points at, and an ID on both sides, are red
  too. An ID that turned out to be no problem is dismissed in its record, with the reason and the basis; that says the
  finding was wrong, never that a problem is accepted (G3-2's plan, §5.2). The slot stays counted under exit condition (c), which G3 does not touch (D-g).

### §7.5 Against meeting the gate by not looking

- **(a) What the engine printed**, and the commit (§7.2). Both can be copied without looking, so this is a weak guard; (b)
  and (c) carry the weight.
- **(b) A control**: before a looker's `ok` counts, the method finds defects known beforehand on pages that show them,
  without being told where. G3-2 picks them, and says what "a looker" is when an agent looks (the session, the model or the
  version of the procedure); G3-2 takes the first set from the slots open that day, and before each later looker's control
  G3-4 replaces a defect that has been fixed at that commit.
- **(c) A second look**: a sample of sites is gone through again by someone who has not seen the first record. A problem
  the first look missed sends the batch back. G3-2 sets the sample and batch sizes from what the first handful shows, not
  before (PM 2038), and keeps them small.
- **(d) The form check** (G3-3, in the `tools` job): the list has 100 sites; each has a record when the gate is declared;
  every item has an outcome; every reason field is filled; each problem ID resolves (§7.4); removals are declared (§4.1).
  It checks form and references only: it cannot tell whether anyone looked or whether a judgment is right. (a)–(c) are
  what address that, and they are procedures a person vouches for, recorded with the declaration of "met".

### §7.6 Green and met

**Green**: §4.1. G3's rows are one per problem whose test has landed, and one for the form check. **Met**: §4.1, and,
reported with the commit: all 100 sites have a record and count as gone through (Q11); the control of (b) was passed by
each looker; the second look of (c) is done with no batch outstanding. No minimum number of sites without a problem is
part of "met" (PM 2024 asks that every problem be a test or a ledger entry, not that there be few).

**Age of a look.** There is no limit: the walk is done once (D-d). Each look names its elidex commit (§7.2), and the
declaration of "met" states what that does not show: an `ok` holds for the commit of the look, and a defect that came in
after it, or a change of the site, is not seen. What guards the engine afterwards is the tests.

## §8 The ECS measurement record

### §8.1 What the design claims, and what touches it today

| Claimed quantity | Where claimed | Existing bench that touches it | Gap |
|---|---|---|---|
| Cache efficiency of DOM storage | `01-executive-summary.md` (data-oriented design; DOM storage row), `28-adr.md` ADR 3 | `style_resolve` (`resolve_100_flat`, `resolve_1000_flat`, `resolve_deep_100`), `layout_bench` (`block_100`, `flex_20`), `dom_collection` (walks the tree only when the subtree version changed) | none isolates storage traversal from the algorithm; no scaling series; none measures cache-line use |
| Natural parallelism of style and layout | same; `02-architecture-overview.md` (parallel style, parallel layout) | none | no crate of the workspace names rayon and no `par_iter` exists in `crates/` (grep 2026-12-23, control `criterion` hits; wasmtime uses rayon inside itself) — the quantity cannot be measured until parallel passes exist; the record lists it as absent, not as zero |
| Memory lower than a tree of objects | `01-executive-summary.md` (DOM storage row, about 40% less), `27-testing-strategy.md` §27.3 | none | no bench measures memory |

`css_parse` does not touch the ECS and is not part of this record. `event_dispatch` builds the JS event object on an existing
wrapper and does not walk the DOM: it is recorded as a reference value for the VM and supports no claim in the table.
`mise run bench` runs three of the five bench targets (`mise.toml`, `[tasks.bench]`); the two `elidex-js` benches are outside it.

### §8.2 What is recorded

- Per commit on `main`: for each bench in the set, the quantity, plus commit, runner image, toolchain version (P × M).
- Preferred quantities are deterministic ones — bytes held per node (what counts: *Memory* below), allocation counts, operation
  counts — which do not vary with the runner. Wall-clock time is recorded as a ratio between two measurements taken in the
  same job on the same runner (the commit and its parent, or the workload and its control), never as an absolute.
- The comparative claims ("less than a tree of objects") are measured against a structural control: the same workload over a
  pointer-linked tree. It counts as evidence under seven conditions (PM 1903):
  1. Only the storage differs. The bench asserts that both sides do the same operations (nodes visited, fields read).
  2. The record says what the control is: the smallest tree of objects (one heap allocation per node, pointers to children,
     only the fields the workload reads; for the memory claim, see *Memory* below), written for elidex, not an existing
     engine, not optimised, and the limits that follow.
  3. Deterministic quantities come first: bytes per node, allocations, indirections per visit. Time only as the ratio above.
  4. E-1's plan writes a prediction for each claim before anyone sees a number. A prediction that fails goes to the PM and the
     user as "the claim is not supported"; it turns no PR red (M).
  5. The record says what the control does not show: it tests storage layout only, not parallelism or overall superiority.
  6. Value other than speed shows in structural counts over time (entity-keyed side stores, rendering's writers into the DOM
     tree, derived caches synced by hand). E-1's plan decides whether to record them, counted as in the architect's audit.
  7. The control lives only in the bench crate: production does not reference it, and it does not grow into a second DOM.
- For each claim the record states the observed quantity, what it can support and what it cannot:
  - **Memory**: for the memory claim both sides hold the node's whole DOM data, the same data on each, while "only the fields
    the workload reads" (condition 2) is for the speed claim (PM 2184). Heap memory that the data owns, such as strings and
    attribute lists, counts on both sides. What each side needs to keep its structure counts too: for the tree, one
    allocation per node and the pointers; for the ECS, the library's own bookkeeping and reserved capacity not in use. The
    bytes per node are the total, with these parts shown as a breakdown (PM 2750). "Whole" is taken from the components a
    node's entity carries in the bench's world, and the bench asserts that both sides hold the same data. The reduction in
    the total is shown beside the design document's figure of about 40% (`01-executive-summary.md` §1.4). "Lower" alone does
    not support that figure.
  - **Cache**: cache-line use is measured directly, or the record says that indirections per visit are a proxy and what they
    miss (the same count can touch a different number of lines).
- The series is stored on a data branch of this repository (PM 1901), not in a third-party service or expiring artifacts. One
  job holds the write permission, in its own workflow that runs on `push` to `main` only, never on `pull_request`. E-1's plan
  shows that the code that measures runs without that permission and nothing else can reach the token; that concurrent pushes
  lose no commit's record; and that a failed save counts as no record (§8.3).
- E-1 starts with the existing ECS-touching benches, the memory quantity and the control; E-2 adds scaling series and, when
  parallel passes exist, the parallel ratio.

### §8.3 Why a noisy runner does not void the record

It is a series, not a verdict (M): no single entry decides anything, and a step in the series is read against the inputs
recorded with it. Deterministic counts carry no runner noise at all. Timing enters only as same-job ratios, where the noise
common to both sides cancels and the remainder is visible as scatter around the series. The recording job fails only when
it produces no record; a measured value never fails it.

## §9 Slices

Owner is CI/tools unless stated. "Entry" is what must be true before the slice's plan is written, or, where the cell
says so, before a later step.

| Slice | Owns | Depends on | Entry condition | Edges to other lanes |
|---|---|---|---|---|
| **GC-1** gate table and known-failure file | the two tracked files (§4.1, §4.3); the change check and its declaration file; the result comparison over rows of every state, connected to `check`, without the exemption rules (G2-3); the workflow-shape pins for gate jobs (N × A); the path-filter entries of the tables (A × P); its plan sends the PM the file formats | this umbrella approved | — | PM's slot-homing checker (§4.3), which does not block it |
| **GC-2** correct `27-testing-strategy.md` | §27.2.3, §27.3 (table and the blocking sentence), §27.4's continuous-run claim, per R-bench and R-evidence | — | before its PR: the user has approved the old → new text, sent through the PM, since the document is ratified | none (doc only) |
| **G1-1** security gate definition document | the document, with the final §5.1–§5.3; the list of security checks that exist without a slot (I4); the measurement of I8–I11's production paths, then the classification of site isolation (§5.2); the `unguarded` line for the parsers outside I1, and a slot for site isolation if it is classified as not offered (§5.2); the amendment of the single-pin policy (Q3); the gate-table rows: `pending`, or `live` where a test on the production path exists | GC-1 | — | fixes the scope of the Codex lane of D-f (§5.3) |
| **G1-2** HTML-parser fuzz job | fuzz targets for both parser tiers, the committed corpus, a fixed seed and the least number of inputs a run must execute (fewer is red, N), these joined to the change check, the job `Security: parser fuzz`, I1(a) `live`; the second pin, if it lands before G1-3 (Q3) | G1-1 | before its job lands: the second pin is there, or it adds it | parser owners (L3) fix what it finds before it lands green |
| **G1-3** miri job | the job, the test selection and its entry in the change check, I1(b) `live`; the second pin, if it lands before G1-2 (Q3) | G1-1 | before its job lands: the second pin is there, or it adds it | VM P4 (`#11-bound-dispatch-soundness-by-contract`) |
| **G1-4** broker-boundary structural check | the measurement of today's dependencies and calls, file I/O included; the check, in a job that can write a result per test (§4.1), so not `trip-wires`, which declares no interpreter; the list of allowed edges and its entry in the change check; if this is the first slice whose row names a test of `tools`, `tools` writes a result per test and ends with the comparison (§4.1); I2 turns `live` when its rows are closed and the tests of X47's stages N2 and N3 have landed | G1-1 | `#11-renderer-clipboard-broker` closed, or the check lands scoped to the edges that hold with the row still `pending`, which names the check (§4.1) | shell/app, net/SW; the network program (X47): the tests of its stages N2 and N3 |
| **G1-5** OS sandbox pin | I7's pin, the non-x86_64 Linux build of `elidex-sandbox`, a new check of the enforcer defects still open (S1–S6, S8) | G1-1 | — | dependency-order X22 |
| *(no slice)* checks that land with a fix: I1's rooting tests, I2's broker-input tests, I3–I6, I8–I11 | each check lands in the owning lane's fix PR, which also flips its table row | G1-1 | per row | I1 rooting: VM P4. I2 broker input: the CS lane for `#11-ws-broker-protocol-validation` and for stages N2 and N3 of the network program, and shell/app for `#11-renderer-clipboard-broker`. I3–I6, I8–I11: VM P4 (C1 for I5), L3 (the form program for the forms flag), net/SW, shell/app, Layout |
| **H-1** headless load entry | one entry that loads a document from bytes, in the engine mode the caller names (core or compat, §6), runs scripts to the end of observation (its plan defines that end for a page whose timers repeat), and hands back what a named reader uses: whether the document had scripts to run with evidence that they ran, and the exceptions reported (§3), both for G2-2. Whether scripts ran is a fact of the document: a component on the document entity, written by the load phase; H-1 reads it and keeps no state of its own. Completely loaded would have the same home; it is not built until a slice names a reader. Read access to the world and to the display list is added only if G2-2's plan needs it: G3 does not use this entry | G1-1; for the exceptions, `#11-embedder-diagnostic-channel` (the output channel) and the part of `#11-html-report-an-exception` by which every script entry reports through one place: initial scripts and listeners do since #1089, and the callbacks that write their own stderr line do not yet | the shell/app lane has started: it has no driver now, and starts once G1-1 fixes the security scope (D-f). Scout: what `build_pipeline_from_url` / `build_pipeline_from_loaded` (`crates/shell/elidex-shell/src/document_activation.rs`) already give without a window; how a test entry selects `EngineMode::BrowserCore`, which a real session may not use before `#11-async-core-storage-cookiestore` lands (`crates/core/elidex-plugin/src/spec_level.rs`) | shell/app owns the entry; CI/tools owns its use; VM P4 owns the exception reports |
| **G2-1** WPT snapshot | the provisional ID list, the pinned snapshot, its manifest and verifier | — | the upstream licence text is read, with the `deny` and attribution rules it triggers; if it does not allow an in-tree copy, the location goes back to the PM | none |
| **G2-2** WPT runner | the runner in `crates/tools/elidex-wpt` (results per subtest, harness status apart, core and compat mode), retirement of the JSON harness | H-1, G2-1 | upstream's harness scripts were tried with the compat layer off. If they do not run that way, the question goes back to the PM; the core IDs are neither run with compat on nor all marked compat, since both would empty the gate | VM (script harness needs), shell/app |
| **G2-3** declarations and the job | the declaration shape with the core or compat mark and the spec section of a core ID; how the covered set is found from the code, and a row for each of its crates (§6); first declarations; the declarations and recorded subtests joined to the change check; in the result comparison, the exemption of a known failure, the stale entry and the red when every ID is exempted (§4.1); the job `WPT (declared set)`, G2 rows `live` | G2-2 | at least one crate has passing core IDs to declare | every lane that owns a crate of the covered set adds its IDs or names its tests; the PM registers the slots of `unguarded` rows; cells that read geometry or style right after a write wait on `#11-forced-style-layout-flush-on-script-read` (X01), and those over tables or generated content also on `#11-render-constructs-in-dom-tree` |
| **G3-1** the selection rule and the list | candidate order, rounding and short strata, exclusion rules, the tracked list of 100 (§7.1) | — | — | none |
| **G3-2** first sites, checklist and record format | a first handful of listed sites gone through with the shell as it is today; the checklist; the record's fields and format; the control defects and the sizes of §7.5; the problems it finds, as slots | G3-1 | before a live site is opened: Q12's trial has passed and the user has chosen the place (Q12). It waits for no GC or H slice, so its slots are registered directly; they enter the known-failure file when G3-3 lands. Its sites count later only if their records satisfy the final form | the lane that owns each cause |
| **G3-3** the records and their check | the record directory, the form check in the `tools` job (§7.5 (d)), the list and the records joined to the change check, G3's rows and known-failure lines; if this is the first slice whose row names a test of `tools`, `tools` writes a result per test and ends with the comparison (§4.1) | GC-1, G3-2 | — | PM's slot-homing checker (§4.3) |
| **G3-4** the walk-through | all 100 sites gone through, with the control and the second look of §7.5; the exclusions it meets | G3-1, G3-2, G3-3 | — | the lane that owns each cause; after G3 is met the K2 program may start (D4) |
| *(no slice)* G3 tests that land with a fix | each test lands in the owning lane's fix PR, with its `live` row and the removal of the known-failure line where those files exist; otherwise G3-3 fills them from the records (§7.4) | — | per problem | every lane that owns a cause |
| **E-1** ECS record, first set | the bench set, control, predictions, recording workflow and data branch of §8.2 | — | — | Layout, L3 own the benches' workloads |
| **E-2** ECS record, missing quantities | scaling series; parallel ratio when a parallel pass exists | E-1 | — | whichever lane adds parallel passes |

**Start order** (the user's, D-a): G1's slices start first, then G2's, then G3's. It orders starts, not "met", which may come in
any order (PM 1901): holding G2 and G3 behind fixes in other lanes would make no gate stricter. GC-2 and E-1 have no position
in it; E-1 starts early, since the record's use grows with its length. G3-1 and G3-2 start early as well, an exception to D-a that the
user allowed (PM 2766): they depend on no other slice, and a real page shows defects that no other check here looks for. The
list of the 100 sites and the rule that picks them come first (G3-1, from the survey's data, with no site opened), then only a
few of those sites are opened, in an isolated environment and never on the user's account. The rest wait for G3-4, in the order
of D-a. No site is opened before the user has chosen the place (Q12).

**Technical edges** (the only ones `dependency-order.md` takes; there is no data edge G1 → G2 → G3):

- GC-1 → G1-1 and every gate's jobs; G1-1 → {G1-2, G1-3, G1-4, G1-5}
- GC-1's change check → {G1-2, G1-3, G1-4, G2-3, G3-3}: the slice that first adds a gate's table or coverage input to CI (the
  fuzz corpus, seed and least number of inputs; the miri selection; the allowed broker edges; the WPT declarations and
  recorded subtests; the site list and records) adds it to that check; until G3-3 does, a change to G3-1's list is reviewed
  by hand
- G1-1 → the shell/app lane starts → H-1 → G2-2. G2's runner waits on this chain, not on the start order; no G3 slice does
- {exceptions observable by the embedder (`#11-embedder-diagnostic-channel`, the output channel only), every script entry
  reporting its exceptions through one place (the rest of that part of `#11-html-report-an-exception`)}, both VM P4 → H-1's exception
  output (the receiving side, shell/app) → G2-2's harness status
- the tests of stages N2 and N3 of the network program (X47) → I2's row (G1-4) is `live`
- {the row from G1-1, the fix with its test} → a V row is `live`; for a dormant row, {the row from G1-1, its check running}
- G2-1 → G2-2 → G2-3; E-1 → E-2
- G3-1 → G3-2 → G3-3 → G3-4; GC-1 → G3-3. G3 has no edge to `#11-net-http-transport-seam` or `#11-vm-clock-injection` any
  more: those slots keep their own reasons and are no longer a condition of G0

Not in this program: fixing the V rows (owning lanes), the external audit (D-b), fuzz targets beyond the HTML parser (they are
not in PM 118's outline; `#11-untrusted-parsers-without-fuzz-check` holds the parsers of CSS, images, URLs, HTTP headers and
script, and `27-testing-strategy.md` §27.4 lists more), visual regression (§27.5 of the same document).

## §10 Answers to the questions, and what is open

| # | Question | Answer | Source | Where it applies |
|---|---|---|---|---|
| Q1 | Where may site content live? | **Closed**: nothing of a site is stored (user, 2026-12-20). | PM 2024 | §7 |
| Q2 | WPT snapshot in-tree, or fetched? | In-tree, declared files only, if the licence allows it | PM 1901 | §6, G2-1 |
| Q3 | Fuzzing and miri need a toolchain other than the one pinned stable (`rust-toolchain.toml`). | A second pin, read by the same composite action (`.github/actions/pinned-rust-toolchain`), for the fuzz and miri jobs only. It amends the single-pin policy noted in PM 135. The action today installs one toolchain and fails when it finds another, so the first of G1-2 and G1-3 to land extends it, with a test that only the fuzz and miri jobs use the second pin; the other relies on that. Local builds and every other job, E-1's included, keep the one stable pin. | PM 1901 | G1-1 (the amendment), G1-2, G1-3 |
| Q4 | The mapping of the 27 rows | 15 / 6 / 6, by written criteria | PM 1903 | §5.1–§5.4 |
| Q5 | Does the gate order apply to starts or to "met"? | Starts | PM 1901 | §9 |
| Q6 | Where is the ECS record stored? | A data branch of this repository | PM 1901 | §8.2 |
| Q7 | Do the benches carry a structural control? | Yes, under seven conditions | PM 1903 | §8.2 |
| Q8 | Who checks that an entry's slot is open? | The PM's slot-homing checker, in both directions | PM 1901 | §4.3 |
| Q9 | Is D2 met for the first slice that edits `ci.yml`, with PR-2 of the Python pin not landed? | **Yes** (user, 2026-12-20, PM 2000). PR-0, PR-1 and PR-2a meet D2 for G0; PR-2 stays in the ledger and is implemented after the three gates are built into CI. The `tools` job already runs on the pinned Python; until PR-2, a tool launched directly with another Python stays unguarded. **For G3** (PM 2038): G3 has no job since PM 2024, so "built into CI" means for G1 and G2 that their jobs are in `ci.yml`, and for G3 that the form check runs in the `tools` job (G3-3 landed); it does not wait for the walk-through to end. | PM 2000 | §1; GC-1's `ci.yml` edit no longer waits for the pin |
| Q10 | Are the OS sandbox's conformance tests part of G1 "met"? | No | PM 1901 | §5.1 I7 |
| Q11 | When does a site count as "gone through"? The approved text of PM 2024 says only that all 100 have been gone through and every problem found is a test or a ledger entry. | **Decided: strict.** A site counts only when every item of the checklist could be looked at, so none is `blocked` or `undetermined`. A site that breaks on the way does not count until its cause is fixed and it is opened again; a ledger entry does not release it. The accepted cost: "met" waits on fixes in other lanes. Not chosen: counting a site once it was opened and its problems are recorded, since 100 sites that fail to load would then meet the gate. | PM 2765 (user, 2026-12-23) | §7.2, §7.3, §7.6; G3-4's declaration of "met" |
| Q12 | Where are live sites opened? elidex has no OS sandbox (I7), no parser fuzzing and open memory-safety rows (I1), so opening a page runs untrusted content on the machine; the shell also keeps `localStorage` in the account's data directory (`WebStorageManager::with_default_profile`). | **In a virtual machine** (user, PM 2043), for the first handful and for the full round; never on a person's own account. The guest runs Linux (PM 2079). It holds no account, credentials or shared folder while a site is open, and goes back to a clean copy afterwards. **First step**: a page of our own, with the network off, shows that the shell's window draws there. The user allowed this step in a container (PM 2105), and only this step. **Decided** (user): live sites are opened in that virtual machine, which is used for nothing else (`docs/plans/2026-12-g3-2-checklist-and-records.md` §1). Before any site, a check from the guest shows what it can reach on the host and the local network. If the window does not draw, the question goes back to the user. If an agent does the looking, its own session is a credential: where it runs and what it holds must be stated. | PM 2043, PM 2105 (user, 2026-12-20); PM 2079 | §7; G3-2, G3-4 |
| Q13 | Is `robots.txt` a ground to exclude a site, when one page of it is opened for a look and nothing is stored? | Not when a person opens the page. When an agent goes through the list unattended, it is honoured, reusing `robots.rs`, since that is automated access. | PM 2038 | §7.1; G3-1 |

## §11 Verification of this draft

- Verified in the worktree at `5337f0124`: the `ci.yml` jobs, their `if:` forms and the `ci-result` comment; the two keys
  of `.github/ci-paths.yml`; the five bench targets and their function names; `mise.toml` `[tasks.bench]`, `[tasks.crawl]`;
  the two site CSVs (452 and 450 lines with header); `elidex-wpt`'s sources; the absence of fuzz, miri and rayon by grep
  with a control; the landing commits in §1; the forms-flag check in `form_input.rs`, and that no
  test in `crates/shell` covers it; PM 118, 135, 208, 1376, 1901 and 1903 in the PM's records; the ruleset by `gh api`.
- Verified at `f234e343a`: the 27 slot IDs against the ledger (19 defined there, 7 pointers, 1 closed) and `61a8f960` as an
  ancestor; `GATES` / `UNGATED` and the aggregate's checks in the two workflow-shape files; `pinned-rust-toolchain`'s single
  install; `check_framing_allowed`, its one caller and the absence of a test that calls it; the three `fe…-sandbox` cells; the
  pipeline's `ReadyState::Complete` and where the display list is held; what `event_dispatch` times and when `dom_collection`
  walks; the design document's figure of about 40% and its §8.1 on file I/O.
- Verified for draft 4 and read again at `444c9f960`, by reading only (nothing built or run, no site opened): how the shell
  opens a URL (`examples/hello.rs`, `run_url`, `App::new_threaded_url`) and that `mise.toml` has no task for it; the stderr
  lines for a failed load, a reported exception and a content-thread panic; `dispatch_lifecycle_events`; the fields of
  `PipelineResult`; no screenshot code in `crates/shell` (grep `-i screenshot`: 0 hits; control `offscreen`: hits);
  `with_default_profile` and its callers; the crawler's use of `robots.rs`. The CSVs' columns, 20 strata and no shared URL.
- Verified at `444c9f960` for draft 5, by reading only: the dropped result in `run_initial_scripts`, the flag in
  `event_target_dispatch.rs`, and that only the crawler attaches an output to `tracing`; the other stderr lines §7.2 names;
  where `DomApiHandler` is defined and implemented, and the four handler traits of `elidex-plugin`; `EngineMode` and the
  shell's use of it; the nine flags of `SandboxingFlagSet`; no reader of a fetch directive, of `integrity`, or of a script's
  `crossorigin` and `referrerpolicy` in the load path; the two `TODO(M4-8.5)` sites; the two call sites of I7. The entries of
  §3 and the sections §5.2 cites, with `webref`. PM 209, 1914, 2079, 2105 and 2184 in the PM's records.
- Verified at `978424cb5` for draft 6, by reading only: every path this memo names exists; the statements of §5.1, §5.2 and
  §7.2 about the code, and the three fixes marked in §5.3; the jobs of `ci.yml`; the ruleset by `gh api`; the five bench targets;
  the CSVs and `elidex-wpt`'s one suite; no fuzz, miri or rayon, by grep with a control; CSP Level 3 §6.4.1 with `webref`.
- Not verified: durations of any job; whether upstream's harness scripts run with the compat layer off, which core IDs need
  (G2-2's entry condition); the survey CSV's ordering; upstream WPT's licence; that the shell loads any given live site, and
  what `build_pipeline_from_url` can do without a window; whether the shell's `complete` coincides with completely loaded;
  any property of a container or of a virtual machine, and whether the shell's window works in one (Q12); what the robots
  protocol says of a single visit (Q13); the production state of I8–I11 and of site isolation; which other security checks
  exist without a slot; whether a hosted runner can measure cache-line use; the `elidex-sandbox` tests' content; each V row's
  defect text beyond the tsv's summary (the fix plans re-verify).
