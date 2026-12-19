# Umbrella — M4-12 exit gates (G0): security, WPT, fixed site list, and the ECS measurement record

## §0 Status

- **Lane / owner**: CI/tools (PM 118). **Nature**: umbrella plan. It fixes what "green" and "met" mean for each gate, cuts the
  work into PR-sized slices with owners and dependencies, and leaves mechanics (file formats, runner internals, timeouts,
  job steps) to each slice's own plan. Every slice that adds a gate job or a runner passes `/elidex-plan-review` before
  implementation (CLAUDE.md, *Edge-dense work*); doc-only and data-only slices follow the normal pre-push gate.
- **Status**: draft 4 (2026-12-20), base `origin/main` `5337f0124`; facts added in this draft were read at `940576cd7`. The
  architect's structural review passed at `7292f7a16` (PM 1903). The Codex plan-review at `48726670a` and its delta check at
  `948ba0187` were REVISE; draft 3 answered both. Draft 4 rewrites G3 after the user's decision of 2026-12-20 (PM 2024): no
  copy of a site is kept, so the capture, replay and baseline design of draft 3 is withdrawn. Open (§10): Q11 and Q12,
  with the user. Q13 and the reading in Q9 were settled by the PM (PM 2038).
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
| D-i | `#11-os-sandbox-enforcer-correctness` is homed in this umbrella's security gate; no switch to a real `PlatformSandbox` until its S1–S6 close | PM 208 |

Readings the rules already settle (written once here, cited elsewhere by label):

- **R-bench**: PM 1376 is later and user-approved, so the sentence in `27-testing-strategy.md` §27.3.1 that a regression
  above a fixed percentage blocks the merge gives way. The measurement is a record (§8). Slice **GC-2** corrects the
  document (§9).
- **R-evidence**: the ratios against existing engines in the §27.3 table are evidence, not acceptance conditions (CLAUDE.md,
  supreme goal, basis order (3)). No gate in this program has an expected value derived from another engine's behaviour.
  GC-2 rewrites the table accordingly. The per-category pass-rate targets of §27.2.2 are not evaluated by G2 (D-c: "not 100%");
  G2 reports pass counts and gates only on new failures.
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

- **N — never vacuous** (§4.1): a gate job that ran zero checks, missed a test it requires, or lacks a pinned input fails.
- **A — aggregate** (R-name): the only required context is `CI result`, which counts `skipped` as passed.
- **P — pinned inputs** (§4.2): a gate's verdict is a function of the commit and inputs pinned in the commit.
- **K — one known-failure route** (§4.3): a known failure is a ledger slot; gate files only point at it.
- **X — exit (c) is independent** (D-g): no gate file narrows what (c) counts.
- **B — basis order** (CLAUDE.md): expected values come from the spec, then from ECS principles; another engine is evidence only.
- **M — measurement is not a gate** (D-e): the ECS record never fails a PR on a measured value.

| Pair | Intersection, one line |
|---|---|
| N × A | A gate job may be skipped only by the same path-filter `if:` as `check`; every other reason for not running must surface as `failure`, because `CI result` cannot tell a filtered skip from a silent one. Inside a job the same holds per test: the result comparison (§4.1) turns a test that did not run into a `failure`. The workflow-shape tests pin each gate job's `if:`, its `needs:` membership and its comparison step. |
| N × P | A missing or hash-mismatched pinned input is a failure of the gate job, never a reduced run; a declared test ID absent from the pinned snapshot is a failure, not a skip. |
| N × K | A known-failure entry covers one assertion (a test, a WPT subtest) or one problem of the site walk-through (§7.4); the job still fails when the entries cover every test it requires. A test without a result has no assertion to exempt. G1 admits no entry (§4.3). |
| A × M | The recording job lives in its own workflow (§8.2), outside `ci.yml`, so no measured value can reach `CI result`; it fails only for "no record produced" (§8.3). |
| P × B | Pinned WPT files are inputs, and their assertions carry the expected side. A G3 test is written by us from the cause, with the spec section or the elidex principle as its expected side (§7.3); it holds no site content, so it needs no pinned input. No expected value is another engine's output. |
| P × M | The record stores the commit, the runner image and the toolchain version beside each value, so a step in the series can be attributed to an input change. |
| K × X | An entry in a gate's known-failure file or "not offered" list changes what the gate asserts, not what (c) counts; each entry carries the slot ID so (c)'s judgment sees it, and the PM's checker compares the two sides in both directions (§4.3). Removing a test ID or a site is not an exemption either: the behaviour stays a slot, and the change declaration (§4.1) names it. |
| K × P | The gate's tables are tracked files and the change check reads their old version from the commit, so weakening one is a declared line in the PR that does it. |
| B × K | A site that elidex fails on stays in the list with its problem recorded; an exclusion states a fact about the site (§7.1), never that elidex fails on it. |
| X × B | "Not offered" is a statement about elidex's surface today (basis (2)), neither a decision never to offer the feature nor a claim that the spec permits the absence; the spec-side defect stays in the ledger. |
| M × B | The record compares elidex with itself over time and with a structural control (§8.2), not with another engine. |

