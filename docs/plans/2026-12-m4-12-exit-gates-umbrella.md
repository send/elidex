# Umbrella — M4-12 exit gates (G0): security, WPT, fixed site list, and the ECS measurement record

## §0 Status

- **Lane / owner**: CI/tools (PM 118). **Nature**: umbrella plan. It fixes what "green" and "met" mean for each gate, cuts the
  work into PR-sized slices with owners and dependencies, and leaves mechanics (file formats, runner internals, timeouts,
  job steps) to each slice's own plan. Every slice that adds a gate job or a runner passes `/elidex-plan-review` before
  implementation (CLAUDE.md, *Edge-dense work*); doc-only and data-only slices follow the normal pre-push gate.
- **Status**: draft 2 (2026-12-19), base `origin/main` `5337f0124`. The architect's structural review passed at `7292f7a16`
  (PM 1903); `/elidex-plan-review` has not run. Open: Q1 and Q9 (§10), both with the user.
- **When this program is done**: for each of the three gates, a job with a fixed name runs on every PR that changes engine
  code, fails when a declared property regresses or when a pinned input is missing, reaches the required check through
  `CI result`, and a tracked table states with no pending row what the gate covers and what it does not; beside them, a
  record of the quantities the design claims for ECS grows by one entry per commit on `main`.
- **Numbers**: this memo invents none. Durations, time budgets, list sizes other than the user's "100", and thresholds are
  either cited with a source or stated as unknown and owned by a slice.

## §1 Decided (not re-opened in this family)

| # | Decision | Source |
|---|---|---|
| D-a | One umbrella, owner CI/tools, order security → WPT → 100 sites; after the cargo-deny PR and the Python pin, before the K2 program | PM 118 (user, 2026-10-31) |
| D-b | Security: a gate definition document, a short HTML-parser fuzz in CI, unimplemented items (e.g. CSP `script-src`) stated as such, external audit separate | PM 118 outline |
| D-c | WPT: how upstream WPT is ingested, test IDs declared per plugin, a new failure in the declared set turns the PR red, not 100% | PM 118 outline; `docs/design/ja/27-testing-strategy.md` §27.2 |
| D-d | 100 sites: a fixed list, JS runs, a recorded baseline, regressions detected | PM 118 outline |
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
PR-2, the refusal inside each Python entry point, has not, and `#11-python-pin-program-residuals` is open. D2 (the Python pin
is complete, which PM 1376 approved as including PR-2) is a condition on the first slice that edits `ci.yml`; whether PR-2
stays in it is Q9.

## §2 Coupled invariants

The program holds seven invariants at once. Each is stated in the section named; this section lists the pairs that intersect.

- **N — never vacuous** (§4.1): a gate job that ran zero checks, or whose pinned input is absent, fails.
- **A — aggregate** (R-name): the only required context is `CI result`, which counts `skipped` as passed.
- **P — pinned inputs** (§4.2): a gate's verdict is a function of the commit and inputs pinned in the commit.
- **K — one known-failure route** (§4.3): a known failure is a ledger slot; gate files only point at it.
- **X — exit (c) is independent** (D-g): no gate file narrows what (c) counts.
- **B — basis order** (CLAUDE.md): expected values come from the spec, then from ECS principles; another engine is evidence only.
- **M — measurement is not a gate** (D-e): the ECS record never fails a PR on a measured value.

