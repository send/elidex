# BX-0 — census ratchet, executed effects, contract cells (per-PR plan-memo)

Revision 8, 2026-12-19: clerical corrections from the implementation of §4.1 and §4.5 and the four MINs of Step 4.5 #5
(record file, W-rows). Revision 7, 2026-12-13: Step 4.5 #4 on `a6eca80c..3a3894d5` (IMP 2 / MIN 5) applied as one rule set (§4.3 "The generic
branch"; §9 V-rows); revision 6: Step 4.5 #3 on `86f68239..a6eca80c` (IMP 3 / MIN 7) applied (§9 U-rows); revision 5: Step 4.5 #2 on `fe606332..86f68239` (IMP 2 / MIN 6) applied by the driver (§9 T-rows); revision 4: the Step 4.5 re-review of `876e5579..fe606332` (IMP 2 / MIN 10) applied, and OQ-1 closed
by PM 1839 (§6); rows S1, S2, S-m1 … S-m10 in §9. Revision 3 applied plan-review R1 on `876e5579` (CRIT 0 / IMP 9 /
MIN 23 / FP 2), one row per finding in §9. Revision 2 recorded PM 1833 (the cell form, §4.6; the K-row freeze, §4.1).
**Tooling tier** (PM 1662, on trial): the ratchet, its name bans and the cell lint are tier (1), because a miss lets
a render-phase tree write or a stale red cell through unseen, so each rule has a control and a mutant. The census mode
(§4.5) is a measurement, not a gate: it has controls and no mutant matrix.
Base `origin/main` `2271f123`; every count and every file:line below is read at that commit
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
The pre-landing baseline follows BF-1 (#1068, `b9cdd3ffb`). It freezes W1–W3, W12–W15, E1, E4 and E5. PM 1833 widens the freeze to the compensating readers K1–K8 (§1.3, §4.1).

**Four deliverables, one PR.**

1. *The ratchet* (§4.1, §4.2): a checker in the CI `tools` job, an allowlist in two sections, and its control and
   mutant tests. Section `produce` holds 12 production lines after BF-1;
   section `read` holds the 16 production marker-read lines, K1–K8's 13 among them (PM 1833). The checker also lints
   the `#[ignore]` form of the red cells (PM 1833).
2. *Executed effects* (§4.3, §4.4): every row of the umbrella's §1.5 and every hypothesis its §9 / record §9.1 / §5.3 /
   §7 proposal 1 / §5 "Routed" (c) hands to BX-0, run as a test on a bound DOM, with a dispatcher-entry counter
   and a positive control. The tests assert their controls only; render-side counts are recorded, not asserted (a
   row with no control: §4.3 "The generic branch").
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
re-classify BX-1's enumeration population (umbrella record §9.1 #2: "to be recut for BX-1's memo").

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
fifth is `vello_backend.rs:159` `create_texture`, which the umbrella drops by hand. BX-0 drops it by property: a
creator name is a family name followed by the end of the name or a `_` suffix,
`(create_(element|text|comment|document)|spawn_node)(_[a-z_]*)?\(|\.spawn\(`. That expression gives 1350 raw lines;
the one line it loses against the umbrella's is `create_texture`, and production is 4, exactly E1–E4 (verified
2026-12-13). Markers: 4 production writes.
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

**Landing baseline after BF-1.** The table above records the original census at `2271f123`.
Before BX-0 landed, #1068 replaced 19 rows (W1–W11 and E1–E3 including the two reads)
with seven. Freeze the following rows in their place. Retire W4–W11 and E2–E3.
The scanner still checks all five paths. The matching rule and the requirement to delete whole IDs remain unchanged.