## §3 Spec coverage map

This umbrella implements no spec algorithm. It cites spec concepts only to anchor what a gate observes; each slice's plan owns the
step-level map. Looked up with `.claude/tools/webref` (`dfn`, `body`) on 2026-12-19; the last three rows again on 2026-12-20.

| Spec section | Concept | Used by | Step-level map owned by |
|---|---|---|---|
| Fetch §4.10 CORS check (`#concept-cors-check`) | credentialed response check | §5.1 I4 | the net/SW lane's fix plan |
| HTML §7.1.1 Origins (`#same-origin`, `#concept-origin-opaque`) | origin comparison, opaque origin | §5.1 I3 | each owning lane's fix plan |
| HTML §7.1.5 Sandboxing (`#sandboxing-flag-set`) | sandboxing flag set | §5.1 I4, §5.2 | G1-1 |
| HTML §4.10.22.3 Form submission algorithm (`#form-submission-algorithm`) | step 4, the sandboxed forms check | §5.1 I4 | the form program's `fe4a`, `fe4b` and `fe5` |
| HTML §7.5.8 Finishing the loading process (`#completely-loaded`) | completely loaded | H-1's output (§9); §7.2's load heading | H-1 (how it is reported) |
| HTML §3.1.5 Reporting document loading status (`#current-document-readiness`) | readiness | §7.2: what the shell sets today, which is not completely loaded | H-1 |
| HTML §8.1.4.6 Runtime script errors (`#report-an-exception`) | report an exception | H-1's output (§9); §7.2's errors heading | H-1 (how it is reported) |

**Breadth**: 2 specs, 7 entries — below the split thresholds; the split in §9 comes from *Edge-dense work*, not from breadth.

## §4 Rules common to the three gates

### §4.1 Green and met

- **Gate job**: a job that a gate-table row names. It is a job the program adds, or an existing one when the check runs
  there (`check` for an ordinary test of a crate, which most checks that land with a fix are).
- **Job green** (machine-evaluated per run): every test ID that the `live` rows assign to the job completed, and passed or
  failed under a known-failure entry where the gate admits one (§4.3); at least one of those IDs is not exempted; every pinned
  input was present and matched its recorded hash; no known-failure entry is stale (its test now passes, or its slot ID is
  malformed). G2's rows assign their IDs by naming the file that lists them, the declarations; G3's rows name ordinary tests (§7.4).
- **Result comparison**: every gate job, `check` included, writes a machine-readable result per test, and its final step
  compares that file with the IDs the `live` rows assign to the job. A missing file, an ID that is absent or did not complete,
  or a job whose every ID is exempted is `failure`. The existing workflow-shape tests (`scripts/python_suites_readers.py`,
  `scripts/test_python_suites_ci.py`) are extended to pin that step, its lack of a condition of its own, and the steps that
  run the tests, so it cannot be skipped or masked; no second workflow reader is written. GC-1 builds the comparison and
  connects `check` (its plan says how the three OS legs count); each later gate job connects itself.
- **Not run is not green**: inside a gate job, "input missing", "zero tests collected", "runner could not start" and
  "timeout" are `failure`. The only skip is the path filter (N × A). A gate never moves to a schedule-only workflow to save
  time: a job that does not run on the PR cannot turn the PR red. If a slice measures a gate job as too slow for a PR, its
  plan shards the job; it does not narrow the events.
- **Events**: the events of `ci.yml` (`pull_request` to `main`, `push` to `main`), gated by the `rust` key of
  `.github/ci-paths.yml` plus the gate's own tracked inputs, which the slice adds to that file under its grammar and
  complement table (`scripts/test_ci_paths_complement.py`). No second filter definition.
- **Gate table** (NEW, one tracked file for all three gates, owned by GC-1): one row per declared property — the fields of
  §4.3 and the check that asserts it (job and test ID). A check in the `tools` job fails when a `live` row names a check that
  does not exist. A row is `pending` from the PR that declares the property until the PR that lands its check; one moves to
  "not offered" only by the user's call (§5.1). No slice lands a gate job whose table has no `live` row.
- **Change check** (owned by GC-1, in the `tools` job, which no path filter gates): compares the gate's tracked tables — the
  gate table, the known-failure file, the WPT declarations, the site list and the site records (§7.2) — with their version at the PR's
  merge base, or at the first parent on a push to `main`. An old version that cannot be read is red; a table that does not
  exist there is an addition. A slice that adds one of these tables adds it to this check.
  - A change that **weakens** a gate is red unless the same PR declares it: a row, declared ID or site removed; a row
    moved to `not-offered` from any state; `live` back to `pending`; a check reassigned; a known-failure entry added; a site
    record removed, or a `problem` line taken out of one (§7.2). Strengthening additions need no declaration. An emptied table shows as removed rows.
  - A **declaration** is one line the PR adds to a tracked file: the ID, the change, the reason, and the slot or decision. The
    check makes a weakening loud; it does not approve it.