| Pair | Intersection, one line |
|---|---|
| N × A | A gate job may be skipped only by the same path-filter `if:` as `check`; every other reason for not running must surface as `failure`, because `CI result` cannot tell a filtered skip from a silent one. The C-pins of `scripts/test_python_suites_ci.py` grow a pin for each gate job's `if:` and `needs:` membership. |
| N × P | A missing or hash-mismatched pinned input is a failure of the gate job, never a reduced run; a declared test ID absent from the pinned snapshot is a failure, not a skip. |
| N × K | A known-failure entry removes one assertion; the job still fails when the entries cover every check of a gate (zero live assertions). G1 admits no entry (§4.3), so its live assertions cannot be reduced this way. |
| A × M | The recording job lives in its own workflow (§8.2), outside `ci.yml`, so no measured value can reach `CI result`; it fails only for "no record produced" (§8.3). |
| P × B | Pinned site captures and pinned WPT files are inputs; the expected side is the spec (WPT assertions) or elidex's own recorded baseline (sites), never a capture of another engine's output. |
| P × M | The record stores the commit, the runner image and the toolchain version beside each value, so a step in the series can be attributed to an input change. |
| K × X | An entry in a gate's known-failure file or "not offered" list changes what the gate asserts, not what (c) counts; each entry carries the slot ID so (c)'s judgment sees it, and the PM's checker compares the two sides in both directions (§4.3). Removing a test ID from a declaration is not an exemption either: the behaviour stays a slot. |
| K × P | Known-failure entries are tracked files, so changing one is a reviewed diff in the PR that changes the behaviour. |
| B × K | A site that does not load at baseline is recorded as failing with a slot, not dropped from the list to make the baseline cleaner. |
| X × B | "Not offered" is a statement about elidex's surface today (basis (2)), neither a decision never to offer the feature nor a claim that the spec permits the absence; the spec-side defect stays in the ledger. |
| M × B | The record compares elidex with itself over time and with a structural control (§8.2), not with another engine. |

## §3 Spec coverage map

This umbrella implements no spec algorithm. It cites spec concepts only to anchor gate predicates; each slice's plan owns the
step-level map. Looked up with `.claude/tools/webref` (`dfn`, `body`) on 2026-12-19.

| Spec section | Concept | Used by | Step-level map owned by |
|---|---|---|---|
| Fetch §4.10 CORS check (`#concept-cors-check`) | credentialed response check | §5.1 I4 | the net/SW lane's fix plan |
| HTML §7.1.1 Origins (`#same-origin`, `#concept-origin-opaque`) | origin comparison, opaque origin | §5.1 I3 | each owning lane's fix plan |
| HTML §7.1.5 Sandboxing (`#sandboxing-flag-set`) | sandboxing flag set | §5.1 I4, §5.2 | G1-1 |
| HTML §4.10.22.3 Form submission algorithm (`#form-submission-algorithm`) | step 4, the sandboxed forms check | §5.1 I4 | the form program's `fe4a` and `fe5` |
| HTML §7.5.8 Finishing the loading process (`#completely-loaded`) | completely loaded | §7.3 predicate L | G3-3 |
| HTML §3.1.5 Reporting document loading status (`#current-document-readiness`) | readiness | §7.3 predicate L | G3-3 |
| HTML §8.1.4.6 Runtime script errors (`#report-an-exception`) | report an exception | §7.3 predicate E | G3-3 |

**Breadth**: 2 specs, 7 entries — below the split thresholds; the split in §9 comes from *Edge-dense work*, not from breadth.

## §4 Rules common to the three gates

### §4.1 Green and met

- **Gate job**: a job that a gate-table row names. It is a job the program adds, or an existing one when the check runs
  there (`check` for an ordinary test of a crate, which most checks that land with a fix are).
- **Job green** (machine-evaluated per run): the job ran at least one assertion per row of its gate table marked `live`,
  every assertion held or is covered by a known-failure entry where the gate admits one (§4.3), every pinned input was
  present and matched its recorded hash, and no known-failure entry is stale (its test now passes, or its slot ID is malformed).
- **Not run is not green**: inside a gate job, "input missing", "zero tests collected", "runner could not start" and
  "timeout" are `failure`. The only skip is the path filter (N × A). A gate never moves to a schedule-only workflow to save
  time: a job that does not run on the PR cannot turn the PR red. If a slice measures a gate job as too slow for a PR, its
  plan shards the job; it does not narrow the events.
