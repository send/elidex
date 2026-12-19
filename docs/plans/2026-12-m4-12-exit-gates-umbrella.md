# Umbrella — M4-12 exit gates (G0): security, WPT, fixed site list, and the ECS measurement record

## §0 Status

- **Lane / owner**: CI/tools (PM 118). **Nature**: umbrella plan. It fixes what "green" and "met" mean for each gate, cuts the
  work into PR-sized slices with owners and dependencies, and leaves mechanics (file formats, runner internals, timeouts,
  job steps) to each slice's own plan. Every slice that adds a gate job or a runner passes `/elidex-plan-review` before
  implementation (CLAUDE.md, *Edge-dense work*); doc-only and data-only slices follow the normal pre-push gate.
- **Status**: draft 1 (2026-12-19), base `origin/main` `5337f0124`. Not reviewed. §5.3 (the security mapping) is a
  **proposal for the architect and the PM**, not a decision.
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
| D-h | A miri CI job is handed to this umbrella's security gate | PM 135 |
| D-i | `#11-os-sandbox-enforcer-correctness` is homed in this umbrella's security gate; no switch to a real `PlatformSandbox` until its S1–S6 close | PM 208 |

Readings the rules already settle (written once here, cited elsewhere by label):

- **R-bench**: PM 1376 is later and user-approved, so the sentence in `27-testing-strategy.md` §27.3.1 that a regression
  above a fixed percentage blocks the merge gives way. The measurement is a record (§8). Slice **GC-2** corrects the document.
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