- **Gate met** (machine-evaluable, declared by a person): on one named `main` commit, (1) no row of that gate is `pending`;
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
  `problem` always points at a test or at a line of this file (§7.4).
- The route to an exemption is the ledger slot (D-g). The file is an index of slots that a gate currently observes failing;
  it grants nothing. CI checks form, uniqueness and staleness.
- **What the PM's slot-homing checker reads** (PM 1901; the ledger lives outside the repository, so CI is not assumed to read
  it). Each line carries four fields — gate, ID, facet, state — and the slot ID (`#11-…`) as a fifth where there is one.
  States: `pending`, `live`, `known-failure`, `not-offered`. The lines live in three places: V in the gate table, N in the
  definition document (§5.3), everything else in the known-failure file. The checker also reads the change declarations
  (§4.1), so a removed WPT ID or site still points at a slot.
  - Files to ledger: a slot on a `pending`, `known-failure` or `not-offered` line must be open. A `live` line may carry a
    closed slot: the regression check stays, and the ID is history, not an exemption.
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
| I1 | Untrusted input cannot break memory or heap integrity: no undefined behaviour in `unsafe` code, no parser crash on arbitrary bytes, no VM value used after the collector freed it | (a) short HTML-parser fuzz over both tiers of `elidex-html-parser` (G1-2); (b) miri over the tests that exercise `unsafe` (G1-3, D-h); (c) rooting regression tests landed with the VM fixes | no fuzz target and no miri invocation in `.github`, `mise.toml` or `scripts` (grep for `miri` and `fuzz`: 0 hits; control `nextest`: hits in `ci.yml` and `mise.toml`) |
| I2 | The renderer side reaches network, files, clipboard, storage and permissions only through the broker, and the broker validates what the renderer sends | a structural check on the dependencies and on the calls (G1-4): a dependency rule such as `deny.toml` `[bans]` does not see `std::fs`; broker-input tests landed with the fixes | unknown which renderer-side crates do I/O directly — G1-4 measures before declaring |
| I3 | The origin is the isolation key: comparisons use the origin, never its serialization; an opaque origin gets no storage and no cookies; cross-origin geometry is not exposed | behaviour tests per row, landed with each fix | 4 rows violate (§5.3) |
| I4 | A security check that elidex implements applies on every path the spec applies it to, and rejects exactly what the spec rejects | behaviour tests per row, landed with each fix. Sandboxed forms flag: one row that needs all three cells of the form program, `fe4a-sandbox-forms`, `fe4b-sandbox-no-intent` and `fe5-sandbox` (`docs/plans/2026-12-form-entry-list-umbrella.md` on `main`, #1046), `pending` until `fe5` lands. Checks that exist today without a slot: G1-1 lists them, each with a row, connected to an existing test where one covers the production path and `pending` otherwise | 2 rows violate (§5.3). The forms flag holds for navigation: the one path that navigates checks it (`handle_form_submit`, `crates/shell/elidex-shell/src/content/form_input.rs`), and no test pins that path. Of the checks without a slot, at least one: CSP `frame-ancestors` and `X-Frame-Options` for iframes (`check_framing_allowed`, `crates/shell/elidex-shell/src/content/iframe/load.rs`); its parsers have unit tests (`crates/core/elidex-plugin/src/origin.rs`), and no test calls the function itself |
| I5 | A `Vm` has one World for life, and per-document state ends at one place, the document's release | the `Vm` half: the test of C1 of the unbind program (`#11-unbind-clears-held-object-state`, PM 1858), by which a `Vm` refuses to bind a second World, in release builds too; the per-document half: behaviour tests landed with the fix | 2 rows (§5.3), one per half; C1 does not close the shell's |
| I6 | A global exposes exactly the interfaces WebIDL exposes to it (`[Exposed]`, `[SecureContext]`) | a table-driven test over the installed globals, landed with the fixes | 2 rows (§5.3) |
| I7 | The shell selects no OS sandbox other than `PlatformSandbox::Unsandboxed` while `#11-os-sandbox-enforcer-correctness` is open (D-i) | a pin on the call sites (`crates/shell/elidex-shell/src/content/mod.rs:596`, `:652`) plus the non-x86_64 Linux build of `elidex-sandbox` (G1-5). The per-OS policy-conformance tests PM 208 homes here land with the enforcer's fix (X22), where they can be green; they are not part of "met" (PM 1901) | holds by inspection; not pinned |
| I8–I11 | The engine enforces by default: I8 HTTPS-only; I9 third-party cookie blocking; I10 the permission gate; I11 quota and eviction (CLAUDE.md *Security by structure*) | a behaviour test per item, named once G1-1 has measured whether the item has a production path | not measured; each `pending`. Moving one to "not offered" is the user's call, item by item, through the PM (PM 1903) |

The existing `deny` job, the weekly `audit.yml` and `codeql.yml` stay as they are. Supply-chain advisories are covered by
`deny` on PRs; the two weekly workflows are not gate jobs (they do not run on the PR) and G1's table does not cite them.

### §5.2 Features stated as not offered

"Not offered" describes the surface today: not implemented yet. Where `08-security-model.md` describes such a feature as designed
(§8.1 the process sandbox, §8.2 CSP), the definition document says "not implemented" and the design document stays as it is.

| Feature | Slot(s) | Observable absence |
|---|---|---|
| Content Security Policy directives other than `frame-ancestors`, which is enforced for iframes (I4): `script-src`, inline handlers, `base-uri` | `#11-csp-inline-handler-enforcement`; the `base-uri` facet of `#11-document-base-url` | silent: scripts run unchecked |
| Trusted Types | `#11-trusted-types` | detectable (the API is absent) |
| COEP and Integrity-Policy members of the policy container | `#11-policy-container-members` | silent: headers ignored |
| Sandboxing flags beyond those the iframe flag set holds today (worker CSP sandbox, popup propagation) | `#11-sandbox-flag-set-sources` | silent |
| Referrer policy sources other than the iframe attribute | `#11-referrer-policy` | silent |
| OS process sandbox | `#11-os-sandbox-enforcer-correctness` | I7 pins the absence |
| External security audit | — (D-b: separate) | — |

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
(`#11-rsa-keygen-search-budget`); the other 26 are not, and 7 of them are ledger pointers to the file that defines the slot.

| Slot | Map | Note |
|---|---|---|
| `#11-vm-operand-rooting-by-construction` | V · I1 | VM P4 |
| `#11-vm-do-new-instance-rooting` | V · I1 | VM P4 |
| `#11-bound-dispatch-soundness-by-contract` | V · I1 | dormant (sound by a `# Safety` sentence); miri is its check (G1-3) |
| `#11-renderer-clipboard-broker` | V · I2 | class Q in the tsv; structural |
| `#11-ws-broker-protocol-validation` | V · I2 | defect is in `crates/net/elidex-net`; the ledger says VM P4 — the PM confirms the owner before G1-1 lands |
| `#11-postmessage-target-origin-opaque-compare` | V · I3 | |
| `#11-storage-opaque-origin-securityerror` | V · I3 | |
| `#11-cookie-opaque-origin-securityerror` | V · I3 | |
| `#11-intersection-observer-cross-origin-rootbounds` | V · I3 | dormant until cross-origin iframe layout is live |
| `#11-acac-exact-true-spec-alignment` | V · I4 | Fetch §4.10 |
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
| `#11-os-sandbox-enforcer-correctness` | N | plus I7; defect count differs between sources (7 in PM 208 and the ledger text, 8 in the tsv) — G1-5 re-counts |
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

§4.1 states green and met; this section adds only what is G1's own. G1's part of the gate table has one row per V row, V facet and
item of I8–I11, one per security check that exists without a slot (I4), and one per other check without a slot (I1 (a), (b);
I2; I7). Beside §4.1, "met" needs the definition document to list every N row and N facet. A V row turns `live` when its
defect is fixed, or, if it is dormant, when its check runs; `#11-wrapper-cache-cross-dom-discriminator` does so when C1 lands.
A V row whose fix landed before the gate table exists is connected by G1-1 to the test that fix landed with. Until then the
fuzz, miri and structural jobs gate what they assert, and the table says what is still pending.

## §6 G2 — WPT gate

- **Ingestion** (G2-1): a snapshot of upstream WPT files at one recorded upstream commit, pinned per §4.2. Only files a
  declaration needs (tests, their support files, the harness scripts) are in the snapshot; G2-1 starts from a provisional list
  of IDs, so it does not wait for G2-3. The snapshot is in-tree (PM 1901), so local `mise run ci` and CI read the same bytes
  with no extra network. Today there is no upstream WPT in the tree, no submodule, and
  `crates/tools/elidex-wpt` is a JSON harness of elidex's own format with one suite of 10 cases
  (`suites/cascade.rs`; `grep -c 'case('` gives 11 lines, one of which is the helper's `fn case(` definition).
- **Runner** (G2-2): executes upstream harness tests in elidex — page load, script execution, one result per subtest, and the
  harness status apart from them — through the shared headless load entry (H-1), whose evidence that scripts ran it uses, so
  a file whose scripts never executed is not read as a file with no failing subtest. The runner replaces the JSON harness in `crates/tools/elidex-wpt`; the cascade cases move to ordinary tests of the crate they exercise or are replaced by upstream IDs in the same slice, so two
  conformance harnesses do not coexist (*One issue, one way*).
- **Declaration** (G2-3): each plugin crate declares the test IDs it is responsible for, in its own manifest, in the shape
  the workspace already uses for per-crate declarations read by a tool crate
  (`[package.metadata.elidex.feature-profiles]`, read by `crates/tools/elidex-feature-profiles`). The runner discovers
  declarations; no central list. A crate that registers a handler through an `elidex-plugin` trait and declares no ID states
  in the same table which other coverage guards its surface (CLAUDE.md *Supported-surface testing*); adding a plugin without
  either is red. A declaration may name a file; results and known-failure entries are per subtest. Beside a declared file
  stands the tracked list of the subtests it last reported, written by the runner.
- **Green**: §4.1, where a declared file's IDs are its recorded subtests and its harness status. A recorded subtest that no
  longer reports is an absent ID, so it is red even when the harness ends normally; a reported one that is not recorded is red
  until the PR records it; taking one off the record is a weakening (§4.1). An exemption covers one subtest; a
  harness error, an early end or a timeout cannot be exempted. A declared ID missing from the snapshot is red (N × P).
- **One exemption route** (D-g): the declaration states what is guarded against regression; it classifies nothing. An
  undeclared test is unguarded, not "unsupported"; a known failure inside the declared set is a slot; a removal from a
  declaration is a weakening (§4.1) and names the same slot the failure would have. The (c) judgment reads the ledger only.
- **Reported, not gated**: pass counts per category (R-evidence).
- **Met**: §4.1, with at least the declarations of every plugin crate present. No pass-rate threshold (D-c).

## §7 G3 — the 100 sites, gone through

G3 has two parts (PM 2024). The **walk-through** is done by a person or an agent, outside CI: each listed site is opened in
elidex over the live network and looked at for problems. What **CI** runs is ordinary tests in the crate that owns each
cause, under `check`, named by gate-table rows like any other row (§4.1), and a check of the records' form in the `tools`
job (§7.5). G3 has no job of its own, and nothing of a site is stored. No live site is opened with elidex on the user's
own account until Q12 (§10) is answered: its step 1 for
G3-2, its step 2 for G3-4.

### §7.1 The list

The survey lists 451 + 449 sites (`crates/tools/elidex-crawler/data/sites-ja.csv`, `sites-en.csv`; `29-survey-analysis.md`
§29.1). The user's gate is 100 sites (D-d). **G3-1** fixes the selection rule and the tracked list it yields, with no site
opened:

1. candidate order: within a stratum, CSV order;
2. strata: language × category, in proportion to the survey's own distribution, with the rounding and what happens when a
   stratum runs short;
3. exclusion: a fact about the site that prevents a look — it is gone, it needs an account — recorded in the list with its
   reason and date; the next candidate of the same stratum takes its place. That elidex fails on a site is never an
   exclusion (B × K). `robots.txt` is a ground only for an unattended walk by an agent (Q13).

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
code a look yields the window (paint, and input by hand) and three kinds of stderr line: the document failed to load
(`content_thread_main_url`); an exception reached `VmInner::report_exception` (not every reporter does:
`#11-html-report-an-exception`); the content thread panicked. Not available without new code: whether the document became
completely loaded (HTML §7.5.8; `dispatch_lifecycle_events` sets the readiness `complete` of HTML §3.1.5 itself and
reports nothing outward), the counts of elements, layout boxes and display-list items (fields of `PipelineResult`, read
only from code), and a screenshot. **Required** in a record are only what the shell prints today (the three kinds of line,
or that there was none) and the commit. Anything more is written where it exists and is never required, so the
walk-through waits for no new output and not for H-1, and no second way to report load state or exceptions is built beside
H-1's.

**Gone through.** The plan's reading, proposed and not yet confirmed (Q11): a site counts only when none of its items is
`blocked` or `undetermined`, so a site whose page does not load is opened again after the fix.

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
  that adds the row.
- **No second route** (§4.3, K × X): a record grants nothing. A `problem` outcome whose ID is neither a `live` row nor a
  known-failure line is red in the form check (§7.5); a line that no record points at, and an ID on both sides, are red
  too. The slot stays counted under exit condition (c), which G3 does not touch (D-g).

### §7.5 Against meeting the gate by not looking

- **(a) What the engine printed**, and the commit (§7.2). Both can be copied without looking, so this is a weak guard; (b)
  and (c) carry the weight.
- **(b) A control**: before a looker's `ok` counts, the method finds defects known beforehand on pages that show them,
  without being told where. G3-2 picks them, and says what "a looker" is when an agent looks (the session, the model or
  the version of the procedure); one candidate is the table-cell text that `main` painted on one line on 2026-12-20.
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

## §8 The ECS measurement record

### §8.1 What the design claims, and what touches it today

| Claimed quantity | Where claimed | Existing bench that touches it | Gap |
|---|---|---|---|
| Cache efficiency of DOM storage | `01-executive-summary.md` (data-oriented design; DOM storage row), `28-adr.md` ADR 3 | `style_resolve` (`resolve_100_flat`, `resolve_1000_flat`, `resolve_deep_100`), `layout_bench` (`block_100`, `flex_20`), `dom_collection` (walks the tree only when the subtree version changed) | none isolates storage traversal from the algorithm; no scaling series; none measures cache-line use |
| Natural parallelism of style and layout | same; `02-architecture-overview.md` (parallel style, parallel layout) | none | no crate depends on rayon and no `par_iter` exists in `crates/` (grep 2026-12-19, control `criterion` hits) — the quantity cannot be measured until parallel passes exist; the record lists it as absent, not as zero |
| Memory lower than a tree of objects | `01-executive-summary.md` (DOM storage row, about 40% less), `27-testing-strategy.md` §27.3 | none | no bench measures memory |

`css_parse` does not touch the ECS and is not part of this record. `event_dispatch` builds the JS event object on an existing
wrapper and does not walk the DOM: it is recorded as a reference value for the VM and supports no claim in the table.
`mise run bench` runs three of the five bench targets (`mise.toml`, `[tasks.bench]`); the two `elidex-js` benches are outside it.

### §8.2 What is recorded

- Per commit on `main`: for each bench in the set, the quantity, plus commit, runner image, toolchain version (P × M).
- Preferred quantities are deterministic ones — bytes held per node by component storage, allocation counts, operation
  counts — which do not vary with the runner. Wall-clock time is recorded as a ratio between two measurements taken in the
  same job on the same runner (the commit and its parent, or the workload and its control), never as an absolute.
- The comparative claims ("less than a tree of objects") are measured against a structural control: the same workload over a
  pointer-linked tree. It counts as evidence under seven conditions (PM 1903):
  1. Only the storage differs. The bench asserts that both sides do the same operations (nodes visited, fields read).
  2. The record says what the control is: the smallest tree of objects (one heap allocation per node, pointers to children, only
     the fields the workload reads), written for elidex, not an existing engine, not optimised, and the limits that follow.
  3. Deterministic quantities come first: bytes per node, allocations, indirections per visit. Time only as the ratio above.
  4. E-1's plan writes a prediction for each claim before anyone sees a number. A prediction that fails goes to the PM and the
     user as "the claim is not supported"; it turns no PR red (M).
  5. The record says what the control does not show: it tests storage layout only, not parallelism or overall superiority.
  6. Value other than speed shows in structural counts over time (entity-keyed side stores, rendering's writers into the DOM
     tree, derived caches synced by hand). E-1's plan decides whether to record them, counted as in the architect's audit.
  7. The control lives only in the bench crate: production does not reference it, and it does not grow into a second DOM.
- For each claim the record states the observed quantity, what it can support and what it cannot:
  - **Memory**: both sides count the same things, and the reduction is shown beside the design document's figure of about 40%
    (`01-executive-summary.md` §1.4). "Lower" alone does not support that figure.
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
| **GC-1** gate table and known-failure file | the two tracked files (§4.1, §4.3); the change check and its declaration file; the result comparison, connected to `check`; the workflow-shape pins for gate jobs (N × A); its plan sends the PM the file formats | this umbrella approved | — | PM's slot-homing checker (§4.3), which does not block it |
| **GC-2** correct `27-testing-strategy.md` | §27.2.3, §27.3 (table and the blocking sentence), §27.4's continuous-run claim, per R-bench and R-evidence | — | before its PR: the user has approved the old → new text, sent through the PM, since the document is ratified | none (doc only) |
| **G1-1** security gate definition document | the document, with the final §5.1–§5.3; the list of security checks that exist without a slot (I4); the measurement of I8–I11's production paths, then the classification of site isolation (§5.2); the amendment of the single-pin policy (Q3); the gate-table rows: `pending`, or `live` where a test on the production path exists | GC-1 | before it lands: the PM has confirmed the owner of `#11-ws-broker-protocol-validation` | fixes the scope of the Codex lane of D-f (§5.3) |
| **G1-2** HTML-parser fuzz job | fuzz targets for both parser tiers, the committed corpus, the job `Security: parser fuzz`, I1(a) `live`; the second pin, if it lands before G1-3 (Q3) | G1-1 | before its job lands: the second pin is there, or it adds it | parser owners (L3) fix what it finds before it lands green |
| **G1-3** miri job | the job, the test selection, I1(b) `live`; the second pin, if it lands before G1-2 (Q3) | G1-1 | before its job lands: the second pin is there, or it adds it | VM P4 (`#11-bound-dispatch-soundness-by-contract`) |
| **G1-4** broker-boundary structural check | the measurement of today's dependencies and calls, file I/O included; the check, in a job that can write a result per test (§4.1), so not `trip-wires`, which declares no interpreter; I2 turns `live` when its rows are closed | G1-1 | `#11-renderer-clipboard-broker` closed, or the check lands scoped to the edges that hold with the row still `pending` | shell/app, net/SW |
| **G1-5** OS sandbox pin | I7's pin, the non-x86_64 Linux build of `elidex-sandbox`, the re-count of the enforcer defects | G1-1 | — | dependency-order X22 |
| *(no slice)* checks that land with a fix: I1's rooting tests, I2's broker-input tests, I3–I6, I8–I11 | each check lands in the owning lane's fix PR, which also flips its table row | G1-1 | per row | I1 rooting: VM P4. I2 broker input: the owner of `#11-ws-broker-protocol-validation` (§5.3), and shell/app for `#11-renderer-clipboard-broker`. I3–I6, I8–I11: VM P4 (C1 for I5), L3 (the form program for the forms flag), net/SW, shell/app, Layout |
| **H-1** headless load entry | one entry that loads a document from bytes, runs scripts to the end of observation (its plan defines that end for a page whose timers repeat), and hands back whether the document had scripts to run with evidence that they ran, whether it became completely loaded, and the exceptions reported (§3); used by G2-2. Read access to the world and to the display list is added only if G2-2's plan needs it: G3 no longer uses this entry | G1-1 | the shell/app lane has started: it has no driver now, and starts once G1-1 fixes the security scope (D-f). Scout: what `build_pipeline_from_url` / `build_pipeline_from_loaded` (`crates/shell/elidex-shell/src/document_activation.rs`) already give without a window | shell/app owns the entry; CI/tools owns its use |
| **G2-1** WPT snapshot | the provisional ID list, the pinned snapshot, its manifest and verifier | — | the upstream licence text is read, with the `deny` and attribution rules it triggers; if it does not allow an in-tree copy, the location goes back to the PM | none |
| **G2-2** WPT runner | the runner in `crates/tools/elidex-wpt` (results per subtest, harness status apart), retirement of the JSON harness | H-1, G2-1 | — | VM (script harness needs), shell/app |
| **G2-3** declarations and the job | the declaration shape, first declarations, the job `WPT (declared set)`, G2 rows `live` | G2-2 | at least one plugin crate has passing IDs to declare | every plugin-owning lane adds its IDs; cells that read geometry or style right after a write wait on `#11-forced-style-layout-flush-on-script-read` (X01), and those over tables or generated content also on `#11-render-constructs-in-dom-tree` |
| **G3-1** the selection rule and the list | candidate order, rounding and short strata, exclusion rules, the tracked list of 100 (§7.1) | — | — | none |
| **G3-2** first sites, checklist and record format | a first handful of listed sites gone through with the shell as it is today; the checklist; the record's fields and format; the control defects and the sizes of §7.5; the problems it finds, as slots | G3-1 | Q12 step 1 answered. It waits for no GC or H slice, so its slots are registered directly; they enter the known-failure file when G3-3 lands. Its sites count later only if their records satisfy the final form | the lane that owns each cause |
| **G3-3** the records and their check | the record directory, the form check in the `tools` job (§7.5 (d)), the list and the records joined to the change check, G3's rows and known-failure lines | GC-1, G3-2 | — | PM's slot-homing checker (§4.3) |
| **G3-4** the walk-through | all 100 sites gone through, with the control and the second look of §7.5; the exclusions it meets | G3-1, G3-2, G3-3 | Q12 step 2 answered; Q11 answered before "met" is declared | the lane that owns each cause; after G3 is met the K2 program may start (D4) |
| *(no slice)* G3 tests that land with a fix | each test lands in the owning lane's fix PR, with its `live` row and the removal of the known-failure line where those files exist; otherwise G3-3 fills them from the records (§7.4) | — | per problem | every lane that owns a cause |
| **E-1** ECS record, first set | the bench set, control, predictions, recording workflow and data branch of §8.2 | — | — | Layout, L3 own the benches' workloads |
| **E-2** ECS record, missing quantities | scaling series; parallel ratio when a parallel pass exists | E-1 | — | whichever lane adds parallel passes |

**Start order** (the user's, D-a): G1's slices start first, then G2's, then G3's. It orders starts, not "met", which may come in
any order (PM 1901): holding G2 and G3 behind fixes in other lanes would make no gate stricter. GC-2 and E-1 have no position
in it; E-1 starts early, since the record's use grows with its length. G3-1 and G3-2 are proposed to start early as well
(PM 2024 asks whether a first handful can be opened early): they depend on no other slice, and a real page shows defects
that no other check here looks for. This is an exception to D-a, with the user (PM 2038).

**Technical edges** (the only ones `dependency-order.md` takes; there is no data edge G1 → G2 → G3):

- GC-1 → G1-1 and every gate's jobs; G1-1 → {G1-2, G1-3, G1-4, G1-5}
- GC-1's change check → {G2-3, G3-3}: the slice that first adds a gate's table to CI (the WPT declarations; the site list
  and records) adds it to that check; until G3-3 does, a change to G3-1's list is reviewed by hand
- G1-1 → the shell/app lane starts → H-1 → G2-2. G2's runner waits on this chain, not on the start order; no G3 slice does
- exceptions observable by the embedder (`#11-embedder-diagnostic-channel`, the output channel only, VM P4) → H-1's exception
  output (the receiving side, shell/app) → G2-2's harness status
- {the row from G1-1, the fix with its test} → a V row is `live`; for a dormant row, {the row from G1-1, its check running}
- G2-1 → G2-2 → G2-3; E-1 → E-2
- G3-1 → G3-2 → G3-3 → G3-4; GC-1 → G3-3. G3 has no edge to `#11-net-http-transport-seam` or `#11-vm-clock-injection` any
  more: those slots keep their own reasons and are no longer a condition of G0

Not in this program: fixing the V rows (owning lanes), the external audit (D-b), fuzz targets beyond the HTML parser
(`27-testing-strategy.md` §27.4 lists more; they are not in PM 118's outline — a slot is registered by G1-2's plan if the
PM wants them tracked), visual regression (§27.5).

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
| Q11 | When does a site count as "gone through"? The approved text says only that all 100 have been gone through and every problem found is a test or a ledger entry. | **Open, with the user.** (A) Strict: a site counts only when no checklist item is `blocked` or `undetermined`. (B) Literal: a site counts once it has been opened and every problem found then is a test or a ledger entry, even if a problem kept the rest from being looked at. **Recommendation: (A).** Under (B), 100 sites that fail to load with 100 ledger entries meet the gate, and nothing behind the failure was looked at. Cost of (A): a site that fails blocks the gate until its cause is fixed and the site is opened again, so "met" waits on fixes in other lanes, and a ledger entry does not release it. | — | §7.2, §7.3, §7.6; G3-4's declaration of "met" |
| Q12 | Where are live sites opened? elidex has no OS sandbox (I7), no parser fuzzing and open memory-safety rows (I1), so opening a page runs untrusted content on the machine; the shell also keeps `localStorage` in the account's data directory (`WebStorageManager::with_default_profile`). | **Open, with the user** (it concerns the user's machine), in two steps. Until the first is answered, nobody opens a live site with elidex on the user's account. **Step 1, the first handful (G3-2)**: a separate macOS account, standard (not an administrator), with no Apple account and no credentials, used for nothing else. The separation is only as good as the file permissions: a home folder can be open to the group that local accounts share. Condition: the user first closes the home to other accounts, and before any site is opened a read of the home from the new account is shown to fail. It does not protect against a fault in macOS itself, nor the services that listen on this machine, nor the other devices on the network. **Step 2, before the full round (G3-4)**: the same account again, or a virtual machine, which adds a separate system that can be reset; it needs about 60 GB of disk by a third party's figure, VM software, and a first trial with a page of our own, since the documentation makes the shell's window likely to work there and does not prove it. G3-2's report says what the handful showed that bears on this. The answer changes only where the pages are opened, not the checklist, the record or any other slice. If an agent does the looking, its own session is a credential: where it runs and what it holds must be stated in either step. | — | §7; step 1: G3-2, step 2: G3-4 |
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
- Verified at `940576cd7` for draft 4, by reading only (nothing built or run, no site opened): how the shell opens a URL
  (`examples/hello.rs`, `run_url`, `App::new_threaded_url`) and that `mise.toml` has no task for it; the stderr lines for a
  failed load, a reported exception and a content-thread panic; `dispatch_lifecycle_events`; the fields of `PipelineResult`;
  no screenshot code in `crates/shell` (grep `-i screenshot`: 0 hits; control `offscreen` in the same expression: hits);
  `with_default_profile` and its callers; the CSVs' columns, 20 strata and no shared URL; the crawler's use of `robots.rs`;
  the three HTML entries of §3 with `webref`.
- Not verified: durations of any job; the survey CSV's ordering; upstream WPT's licence; that the shell loads any given
  live site, and what `build_pipeline_from_url` can do without a window; whether the shell's `complete` coincides with
  completely loaded; any property of a macOS account or of a VM, and whether the shell's window works in a guest (Q12); what
  the robots protocol says of a single visit (Q13); the production state of I8–I11 and of site isolation; which other
  security checks exist without a slot; whether a hosted runner can measure cache-line use; the `elidex-sandbox` tests'
  content; each V row's defect text beyond the tsv's summary (the fix plans re-verify).