- **Events**: the events of `ci.yml` (`pull_request` to `main`, `push` to `main`), gated by the `rust` key of
  `.github/ci-paths.yml` plus the gate's own tracked inputs, which the slice adds to that file under its grammar and
  complement table (`scripts/test_ci_paths_complement.py`). No second filter definition.
- **Gate table** (NEW, one tracked file for all three gates, owned by GC-1): one row per declared property — gate, property
  ID, slot ID if any, the check that asserts it (job and test ID), status `pending` or `live`. A check in the `tools` job
  fails when a `live` row names a check that does not exist. A row is `pending` from the PR that declares the property until
  the PR that lands its check; no row is deleted to reach "met", and one moves to "not offered" only by the user's call (§5.1).
- **Gate met** (machine-evaluable, declared by a person): no row of that gate is `pending`, and the conclusion of every
  gate job its rows name is `success` (not `skipped`) in a `CI result` run on a named `main` commit. CI/tools reports the
  commit and run ID; **the PM records the gate as met** with that pair; ending the campaign on (a)–(c) stays the user's call
  (PM 118). A later commit that adds a `pending` row un-meets the gate by construction.
- **No slice lands a gate job whose table has no `live` row.**

### §4.2 Pinned inputs

Every gate input that is not the commit's own source is pinned by a tracked manifest (content hash per file, plus the
upstream revision or capture date). Updating an input is a PR that changes the manifest and, in the same PR, whatever
known-failure entries or baseline lines the update moves. A gate job uses no live network beyond what `check` already uses
(checkout, toolchain, cache); any further network service is asked of the PM, not decided as a slice detail.

### §4.3 Known failures: one place, one route

- One tracked file (NEW, owned by GC-1) holds every known failure of every gate: gate, test ID, slot ID (`#11-…`), one line
  of reason. There is no per-gate skip list, no in-test `#[ignore]` for a gate test, no baseline-side "allowed" flag.
- The route to an exemption is the ledger slot (D-g). The file is an index of slots that a gate currently observes failing;
  it grants nothing. CI checks form, uniqueness and staleness.
- The ledger lives outside the repository, so whether a slot is open is checked by the PM pass's slot-homing checker (PM 1901),
  in both directions: an entry without an open slot, and an open V or N slot (§5.3) without an entry. An entry is a line of
  the known-failure file; in G1, which has none, a V slot's entry is its gate-table row and an N slot's is its line in the
  definition document. The PM owns that change; GC-1 and G1-1 send the PM the formats.
- G1 admits no known-failure entry for an invariant check (R-x26: a violation is fixed). An invariant whose check cannot
  pass yet stays a `pending` row; G1 is then not met, visibly.

## §5 G1 — security gate

### §5.1 Invariants elidex declares

Each invariant is a property elidex claims of its production path, from CLAUDE.md *Security by structure* and
`docs/design/ja/08-security-model.md` §8.1–§8.2, `22-storage-cache.md` (origin isolation by structure, ADR 23).