| ID | Site at `b9cdd3ffb` | Kind | Receiver |
|---|---|---|---|
| W1 | `elidex-layout-table/src/fixup.rs:216` places the members | write | BX-4 |
| W2 | `fixup.rs:332` inserts a wrapper | write | BX-4 |
| W3 | `fixup.rs:333` destroys a wrapper on failed insertion | write | BX-4 |
| E1 | `fixup.rs:331,338,121` creates, marks and recognizes a wrapper | create, mark, read | BX-4 |
| K6 | `elidex-layout-block/src/table_parts.rs:44` distinguishes generated boxes from text | read | BX-3 |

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
**108 production lines in 42 files** (re-measured 2026-12-19 by the checker's `--reader-census`, §4.5). The probe of
§1.1 had 111 in 43: it counted three comment-only lines (`elidex-layout-block/src/helpers.rs:358`,
`inline/reconcile.rs:65`, `elidex-layout/src/layout/mod.rs:158`), which read nothing. In this section the five paths
take `crates/css/elidex-style`, not `crates/css`. Not widened, by reason:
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

By crate (production lines): `elidex-style` 19, `elidex-layout` 15, `elidex-layout-block` 20, `elidex-layout-table`
12, `elidex-layout-flex` / `-grid` / `-multicol` 2 each, `elidex-render` 9, `elidex-a11y` 5, `elidex-shell` 17,
`elidex-navigation` 5.

By accessor (name matches, 108 over the 108 lines):
- child direction, 78: `composed_children` 20, `composed_children_flat` 14, `get_first_child` 8, `children_iter` 7,
  `flatten_contents` 4, `get_next_sibling` 5, `checked_composed_children` 4, `first_element_child` 4, `children` 4,
  `checked_physical_children` 2, and one each of `checked_structural_children`, `slot_expansion`, `get_shadow_root`,
  `traverse_descendants`, `for_each_uncapped_shadow_inclusive`, `find_by_id`;
- parent direction, 28: `get_parent` 24, and one each of `current_assigned_slot`, `shadow_host`, `index_in_parent`,
  `is_connected`;
- sibling order, 2: `tree_order_cmp`.

The umbrella's "five helpers" figure (39 at `ffd3c0c7`) is not comparable one to one, because two of the five no
longer exist. At the base the remaining three have 38 production matches (`composed_children` 20,
`composed_children_flat` 14, `flatten_contents` 4). This tally is by name; the per-line classification is §4.5's.

### §1.5 Deltas against the umbrella's §1 (`ffd3c0c7`) and §5.3 (`78c34407`)

| Population | Umbrella | Base `2271f123` | Delta |
|---|---|---|---|
| Production tree writes | 15 lines, 4 files (verified 2026-12-03, umbrella §1.1) | 15 lines, 4 files (widened verbs, five paths; verified 2026-12-13) | none; 9 of 15 lines drifted (§1.2 table) |
| Writer expression, umbrella form (`':!*test*'`, three paths), raw | 900 lines without the exclusion | 105 with it, 1135 without | raw only |
| Creator expression, umbrella form, raw | 212 lines | 223 lines | +11 raw; production 4 → 4 |
| Marker writes / content write | 4 / 1 | 4 / 1 | lines only |
| Compensating readers | 11 at `78c34407` (9 at `ffd3c0c7`) | 12 | K8 new; K4 moved into `elidex-ecs` (both #948) |
| Reader census, umbrella form, raw | 109 lines, 43 files (verified 2026-12-06, umbrella §5.3) | 107 lines (verified 2026-12-13) | −2 raw |
| Reader census, widened, production | not classified | 108 lines, 42 files (re-measured 2026-12-19) | first classification (§4.5) |
| Five helpers, production | 39 | 3 helpers left, 38 matches | not comparable |
| `elidex-ecs/src/dom/tree/mutation.rs` size | 1005 lines | 753 lines | below 1000; umbrella §5 file-size rule no longer fires there |

## §2. Coupled invariants

Six invariants hold at once in BX-0. Their 15 pairs are tabled below.

- **J-pop** — the ratchet's population is defined by property: production lines, by the counting rule, in the five
  rendering paths, that match the writer, creator, marker or content expressions (section `produce`), and in
  `crates/**/src/**`, every production use of a marker type's name that is not its declaration, an import or a
  producer (section `read`, §4.1). It is not defined by file names.
- **J-shrink** — the allowlist only shrinks except for [an approved exception](2026-12-render-constructs-bx0-census-ratchet-record.md#second-exception-to-the-frozen-reader-set).
  The frozen set at the time of K1a was {W1…W3, W12…W15, E1, E4, E5, K1…K8, P1}. In
  each section the live multiset equals the allowlist's, in both directions. There is no command that appends rows.
- **J-neutral** — BX-0 adds no production line. The same counting rule, applied to BX-0's diff, finds every added
  `.rs` line in a test item.
- **J-measure** — an execution of a §1.5 row or a hypothesis asserts only its positive control and the facts that keep
  the measurement meaningful (the producer ran; the observer was live). The render-side count is recorded, never
  asserted, so no test pins today's wrong render-side value (umbrella §6 first sentence). A row with no control: §4.3 "The
  generic branch", whose asserted fact is a deliberate tripwire.
- **J-cell** — a §6 cell asserts the observable the umbrella's §6 requires, never today's value. A cell that is red
  today carries the `#[ignore]` form of §4.6 (PM 1833); a cell that is green today runs as a regression test.
- **J-regime** — every execution names its dispatcher regime (§4.3). An effect that needs a dispatcher, measured with
  none installed, is no evidence of its absence.

| Pair | Joint obligation |
|---|---|
| J-pop × J-shrink | The allowlist is keyed by content (path, normalised text), so a moved line does not churn it and an edited line forces a row change. Because the population is defined by property, a producer slice that renames a file or moves a write into a test helper still fails the check unless the write leaves production. |
| J-pop × J-neutral | The checker that classifies the tree is also the one that shows BX-0's own diff adds no production line (§5, A-3) and the one that writes the reader census (§4.5). One classifier, three uses: a defect in it shows in all three. |
| J-pop × J-measure | The executed effects use the producers J-pop names (fixtures that exercise table fixup in layout, W12–W15 / E4 / E5 in style). A fixture that reached no W-row would measure nothing, so each execution asserts that its producer ran. When that assertion cannot hold on the PR's head, the row is decided by §4.3 "The generic branch" and by nothing here. |
| J-pop × J-cell | The cells' fixtures are the umbrella's, which exercise the same W/E rows. When a producer slice deletes its rows, its cells' form changes in the same commit (§4.6). |
| J-pop × J-regime | Whether a W-row runs does not depend on the regime; what it triggers does. The ratchet counts sites, not effects, so it needs no regime. |
| J-shrink × J-neutral | Landing the allowlist is a test-tooling change, so it has no production effect. Deleting a row is legal only in the commit that deletes the producer line. |
| J-shrink × J-measure | A measurement never adds an allowlist row. Its fixture calls the producers through the pipeline, not by a new production call. |
| J-shrink × J-cell | A cell turns from "passes once fixed" to running in the commit that lands its receiver, and that commit's signal depends on the receiver (§4.6 "Form"): BX-3 and BX-4 delete their rows, BX-5 deletes the allowlist file, BX-1 and BX-2 delete no row, and a slot or a plan lands outside the allowlist. Where the signal is in the allowlist (BX-3, BX-4, BX-5, and BX-1 / BX-2 once BX-3 or BX-4 has landed), the ratchet and the cell change together, or the PR is red: the cell lint flags an `#[ignore]` naming a landed slice (§4.1, rule L3). The other cases are in §4.1 "What it cannot see". The lint reads umbrella §6 at run time, so an umbrella revision that renames or drops a cell makes a landed `#[ignore]` a finding in that revision's PR, which edits the attribute in the same commit. |
| J-shrink × J-regime | none: the ratchet is static. Stated so that a reader does not look for one. |
| J-neutral × J-measure | The counter and the fixtures live in a `#[cfg(test)]` module; the counter wraps the bound VM's dispatcher through the existing public take / set API (`EcsDom::take_mutation_dispatcher`, `EcsDom::set_mutation_dispatcher`, `elidex-ecs/src/dom/mod.rs:260`, `:235`) and adds no production hook. |
| J-neutral × J-cell | Cells use public surfaces only (script, DOM API, display list, hit result, accessibility tree, geometry seam). A cell that needs a type no slice has landed is not written now (group C, §4.6). |
| J-neutral × J-regime | The bound regime uses the test bracket the shell's tests already use (`runtime.with_bound`, `elidex-shell/src/animation/frame_tests.rs:607`), not a production entry point. |
| J-measure × J-cell | A row's measurement and its §6 cell are separate tests. The measurement records what happens today; the cell states what must hold. A cell never reads the measurement's number. |
| J-measure × J-regime | Each row runs in both regimes; a row with no control runs in both too, under §4.3 "The generic branch". The positive control is always a script edit, and script runs only inside a bind bracket (`lib.rs:323-328`), so every control runs bound. In R-bound it shows the observer is live in the regime the pass runs in. In R-frame it shows the observer is live, not that an unbound pass could produce the effect; that question is H-bound's (§4.4). |
| J-cell × J-regime | A cell that needs a dispatcher (C-range, C-ce, C-iter, C-mo) runs in the bound regime. In the frame regime it would pass vacuously if no dispatcher is installed. |

**ECS-native derivation.** None is needed: BX-0 adds no component, system, query or registry to production. Its one
new type, `EntryCounter` (§4.3), is a test-only decorator over the existing `MutationDispatcher` trait (precedent
`CountHook`).

## §3. Spec coverage map

BX-0's own tests rest on the following steps: what a tree write triggers, and the controls that show each observer is
live. The §6 cells keep the umbrella's §3 rows; BX-0 adds no row for them.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.2.3 Mutation algorithms | insert, steps 5, 7.4–7.7 | live range offsets; named slot assignment; slot change; connected reactions | M1, M7, M3 (§4.3), controls by script insert | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | remove, steps 3–4, 8–14, 16 | live range pre-remove; NodeIterator pre-remove; slot reassignment; disconnected reactions; removing steps; tree mutation record | M1, M2, M7, M3, M5, M9 (§4.3) | ✓ | yes |
| WHATWG DOM §4.3.2 Queuing a mutation record | queue a tree mutation record | childList record per insert / remove | M9, H2; control: script edit yields ≥ 1 record | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | live range pre-remove steps | boundary in the removed node / after it | M1 | ✓ | yes |
| WHATWG DOM §6.1 Interface NodeIterator | NodeIterator pre-remove steps | reference inside the removed node | M2 | ✓ | yes |
| WHATWG HTML §4.13.7 Custom element reactions | enqueue a custom element callback reaction | connectedCallback; disconnectedCallback | M3 | ✓ | yes |
| WHATWG HTML §2.1.4 DOM trees | removing steps for the HTML Standard, step 2 | focused area is the removed node | M5 | ✓ | yes |
| WHATWG HTML §15.5.16 The select element | an option not rendered with base appearance displays "the result of getting an option element's label given the option and true"; elidex caches it as the display label `SelectOption.text` (`elidex-form-core/src/lib.rs:345`, whose doc cites this section) | a child inserted / removed under an option | M4 (the cached display label, §4.3) | ✓ | yes |
| WHATWG HTML §4.2.3 The base element | frozen base URL (`#frozen-base-url`) | a `base` inserted / moved | M4 (base consumer, via M0) | ✓ | yes |
| WHATWG HTML §4.10.18.3 Association of controls and forms | reset the form owner (`#reset-the-form-owner`) | a form-associated element inserted | M4 (form-control consumer, via M0) | ✓ | yes |
| WHATWG HTML §15.5.5 The details and summary elements | the internal shadow tree's first slot "is expected to take the details element's first summary element child"; the second takes the rest | first `summary` child of a `details`; any other child | M8 (generic branch at the base; §4.3) | ✓ | yes |

M6 (`inclusive_descendants_version`) has no row: the counter is elidex-defined, no specification step.

**Breadth**: K = 2 specs, M = 11 entries (verified 2026-12-13 by `preflight.py`). **Split decision**: single PR. BX-0 is a terminal slice of the umbrella's
split, and the umbrella's §3 carries the program's breadth. Number ↔ title pairs were looked up 2026-12-13 with
`.claude/tools/webref heading dom 4.2.3 / 4.3.2 / 5.6 / 6.1` and `heading html 4.13.7 / 2.1.4 / 15.5.16 / 4.2.3 /
4.10.18.3 / 15.5.5`. Step numbers come from `body dom concept-node-insert`, `body dom concept-node-remove` and
`body html dom-trees`; the M4 and M8 rows' quoted text from `body html the-select-element-2` and `body html
the-details-and-summary-elements` (rev 4, 2026-12-13); the base and form-owner anchors from `webref dfn`.

### §3.1 User-input touch audit

BX-0 adds no production code, so no author input reaches anything new. Author-controlled inputs reach its tests as
fixtures only: `display`, `content`, `slot` and the table markup that drives the frozen writers. Adjacent pre-existing surface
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

**Files.**
- `.claude/tools/render_constructs_ratchet.py` (NEW): the checker, a module with a `main`.
- `.claude/tools/render-constructs-allowlist.tsv` (NEW).
- `.claude/tools/test_render_constructs_ratchet.py` (NEW): a unittest module that loads the checker by path with
  `importlib.util` and runs it in process, as `test_ecs_mission_ratchet.py:19-20` does. It is not a
  command-shaped self-test.
- `.claude/tools/render_constructs_reader_census.py` and `test_render_constructs_reader_census.py`: the reader census of
  §4.5 and its tests of §4.2, split off by a move after BX-0. They load the checker's classifier and the test skeleton by path.
- `scripts/rust_lex.py` (NEW): the one Rust scanner (below).

**One lexer.** `scripts/test_ci_paths_complement.py:399-445` already scans Rust source. `_RS_TOKEN`, `_RS_STRING`,
`_RS_CHAR` and the nested block-comment loop sit inside `rust_literals`. BX-0 moves that scan into
`scripts/rust_lex.py` as `rust_spans(text)`, which yields every comment, string literal (plain, byte, C, raw) and
char literal as a `(kind, start, end)` span; a lifetime is none. `rust_literals` becomes a filter over it, with its
behaviour unchanged: the existing tests in `test_ci_paths_complement.py` pin that behaviour. The checker masks the same
spans. Both load the module by path. A second lexer would give two answers to "where does this literal end" (One
issue, one way).
- *Unterminated input.* Today `rust_literals` returns what it has when a plain or raw string has no end
  (`scripts/test_ci_paths_complement.py:434-445`), and an unclosed block comment runs to the end of the text
  (`:422-424`). `rust_spans` raises `UnterminatedSpan(kind, line, spans)` in all three cases; the exception carries the spans
  found before it. `rust_literals` catches it and returns the literals among those spans, so its behaviour stays as it is. The checker does not catch it: it reports
  the file and line and exits 2 (unscanned). Test T-lex-eof (§4.2) pins both callers.
- *Lane boundary.* The moved code belongs to the CI / tools lane. The PM tells that lane of the move (PM 1839), and
  the PR body names it.
The layout-box gate stays apart. `layout-box-reader-trip-wire.sh` runs in `trip-wires`, which declares no
interpreter (`ci.yml:257-265`), and its test rule is by name (`test_path_re`, `:106-108`). The two rules can disagree
only on a file the name rule excludes but the counting rule classifies as production. Control C-lbx (§4.2) requires
every tracked `.rs` file that `test_path_re` matches and that has a `LayoutBox` / `BoxModel` token to classify as
test. There are 62 such files at the base (verified 2026-12-13). The four basename matches (`elidex-render/src/builder/paint/tests.rs`,
`elidex-shell/src/content_tests.rs`, `content_fragment_nav_tests.rs`, `content_focus_fixup_tests.rs`) were read, and
each is reached through `#[cfg(test)]`. A divergence would therefore turn the `tools` job red rather than hide.

**Population (J-pop).** Two sections, each defined by property. Matching runs on the masked token stream, not per
line, so a call that spans lines is one match.
- `produce`: the five paths of §1.2, fixed in the checker, and four expressions:
  - writer: `.` verb `(` for the 19 verbs of §1.2, with whitespace or newlines allowed between the tokens;
  - creator: the property-based expression of §1.2;
  - marker: an `insert` / `insert_one` call whose balanced argument list contains `AnonymousTableMarker` or
    `PseudoElementMarker`;
  - content: an `insert_one` call whose argument list contains `TextContent(`, and `set_text_data(` /
    `replace_text_data(`.

  A match's key text is every line its call spans, from the line of the verb token to the line of the closing
  parenthesis, with whitespace runs collapsed. At the base each of the 24 calls spans one line (each read
  2026-12-13), so every key is the line, as in rev 2.
- `style` in `produce`, under `crates/layout` alone (PM 2755, added by the writer-removal PR): a production write of a
  computed style. Layout reads the styles of the style phase and writes none, but for the wrappers of table fixup. A
  match is `insert` / `insert_one` or a style output call whose arguments hold `ComputedStyle` or a value named `style`
  or `..._style`, `remove` / `remove_one` of `ComputedStyle`, or any `&mut ComputedStyle`. A field read from a style and
  a borrow (`&style`) in the arguments are not writes, nor is a `get`; a removal there counts once, as itself. A style
  inserted from a value of another name, or from a `get` in the arguments, is not seen; the
  test `layout_leaves_every_computed_style_as_it_was` compares every style before and after layout.
- `read` (PM 1833): `crates/**/src/**`, because K1–K5, K7 and K8 sit outside the rendering paths. Every production
  occurrence of the token `PseudoElementMarker` or `AnonymousTableMarker` is classified by its site:
  - its `struct` or `enum` declaration;
  - a `use` item (an import or a re-export);
  - a `produce` marker match;
  - anything else.

  Anything else is a read. That covers `get::<&M>`, `satisfies`, `has`, a tuple `get::<(&A, &M)>`,
  `query::<(…, &M)>`, `query_one`, `With<&M>` / `Without<&M>`, `.with::<&M>()`, a generic argument and a `spawn`
  bundle, with no list of forms to keep current. In the five paths a `.spawn(` is also a `produce` creator row
  (§1.2's expression); outside them its marker fails as a new `read` row. Both are the safe direction. At `2271f123` the site rule gives the same 16 production
  lines as rev 2's expression. Every production occurrence it leaves out is a declaration (2), a `use` line (11) or a
  marker insert (4). Query-shaped reads of a marker number 0
  (`git grep -E '(query|query_one|query_mut|view)(::<|\()[^;]*(<marker>)|Without<…|\.with::<…'`; control: the query
  shape alone hits 64 files).
  The 16 were re-verified by the counting rule, not by file name:
  - In the 12 hit files (verified 2026-12-13), the `#[cfg(test)]` items were read by extent: `slot/mod.rs:28`, `:30` and `:165` are two
    statics and a statement; `walk.rs:44` is `mod source_tests;`; the others open after the hit.
  - The 32 test lines are in files reached from `#[cfg(test)] mod tests;`: `elidex-style/src/lib.rs:27-28`,
    `elidex-dom-api/src/char_data/mod.rs:30-32`, `elidex-form/src/select/mod.rs:489-490` and
    `elidex-layout-table/src/lib.rs:25-27`.

  After BF-1 the 16 reads comprise 13 compensating readers (K1–K8, including the new K6
  classification in `table_parts.rs`) and three producer reads. W12 checks the marker before
  destruction, E5 checks before updating generated text, and E1 checks a wrapper in
  `fixup.rs:121`. Each producer read is removed with its producer.

Classification follows §1.1's rule in both sections, with these conservative choices:
- The live scan treats `test` and `feature = "fixtures"` as test-only. The fixture boundary script checks
  workspace crates for that feature on normal and build edges. One test-only branch suffices in `all(...)`,
  while every branch in `any(...)` must be test-only. Unknown predicates and `not(...)` count as production.
- A `mod x;` that resolves to no tracked file is an error (exit 2), not a skip.

Comment-only lines are dropped, as in `layout-box-reader-trip-wire.sh`'s `strip_comments`.

**Allowlist format.** It follows the ECS-mission precedent, a header of `#` lines and TAB-separated rows:
`section id kind path normalised_text`. `section` ∈ {`produce`, `read`}; `id` ∈ the frozen set; `kind` ∈ {`write`,
`create`, `mark`, `content`, `style`} in `produce` and `read` in `read`; `normalised_text` is the key text: the call's
lines in `produce` (Population above), the token's line in `read`, with whitespace runs collapsed. There are 28 rows after BF-1, with 12 in `produce` and 16 in `read`. W14 and W15 have equal text,
as do two K2 rows. The multiset preserves both occurrences. The header says: edited by hand only to delete
rows; a deletion lands in the commit that deletes or rewrites the line; BX-3 and BX-4 empty the file, and BX-5
deletes it (rule L3). Freezing K1–K8 widens
the umbrella's ruling, whose ratchet covers W1–W15 and E1–E5 only (umbrella §5 BX-0 row), by PM 1833. It is the
umbrella's mechanism on a second population: #948 added K8 and moved K4 after the umbrella's census, and no check
caught either.

K1a adds P1 once (29 rows, 12 producers and 17 reads) because BX-2 §6.1 requires positioned layout and paint to keep visiting the generated pair around shadow and assigned content until BX-3 removes the marker and P1 together. At that point, the plan allowed no further growth.

The writer-removal PR adds S1 with the kind `style` (31 rows, 14 producers and 17 reads at the time): the two styles that
table fixup gives its wrappers. They were there before; only the population is wider. BX-4 deletes them with W1–W3 and E1.

P2 is [an approved exception](2026-12-render-constructs-bx0-census-ratchet-record.md#second-exception-to-the-frozen-reader-set).
It adds one read for BX-3, bringing the total to 21 IDs and 32 rows (14 producers and 18 reads).

**Check (both directions, J-shrink).** It exits 0 only when all six hold:
1. In each section, the live multiset of (kind, path, key text) equals the allowlist's.
   - A live match without a row fails, naming file:line, the section and the umbrella's "Exit criterion (ruling,
     adopted)" (§0, umbrella `:41` at `b0a270cd`); the rest of the message is the checker's own wording.
   - A row without a live line fails as "stale row: delete it in this commit", naming the row's ID.
2. Every `id` is in `FROZEN` (NEW). `FROZEN` maps each of the 21 IDs to the multiset of its rows' (section, kind,
   normalised text) at the base and to the slice that deletes it: BX-3 for W12–W15, E4, E5, K1–K8, P1 and P2, BX-4 for W1–W3, E1 and S1 (§1.3,
   "How producer slices delete rows" below). `FROZEN` is where the corrected BX-3 Removes column lives (K1–K8, not
   "K1–K5 and K7"). The umbrella's column is not edited, because the umbrella is at 999 lines.
3. An ID is present whole or not at all: for every ID the allowlist holds, the multiset of its rows' (section,
   kind, normalised text) equals `FROZEN`'s for that ID. The path is not compared, so BX-2's moves stay legal
   (T-move). This replaces rev 3's count rule, under which a partial delete left room to re-add a different line under
   the same ID; it also replaces a uniqueness rule, which K2, K3 and K6 (several lines under one ID) and W14 / W15
   (equal text under two IDs) would break. Every slice deletes whole IDs (§1.3, "How producer slices delete rows"),
   so no legal step deletes part of one. `FROZEN` itself cannot grow: test T-frozen holds the base map as a literal
   and requires `FROZEN` to equal it.
4. The population's paths exist.
5. The cell lint below finds nothing.
6. The name bans find nothing:
   - N1, in the five paths' production: a writer-verb or creator-family token not in call form. A verb not
     preceded by `.` or not followed by `(` fails, and so does a creator name not followed by `(`. This catches
     `use …::append_child as w`, `EcsDom::append_child` as a value or a UFCS call, a local `fn append_child`, and
     a verb passed to a macro.
   - N2, in `crates/**/src/**` production: `use …Marker as X` and `type X = …Marker`.
   - N3, in the five paths' production: an invocation of `paste!` or `concat_idents!`, the macros that can assemble a
     writer's name from pieces.

   At `2271f123` all three find 0. For N1, the five word hits of the verbs outside call form are all inside string
   literals (for example `elidex-shell/src/content/focus.rs:301` `.expect("attach_shadow on <div>")`), and the
   creator names have 0 such hits out of 1349 word hits. N2 has 0 hits; its control is the same search, which finds
   `use elidex_css::SubstitutionWriter as Writer;` (`elidex-style/src/resolve/var_resolution/substitute.rs:4`).
   That control is not N2's expression, so it is not N2's control. N2 is one function of the name set, run with
   `{PseudoElementMarker, AnonymousTableMarker}`; its repository control runs the same function with the set
   `{SubstitutionWriter}` and must find exactly that line, and its fixture control is C-ban's N2 cases (§4.2). No
   real marker alias exists at the base to serve as a control (`git grep -P 'use [^;]*\b\w*Marker as \w+'` over
   `crates/**/src/**`: 0 lines). N3 has 0 hits. A `macro_rules!` body inside the five paths carries its writer token, so the writer
   expression already counts its line. This is the name-introduction ban of `layout-box-reader-trip-wire.sh`'s wire
   #2 (`:15-26`), applied here.

**Cell lint (PM 1833 form, receiver field widened (plan-review R1 A3-1), PM informed).** Its scope is keyed by
where the cells live, not by the reason's prefix, so a typo in the prefix cannot take an attribute out of it (rev 4,
S-m10). In scope are:
- every `#[ignore]` attribute, in any form (bare, `= "…"`), in a file under
  `crates/shell/elidex-shell/src/render_constructs_cells/`, the cells' one home (§4.6 "Where");
- every `#[ignore = "…"]` elsewhere under `crates/` whose reason contains `render-construct` or `render_construct`
  (ASCII case-insensitive; the singular stem, so the plural and a dropped `s` both match), so a cell written outside
  that directory with a near-miss prefix is a finding (L1) rather than unseen. No reason under `crates/` contains
  either stem at the base (`git grep -n -i -P 'render[-_]construct' 2271f123 -- crates`: none).

Each attribute in scope must pass three rules:
- L1, the form: `#11-render-constructs-in-dom-tree <cell>: passes once <receiver> lands`. `<cell>` is a cell name of
  umbrella §6, that is, the leading `C-[a-z0-9-]+` token of a row's first column. Rows that share a name are one cell
  (`C-anim-sample-none` and its "reverse crossing (N12-1)" row), so 50 rows give 49 names at `b0a270cd`.
- L2, the receiver's kind:
  - `BX-1`…`BX-5`, named in the cell's §6 row;
  - a `#11-` slot ID that occurs literally in the cell's §6 row. Examples: C-roots' removed-element sub-case names
    `#11-layout-box-retained-after-display-none`; C-replaced-gen names
    `#11-pseudo-generation-on-replaced-originating-element`;
  - `plan:<stem>`, where `<stem>` is a key of the checker's `PLAN_NAMES` table (NEW), `docs/plans/<stem>.md` is a
    tracked file, and the short name `PLAN_NAMES` gives it occurs as a word in the cell's §6 row. The table has one
    entry at BX-0, `2026-09-inline-box-predicate` ↔ `IBP`, the binding umbrella `:342` writes ("the
    inline-box-predicate (IBP) plan (`2026-09-inline-box-predicate.md`)"). Example: C-a11y-gen's `button` sub-case,
    whose row says "IBP's plan as receiver". A plan receiver on a cell whose row does not name the plan is a
    finding. Test T-plan-names (§4.2) requires every entry's stem and name to occur on one line of the umbrella, so
    the table cannot drift from it; adding an entry is a checker edit, reviewed with the cell that needs it.

  Any other receiver is a finding. A row that names its receiver only indirectly is not resolved. The one case is
  C-idem's replaced sub-case, "receiver: the slot of §5.1" (umbrella `:829`): §5.1 holds eight `#11-` IDs, and the
  row names no edge, so no mechanical rule picks one. That sub-case is "the box part of C-replaced-gen" (same row),
  so BX-0 writes its assertion once, as C-replaced-gen's box part, under C-replaced-gen's name; its receiver is one
  that C-replaced-gen's row names literally. C-idem's test carries the other sub-cases.
- L3, landed slices: a receiver `BX-n` that has landed is a finding ("BX-n has landed: run the cell and remove the
  `#[ignore]`"). Whether a slice has landed is derived from the allowlist file and `FROZEN`:
  - BX-3 (or BX-4) has landed when the file is absent, or when no row carries an ID whose `FROZEN` slice is BX-3 (or
    BX-4);
  - BX-5 has landed when the file is absent. BX-3 and BX-4 together delete all 28 rows (below), so "no row" is
    their landing, not BX-5's: the file is then present and empty, and BX-5 has not landed. BX-5's own signal is
    deleting the file. With the file absent, the allowed multiset is empty in both sections, so every live match is
    a finding: that is the umbrella's "empty and absolute". Deleting the file early is therefore never green while a
    row's line lives, and it marks every BX receiver landed, the strict direction;
  - BX-1 and BX-2 have landed once BX-3 or BX-4 has (umbrella §5 "Depends on": BX-3 and BX-4 depend on BX-2, and
    BX-2 on BX-1).

The lint reads the umbrella file, a constant in the checker, and finds the cell table by its header row,
`| Cell | Setup | Required observable | Owner | Slice |`, not by its heading. If it finds no such table, or two,
it exits 2. A touch-time split of the umbrella that moves §6 therefore turns the `tools` job red until the same
commit updates the constant. Outside `render_constructs_cells/`, an `#[ignore]` whose reason contains neither
`render-construct` nor `render_construct` is outside the lint (the scope above; Step 4.5 #2, #3).

Exit 1 means findings. Exit 2 means it could not scan: a parse error, an unterminated span (`UnterminatedSpan`), an unresolved `mod`, or
zero or two cell tables.
That is the same "2 = unscanned, not clean" convention as `plan-memo-umbrella-check.py`.

**How producer slices delete rows.** BX-3 deletes seven production rows (W12–W15, E4, E5)
and 17 reads (K1–K8, W12, E5, P1 and P2). BX-4 deletes seven production rows (W1–W3, E1 and S1)
and the E1 read. Together these remove 24 + 8 = 32 rows. BX-2 changes the invocation of
table fixup and deletes no rows. If BX-2's hoist moves a
W-line to another file, the row's path changes in the same commit. That is a path edit of an existing row, not an
addition, so the test pins that the ID and text stay equal (T-move, §4.2). After BX-3 and BX-4 the file is present
and empty; BX-5 deletes it (rule L3), which is the umbrella's "empty and absolute". `FROZEN`, `PLAN_NAMES` and
T-frozen stay unchanged. With the file absent, `FROZEN` still has one use: if the file is re-created (a revert of
BX-5, or a hand edit), rules 2–3 check it against `FROZEN` again, so a re-created allowlist cannot carry a new row. In the commit that carries
its signal (rows deleted, or the file deleted), a slice also removes each `#[ignore]` that names it, or rule L3
fails.

**What it cannot see**, stated so that nobody claims more for it (the bound pattern of
`layout-box-reader-trip-wire.sh:12-46`). An alias, a function pointer and a pasted macro name are banned (N1–N3)
rather than unseen. What remains, each with its receiver:
- A tree write inside a function, trait method or macro defined outside the five paths and called from a rendering
  path under its own name. A callee ban would collide with common names (`remove`, `insert`). The receiver is
  `#11-render-tree-write-through-out-of-path-callee` (registered by PM 1839; §6). The BX-0 PR cites it only after
  its ledger row exists (the PMO writes it from PM 1839).
- A new caller, in the five paths, of a function that contains a frozen W row (for example a second call of
  `fixup`, `elidex-layout-table/src/fixup.rs:157`). The W line is frozen and counted once, however
  many callers reach it, so a new caller adds reach without adding a line. The receiver is the slice that deletes
  the row's producer: BX-4 for W1–W3, BX-3 for W12–W15, whose cutovers remove the function's writes for every
  caller.
- The same for a creator: a new caller, in the five paths, of a function that contains a frozen E row (for example a
  second call of E1's `create_wrapper`). The receiver is BX-4 for E1 and BX-3 for E4–E5.
- A new caller of a reader that is already frozen (for example K4's `child_text_content`). The reader's line is
  frozen; BX-3 deletes it (§1.3), and its callers get whatever replaces it. The receiver is BX-3.
- An `#[ignore]` naming BX-1 or BX-2 in the window between that slice's landing and the first landing of BX-3 or
  BX-4. Rule L3 closes it at that landing, and no other receiver is needed.
- A revert that restores a deleted ID whole, its production lines and its allowlist rows together: rules 1–3 then
  hold. The deleting slice's cells catch it, since rule L3 made them run un-ignored at that slice's landing and
  the restored producer turns them red.
- An `#[ignore]` naming a slot or a plan
  after the slot closes or the plan lands: the lint cannot read the ledger. The receiver is that slot or plan, whose
  acceptance is the cell (umbrella §6 row).
- A write made through `world_mut()` on `TreeRelation` directly. That is a type-level hole, and the slot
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
- C-query: in the same file, each of `query::<(Entity, &PseudoElementMarker)>()` split over three lines,
  `query_one::<&M>(e)`, `query::<&X>().with::<&M>()`, `Without<&M>` and `get::<(&A, &M)>` → one live `read` match
  each. `use crate::PseudoElementMarker;` and `pub struct PseudoElementMarker;` → none.
- C-stmt: `dom.world_mut()\n    .insert_one(\n        e,\n        PseudoElementMarker,\n    );` → one `mark` match
  whose key text spans its lines. `.\nappend_child(` → one writer match.
- C-texture: `device.create_texture(&d)` → not a creator; `dom.create_text_with_owner(s, o)` → a creator.
- C-ban: in a production file of the five paths, `use elidex_ecs::EcsDom as D;` passes, while
  `use x::append_child as w;`, `let f = EcsDom::append_child;`, `EcsDom::append_child(&mut d, a, b)` and
  `paste::paste! { … }` → one finding each. `"append_child"` inside a string → none. Outside the five paths,
  `use elidex_ecs::PseudoElementMarker as P;` and `type A = elidex_ecs::AnonymousTableMarker;` → one N2 finding
  each. On the repository at HEAD, N2's function run with the set `{SubstitutionWriter}` → exactly
  `elidex-style/src/resolve/var_resolution/substitute.rs:4` (§4.1 rule 6).
- C-lbx: on the repository at HEAD, every tracked `.rs` file that `layout-box-reader-trip-wire.sh`'s
  `test_path_re` matches and that has a `LayoutBox` / `BoxModel` token classifies as test (62 files at the base, verified 2026-12-13).
- C-repo: on the repository at HEAD, exit 0. No count is hard-coded: for each section, the live multiset equals the
  allowlist's, and for each ID the allowlist holds, at least one of its rows matches a live line. Producer slices
  therefore never edit this test. If the file is present with no row, or absent, the test asserts that instead,
  with no live match in either section.
- C-cell: against a fixture umbrella whose cell table has `| C-gen |` and `| C-roots |` rows (the latter naming
  `#11-layout-box-retained-after-display-none`), with fixture allowlist rows for BX-3 and BX-4:
  `passes once BX-3 lands` on C-gen, `passes once #11-layout-box-retained-after-display-none lands` on C-roots, and
  `passes once plan:<a tracked fixture plan> lands` on a row that names the plan's `PLAN_NAMES` short name → no
  finding. An `#[ignore = "measure"]` outside the cells directory → outside the lint.
- T-plan-names: on the repository at HEAD, every `PLAN_NAMES` stem is a tracked `docs/plans/<stem>.md`, and its stem
  and short name occur together on one line of the umbrella.
- T-lex-eof: a text ending inside a plain string, a raw string and a block comment → `rust_spans` raises
  `UnterminatedSpan` with the kind and line; `rust_literals` on the same texts returns the literals before it, as
  today; the checker on a fixture file with one of them → exit 2 naming the file. With the raise removed (rev 3's
  silent return), the checker exits 0 or 1 and the test asserts red.
- C-cell-repo: on the repository at HEAD, the cell names read from the real umbrella are 49 from 50 rows and include
  C-title and C-anim-sample-none once each.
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
  rule 3 finding beside the stale finding; with rule 3 removed, only the stale finding remains. M-readd: delete
  K2's `:60` row and its fixture line, then add a K2 row and a live fixture line with other text → a rule 3
  finding; under rev 3's count rule (three rows, count 3) it passes, and the test asserts red.
- M-read-scope: restrict `read` to the five paths → C-read and C-repo go red (K1–K5, K7 and K8 are outside them).
- M-cell: three fixtures, each a finding: an unknown cell (`C-nope`), a slice outside the range (`BX-6`), and a
  reason without `passes once` (`#11-render-constructs-in-dom-tree C-gen`). Dropping the cell-name check turns the
  first green; the test asserts it is red.
- M-recv: `#11-nope` (a slot not in the row), `plan:2026-99-missing` (no such file), `BX-2` on C-gen (a slice not
  in the row), and `plan:<the tracked fixture plan>` on C-gen, whose row does not name the plan's short name → one
  finding each. Dropping the receiver-kind check, or the row binding of a plan receiver, turns them green; the test
  asserts red.
- M-scope: in the cells directory, a bare `#[ignore]` and `#[ignore = "#11-render-construct-in-dom-tree C-gen:
  passes once BX-3 lands"]` (prefix typo) → an L1 finding each; outside it, the same typo → an L1 finding (it
  contains the stem `render-construct`), and `#[ignore = "#11-rendr-constructs-in-dom-tree C-gen: …"]` → outside the
  lint (no stem). Keying the scope on the exact prefix instead (rev 3) turns the first three green, and keying it on
  the plural stem (rev 5) turns the third green; the test asserts red.
- M-landed: with the fixture allowlist's BX-3 rows deleted, the C-gen `#[ignore]` naming BX-3 → a finding, and one
  naming BX-1 → a finding (derived). With BX-4's rows deleted instead, a BX-4 `#[ignore]` → a finding. With both
  deleted (the file present and empty), a BX-5 `#[ignore]` → no finding, and a BX-3 one → a finding. With the file
  absent, the BX-5 `#[ignore]` → a finding, and a fixture live writer line → a rule 1 finding. Without rule L3, the
  test asserts these are red; with rev 3's "no row means BX-5" rule, the present-and-empty case goes red.
- M-query: restrict `read` to rev 2's `get|satisfies|has|With` expression → C-query goes red.
- M-stmt: match per line → C-stmt goes red.
- M-texture: revert to the umbrella's `[_a-z]*` suffix → C-texture goes red.
- M-ban: drop N1, N2 or N3 in turn → its C-ban case goes red. Drop string masking from N1 → C-ban's string case
  goes red, and so does C-repo (the five string hits).
- T-frozen: add an ID to `FROZEN`, or add, drop or edit a row text of one → T-frozen goes red.
- M-exit2: an unresolved `mod` → exit 2, not 0. A fixture umbrella with no cell table, or with two → exit 2, not 0.

### §4.3 Executed effects of umbrella §1.5

**Harness.** The harness is a directory, `crates/shell/elidex-shell/src/render_constructs_effects/` (NEW), declared as
`#[cfg(test)] mod render_constructs_effects;` in `elidex-shell/src/lib.rs` (748 lines at the base). It holds three
files for the main harness, each estimated well under 1000 lines:
- `mod.rs`: `EntryCounter`, the two regimes, the fixtures, the result line; about 250 lines;
- `rows.rs`: M0–M9; about 450 lines;
- `hypotheses.rs`: H-bound–H7; about 350 lines.

In addition, `content/mod.rs` declares a test-only module by path to
`render_constructs_effects/content.rs` (PM 1918). It exercises the private content-state
version comparison and the hover and click consumers without widening production visibility.
For H3 and C-hit, hit the anonymous cell after layout, in the author's margin outside the child.
The anonymous cell has zero padding after layout. The wheel sub-case of C-hit belongs to
`#11-wheel-ignores-element-scroll-containers` (Layout, PM 1918).

If a file passes 800 lines in the PR, it is split by row group before review.
`elidex-shell` is the one crate that holds the pipeline (`build_pipeline_interactive`, `pipeline.rs:566`),
`re_render` (`lib.rs:601`), the hit boundary (`PipelineResult::hit_test`, `lib.rs:282`), script (`eval_script`,
`lib.rs:323`) and `elidex-a11y` (`Cargo.toml:35`).

- `EntryCounter` (NEW, test-only) implements `MutationDispatcher` (the trait at
  `elidex-ecs/src/dom/mutation_event.rs:433`, its `dispatch` at `:451`). It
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
- **Fixtures.** (T) a block with an orphan cell, and a table with direct cells, which exercise W1, W2 and E1 in layout (W3 handles insertion failure).
  Both are built with `display`, which the producers key on (`fixup.rs:227`): a cell is a `div` with
  `display: table-cell`, under a block parent or under a `div` with `display: table`. The tag forms cannot be parsed:
  a `td` start tag in body is ignored (HTML §13.2.6.4.7 The "in body" insertion mode, "Parse error. Ignore the
  token."), and a `td` in `table` gets a `tbody` (§13.2.6.4.9 The "in table" insertion mode); `webref body html
  parsing-main-inbody` / `parsing-main-intable`, 2026-12-13.
  (G) `p::before { content: "x" }` with and without a child, which runs W12–W15, E4 and E5 in the style pass. Each
  execution first asserts that its producer ran: a wrapper `tr` / `table` exists under the author parent, or `p`
  has a marked child.
- **Positive control.** The same tree operation done by script: append the orphan cell under a new `tr`, or insert a
  Text before `p`'s first child. Script runs only inside a bind bracket, so every control runs bound (§2, J-measure ×
  J-regime). Under R-frame the control shows that the observer is live, not that an unbound pass reaches it.

| # | Umbrella §1.5 row | Observer set up before the pass | Measured (recorded) | Control asserted |
|---|---|---|---|---|
| M0 | dispatcher entries (the "needs a dispatcher" column) | `EntryCounter` | entries per variant during the pass | script edit → ≥ 1 entry |
| M1 | live range boundaries | a Range at (table, 1) around the wrapped cells; a Range at (`p`, 1) | boundary before / after | script insert before the boundary → offset + 1 |
| M2 | NodeIterator reference | iterator whose reference is a wrapped cell | reference and pointer flag before / after | script removal of the reference's parent → reference moves |
| M3 | custom element reactions | connected custom element inside the orphan cell, logging | reactions enqueued by the pass | script move → one disconnected + one connected |
| M4 | `<base>`, form-control, handler-attribute and canvas consumers | form control: a `select` whose `option` has `option::before { content: "x" }` (fixture (G)); the test writes a sentinel string into that option's cached label, `FormControlState.options[i].text` on the `select` (a test-only write) | whether the sentinel survives the pass. The field is re-derived on every Insert or Remove under an option: `FormControlReconciler::handle`'s Insert / Remove arms (`elidex-form/src/reconciler.rs:43-47`) → `sync_child_text` (`:71-72`) → `refresh_ancestor_labels` → `refresh_display_label` (`select/mod.rs:348-372`). Base and handler consumers: via M0 (below) | form control: script inserts a Text under the option → the sentinel is replaced. Base, handler: M0's control |
| M5 | focus cleared without a dispatcher | focused `input` inside the orphan cell | `document.activeElement` before / after | script removal of the focused input → focus reset (HTML §2.1.4 step 2) |
| M6 | `inclusive_descendants_version` on both parents | versions of the author parent and the wrapper | advances during the pass | script edit → advance |
| M7 | slot re-derivation; a slotted light child moved under a wrapper | `display: table` host with a `display: table-cell` light child assigned to a slot | `assignedNodes()`, the child's DOM parent, slot-change signals | script move of the child → assignment changes |
| M8 | UA summary-slot evaluation | the production shape: (T)'s orphan cell under a parsed `<details open>`, that is `<details open><div style="display: table-cell">` (one execution; a fixture-built host is not used, below) | no count at the base (generic branch, below). At the re-measure: `summary_evaluations_fixture(details)` delta during the pass (`elidex-ecs/src/dom/slot/mutation.rs:20`; `fixtures` feature on in `elidex-shell`'s dev-dependencies, `Cargo.toml:56`) | none at the base (generic branch, below) |
| M9 | MutationObserver records: none | subtree observer over the table and over `p` | records after a microtask checkpoint | script edit → ≥ 1 record |

Each row runs in both regimes, on each fixture where the row applies: M4 on (G); M8 on (T); M1 and M6 on both. The
test prints one line per (row, regime, fixture): `BX0 <row> <regime> <fixture> <count>` for a measured row; a row
with no control prints the line "The generic branch" gives, which carries no count. The umbrella's static
reading is the hypothesis, not the assertion:
- M1–M4 and M0 > 0 under R-bound, and 0 under R-frame if H-bound holds;
- M5–M7 > 0 in both regimes (M8: no count at the base, generic branch, below);
- M9 = 0 in both regimes.

**M4's other consumers.** `BaseUrlMaintainer` and `EventHandlerAttributeConsumer` hold state that is initialised before
the pass, so a pass that runs their arms need not change it. Their observable is the dispatcher entry that reaches them:
the umbrella's §1.5 row runs them only on a dispatcher entry ("Needs a dispatcher: yes"). M0's per-variant entry count,
with its live control, is therefore their measurement. §8 records them as `via M0`.

**The generic branch: a row with no control.** This paragraph is the only statement of the rule; every other mention
in this memo points here. "Row" means one of M0–M9 or one of §4.4's hypotheses, on one fixture.

*Triggers.* A row is a candidate when, on the PR's head, (t1) its producer does not run on its fixture (the
producer-ran assertion fails), (t2) its control cannot pass because the observer has no live write path, or (t3) its
fixture cannot be built at the base.

*Conditions.* A candidate takes the branch only if all three hold:
- (i) the test asserts a fact that explains the trigger and that the landing of a named receiver makes false. The
  test then goes red in the receiver's PR, and the row is measured there. A fact that no landing makes false does not
  qualify: a permanent spec invariant, such as a refusal the specification mandates, never goes red.
- (ii) §8 records the row in the line form below, with the fact and the receiver.
- (iii) the PR body names the row and the receiver.

The receiver follows from (i): it is the plan, slot or slice whose landing makes the fact false. A producer slice
(BX-3 for (G), BX-4 for (T)) is one only where its cutover does that; umbrella §1.5's last sentence does not make it one.
A candidate with no fact that meets (i) does not take the branch, does not pass vacuously and is not deleted: the PR
changes the fixture until the row is measured, or the row goes to the PM before the PR is opened.

*What the test does*, in each regime:
- Under (t2) the producer runs, and the test still asserts that it ran: the branch replaces the control only. Under
  (t1) and (t3) that assertion cannot hold, and the fact of (i) is the reason why.
- It asserts the fact of (i), before and after the pass where a pass runs.
- It prints no count and §8 records none. Its line is
  `BX0 <row> <regime> <fixture> no-control: <fact>; receiver: <receiver>`, and its §8 entry is that line. For a
  hypothesis the same text stands in place of its recorded value. A row with no control is never reported as `0`.

**M8 under the generic branch (the one case known at the base; trigger t2).** A parsed `details` has no shadow root
and no `SummarySlots`: the UA shadow tree of HTML §15.5.5 is not built, and `SummarySlots`' one writer,
`set_summary_slots` (`elidex-ecs/src/dom/slot/mutation.rs:214`, a component on the host, `:218`), is called only from
tests (`git grep -n -w set_summary_slots 2271f123 -- crates`: the definition and test files only; plan-review A2-1).
`evaluate_summary_slots` returns before it counts when the host has no `SummarySlots` (`:241-244`), so no script edit
can move the count either: the row has no control. Applied:
- *Producer.* It runs (the cell is (T)'s orphan cell): the test asserts a wrapper under `details`, like every (T) execution.
- *Fact.* `dom.get_shadow_root(details).is_none()` (`shadow.rs:222`) and `dom.world().get::<&SummarySlots>(details).is_err()`.
- *Receiver.* CV-details: it installs the real `details` rule (K12, the UA shadow tree; K13, the assignment) through
  P2's general facility, `set_summary_slots` (`docs/plans/2026-10-content-visibility.md:335-337`, U2, "rev 5: the
  assignment writer is P2's, D11"; `docs/plans/2026-10-shadow-slot-assignment.md:114`, "CV-details owns installing its
  rule and rendering; P2 owns the general facility"). That landing makes the fact false (condition (i)): the
  `SummarySlots` conjunct by the insert at `:218`, and, as long as `set_summary_slots` is used as it is today, the
  shadow-root conjunct too, since the call succeeds only if `checked_shadow_root(host)` finds a root
  (`slot/mutation.rs:225-226`; `shadow.rs:292-301`), read from the same `ShadowHost` as `get_shadow_root` (`:222`).
- *Line.* `BX0 M8 <regime> T no-control: a parsed details has no shadow root and no SummarySlots; receiver: CV-details`.
- *Not on (G).* K3 (`slot/mutation.rs:207`) would skip a `details::before` before any evaluation: the compensating reader, not the row.

**Why no fixture-built host.** `details` is not a valid shadow host name (DOM §4.9; `body dom valid-shadow-host-name`:
"This list is intentionally limited so that built-in elements can gain internal shadow trees over time as needed"),
so `attach_shadow_with_init` refuses it (`shadow.rs:178`; the list `:69-88`). That refusal is a permanent spec
invariant, since §15.5.5's UA shadow tree is not attached through `attachShadow`; by condition (i) it is not M8's
fact. The existing `set_summary_slots` fixtures use an author-valid host (`div`, `section` or `body`, read at the six
host set-ups behind the ten call lines), which measures author shadow DOM, not the `details` UA host the row is
about; M8 is therefore one execution. The path from a shadowed host to W3 / W4, read at the base for the re-measure:
`composed_children` (`shadow.rs:361-364`), `slot { display: contents }` (`elidex-style/src/ua.rs:109`),
`composed_children_flat` (`anonymous_table.rs:44`, `:62`, `:84`; `elidex-layout-block/src/helpers.rs:360-363`,
`:380-393`), and the wrapper inserted under the host (`:157`, `:166`).

### §4.4 Hypotheses handed to BX-0, as executed tests (`hypotheses.rs`)

| # | Source in the umbrella | Test | Recorded | Control asserted |
|---|---|---|---|---|
| H-bound | §1.5 "Needs a dispatcher" column (this memo's reading of `vm_api.rs:325`, `lifecycle.rs:37`, `lib.rs:323-328`) | at the start of a production `re_render`, is a dispatcher installed? | yes / no | inside an `eval_script` bracket: yes |
| H2 | §9 "The MutationObserver record path was not traced" | M9, with the observer registered by script and records read after the checkpoint | records from the pass | script edit → records |
| H3 | §5.3 "Hit results" last sentence; record §9.1 #3 | `PipelineResult::hit_test` at a point inside generated text and inside an anonymous cell's padding | whether the hit entity carries `PseudoElementMarker` / `AnonymousTableMarker`; the hover chain's first entity | a point in author text → its Text / element |
| H4 | record §9.1 #6 (the C-version base reading) | version before / after `re_render` on (G), twice with no DOM change; the content state's `last_render_dom_version` comparison (`content/event_loop.rs:445`) | advances per pass; whether the next tick compares equal | a script edit → the comparison is unequal |
| H5 | §5 "Routed" (c): "Whether layout lays out a replaced element's children today" | `<img>`, `<input>` and `<video>`, each given a child element by script, then laid out | whether the child holds `LayoutBox` or a fragment (geometry seam) | the same child under a `div` → laid out |
| H6 | §7 proposal 1 facets | (i) after a run is removed and the table is laid out again, whether a wrapper loses its parent and whether `root_entities()` yields it; (ii) `cell.parentNode.tagName` after layout of (T); (iii) `p.matches(':empty')` (Selectors 4 §13.2 `:empty` pseudo-class) after a style pass on (G); (iv) the accessibility tree has a `TextRun` "x" under `p`, and the name of `<span role=button>` with `::before` "x" / `::after` "z" around "y" (ACCNAME 1.2 §4.3.2 Computation steps, the umbrella's §3 row) | each value | (ii) / (iii) before any pass; (iv) a real child "x" |
| H7 | §3.1 adjacent surface (PM 12-12: `Text.wholeText` is in the list) | `<p>y</p>` with `p::before { content: "x" }`; `p.lastChild.wholeText` (DOM §4.11 Interface Text, `#dom-text-wholetext`) before and after a style pass (`GetWholeText`, `elidex-dom-api/src/char_data/char_data_handlers.rs:58`) | the string | two author Text siblings → joined |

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
1. The checker's classifier runs over the widened expression of §1.4 and the five paths. Its reader census
   (`.claude/tools/render_constructs_reader_census.py`, in BX-0 the checker's `--reader-census` mode) writes `docs/audits/2026-12-render-constructs-reader-census.tsv` (NEW). The precedent for an audit
   record beside a gate is `docs/audits/2026-07-layoutbox-reader-inventory.md`.
2. One row per production line, with the columns `path`, `line`, `accessor`, `direction` (child / parent / order),
   `crate`, `family` (layout / paint / hit / style / a11y / shell) and `known_member`. The last column holds the
   umbrella's §5.3 known-member class (raw child, "is root", membership / ancestor walk, five-helper,
   accessibility, hit-result consumer), or `-`.
3. The header records the base sha, the command and the counts (108 at `2271f123`, §1.4). The sha is the commit measured, so
   it is the parent of the commit that holds the file.

**What BX-0 does not do.** It does not judge "moves onto the entry" against "stays DOM-keyed": that is BX-2's memo's
(umbrella §5.3). Nor does it apply the two by-rule classes (the style phase; accessibility's document semantics):
BX-2 marks them. The TSV is a measurement at BX-0's head, and BX-2's memo re-runs the mode at its own base
(umbrella record §9.1 #5). It is not ratcheted: freezing BX-2's input would make BX-2 edit a file it does not own. PM
1833 froze the K rows only (§4.1).

**Census controls.** #1062 retired the block formatter's unconditional root check and moved the table check into a condition, leaving 17 live members.
The umbrella's 18 known members at the snapshot (§5.3) and `elidex-a11y/src/tree.rs:49` and `names.rs:128`
(`composed_children`; it is `:126` at the umbrella's `78c34407`, which rev 2 copied) each appear once
in the TSV at their base lines (`tree.rs:133` and `:230` of the umbrella are `:134` and `:231` at `2271f123`). The 10 widening lines of §1.4 appear. No line of a `#[cfg(test)]` item appears;
`hit_test.rs`'s test module is the named case.

### §4.6 The §6 cells

**Which cells BX-0 can write.** Classified by whether the umbrella's required observable is expressible on today's
public surface (script, DOM API, display list, hit result, accessibility tree, geometry seam, entity counts) or
needs a type a slice has not landed. This is a reading of the umbrella's §6 wording; the PR confirms each when it
writes it. A cell found not expressible moves to group C with its slice as receiver; that is recorded in §8 and
named in the PR body.

| Group | Cells | BX-0 lands |
|---|---|---|
| A — whole observable expressible today (25) | C-title, C-rows, C-gen, C-range, C-ce, C-mo, C-focus, C-version, C-iter, C-reach-script, C-hit, C-hit-stale, C-host-gen, C-order-res, C-scroll-gen, C-empty-cell, C-root, C-abs-gen, C-a11y-gen, C-a11y-anon, C-a11y-contents, C-a11y-section, C-a11y-labelledby-hidden, C-roots, C-tbl-walk (the hint is on `main`: `get_cellpadding_hints`, `elidex-dom-compat/src/presentational.rs:648`, called at `:189`, walks `get_parent` from the cell up to four levels, `:650-675`; red today while an anonymous `tr` sits on the walk, receiver BX-4) | the whole cell |
| B — part expressible today (13) | C-reach, C-xy, C-slot (DOM parents, public answers, slot facts); C-attr, C-slot-gen, C-fallback-gen, C-counter-nobox, C-none-self (rendered text / display-list parts); C-idem (entity-creation count); C-replaced-gen (accessibility part, and its box part, which also carries C-idem's replaced sub-case: over style × 0/1/2 and layout × 1/2, zero pseudo box entities created in any pass, none derived, and none is reclaimed, umbrella `:829`–`:830`); C-unassigned-gen (DOM parent); C-teardown (reads with held IDs); C-probe (tree-write part, by `EntryCounter` and version) | the expressible part; the rest is written by the cell's slice |
| C — needs a type no slice has landed (12) | C-cold, C-frag, C-neutral, C-authority, C-none, C-window, C-reprepare, C-copy-writer, C-anim-target, C-anim-sample-none (both rows), C-gcs-pseudo (its read is the slot `#11-get-computed-style-pseudo-element`'s) | nothing; the slice's memo writes it |

**Where.** `crates/shell/elidex-shell/src/render_constructs_cells/` (NEW): `mod.rs` with the umbrella's fixtures as
builders, and one file per owning slice (`bx1.rs`, `bx2.rs`, `bx3.rs`, `bx4.rs`, `bx5.rs`). Each producer slice then
touches its own file, and none of them approaches 1000 lines. A cell owned by two slices (C-hit, C-range, …) has one
test per slice part, in each slice's file. A two-slice cell under one name is the half-and-half state umbrella §5
forbids.

**Form (PM 1833, rev 1's OQ-1 decided as (a)).** Every cell asserts the umbrella's required observable (J-cell),
never today's value. A cell that is green today is a regression test and runs normally; C-a11y-contents and
C-a11y-section are expected green. A cell, or a slice part of a cell, that is red today is the same test carrying
`#[ignore = "#11-render-constructs-in-dom-tree <cell>: passes once <receiver> lands"]`, where `<cell>` is its
umbrella §6 name and `<receiver>` is what makes it pass. That is a slice (BX-1…BX-5), a `#11-` slot ID that the cell's
§6 row names, or `plan:<stem>` (PM 1833 form, receiver field widened, plan-review R1 A3-1, PM informed). The
checker lints the attribute (§4.1, "Cell lint", rules L1–L3; its tests §4.2, C-cell, M-cell, M-recv, M-scope and
M-landed). The `#[ignore]` is removed in the commit that lands its receiver, whose signal depends on the receiver
(J-shrink × J-cell):
- BX-3, BX-4: the cutover commit that deletes the slice's rows; rule L3 flags a remaining `#[ignore]`.
- BX-5: the commit that deletes the allowlist file; rule L3 flags it.
- BX-1, BX-2: their cutover commits, which delete no row; the slice's memo removes the attribute, and rule L3 flags
  any left at the first landing of BX-3 or BX-4.
- A slot or a plan: the commit that closes the slot or lands the plan, outside the allowlist; that slot's or plan's
  acceptance is the cell, and the lint cannot see it (§4.1 "What it cannot see"). C-mo is BX-0's own (§6 row: "BX-0 (probe), BX-5 (standing)"): its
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
  2271f123 -- crates` → 0 lines; control: `#[ignore` alone → 15 lines, 14 in
  `elidex-api-crypto/src/tests/rsa/measure.rs` (the measurement harness) and 1 in a doc line of `rsa/mod.rs:18`. Rev 1's other candidate, the known-defect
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
- A-1. The ratchet exits 0 on the head with 28 rows (12 in `produce`, 16 in `read`), no cell-lint finding and no
  name-ban finding (N1–N3).
  Every control and mutant of §4.2 behaves as stated, and the `tools` job is green.
- A-2. Each §4.3 row and §4.4 hypothesis has run in each regime that applies to it. Either it is measured (its
  producer and control assertions passed, its recorded value is in §8 with the head sha), or all three conditions
  (i)–(iii) of §4.3 "The generic branch" hold, with the test and the §8 line as that paragraph says, or §8 cites the
  PM's ruling for that row.
- A-3 (J-neutral). The checker's classifier, run over `git diff origin/main...HEAD -- '*.rs'`, finds no added line
  outside a test item. Every added `.rs` file is reached only through a `#[cfg(test)]` declaration.
- A-4. Every contradiction of §4.4 is named in the PR body with its receiver; no slice text is changed by BX-0.
- A-5. The TSV of §4.5 exists, its controls pass, and its header carries the sha it was measured at (§4.5), with the
  crates tree unchanged from there to the head.
- A-6. Groups A and B are written; each red cell carries the `#[ignore]` form of §4.6 and passes the cell lint.
  The red-first run's per-cell result (red / green) is in §8, and no cell that carries the attribute was green.

**Rollback.** BX-0 is test tooling and tests: reverting its PR restores the base, with no production state to
migrate. If the ratchet misfires on `main` after landing, revert the checker and its allowlist together. Patching
the allowlist would break J-shrink. Re-landing: the Layout lane opens a new PR under the same umbrella row, with
the fix and a delta to this memo that names the misfire, and the delta takes a Step 4.5 focused re-review. Until
it lands, the producer slices do not start their cutovers (they delete rows of a file that is absent).

**Breadth and split.** One PR: four deliverables of one row, no production code, and K = 2. If the cells' diff makes
the PR exceed review size, the cells (§4.6) may land as a second PR of the same row. The ratchet and the effects
land first, because the cells' red-first run cites the effects' fixtures.

## §6. Questions for the PM (none open)

Rev 1's two were decided by PM 1833: the `#[ignore]` cell form (§4.6, §4.1 "Cell lint") and the `read` section
freezing K1–K8 (§4.1, §1.3). Every K row's deleting slice is derived from the umbrella (§1.3 table), and is in
`FROZEN`.

**For information (A3-1).** The PM 1833 cell form's receiver field is widened. It now takes a BX slice, a `#11-` slot
ID or a named plan, and the lint validates which kind it is (§4.1 rule L2). The cause: umbrella §6 gives some
sub-cases a receiver that is not a slice (C-roots, C-replaced-gen, C-idem, C-a11y-gen's `button`).

**Decided: OQ-1, the out-of-path callee slot (A5-1), PM 1839.** The PM registered
`#11-render-tree-write-through-out-of-path-callee` (Gap; Owner Layout; Re-eval-date 2026-12-31) with rev 3's draft
as its text: the ratchet sees a render-phase tree write only where a writer token stands in the five rendering
paths, so a function, trait method or `macro_rules!` defined outside them that calls a tree writer, called from a
rendering path under its own name, passes it green, and BX-5's "empty and absolute" would then hold while the write
exists. BX-0 has not searched for such callees at the base; that census is the slot's. Partial cover today: M0 and
BX-5's standing check, on their fixtures; no static cover. It is distinct from
`#11-ecsdom-raw-mutation-primitive-encapsulation` (PM 1450) and `#11-ecs-component-write-capability` (X32). The PM
added one sentence, recorded here: if the close condition chosen is "render phases run on a DOM view with no tree
writer", it goes to the architect first, because it touches X32's (`#11-ecs-component-write-capability`) writer
contract and the umbrella's direction. The slot is the receiver in §4.1 "What it cannot see".

No question is open.

## §7. Not verified in this draft

- Nothing was executed except `git grep`, the probe of §1.1, webref and the umbrella checker (last bullet). Every
  count in §1 is a static measurement at `2271f123`. The §4.3 / §4.4 outcomes are the umbrella's readings and this
  memo's H-bound reading, all hypotheses until the PR runs them.
- The probe of §1.1 is not the checker. Its known limits are no `cfg_attr` handling and inline `mod` with `#[path]`
  not resolved relative to the inline module. The checker's mutants (§4.2) are where those are pinned.
- Group membership in §4.6 is a reading of the umbrella's §6 wording, not a per-API check.
- Whether `PipelineResult::eval_script`'s bracket covers an animation frame or the content loop's render was not
  traced beyond `lib.rs:323-328`. H-bound measures it.
- Not read: whether the style pass generates `option::before` inside a `select` (M4). Its producer-ran assertion
  decides; if it fails, the row is a (t1) candidate of §4.3 "The generic branch", conditions included. (M8's question
  is read: `details` is `display: block`, `elidex-style/src/ua.rs:18-20`, and `layout/mod.rs:139-148` runs
  `ensure_table_wrappers` for a block parent.) Once CV-details gives `details` its UA shadow tree and `SummarySlots`,
  whether its slots get a `ComputedStyle` and a prepared projection before layout (M8; the path to the W row is read,
  §4.3): decided at the re-measure in CV-details, the receiver.
- Not checked: that `scripts/rust_lex.py` loads by path from both `scripts/` and `.claude/tools/` under
  `python-suites.sh`'s offline regime. It is the precedent's mechanism (`test_ecs_mission_ratchet.py:19-20`) and is
  checked in the PR.
- **No mechanical check of this memo's tables.** This memo is not in the family of
  `.claude/tools/plan-memo-umbrella-check.py`: its header ("WHERE THIS RUNS", `:76-81` at `b0a270cd`) says `SCHEMAS`
  matches one document family's exact header rows and any other plan memo exits 2. On this memo it exits 2 with
  `no table matched schema` for `citation`, `stub`, `slice` and `slot` (run 2026-12-13 at `b0a270cd`), which means
  **unscanned, not clean**. The umbrella records the same of itself (§9, `:990-992`), and its §7 row (`:872`)
  routes the gap to the CI / tools lane. That row is this memo's receiver too; until it is closed, plan-review reads
  the rows.

## §8. Results (filled in by the BX-0 PR at its head)

Effects and contract cells remeasured at `bac66e923a1cb00a62ba13d8fac7cdcd8d1ff03e` after BF-1. The fixtures share a font family list across platforms. M7 uses a table host because BF-1 skips assigned nodes under ordinary blocks. The test checks that the shadow root receives the anonymous row. C-slot retains the block case.

### Effects and hypotheses

`cargo test -p elidex-shell --all-features render_constructs -- --nocapture --test-threads=2` ran 41 tests successfully with 35 contract cases ignored. The following lines are sorted by row. M4 base URL and handler attributes are via M0. The producer and applicable positive-control assertions passed.

```text
BX0 H-bound R-frame G false
BX0 H-bound R-frame T false
BX0 H2 R-bound G 0
BX0 H2 R-bound T 0
BX0 H2 R-frame G 0
BX0 H2 R-frame T 0
BX0 H3 R-frame G target=Some(11v1) pseudo=true anonymous=false hover=Some(11v1)
BX0 H3 R-frame T target=Some(14v1) pseudo=false anonymous=true hover=Some(14v1)
BX0 H4 R-frame G before/after/equal=[(11, 13, true), (13, 15, true)]
BX0 H5 R-frame img box/fragment=(true, true)
BX0 H5 R-frame input box/fragment=(false, false)
BX0 H5 R-frame video box/fragment=(true, true)
BX0 H6 R-frame G empty=false text_run=true name="x y z"
BX0 H6 R-frame T live=true parentless=false root=false parent=TR
BX0 H7 R-frame G y->xy
BX0 M0 R-bound G insert/remove/text/replace/split/merge/attr/clone/adopt=[1, 0, 0, 0, 0, 0, 0, 0, 0]
BX0 M0 R-bound G-empty insert/remove/text/replace/split/merge/attr/clone/adopt=[1, 0, 0, 0, 0, 0, 0, 0, 0]
BX0 M0 R-bound T insert/remove/text/replace/split/merge/attr/clone/adopt=[7, 4, 0, 0, 0, 0, 0, 0, 0]
BX0 M0 R-frame G insert/remove/text/replace/split/merge/attr/clone/adopt=[0, 0, 0, 0, 0, 0, 0, 0, 0]
BX0 M0 R-frame G-empty insert/remove/text/replace/split/merge/attr/clone/adopt=[0, 0, 0, 0, 0, 0, 0, 0, 0]
BX0 M0 R-frame T insert/remove/text/replace/split/merge/attr/clone/adopt=[0, 0, 0, 0, 0, 0, 0, 0, 0]
BX0 M1 R-bound G true/1/true/1->true/2/true/2
BX0 M1 R-bound T true/1/true/1->true/1/true/1
BX0 M1 R-frame G no-control: Range detached at unbind before and after render; receiver: unbind umbrella C4
BX0 M1 R-frame T no-control: Range detached at unbind before and after render; receiver: unbind umbrella C4
BX0 M2 R-bound T true/DIV/false->false/TABLE/false
BX0 M2 R-frame T no-control: NodeIterator detached at unbind before and after render; receiver: unbind umbrella C4
BX0 M3 R-bound T 4 "DCDC"
BX0 M3 R-frame T 0 ""
BX0 M4 R-bound G sentinel_survived=false
BX0 M4 R-frame G sentinel_survived=true
BX0 M5 R-bound T focused=true->false
BX0 M5 R-frame T focused=true->false
BX0 M6 R-bound G author=9->11 new_child=absent->0
BX0 M6 R-bound T author=16->28 new_child=absent->28
BX0 M6 R-frame G author=9->11 new_child=absent->0
BX0 M6 R-frame T author=16->28 new_child=absent->28
BX0 M7 R-bound T 1/true/true/0->0/false/false/0
BX0 M7 R-frame T 1/true/true/0->0/false/false/0
BX0 M8 R-bound T no-control: a parsed details has no shadow root and no SummarySlots; receiver: CV-details
BX0 M8 R-frame T no-control: a parsed details has no shadow root and no SummarySlots; receiver: CV-details
BX0 M9 R-bound G 0
BX0 M9 R-bound T 0
BX0 M9 R-frame G 0
BX0 M9 R-frame T 0
```

PM 1930 accepted the generic branch (t2) for M1 (T, G) and M2 (T) under R-frame. Each getter works in its creating bracket and reports detachment both before and after the render in separate brackets. VM unbind clears the state in `vm/lifecycle.rs:49–57`. R-bound keeps the live objects throughout the measurement and the positive control. M8 uses the t2 case in §4.3 in both regimes.

If C4 lands first, it makes the detachment assertion fail and its PR remeasures the affected R-frame cases. If BX-3 removes the G producer or BX-4 removes the T producer first, that slice removes the corresponding R-frame cases because there is no longer a producer to measure.

H5 contradicts the assumption that the replaced origin suppresses child layout for img and video. Both children have a box and a fragment. The input child has neither. The receiver is the BX-3 predicate memo (§4.4). Both H3 hit targets are render-only, M9 yields zero records, and the measured dispatcher effects occur under R-bound. H6 finds a live wrapper still attached to its parent and absent from the root set. H4 records two version advances while the next tick still compares equal.

### Contract cells

`cargo test -p elidex-shell --all-features render_constructs_cells -- --include-ignored --test-threads=2` ran all 57 slice cases. At 350c393c this gave 40 failures and 17 passes. After review BX-2 checks only the principal hit, leaving the generated and anonymous expectations in BX-3 and BX-4. BF-1 also makes C-roots (pool), C-slot, C-range (table) and C-focus pass. The new run has 22 regular passes and 35 expected failures, all ignored in the normal suite. All 25 group A and the expressible portions of all 13 group B cells are represented. No cell moved to C. The C-hit wheel sub-case follows PM 1918 in §4.3. The C-root explicit-table control uses the same CSS display roles as its test so the table element’s default inset cannot affect the comparison.

Layout BF-1 (#1068) restores the original X and Y identities after append and prepend. C-xy retains the same IDs for X, XY and WXY over two passes each. Glyph placement, document membership, accessibility roles and hits match the explicit-row control. Only the parent differs, so BX-4 keeps this cell.

The case prefix identifies the owning slice. BX-1 repairs stale roots, BX-2 repairs the hit boundary and move, BX-3 removes generated DOM children and BX-4 removes table fixup writes. For the BX-5 standing checks, C-version depends on BX-3 (G) and C-mo and C-roots depend on BX-3 (G) and BX-4 (T). The receiver column preserves the specific slot and plan exceptions required by §4.6.

| Cell | Case | Result | Receiver | Failed observation |
|---|---|---|---|---|
| C-hit-stale | `bx1::c_hit_stale_removed` | green | — | Passes after BX-1. |
| C-roots | `bx1::c_roots_display` | green | — | Passes after BX-1. |
| C-roots | `bx1::c_roots_pool` | green | — | Passes after BF-1. |
| C-roots | `bx1::c_roots_removed_geometry` | red | #11-layout-box-retained-after-display-none | The removed element keeps its LayoutBox. Its fragments (0) and the scroll extent (91.2 px) equal the control's. |
| C-a11y-contents | `bx2::c_a11y_contents` | green | — | — |
| C-a11y-labelledby-hidden | `bx2::c_a11y_labelledby_hidden` | green | — | — |
| C-a11y-section | `bx2::c_a11y_section` | green | — | — |
| C-abs-gen | `bx2::c_abs_gen` | green | — | — |
| C-empty-cell | `bx2::c_empty_cell` | green | — | — |
| C-hit | `bx2::c_hit_boundary` | principal control | BX-2 | The author paragraph or its own text is hit on both passes. |
| C-hit-stale | `bx2::c_hit_stale_move` | red | BX-2 | Hit at the new point returns the destination parent instead of the moved child. |
| C-root | `bx2::c_root` | green | — | — |
| C-teardown | `bx2::c_teardown` | green | — | — |
| C-a11y-gen | `bx3::c_a11y_gen` | red | BX-3 | The accessible label is "x y z" with child separators instead of "xyz". |
| C-a11y-gen | `bx3::c_a11y_gen_button` | red | plan:2026-09-inline-box-predicate | The button name satisfies neither possible IBP classification. |
| C-a11y-labelledby-hidden | `bx3::c_a11y_labelledby_hidden` | green | — | — |
| C-abs-gen | `bx3::c_abs_gen` | red | BX-3 | The generated positioned run paints no glyph where the real first child paints x. |
| C-attr | `bx3::c_attr` | red | BX-3 | The counter resolves to 0 instead of the reset value 2 after the attribute. |
| C-counter-nobox | `bx3::c_counter_nobox` | red | BX-3 | The contents pair loses the x glyph, leaving only 0. |
| C-empty-cell | `bx3::c_empty_cell` | red | BX-3 | The generated-only cell paints neither background nor border. |
| C-fallback-gen | `bx3::c_fallback_gen` | red | BX-3 | The fallback increment is absent in the following counter (0 instead of 1). |
| C-gen | `bx3::c_gen` | red | BX-3 | The empty paragraph gains a first child and text x and ceases to match :empty. |
| C-hit | `bx3::c_hit` | red | BX-3 | The generated text target differs from the origin. |
| C-hit | `bx3::c_hit_click` | red | BX-3 | Click does not focus the origin. |
| C-hit | `bx3::c_hit_hover` | green | — | — |
| C-hit | `bx3::c_hit_stacking` | red | BX-3 | The positioned pseudo does not yield the origin over the competing layer. |
| C-host-gen | `bx3::c_host_gen` | red | BX-3 | Projected text 2 appears without the host's 1 and 3. |
| C-idem | `bx3::c_idem` | red | BX-3 | Restyling changes entity generations. Hidden and display:contents cases retain pseudo boxes. |
| C-none-self | `bx3::c_none_self` | green | — | — |
| C-order-res | `bx3::c_order_res` | red | BX-3 | The after counter does not see the child increment (x00 instead of x01). |
| C-range | `bx3::c_range` | red | BX-3 | The paragraph range offsets move from 1 to 2. |
| C-replaced-gen | `bx3::c_replaced_gen` | red | #11-pseudo-generation-on-replaced-originating-element | The image exposes generated x text and one pseudo box after style. |
| C-root | `bx3::c_root` | green | — | — |
| C-scroll-gen | `bx3::c_scroll_gen` | green | — | — |
| C-slot-gen | `bx3::c_slot_gen` | green | — | — |
| C-unassigned-gen | `bx3::c_unassigned_gen` | green | — | — |
| C-xy | `bx4::c_xy` | red | BX-4 | Only parent identity differs at X, XY and WXY. |
| C-a11y-anon | `bx4::c_a11y_anon` | red | BX-4 | The cell is absent from its author parent's accessible children. |
| C-ce | `bx4::c_ce` | red | BX-4 | The connected custom element logs two disconnect/connect pairs. |
| C-focus | `bx4::c_focus` | green | — | Passes after BF-1. |
| C-hit | `bx4::c_hit` | red | BX-4 | Hit in the margin returns the anonymous cell instead of the author row. |
| C-idem | `bx4::c_idem` | green | — | — |
| C-iter | `bx4::c_iter` | red | BX-4 | The iterator reference moves from the author's DIV to a TABLE. |
| C-probe | `bx4::c_probe` | red | BX-4 | Layout dispatches 11 events and advances the document version from 17 to 28. |
| C-range | `bx4::c_range` | green | — | Passes after BF-1. |
| C-range | `bx4::c_range_title` | red | BX-4 | The Page range leaves its Text and collapses to offset 0. |
| C-reach | `bx4::c_reach` | red | BX-4 | The orphan cell changes parent in both cases. Both cases now retain ACB paint order. |
| C-reach-script | `bx4::c_reach_script` | red | BX-4 | X loses its table parent and both row queries see an extra tr. |
| C-root | `bx4::c_root` | green | — | — |
| C-rows | `bx4::c_rows` | red | BX-4 | The second thead introduces one row. |
| C-slot | `bx4::c_slot` | green | — | Passes after BF-1. |
| C-tbl-walk | `bx4::c_tbl_walk` | red | BX-4 | The cell's direct parent becomes the anonymous row. |
| C-title | `bx4::c_title` | red | BX-4 | Both title strings become empty and Page loses its title parent. |
| C-mo | `bx5::c_mo_entries` | red | BX-5 | Render reaches the dispatcher 11 times even with zero observer records. |
| C-mo | `bx5::c_mo_records` | green | — | — |
| C-roots | `bx5::c_roots` | red | BX-5 | The number of node entities grows from 19 to 22. |
| C-version | `bx5::c_version` | red | BX-5 | The warmed document version advances from 10 to 12. |

### Reader census

`python3 .claude/tools/render_constructs_ratchet.py --reader-census` counted 108 production lines in 42 files (78 child, 28 parent, 2 order). The historical TSV remains pinned to `507e396b`. BF-1 removed `anonymous_table.rs`. The TSV control pins its five retired rows exactly and still checks all other paths against the index. The classifier found zero production lines among the 1,870 nonblank Rust additions.

## §9. Plan-review dispositions

Moved to `2026-12-render-constructs-bx0-census-ratchet-record.md` (§9 there). It is review history, not plan content.