Entry state of the D-a prerequisites (verified in this worktree): cargo-deny PR landed (`84d70d0e3`, #871); `CI result`
landed (`2bfdc4799` #859, `76cd80e80` #867); Python pin PR-2a landed (`93a7a5233`, #883) and the ledger slot
`#11-python-pin-program-residuals` is still open — whether D2 ("Python pin complete") holds for the first slice that edits
`ci.yml` is §10 Q9.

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
| N × K | A known-failure entry removes one assertion; the job still fails when the entries cover every check of a gate (zero live assertions). |
| A × M | The recording job is not in `needs:` of a PR's verdict path for its measured values; if it lives in `ci.yml` it is in `ci-result`'s `needs:` (C-pins) and may fail only for "no record produced" (§8.3). |
| P × B | Pinned site captures and pinned WPT files are inputs; the expected side is the spec (WPT assertions) or elidex's own recorded baseline (sites), never a capture of another engine's output. |
| P × M | The record stores the commit, the runner image and the toolchain version beside each value, so a step in the series can be attributed to an input change. |
| K × X | An entry in a gate's known-failure file or "not offered" list changes what the gate asserts, not what (c) counts; each entry carries the slot ID so (c)'s judgment sees it. Removing a test ID from a declaration is not an exemption either: the behaviour stays a slot. |
| K × P | Known-failure entries are tracked files, so changing one is a reviewed diff in the PR that changes the behaviour. |
| B × K | A site that does not load at baseline is recorded as failing with a slot, not dropped from the list to make the baseline cleaner. |
| X × B | "Not offered" is a statement about elidex's declared surface (basis (2)), not a claim that the spec permits the absence; the spec-side defect stays in the ledger. |
| M × B | The record compares elidex with itself over time and with a structural control (§8.2, Q7), not with another engine. |

## §3 Spec coverage map

This umbrella implements no spec algorithm. It cites spec concepts only to anchor gate predicates; each slice's plan owns the
step-level map. Looked up with `.claude/tools/webref dfn` on 2026-12-19.

| Spec section | Concept | Used by | Step-level map owned by |
|---|---|---|---|
| Fetch §4.10 CORS check (`#concept-cors-check`) | credentialed response check | §5.1 I4 | the net/SW lane's fix plan |
| HTML §7.1.1 Origins (`#same-origin`, `#concept-origin-opaque`) | origin comparison, opaque origin | §5.1 I3 | each owning lane's fix plan |
| HTML §7.1.5 Sandboxing (`#sandboxing-flag-set`) | sandboxing flag set | §5.2 | G1-1 |
| HTML §7.5.8 Finishing the loading process (`#completely-loaded`) | completely loaded | §7.3 predicate L | G3-3 |
| HTML §3.1.5 Reporting document loading status (`#current-document-readiness`) | readiness | §7.3 predicate L | G3-3 |
| HTML §8.1.4.6 Runtime script errors (`#report-an-exception`) | report an exception | §7.3 predicate E | G3-3 |

**Breadth**: 2 specs, 6 entries — below the split thresholds; the split in §9 comes from *Edge-dense work*, not from breadth.

## §4 Rules common to the three gates

### §4.1 Green and met

- **Job green** (machine-evaluated per run): the job ran at least one assertion per row of its gate table marked `live`,
  every assertion held or is covered by a known-failure entry (§4.3), every pinned input was present and matched its
  recorded hash, and no known-failure entry is stale (its test now passes, or its slot ID is malformed).
- **Not run is not green**: inside a gate job, "input missing", "zero tests collected", "runner could not start" and
  "timeout" are `failure`. The only skip is the path filter (N × A). A gate never moves to a schedule-only workflow to save
  time: a job that does not run on the PR cannot turn the PR red. If a slice measures a gate job as too slow for a PR, its
  plan shards the job; it does not narrow the events.
- **Events**: the events of `ci.yml` (`pull_request` to `main`, `push` to `main`), gated by the `rust` key of
  `.github/ci-paths.yml` plus the gate's own tracked inputs, which the slice adds to that file under its grammar and
  complement table (`scripts/test_ci_paths_complement.py`). No second filter definition.
- **Gate table** (NEW, one tracked file for all three gates, owned by GC-1): one row per declared property — gate, property
  ID, the check that asserts it (job and test ID), status `pending` or `live`. A check in the `tools` job fails when a `live`
  row names a check that does not exist. A row is `pending` from the PR that declares the property until the PR that lands
  its check; no row is deleted to reach "met".
- **Gate met** (machine-evaluable, declared by a person): no row of that gate is `pending`, and the gate job's conclusion is
  `success` (not `skipped`) in a `CI result` run on a named `main` commit. CI/tools reports the commit and run ID; **the PM
  records the gate as met** with that pair; ending the campaign on (a)–(c) stays the user's call (PM 118). A later commit
  that adds a `pending` row un-meets the gate by construction.
- **No slice lands a gate job whose table has no `live` row.**

### §4.2 Pinned inputs

Every gate input that is not the commit's own source is pinned by a tracked manifest (content hash per file, plus the
upstream revision or capture date). Updating an input is a PR that changes the manifest and, in the same PR, whatever
known-failure entries or baseline lines the update moves. A gate job uses no live network beyond what `check` already uses
(checkout, toolchain, cache); any further network service is a question in §10, not a slice detail.

### §4.3 Known failures: one place, one route

- One tracked file (NEW, owned by GC-1) holds every known failure of every gate: gate, test ID, slot ID (`#11-…`), one line
  of reason. There is no per-gate skip list, no in-test `#[ignore]` for a gate test, no baseline-side "allowed" flag.
- The route to an exemption is the ledger slot (D-g). The file is an index of slots that a gate currently observes failing;
  it grants nothing. CI checks form, uniqueness and staleness. Whether the slot is open is checked against the ledger, which
  lives outside the repository — §10 Q8.
- G1 admits no known-failure entry for an invariant check (R-x26: a violation is fixed). An invariant whose check cannot
  pass yet stays a `pending` row; G1 is then not met, visibly.

## §5 G1 — security gate

### §5.1 Invariants elidex declares (proposal)

Each invariant is a property elidex claims on its production path today, from CLAUDE.md *Security by structure* and
`docs/design/ja/08-security-model.md` §8.1–§8.2, `22-storage-cache.md` (origin isolation by structure, ADR 23).

| ID | Invariant | How CI checks it | State today |
|---|---|---|---|
| I1 | Untrusted input cannot break memory or heap integrity: no undefined behaviour in `unsafe` code, no parser crash on arbitrary bytes, no VM value used after the collector freed it | (a) short HTML-parser fuzz over both tiers of `elidex-html-parser` (G1-2); (b) miri over the tests that exercise `unsafe` (G1-3, D-h); (c) rooting regression tests landed with the VM fixes | no fuzz target and no miri invocation in `.github`, `mise.toml` or `scripts` (grep for `miri` and `fuzz`: 0 hits; control `nextest`: hits in `ci.yml` and `mise.toml`) |
| I2 | The renderer side reaches network, clipboard, storage and permissions only through the broker, and the broker validates what the renderer sends | a structural check on the dependency and call graph, as a trip-wire or a `deny.toml` `[bans]` rule (G1-4); broker-input tests landed with the fixes | unknown which renderer-side crates link I/O directly — G1-4 measures before declaring |
| I3 | The origin is the isolation key: comparisons use the origin, never its serialization; an opaque origin gets no storage and no cookies; cross-origin geometry is not exposed | behaviour tests per row, landed with each fix | 4 rows violate (§5.3) |
| I4 | A network-layer check that elidex implements rejects exactly what the spec rejects | behaviour tests per row, landed with each fix | 2 rows (§5.3) |
| I5 | A handle from one document never resolves in another: entity references and wrappers do not survive a document swap | behaviour tests per row, landed with each fix | 2 rows (§5.3); see Q4 |
| I6 | A global exposes exactly the interfaces WebIDL exposes to it (`[Exposed]`, `[SecureContext]`) | a table-driven test over the installed globals, landed with the fixes | 2 rows (§5.3) |
| I7 | The shell selects no OS sandbox other than `PlatformSandbox::Unsandboxed` while `#11-os-sandbox-enforcer-correctness` is open (D-i) | a pin on the call sites (`crates/shell/elidex-shell/src/content/mod.rs:596`, `:652`) plus the non-x86_64 Linux build of `elidex-sandbox` (G1-5) | holds by inspection; not pinned |

The existing `deny` job, the weekly `audit.yml` and `codeql.yml` stay as they are. Supply-chain advisories are covered by
`deny` on PRs; the two weekly workflows are not gate jobs (they do not run on the PR) and G1's table does not cite them.

### §5.2 Features stated as not offered (proposal)

| Feature | Slot(s) | Observable absence |
|---|---|---|
| Content Security Policy enforcement (`script-src`, inline handlers, `base-uri`) | `#11-csp-inline-handler-enforcement`; the `base-uri` facet of `#11-document-base-url` | silent: scripts run unchecked |
| Trusted Types | `#11-trusted-types` | detectable (the API is absent) |
| COEP and Integrity-Policy members of the policy container | `#11-policy-container-members` | silent: headers ignored |
| Sandboxing flags beyond those the iframe flag set holds today (worker CSP sandbox, popup propagation, the forms flag read by form submission) | `#11-sandbox-flag-set-sources`; the forms-flag facet of `#11-form-navigation` | silent |
| Referrer policy sources other than the iframe attribute | `#11-referrer-policy` | silent |
| OS process sandbox | `#11-os-sandbox-enforcer-correctness` | I7 pins the absence |
| External security audit | — (D-b: separate) | — |

Unknown, to be classified by G1-1 before its document lands (not checked for this draft): whether site isolation
(`05-process-async.md` §5.2.2), HTTPS-only, third-party cookie blocking, the permission gate and quota/eviction — which
CLAUDE.md lists as secure-by-default the engine enforces — exist on the production path. Each becomes an invariant row with
a check, or a "not offered" row with a slot; none is left unlisted.

"Not offered" rows whose absence is silent remain S-class slots under (c) (R-x26, K × X).

### §5.3 The 27 `sec=y` rows (proposal for the architect and the PM)

V = violates a declared invariant (fixed; the check lands with the fix). N = not offered (stated in §5.2). O = outside this
gate (still counted under (c) by its class). All 27 IDs were matched against the ledger by ID on 2026-12-19; all are open.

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
| `#11-stale-entity-across-document-swap` | V · I5 | |
| `#11-wrapper-cache-cross-dom-discriminator` | V · I5 | canonical fix is the agent-scoped World (B1), which starts after the gates — Q4 |
| `#11-secure-context-window-interface-gating` | V · I6 | |
| `#11-worker-scope-exposes-window-only-interfaces` | V · I6 | |
| `#11-csp-inline-handler-enforcement` | N | |
| `#11-trusted-types` | N | class L |
| `#11-policy-container-members` | N | |
| `#11-sandbox-flag-set-sources` | N | class U in the tsv |
| `#11-referrer-policy` | N | |
| `#11-os-sandbox-enforcer-correctness` | N | plus I7; defect count differs between sources (7 in PM 208 and the ledger text, 8 in the tsv) — G1-5 re-counts |
| `#11-form-navigation` | O | correctness of submit → navigation; forms-flag facet is N |
| `#11-document-base-url` | O | URL resolution; `base-uri` facet is N |
| `#11-domparser-full-document-parse-fidelity` | O | `sec=y` is the classifier's inference, not ledger text |
| `#11-event-handler-target-determination` | O | |
| `#11-html-fragment-serializer-conformance` | O | facets (d)(e) are noted as relevant to mutation-based injection; the architect decides whether a serialize/parse round-trip invariant is declared |
| `#11-rsa-keygen-search-budget` | O | dormant; termination, not isolation |

Counts: V 15, N 6, O 6. The V and N rows in net/SW and shell/app are the starting scope of the Codex lane of D-f.

### §5.4 Green for G1

The job(s) of G1 are green per §4.1. G1 is met when every I-row is `live` — which requires the 15 V rows closed (or, for a
dormant row, its check live) — and the definition document lists every N row. Until then the fuzz, miri and structural
jobs gate what they assert, and the table says what is still pending.

## §6 G2 — WPT gate

- **Ingestion** (G2-1): a snapshot of upstream WPT files at one recorded upstream commit, pinned per §4.2. Only files a
  declaration needs (tests, their support files, the harness scripts) are in the snapshot. In-tree or fetched by revision is
  Q2. Today there is no upstream WPT in the tree, no submodule, and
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
- Whether the engine has a seam for a virtual clock and seeded randomness is unknown; G3-2's entry condition is that it
  does, or its plan names the lane that adds it.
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
- The comparative claims ("less than a tree of objects") need a comparison target that is a structure, not an engine:
  a control implementation of the same workload inside the bench. Whether to build it is Q7.
- E-1 starts with the existing ECS-touching benches and the memory quantity; E-2 adds scaling series and, when parallel
  passes exist, the parallel ratio.

### §8.3 Why a noisy runner does not void the record

It is a series, not a verdict (M): no single entry decides anything, and a step in the series is read against the inputs
recorded with it. Deterministic counts carry no runner noise at all. Timing enters only as same-job ratios, where the noise
common to both sides cancels and the remainder is visible as scatter around the series. The recording job fails only when
it produces no record; a measured value never fails it. Where the record is stored is Q6.

## §9 Slices

Owner is CI/tools unless stated. "Entry" is what must be true before the slice's plan is written.

| Slice | Owns | Depends on | Entry condition | Edges to other lanes |
|---|---|---|---|---|
| **GC-1** gate table and known-failure file | the two tracked files (§4.1, §4.3), their checker in the `tools` job, the C-pin rule for gate jobs (N × A) | this umbrella approved | Q8 answered | PM's slot-homing checker (Q8) |
| **GC-2** correct `27-testing-strategy.md` | §27.2.3, §27.3 (table and the blocking sentence), §27.4's continuous-run claim, per R-bench and R-evidence | — | — | none (doc only) |
| **G1-1** security gate definition document | the document; final §5.1–§5.3 after the architect's and PM's review; classification of the "unknown" items of §5.2; `pending` rows in the gate table | GC-1 | §5.3 reviewed (Q4) | the Codex lane of D-f takes its V and N rows from here |
| **G1-2** HTML-parser fuzz job | fuzz targets for both parser tiers, the committed corpus, the job `Security: parser fuzz`, I1(a) `live` | G1-1 | Q3 answered | parser owners (L3) fix what it finds before it lands green |
| **G1-3** miri job | the job, the test selection, I1(b) `live` | G1-1 | Q3 answered | VM P4 (`#11-bound-dispatch-soundness-by-contract`) |
| **G1-4** broker-boundary structural check | the measurement of today's graph, the check; I2 turns `live` when its rows are closed | G1-1 | `#11-renderer-clipboard-broker` closed, or the check lands scoped to the edges that hold with the row still `pending` | shell/app, net/SW |
| **G1-5** OS sandbox pin | I7's pin, the non-x86_64 Linux build of `elidex-sandbox`, the re-count of the enforcer defects | G1-1 | Q10 answered | dependency-order X22 |
| *(no slice)* I3–I6 checks | each check lands in the owning lane's fix PR, which also flips its table row | G1-1 | per row | VM P4, L3, net/SW, shell/app, Layout |
| **H-1** headless load entry | one entry that loads a document from bytes or a capture, runs scripts to quiescence, and hands back the world; used by G2-2 and G3-3 | — | scout: what `build_pipeline_from_url` / `build_pipeline_from_loaded` (`crates/shell/elidex-shell/src/document_activation.rs`) already give without a window | shell/app owns the entry; CI/tools owns its use |
| **G2-1** WPT snapshot | the pinned snapshot, its manifest and verifier | GC-1 | Q2 answered | none |
| **G2-2** WPT runner | the runner in `crates/tools/elidex-wpt`, retirement of the JSON harness | H-1, G2-1 | — | VM (script harness needs), shell/app |
| **G2-3** declarations and the job | the declaration shape, first declarations, the job `WPT (declared set)`, G2 rows `live` | G2-2 | at least one plugin crate has passing IDs to declare | every plugin-owning lane adds its IDs; cells that read geometry or style right after a write wait on `#11-forced-style-layout-flush-on-script-read` (X01), and those over tables or generated content also on `#11-render-constructs-in-dom-tree` |
| **G3-1** the fixed list | the list, the selection rule, the exclusion list | — | Q1 answered | none |
| **G3-2** capture and replay | capture tool (from the crawler's fetch and `robots.rs`), capture manifest, replay at the transport seam, fixed time and randomness | G3-1 | the transport seam and the time/randomness seams exist or are assigned (§7.2) | net/SW (seam), VM (time, randomness) |
| **G3-3** site runner, baseline, job | predicates of §7.3, the baseline, the job `Sites (fixed list)`, G3 rows `live` | H-1, G3-2 | — | shell/app (real load path); after G3 is met the K2 program may start (D4) |
| **E-1** ECS record, first set | the bench set of §8.2, the recording job, the record's location | — | Q6, Q7 answered | Layout, L3 own the benches' workloads |
| **E-2** ECS record, missing quantities | scaling series; parallel ratio when a parallel pass exists | E-1 | — | whichever lane adds parallel passes |

**Order**: GC-1 → G1-1 → {G1-2, G1-3, G1-4, G1-5} → H-1 → G2-1 → G2-2 → G2-3 → G3-1 → G3-2 → G3-3. GC-2 any time. E-1 as
early as its questions allow, since the record's use grows with its length; PM 1376 gives it no position. Whether a later
gate's slices may land before the earlier gate is *met* (which waits on other lanes' fixes) is Q5.

Not in this program: fixing the V rows (owning lanes), the external audit (D-b), fuzz targets beyond the HTML parser
(`27-testing-strategy.md` §27.4 lists more; they are not in PM 118's outline — a slot is registered by G1-2's plan if the
PM wants them tracked), visual regression (§27.5).

## §10 Questions for the PM or the user

| # | For | Question | Recommendation | Deciding principle |
|---|---|---|---|---|
| Q1 | user | Where may captured site content live? The repository is public, so in-tree captures are republication. | Outside the public tree, in a store the project controls, with the hash manifest in-tree. Cost to accept knowingly: a new service and a credential, and a PR from a fork cannot read it — its job fails (§4.1), so a maintainer re-runs it. | P (determinism) requires captures; the location is a legal call the principles do not make |
| Q2 | PM | WPT snapshot in-tree, or fetched at a pinned revision in the job? | In-tree, declared files only: local `mise run ci` and CI then see the same bytes with no extra network. Upstream's licence terms were not checked for this draft. | §4.2; *One issue, one way* (local = CI) |
| Q3 | PM | Fuzzing and miri need a toolchain other than the single pinned stable one (`rust-toolchain.toml`); PM 135 already notes the conflict with the single-pin policy. | A second pin, read by the same composite action (`.github/actions/pinned-rust-toolchain`), used only by the two jobs. | §4.2; *Ideal over pragmatic* (`27-testing-strategy.md` §27.4 names the tool) |
| Q4 | architect, PM | Accept or amend the mapping of §5.3. In particular `#11-wrapper-cache-cross-dom-discriminator`: its canonical fix is B1, B1 starts after (a)–(c), and the row is class S — so (c) already waits on it, with or without G1. | Keep it V under I5; the PM surfaces the ordering knot to the user as a fact about (c), since G1 adds no new wait. | D-g; *TODO 先送り禁止* |
| Q5 | PM | Does "security → WPT → 100 sites" order the *start* of each gate's slices or the *met* declarations? | Start. "Met" for G1 waits on fixes in several lanes; holding G2 and G3 behind it idles CI/tools without making any gate stricter. | scheduling (PM's); no principle is weakened either way |
| Q6 | PM | Where is the ECS record stored? | In the repository's own history (a data branch written by one job on `push` to `main`), not a third-party service and not expiring artifacts. The write permission is confined to that job, in its own workflow. | *Security by structure*; §4.2 |
| Q7 | architect | Should the benches carry a structural control (the same workload over a pointer-linked tree) so the comparative claims are measured? | Yes; without a control the record shows trends but cannot test the claim, and the alternative comparison target would be another engine. | supreme goal; B |
| Q8 | PM | The ledger is outside the repository, so CI cannot check that a known-failure entry's slot is open. | The PM pass's slot-homing checker reads the tracked known-failure file and reports entries without an open slot and V/N slots without an entry. | D-g (one route) |
| Q9 | PM | Is D2 satisfied for the first slice that edits `ci.yml`, with `#11-python-pin-program-residuals` still open? | PM states it at GC-1's entry; this umbrella and GC-2 do not touch `ci.yml`. | D-a |
| Q10 | PM | PM 208 homes "per-OS policy-conformance tests" of the OS sandbox here. Are they part of G1 *met*? | No: G1 pins that the sandbox is not selected (I7); conformance tests land with the enforcer's fix (X22), where they can be green. | R-x26 (not offered is stated, not half-tested) |

## §11 Verification of this draft

- Verified in the worktree at `5337f0124`: the `ci.yml` jobs, their `if:` forms and the `ci-result` comment; the two keys
  of `.github/ci-paths.yml`; the five bench targets and their function names; `mise.toml` `[tasks.bench]`, `[tasks.crawl]`;
  the two site CSVs (452 and 450 lines with header); `elidex-wpt`'s sources; the absence of fuzz, miri, rayon and
  `HttpTransport` by grep with a control; the four landing commits in §1; the 27 slot IDs against the ledger; PM 118, 135,
  208 and 1376 in the PM's archive; the ruleset by `gh api`.
- Not verified: durations of any job; the survey CSV's ordering; upstream WPT's licence; whether the engine has clock and
  randomness seams; what the shell's pipeline entries can do without a window; the production state of the §5.2 "unknown"
  items; the `elidex-sandbox` tests' content; each V row's defect text beyond the tsv's summary (the fix plans re-verify).