| ID | Invariant | How CI checks it | State today |
|---|---|---|---|
| I1 | Untrusted input cannot break memory or heap integrity: no undefined behaviour in `unsafe` code, no parser crash on arbitrary bytes, no VM value used after the collector freed it | (a) short HTML-parser fuzz over both tiers of `elidex-html-parser` (G1-2); (b) miri over the tests that exercise `unsafe` (G1-3, D-h); (c) rooting regression tests landed with the VM fixes | no fuzz target and no miri invocation in `.github`, `mise.toml` or `scripts` (grep for `miri` and `fuzz`: 0 hits; control `nextest`: hits in `ci.yml` and `mise.toml`) |
| I2 | The renderer side reaches network, clipboard, storage and permissions only through the broker, and the broker validates what the renderer sends | a structural check on the dependency and call graph, as a trip-wire or a `deny.toml` `[bans]` rule (G1-4); broker-input tests landed with the fixes | unknown which renderer-side crates link I/O directly — G1-4 measures before declaring |
| I3 | The origin is the isolation key: comparisons use the origin, never its serialization; an opaque origin gets no storage and no cookies; cross-origin geometry is not exposed | behaviour tests per row, landed with each fix | 4 rows violate (§5.3) |
| I4 | A security check that elidex implements applies on every path the spec applies it to, and rejects exactly what the spec rejects | behaviour tests per row, landed with each fix; for the sandboxed forms flag, the form program's cells `fe4a-sandbox-forms` and `fe4b-sandbox-no-intent` (`docs/plans/2026-12-form-entry-list-umbrella.md` on `main`, #1046) | 2 rows violate (§5.3). The forms flag holds for navigation: the one path that navigates checks it (`handle_form_submit`, `crates/shell/elidex-shell/src/content/form_input.rs`). No test pins that path today; the form program's `fe5-sandbox` is planned |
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
| Content Security Policy enforcement (`script-src`, inline handlers, `base-uri`) | `#11-csp-inline-handler-enforcement`; the `base-uri` facet of `#11-document-base-url` | silent: scripts run unchecked |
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

All 27 IDs were matched against the ledger by ID on 2026-12-19; all are open.

| Slot | Map | Note |
|---|---|---|
| `#11-vm-operand-rooting-by-construction` | V · I1 | VM P4 |
| `#11-vm-do-new-instance-rooting` | V · I1 | VM P4 |
| `#11-bound-dispatch-soundness-by-contract` | V · I1 | dormant (sound by a `# Safety` sentence); miri is its check (G1-3) |
| `#11-renderer-clipboard-broker` | V · I2 | class Q in the tsv; structural |
| `#11-ws-broker-protocol-validation` | V · I2 | defect is in `crates/net/elidex-net`; the tsv's owner column says VM P4 — owner to be confirmed by the PM |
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
| `#11-form-navigation` | O | correctness of submit → navigation; the forms-flag facet is V · I4 |
| `#11-document-base-url` | O | URL resolution; `base-uri` facet is N |
| `#11-domparser-full-document-parse-fidelity` | O | `sec=y` is the classifier's inference, not ledger text |
| `#11-event-handler-target-determination` | O | |
| `#11-html-fragment-serializer-conformance` | O | facets (d)(e), the serialize/parse round trip, become an invariant if elidex declares a sanitizer API |
| `#11-rsa-keygen-search-budget` | O | dormant; termination, not isolation |

Counts: V 15, N 6, O 6. A row counts once, by its Map cell; a facet with another letter is named in the Note and not counted (one V
facet, `#11-form-navigation`; one N facet, `#11-document-base-url`). I8–I11 are not among the 27 rows. The starting scope of
the Codex lane of D-f is the V and N rows in net/SW and shell/app, plus those of I8–I11 that G1-1 finds in these areas.

### §5.4 Green for G1

The gate jobs of G1 are green per §4.1. G1's part of the gate table has one row per V row, V facet and item of I8–I11, plus one
per check that has no slot (I1 (a), (b); I2; I7). G1 is met (§4.1) when all of them are `live` and the definition document
lists every N row and N facet. A V row turns `live` when its defect is fixed, or, if it is dormant, when its check runs;
`#11-wrapper-cache-cross-dom-discriminator` does so when C1 lands. Until then the fuzz, miri and structural jobs gate what
they assert, and the table says what is still pending.

## §6 G2 — WPT gate

