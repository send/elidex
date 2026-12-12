# BX-0 — census ratchet, executed effects, contract cells (per-PR plan-memo)

Revision 2, 2026-12-13 (rev 1's two open questions decided by PM 1833: the cell form, §4.6; the K-row freeze,
§4.1). Base `origin/main` `2271f123`; every count and every file:line below is read at that commit
unless it names another one. Umbrella: `2026-12-render-constructs-out-of-dom-tree.md` (rev 2.4.10, landed as #960
`340f8ffe`), its row **BX-0** in §5. Owner Layout (ratchet, measurements); L3 owns the form of the contract cells
(the umbrella's row). This is a terminal per-PR slice under an approved umbrella
(`.claude/skills/elidex-plan-review/SKILL.md`, "When to invoke", base case). It changes no production line: every
Rust line it adds sits inside a `#[cfg(test)]` item (J-neutral, §2).

## §0. Frame

**The umbrella's row, verbatim.** "Land the shrinking allowlist over §1.1 / §1.2 (W1–W15, E1–E5). Execute every row
of §1.5 and the hypotheses of §9 on a bound DOM with a dispatcher-entry counter and a positive control. Run the
reader census of §5.3, both directions, with the counting rule of §1, and record the population as BX-2's input.
Land the §6 cells in the form L3 uses for 'passes once fixed' cells that reference the slot. No behaviour change."
Removes nothing; freezes W1–W15, E1–E5. PM 1833 widens the freeze to the compensating readers K1–K8 (§1.3, §4.1).

**Four deliverables, one PR.**

1. *The ratchet* (§4.1, §4.2): a checker in the CI `tools` job, an allowlist in two sections, and its control and
   mutant tests. Section `produce` holds the 24 production lines that W1–W15 and E1–E5 consist of at the base;
   section `read` holds the 16 production marker-read lines, K1–K8's 12 among them (PM 1833). The checker also lints
   the `#[ignore]` form of the red cells (PM 1833).
2. *Executed effects* (§4.3, §4.4): every row of the umbrella's §1.5 and every hypothesis its §9 / §9.1 / §5.3 /
   §7 proposal 1 / §5 "Routed" (c) hands to BX-0, run as a test on a bound DOM, with a dispatcher-entry counter
   and a positive control. The tests assert their controls only; render-side counts are recorded, not asserted.
3. *The reader census* (§4.5): the population of umbrella §5.3, both directions, by the counting rule, committed as
   a TSV that BX-2's memo reads.
4. *The contract cells* (§4.6): the umbrella's §6 cells that are expressible on today's public surface. A cell
   that is red today carries the `#[ignore]` form PM 1833 decided.

**Which routed items bind BX-0.** Of the umbrella's §5 "Routed" rows (a)–(k), only one sentence of (c) binds BX-0:
"Whether layout lays out a replaced element's children today is checked by BX-0's census; if it does, that is a
defect whose receiver is the predicate's memo (BX-3)" (H5, §4.4). (a), (d), (f), (g), (i) and (j) are BX-3's (with
BX-2 and BX-4 for (a)); (b) and (k) are BX-2's; (e) is answered; (h) is BX-3's and the paged-overwrite slot's.
None of them is BX-0's.

**Not in BX-0.** BX-0 implements no box relation, predicate, provenance, node predicate, public-target query or
hoist of fixup. It removes no W-row, no E-row and no compensating reader, and changes no production behaviour. It does not
decide the form of BX-2's single entry, the answer type (L3, PM 1406) or any per-reader rule. It does not
re-classify BX-1's enumeration population (umbrella §9.1 #2: "to be recut for BX-1's memo").

## §1. Census at `2271f123`

### §1.1 Counting rule and how this memo measured it

The rule is the umbrella's §1: a site is production unless it is inside a `#[cfg(test)]` item, inline or out of
line. This memo measured it with a throw-away probe (not the BX-0 checker, which re-derives it in §4.1). The probe
masks comments, strings, raw strings and char literals. A line is test when it lies in the extent of an item carrying
`#[cfg(test)]` or `#[cfg(all(test, …))]`, or in a file reached from such a `mod x;`, transitively and through
`#[path = "…"]`, or in a crate's `tests/`, `benches/` or `examples/` directory. File names decide nothing. `hit_test.rs` is
scanned as production, and its 11 writer-expression lines fall in its `#[cfg(test)]` module, which opens at
`elidex-layout/src/hit_test.rs:277`. That answers umbrella §9's pathspec bullet. Controls, verified 2026-12-13: all
hits in `elidex-layout/src/intrinsic/mod.rs` (18), `elidex-style/src/slot.rs` (40, a `#[cfg(test)] mod slot;` file),
`elidex-style/src/generated_content.rs` (8), `paint_order.rs` (7) and `elidex-render/src/builder/walk.rs` (2)
classify as test, as umbrella §1.4 says. The 15 W-lines classify as production. The first probe run had no
`#[path]` resolution and took 30 lines in four shell `*_tests.rs` files for production. That is the hazard the
checker's mutants pin (§4.2, M-path).

### §1.2 Writers and creators (the ratchet's population)

Writer expression, widened from the umbrella's twelve verbs with the public `&mut self` tree writers of
`elidex-ecs/src/dom` at the base (`insert_fragment_phases` `tree/mutation.rs:99`, `remove_children_reversed` `:283`,
`replace_child_phases` `:393`, `attach_shadow_with_init` `dom/shadow.rs:167`, `clone_subtree`
`dom/tree_clone.rs:102`, `clone_node_shallow` `:151`, `attach_template_contents` `dom/template_owner.rs:39`; the
first three exist since after `ffd3c0c7`). The `admit_*` family of `tree/admission.rs:12-80` validates and
invalidates projections and links nothing, so it is not a writer. Paths: the five rendering paths of the umbrella's
§1.1 complement run (`crates/layout`, `crates/css`, `crates/core/elidex-render`, `crates/shell`,
`crates/dom/elidex-a11y`), with **no test-file pathspec**:

`git grep -n -E '\.(append_child|insert_before|insert_children_before|insert_fragment_children|insert_fragment_phases|remove_child|remove_children_reversed|replace_child|replace_child_phases|adopt|destroy_entity|despawn_subtree|begin_detached_fragment|finish_detached_fragment|attach_shadow|attach_shadow_with_init|clone_subtree|clone_node_shallow|attach_template_contents)\(' 2271f123 -- crates/layout crates/css crates/core/elidex-render crates/shell crates/dom/elidex-a11y`
→ 1314 lines in 130 files raw. **Production: 15 lines in 4 files**, exactly W1–W15 (verified 2026-12-13, probe of
§1.1). Creators: the umbrella's §1.2 expression over the same paths → 1351 raw, production 5. Four are E1–E4; the
fifth is `vello_backend.rs:159` `create_texture`, dropped as the umbrella drops it. Markers: 4 production writes.
Content: `git grep -n -E 'insert_one\([^,]*, *TextContent|set_text_data\(|replace_text_data\(' 2271f123 -- <the five paths>` → 4 raw, 1
production (E5).

| Row | Site at `2271f123` (umbrella's line at `ffd3c0c7`) | Ratchet kind |
|---|---|---|
| W1, W2 | `elidex-layout/src/layout/anonymous_table.rs:106` `insert_before`, `:108` `remove_child` (unchanged) | write |
| W3, W4, W5 | `anonymous_table.rs:157`, `:166` `insert_before`; `:171` `append_child` (`:156`, `:165`, `:170`) | write |
| W6, W7 | `elidex-layout-table/src/grid.rs:232`, `:243` `append_child` (`:236`, `:247`) | write |
| W8, W9, W10 | `grid.rs:433`, `:479` `append_child`; `:488` `remove_child` (unchanged) | write |
| W11 | `elidex-layout-table/src/lib.rs:363` `append_child` (`:368`) | write |
| W12 | `elidex-style/src/pseudo.rs:17` `destroy_entity` (`:18`) | write |
| W13, W14, W15 | `pseudo.rs:81` `insert_before`; `:83`, `:87` `append_child` (`:78`, `:80`, `:84`) | write |
| E1 | `anonymous_table.rs:162` `create_element_with_owner` + `:165` `AnonymousTableMarker` (`:161` + `:164`) | create, mark |
| E2, E3 | `grid.rs:431` + `:432`; `:477` + `:478` (unchanged) | create, mark |
| E4 | `pseudo.rs:72` `create_text_with_owner` + `:74` `PseudoElementMarker` (`:69` + `:71`) | create, mark |
| E5 | `elidex-style/src/generated_content.rs:161` `insert_one(entity, TextContent(text.into()))` (`:172`) | content |

24 lines, 20 IDs. W14 and W15 have the same text (`let _ = dom.append_child(entity, pe_entity);`), so the ratchet
compares a multiset (§4.1).

### §1.3 Compensating readers (umbrella §1.3) — 12 lines at the base, frozen by PM 1833

`git grep -n -E 'AnonymousTableMarker|PseudoElementMarker' 2271f123 -- 'crates/**/src/**'` → 82 raw, 36 production
(declarations, re-exports, producer lines and doc text among them). The compensating readers (verified 2026-12-13)
are below. Their IDs are the umbrella's §1.3 IDs and are also the `read` section's IDs (§4.1). Each line reads
`PseudoElementMarker`; none reads `AnonymousTableMarker`, as umbrella §1.3 says for the DOM layer (:134).

| ID | Site at `2271f123` | Lines | Deleting slice, and why |
|---|---|---|---|
| K1 | `elidex-ecs/src/dom/tree/mutation.rs:225` | 1 | BX-3: in its Removes column |
| K2 | `elidex-ecs/src/dom/slot/mod.rs:60`, `:254`, `:294` | 3 | BX-3: in its Removes column |
| K3 | `elidex-ecs/src/dom/slot/mutation.rs:156`, `:207` | 2 | BX-3: in its Removes column |
| K4 | `elidex-ecs/src/dom/text_data.rs:20`, `EcsDom::child_text_content`'s walk (**moved**: `elidex-dom-api/src/char_data/document_props.rs:257` at `78c34407`; moved by #948 `87e08848`) | 1 | BX-3: in its Removes column; the move does not change the producer |
| K5 | `elidex-style/src/walk.rs:75` | 1 | BX-3: in its Removes column |
| K6 | `elidex-layout-block/src/inline/collect.rs:293`, `elidex-render/src/builder/inline.rs:205` | 2 | BX-3. Not named in its Removes column: umbrella §1.3 says these readers "move to the provenance of §4", and BX-3's row moves inline collection and inline paint onto provenance and removes `PseudoElementMarker`, so neither line survives BX-3 |
| K7 | `elidex-ecs/src/dom/slot/evidence.rs:150` | 1 | BX-3: in its Removes column |
| K8 (**new**) | `elidex-form/src/select/mod.rs:390` (`html_aware_text`, the option-text walk; added by #948 `87e08848`, found with `git log -G'PseudoElementMarker' 78c34407..2271f123 -- crates`) | 1 | BX-3. Not in the column, which predates it: by umbrella §1.3's rule ("each is deleted by the slice that removes its producer") and BX-3's removal of `PseudoElementMarker` |

All twelve lines go with BX-3; BX-4 deletes no K row. BX-3's Removes column names "K1–K5 and K7"; its memo reads
that as K1–K8, and so does any revision of the column. The `read` section's other four rows are producer-side reads
(§4.1); two of them are BX-4's.

### §1.4 Reader census (umbrella §5.3) — raw and production

The umbrella's expression and pathspec reproduce its count at `78c34407`: 109 lines (control). At the base the same
command gives 107. Widened against the navigation API at the base, with the names the umbrella's list lacks:
`index_in_parent`, `next_exposed_sibling`, `prev_exposed_sibling`, `first_child_with_tag`, `is_connected`,
`tree_order_cmp`, `is_light_tree_ancestor_or_self`, `is_host_including_ancestor_or_self`,
`for_each_shadow_inclusive_descendant`, `for_each_uncapped_shadow_inclusive`, `find_by_id`, `shadow_host`,
`get_shadow_root`, `assigned_nodes`, `assigned_nodes_exclusive`, `current_assigned_slot`, `slot_expansion`,
`visit_flattened_slot`, `scoped_slot_members`, `slot_for`, `prepare_flat_tree_parent` and `in_document_flat_tree`.
Run over the five paths without a test-file pathspec, the widened expression gives 414 raw lines in 89 files and
**111 production lines in 43 files** (verified 2026-12-13, probe of §1.1). Not widened, by reason:
- the node classifiers (`node_kind`, `is_element`, `is_shadow_root`, `has_tag`, …): they are no relation;
- `query_by_tag` and `root_entities`: whole-World enumerations, BX-1's population;
- the writers and `*_fixture` helpers;
- `for_each_clone_created`: a clone-event walk.

`compatibility_children` and `ComposedTraversal` have no definition at the base (`git grep -n -P 'fn
compatibility_children|ComposedTraversal' 2271f123 -- crates`: 0 lines). Control: `composed_children_flat` is
defined at `elidex-layout-block/src/helpers.rs:360`.

The widening adds 10 production lines, each read 2026-12-13:
- `elidex-render/src/builder/walk.rs:607` and `elidex-layout/src/hit_test.rs:241` (`tree_order_cmp`, sorting a paint
  / hit layer);
- `elidex-style/src/walk.rs:362` (`slot_expansion`), `:431` (`get_shadow_root`);
- `elidex-shell/src/animation.rs:492`, `:495` (`current_assigned_slot`, `shadow_host`);
- `animation/frame.rs:35`, `:131` (`index_in_parent`, `is_connected`);
- `content/iframe/lifecycle.rs:426` (`for_each_uncapped_shadow_inclusive`);
- `content/scroll.rs:261` (`find_by_id`).

By crate (production lines): `elidex-style` 19, `elidex-layout` 16, `elidex-layout-block` 22, `elidex-layout-table`
12, `elidex-layout-flex` / `-grid` / `-multicol` 2 each, `elidex-render` 9, `elidex-a11y` 5, `elidex-shell` 17,
`elidex-navigation` 5.

By accessor (name matches, 112 over the 111 lines):
- child direction, 82: `composed_children` 21, `composed_children_flat` 15, `get_first_child` 8, `children_iter` 7,
  `flatten_contents` 6, `get_next_sibling` 5, `checked_composed_children` 4, `first_element_child` 4, `children` 4,
  `checked_physical_children` 2, and one each of `checked_structural_children`, `slot_expansion`, `get_shadow_root`,
  `traverse_descendants`, `for_each_uncapped_shadow_inclusive`, `find_by_id`;
- parent direction, 28: `get_parent` 24, and one each of `current_assigned_slot`, `shadow_host`, `index_in_parent`,
  `is_connected`;
- sibling order, 2: `tree_order_cmp`.

The umbrella's "five helpers" figure (39 at `ffd3c0c7`) is not comparable one to one, because two of the five no
longer exist. At the base the remaining three have 42 production calls (`composed_children` 21,
`composed_children_flat` 15, `flatten_contents` 6). This tally is by name; the per-line classification is §4.5's.

### §1.5 Deltas against the umbrella's §1 (`ffd3c0c7`) and §5.3 (`78c34407`)

| Population | Umbrella | Base `2271f123` | Delta |
|---|---|---|---|
| Production tree writes | 15 lines, 4 files (verified 2026-12-03, umbrella §1.1) | 15 lines, 4 files (widened verbs, five paths; verified 2026-12-13) | none; 9 of 15 lines drifted (§1.2 table) |
| Writer expression, umbrella form (`':!*test*'`, three paths), raw | 900 lines without the exclusion | 105 with it, 1135 without | raw only |
| Creator expression, umbrella form, raw | 212 lines | 223 lines | +11 raw; production 4 → 4 |
| Marker writes / content write | 4 / 1 | 4 / 1 | lines only |
| Compensating readers | 11 at `78c34407` (9 at `ffd3c0c7`) | 12 | K8 new; K4 moved into `elidex-ecs` (both #948) |
| Reader census, umbrella form, raw | 109 lines, 43 files (verified 2026-12-06, umbrella §5.3) | 107 lines (verified 2026-12-13) | −2 raw |
| Reader census, widened, production | not classified | 111 lines, 43 files (verified 2026-12-13) | first classification (§4.5) |
| Five helpers, production | 39 | 3 helpers left, 42 calls | not comparable |
| `elidex-ecs/src/dom/tree/mutation.rs` size | 1005 lines | 753 lines | below 1000; umbrella §5 file-size rule no longer fires there |

## §2. Coupled invariants

Six invariants hold at once in BX-0. Their 15 pairs are tabled below.

- **J-pop** — the ratchet's population is defined by property: production lines, by the counting rule, in the five
  rendering paths, that match the writer, creator, marker or content expressions (section `produce`), and in
  `crates/**/src/**`, that match the marker-read expression (section `read`, §4.1). It is not defined by file names.
- **J-shrink** — the allowlist only shrinks. Every row carries an ID of the frozen set {W1…W15, E1…E5, K1…K8}. In
  each section the live multiset equals the allowlist's, in both directions. There is no command that appends rows.
- **J-neutral** — BX-0 adds no production line. The same counting rule, applied to BX-0's diff, finds every added
  `.rs` line in a test item.
- **J-measure** — an execution of a §1.5 row or a hypothesis asserts only its positive control and the facts that keep
  the measurement meaningful (the producer ran; the observer was live). The render-side count is recorded, never
  asserted, so no test pins today's wrong value (umbrella §6 first sentence).
- **J-cell** — a §6 cell asserts the observable the umbrella's §6 requires, never today's value. A cell that is red
  today carries the `#[ignore]` form of §4.6 (PM 1833); a cell that is green today runs as a regression test.
- **J-regime** — every execution names its dispatcher regime (§4.3). An effect that needs a dispatcher, measured with
  none installed, is no evidence of its absence.

| Pair | Joint obligation |
|---|---|
| J-pop × J-shrink | The allowlist is keyed by content (path, normalised text), so a moved line does not churn it and an edited line forces a row change. Because the population is defined by property, a producer slice that renames a file or moves a write into a test helper still fails the check unless the write leaves production. |
| J-pop × J-neutral | The checker that classifies the tree is also the one that shows BX-0's own diff adds no production line (§5, A-3). One classifier, two uses: a defect in it shows in both. |
| J-pop × J-measure | The executed effects use the producers J-pop names (fixtures that run W1–W11 in layout, W12–W15 / E4 / E5 in style). A fixture that reached no W-row would measure nothing; each execution asserts that its producer ran. |
| J-pop × J-cell | The cells' fixtures are the umbrella's, which exercise the same W/E rows. When a producer slice deletes its rows, its cells' form changes in the same commit (§4.6). |
| J-pop × J-regime | Whether a W-row runs does not depend on the regime; what it triggers does. The ratchet counts sites, not effects, so it needs no regime. |
| J-shrink × J-neutral | Landing the allowlist is a test-tooling change, so it has no production effect. Deleting a row is legal only in the commit that deletes the producer line. |
| J-shrink × J-measure | A measurement never adds an allowlist row. Its fixture calls the producers through the pipeline, not by a new production call. |
| J-shrink × J-cell | A cell turns from "passes once fixed" to running in the same commit in which its slice deletes its W/E rows. The ratchet and the cell change together, or the PR is red on one of them. |
| J-shrink × J-regime | none: the ratchet is static. Stated so that a reader does not look for one. |
| J-neutral × J-measure | The counter and the fixtures live in a `#[cfg(test)]` module; the counter wraps the bound VM's dispatcher through the existing public take / set API (`EcsDom::take_mutation_dispatcher`, `EcsDom::set_mutation_dispatcher`, `elidex-ecs/src/dom/mod.rs:260`, `:235`) and adds no production hook. |
| J-neutral × J-cell | Cells use public surfaces only (script, DOM API, display list, hit result, accessibility tree, geometry seam). A cell that needs a type no slice has landed is not written now (group C, §4.6). |
| J-neutral × J-regime | The bound regime uses the test bracket the shell's tests already use (`runtime.with_bound`, `elidex-shell/src/animation/frame_tests.rs:607`), not a production entry point. |
| J-measure × J-cell | A row's measurement and its §6 cell are separate tests. The measurement records what happens today; the cell states what must hold. A cell never reads the measurement's number. |
| J-measure × J-regime | Each row is measured in both regimes, with one positive control per regime. The control shows the observer is live in that regime: a script edit made inside the bracket produces the effect. |
| J-cell × J-regime | A cell that needs a dispatcher (C-range, C-ce, C-iter, C-mo) runs in the bound regime. In the frame regime it would pass vacuously if no dispatcher is installed. |

## §3. Spec coverage map

BX-0's own tests rest on the following steps: what a tree write triggers, and the controls that show each observer is
live. The §6 cells keep the umbrella's §3 rows; BX-0 adds no row for them.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.2.3 Mutation algorithms | insert, steps 5, 7.4–7.7 | live range offsets; named slot assignment; slot change; connected reactions | M1, M6, M7, M3 (§4.3), controls by script insert | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | remove, steps 3–4, 8–14, 16 | live range pre-remove; NodeIterator pre-remove; slot reassignment; disconnected reactions; removing steps; tree mutation record | M1, M2, M7, M3, M5, M9 (§4.3) | ✓ | yes |
| WHATWG DOM §4.3.2 Queuing a mutation record | queue a tree mutation record | childList record per insert / remove | M9, H2; control: script edit yields ≥ 1 record | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | live range pre-remove steps | boundary in the removed node / after it | M1 | ✓ | yes |
| WHATWG DOM §6.1 Interface NodeIterator | NodeIterator pre-remove steps | reference inside the removed node | M2 | ✓ | yes |
| WHATWG HTML §4.13.7 Custom element reactions | enqueue a custom element callback reaction | connectedCallback; disconnectedCallback | M3 | ✓ | yes |
| WHATWG HTML §2.1.4 DOM trees | removing steps for the HTML Standard, step 2 | focused area is the removed node | M5 | ✓ | yes |

**Breadth**: K = 2 specs, M = 7 entries (verified 2026-12-13 by `preflight.py`). **Split decision**: single PR. BX-0 is a terminal slice of the umbrella's
split, and the umbrella's §3 carries the program's breadth. Number ↔ title pairs were looked up 2026-12-13 with
`.claude/tools/webref heading dom 4.2.3 / 4.3.2 / 5.6 / 6.1` and `heading html 4.13.7 / 2.1.4`. Step numbers come
from `body dom concept-node-insert`, `body dom concept-node-remove` and `body html dom-trees`.

### §3.1 User-input touch audit

BX-0 adds no production code, so no author input reaches anything new. Author-controlled inputs reach its tests as
fixtures only: `display`, `content`, `slot` and the table markup that drives W1–W15. Adjacent pre-existing surface
that its executions **observe** without changing it: `Node.parentNode`, `childNodes`, `textContent`,
`Text.wholeText` (H7), `matches(':empty')`, `Range`, `NodeIterator`, `MutationObserver`, custom element reactions,
`document.activeElement`, the hit entity and the accessibility tree / name. Exposure changes: none.

## §4. Design

### §4.1 The ratchet

**Where it lives: the `tools` job.** The rule is the job-boundary comment of `.github/workflows/ci.yml:257-265`,
read at `2271f123`: "A check that needs a language runtime (one whose result depends on the runtime's version:
python3, node, ...) belongs to the job that declares one. A Python check enters here as a tracked `test_*.py`". The
counting rule needs the extent of `#[cfg(test)]` items in Rust source. That takes a lexer for strings, raw strings,
char literals versus lifetimes, nested block comments and `#[path]` module resolution. Done in the runner's shell
and POSIX utilities alone (`trip-wires`, `ci.yml:259-260`), it would be a brace counter that a `"{"` in a string
breaks, the error class §1.1's first probe run showed. The precedent for a shrink-only ratchet in that job is
`.claude/tools/ecs_mission_ratchet.py` with `ecs-mission-allowlist.tsv` and `test_ecs_mission_ratchet.py`
(`ci.yml:320`). The `tools` job is ungated, so an edit to the allowlist alone still runs it (`ci.yml:247-252`).
`scripts/python-suites.sh:27` finds the member by `git ls-files ':(glob)**/test_*.py'`, so no list changes.

**Files (all NEW).**
- `.claude/tools/render_constructs_ratchet.py`: the checker, a module with a `main`. The
  `test_render_constructs_ratchet.py` member below calls it, through the wrapper contract of
  `scripts/python-suites.sh`'s header (`:192-197`).
- `.claude/tools/render-constructs-allowlist.tsv`.
- `.claude/tools/test_render_constructs_ratchet.py`.

**Population (J-pop).** Two sections, each defined by property.
- `produce`: the five paths of §1.2, fixed in the checker, and the four expressions of §1.2: writer (19 verbs),
  creator, marker (`AnonymousTableMarker` / `PseudoElementMarker` inside `insert` / `insert_one`) and content
  (`TextContent(` inside `insert_one`, `set_text_data(`, `replace_text_data(`).
- `read` (PM 1833): `crates/**/src/**`, because K1–K5, K7 and K8 sit outside the rendering paths, and the
  marker-read expression
  `(get|satisfies|has)::<&?\s*((crate|elidex_ecs)::)?(PseudoElementMarker|AnonymousTableMarker)>` or
  `With<&?…Marker>`. At `2271f123` it gives 48 raw lines and 16 production lines (verified 2026-12-13 by
  `git grep`, the hits outside `tests/` directories and `tests.rs` files each read at their line): the 12 of
  K1–K8 and four producer-side reads, `elidex-style/src/pseudo.rs:17` (W12's own line, the marker test before its
  `destroy_entity`), `generated_content.rs:159` (the marker test before E5, which BX-3's Removes column names),
  `elidex-layout-table/src/grid.rs:411` (in `find_or_create_anonymous`, E2's creator) and `:449` (in
  `collect_anonymous_pool`, which feeds E3's `take_or_create_anonymous`). The four are not compensating readers:
  they belong to producers already frozen. They carry their producer's ID (W12, E5, E2, E3) with kind `read`, so
  they add no ID, and they go with their producer. Leaving them out by path would define the section by file, not
  by property.

Classification follows §1.1's rule in both sections, with these conservative choices:
- `#[cfg(any(test, …))]` and `#[cfg(not(test))]` items are production. The hazardous direction for a ratchet is
  taking a production write for a test, so an unrecognised `cfg` form counts as production.
- A `mod x;` that resolves to no tracked file is an error (exit 2), not a skip.

Comment-only lines are dropped, as in `layout-box-reader-trip-wire.sh`'s `strip_comments`.

**Allowlist format.** It follows the ECS-mission precedent, a header of `#` lines and TAB-separated rows:
`section id kind path normalised_text`. `section` ∈ {`produce`, `read`}; `id` ∈ the frozen set; `kind` ∈ {`write`,
`create`, `mark`, `content`} in `produce` and `read` in `read`; `normalised_text` is the line with whitespace runs
collapsed. There are 40 rows at the base: 24 in `produce` (§1.2 table; E1–E4 have one `create` and one `mark` row
each; W14 and W15 have equal text) and 16 in `read` (§1.3 table's 12 and the four producer-side reads; K2's
`:254` and `:294` have equal text, which the multiset allows). The header says: edited by hand only to delete
rows; a deletion lands in the commit that deletes or rewrites the line; BX-5 empties the file. Freezing K1–K8 widens
the umbrella's ruling, whose ratchet covers W1–W15 and E1–E5 only (umbrella §5 BX-0 row), by PM 1833. It is the
umbrella's mechanism on a second population: #948 added K8 and moved K4 after the umbrella's census, and no check
caught either.

**Check (both directions, J-shrink).** It exits 0 only when all five hold:
1. In each section, the live multiset of (kind, path, normalised_text) equals the allowlist's.
   - A live line without a row fails, naming file:line and the umbrella's §0 exit criterion: "new render-phase
     tree write / creation" in `produce`, "new compensating reader of a render-only marker" in `read`.
   - A row without a live line fails as "stale row: delete it in this commit", naming the row's ID.
2. Every `id` is in `FROZEN` (NEW), a map from each of the 28 IDs to its section, kinds and row count at the base.
3. No ID has more rows of a kind than `FROZEN` gives it. This replaces a uniqueness rule, which K2, K3 and K6 (several
   lines under one ID) and W14 / W15 (equal text under two IDs) would break.
4. The population's paths exist.
5. The cell lint below finds nothing.

**Cell lint (PM 1833).** Over the same tree and the same classifier, every `#[ignore = "…"]` whose reason begins
with `#11-render-constructs-in-dom-tree` must read `#11-render-constructs-in-dom-tree <cell>: passes once <slice>
lands`, where `<cell>` is a name in the first column of umbrella §6's table and `<slice>` is one of BX-1…BX-5. The
cell names are read from the umbrella at run time, rows beginning `| C-` between its `## §6.` and `## §7.`
headings (49 names at `b0a270cd`), so a revision of §6 needs no checker change. A malformed reason, an unknown cell
or a slice outside BX-1…BX-5 is a finding. An `#[ignore]` naming another slot is outside the lint.

Exit 1 means findings. Exit 2 means it could not scan (a parse error, an unresolved `mod`, or no cell row found in
umbrella §6). That is the same
"2 = unscanned, not clean" convention as `plan-memo-umbrella-check.py`.

**How producer slices delete rows.** BX-3 deletes, in `produce`, W12–W15, E4 and E5 (seven rows, counting E4's two;
rev 1 said eleven, a miscount) and, in `read`, K1–K8 and the W12 and E5 reads (fourteen rows): 21 in all. BX-4
deletes, in `produce`, W1–W11 and E1–E3 (seventeen rows) and, in `read`, the E2 and E3 reads (two rows): 19 in all.
21 + 19 = 40. BX-2 deletes none: it moves the invocation of W1–W11, not the lines. If BX-2's hoist moves a
W-line to another file, the row's path changes in the same commit. That is a path edit of an existing row, not an
addition, so the test pins that the ID and text stay equal (T-move, §4.2). BX-5 lands the file empty. The umbrella's
"empty and absolute" is BX-5's, and `FROZEN_IDS` goes with it.

**What it cannot see**, stated so that nobody claims more for it (the bound pattern of
`layout-box-reader-trip-wire.sh:12-46`):
- a writer reached through an alias (`use … as`, a function pointer, a trait method on a wrapper);
- a macro that expands to a writer without its token;
- a write made through `world_mut()` on `TreeRelation` directly. That is a type-level hole, and the slot
  `#11-ecs-component-write-capability` (X32) owns it, as umbrella §4 "Structural enforcement" says.

The checker reports, as information, the production lines of the population's paths that name `TreeRelation`.
BX-0 records that count at its head.

### §4.2 The checker's tests (`test_render_constructs_ratchet.py`, NEW)

The fixtures are scratch git repositories built in a tempfile directory, as `test_webref_generic_core_trip_wire.py`
does (`ci.yml:315-317`). They bind no fixed path and start no network (the offline regime of `python-suites.sh`).

*Controls* (each must classify as stated):
- C-prod: `dom.append_child(a, b)` in the scratch fixture repository's `crates/layout/x/src/lib.rs` (NEW) → live, production.
- C-inline: the same line inside `#[cfg(test)] mod t { … }` → test.
- C-outline: the same line in a file reached from `#[cfg(test)] mod t;` → test.
- C-path: the same line in a file reached through `#[cfg(test)] #[path = "../t_tests.rs"] mod t;` → test.
- C-dir: the same line in the fixture repository's `crates/layout/x/tests/a.rs` (NEW) → test.
- C-name: the same line in a production file named `hit_test.rs`, and in an undeclared `a_tests.rs` → production
  (no file-name rule).
- C-any: inside `#[cfg(any(test, feature = "x"))]` → production.
- C-lex: braces inside `"{"`, `r#"}"#`, `'{'`, a nested `/* { */` and a lifetime `'a` do not move an extent.
- C-verb: one fixture line per verb and per creator / marker / content form → each is live.
- C-read: `dom.world().get::<&PseudoElementMarker>(c)` and `get::<&crate::AnonymousTableMarker>` in the fixture
  repository's `crates/core/x/src/lib.rs` (NEW), outside the five paths → live in `read`, absent from `produce`.
- C-repo: on the repository at HEAD, exit 0; `produce` equals its 24 rows and `read` its 16; known contents are
  present in each (W1's `dom.insert_before(parent, c, anon)`, E5's `TextContent(text.into())`, K8's
  `PseudoElementMarker` line in `elidex-form/src/select/mod.rs`).
- C-cell: `#[ignore = "#11-render-constructs-in-dom-tree C-gen: passes once BX-3 lands"]` against a fixture
  umbrella whose §6 table has a `| C-gen |` row → no finding. An `#[ignore = "measure"]` → outside the lint.
- C-cell-repo: on the repository at HEAD, the cell names read from the real umbrella are 49 and include C-title and
  C-anim-sample-none once each.
- T-move: a row whose path changed together with its live line → exit 0, in each section. A row whose text
  changed → exit 1.

*Mutants* (each must turn a named control red). The tests monkeypatch the module's functions, as
`test_ecs_mission_ratchet.py` does with `mock`:
- M-extent: treat every `#[cfg(test)]` as a no-op → C-inline, C-outline and C-repo go red (30 + hundreds of
  test hits become live).
- M-path: ignore `#[path]` → C-path goes red. This is the probe's own first error (§1.1).
- M-name: exclude files by `*test*` → C-name goes red.
- M-any: treat `any(test, …)` as test → C-any goes red.
- M-verb: drop each verb from the expression in turn → its C-verb case goes red.
- M-stale: add a row → stale finding. M-new: delete a row → new-write finding. Each runs once per section (a
  `produce` row and a `read` row), so both sections are checked in both directions.
- M-section: move a K row into `produce` → a new-reader finding in `read` and a stale finding in `produce`.
- M-frozen: add `W16`, then `K9` → frozen-ID finding. M-count: add a fourth K2 row with K2's `:254` text → a
  count finding (rule 3) beside the stale finding; with rule 3 removed, only the stale finding remains.
- M-read-scope: restrict `read` to the five paths → C-read and C-repo go red (K1–K5, K7 and K8 are outside them).
- M-cell: three fixtures, each a finding: an unknown cell (`C-nope`), a slice outside the range (`BX-6`), and a
  reason without `passes once` (`#11-render-constructs-in-dom-tree C-gen`). Dropping the cell-name check turns the
  first green; the test asserts it is red.
- M-exit2: an unresolved `mod` → exit 2, not 0. A fixture umbrella with no `| C-` row in §6 → exit 2, not 0.

### §4.3 Executed effects of umbrella §1.5

**Harness** (`crates/shell/elidex-shell/src/render_constructs_effects_tests.rs` (NEW), declared
`#[cfg(test)] mod render_constructs_effects_tests;` in `elidex-shell/src/lib.rs`, 748 lines at the base).
`elidex-shell` is the one crate that holds the pipeline (`build_pipeline_interactive`, `pipeline.rs:566`),
`re_render` (`lib.rs:601`), the hit boundary (`PipelineResult::hit_test`, `lib.rs:282`), script (`eval_script`,
`lib.rs:323`) and `elidex-a11y` (`Cargo.toml:35`).

- `EntryCounter` (NEW, test-only) implements `MutationDispatcher` (`elidex-ecs/src/dom/mutation_event.rs:451`). It
  counts each `dispatch` by event variant and forwards to the dispatcher it wraps. Installing it: inside a bind
  bracket, `take_mutation_dispatcher` returns the VM's `ConsumerDispatcher` (installed by `Vm::bind`,
  `elidex-js/src/vm/vm_api.rs:325`). The test wraps it and puts it back with `set_mutation_dispatcher`. Unbind clears
  the slot (`vm/lifecycle.rs:37`), so the wrapper does not outlive the bracket. The precedent is `CountHook` in
  `elidex-ecs/src/dom/tests/dispatch_guard.rs:18`.
- **Regimes (J-regime).** The dispatcher exists only inside a bind bracket. It is installed at `Vm::bind` and cleared
  at unbind; `PipelineResult::eval_script` binds per call (`lib.rs:323-328`).
  - *R-frame* runs the pass as production runs it, `re_render` outside any bracket, and records whether a dispatcher
    is installed when the pass starts. Today it predicts none (H-bound, §4.4).
  - *R-bound* runs the style pass and `layout_tree` (`elidex-layout/src/layout/mod.rs:417`) on `ctx.dom` inside
    `runtime.with_bound` (the bracket the shell's tests use, `animation/frame_tests.rs:607`), with `EntryCounter`
    installed. That is the reach umbrella §5.1's X01 row names: once a script read forces layout, every W-row runs
    inside a script task.
- **Fixtures.** (T) a block with an orphan cell, and a table with direct cells, which run W1–W11 and E1–E3 in layout.
  (G) `p::before { content: "x" }` with and without a child, which runs W12–W15, E4 and E5 in the style pass. Each
  execution first asserts that its producer ran: a wrapper `tr` / `table` exists under the author parent, or `p`
  has a marked child.
- **Positive control.** The same tree operation done by script inside the bracket: append the orphan cell under a
  new `tr`, or insert a Text before `p`'s first child. It must produce the effect in the same regime.

| # | Umbrella §1.5 row | Observer set up before the pass | Measured (recorded) | Control asserted |
|---|---|---|---|---|
| M0 | dispatcher entries (the "needs a dispatcher" column) | `EntryCounter` | entries per variant during the pass | script edit → ≥ 1 entry |
| M1 | live range boundaries | a Range at (table, 1) around the wrapped cells; a Range at (`p`, 1) | boundary before / after | script insert before the boundary → offset + 1 |
| M2 | NodeIterator reference | iterator whose reference is a wrapped cell | reference and pointer flag before / after | script removal of the reference's parent → reference moves |
| M3 | custom element reactions | connected custom element inside the orphan cell, logging | reactions enqueued by the pass | script move → one disconnected + one connected |
| M4 | `<base>`, form-control, handler-attribute and canvas consumers | `<input>` and `<base href>` inside the wrapped run; an `onclick` attribute | consumer-visible state before / after (`FormControlState` present, document base URL, handler processed) | script move of the same nodes → the consumer's state changes |
| M5 | focus cleared without a dispatcher | focused `input` inside the orphan cell | `document.activeElement` before / after | script removal of the focused input → focus reset (HTML §2.1.4 step 2) |
| M6 | `inclusive_descendants_version` on both parents | versions of the author parent and the wrapper | advances during the pass | script edit → advance |
| M7 | slot re-derivation; a slotted light child moved under a wrapper | host with a `display: table-cell` light child assigned to a slot | `assignedNodes()`, the child's DOM parent, slot-change signals | script move of the child → assignment changes |
| M8 | UA summary-slot evaluation | `details` / `summary` inside the run | summary-slot evaluations (`summary_evaluations_fixture`) | script insert of a `summary` → evaluation |
| M9 | MutationObserver records: none | subtree observer over the table and over `p` | records after a microtask checkpoint | script edit → ≥ 1 record |

Each row runs in both regimes, on both fixtures where the row applies (M4 and M8 on (T); M1 and M6 on both). The
test prints one line per (row, regime, fixture): `BX0 <row> <regime> <fixture> <count>`. The umbrella's static
reading is the hypothesis, not the assertion:
- M1–M4 and M0 > 0 under R-bound, and 0 under R-frame if H-bound holds;
- M5–M8 > 0 in both regimes;
- M9 = 0 in both regimes.

### §4.4 Hypotheses handed to BX-0, as executed tests (same file)

| # | Source in the umbrella | Test | Recorded | Control asserted |
|---|---|---|---|---|
| H-bound | §1.5 "Needs a dispatcher" column (this memo's reading of `vm_api.rs:325`, `lifecycle.rs:37`, `lib.rs:323-328`) | at the start of a production `re_render`, is a dispatcher installed? | yes / no | inside an `eval_script` bracket: yes |
| H2 | §9 "The MutationObserver record path was not traced" | M9, with the observer registered by script and records read after the checkpoint | records from the pass | script edit → records |
| H3 | §5.3 "Hit results" last sentence; §9.1 #3 | `PipelineResult::hit_test` at a point inside generated text and inside an anonymous cell's padding | whether the hit entity carries `PseudoElementMarker` / `AnonymousTableMarker`; the hover chain's first entity | a point in author text → its Text / element |
| H4 | §9.1 #6 (the C-version base reading) | version before / after `re_render` on (G), twice with no DOM change; the content state's `last_render_dom_version` comparison (`content/event_loop.rs:445`) | advances per pass; whether the next tick compares equal | a script edit → the comparison is unequal |
| H5 | §5 "Routed" (c): "Whether layout lays out a replaced element's children today" | `<img>`, `<input>` and `<video>`, each given a child element by script, then laid out | whether the child holds `LayoutBox` or a fragment (geometry seam) | the same child under a `div` → laid out |
| H6 | §7 proposal 1 facets | (i) W2's pool: after a run is removed and the table is laid out again, a parentless wrapper element exists, and whether `root_entities()` yields it; (ii) `cell.parentNode.tagName` after layout of (T); (iii) `p.matches(':empty')` after a style pass on (G); (iv) the accessibility tree has a `TextRun` "x" under `p`, and the name of `<span role=button>` with `::before` "x" / `::after` "z" around "y" | each value | (ii) / (iii) before any pass; (iv) a real child "x" |
| H7 | §3.1 adjacent surface (PM 12-12: `Text.wholeText` is in the list) | `<p>y</p>` with `p::before { content: "x" }`; `p.lastChild.wholeText` before and after a style pass (`GetWholeText`, `elidex-dom-api/src/char_data/char_data_handlers.rs:58`) | the string | two author Text siblings → joined |

**Disposition of results (acceptance A-4, §5).** A result that agrees with the umbrella's reading is recorded in
§8 of this memo, added in the BX-0 PR at its head. A result that contradicts the reading is also recorded there,
and the PR body names it for the PM:
- a §1.5 row absent under R-bound;
- MutationObserver records from the pass;
- a hit entity that is not render-only;
- H5 positive, which is a defect whose receiver is the predicate's memo (BX-3), as routed (c) says.

BX-0 changes no slice in response. The receiver of each contradiction is the umbrella's owner of the row it
contradicts.

### §4.5 The reader census for BX-2, both directions

**Directions.** The umbrella's §5.3 defines the population as every production read, in a rendering crate, of the
child direction or the parent direction of the tree. BX-0 runs both:
- *child direction*: children, siblings, first / last child, composed / flat children, descendant walks;
- *parent direction*: parent, flat / assigned parent, host, ancestor and root walks, connectedness, index in parent.

`tree_order_cmp` is a third class, order, kept apart because it answers neither direction alone.

**Procedure.**
1. The checker's classifier runs over the widened expression of §1.4 and the five paths. Its `--reader-census`
   mode (NEW) writes `docs/audits/2026-12-render-constructs-reader-census.tsv` (NEW). The precedent for an audit
   record beside a gate is `docs/audits/2026-07-layoutbox-reader-inventory.md`.
2. One row per production line, with the columns `path`, `line`, `accessor`, `direction` (child / parent / order),
   `crate`, `family` (layout / paint / hit / style / a11y / shell) and `known_member`. The last column holds the
   umbrella's §5.3 known-member class (raw child, "is root", membership / ancestor walk, five-helper,
   accessibility, hit-result consumer), or `-`.
3. The header records the base sha, the command and the counts (111 at `2271f123`, §1.4).

**What BX-0 does not do.** It does not judge "moves onto the entry" against "stays DOM-keyed": that is BX-2's memo's
(umbrella §5.3). Nor does it apply the two by-rule classes (the style phase; accessibility's document semantics):
BX-2 marks them. The TSV is a measurement at BX-0's head, and BX-2's memo re-runs the mode at its own base
(umbrella §9.1 #5). It is not ratcheted: freezing BX-2's input would make BX-2 edit a file it does not own. PM
1833 froze the K rows only (§4.1).

**Census controls.** The umbrella's 18 known members (§5.3) and `tree.rs:49` and `names.rs:126` each appear once
in the TSV at their base lines. The 10 widening lines of §1.4 appear. No line of a `#[cfg(test)]` item appears;
`hit_test.rs`'s test module is the named case.

### §4.6 The §6 cells

**Which cells BX-0 can write.** Classified by whether the umbrella's required observable is expressible on today's
public surface (script, DOM API, display list, hit result, accessibility tree, geometry seam, entity counts) or
needs a type a slice has not landed. This is a reading of the umbrella's §6 wording; the PR confirms each when it
writes it, and a cell found not expressible moves to group C with its slice as receiver, recorded in §8.

| Group | Cells | BX-0 lands |
|---|---|---|
| A — whole observable expressible today (25) | C-title, C-rows, C-gen, C-range, C-ce, C-mo, C-focus, C-version, C-iter, C-reach-script, C-hit, C-hit-stale, C-host-gen, C-order-res, C-scroll-gen, C-empty-cell, C-root, C-abs-gen, C-a11y-gen, C-a11y-anon, C-a11y-contents, C-a11y-section, C-a11y-labelledby-hidden, C-roots, C-tbl-walk (if `cellpadding`'s presentational padding is read on `main` at BX-0's head; §7) | the whole cell |
| B — part expressible today (13) | C-reach, C-xy, C-slot (DOM parents, public answers, slot facts); C-attr, C-slot-gen, C-fallback-gen, C-counter-nobox, C-none-self (rendered text / display-list parts); C-idem (entity-creation count); C-replaced-gen (accessibility part); C-unassigned-gen (DOM parent); C-teardown (reads with held IDs); C-probe (tree-write part, by `EntryCounter` and version) | the expressible part; the rest is written by the cell's slice |
| C — needs a type no slice has landed (12) | C-cold, C-frag, C-neutral, C-authority, C-none, C-window, C-reprepare, C-copy-writer, C-anim-target, C-anim-sample-none (both rows), C-gcs-pseudo (its read is the slot `#11-get-computed-style-pseudo-element`'s) | nothing; the slice's memo writes it |

**Where.** `crates/shell/elidex-shell/src/render_constructs_cells/` (NEW): `mod.rs` with the umbrella's fixtures as
builders, and one file per owning slice (`bx1.rs`, `bx2.rs`, `bx3.rs`, `bx4.rs`, `bx5.rs`). Each producer slice then
touches its own file, and none of them approaches 1000 lines. A cell owned by two slices (C-hit, C-range, …) has one
test per slice part, in each slice's file. A two-slice cell under one name is the half-and-half state umbrella §5
forbids.

**Form (PM 1833, rev 1's OQ-1 decided as (a)).** Every cell asserts the umbrella's required observable (J-cell),
never today's value. A cell that is green today is a regression test and runs normally; C-a11y-contents and
C-a11y-section are expected green. A cell, or a slice part of a cell, that is red today is the same test carrying
`#[ignore = "#11-render-constructs-in-dom-tree <cell>: passes once <slice> lands"]`, where `<cell>` is its umbrella
§6 name and `<slice>` the slice that makes it pass (BX-1…BX-5). The checker lints the attribute (§4.1, "Cell lint";
its tests §4.2, C-cell and M-cell). The producer slice removes the `#[ignore]` in its cutover commit, the commit
that deletes its W/E/K rows (J-shrink × J-cell). C-mo is BX-0's own (§6 row: "BX-0 (probe), BX-5 (standing)"): its
record half runs now, and its dispatcher-entry half carries the attribute with BX-5.

- *Red-first.* Every landed cell is run once at BX-0's head, ignored ones included (`-- --include-ignored`; the
  precedent is the base run that `tests_insertion_adoption.rs:356-361` records), and its result is recorded in §8.
  An ignored cell must be red there. One found green is green today: the PR removes its `#[ignore]`, runs it as a
  regression test and records that in §8.
- *Why not PM 604's form.* PM 604's form, the cell kept in the slot's record and not as a test
  (`docs/plans/2026-10-eh-attrs-c1-template-owner-document.md:1864-1869`), is the precedent for a receiver with no
  plan; here the cells are already in umbrella §6, so it is not taken.
- *Scope.* The form is limited to this umbrella's cells. Extending it to other programs is a separate decision.
- *Before BX-0* the repository had no `#[ignore]` naming a slot: `git grep -n -P '#\[ignore\s*=\s*"[^"]*#11-'
  2271f123 -- crates` → 0 lines; control: `#[ignore` alone → 14 lines, all in
  `elidex-api-crypto/src/tests/rsa/measure.rs`, the measurement harness. Rev 1's other candidate, the known-defect
  pin (`elidex-js/src/vm/tests/tests_insertion_adoption.rs:506-522`), asserts today's wrong value, which umbrella
  §6 excludes ("No cell pins a value that is wrong today").

## §5. Test plan, acceptance, rollback

**Commands.** All local, at most two concurrent processes:
- `python3 .claude/tools/test_render_constructs_ratchet.py`, then `bash scripts/python-suites.sh` (the `tools` job's script);
- `cargo test -p elidex-shell --all-features render_constructs -- --nocapture --test-threads=2`, whose output is
  copied into §8;
- `cargo test -p elidex-shell --all-features render_constructs_cells -- --include-ignored` (the red-first run, §4.6);
- `mise run ci` before push.

**Acceptance.**
- A-1. The ratchet exits 0 on the head with 40 rows (24 in `produce`, 16 in `read`) and no cell-lint finding.
  Every control and mutant of §4.2 behaves as stated, and the `tools` job is green.
- A-2. Each §4.3 row and §4.4 hypothesis has run in each regime that applies to it, its producer and control
  assertions passed, and its recorded value is in §8 with the head sha.
- A-3 (J-neutral). The checker's classifier, run over `git diff origin/main...HEAD -- '*.rs'`, finds no added line
  outside a test item. Every added `.rs` file is reached only through a `#[cfg(test)]` declaration.
- A-4. Every contradiction of §4.4 is named in the PR body with its receiver; no slice text is changed by BX-0.
- A-5. The TSV of §4.5 exists, its controls pass, and its header carries the head sha.
- A-6. Groups A and B are written; each red cell carries the `#[ignore]` form of §4.6 and passes the cell lint.
  The red-first run's per-cell result (red / green) is in §8, and no cell that carries the attribute was green.

**Rollback.** BX-0 is test tooling and tests: reverting its PR restores the base, with no production state to
migrate. If the ratchet misfires on `main` after landing, revert the checker and its allowlist together. Patching
the allowlist would break J-shrink.

**Breadth and split.** One PR: four deliverables of one row, no production code, and K = 2. If the cells' diff makes
the PR exceed review size, the cells (§4.6) may land as a second PR of the same row. The ratchet and the effects
land first, because the cells' red-first run cites the effects' fixtures.

## §6. Open questions for the PM

None. Rev 1's two were decided by PM 1833: OQ-1 as (a), the `#[ignore]` cell form (§4.6, §4.1 "Cell lint");
OQ-2 as (a), the `read` section freezing K1–K8 (§4.1, §1.3). Every K row's deleting slice is derived from the
umbrella (§1.3 table), so none is left open.

## §7. Not verified in this draft

- Nothing was executed except `git grep`, the probe of §1.1, webref and the umbrella checker (last bullet). Every
  count in §1 is a static measurement at `2271f123`. The §4.3 / §4.4 outcomes are the umbrella's readings and this
  memo's H-bound reading, all hypotheses until the PR runs them.
- The probe of §1.1 is not the checker. Its known limits are no `cfg_attr` handling and inline `mod` with `#[path]`
  not resolved relative to the inline module. The checker's mutants (§4.2) are where those are pinned.
- Group membership in §4.6 is a reading of the umbrella's §6 wording, not a per-API check. C-tbl-walk's group
  depends on whether F-4's `cellpadding` hint is on `main`, which was not read.
- Whether `PipelineResult::eval_script`'s bracket covers an animation frame or the content loop's render was not
  traced beyond `lib.rs:323-328`. H-bound measures it.
- `summary_evaluations_fixture` (M8) is a public fixture in `elidex-ecs`. Its fitness as M8's observer was not read.
- **No mechanical check of this memo's tables.** This memo is not in the family of
  `.claude/tools/plan-memo-umbrella-check.py`: its header ("WHERE THIS RUNS", `:76-81` at `b0a270cd`) says `SCHEMAS`
  matches one document family's exact header rows and any other plan memo exits 2. On this memo it exits 2 with
  `no table matched schema` for `citation`, `stub`, `slice` and `slot` (run 2026-12-13 at `b0a270cd`), which means
  **unscanned, not clean**. The umbrella records the same of itself (§9, `:990-992`), and its §7 row (`:872`)
  routes the gap to the CI / tools lane. That row is this memo's receiver too; until it is closed, plan-review reads
  the rows.

## §8. Results (filled in by the BX-0 PR at its head)

Empty in this draft. The PR adds the head sha, the §4.3 table's recorded values per (row, regime, fixture), the
§4.4 results, the red-first result per §6 cell and the TSV's counts.
