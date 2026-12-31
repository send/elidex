# BX-0 — plan-review record

Companion of `2026-12-render-constructs-bx0-census-ratchet.md`. It holds that memo's §9, moved verbatim. Every `§`
reference below points into the memo unless it names another document.

## §9. Plan-review dispositions (R1 on `876e5579`, Step 4.5 #1 on `876e5579..fe606332`, #2 on `fe606332..86f68239`, #3 on `86f68239..a6eca80c`, #4 on `a6eca80c..3a3894d5`; record `handoff/layout/rc-bx0-planreview-876e5579.md`)

Axis 3's MINs carry no IDs in the record, so they are numbered here as A3-m1 to A3-m8 in the record's order. The
record counts seven of them; it lists eight items. The Step 4.5 MINs are numbered S-m1 to S-m10 in the record's order. A4-x1 and A4-x2 are Axis 4's out-of-axis notes.

| ID | Disposition | Where |
|---|---|---|
| A1 FP (Layering mapping table) | rejected: BX-0 adds no host or production code, so the table would be empty | — |
| A2-1 | fixed (the (f) part superseded by T2, all of it re-stated by U1): M8 (p) asserts unreachable (no `SummarySlots` writer), receiver CV-details; (f) sets the slots and makes `details` a W-row's parent | §4.3 M8 row, "M8 under the generic branch" |
| A2-2 | fixed: a sentinel in the cached option label, re-derived per Insert / Remove; base and handler consumers via M0 | §4.3 M4 row, "M4's other consumers" |
| A2-3 | fixed: `read` classifies each marker token by site, so query-shaped reads are in; C-query, M-query | §4.1 Population, §4.2 |
| A2-4 | fixed: matching on the token stream, key text over the call's lines; C-stmt, M-stmt | §4.1 Population, §4.2 |
| A2-5 | fixed: every control runs bound; what it shows under R-frame | §2 J-measure × J-regime, §4.3 |
| A2-6 | fixed: one statement | §2 "ECS-native derivation" |
| A2 FP (`EntryCounter` as a decorator) | rejected: a test-only decorator over an existing trait, precedent `CountHook` | — |
| A3-1 | fixed: receiver field widened, rule L2; PM informed | §4.1 Cell lint, §4.6, §6 |
| A3-2 | fixed: rule L3, landing derived from the allowlist and `FROZEN`; M-landed | §4.1, §4.2, §2 |
| A3-3 | fixed (rule restated by V1 / V2): the generic branch for a producer that does not run or a control that cannot pass | §4.3 |
| A3-4 | fixed: the creator expression excludes `create_texture` by property; C-texture, M-texture | §1.2, §4.2 |
| A3-m1 | fixed: a move to group C is named in the PR body | §4.6 |
| A3-m2 | fixed: C-tbl-walk is in group A (hint on `main`), red, receiver BX-4 | §4.6, §7 |
| A3-m3 | fixed: a re-landing route | §5 Rollback |
| A3-m4 | fixed: the census as the classifier's third use; the lint reading umbrella §6 | §2 |
| A3-m5 | fixed: listed with a receiver (OQ-1) | §4.1 "What it cannot see", §6 |
| A3-m6 | fixed: T-frozen | §4.1 rule 3, §4.2 |
| A3-m7 | rejected: K = 2 specs (preflight); a terminal slice whose program breadth is in the umbrella's §3 | §3 |
| A3-m8 | rejected: the umbrella's §7 row (`:872`) routes the checker gap to the CI / tools lane with "no new slot", a program decision this memo follows | §7 |
| A4-1 | fixed: `names.rs:128` | §4.5 |
| A4-2 | fixed: M6 is off the spec row (elidex-defined); rows added for M4 and M8 | §3 |
| A4-3 | fixed: DOM §4.11, Selectors 4 §13.2, ACCNAME 1.2 §4.3.2 | §4.4 H6, H7 |
| A4-4 | fixed: "umbrella record §9.1" | §0, §4.4, §4.5 |
| A4-5 | fixed: 15 lines | §4.6 |
| A4-6 | fixed: the message names the umbrella's "Exit criterion" heading; the rest is the checker's wording | §4.1 rule 1 |
| A4-7 | fixed: an `importlib` unittest module, precedent `test_ecs_mission_ratchet.py` | §4.1 Files |
| A4-8 | fixed, not a false positive: the trait at `:433`, `dispatch` at `:451` | §4.3 |
| A4-x1 | fixed: the 16 `read` lines re-verified by item extent and by `#[cfg(test)] mod` declarations | §4.1 Population |
| A4-x2 | fixed: a cell name is the leading `C-` token; 49 names from 50 rows | §4.1 rule L1, §4.2 |
| A5-1 | fixed: bans N1–N3 for aliases, pointers and pasted names; an out-of-path callee goes to the OQ-1 slot draft | §4.1, §6 |
| A5-2 | fixed: one lexer (`scripts/rust_lex.py`); the layout-box gate stays apart, held by C-lbx | §4.1 |
| A5-3 | fixed: the harness is a directory of three files | §4.3 |
| A5-4 | fixed: the table is found by its header row (exit 2 otherwise); BX-3's column is corrected in `FROZEN` | §4.1 |
| A5-5 | fixed: C-repo derives its expectations from the allowlist | §4.2 |
| A5-6 | fixed (as A3-m2) | §4.6 |
| A5-7 | fixed: the tier line | header |
| *Step 4.5 on `876e5579..fe606332` (rev 4)* | | |
| S1 | fixed: L2 accepts a slot ID only where it stands literally in the cell's row; C-idem's indirect "the slot of §5.1" (eight IDs in §5.1) is not resolved, and its replaced sub-case is written once as C-replaced-gen's box part. A `plan:<stem>` receiver is bound to the row through `PLAN_NAMES` (stem ↔ short name, `IBP`), T-plan-names, M-recv | §4.1 Cell lint, §4.2 |
| S2 | fixed: BX-5's signal is deleting the allowlist file; "present and empty" is BX-3 + BX-4; with the file absent every live match fails ("empty and absolute"); M-landed's present-and-empty and absent cases | §4.1 L3, allowlist header, "How producer slices delete rows", §4.2 |
| S-m1 | fixed: the removal commit per receiver kind (BX-3 / BX-4 rows, BX-5 file, BX-1 / BX-2 no rows, slot / plan outside the allowlist) | §2 J-shrink × J-cell, §4.6 Form |
| S-m2 | fixed: N2 is one function of a name set; its repository control runs it with `{SubstitutionWriter}`, its fixture control is C-ban's N2 cases | §4.1 rule 6, §4.2 C-ban |
| S-m3 | fixed: `rust_spans` raises `UnterminatedSpan` (string, raw string, block comment); `rust_literals` keeps today's return; the checker exits 2; T-lex-eof | §4.1 One lexer, §4.2 |
| S-m4 | fixed: `:189` | §4.6 |
| S-m5 | fixed: M4 → HTML §15.5.16 (`SelectOption.text`, `elidex-form-core/src/lib.rs:345`), M8 → HTML §15.5.5, both looked up with webref | §3 |
| S-m6 | fixed (the (f) part superseded by T2 and U1): the path from a shadowed `details` to W3 / W4 read at the base; (f)'s producer-ran assertion is a `tr` under `details`, generic branch otherwise | §4.3 "Why no fixture-built host", §7 |
| S-m7 | fixed: a new caller of a function holding a frozen W row, receiver BX-4 / BX-3; also a whole-ID revert, caught by the un-ignored cells | §4.1 "What it cannot see" |
| S-m8 | fixed: the PM tells the CI / tools lane of the lexer move (PM 1839) | §4.1 One lexer |
| S-m9 | fixed: rule 3 compares each present ID's (section, kind, text) multiset with `FROZEN`'s, whole or absent; T-frozen requires equality; M-readd | §4.1 rule 2–3, §4.2 |
| S-m10 | fixed (keyword superseded by U3): the lint's scope is the cells directory (every `#[ignore]`) plus any `render-constructs` reason elsewhere; M-scope | §4.1 Cell lint, §4.2 |
| OQ-1 | decided by PM 1839: slot `#11-render-tree-write-through-out-of-path-callee` registered, with the architect-first sentence | §6, §4.1 |
| T1 (#2 IMP) | fixed: the stale prefix-scope sentence is restated as the scope rule outside `render_constructs_cells/` | §4.1 Cell lint |
| T2 (#2 IMP) | fixed, then superseded by U1 (the refusal never goes red): M8 (f) cannot be built (`details` not in `VALID_SHADOW_HOST_TAGS`, `shadow.rs:69-88`, `:178`); (f) asserts the refusal and takes the generic branch, receiver CV-details; the W-row path is kept as the reading for that day | §4.3, §7 |
| T-m1 | fixed: C-replaced-gen's box part (with C-idem's replaced sub-case and its conditions) is in group B | §4.6 |
| T-m2 | fixed: the slot / plan blind spot is its own bullet | §4.1 |
| T-m3 | fixed: `UnterminatedSpan` carries the spans found so far | §4.1 One lexer |
| T-m4 | fixed: `FROZEN`'s use after BX-5 (a re-created allowlist is checked against it) | §4.1 |
| T-m5 | fixed: new callers of a function holding a frozen E row, receivers BX-4 (E1–E3) / BX-3 (E4–E5) | §4.1 |
| T-m6 | fixed: the PR cites the PM 1839 slot only after its ledger row exists | §4.1 |
| U1 (#3 IMP) | fixed: the refusal (`details` → `InvalidTag`) is a permanent spec invariant (DOM §4.9's list is limited on purpose; §15.5.5's UA tree is not attached by `attachShadow`), so it is no longer asserted. M8 is one execution on a parsed `details`, asserting `get_shadow_root(details).is_none()` (`shadow.rs:222`) and no `SummarySlots` component (`slot/mutation.rs:218`), which goes red when CV-details installs the rule; (f) folded in | §4.3 M8 row, "M8 under the generic branch", "Why no fixture-built host" |
| U2 (#3 IMP) | fixed (restated by V2): a generic-branch row satisfies the acceptance by its asserted fact and `no-control:` with its receiver in §8; M8 named | §5 A-2, §2 J-pop × J-measure, J-measure × J-regime |
| U3 (#3 IMP) | fixed: the outside-the-directory keyword is the singular stem `render-construct` / `render_construct`, the §4.1 scope sentence (T1) restated with it; M-scope adds a no-stem case and the rev 5 keying as a mutant | §4.1 Cell lint, §4.2 M-scope |
| U-m1 | fixed (now trigger t3): the generic-branch trigger adds "or its fixture cannot be built at the base" | §4.3 |
| U-m2 | fixed: "(G)'s zero is compensation" re-labelled as why M8 does not run on (G) | §4.3 |
| U-m3 | fixed (wording superseded by V2: both places now point to §4.3 "The generic branch"): "generic branch at the base, receiver CV-details" in the hypotheses list and the §3 Touch cell | §4.3, §3 |
| U-m4 | fixed: §7's M8 bullet is decided at the re-measure in CV-details | §7 |
| U-m5 | fixed: C-replaced-gen's box sub-case in the umbrella's words (zero pseudo box entities created in any pass, none reclaimed) | §4.6 group B |
| U-m6 | fixed (host list corrected by V-m3): the fixtures' hosts are author-valid (`div`, `p`, `section`, `body`, read at the six call sites) | §4.3 "Why no fixture-built host" |
| U-m7 | fixed: the receiver stays CV-details, which installs the rule; P2 owns the facility (`content-visibility.md:337`, D11; `shadow-slot-assignment.md:114`) | §4.3, §3, §7 |
| V1 (#4 IMP) | fixed: a generic-branch row prints and records no count; its line and its §8 entry are `no-control: <fact>; receiver: <receiver>`; M8's Measured cell and the hypotheses list say "no count" | §4.3 "The generic branch", M8 row, §8 |
| V2 (#4 IMP) | fixed: one rule set (triggers t1–t3, conditions (i)–(iii)); the fact must be one the receiver's landing makes false, and a permanent spec invariant does not qualify; the receiver follows from the fact, so "the slice that deletes the producer" is no longer a default; a candidate with no such fact changes its fixture or goes to the PM. A-2 requires all three conditions; the J rows, J-measure, §0 and §7 point to the paragraph | §4.3 "The generic branch", §5 A-2, §2 |
| V-m1 | fixed: where the producer runs (t2) the producer-ran assertion stays; applied to M8 (a wrapper under `details`) and to J-pop × J-measure (no "or") | §4.3, §2 |
| V-m2 | fixed: "could stay green" dropped; both conjuncts turn false as long as `set_summary_slots` is used as today (`checked_shadow_root`, `shadow.rs:292-301`, reads the `ShadowHost` that `get_shadow_root` reads, `:222`) | §4.3 "M8 under the generic branch" |
| V-m3 | fixed: hosts are `div`, `section`, `body` (six host set-ups at the base; no `p`) | §4.3 "Why no fixture-built host" |
| V-m4 | fixed: "(keyword superseded by U3)" on S-m10 | §9 |
| V-m5 (out of delta) | fixed: (T) is built with `display` (`div`s with `display: table-cell` / `table`), since a `td` start tag in body is ignored and a `td` in `table` gets a `tbody` (HTML §13.2.6.4.7, §13.2.6.4.9); M8's set-up is `<details open><div style="display: table-cell">` | §4.3 Fixtures, M8 row |
| W-m1 (#5) | fixed: M8's fixup question is read, with citations; only M4 stays unread | §7 |
| W-m2 (#5) | fixed: U-m3 marked superseded; A2-1 and U1 use the current heading | this table |
| W-m3 (#5) | fixed: a generic-branch fact is a deliberate tripwire | §2 J-measure |
| W-m4 (#5) | fixed: a row the PM ruled on cites the ruling in §8 | §5 A-2 |
| X-1 (implementation) | corrected: 108 lines / 42 files; three comment-only lines had been counted | §1.4, §1.5, §4.5 |
| X-2 (implementation) | corrected: in the five paths a `.spawn(` is a `produce` row | §4.1 Population |
| X-3 (implementation) | corrected: two known members' base lines; which sha the TSV header carries | §4.5, §5 A-5 |

## Second exception to the frozen reader set

P2 brings forward the public target for pseudo-element hits. A generated Text node
can reach click listeners and make closest() throw. Table fixup can move the box
outside its originating element, so the hit test checks the marker once and reads
the recorded origin. BX-3 removes this read when box provenance supplies the target.
E4 remains the only production writer. Anonymous table targets stay with BX-4.

An exception may bring forward only a reader or a box-only construct explicitly
named in the umbrella table. P1 covers shared child access and P2 the public
target. Never add a row that creates a tree node or writes to the tree.
For any other new reader or producer, revise the design.