- **Ingestion** (G2-1): a snapshot of upstream WPT files at one recorded upstream commit, pinned per §4.2. Only files a
  declaration needs (tests, their support files, the harness scripts) are in the snapshot. It is in-tree (PM 1901), so local
  `mise run ci` and CI read the same bytes with no extra network. Today there is no upstream WPT in the tree, no submodule, and
  `crates/tools/elidex-wpt` is a JSON harness of elidex's own format with one suite of 10 cases
  (`suites/cascade.rs`; `grep -c 'case('` gives 11 lines, one of which is the helper's `fn case(` definition).
- **Runner** (G2-2): executes upstream harness tests in elidex — page load, script execution, result collection per test ID
  — through the shared headless load entry (H-1). The runner replaces the JSON harness in `crates/tools/elidex-wpt`; the
  cascade cases move to ordinary tests of the crate they exercise or are replaced by upstream IDs in the same slice, so two
  conformance harnesses do not coexist (*One issue, one way*).
- **Declaration** (G2-3): each plugin crate declares the test IDs it is responsible for, in its own manifest, in the shape
  the workspace already uses for per-crate declarations read by a tool crate
  (`[package.metadata.elidex.feature-profiles]`, read by `crates/tools/elidex-feature-profiles`). The runner discovers
  declarations; no central list. A crate that registers a handler through an `elidex-plugin` trait and declares no ID states
  in the same table which other coverage guards its surface (CLAUDE.md *Supported-surface testing*); adding a plugin without
  either is red. The granularity of an ID (file or subtest) is G2-3's decision.
- **Green**: every declared ID ran against the pinned snapshot and passed, or is in the known-failure file with a slot. A
  declared ID that fails without an entry, passes with an entry, is missing from the snapshot, or did not run, is red.
- **One exemption route** (D-g): the declaration states what is guarded against regression; it classifies nothing. An
  undeclared test is unguarded, not "unsupported"; a known failure inside the declared set is a slot; a removal from a
  declaration needs the same slot the failure would have. The (c) judgment reads the ledger only, and every entry of the
  known-failure file is visible there by ID.
- **Reported, not gated**: pass counts per category (R-evidence).
- **Met**: §4.1, with at least the declarations of every plugin crate present. No pass-rate threshold (D-c).

## §7 G3 — fixed site list

### §7.1 The list

The survey lists 451 + 449 sites (`crates/tools/elidex-crawler/data/sites-ja.csv`, `sites-en.csv`; `29-survey-analysis.md`
§29.1), each with a category and a language. The user's gate is 100 sites (D-d). G3-1 fixes them as one tracked file
produced by a selection rule that is a pure function of the two CSVs and a tracked exclusion list:

1. eligible = the site's `robots.txt` permitted the capture and the capture completed (recorded per site, with the date);
2. stratified across language × category in proportion to the survey's own distribution;
3. within a stratum, CSV order; every exclusion carries its reason.

The list changes only by a PR that also re-records the baseline for the changed sites. Whether CSV order means anything
(rank or arbitrary) was not checked; the rule does not depend on it.

### §7.2 Reproducibility without the live network

A gate verdict must be a function of the commit and pinned inputs (P). A live fetch makes the verdict depend on the site's
content that day, the route and the server's treatment of the client, so a PR could turn red, or green, for a reason outside
the PR. Therefore G3 runs against **captures**: the responses of one recorded load per site, replayed at the network
boundary, with script-visible time and randomness fixed for the run. Consequences the slices own:

- The replay boundary is where the design places the transport seam (`10-network-architecture.md`, the `HttpTransport`
  trait of CLAUDE.md's *Phase design* list). No such trait exists in `crates/` today (`git grep 'trait HttpTransport'`: 0
  hits; control `trait StorageBackend`: 1 hit). G3-2 depends on that seam and does not add a second interception path.
- Whether the engine has a seam for a virtual clock and seeded randomness is unknown. This seam and the transport seam belong
  to other areas; the PM assigns their owners and slots.
- A request with no captured response fails the site's load deterministically and is recorded as such; it is never sent to
  the network.
- **Open**: storing third-party site content is a legal question, and the repository is public (`gh repo view`:
  `PUBLIC`). `robots.txt` governs fetching, not redistribution. Q1.

### §7.3 "Works", in terms a machine can check

By basis order:

1. **Spec** — predicate **L**: the document becomes completely loaded (HTML §7.5.8) within the run's step budget;
   predicate **E**: the set of exceptions reported (HTML §8.1.4.6) during the load. Predicate **C**: the engine did not
   panic or abort.
2. **ECS principles** — the outcome is read as facts of the ECS world after load, by query, not as pixels: counts of
   element entities, of entities carrying layout results, and of display-list items (predicate **F**, a fingerprint). The
   exact component set is G3-3's decision; the rule is that every fingerprint field is a query result.
3. **Evidence** — how any other engine renders the same capture is not an expected value and is not stored by the gate.

**Baseline**: one tracked record per site with L, C, the E set and F. **Regression** = for a site, L or C held in the
baseline and no longer holds, or E gained a member. A change of F with L, C, E intact is not a failure by itself; because
the run is deterministic, any change of F shows as a baseline diff the PR must contain, which makes behaviour changes
reviewable. A site that fails L or C at baseline is recorded as failing, with a slot, in the known-failure file (B × K).

**Green**: every listed site ran against its capture, no regression, the baseline in the tree equals the run's output.
**Met**: §4.1. No minimum number of loading sites is part of "met": PM 118 defines the gate as baseline plus regression
detection; the count of sites satisfying L is reported with the declaration, and a threshold would be a new user decision.

The crawler today fetches over the live network and analyses statically; it does not execute scripts
(`analyzer/js.rs` is a pattern scan). G3 reuses its site list and `robots.rs`, not its analysers.

## §8 The ECS measurement record

### §8.1 What the design claims, and what touches it today

| Claimed quantity | Where claimed | Existing bench that touches it | Gap |
|---|---|---|---|
| Cache efficiency of DOM storage | `01-executive-summary.md` (data-oriented design; DOM storage row), `28-adr.md` ADR 3 | `style_resolve` (`resolve_100_flat`, `resolve_1000_flat`, `resolve_deep_100`), `layout_bench` (`block_100`, `flex_20`), `dom_collection`, `event_dispatch` — each walks or queries the ECS DOM | none isolates storage traversal from the algorithm; no scaling series |
| Natural parallelism of style and layout | same; `02-architecture-overview.md` (parallel style, parallel layout) | none | no crate depends on rayon and no `par_iter` exists in `crates/` (grep 2026-12-19, control `criterion` hits) — the quantity cannot be measured until parallel passes exist; the record lists it as absent, not as zero |
| Memory per node lower than a tree of objects | `01-executive-summary.md` (DOM storage row), `27-testing-strategy.md` §27.3 | none | no bench measures memory |

`css_parse` does not touch the ECS and is not part of this record. `mise run bench` runs three of the five bench targets
(`mise.toml`, `[tasks.bench]`); the two `elidex-js` benches are outside it.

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
- The series is stored on a data branch of this repository (PM 1901), not in a third-party service or expiring artifacts. One
  job holds the write permission, in its own workflow that runs on `push` to `main` only, never on `pull_request`. E-1's plan
  shows that nothing else can reach that token.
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
| **GC-1** gate table and known-failure file | the two tracked files (§4.1, §4.3), their checker in the `tools` job, the C-pin rule for gate jobs (N × A); its plan sends the PM the file formats | this umbrella approved | before its `ci.yml` edit, not before its plan: Q9 answered | PM's slot-homing checker (§4.3), which does not block it |
| **GC-2** correct `27-testing-strategy.md` | §27.2.3, §27.3 (table and the blocking sentence), §27.4's continuous-run claim, per R-bench and R-evidence | — | before its PR: the user has approved the old → new text, sent through the PM, since the document is ratified | none (doc only) |
| **G1-1** security gate definition document | the document, with the final §5.1–§5.3; the measurement of I8–I11's production paths, then the classification of site isolation (§5.2); the amendment of the single-pin policy (Q3); `pending` rows in the gate table | GC-1 | — | fixes the scope of the Codex lane of D-f (§5.3) |
| **G1-2** HTML-parser fuzz job | fuzz targets for both parser tiers, the committed corpus, the job `Security: parser fuzz`, I1(a) `live` | G1-1 | — | parser owners (L3) fix what it finds before it lands green |
| **G1-3** miri job | the job, the test selection, I1(b) `live` | G1-1 | — | VM P4 (`#11-bound-dispatch-soundness-by-contract`) |
| **G1-4** broker-boundary structural check | the measurement of today's graph, the check; I2 turns `live` when its rows are closed | G1-1 | `#11-renderer-clipboard-broker` closed, or the check lands scoped to the edges that hold with the row still `pending` | shell/app, net/SW |
| **G1-5** OS sandbox pin | I7's pin, the non-x86_64 Linux build of `elidex-sandbox`, the re-count of the enforcer defects | G1-1 | — | dependency-order X22 |
| *(no slice)* I3–I6 and I8–I11 checks | each check lands in the owning lane's fix PR, which also flips its table row | G1-1 | per row | VM P4 (C1 for I5), L3 (the form program for the forms flag), net/SW, shell/app, Layout |
| **H-1** headless load entry | one entry that loads a document from bytes or a capture, runs scripts to quiescence, and hands back the world; used by G2-2 and G3-3 | G1-1 | the shell/app lane has started: it has no driver now, and starts once G1-1 fixes the security scope (D-f). Scout: what `build_pipeline_from_url` / `build_pipeline_from_loaded` (`crates/shell/elidex-shell/src/document_activation.rs`) already give without a window | shell/app owns the entry; CI/tools owns its use |
| **G2-1** WPT snapshot | the pinned snapshot, its manifest and verifier | GC-1 | the upstream licence text is read, with the `deny` and attribution rules it triggers; if it does not allow an in-tree copy, the location goes back to the PM | none |
| **G2-2** WPT runner | the runner in `crates/tools/elidex-wpt`, retirement of the JSON harness | H-1, G2-1 | — | VM (script harness needs), shell/app |
| **G2-3** declarations and the job | the declaration shape, first declarations, the job `WPT (declared set)`, G2 rows `live` | G2-2 | at least one plugin crate has passing IDs to declare | every plugin-owning lane adds its IDs; cells that read geometry or style right after a write wait on `#11-forced-style-layout-flush-on-script-read` (X01), and those over tables or generated content also on `#11-render-constructs-in-dom-tree` |
| **G3-1** the fixed list | the list, the selection rule, the exclusion list | — | Q1 answered (open) | none |
| **G3-2** capture and replay | capture tool (from the crawler's fetch and `robots.rs`), capture manifest, replay at the transport seam, fixed time and randomness | G3-1 | the transport seam and the time/randomness seams exist, or have an owner and a slot from the PM (§7.2) | net/SW (seam), VM (time, randomness) |
| **G3-3** site runner, baseline, job | predicates of §7.3, the baseline, the job `Sites (fixed list)`, G3 rows `live` | GC-1, H-1, G3-2 | — | shell/app (real load path); after G3 is met the K2 program may start (D4) |
| **E-1** ECS record, first set | the bench set, control, predictions, recording workflow and data branch of §8.2 | — | — | Layout, L3 own the benches' workloads |
| **E-2** ECS record, missing quantities | scaling series; parallel ratio when a parallel pass exists | E-1 | — | whichever lane adds parallel passes |

**Start order** (the user's, D-a): G1's slices start first, then G2's, then G3's. It orders starts, not "met", which may come in
any order (PM 1901): holding G2 and G3 behind fixes in other lanes would make no gate stricter. GC-2 and E-1 have no position
in it; E-1 starts early, since the record's use grows with its length.

**Technical edges** (the only ones `dependency-order.md` takes; there is no data edge G1 → G2 → G3):

- GC-1 → G1-1, G2-1 and every gate's jobs; G1-1 → {G1-2, G1-3, G1-4, G1-5}
- G1-1 → the shell/app lane starts → H-1 → {G2-2, G3-3}. The runners of G2 and G3 wait on this chain, not on the start order
- G2-1 → G2-2 → G2-3; E-1 → E-2
- G3-1 → G3-2 → G3-3; {transport seam, time/randomness seams} → G3-2

Not in this program: fixing the V rows (owning lanes), the external audit (D-b), fuzz targets beyond the HTML parser
(`27-testing-strategy.md` §27.4 lists more; they are not in PM 118's outline — a slot is registered by G1-2's plan if the
PM wants them tracked), visual regression (§27.5).

## §10 Answers to the questions, and what is open

| # | Question | Answer | Source | Where it applies |
|---|---|---|---|---|
| Q1 | Where may captured site content live? The repository is public, so in-tree captures are republication. | **Open, with the user.** Recommendation: outside the public tree, in a store the project controls, with the hash manifest in-tree. Cost to accept knowingly: a new service and a credential, and a PR from a fork cannot read it, so its job fails (§4.1) and a maintainer re-runs it. | — | §7.2; only G3-1 waits |
| Q2 | WPT snapshot in-tree, or fetched? | In-tree, declared files only, if the licence allows it | PM 1901 | §6, G2-1 |
| Q3 | Fuzzing and miri need a toolchain other than the one pinned stable (`rust-toolchain.toml`). | A second pin, read by the same composite action (`.github/actions/pinned-rust-toolchain`), for the fuzz and miri jobs only. It amends the single-pin policy noted in PM 135. Local builds and every other job keep the one stable pin. | PM 1901 | G1-1 (the amendment), G1-2, G1-3 |
| Q4 | The mapping of the 27 rows | 15 / 6 / 6, by written criteria | PM 1903 | §5.1–§5.4 |
| Q5 | Does the gate order apply to starts or to "met"? | Starts | PM 1901 | §9 |
| Q6 | Where is the ECS record stored? | A data branch of this repository | PM 1901 | §8.2 |
| Q7 | Do the benches carry a structural control? | Yes, under seven conditions | PM 1903 | §8.2 |
| Q8 | Who checks that an entry's slot is open? | The PM's slot-homing checker, in both directions | PM 1901 | §4.3 |
| Q9 | Is D2 met for the first slice that edits `ci.yml`, with PR-2 of the Python pin not landed? | **Open, with the user.** A: keep D2 as approved; PR-2 lands before that slice. B (recommended by the lane and the PM): PR-0, PR-1 and PR-2a meet D2 for G0, and PR-2 leaves its path. The `tools` job already runs on the pinned Python; what B gives up is that direct launches with another Python stay unguarded for longer. | — | §1; GC-1's `ci.yml` edit waits |
| Q10 | Are the OS sandbox's conformance tests part of G1 "met"? | No | PM 1901 | §5.1 I7 |

## §11 Verification of this draft

- Verified in the worktree at `5337f0124`: the `ci.yml` jobs, their `if:` forms and the `ci-result` comment; the two keys
  of `.github/ci-paths.yml`; the five bench targets and their function names; `mise.toml` `[tasks.bench]`, `[tasks.crawl]`;
  the two site CSVs (452 and 450 lines with header); `elidex-wpt`'s sources; the absence of fuzz, miri, rayon and
  `HttpTransport` by grep with a control; the landing commits in §1; the forms-flag check in `form_input.rs`, and that no
  test in `crates/shell` covers it; the 27 slot IDs against the ledger; PM 118, 135, 208, 1376, 1901 and 1903 in the PM's
  records; the ruleset by `gh api`.
- Not verified: durations of any job; the survey CSV's ordering; upstream WPT's licence; whether the engine has clock and
  randomness seams; what the shell's pipeline entries can do without a window; the production state of I8–I11 and of
  site isolation; the `elidex-sandbox` tests' content; each V row's defect text beyond the tsv's summary (the fix plans
  re-verify).
