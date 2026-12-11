# `#11-render-constructs-in-dom-tree` — render-phase constructs are not written into DOM tree relations (umbrella plan-memo)

Revision 2.4.10, 2026-12-12 (rev 2.4.10: `230068b9`, …; rev 2.4.9: `a1427653`, `bee0d3a9`; rev 2.4.8: `11b2ccea`, `aad4168b`, `6e20f3e4`; rev 2.4.7: `efc802c0`; rev 2.4.6: `52ee0cf8`; rev 2.4.5: `fdce1560`; rev 2.4.4: `d5ef306d`; rev 2.4.3: `f7036350`; rev 2.4.2: `fe89c3cb`; rev 2.4.1: `6727ee74`; rev 2.4: `1a9dbf15`; rev 2.3: `11ef2a61`; rev 2.2: `5d831175`; rev 2.1: `267d4c93`; rev 2: `b032e4f3`; rev 1:
2026-12-03, `4632868a`). Base `origin/main` `ffd3c0c7` for the census of §1, which was not re-run for rev 2 … 2.4.10
(BX-0 re-runs it). Every file:line that rev 2.2 … 2.4.10 adds is read at `origin/main` `78c34407` and says so where it stands. Adopted as a program by PM 1383 (architect ruling
`rulings/2026-12-02-render-constructs-in-dom-tree.md` r1 with its second-opinion additions). Owner: rendering, lead
Layout, Codex lane L1. DOM / ECS (L3) owns the ordinary-tree contract and its acceptance tests. This is an umbrella:
it fixes the census, the target model, the invariants and the slice order. It implements nothing. Every slice in §5
gets its own per-PR memo and its own `/elidex-plan-review` (edge-dense rule).

**Rev 2, rev 2.1, rev 2.2 and rev 2.3** fold-in lists are in the record file `2026-12-render-constructs-out-of-dom-tree-record.md` (moved verbatim: the first three at rev 2.3, rev 2.3's at rev 2.4; nothing in them is reopened).

**Rev 2.4 folds in** plan-review R3 on `cff94389` (CRIT 0 / IMP 5 / MIN 15 / FP 2; fixes F1–F20, map in the record's §8.3) and the architect's structural review of rev 2.3 (`reviews/2026-12-render-constructs-out-of-dom-tree.md-cff94389.md` r1, PASS). No slice, owner or edge changes, and nothing rev 2.2 or 2.3 recorded is reopened except two readings: pair data is two facts, the pair's style with the two ordered writers of an element's `ComputedStyle` and the pair's content with one (F4, F10: where rev 2.3's list in the record has the style stage remove "pair data", read "the pair's style"); and F12 reverses rev 2.3's "only generated text is read through the box side" (R2 F2 / F3, in rev 2.3's list in the record): accessibility reads nothing through the box side. I-writer is split by what backs each part (F3); the pair's style resolves under the origin's own `display: none` (F2); accessibility reads generated text from the pair's content, and BX-3 removes the name's separator next to it (F1, F12); the routed items are live text in §5, each with its receiver (F5). Rev 2.4.1 applies the Step 4.5 re-review of `1a9dbf15` (N-1 … N-10; map at the end of the record's §8.3) and PM 1590 / PM 1591: generated text follows box generation and its writer clears it where it did not visit, the outcomes are keyed on the one "does this generate a box" predicate, routed (e) is answered, and X32 is the receiver of the derived copy's writer rule. Rev 2.4.2 applies the second Step 4.5's NF-2, NF-3, NF-4 and NF-6 (contract wording, "a pair that generates no box", the visited-origin removal, the full §2.5 quote). Rev 2.4.3 applies NF-1 / NF-5 of the second Step 4.5 per PM 1595 (`rulings/2026-12-06-replaced-origin-suppression-one-predicate.md` r1, which replaces items 2 and 3 of ruling (b) of PM 1576 with 2′ and 3′ and adds item 6): one "does this pair generate a box" predicate with the replaced suppression inside it, called by every party that asks (§5 "Routed", (c)), on one input per pass. Rev 2.4.4 applies NF3-3 … NF3-6 of the final focused check on `f7036350` (the wording of C-a11y-labelledby-hidden; the visited-origin removal in "One reconciler per fact" and the BX-3 row; C-replaced-gen's instance check is slice 5's; the header clause for rev 2.4.2). Rev 2.4.5 applies NF3-1 / NF3-2 of the final focused check on `f7036350` per PM 1600 (`rulings/2026-12-06-box-generation-predicate-forms-and-inputs.md` r1, which replaces 2′ with 2″ and adds item 7): the predicate is three clauses, each written once — R(X), the element form and the pair form — with the replaced suppression in R; the walking caller passes the parent's R, so a `display: none` ancestor is seen by every caller; each caller uses one function of the one module — a form, or R where 2″-d allows it (§5 "Routed", (c); N4-3). Rev 2.4.6 applies N4-1 … N4-5 of the focused check on `fdce1560` (LC-1c2's memo receives the §4.5 `contents` question; replaced descendants' counters as a rung-2 reading; "one function of the module"; box construction's own-box omission among the element form's callers; `box_generation` takes the parent's R). Rev 2.4.7 applies the pre-push `/code-review` xhigh on `25d7cd4d` (IMP 5 / nit 9; map in the record's §8.3) as the driver decided it: the visited-origin removal is resolution's only (IMP-1); the predicate module is created by the first slice that lands with a caller (IMP-2); BX-1 defines roots positively (IMP-3); the hit boundary's re-prepare is BX-2's to remove (IMP-4; what a hit reads instead is re-decided at rev 2.4.8); "zero versions" means DOM-tree versions and dispatcher events (IMP-5); and the text-characterdata line of `dependency-order.md` v26 / v27 (§5.1). Rev 2.4.8 applies the Step 4.5 check on `efc802c0` (S45-1 … S45-7; map in the record's §8.3) as the driver decided it: IMP-4 is re-decided — condition 2 stays the ruling's text, and the hit boundary is a geometry reader that brings layout up to date before it answers (S45-1, S45-2); the hit changes are named per slice — a removed element stops being a target at BX-1, a moved one is hit at its new place at BX-2 (S45-5, `aad4168b`); the generation rule calls G_pair and does not hold it (S45-3); the creator rule is carried to every party, each form landing with its first caller (S45-4); the `find_roots` fallback under positive roots (S45-6); one term, "rendering root" (S45-7). Rev 2.4.8 also applies the Step 4.5 check on `aad4168b` (N5-2 … N5-7, driver). Rev 2.4.9 applies PM 1740 (`rulings/2026-12-12-layout-publish-entry-bx2-x01.md` r1, N5-1): one entry publishes layout, shared with X01 as a contract (§5.1, §5.3, §7 proposal 11), and the Step 4.5 check on `a1427653` (N6-1 … N6-7; map in the record's §8.3). Rev 2.4.10 applies items 3–6 of the pre-push `/code-review` round 2 on `f0431c6b` as the driver decided them (map in the record's §8.3): the initial build becomes a caller of the one entry that publishes layout (§4); the predicate module reads the rendering root through one accessor (§5 "Routed", (c)); BX-1's second named change, a removed element's retained `LayoutBox`, has the PM 1561 slot as receiver (§5 BX-1, C-roots); the Document is a box member and the box root (§4, §5.4, C-root). Its items 1–2 apply PM 1745 (`rulings/2026-12-12-box-generation-predicate-base-case-and-replaced-gate.md` r1, A–F, which corrects 2″-a of PM 1600 and withdraws its "text nodes are outside the predicate"; 2″-b/c/d and item 7 stand, input (iii) reworded): R(rendering root) = true and G_el has no root branch; a third form, the Text form G_text (in the flat tree ∧ R(parent)), with box construction's Text members as its caller; R's replaced clause reads IBP's one answer, F4 minus I1's exemption, written in IBP only (§4, §5 "Routed", (c), §5.1, §7). It also applies N7-1, N7-3, N7-5 … N7-7 and N7-4's wording of the Step 4.5 check on `d92e9568` (map in the record's §8.3): Text members carry no `ComputedStyle` either; the rendering-root accessor keeps returning the Document `create_document_root` registered until the browsing-context slot; "every entry" becomes the one entry and its callers. It also applies PM 1749 (`rulings/2026-12-12-paged-entry-not-publishing.md` r1, N7-2; `rulings/2026-12-12-box-generation-predicate-cause-homes.md` r1, N7-4's count and G_el's condition, N7-8, N7-9; `dependency-order.md` v39): the paged path is a separate entry that does not publish, and §4 writes two rules, "one entry publishes layout" and "box construction is a phase of every caller that runs layout"; on exit the paged entry invalidates the screen pass and the box relation's view, the style generation included, and its overwrite of shared components has the receiver `#11-paged-layout-overwrites-shared-components` (§4, §5 BX-2, §5.1, §5.3, §5.4, C-window, C-reprepare, §7); the predicate is written as four parts (M, S, C, R) and three forms, the count is out of the invariant, G_pair and G_text ask M too, and a Text-only cause goes in S(Text), empty today (§4, §5 "Routed", (c), §5.1, §7; the second opinion the PM asked for is pending). It also applies N8-1 … N8-3 of the Step 4.5 check on `2ed8ac37` (map in the record's §8.3): the paged exit closes the exposure of the published products only, and the overwritten components' own readers (script getters until X01, `getComputedStyle`, `re_render`'s transition baseline, whose home between ruling items 3 and 4 is with the architect) are the overwrite slot's; today's invalidation covers geometry writes only, and the zero-write early return is a fixture of BX-2's per-PR plan (§4, C-window, §7).

Slice IDs use the prefix `BX-` (box tree). `RC-` is taken by the Range contents program.

## §0. Frame

**The defect.** Style and layout write the DOM tree relation (`TreeRelation`, the one parent / sibling component of
`EcsDom`). Table fixup creates real `tr` / `table` elements and moves author nodes under them. `::before` / `::after`
are created as DOM Text nodes and linked as first / last child of their originating element. A DOM read therefore
answers differently depending on whether a render pass has run, and a render pass alone fires the DOM mutation
subscribers.

**Authority.** The specifications already separate the two trees, so rung 1 (spec) decides the direction:

- CSS Display 3 §1 Introduction: the box tree is "an intermediary structure" generated from the element tree; an
  anonymous box "is not associated with any element" and anonymous boxes "only exist in the box tree".
- CSS Tables 3 §2.2.1 Fixup Algorithm: stage 1 discards *boxes* "as if they were display:none"; each generation rule
  of stages 2 and 3 generates an anonymous *box* around a sequence of *boxes* (stage 3 rule 3: around each
  table-root). No stage names a node.
- CSS Pseudo 4 §4.1: `::before` / `::after` "generate boxes as if they were immediate children of their originating
  element". CSS Pseudo 4 §4: tree-abiding pseudo-elements "always fit within the box tree".
- CSS Display 3 §2.5: `display: contents` and `none` are "solely rendering-time effects"; markup-based relationships
  are not affected.

Rung 2 (elidex principles) decides the representation: two relations over one entity set are two components, each
with one writer per phase (ECS-native first; Concurrency by ownership and phases; ScriptSession as the sole
Script↔ECS boundary). No rung-3 evidence is used anywhere in this memo.

**Exit criterion (ruling, adopted).** No path creates, enumerates or moves a render-only entity as an ordinary DOM
node. `#11-anonymous-table-fixup-source-preservation` does not close by fixing `title.text` alone.

**Non-goals.** (a) Anonymous boxes that are not entities today (anonymous block boxes, anonymous flex / grid items,
line boxes) stay internal to their formatting context; this program does not give them identity. If one later needs
identity it uses the relation of §4, not a new mechanism. (b) `ListItemMarker` is already a component on the
list-item element and is the form this program generalises; `::marker` as a styleable box is not in scope (its text
in the accessible name is a separate obligation with its own receiver, §3 ACCNAME row).
(c) `ShadowRoot` stored as a child and hidden by accessors belongs to the tree-model program (X10). (d) Writes of
`ComputedStyle`, `LayoutBox` and other non-relation components on author entities are not tree-relation writes.
(e) Paged-media margin-box counters stay in render (`generated_content.rs` module doc).

## §1. Census at `ffd3c0c7`

Line numbers in §1.1, §1.2, §1.4 and §1.5 are those of `ffd3c0c7`. They have drifted at `78c34407` (for example W11
is `elidex-layout-table/src/lib.rs:363`, W12 `pseudo.rs:17`, E4's marker write `pseudo.rs:74`; read 2026-12-06) and
are not rewritten here: BX-0 re-runs the census at its base. §1.3 was re-read at `78c34407` for rev 2.2.

**Counting rule.** A site counts as production when it is not inside a `#[cfg(test)]` item: neither inside an
inline `#[cfg(test)] mod … { … }` nor in a module whose declaration is `#[cfg(test)] mod x;`. The pathspec
`':!*test*'` excludes test *files* only, so a raw `git grep` count includes inline test modules. Each site below was
checked against the enclosing module extent (test-module opening line, and that the module's closing brace is the
last top-level `}` of the file).

Verified 2026-12-03 via `git grep -n -E '\.(append_child|insert_before|insert_children_before|insert_fragment_children|remove_child|replace_child|adopt|destroy_entity|despawn_subtree|begin_detached_fragment|finish_detached_fragment|attach_shadow)\(' origin/main -- crates/layout crates/css crates/core/elidex-render ':!*test*'`,
widened from the ruling's four verbs with the public writer API of `crates/core/elidex-ecs/src/dom/tree/` (`mutation.rs`,
`teardown.rs`) and `dom/shadow.rs`. `detach`, `link_node`, `update_rel` and `clear_rel` are `pub(super)` and have no
caller outside `elidex-ecs`. Control: the ruling's own expression reproduces its per-file figures exactly
(30 / 15 / 8 / 7 / 5 / 5 / 3 / 2 / 1) and returns 4 lines for `grid.rs` `append_child` (236, 247, 433, 479); the same
expression without the test exclusion returns 900 lines in 103 files under the three paths.

### §1.1 Production tree-relation writes by a render phase — 15 sites in 4 files (verified 2026-12-03, expression and rule above)

| # | Site | Phase | What it builds | What the write does to the DOM |
|---|---|---|---|---|
| W1 | `crates/layout/elidex-layout/src/layout/anonymous_table.rs:106` `insert_before(parent, c, anon)` | layout (`dispatch_inner`, `layout/mod.rs:148`; runs for probes too) | unpack a pooled anonymous `table` | moves previously wrapped author children back under `parent` |
| W2 | `anonymous_table.rs:108` `remove_child(parent, anon)` | layout | pool | detaches the wrapper element; an unused pool entry stays parentless and is never destroyed |
| W3 | `anonymous_table.rs:156` `insert_before(parent, entity, children[0])` | layout | reuse wrapper | relinks a pooled wrapper before the run's first child; `children` comes from `composed_children_flat`, so the anchor may not be a DOM child of `parent` and the failure is discarded (`let _ =`) |
| W4 | `anonymous_table.rs:165` `insert_before(parent, w, children[0])` | layout | new anonymous `tr` / `table` element | inserts a real element (created at `:161`) as a child of an author element; same discarded failure |
| W5 | `anonymous_table.rs:170` `append_child(wrapper, child)` | layout | CSS Tables 3 §2.2.1 stage 3 wrappers | reparents each author node of the run under the wrapper |
| W6 | `crates/layout/elidex-layout-table/src/grid.rs:236` `append_child(anon, c)` | layout (`wrap_non_matching_children`) | stage 2 anonymous row / cell | reparents an author run |
| W7 | `grid.rs:247` `append_child(anon, c)` | layout | stage 2, trailing run | reparents an author run |
| W8 | `grid.rs:433` `append_child(parent, anon)` | layout (`find_or_create_anonymous`) | new anonymous element | inserts a real element (created at `:431`) |
| W9 | `grid.rs:479` `append_child(parent, anon)` | layout (`take_or_create_anonymous`) | new anonymous element | inserts a real element (created at `:477`) |
| W10 | `grid.rs:488` `remove_child(entity, child)` | layout (`detach_all_children`) | wrapper reuse | detaches every author child of a reused wrapper; a child not re-appended stays parentless (the ledger's X / Y reproduction) |
| W11 | `crates/layout/elidex-layout-table/src/lib.rs:368` `append_child(anon_row, cell)` | layout (`layout_table`) | anonymous row for direct cells | reparents author cells |
| W12 | `crates/css/elidex-style/src/pseudo.rs:18` `destroy_entity(child)` | style (`walk.rs:151`, `:263`) | stale `::before` / `::after` | removes a DOM Text child on every style pass |
| W13 | `pseudo.rs:78` `insert_before(entity, pe_entity, fc)` | style (`walk.rs:185`) | `::before` | inserts a DOM Text node as first child |
| W14 | `pseudo.rs:80` `append_child(entity, pe_entity)` | style | `::before` on an empty element | inserts a DOM Text node |
| W15 | `pseudo.rs:84` `append_child(entity, pe_entity)` | style | `::after` | inserts a DOM Text node as last child |

By crate: `elidex-layout` 5, `elidex-layout-table` 6, `elidex-style` 4, `elidex-render` 0. Paint writes nothing.
`elidex-shell` and `elidex-a11y` have no production hit for the same expression (complement run over
`'crates/**/src/**'`: 450 lines; production hits fall in `elidex-dom-api`, `elidex-script-session`, `elidex-ecs`,
the two parser crates, `elidex-form` and the three crates above).

### §1.2 Production creation and marking of render-only entities — 4 creators, 4 marker writes, 1 content write

Verified 2026-12-03 via `git grep -n -E '(create_element|create_text|create_comment|create_document|world_mut\(\)\.spawn|\.spawn\(|spawn_node)[_a-z]*\(' origin/main -- crates/layout crates/css crates/core/elidex-render crates/shell crates/dom/elidex-a11y ':!*test*' ':!*/benches/*'`
(212 lines; 4 production after the counting rule and after dropping `vello_backend.rs:159` `create_texture`) and
`git grep -n -E 'AnonymousTableMarker|PseudoElementMarker' origin/main -- 'crates/**/src/**' ':!*test*'`.

| # | Site | What it creates |
|---|---|---|
| E1 | `anonymous_table.rs:161` `create_element_with_owner(tag, …)` + `:164` `AnonymousTableMarker` | a DOM element with tag `tr` or `table`, a `NodeKind`, a node document |
| E2 | `grid.rs:431` + `:432` marker | same, tag from the caller (`tr` at `lib.rs:366`, `grid.rs:154`) |
| E3 | `grid.rs:477` + `:478` marker | same |
| E4 | `pseudo.rs:69` `create_text_with_owner(String::new(), owner)` + `:71` `PseudoElementMarker` | a DOM Text node |
| E5 | `generated_content.rs:172` `insert_one(entity, TextContent(text))` | writes the generated string into the DOM CharacterData component of E4's node |

Because E1–E3 are ordinary elements they are enumerated by `query_by_tag` (`navigation.rs:402`), tag-based
collections and selectors, and a script can reach one through `parentNode` and obtain a wrapper for it.

### §1.3 Readers that already compensate for render-only nodes in the DOM tree — 11 sites at `78c34407` (verified 2026-12-06 via the marker `git grep` of §1.2 at that commit; 9 at `ffd3c0c7`, verified 2026-12-03 the same way)

These exist only because §1.1 / §1.2 put render constructs in the tree. They are the reader-side form the ruling
rejected as a design (option C) and that plan #832 ratified as P2's interim. Each is deleted by the slice that removes
its producer. K1–K6 are the rows of `ffd3c0c7` (nine hits there) at their `78c34407` lines, where K2 has 3 hits for 2;
K7 is new: 10 + 1 = 11.

| # | Site | Layer | What it filters |
|---|---|---|---|
| K1 | `crates/core/elidex-ecs/src/dom/tree/mutation.rs:227` | ECS tree writer | pseudo children do not trigger `evaluate_summary_slots` (#832 "Generated pseudo links") |
| K2 | `crates/core/elidex-ecs/src/dom/slot/mod.rs:60`, `:254`, `:294` | ECS slot | pseudo nodes are not slottables |
| K3 | `crates/core/elidex-ecs/src/dom/slot/mutation.rs:155`, `:206` | ECS slot | pseudo links bypass slot assignment and fallback signals |
| K4 | `crates/dom/elidex-dom-api/src/char_data/document_props.rs:257` | DOM API | `child_text_content` skips pseudo Text |
| K5 | `crates/css/elidex-style/src/walk.rs:73` (`is_generated_pseudo`, `:72`) | style | the walk skips them (`:320`); shadow stylesheet text excludes them (`:502`); `walk.rs:151-154` removes them before cascade "so :empty and other structural pseudo-classes don't see generated content children" |
| K6 | `crates/layout/elidex-layout-block/src/inline/collect.rs:293`, `crates/core/elidex-render/src/builder/inline.rs:205` | rendering | consume the pseudo's text and style (legitimate readers; they move to the provenance of §4) |
| K7 | `crates/core/elidex-ecs/src/dom/slot/evidence.rs:150` (`can_preserve_pseudo_projection`) | ECS slot | decides whether linking a childless pseudo Text preserves a prepared projection; added after `ffd3c0c7`, so it is not in the 9 |

Not counted as a compensating reader: `generated_content.rs:159`, the marker test that selects E5's write target. It is
part of the producer and leaves with E5.

No DOM-layer code reads `AnonymousTableMarker`; anonymous table elements are fully visible to DOM readers.

### §1.4 Corrected claims

| Claim | Where | Measured |
|---|---|---|
| `elidex-style/src/slot.rs` 30 | ruling "事実"; PM 1393 (1) | 0 production. The module is declared `#[cfg(test)] mod slot;` (`elidex-style/src/lib.rs:22-23`); the file is a test module |
| `elidex-layout/src/intrinsic/mod.rs` 15 | same | 0 production. All 15 are inside `#[cfg(test)] mod tests` (`:20-21` to EOF `:462`) |
| `elidex-style/src/generated_content.rs` 8 | same | 0 production tree writes (test module from `:224-225`). Its production write is E5 |
| `elidex-layout-block/src/paint_order.rs` 7 (`:246`, `:325`, `:326`, `:343`, …) | same | 0 production (test module from `:187-189`) |
| `elidex-render/src/builder/walk.rs` 2 | ruling | 0 production (test module from `:796-797`) |
| `anonymous_table.rs` 5, `grid.rs` 5, `lib.rs` 1, `pseudo.rs` 3 | ruling | confirmed production; `pseudo.rs` is 4 with `destroy_entity` (`:18`) |
| `PseudoElementMarker` has two raw writer sites (`generated_content.rs:446`, `pseudo.rs:71`) | PM 1385 | one production site (`pseudo.rs:71`); `:446` is a fixture |
| Line numbers `grid.rs:231-246`, `lib.rs:298` / `:393`, `generated_content.rs:160`, `navigation.rs:426` | ruling @ `834023bb`, ledger | at `ffd3c0c7`: `grid.rs:236` / `:247`, `lib.rs:368`, `generated_content.rs:172`, `root_entities` at `navigation.rs:436` |

L1's reader-projection plan (head `8a935153`, "PM 1393 writer census") reached the same production / fixture split
independently. PM 1393 condition (1) is met by §1.1 as the shared population: production writers are W1–W15 only.

### §1.5 What one render-phase write triggers (the ruling's open fact) — static reading, not executed

Read at `ffd3c0c7`: `tree/mutation.rs:46-142`, `:191-221`, `:543-606`, `:623-741`, `:784-809`; `dom/mod.rs:256-275`;
`crates/script/elidex-js/src/vm/consumer_dispatcher.rs:152-164` and the `handle` arms of each consumer.

`append_child` / `insert_before` of an already-parented node runs `adopt_for_insert` → `detach_with_hook` (detach,
`rev_version(old_parent)`, `fire_after_remove`, `slot_children_changed`) → `link_node` (`slot_link_changed`) →
`rev_version(parent)` → `fire_after_insert` → `evaluate_summary_slots(parent)` unless the child is pseudo-marked.
A newly created wrapper's first insertion has no Remove.

| Effect | Path | Needs a dispatcher (`Vm::bind`)? |
|---|---|---|
| Live range boundaries adjusted synchronously | `LiveRangeBridge` arms Remove / Insert (`range/live.rs:115`, `:122`) | yes |
| NodeIterator reference adjusted | `NodeIteratorAdjuster` arm Remove (`traversal/node_iterator.rs:432`) | yes |
| Custom element disconnected / connected reactions enqueued | `CustomElementReactionConsumer` arms Insert / Remove (`consumer.rs:99`, `:104`) | yes |
| `<base>` maintenance, form-control state attach, handler-attribute scan re-run | `BaseUrlMaintainer`, `FormControlReconciler`, `EventHandlerAttributeConsumer` Insert / Remove arms | yes |
| Focus silently cleared when the focus holder is inside the moved subtree | `fire_after_remove` → `clear_focus_if_disconnected` (`mutation.rs:681-683`, `:719-741`) | **no** |
| `inclusive_descendants_version` advanced on both parents | `rev_version` | no |
| Slot assignment re-derived; a slotted light child moved under a wrapper leaves its host | `slot_link_changed`, `slot_children_changed` (K3 skips only pseudo and shadow-root children) | no |
| UA summary-slot evaluation on the new parent | `evaluate_summary_slots` (`mutation.rs:139-141`) | no |
| **MutationObserver records: none** | the dispatcher's seven consumers contain no MutationObserver arm; records are produced on the session path | — |

The second opinion named live ranges and custom elements; the other rows are this census's additions. Every row is a
call-path reading. BX-0 turns each into an executed measurement before any slice claims to have removed it.

## §2. Coupled invariants

Eight invariants hold at once: the six of rev 1 and two that rev 2.2 adds (I-window, I-writer). Names are used in
§5 and §6. The pair table has all 28 pairs.

- **I-author** — `TreeRelation` is written only by the parser, by ScriptSession-dispatched DOM operations and by
  ECS-internal DOM operations (shadow attach, clone, teardown). A style / layout / paint pass performs zero tree writes, emits zero `MutationEvent`s and zero dispatcher-entry events, and advances no DOM-tree version (`inclusive_descendants_version`, as C-version reads it). Rendering's own versions — the style generation (§4) and the versions that layout outputs advance under X32's version contract (§5.1) — are not DOM-tree versions and are outside this clause (IMP-5).
- **I-source** — every box has exactly one provenance: an element's principal box, a pseudo-element of an
  originating element, or an anonymous box generated for a named fixup rule in a named context around a run that is
  named by its anchor, the first box of the run. Identity is a function of provenance, not of creation or pool order.
- **I-order** — box children are ordered by P2's verified projection (flat-tree order and origin), then by the box
  rules: omission (`none`), replacement by contents (`contents`), generation (`::before` first, `::after` last),
  fixup. The same inputs give the same sequence.
- **I-phase** — the box relation is derived state stamped with the DOM version and style generation it was built
  from. It is prepared at an exclusive boundary. Readers, including intrinsic probes, never write it. A reader gets
  it only while its inputs still match, and rendering reclaims what a rebuild no longer derives (PM 1410 conditions
  2 and 3, §4).
- **I-node** — a render-only entity carries none of the components that make an entity a DOM node. DOM
  enumerations are defined positively over node components, so a render-only entity cannot enter one.
- **I-public** — every box maps to a public DOM target and, where text is involved, to a public DOM boundary. No
  wrapper, event target, hover / focus / scroll target, Range container or accessibility node is ever a render-only
  entity.
- **I-window** (rev 2.2; the form I-author takes from BX-2's landing until BX-5) — a render-phase write of
  `TreeRelation` that still exists happens before the box relation of that pass is built and stamped, never after.
  W1–W11 are invoked from the box-construction phase; W12–W15 run in the style pass, which ends before box
  construction begins. Layout algorithms, intrinsic probes, paint and every reader write no DOM. No stamp is exempt
  from "rendering's own writes": there is no such exemption to state. When the last W-row is deleted the window is
  empty and I-author holds.
- **I-writer** (rev 2.2; PM 1410 condition 1 as an invariant; split by what backs each part at rev 2.4, R3 F3) —
  one writing party per derived fact and phase window. (a) The box relation, the provenance and its inverse: box construction,
  holding the phase capability. No other crate can name a writer, and a reader that imports the box-tree crate
  cannot edit through it: denied by type (condition 1, C-authority). (b) The derived `ComputedStyle` copy on a
  render-only entity: box construction too, but by phase rule. `ComputedStyle` is a public component, so no type
  denies a second writer; that denial is the existing slot `#11-ecs-component-write-capability`'s (X32), to which L3 adds the member "the writer of the `ComputedStyle` copy on render-only entities is box construction only", closed by that slot's mechanism (PM 1407, visibility) with no dedicated allowlist (PM 1591); until it lands cell C-copy-writer checks the result. (c) The pair data on an originating element (§4) is two facts, removal included (R3 F4): the pair's style — one writer per phase window, as for an element's `ComputedStyle`: the style pass, then animation application in its window; the pair's content — generated-content resolution, its one writer, which also clears it (N-1). At `78c34407` `re_render` runs the style pass and resolution (`resolve_with_mode`, `elidex-shell/src/lib.rs:667-674`; resolution at `elidex-style/src/lib.rs:419`), then transitions and animations (`:676-683`), then `apply_active_animations` (`:686`): resolution reads the pair's style before animation application, while the box's copy is derived after both (N-3). Which of the two styles the box-generation predicate reads, the same at every caller within a pass, and an animated `content` that crosses `none`, are BX-3's memo's (§5 "Routed", (c); PM 1595 item 6).

| Pair | Joint obligation |
|---|---|
| I-author × I-source | Fixup records the source run by identity instead of moving it. The author parent of a wrapped cell is still its author parent, and the wrapper can name its run without reading `TreeRelation` back. |
| I-author × I-order | Order comes from the projection at the stamped version. A box rule may not reorder or re-anchor by writing a sibling link. W3 / W4's discarded insertion failure has no counterpart: there is no anchor to fail. |
| I-author × I-phase | A probe that needs fixup output reads the prepared relation. `ensure_table_wrappers` leaves `dispatch_inner`; there is no topology write for a mid-walk re-prepare to follow. |
| I-author × I-node | Removing the DOM link is not enough: an unlinked wrapper is parentless and `root_entities` enumerates parentless entities. Node-ness, not linkage, is the predicate, and a root is a positive query, not "parentless" (BX-1). |
| I-author × I-public | A script that walks `parentNode` from a cell reaches an author node. No JS wrapper is ever created for a render-only entity, so none can be mutated. |
| I-source × I-order | A `display: contents` element has no principal box but its `::before` / `::after` still generate at its position; a slotted light child's box parent differs from its DOM parent. Flat parent, box parent and DOM parent are three separate queries. Rendering reads the **box parent** and "is box root" through the single entry (§4) for every box question: containing block, stacking context, row-group membership, ancestor walks of paint. It reads the flat tree only where the question is the flat or document tree's. There are two named exceptions. (1) Inheritance. (2) Accessibility's document semantics (R2 F2): element enumeration and roles, sectioning ancestry, the hidden test, and the `aria-labelledby` / `aria-describedby` traversal are answered on the flat / document tree, because `display: contents` leaves "any semantics based on the document tree" unaffected (CSS Display 3 §2.5, note) and the name computation follows a hidden referenced node (ACCNAME 1.2 §4.3.2, step 2, "Hidden Not Referenced" and "LabelledBy"). Accessibility asks the box side nothing: generated text it reads from the pair's content (`GeneratedText`) on the originating element, where resolution stores it, not through `PseudoBoxes` (R3 F12). A rendering reader that stays keyed on the DOM parent says why in its slice's memo (§5.3). A box-only entity has no DOM parent, so a reader left on `get_parent` would take it for a root. |
| I-source × I-phase | Re-running style or layout on unchanged inputs yields the same box identities. Appending Y after X changes the run's membership, never the identity of X's wrapper: the key is the anchor (the first box of the run), not the membership. A change of anchor (prepend W before X) is a new identity. That is allowed because the identity is not public (I-public), and it changes nothing observable. |
| I-source × I-node | Provenance is a component on the box entity and an inverse on the source. It replaces `AnonymousTableMarker` / `PseudoElementMarker` + "who is my DOM parent" (`generated_content.rs:195` reads the originating element through `get_parent`). |
| I-source × I-public | The public target of a pseudo box is its originating element; of an anonymous box, the nearest ancestor box with an element provenance. Both are derived from provenance, not from tree position. Accessibility agrees with the mapping by construction and does not consult it: it walks elements on the flat tree (I-source × I-order), reads generated text from the originating element (name: ACCNAME 1.2 §4.3.2, a MUST; tree: CSS Content 3 §1.1, a SHOULD that elidex adopts), and never meets an anonymous box, so none yields a node. The node it emits for generated text takes its identity from the target ID (§4), never from a box entity (R3 F1). |
| I-order × I-phase | The relation is valid for one (DOM version, style generation). A bucket lookup copies one child list, never the whole relation (PM 1393 condition (3) carried over). |
| I-order × I-node | Counter inheritance (CSS Lists 3 §4.4.1) takes values from the preceding element in tree order. Today the walk gets pseudo-elements into that order only because they are DOM children (`generated_content.rs:175-178`). It reads the *source* sequence instead: the projection's children of an origin, with the origin's resolved pseudo styles (§4) at entry (`::before`) and exit (`::after`). Counter and string resolution run before box construction, so they never read the built `BoxRelation` back (§4 "Resolution order"). BX-3's memo pins the pseudo positions against the specification text. |
| I-order × I-public | Hit testing and caret mapping return positions in author content. Generated text has no DOM offsets; a reader may not assume a DOM Text of equal length exists. |
| I-phase × I-node | Render-only entities are owned by the phase that derives them: box construction spawns one only where it derives a box, and reclaims it. A source that disappears takes its boxes with it; no pooled entity outlives its run (W2's leak has no counterpart). ECS teardown despawns DOM entities and does not know box-only ones, so the reclaiming is rendering's, done before a rebuilt relation is published (PM 1410 condition 3). |
| I-phase × I-public | A public mapping is answered against the prepared relation of the current phase. A stale relation yields "not prepared" to a reader that derives from it. The hit boundary is a geometry reader: in the invalid window it first brings layout up to date through the entry that publishes layout (the frame's function; §5.1 X01 contract), then answers from that layout (§4 condition 2; §5.3 "Hit results"; C-hit-stale). Stale includes a source destroyed without any notification (PM 1410 condition 2; cell C-teardown). |
| I-node × I-public | Fragments are keyed by box identity. A fragment of an anonymous or pseudo box reports its public target through provenance; a reader of fragments never needs the box to be a DOM node. |
| I-window × I-author | I-window is what holds of I-author while W-rows exist. Each producer slice empties part of the window (BX-3: W12–W15; BX-4: W1–W11); BX-5 checks it is empty. BX-2 does not add a write, it moves where W1–W11 are invoked. |
| I-window × I-source | Until BX-4, a table wrapper is a DOM element that fixup linked, and it enters the relation as that element's `Principal` box through the projection; until BX-3 the same holds for a pseudo Text. No construct is at once a DOM-linked node and an `Anonymous` / `Pseudo` box: each producer slice converts all of its producers in one cutover (§5). |
| I-window × I-order | The projection that box construction reads is prepared once, after the last hoisted write and before the build. Order is not re-read in the middle of layout. Whether the preparations inside table layout can go — there are two, §5.1 lists them — is the BX-2 → BX-4 handoff (cell C-reprepare). |
| I-window × I-phase | The stamp is taken after the last write of the pass. A reader inside layout never holds a view that its own pass has invalidated, and a probe runs no fixup. A W-row that cannot be invoked before the build is not given a stamp exemption; BX-2's memo stops and the PM rules (§5). |
| I-window × I-node | Inside the window the wrappers and pseudo Texts are still DOM nodes; I-node becomes true of each construct in its producer slice. The node predicate cannot keep a wrapper that fixup left parentless (W2) out of the roots, since that wrapper is a real element until BX-4; BX-1's positive root definition does: roots are selected by a query on the component that makes an entity a document root, not as parentless entities with a node kind, so from BX-1 on the wrapper is never a root (C-roots, BX-1 part; IMP-3). |
| I-window × I-public | Inside the window BX-2's public-target query is the identity on principal boxes, so the exposure §1 records (a render-created node as hit entity) remains until BX-3 / BX-4. It is the defect those slices remove; BX-2 neither hides nor widens it (C-neutral). |
| I-window × I-writer | The hoisted fixup writes `TreeRelation` through the ECS writer, as today, and does not write the box relation. The phase capability edits the box relation only and grants no DOM write. Moving the invocation gives `elidex-layout-table` no box writer before BX-4. |
| I-writer × I-author | Two relations, two disjoint writer sets. A DOM crate cannot write the box relation (no dependency, C-authority); box construction does not write `TreeRelation` once the window is empty. The type-level half is X32's. |
| I-writer × I-source | `BoxProvenance`, `PseudoBoxes` and `BoxRelation` are written by the same party in the same phase, so a provenance cannot name a box the relation does not hold. Style and resolution supply data on the originating element and create no entity; each removes its own fact — the style stage the pair's style, only from each holder that a completed pass did not visit (at a visited origin it stays, also where the pair generates no box: R3 F2); resolution the pair's content, from each holder that a completed pass did not visit and, at a visited origin, where the pair generates no box (§4; R2 F4, R3 F4, N-1, NF-4, IMP-1). Box construction copies the pair's resolved style onto the pseudo box as the box's `ComputedStyle`: a derived render input written in the build or in the copy rewrite, never read back by style (R2 F1). That copy's single writer is I-writer (b)'s phase rule, not a type (R3 F3). |
| I-writer × I-order | Order is fixed by the writer at build time. A reader cannot reorder: no writer is reachable from the read side. |
| I-writer × I-phase | The phase capability gates I-writer (a) only, and exists only inside the exclusive boundary. Outside it there is no value to call a writer of the relation with, so a probe or a reader cannot edit the relation, and reclamation is done by the same holder before publication. (b) is held by phase rule and C-copy-writer until X32 denies a second writer by type (PM 1591); (c) by the style and resolution windows (N-4). |
| I-writer × I-node | Render-only entities are spawned and despawned by the capability holder only. No DOM crate can create one, and style creates none (today's `pseudo.rs` creation leaves with BX-3). |
| I-writer × I-public | The public-target query is a read over provenance. Its consumers (the shell's hit consumers) receive targets, not box handles, and nothing they receive lets a writer be inferred. |

**OO idioms translated.** A box object with parent pointers owned by the object → a relation component on the box
entity and a query. An anonymous box inserted into the node tree → an entity with a provenance component and no node
component. A pseudo-element as a child node → an entity plus an inverse link component on the originating element.
A "needs rebuild" dirty bit → a version stamp compared at the exclusive boundary. A per-reader filter over markers →
a positive node predicate.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS DISPLAY 3 §1 Introduction | box tree construction | principal box; multiple boxes per element; anonymous box; text sequence; fragments of one box | box relation and provenance (NEW) | ✓ | yes |
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | `none`, `contents` | no box and no descendants; no own box but children and pseudo-elements participate; markup relationships unaffected; `contents` "computes to display: none on replaced elements and other elements whose rendering is not entirely controlled by CSS" (the section's pointer to Appendix B: Effects of display: contents on Unusual Elements) — a computed-value rule, so the style pass's and not a box rule (R3 F16; whether it is implemented today was not read, §9: BX-3's memo checks it, §5 "Routed", (f); N-7) | box rules over the projection (`none`, `contents`); the style pass (the computed-value rule) | ✓ | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | stage 1 remove irrelevant boxes | children of column / column-group; whitespace-only anonymous inline boxes | one fixup over box children | per-PR | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | stage 2 generate missing child wrappers | rules 1–3 (table-root, row-group, row) | W6–W11 replaced | per-PR | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | stage 3 generate missing parents | rule 1 (cells); rule 2 (misparented proper table children, inline-table vs table); rule 3 (table wrapper box) | W1–W5 replaced | per-PR | yes |
| CSS TABLES 3 §2.2.2 Characteristics of fixup boxes | style of fixup boxes | inheritance through the box tree | `inherit_for_anonymous` | per-PR | yes |
| CSS PSEUDO 4 §4 Tree-Abiding Pseudo-elements | fit within the box tree | inherit from the originating element | pseudo provenance | ✓ | yes |
| CSS PSEUDO 4 §4.1 Generated Content Pseudo-elements: ::before and ::after | box generation | `content` none; before first; after last; empty originating element; replaced originating element (the pseudo-elements are suppressed) | W12–W15, E4 replaced; box construction derives no pseudo box in the suppressed cases, judged by the pair form of the one box-generation predicate, with the suppression written in the predicate's part C, which R reads (§5 "Routed", (c); PM 1595, PM 1600, PM 1749). The replaced-origin branch is unimplemented today and has an open slot, `#11-pseudo-generation-on-replaced-originating-element` (§5.1) | ✓ | yes |
| CSS CONTENT 3 §1 Inserting and Replacing Content: the content property | resolve `content` | `normal` / `none`; content list; string; counter | E5, `resolve_pseudo_content` | per-PR | yes |
| CSS CONTENT 3 §1.1 Accessibility of Generated Content | availability to assistive technologies | generated content "should be … available to assistive technologies": a SHOULD, adopted by elidex (rung 1; no reason to deviate). Where the generated text sits in the tree — under the originating element's node — is elidex-defined (rung 2), not this section's (R3 F16) | `elidex-a11y` `tree.rs` reads `GeneratedText` from the originating element | partial: `::before` / `::after` text | yes |
| CSS CONTENT 3 §2 Basic Strings and Images: `<string>`, `<attr()>`, `<counter>`, `<symbolic-glyph>`, and `<image>` values | value grammar of the content list | `<string>`; `<attr()>`; `<counter>` (`counter()` / `counters()`) | `ContentItem` | per-PR | yes |
| CSS VALUES 5 §8.7 Attribute References: the attr() notation | which element `attr()` reads | on an element: that element; on a pseudo-element: its originating element | `Pseudo.originating` | ✓ | yes |
| CSS LISTS 3 §4.4.1 Inheriting Counters | value source | the immediately preceding element in tree order (parent, preceding sibling, or a descendant of it); where a pseudo-element sits in that order is pinned by the per-PR memo, not here | generated-content walk over the source sequence (origin entry / exit), before box construction | partial: order only | yes |
| CSS LISTS 3 §4.5 Counters in elements that do not generate boxes | boxless elements | named by the section: an element with `display: none`; a pseudo-element with `content: none`. Derived, not named: `display: contents` (whether it counts as "does not generate a box" here is pinned by LC-1c2's memo against the text, PM 1600 2″-d; N4-1) | same walk; it reads the resolved pseudo style on the origin, where `content: none` is visible without a box | partial | yes |
| CSS SHADOW 1 §4.1 Flattening the DOM into an Element Tree | flat tree as input | assigned; fallback; host children not assigned; no step enqueues a pseudo-element (PM 1409) | P2 projection consumed, not re-derived | ✓ (P2) | yes |
| CSS SHADOW 1 §3.2.4 Selecting Slot-Assigned Content: the ::slotted() pseudo-element | `::slotted(x)::before` / `::after` | the slotted element is the originating element; the scope and match result found for it feed the pseudo's cascade | pseudo provenance; joint cell with P2 slice C (C-slot-gen) | per-PR | yes |
| CSS BREAK 3 §2 Fragmentation Model and Terminology | box fragment | one box, N fragments | fragment store keyed by box identity | partial: keying | no |
| SELECTORS 4 §3.6.2 Binding to the Document Tree | originating element | pseudo-element bound to one element | provenance inverse | ✓ | yes |
| WHATWG DOM §1.1 Trees | child, tree order | ordinary children only | node predicate, child accessors | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | insert, remove | live range adjustment; node-iterator pre-remove; slot steps | not invoked by rendering (I-author) | ✓ | no |
| WHATWG DOM §4.11 Interface Text | child text content | Text children in tree order | K4 deleted | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | live range | boundary stability across a render pass | acceptance only | ✓ | yes |
| WHATWG DOM §6.1 Interface NodeIterator | pre-remove steps | reference stability across a render pass | acceptance only | ✓ | yes |
| WHATWG HTML §4.2.2 The title element | `text` getter | child text content of the title element | acceptance only | ✓ | yes |
| WHATWG HTML §4.9.1 The table element | `rows` | `tr` children of the table and of its sections | acceptance only | ✓ | yes |
| WHATWG HTML §4.13.7 Custom element reactions | enqueue a callback reaction | connected; disconnected | acceptance only | ✓ | yes |
| WHATWG HTML §2.1.4 DOM trees | removing steps (HTML Standard), step 2 | focused-area reset | acceptance only | ✓ | yes |
| ACCNAME 1.2 §4.3.2 Computation steps | "Name From Content", sub-step "Name From Generated Content" | the accessible **name** only: `::before` text prepended, `::after` text appended, each without a space (MUST); `::marker` text prepended where the node supports `::marker` (MUST; missing today, `elidex-a11y` reads no marker — receiver: slot `#11-accname-marker-text`, Owner L3, PM 1574; not this program's and not a non-goal of the specification) | `elidex-a11y` `names.rs` reads `GeneratedText` from the originating element | partial: `::before` / `::after` — and today joined to the content by the child separator (`names.rs:126-135` at `78c34407`, the push at `:132-135`; the loop cites "§2F"), a defect against the MUST; BX-3 removes the separator next to generated text (R3 F1) | yes |
| CSSOM VIEW 1 §5 Extensions to the Document Interface | `elementFromPoint` / `elementsFromPoint` | a box that is a hit target returns "the associated element", a term the section does not define | the public-target mapping of §4, which is therefore **elidex-defined** (rung 2), not a quotation | partial: the mapping rule only. No script-facing hit query exists at `78c34407` (`elementFromPoint`: 0 lines under `crates`; control `getComputedStyle`); one that is added consumes the same single boundary (§4) and is not this program's work (R3 F6) | yes |
| CSS ANIMATIONS 1 §2 CSS Animations Model | `display: none` | setting it terminates running animations on the element and its descendants; leaving it starts them. The section names elements; applying it to the pair is a rung-2 reading (§4; R3 F15) | pseudo style target, not the box (§4) | partial: lifetime only | yes |
| WEB ANIMATIONS 1 §5.3 Keyframe effects | effect target | target element; target pseudo-selector | the pair (originating element, pseudo kind) | partial: identity only | yes |

**Breadth**: K = 15 specs, M = 31 entries (verified 2026-12-06 by `preflight.py`; rev 2.2: 14 / 29). **Split decision**: K ≥ 6 → split is the default, and this memo is the
split. Rev 2.1 said no slice touches more than four of these specs; with rev 2.2's rows that no longer holds for
BX-3 (CSS Pseudo 4, Content 3, Values 5, Lists 3, Shadow 1, ACCNAME 1.2, and the two animation specifications for
the target contract). BX-3's per-PR memo runs its own breadth check; if it splits, each half moves complete
producers (the rule of §5). "per-PR" in the Full-enum column means the per-PR memo
enumerates every branch; this umbrella names the rule set only. Number ↔ title pairs were looked up with
`.claude/tools/webref` (`heading` / `dfn` / `body`) on 2026-12-03 (rev 2's additions on 2026-12-06: CSS Shadow 1
§3.2.4; HTML §15.1 and CSSOM §7.2, cited in §5.3 (c) and §4 only; rev 2.2's on 2026-12-06: CSS Content 3 §2, whose
title now prints in full; CSS Values 5 §8.7 with `body css-values-5 attr-notation`; ACCNAME 1.2 §4.3.2 with
`body accname-1.2 computation-steps`; CSS Animations 1 §2 with `body css-animations-1 animations`; Web Animations 1
§5.3 through `dfn web-animations-1 'target pseudo-selector'`; rev 2.3's on 2026-12-06: CSS Content 3 §1.1 with
`body css-content-3 accessibility`; CSSOM View 1 §5 with `heading` and `body cssom-view-1
extensions-to-the-document-interface`; the removing steps with `body html dom-trees`; CSS 2.1 §17.2.1 Anonymous
table objects with `body CSS2 anonymous-boxes`; the ACCNAME step names with `body accname-1.2 computation-steps`;
rev 2.4's: the MUSTs and the AccName #225 note of that `body`; `body css-display-3 box-generation`).
The rule "`attr()` on a pseudo-element reads the
originating element" is CSS Values 5 §8.7's, not CSS Content 3 §1's as rev 2.1 had it.

Existing comments cite "CSS 2.1 §17.2.1". The citation the repository rule names is CSS Tables 3 §2.2. The two
specifications number the three stages and their rules alike (CSS 2.1 §17.2.1 Anonymous table objects and CSS Tables
3 §2.2.1 Fixup Algorithm: stage 2 rules 1–3, stage 3 rules 1–2; Tables 3 adds stage 3 rule 3). Only
`anonymous_table.rs` (`:3-5`, `:11`, `:35`, `:38`: the stage 3 rules as "Rule 2" and "Rule 3") and
`layout/tests/basic.rs:642` number without a stage (R2 F17, narrowed by R3 F14); the comments of `elidex-layout-table`
(`grid.rs:136`, `:152`, `:200-202`; `lib.rs:72`, `:393`) say "Stage 2 Rule 2" / "Rule 3", as Tables 3 numbers them.
So BX-4 re-maps the stage-less comments to a Tables 3 stage.rule from `body css-tables-3 fixup-algorithm` when it
rewrites those files, and on the others changes the section name only. The
sites are not only BX-4's three files. Census at `78c34407`, tests included (verified 2026-12-06; R2 F18):
`git grep -n '§17\.2\.1' -- crates` returns 21 lines in 8 files, of which 18 lines in 7 files carry the "CSS 2.1"
prefix (`elidex-layout/src/layout/mod.rs:136` and `elidex-ecs/src/components.rs:673` among them) and 3 do not
(`anonymous_table.rs:35`, `:38`, `layout/tests/basic.rs:642`); bare "Rule N" lines near the fixup code with no
section on the line: 4 (`anonymous_table.rs:4`, `:5`, `grid.rs:201`, `:202`). `elidex-layout-table/src/lib.rs:864`
cites "CSS 2.1 §17.2" for the table as a containing block: a different claim, not part of the re-mapping.

### §3.1 User-input touch audit

Author-controlled inputs that reach a box rule: `display` on any element (including `head`, `title`, slot and host
elements), `content`, `counter-*`, `slot` / `name` attributes, shadow mode, and every tree mutation. Adjacent
pre-existing surface whose exposure changes: `Node.parentNode`, `childNodes`, `textContent`, `getElementsByTagName`,
`querySelector*`, `matches(':empty')`, `Range`, `Selection`, `NodeIterator`, `document.activeElement`, hit-test
targets, hover and wheel-scroll targets. All of them stop observing render constructs; none gains a new input. The
accessible name and the accessibility tree are the exception in the other direction: they keep generated text
(name: ACCNAME 1.2 §4.3.2; tree: CSS Content 3 §1.1), read from the pair's content on the originating element
instead of from a DOM Text.

## §4. Target model

**Two relations, one World.** The DOM tree relation stays `TreeRelation`. The box tree is a second relation owned by
rendering. Both are components; neither is a side-store.

| Fact | Representation | Defined in | Writer |
|---|---|---|---|
| Author parent / siblings | `TreeRelation` (existing) | `elidex-ecs` | parser, ScriptSession-dispatched DOM operations, ECS-internal DOM operations |
| Flat-tree order and origin | P2's verified projection (existing program) | `elidex-ecs` (does not move, PM 1410) | ECS slot producer |
| Box parent / ordered box children / "is box root" | `BoxRelation` (NEW) on each member: the rendering root (the Document), which is the box root; an element's principal box, a Text the projection yields, a render-only box | the box-tree crate (NEW, PM 1410) | box construction (rendering) only, through that crate's typed operations under the phase capability |
| Why a box exists | `BoxProvenance` (NEW) on the member: `Principal`, `Pseudo { originating, kind }`, `Anonymous { rule, context, anchor }` (`anchor` = the first box of the wrapped run) | the box-tree crate | box construction only |
| An element's pseudo boxes | `PseudoBoxes` (NEW) on the originating element: the inverse of `Pseudo` | the box-tree crate (it is provenance's inverse) | box construction only (rev 2.1 said style; R1 F3) |
| A pseudo-element's resolved style | a component on the originating element, keyed by pseudo kind (NEW). This pair is the style target | a crate that both the style writer and `elidex-dom-api` may depend on, so **not the box-tree crate** (condition 1 bars the DOM crates from it; R2 F5); BX-3's memo names the crate | the style stage, with the same two ordered writers as an element's `ComputedStyle` (R3 F10; One issue, one way): the style pass — the cascade writes it and removes it from a holder that a completed pass did not visit ("One reconciler" below) — then animation application in its window; animation and transition state attach to the same pair |
| Whether an element is replaced | the one classification of the inline-box-predicate (IBP) plan (`2026-09-inline-box-predicate.md`); this program adds no second predicate (ruling (b) item 1, PM 1576) | the IBP plan's (read at `78c34407`: I1, `:244-245`, `:1214`, and the spec-fixed content sources, `:1216-1224`; not read: F4's row, `:1174`, and the classification's final home, §9) | no writer here. Read only inside C(X), the part of the one box-generation predicate in which the replaced suppression is written once and which R reads (§5 "Routed", (c); PM 1749); not in a form, and the predicate's callers never read replacedness themselves (2″-a of PM 1600, which replaced 2′ of PM 1595; §5.1). What C reads is IBP's one answer to "replaced child suppression applies to X": F4 minus I1's exemption (a button-layout element's content is laid out by its own route whatever F4 answers; `2026-09-inline-box-predicate.md:244-245`, `:1214` at `78c34407`), not F4 as is. The exemption is written in IBP only; C names neither F7 nor `button`. A slice that creates the module before IBP-classify / IBP-layout land puts C on that time's replaced source with the same exemption included, and C's body becomes IBP's answer when IBP lands, callers and forms unchanged (D of PM 1745, `rulings/2026-12-12-box-generation-predicate-base-case-and-replaced-gate.md` r1; §5 "Routed", (c)) |
| The style of a box member | `ComputedStyle` (existing) on every member but the rendering root and Text members (below the table; the style pass skips non-elements, `elidex-style/src/walk.rs:143-145` at `78c34407`), so "the style of a member" is one read for principal, anonymous and pseudo boxes (R2 F1) | where it is defined today (unchanged) | on a principal box, the style pass; on a render-only entity, box construction, which derives it in the build (anonymous: CSS Tables 3 §2.2.2; pseudo: from the pair's resolved style, after both of that style's writers). Single writer by phase rule, not by type (I-writer (b)) |
| Generated text | the resolved `content` of the pair (`GeneratedText`): data on the originating element, keyed by pseudo kind. Rendering readers reach it from the pseudo box, through `Pseudo { originating, kind }`; accessibility reads it on the originating element (R3 F12). It mirrors box generation: a pair that generates no box (routed (c); for example its origin or an ancestor is `display: none`) carries none (N-1, NF-3); a `display: contents` origin's pair still generates | a crate that `elidex-a11y` can reach, which BX-3's memo chooses under condition 1 (PM 1590); not `TextContent` (I-node) | generated-content resolution, the one writer: it writes content only where it visits (removing it at a visited origin whose pair generates no box, routed (c); NF-4), and in every completed pass clears the content of each holder it did not visit, found by a query of content holders and not by its walk (R3 F4, N-1); a structural stop leaves holders under it untouched, as for the style reconciler. Box construction creates the box that references it |
| Geometry | fragments keyed by box identity (existing seam, C-3a / C-4) | `elidex-ecs` (does not move, PM 1410) | layout |
| Public target of a box | a read-only query over `BoxProvenance`, in L3's answer type (PM 1406) | a rendering crate (which one is BX-2's memo's, under condition 1); applied once at the hit-result boundary, `PipelineResult::hit_test` (`elidex-shell/src/lib.rs:274-280` at `78c34407`, which re-prepares the projections before every hit, `:278`; BX-2 removes that re-prepare, §5.3). The boundary is a geometry reader: in the invalid window it first brings layout up to date through the entry that publishes layout (the frame's function; §5.1 X01 contract), then answers (condition 2; the entry: §5.3 "Hit results") | no writer: derived |
| "Is a DOM node" | the node predicate of BX-1: it reuses and extends the existing classifier, `EcsDom::is_element` / `node_kind` (`elidex-ecs/src/dom/classify.rs:84`, `:90`) and `NodeKind::is_node` (`components.rs:550`, both at `78c34407`); no second classifier | `elidex-ecs` (L3) | no writer: derived from `NodeKind` |

**Home of the box relation (PM 1410, user decision; ruling r1 OQ-2 (b)).** The user's words: 「OQ-2 は b です」. The
effect the PM recorded: the box-tree relations and the operations that write them live in a **new rendering-owned
crate above `elidex-ecs`**, which `elidex-style`, the layout crates, `elidex-render` and `elidex-a11y` depend on
directly; the fragment store and the projection do not move. After R2 F2 and R3 F12, accessibility has no reader of
the box crate; the manifest edge is added by the slice that has a reader (PM 1590). The crate's name is fixed in BX-2's memo. From the
ruling's text for (b):

- The new crate holds the representation of the relation and its integrity operations only (one parent, no cycle,
  enumeration). The box *rules* (fixup, generation, `display: contents`) stay where they are (`elidex-layout-table`,
  `elidex-style`), the same split as the tree link's representation and the DOM algorithms. There is no edge from the
  new crate to a layout crate; table fixup calls the typed operations from `elidex-layout-table`'s side. The two rules differ in shape for a stated reason, not by choice: `elidex-layout-table` is not reachable from a DOM crate, while `elidex-style` is (`elidex-dom-api` depends on it, below), so a writer capability handed to `elidex-style` would reach the DOM crates that condition 1 keeps out. For generation (memo text, not the ruling's: nit 14, S45-3): the generation rule — which pseudo boxes a pair yields and where (origin entry / exit) — stays in `elidex-style` as functions with no writer (PM 1410's wording). It is not the predicate module: to decide whether a pair yields a box it calls the pair form G_pair of that module, whose crate the first creating slice picks (§5 "Routed", (c)). Box construction calls the rule's functions inside the exclusive boundary and makes the writes itself (`BoxRelation`, `BoxProvenance::Pseudo`, `PseudoBoxes`, the derived copy) under its phase capability; `elidex-style` is handed no capability, so it does not become a writer crate.
- A new crate alone does not close the writer: `elidex-dom-api` already depends on `elidex-style`. BX-2's memo
  therefore states three conditions, and each is a check, not a convention:
  1. **Writer authority.** The storage type is private. The five DOM crates (`elidex-dom-api`,
     `elidex-script-session`, `elidex-js`, `elidex-form`, `elidex-custom-elements`) have no direct dependency on the
     new crate. No crate re-exports its writers, returns a value from which a writer can be inferred, or offers a
     delegating "edit anything" function. Where a reader and a producer import the same crate, a phase capability
     handed to the producer only narrows editing. BX-2's memo names who issues that capability. Checked over the
     manifests with all features and over the public API (cell C-authority). The derived copy is not under it: I-writer (b), receiver X32 (PM 1591).
  2. **Invalidate before read.** The relation is published only at the exclusive boundary, as a versioned result.
     A reader gets a view only while root, DOM / slot input and style generation match. A vanished root, a move to
     another root and a teardown that notifies nobody also invalidate; one parent version does not detect them all.
     If a structural-change generation that does not depend on box types is needed from ECS, it is L3's contract,
     agreed in BX-2's memo, and it is the same surface as L3's `#11-ecs-component-write-capability` (X32) version
     contract (§5.1). After invalidation no old geometry or target is returned. BX-2's memo lists every
     entry that can read during the invalid window; §5.3 has the list the second opinion started.
  3. **Reclamation is rendering's.** Before publishing, the members of the private provenance are matched against
     the new result; render-only entities that are no longer derived are reclaimed, and stale links on living
     principal boxes are cleared, `PseudoBoxes` among them. The responsibility and the moment are rendering's: the
     party that reclaims is box construction, the same party that created the entity and wrote the link, so
     reclamation adds no second writer (I-writer). `elidex-ecs` teardown is not taught box types.

Not decided by PM 1410 and left to BX-2's memo: the crate's name, who issues the phase capability, the form of the
ECS generation in condition 2. `InlineFlow`, `ListItemMarker` and the fragment store stay in `elidex-ecs`; each is a
different fact with its own single writer, so two homes do not make two writers of one fact.

An element's principal box reuses the element's entity: it already carries `ComputedStyle` and its fragments. A
Text node that the projection yields is a member too, on its own entity, with provenance `Principal` (CSS Display 3
§1: a text sequence is in the box tree; `Principal` here means "the member that reuses a DOM entity", since a Text
has no principal box in the specification's sense). Without it the entry would drop text for every inline reader. Whether a Text is a member is the Text form G_text of the one predicate (§5 "Routed", (c); C of PM 1745; its S(Text) has no cause today, PM 1749).
The rendering root, the Document entity, is a member as well, and it is the box root (rev 2.4.10): today's layout lays it out as the root of the pass, in `layout_root`'s "Document root" branch (`elidex-layout/src/layout/mod.rs:517-527` at `78c34407`), so `<html>` has a box parent and is not a root. It carries no `ComputedStyle`, and neither does a Text member: the style pass returns before its insert for every non-element (`elidex-style/src/walk.rs:143-145` at `78c34407`; for the Document also `elidex-style/src/generated_content.rs:68-72`), and box construction derives none for either; `layout_root` already reads the root's style as optional (`elidex-layout/src/layout/mod.rs:465-469` at `78c34407`).
A render-only box is its own entity with `BoxProvenance` and `BoxRelation`, and with no `NodeKind`, `TreeRelation`,
`TagType`, `TextContent`, `Attributes` or node document. That is I-node, and it is why generated text is not
`TextContent`. **Every box member but the rendering root and Text members carries `ComputedStyle`** (R2 F1, N7-1; the root and Text: above; a member without it is a Text or the root, as `collect_positioned_descendants` reads it below): a principal box from the style pass, a
render-only entity from box construction. An anonymous box carries the one derived for it (CSS Tables 3 §2.2.2); a
pseudo box carries the one box construction derives from the pair's resolved style, the same writer and the same
pattern. So the readers of a member's style — about 129 lines in the layout crates, `elidex-render` and
`elidex-a11y` at `78c34407` (R2's raw count, not re-counted), among them `collect_positioned_descendants`, which
takes a member without style for a Text and skips it (`elidex-layout-block/src/positioned/mod.rs:194-197`), the
hit test's stacking-context test (`elidex-layout/src/hit_test.rs:188-192`) and the shell's scroll-extent query over
`LayoutBox` + `ComputedStyle` (`elidex-shell/src/content/scroll.rs:132-140`) — do not move and need no fourth entry
question. **Pair readers / copy readers (scope ruling, point 2).** `getComputedStyle`, animation identity, the before / after
comparison of a transition and counters read the pair's style on the originating element; layout, paint and hit
test, the style-of-member readers, read the box's copy. A transition never compares the box's copy, and style
never reads it back.

**Pseudo style and pseudo box are two identities (R1 F3; a reading within PM 1410).** PM 1410 puts "the box-tree
relations and the operations that write them" in the rendering-owned crate and makes reclamation rendering's. Read
with "one writer per fact", that gives:

- *The box.* The pseudo box entity, its `BoxProvenance::Pseudo` and the `PseudoBoxes` inverse are created, kept and
  reclaimed by box construction, the phase that decides whether a box is derived, by the pair form of the one predicate of §5 "Routed", (c), which
  the style pass and resolution also call (PM 1595; forms and inputs: PM 1600). Where none is derived, none is
  created: the origin or an ancestor with `display: none`, `content: none`, a replaced originating element (CSS Pseudo 4 §4.1), a
  suppressed fallback. The create / reclaim cycle on every pass that two writers would give does not arise. The
  replaced case is unimplemented today; it is written once, in the predicate's part C, which R reads (2″-a, PM 1600; the parts: PM 1749; what C reads: D of PM 1745, §4 table above), and its receiver is the open slot
  `#11-pseudo-generation-on-replaced-originating-element`; §5.1 has the contract (R2 F6; PM 1576, items 2 and 3 as replaced by PM 1595, item 2 again by PM 1600).
- *The style target.* What style resolves for `::before` / `::after` lives on the **originating element**, keyed by
  pseudo kind. "The same pseudo across passes" is the same pair (originating element, pseudo kind). That is the
  target Web Animations names (§5.3 Keyframe effects: a target element and a target pseudo-selector), and it is a
  component on the entity the fact is about. Animation and transition state attach to the pair, never to the box
  entity; a transition compares the pair's style before and after the pass. The box holds a derived copy of the
  pair's style as its render input and nothing else of the target.
- *One reconciler per fact (R2 F4; R3 F4, F7).* The style walk resolves pairs only for the origins it visits, and
  it does not visit outside the flat tree: a suppressed fallback, a light child that lost its slot assignment
  (`walk.rs:356-376` at `78c34407`). In the same stage the style pass therefore compares the holders of the
  pair's style (a query) with the origins it visited this pass. From each holder it did not visit it removes the
  pair's style and publishes **disappear** for the target. It does so only where the pass completed: an origin
  the walk missed through a structural stop — the depth cap (`walk.rs:320`), a slot re-entered while active
  (`:324-326`), a failed slot expansion (`:379`) — is not reconciled, its pair data stays and its target
  continues (detail: BX-3's memo). Resolution, in its own stage, does the same for the content (N-1): it writes
  content only where it visits, and from each holder of content it did not visit in a completed pass (a query of
  content holders, not its walk) it clears it, and at a visited origin whose pair generates no box (§5 "Routed", (c)) it removes it too (NF-4), with the same structural-stop exception. Neither walk reports completion today (nit 7; read at `78c34407`): the style walk's ordinary-children branch discards the status of `checked_structural_children` and the result of each `walk_node` (`walk.rs:382-385`), and resolution discards the status of `checked_composed_children` (`generated_content.rs:166`). Each reconciler therefore needs its walk to carry the signal: the style stage's is BX-3's with its reconciler, and resolution's is routed to BX-3 (routed (f)). No pair is resolved outside
  the flat tree, and, except under a structural stop (above), no pair data outlives the pass that stopped deriving it. `ListItemMarker`'s insert / remove discipline is not the
  precedent here: it handles visited elements only.
- *While the originating element or an ancestor is `display: none`.* No box entity exists. Under a `none`
  ancestor the style walk still descends (`elidex-style/src/walk.rs:380-385` at `78c34407`), so the pair's style
  resolves. For an origin that is itself `none` the style stage resolves the pair's style as well, independently of the
  origin's own `display` (R3 F2): today's guard skips it (`walk.rs:185-186`, `style.display != Display::None`),
  and the guard goes with BX-3's removal of `walk.rs:185-200`. Either way `getComputedStyle(el, "::before")`
  answers the current pair style without a box (CSSOM §7.2; C-gcs-pseudo, C-none-self). The pair's content does not follow: resolution does not visit a `display: none` element or its subtree (`generated_content.rs:106-108` at `78c34407`), so its clearing removes the content and a pair that generates no box carries no generated text (N-1, NF-3). That is a rung-2 reading, not a quotation: generated content is defined on boxes (CSS Pseudo 4 §4.1: `::before` / `::after` "generate boxes as if they were immediate children"; CSS Display 3 §2.5: under `none` "The element and its descendants generate no boxes or text sequences."; NF-6), and neither section says it of a pseudo-element's content. The pass in which the pair stops generating a box publishes **disappear** (R2 F12), and later passes while it stays `none` publish nothing (the contract below; N-2). The style pass sees the ancestor's `none` because the style walk, which descends under it, passes R = false to the predicate as it descends (2″-b, PM 1600; NF3-1): its pair form answers "generates no box" there, as box construction and resolution do in the same pass (C-anim-target). CSS Animations 1 §2 states that for an element: setting `display` to
  `none` "will terminate any running animation applied to the element and its descendants"; leaving it starts
  them. It names no pseudo-element, so applying it to the pair is a rung-2 reading (R3 F15; the pair is a target
  by Web Animations 1 §5.3). The pair's style exists (its content does not) and its animations do not run; when the subtree leaves `none`
  the target starts fresh, and nothing is continued or moved. The outcome goes out through the same channel as the
  reconciler's *disappear*: one publication by the style pass, one reading by slice 5 (scope ruling, point 3; it
  agrees with ruling (c)).
- *The contract this umbrella offers for the generated-style target* (the animation umbrella's slice 5,
  `2026-12-animation-sampled-value-dependencies.md:56`, waits for it; L1's statement of what it needs, via the PM,
  2026-12-06). X33 exposes, for each target: its **target ID** = (the originating element's full ID, the pseudo
  kind), its origin, its pseudo kind, and per style pass at most one of three outcomes — **continue**, **replace**,
  **disappear** — and nothing for a target that stays disappeared (NF-2). Rev 2.2 called the key "full ID"; it is renamed (R2 F8) so that "full ID" keeps the one meaning
  L1's ADR 30 plan gives it, an entity's identity across index reuse
  (`2026-12-animation-state-adr30-migration.md:13` at `78c34407`). What this contract requires of the state's
  storage: animation and transition state for a pseudo target is distinguished by pseudo kind on the originating
  element and never sits on the box entity, so `p` and `p::before` with the same `animation-name` are two
  instances. Identity and lifetime are decided here (X33, BX-3); the shape of the storage is the ADR 30
  migration's (L1). Ruled so by the architect and adopted by PM 1576 (ruling (c); §5.1).
  The outcomes are keyed on the pair form G_pair of §5 "Routed" (c)'s box-generation predicate, the one predicate, on the input every caller uses in the pass (R3 F9, N-2; PM 1595 item 6; PM 1600 item 2″);
  the pair's style still resolves under `display: none` for `getComputedStyle` (R3 F2), and resolving style is not
  generating. Continue: the pair generates a box in this pass and did in the previous published pass, or a
  structural stop left it unjudged, with no *disappear* between. A target that has disappeared publishes nothing on
  later passes until a pass in which it generates again; that pass, like a first generation, publishes a fresh
  target with no previous outcome; no fourth outcome name is added. A box rebuild does not
  touch the target, so ADR 30 state is kept. If an implementation recreates the carrier of a continuing target, the state is moved once, before the old
  carrier is disposed, and only in this case. Replace: another target stands where one stood (a new originating
  element; a pseudo that ceased and was declared again within the pass); nothing is moved, the old one is cancelled and the new one
  starts fresh. Disappear: the pair generated a box in the previous pass and does not in this one (for any cause
  the predicate gives, `content: none` or the origin or an ancestor becoming `display: none` among them), its
  origin was not visited by a pass that completed there (the reconciler above), or its origin is destroyed; cancel. The party that judges and publishes the outcome is the style pass, the writer of
  the pair's style — except for a destroyed origin (R3 F8): a despawned entity is no holder for the query to find,
  so teardown delivers that one, as the ADR 30 plan's cancel before physical despawn (its `:13`). Box construction
  judges nothing about the target. The form of the publication is BX-3's memo's, agreed with L1's slice 5 memo; the
  contract lands with BX-3. Whether any single pass can publish *replace* under this key is not shown here: BX-3's
  memo shows a case, with a cell, or records that none is reachable and returns that to L1 through the PM (R2 F23).
- *Other readers of the pair.* LC-1: a counter operation of a pseudo-element is read from the pair's style at the
  origin's entry / exit, and a pseudo-element that generates no box sets, resets or increments nothing (CSS Lists 3
  §4.5), decided in the same stage as for elements and without a box (cell C-counter-nobox; the one predicate, its pair form for a pseudo-element and, for an element, its element form or R per 2″-d: §5 "Routed", (c)). F-4: unchanged, it
  builds no pseudo path; a UA rule or forced value that addressed `::before` / `::after` would enter through the
  cascade that resolves the pair's style. "No behaviour changes, so no cell" rests on a fact this memo has not
  verified (§9): BX-3's memo checks F-4's UA rules and forced values for `::before` / `::after` and adds the cell if
  one exists (R2 F15). `getComputedStyle` with a pseudo argument: answered from the pair, box or no box. The read
  path is the `GetComputedStyle` `DomApiHandler` in `elidex-dom-api` taking the pseudo argument; `host/` only
  marshals `pseudoElt` (Layering mandate), which is why the pair's home must be reachable from `elidex-dom-api`.
  It is unimplemented at `78c34407`: the host accepts `pseudoElt` and ignores it
  (`elidex-js/src/vm/host/css_style_declaration.rs:767-770`, "deferred", no receiver named; this branch's `2206348c` points that comment at the slot, and rev 2.4.7 names there the conditions of CSSOM §7.2 step 3 and its step 3.2 branch, nit 9) and the handler takes
  no pseudo argument (`elidex-dom-api/src/computed_style.rs:24-26`). Implementer: slot
  `#11-get-computed-style-pseudo-element`, Owner L3, after BX-3, acceptance C-gcs-pseudo (PM 1574). This program
  supplies the pair's data and its home; it does not implement the read.

**What the second opinion established, and where it lands.**

- *A fragment store alone is insufficient.* Intrinsic measurement needs table participants and generated strings
  before the first fragment exists, and one box breaks into several fragments. `BoxRelation` is the pre-layout input;
  the fragment store is the post-layout output keyed by box identity.
- *Accessor-hiding is rejected.* K1–K5 are deleted, not extended. No DOM-layer crate learns a rendering component.
- *`display: contents`.* The element has no `BoxRelation` membership. Its flat children and its `PseudoBoxes` become
  box children of the nearest ancestor that has a box.
- *Slotted light children.* DOM parent = host (`TreeRelation`); flat parent = slot (projection); box parent = the box
  the rules place it under. Three queries, three answers, none derived from another by reading it back.
- *Generated content.* `attr()` on a pseudo-element reads its originating element (CSS Values 5 §8.7). Layout
  measurement, line breaking, paint and hit testing read the same `GeneratedText` through the pseudo box, and the
  box's `ComputedStyle`; accessibility reads the same `GeneratedText` on the originating element, where resolution
  stores it, not through `PseudoBoxes` (R3 F12), and the node it emits for that text takes its identity from the
  target ID (the originating element's full ID, pseudo kind), never from the box entity (R3 F1). Where a pseudo box sits is a box rule,
  not a fact of the flat tree (PM 1409): P2's projection covers elements and text, and rendering assembles
  "before, projected content, after" once, also when the originating element is a shadow host.
- *`root_entities`.* It selects parentless entities from the whole World (`navigation.rs:436-449`). DOM enumerations
  (`root_entities`, `query_by_tag`, tag and text queries) require a node component (I-node); that contract is
  DOM / ECS's and lands before the first box-only entity exists (BX-1).

**Resolution order (second opinion, adopted in ruling r1).** Counter and string resolution
(`generated_content.rs`) run before layout and before box construction. They walk the source sequence: at an
origin's entry its `::before`, then the projection's children, at its exit its `::after`. "Its `::before`" is read
from the pair's resolved style on the origin, not from a box: at this point no pseudo box exists yet (R1 F3). The
output is the pair's resolved content, on the origin. Box construction uses the same entry / exit order and creates
the box that references it. Nothing in resolution reads the built box tree back, so there is no cycle. Two consequences
BX-3's memo carries as cells: on a slotted `li` with `display: contents`, the `::before`'s `attr(data-x)` reads the
`li` and a child's counter operation precedes the `::after` (C-order-res); when the assignment switches, no pseudo of
a suppressed fallback remains, and neither does its pair data (C-fallback-gen, C-unassigned-gen).

**One entry publishes layout; box construction is a phase of every caller that runs layout (R2 F11; PM 1749).** Two rules, written apart (`rulings/2026-12-12-paged-entry-not-publishing.md` r1, (2)): (i) one entry publishes layout (PM 1740); (ii) box construction is a phase that every caller that runs layout passes before layout. It runs after style,
generated-content resolution and, where the caller has one, the animation phase that writes `ComputedStyle`, and
before layout, at an exclusive boundary. The callers that lay out at `78c34407`: `re_render` (`apply_active_animations`,
`elidex-shell/src/lib.rs:686`; `layout_tree`, `:688`); the initial build, which calls `layout_tree` after
`resolve_with_mode` with no animation phase (`elidex-shell/src/pipeline.rs:378-387`); and the paged path
(`build_paged_pipeline`, `pipeline.rs:400-401`, `#[allow(dead_code)]` today), which re-resolves document style for print on the same `EcsDom` (`prepare_print_style`, `elidex-style/src/page.rs:207-230`), lays out inside `elidex-render` (`layout_fragmented_with_tokens`, `elidex-render/src/builder/paged.rs:181`, then a per-page `dispatch_layout_child`, `:202`) and publishes nothing (`elidex-layout/src/layout/mod.rs:377-384`, `:421-436`); `layout_paged`
(`:267`) has test callers only. These three each call layout themselves today. `re_render`'s frame and the initial build become callers of the one entry that publishes layout, the function the frame runs (PM 1740, §5.1 X01 contract; One issue, one way; rev 2.4.10), and neither keeps its own call of `layout_tree`. **The paged path is a separate entry that does not publish** (PM 1749, ruling (1)): it is not a mode of that function, and the frame, the hit boundary and X01 call no paged mode; rule (ii) applies to it, so it runs box construction before its layout calls in `paged.rs`. The box relation a paged pass builds is not published (condition 2's "published only at the exclusive boundary" is about the screen pass's result). On exit the paged entry invalidates the screen pass and the box relation's view, advancing the style generation among them. Today's invalidation covers geometry writes only (`elidex-layout/src/layout/mod.rs:377-384`, `:434-436` at `78c34407`: `LayoutBox` writes and the store's mutators invalidate the screen pass): the print `ComputedStyle` that `prepare_print_style` writes (`elidex-style/src/page.rs:223`, `apply_document_style`) is not one of those writers, so when `build_paged_display_lists_interleaved` returns before any layout write (no root, or a page area of zero width or height, `elidex-render/src/builder/paged.rs:136-152`) print `ComputedStyle` is already written while the screen pass stays published; the style-generation advance and that zero-write exit have no counterpart today (whether `apply_document_style` advances any version is not read; C-window's paged-exit sub-case carries the fixture). The next run of the publishing entry rebuilds from style on the screen medium, so the exit closes the exposure of the *published* products only, the screen pass and the box relation's view: a hit in that window goes through the publishing entry (PM 1740) and reads no print state (ruling (3); C-window). Readers of the overwritten shared components themselves are the overwrite's consequence, not closed by the exit: script geometry getters until X01 (§5.3: until then a getter reads the print-overwritten `LayoutBox`), `getComputedStyle` (by the same reasoning; its read path is not read here), and `re_render`'s transition baseline, which `collect_old_anim_styles` and `collect_computed_without_anim` take from `ComputedStyle` as found before re-resolving (`elidex-shell/src/lib.rs:638-639`, `elidex-shell/src/animation.rs:17-30`, `:36-54` at `78c34407`), so after a paged run `detect_and_start_transitions` (`lib.rs:678`) compares print style against screen style. They belong to `#11-paged-layout-overwrites-shared-components`; none happens in production today, because `build_paged_pipeline` has no production caller (`#[allow(dead_code)]`, `elidex-shell/src/pipeline.rs:400-401`; its callers are in the `#[cfg(test)]` module `page_unit_tests`, `:975-976`). Whether the transition baseline belongs to the exit duty (ruling item 3) or to the overwrite slot (item 4) is with the architect; this memo routes it to the slot until then. Paged overwrites components it shares with the screen (`ComputedStyle`, `LayoutBox`, after BX-2 the box relation) with print state: a pre-existing defect whose overwrite and readers stay after the exit, receiver `#11-paged-layout-overwrites-shared-components` (Owner Layout; §7), which also holds that layout is called from inside `elidex-render` (ruling (4)). What of "update the rendering" each call runs (the animation phase on the initial build, for example) is the entry's content, written by the creating side's memo (PM 1740 (1)). Box construction is a phase of that function and of the paged entry, so no caller runs layout without it: a caller that bypassed it would get no
fixup and no stamped relation. BX-2's memo lists the callers at its base by rule (ii): the publishing entry's callers and the paged entry, whose layout calls there are the two in `paged.rs` above. It produces the relation for
one (DOM version, style generation).
It consumes the projection for order and origin, then applies omission, contents replacement, generation and fixup.
Table fixup becomes one implementation of CSS Tables 3 §2.2.1 over box children, owned by `elidex-layout-table` (the
layout-side responsibility the repository rule names), invoked from box construction and no longer from
`dispatch_inner` or `layout_table`. The invocation moves first, in BX-2 (I-window); what fixup produces changes in
BX-4. Fixup is thus moved once and changed once, not moved twice.

**Style generation.** No such counter exists today (`git grep -n -i style_generation -- 'crates/**/src/**'`: 0
lines at `78c34407`; control `inclusive_descendants_version`: 173 lines; verified 2026-12-06). BX-2 introduces it.
Its writers are the writers of the style-side inputs that box construction reads: the style pass (`ComputedStyle`,
the pairs' resolved styles), generated-content resolution, and `apply_active_animations`. `display` is not
animatable today, but the stamp does not rely on that. Rev 2.2 had every such write advance the one generation;
rev 2.3 narrows it: the generation in the stamp counts changes of a box-construction input, and a change of style
that is not one is seen by the second query below, so a frame that only samples an animation does not invalidate
the relation. Box construction's own writes on render-only entities (the relation, the provenance, the derived
`ComputedStyle`) are part of the build: they advance neither, and the stamp, taken after the last write of the
pass, covers them (R2 F1). Whether the generation is a counter rendering owns or a reading of the version contract
of X32 ("a writer of a rendering input advances a version on success") is settled in BX-2's memo with L3 and L1
(§5 "Routed", (a)), together with condition 2's structural generation: both are read from the one X32 contract (R3
F17), which does not by itself settle the form of the two queries below.

**How the derived copy is kept current (scope ruling, point 1; the driver's decision, rung 2: single writer per
phase).** Box construction stays the only writer on render-only entities. In every frame that publishes layout or
paint input, the box-construction phase asks two queries separately, the shape L1 stated (via the PM,
2026-12-06): "a box-construction input changed" and "a pair's style or a sample changed" — "one contract, two
queries" means exactly these two. If a box-construction
input changed, it rebuilds the relation and stamps it again. Otherwise, if only a pair's style or a sample changed
(an animation sample, a `:hover` colour), it rewrites only the derived `ComputedStyle` copies on the affected
render-only entities — a pseudo box from its pair's style (after both its writers, R3 F10), an anonymous box from its parent's style — and touches
neither the relation nor the stamp: the stamp is about the relation. So paint never reads a stale copy in a frame
that changed opacity alone. The form of the two queries (one counter or two), and which input falls under which
query, are agreement items of BX-2's and BX-3's memos, and of BX-4's for the anonymous half, which BX-4 owns (R3
F13), with the architect's ruling on the time-only frame (`#11-animation-time-only-frame-gate`; §5 "Routed", (a)).

**The single entry is bidirectional (R1 F1, F2).** It answers three questions about a member, all from
`BoxRelation`: its ordered box children, its box parent, and whether it is a box root. Layout, paint and hit
testing ask all three there. Accessibility does not: its questions are the flat / document tree's (§2), and
generated text it reads from the pair's content on the originating element, not from the box side. The style of a member is not an
entry question either: it is `ComputedStyle` on the member. "Root" for a containing block or a stacking context is "is box
root", not "has no DOM parent": a box-only entity has no DOM parent and is not a root, a containing block or a
stacking context by that fact (cell C-root). The population that moves onto the entry is defined by concept in §5.3.

**The public mapping has one answer type (PM 1406; ruling r1 OQ-3).** L3 decides the type before BX-2's memo is
written. It has two parts: (1) the event target — a generated box maps to its originating element, an anonymous box
to the nearest author element (C-hit); (2) a DOM boundary — a node and an offset, or "no boundary". BX-2 lands the
query for (1) and the type only for (2). The mapping of (1) is applied **once**, where the hit result leaves
rendering (`PipelineResult::hit_test`), so that no consumer of a hit — event dispatch, hover, wheel-scroll target,
focus, iframe routing — ever holds a render-only entity (R1 F5; the consumers are listed in §5.3). The mapping
rule itself is **elidex-defined** (rung 2; R2 F20): CSSOM View 1 §5 returns "the associated element" of a hit box
and does not define the term, so no specification text is quoted for it. The rules for caret, selection and Range at a point on generated text are
L3's, in BX-3's memo. "No boundary" is what keeps a reader from assuming a DOM Text of the glyphs' length.

**Structural enforcement.** The exit criterion is held by a mechanical ratchet, not by review: an allowlist of
W1–W15 and E1–E5 that only shrinks (E5, the content write of `generated_content.rs`, included: R1 F18), with the same counting rule as §1 (enclosing test items excluded by extent, not
by file name). BX-0 lands it; each producer slice deletes its rows; BX-5 lands it empty. Where the check lives
(`trip-wires` or `tools`) follows the `tools` job comment in `.github/workflows/ci.yml` and is fixed in BX-0's memo.
Type-level denial of `TreeRelation` writes belongs to the existing slot `#11-ecs-component-write-capability` (L3,
X32), and so does that of a second writer of the derived `ComputedStyle` copy (the `world_mut` hole; I-writer (b),
interim cell C-copy-writer; R3 F3): L3 adds that member to X32, closed by the slot's mechanism (PM 1407,
visibility), with no dedicated allowlist and no other slot (PM 1591). Next to it stands `#11-ecsdom-raw-mutation-primitive-encapsulation` (L3; PM 1428, PM 1450): W1–W15 are in the
population of production callers of the tree primitives that its ruling counts
(`rulings/2026-12-05-reader-projection-contract-boundary-raw-primitives.md` r1, fact 2 and ruling item 6). No order between
that slot and this program; record only (R2 F21).

## §5. Slices

Each slice has its own per-PR memo and `/elidex-plan-review`. A slice converges its whole concern: no slice leaves
one producer half on the relation and half on the DOM.

| Slice | Owner | Owned change and cutover | Removes | Depends on |
|---|---|---|---|---|
| **BX-0** Census ratchet, executed effects, contract cells | Layout (ratchet, measurements); L3 (form of the contract cells) | Land the shrinking allowlist over §1.1 / §1.2 (W1–W15, E1–E5). Execute every row of §1.5 and the hypotheses of §9 on a bound DOM with a dispatcher-entry counter and a positive control. Run the reader census of §5.3, both directions, with the counting rule of §1, and record the population as BX-2's input. Land the §6 cells in the form L3 uses for "passes once fixed" cells that reference the slot. No behaviour change. | nothing; freezes W1–W15, E1–E5 | — |
| **BX-1** Node predicate for DOM enumerations | L3 (contract and implementation); Layout reviews | DOM enumerations select by node component, not by "has no parent" or by tag alone. **Roots have a positive definition (IMP-3):** the roots are the Document entities selected by a query on the component that makes an entity a document root (which component is BX-1's memo's, L3's), not "parentless with a node kind"; the one a pass renders is its rendering root (§5 "Routed", (c); S45-7) — `root_entities` at `78c34407` filters parentless entities and excludes fragments and the inert template document (`elidex-ecs/src/dom/tree/navigation.rs:471-484`). So a parentless fixup wrapper (W2), a real element until BX-4, is never a root from BX-1 on, and C-roots' BX-1 part passes in this slice. The same holds for a removed parentless element, so from BX-1 on it is no longer walked as a root by the hit test or by the other users of `root_entities()` — `find_roots` in `elidex-layout` and `elidex-render` (`elidex-layout/src/layout/mod.rs:450`, `elidex-render/src/builder/mod.rs:182` at `78c34407`) are in this slice's population; this is a named change, not neutral (C-hit-stale's BX-1 part for the hit test; C-roots for the display list). **A second named change, its geometry (rev 2.4.10):** `find_roots` lays out a styled parentless removed element today (`elidex-layout/src/layout/mod.rs:450-455` at `78c34407`); from BX-1 on no pass lays it out, so its `LayoutBox` keeps the geometry of its last connected pass, the geometry seam falls back to it (`elidex-ecs/src/dom/geometry.rs:256-261`) and the shell's scroll extent counts it (`elidex-shell/src/content/scroll.rs:133-141`; both at `78c34407`). An element for which no pass derived a box and which still holds layout output is the case of `#11-layout-box-retained-after-display-none` (PM 1561; a removed element is a "subtree that drops out of the flat tree", a case the PM 1561 slot's plan must state, §5.1), so that slot is the receiver: BX-1 adds no removal of its own and no edge; C-roots' removed-element sub-case is written "passes once fixed" with the slot as receiver, and passes from BX-1 on if the slot has landed first. What `root_entities` excludes today stays excluded; which Documents have a browsing context stays with `#11-browsing-context-state-ecs-components` (§7). The style crate's own parentless scan, the fallback of `find_roots` (`elidex-style/src/walk.rs:80-91` at `78c34407`, used by the style walk and by generated-content resolution; it does not call `root_entities`), is in this slice's population and is replaced by the same predicate (R2 F10). Under the positive definition a DOM with no Document has no root, so the style walk and resolution visit nothing; the fallback ran only when `document_root()` (`elidex-ecs/src/dom/mod.rs:532`, set only by `create_document_root`, `:500-502`) is `None`, and every production parse creates the Document (`elidex-html-parser/src/convert.rs:19`; `elidex-html-parser-strict/src/tree_builder/mod.rs:132`; both at `78c34407`, outside test items). Fixtures that style a DOM without a Document are changed by BX-1 to build one (BX-1's fixture change); BX-1's census confirms that no production path styles a DOM no parser built (S45-6). | the possibility that an unlinked or box-only entity is a root or a tag hit | BX-0; shares the accessor definition with tree-model `ta` / `tc` (X10) |
| **BX-2** Box relation, the single entry, and fixup's invocation | Layout; L3 reviews the classification of the accessibility readers and specifies the answer type | The box-tree crate (NEW, PM 1410) with `BoxRelation` and `BoxProvenance`, `Principal` only (elements and Text); the box-construction phase; the style generation (§4; its agreement items: routed (a) below); the box-generation predicate module, if no earlier slice has created it (whichever of the four creators of routed (c) lands first; IMP-2, S45-4), with R and the form its own caller uses (G_el, for the own-box omission). **The single entry, both directions** (box children, box parent, "is box root"): every rendering reader of the population of §5.3 — layout, paint, hit test — moves onto it, or the memo says why it stays DOM-keyed. The accessibility readers do **not** move (R2 F2): element enumeration and roles, sectioning ancestry, the hidden test and the labelledby / describedby traversal stay on the flat / document tree by the rule of §2, and the memo classifies each accessibility member, and the shell's `app/hover.rs:19` and `content/form_input.rs:312`, by that rule. Box construction runs in the entry that publishes layout and in the paged entry, which does not publish (§4; PM 1749); on exit the paged entry invalidates the screen pass and the box relation's view, the style generation included (C-window). Public-target query in L3's answer type (identity for principal boxes), applied once at `PipelineResult::hit_test`; boundary part as a type only (PM 1406). **Fixup's invocation (I-window; agreed with L1 via the PM, 2026-12-06):** Layout moves `ensure_table_wrappers` (W1–W5) to box construction and removes the old call from layout dispatch (`elidex-layout/src/layout/mod.rs:148` at `78c34407`), together. The W-rows inside table layout (W6–W11; `elidex-layout-table/src/lib.rs:360-365` at `78c34407` is W11 followed by `prepare_slot_projections`) are invoked from box construction as well. **If one cannot be**, the per-PR memo stops before code, lists each such W-row with the reason, and the PM rules: no version exemption, no near form, and BX-2 does not land partially. The projection re-prepares inside table layout (two, §5.1) are not removed by the move; their removal waits for the check of the BX-2 → BX-4 handoff (C-reprepare): if it passes in this slice's PR, that PR deletes them, and what remains is BX-4's (routed (b)). **Breadth (R2 F7):** this memo runs its own breadth check, as BX-3's does. If it splits, each half moves complete readers and none leaves a reader family half on the relation and half on the DOM. One seam is admissible: the hoist of fixup's invocation into the box-construction phase, before any stamp exists, may land before the relation. The memo states PM 1410's three conditions (§4) and the entries readable during the invalid window. Behaviour-neutral per reader, measured as §5.4 says: while W1–W15 still exist, DOM-linked constructs appear through the projection as today. **One named change, at the hit boundary (S45-5):** a hit in the invalid window brings layout up to date first (§4 condition 2), so a moved element is answered at its new place, not its old one (C-hit-stale's BX-2 part; C-neutral does not count it). That a removed element is no longer returned is BX-1's change, not this one: today `hit_test_with_scroll` walks `root_entities()` (`elidex-layout/src/hit_test.rs:86` at `78c34407`), which yields a removed parentless element, and BX-1's positive roots stop that. The rule of `#11-layout-box-retained-after-display-none` is inherited, not replaced (PM 1561, §5.1): BX-2 changes only where "the set this pass derived" comes from, to box membership. | rendering's direct child- and parent-direction reads of the tree (the population of §5.3); the call of `ensure_table_wrappers` from layout dispatch, and every DOM write made inside a layout algorithm; the projection re-prepares inside table layout, if C-reprepare passes in this slice's PR (routed (b)); the re-prepare before every hit in `PipelineResult::hit_test` (`elidex-shell/src/lib.rs:278` at `78c34407`; IMP-4), replaced by the flush of the hit boundary (§5.3 "Hit results") | BX-1; P2 slice "reader projection sharing" (X29; landed, #872 `ece6959f`); **L3's answer type for the public mapping (PM 1406)**; the slot of PM 1510 passes first (PM 1561, §5.1) |
| **BX-3** Generated content out of the DOM | Layout (PM 1406); L1 and L3 review the ECS deletions; L3 writes the per-reader boundary rules (PM 1406) and reviews the accessibility readers | `::before` / `::after` are box-only entities that **box construction** creates, with `Pseudo` provenance, the `PseudoBoxes` inverse and the `ComputedStyle` it derives from the pair, only where a box is derived (for a replaced origin: the contract of §5.1's slot row), and keeps that copy current as §4 says. Style resolves the pair's style and resolution the pair's content, as data on the originating element keyed by pseudo kind; neither creates an entity; the style stage reconciles the holders of pair style that a completed pass did not visit, and resolution writes content where it visits, removes it at a visited origin whose pair generates no box (routed (c)), and clears it from the holders it did not visit, by its query (§4 "Pseudo style and pseudo box"; N-1). The pair's style resolves independently of the origin's own `display` (R3 F2); its content follows box generation (N-1). The memo names the crate of the pair component under §4's home constraint. The slice publishes the style-target contract (continue / replace / disappear) that the animation umbrella's slice 5 reads. Resolution, `attr()`, counters, inline collection, inline paint and hit testing read provenance and `GeneratedText` through the entry. **The accessibility readers** (`elidex-a11y/src/tree.rs:94-100`, `names.rs:120-123` at `78c34407`) gain the generated-text read from the pair's content (`GeneratedText`) on the originating element, not through `PseudoBoxes` (R3 F12), on their flat walk; the node emitted for generated text takes its identity from the target ID, never from the box entity (R3 F1): generated text stays in the accessible name because ACCNAME 1.2 §4.3.2 requires it and in the tree because CSS Content 3 §1.1 recommends it and elidex adopts that, which makes it this slice's obligation and not a per-reader choice (R1 F4; R2 F2, F3). **Named behaviour change (R3 F1):** the name computation stops putting the child separator between generated text and the content it is prepended or appended to (`names.rs:126-135` at `78c34407` gives "x y z" where ACCNAME 1.2 §4.3.2 says "without a space", a MUST). The separator between ordinary children is untouched: that is an open question in ACCNAME (its note on AccName #225), not a MUST. The memo also carries what is routed to it (the list after this table: routed (a), (c), (d), (f); (e) is answered in rev 2.4.1). Pseudo position is this slice's box rule (PM 1409), in the resolution order of §4. Inputs recorded since rev 1, not decisions: §5.3 (a)–(c) — the host order observation of L1's gate (display list [3] where [2,3,4] is required); L1's P2-D plan, which names its dependencies on this slice row by row (PM 1494); the slot of PM 1510, which lands before BX-2 and which BX-2 inherits (PM 1561, §5.1). | W12–W15, E4, E5; the style-side creation of pseudo entities (`elidex-style/src/walk.rs:185-200` and `pseudo.rs` at `78c34407`), its guard on the origin's own `display` included (R3 F2), and the marker test before E5; K1–K5 and K7; `PseudoElementMarker`; L1's protected pseudo handoff and in-walk re-prepare; absorbs #832's "Generated pseudo links" row | BX-2 |
| **BX-4** Table fixup as box-tree fixup | L1 (PM 1406) | One CSS Tables 3 §2.2.1 implementation over box children. Fixup's **output** changes from DOM reparenting to box-only entities with `Anonymous { rule, context, anchor }` provenance; author nodes are never moved. Its invocation already runs in box construction (BX-2); this slice does not move it again. **The anonymous half of the derived copy (R3 F13):** this slice derives the `ComputedStyle` of its anonymous boxes (CSS Tables 3 §2.2.2) and keeps it current, on the phase mechanism BX-2 lands (§4 "How the derived copy is kept current"); its memo joins the agreement items of routed (a). No accessibility node exists for an anonymous box: the accessibility walk is the flat walk (§2), which never meets one, so this holds without a reader change and C-a11y-anon is its check (R1 F4; R2 F2). The cell → table walk that F-4 routes here is this slice's (C-tbl-walk, §5.1). | W1–W11, E1–E3; `AnonymousTableMarker`; the pool; what the handoff left of L1's mid-table re-prepare (PM 1393 condition (2), §5.1); `#11-anonymous-table-fixup-source-preservation`'s reproductions | BX-2, with the handoff check C-reprepare |
| **BX-5** Closure | Layout; L3 signs the contract cells | Allowlist empty and absolute. "A render pass emits zero dispatcher-entry events and advances no DOM-tree version (`inclusive_descendants_version`, as C-version)" becomes a standing check. Re-run §1 at landing. Close `#11-render-constructs-in-dom-tree` and `#11-anonymous-table-fixup-source-preservation`. | the ratchet's allowlist | BX-3, BX-4 |

BX-3 and BX-4 do not depend on each other and run in parallel in two lanes (PM 1406: BX-3 Layout, BX-4 L1). BX-1
can land as soon as BX-0 has; it does not wait for rendering. BX-0 and BX-1 do not wait for PM 1410's conditions;
BX-2's memo does. BX-1 lands before the first box-only entity exists.
Rev 2.1 offered BX-4 a fallback split by stage (stage 3 first, then stages 1–2). It is withdrawn (R1 F8): after
the first half, stages 1–2 would still read DOM children and reparent them while stage 3 wrote the relation, which
is the half-and-half state the first paragraph of this section forbids. BX-4's memo may propose a split only if
each half moves complete producers, so that every stage in a half reads and writes the same relation. BX-2's
split rule is in its row: complete readers per half, and one admissible seam.

**Routed to per-PR memos (R3 F5).** Live text, nothing decided here: the receiving memo takes its item.

| # | Item | Receiver |
|---|---|---|
| (a) | *The style-generation contract.* Counterparts: L3 **and L1** — `apply_active_animations` is the animation phase's writer, and L1's ADR 30 migration changes how it writes (the architect's structural review of `5d831175` r1, note 1; "review" below is that series). To agree: the form of the two queries (one counter or two; "one contract" settles neither, N-5); which input falls under which query, a change of resolved generated text among them; that the copy-rewrite step is on the "cannot skip" side of a time-only frame (review of `cff94389`, note 1); and that the answer is the one the architect's time-only-frame ruling writes (the architect's STATE item U21, `#11-animation-time-only-frame-gate`; unwritten, waiting on X32) | BX-2's and BX-3's memos; BX-4's for the anonymous half (R3 F13) |
| (b) | *The re-prepare's deletion.* When C-reprepare passes in BX-2's PR, BX-2's PR deletes the re-prepares; what remains is BX-4's (`dependency-order.md` X33 since v19; review of `5d831175`, note 3: no dead preparation is carried across slices) | BX-2's memo, and BX-2's Removes column |
| (c) | *One box-generation predicate: four parts, three forms* (2″ and 7 of PM 1600, `rulings/2026-12-06-box-generation-predicate-forms-and-inputs.md` r1, which replaces 2′ of PM 1595, with its 2″-a, its input (iii) and its "text nodes are outside the predicate" corrected by A–F of PM 1745, `rulings/2026-12-12-box-generation-predicate-base-case-and-replaced-gate.md` r1, and its 2″-a heading, 2″-b's count, item 7 and PM 1745's F and C's wording restated by PM 1749, `rulings/2026-12-12-box-generation-predicate-cause-homes.md` r1, whose second opinion, asked by the PM, is pending; item 6 of PM 1595, `rulings/2026-12-06-replaced-origin-suppression-one-predicate.md` r1; reviews of `5d831175` and `cff94389`, note 2 of each; NF3-1, NF3-2). One module of pure functions; nothing it computes is stored. **Parts and forms (2″-a; A, B, D of PM 1745; PM 1749).** The **rendering root** (one term, used by R, BX-1 and §7; S45-7) is the Document entity the pass renders — which Document a pass renders is the browsing-context slot's fact (§7); until that slot replaces the choice, it is the Document `create_document_root` registered (the accessor below), and BX-1's root component marks it as a root without choosing it (N5-7, N7-3): one of BX-1's roots, of which there may be several. Each cause of "generates no box" is written once, in one of four parts (PM 1749). **M(N)** = "N is in the flat tree of the document being rendered"; every form asks it first, and where it is false the form is false and R is not asked (N7-8). **S(N)** = "N itself behaves as `none`", one per kind of subject: an element, its computed `display` is `none`; a pair, its computed `content` is `none` or its computed `display` is `none`; a Text, no cause today (always false) — CSS Display 3 §2.5's "if a text node is defined to behave as display: none, it generates no text sequences" goes here when a specification defines one (N7-9). **C(X)** = "replaced child suppression applies to X" (D of PM 1745: IBP's one answer, F4 minus I1's exemption for a button-layout element's content, not F4 as is; the exemption is written once, in IBP, and C names neither F7 nor `button`; which button-layout element's content source is a flat-tree child is IBP's "spec-fixed content sources", `2026-09-inline-box-predicate.md:1216-1224` at `78c34407`; whether the answer covers the elements of CSS Display 3 Appendix B is IBP's). The replaced suppression (CSS Pseudo 4 §4.1; CSS Content 3 `<content-replacement>`) is written here and only here, not in a form: the pseudo-elements of a replaced origin and the children of a replaced element drop out by the same part, through R. **R(X)** = "X draws its flat-tree children and pseudo-elements by CSS box generation" = ¬S(X) ∧ ¬C(X) ∧ R(X's flat-tree parent). **Base case: R(rendering root) = true** (A of PM 1745, a definition: the Document is asked neither S nor C; it carries no `ComputedStyle`, §4). R is asked only on a node whose M holds and on its ancestors; that chain reaches the rendering root, so R always has a value (N7-8). A `display: contents` X satisfies R; pseudo-elements follow the same part as children, so an element to which suppression does not apply generates its pseudo-elements too. **Element form G_el(E)** = "E generates its own box" = M(E) ∧ ¬S(E) ∧ E's `display` is not `contents` ∧ R(E's flat-tree parent) (B of PM 1745: the root element passes by R(Document) = true; the rendering root itself is not asked in a form, it is a member by the pass's definition, §4). `display: contents` (no own box, children drawn) is a condition of the element form only, in neither S nor R. **Pair form G_pair(E, kind)** = "the pair generates a box (or text)" = M(E) ∧ ¬S(pair) ∧ R(E). A `display: contents` origin's pair generates; a pair whose own `display` is `contents` has no box of its own but its contents generate, and it counts as generating. **Text form G_text(T)** = "T is in a generated text sequence" = M(T) ∧ ¬S(T) ∧ R(T's flat-tree parent) (C of PM 1745 as restated by PM 1749: CSS Display 3 §2.5 has text sequences generated, or not, with the parent's children). The answers equal those of PM 1600 with A–E of PM 1745, except that G_pair and G_text now ask membership in the flat tree of the document being rendered, as G_el did: on a chain that does not reach the rendering root they answer false (PM 1749). The count of conditions is not an invariant; the part names and the three forms are. Empty text and white-space collapsing belong to text-sequence assembly (box construction and layout) and are not causes in the predicate. **Inputs by part (2″-b, read by part per PM 1749; their number is not fixed):** M ← flat-tree membership and the flat-tree parent chain; S ← the subject's computed `display` (element, pair) and computed `content` (pair); C ← whether replaced child suppression applies to E and to each ancestor (E of PM 1745); R ← the ancestors' S and C, passed by the caller that walks the tree, as the parent's R, an argument of its walk state and not stored; the style walk, which descends under `none` too, passes R = false when it descends under it (§4, the `display: none` item). **Callers and their forms (2″-c); this is the authoritative list.** Pair form: box construction's skip (until BX-3, which deletes it, today's pseudo spawner `generate_pseudo_entity`, the replaced-origin prerequisite's call site — N5-4); the style pass's outcome judgement (§4 contract); generated-content resolution's keep / clear of the pair's text (§4 table, "Generated text"); a pseudo-element's counter operations. Element form: the key of the PM 1561 slot ("did this pass derive a box" for the entity, §5.1); LC-1's counter operations of an element (G_el or R, per 2″-d); box construction's omission of an element's own box (`display: none` / `contents`, and the children of a replaced element, which drop out through R — N4-4). Text form: box construction's inclusion of a Text member (§4; C of PM 1745). Whether layout lays out a replaced element's children today is checked by BX-0's census; if it does, that is a defect whose receiver is the predicate's memo (BX-3). Counters on a replaced element's descendants, which CSS Lists 3 §4.5 leaves undefined, have no effect under the element form: a rung-2 reading, recorded in the predicate's memo (N4-2). No caller looks at `display`, replacedness or the flat tree itself. **A new cause (item 7 as restated by PM 1749).** A new cause of "generates no box" is added once, in one of M, S (for one kind of subject) or C; the forms and the callers do not change. A cause by which a node and its descendants generate nothing (it behaves as `none`) goes in S, which R and the forms both read, not in two places: Contain 2's top-layer exception, when implemented, is one condition in the element's S. The authoritative list of the parts' contents is the predicate's memo (BX-3's, agreed with LC-1c2's), not the ruling. **Which slice creates the module (IMP-2; memo text, not ruling text: the items of PM 1595 and PM 1600 are unchanged, and this changes only which slice creates the module first and which memo picks its crate).** The module is created by the first slice that lands with any caller of it — the PM 1561 slot's PR (its key), BX-2 (box construction's own-box omission), LC-1c2 (G_el or R, per 2″-d) or the replaced-origin prerequisite PR (the suppression, C), whichever lands first — with R and the form its own caller uses; each form lands with its first caller, and no form lands without one (S45-4). A creator that lands before IBP-classify / IBP-layout puts C on that time's replaced source with I1's exemption included, so no intermediate state drops a button label; when IBP lands, C's body becomes IBP's answer, callers and forms unchanged (D of PM 1745). A later slice with a caller uses the module it finds, adds the form it needs if absent, and adds no second predicate. Its crate, one that style, resolution, box construction and counters can reach, is chosen by that first slice's memo and agreed with BX-3's and LC-1c2's memos (PM 1595's effect note had those two choose; they remain the parties to the agreement); the list of the parts' contents (item 7) stays BX-3's memo's. **How the module identifies the rendering root (memo text, not ruling text; rev 2.4.10):** through one accessor, which it calls and does not reimplement. That accessor is `EcsDom::document_root()` (`elidex-ecs/src/dom/mod.rs:532` at `78c34407`), which returns the Document `create_document_root` registered (`:500-503`); it keeps returning that Document until the browsing-context slot (§7) replaces the choice, in the same accessor. BX-1 only marks it as a root by its component: it does not choose among several Documents (others exist through `create_document_node`, `:520`) and changes neither the accessor's choice nor the module (N7-3). No edge. No slice reads `display`, replacedness or the flat tree itself in the meantime: that is forbidden form (y) of the PM 1561 slot's requirement (§5.1). Within one pass every caller evaluates it on the same input; whether that is the pair's style before or after animation application, and what happens when an animated `content` crosses `none`, is BX-3's memo's, agreed with the animation umbrella's slice 5 (NF-5); until that is decided nothing lands in which the callers use per-stage different inputs (PM 1595 item 6). LC-1's per-PR memo names the element side `box_generation(style)` (its D-L1-4; as the element form it also takes the parent's R, 2″-b) and holds the pseudo side's fact "structurally" in `generate_pseudo_entity` (`pseudo.rs:60`), the spawner BX-3 deletes: that fact needs a home that survives BX-3. **Left to LC-1c2's memo (2″-d), not decided here:** does a `display: contents` element set, reset or increment a counter? CSS Lists 3 §4.5's examples of something that generates no box are an element with `display: none` and a pseudo-element with `content: none`, and it does not name `contents`; LC-1c2's memo writes, as its reading of the specification, whether the element side asks G_el (its own box) or R (it draws its children) — either is a function of the same module (§3; §7 proposal 8) | BX-3's and LC-1c2's memos |
| (d) | *Layout invalidation after a copy rewrite.* When the rewrite changes a value that affects layout (`width` of a `::before` under `:hover`), the relation and the stamp do not move, so whose trigger invalidates layout is open (review of `cff94389`, its item for plan-review) | BX-3's memo |
| (e) | *Generated text of a hidden `aria-labelledby` target* (C-a11y-labelledby-hidden). **Answered in rev 2.4.1** (N-1, rung 2): generated text mirrors box generation (§4 table), and resolution does not visit `display: none` (`generated_content.rs:106-108` at `78c34407`), so a hidden target carries no generated text and contributes none to the name; the hidden node's own text is still traversed (ACCNAME 1.2 §4.3.2 step 2) | none: C-a11y-labelledby-hidden pins it (BX-3) |
| (f) | *Whether one pass can publish* replace (§4; R2 F23). With it, BX-3's two smaller items: F-4's UA rules and forced values for `::before` / `::after` (§4; R2 F15), and the reconciler's detail under a structural stop (§4; R3 F7), with resolution's detection of a structural stop, whose walk carries no completion signal today (§4 "One reconciler per fact"; nit 7); and whether `contents` computes to `none` on the unusual elements of CSS Display 3 Appendix B today, and by which classification (§3 Display 3 §2.5 row; N-7) | BX-3's memo |

**What rev 2.2 moves between slices** (the architect's scope ruling, items 1–3). Rev 2 and 2.1 had
"`ensure_table_wrappers` leaves layout dispatch" in BX-4's row. It is now BX-2's, by agreement with L1 via the PM
(2026-12-06). BX-4's row keeps the change of fixup's output. For the PM: this widens BX-2's owned change; the slice
set and the order are as before.

**File-size rule.** At `ffd3c0c7` no file in §1 exceeded 1000 lines. At `78c34407` one does:
`elidex-ecs/src/dom/tree/mutation.rs` is 1005 lines (`elidex-layout-table/src/lib.rs` 894,
`elidex-render/src/builder/inline.rs` 860; `wc -l`, verified 2026-12-06). A slice that touches `mutation.rs` (BX-3
deletes K1 there) does the touch-time split first, as a standalone prerequisite, on the cohesion judgment its memo
records. A slice that would push another file past 1000 splits it first in the same way.

### §5.1 Edges to other programs

| Edge | Direction | Statement |
|---|---|---|
| P2 / X09, X29 → BX-2 | P2 first (X29 landed: #872, `ece6959f`) | Box construction consumes the shared verified projection for order and origin. It adds no second flat-tree derivation and no local slot table. |
| BX-2, BX-3, BX-4 → L1 reader-projection plan (`2026-12-shadow-slot-reader-projection.md` on `origin/main`) | this program removes | L1's plan `:40` and `:52`. The mid-style pseudo handoff disappears with BX-3, in the same cutover as its producer. The mid-layout table re-prepare (PM 1393 condition (2)) has **one receiver: the BX-2 → BX-4 handoff** (agreed with L1 via the PM, 2026-12-06). There are two re-prepares inside table layout at `78c34407` (R2 F14): `elidex-layout-table/src/lib.rs:365`, after W11, and `grid.rs:247`, at the end of `wrap_non_matching_children` (called from `lib.rs:76` and `grid.rs:153`); "the re-prepare" below means both. BX-2 moves the invocations out of layout, so the re-prepare no longer sits in the middle of a table's row reads; it is deleted only after it is confirmed that every caller that runs layout (§4 rule (ii): the publishing entry's callers and the paged entry), after the move, gives the same result without re-preparing. That confirmation is the handoff's acceptance (cell C-reprepare), agreed between BX-2 and BX-4; if it is confirmed in BX-2's PR, that PR deletes the re-prepare, and whatever the handoff leaves is deleted by BX-4 with the writes (§5 "Routed", (b)). Rev 2.1 had "disappears with BX-4" alone. Counterpart line for L1's plan: §7 proposal 4; the wording is L1's and goes through the PM. |
| PM 1393 (1) | shared | One writer population: §1.1. L1's table already classifies the other files as fixtures. |
| PM 1393 (3) | carried | BX-2's entry is measured with the same three counters (builds, bucket copies, member IDs copied) on L1's intrinsic fixture at N = 16 / 32; copies are bounded per pass and never proportional to the whole root per lookup. |
| Tree-model X10 (`ta` / `tc`) ↔ BX-1 | one contract | "What a child accessor returns" is decided once. BX-1 adds the node predicate for enumerations; it does not redefine the ShadowRoot exclusion that tree-model retires. |
| X18 / C-4 ↔ BX-2, BX-4 | shared contract | Fragments stay keyed by box identity. With fixup out of `dispatch_inner` (from BX-2 on, I-window), a probe performs no topology write, which is the I-phase fact C-3a §2 records. No ordering is required in either direction. |
| P2 slice C ↔ BX-3 | settled, no order (PM 1409) | Pseudo position is a box rule. P2's projection covers elements and text; slice C derives no generated content whether it lands before or after BX-3. The erratum to P2's umbrella (six places, rev 1 line numbers `:58` `:61` `:76` `:77` `:85` `:110`) is L1's; this memo records it and does not write it. Read at `origin/main` `78c34407`: P2's umbrella `:61` names "joint P2 assignment and BX-3 box-order fixture" and `:79` the rendering dependency (X33). Until BX-3 lands, DOM-linked pseudo nodes keep #832's interim classification. Slice C has landed first (#886, `e1ce7242`): it keeps only the handoff the old rendering needs and adds no pseudo to the verified P2 API. The joint cells are C-slot-gen and C-host-gen. |
| L3's answer type → BX-2 | L3 first (PM 1406) | The type of the public mapping (event target; boundary or "no boundary") is decided by L3 before BX-2's memo is written. The per-reader rules come with BX-3's memo. |
| L3, L1 ↔ BX-2 (condition 2; the style generation) | contract | If invalidation needs a structural-change generation from ECS, its form is L3's and it does not name a box type. Agreed in BX-2's memo. It is the same surface as the version contract L3 builds in `#11-ecs-component-write-capability` (X32: a writer of a rendering input advances a version on success; the animation umbrella's time-only frame reads the same version). BX-2's memo names X32, and L3 decides the two as one contract from which the structural and the style generation are read, and no second contract (architect review of `b032e4f3` r1, note 1; `dependency-order.md` §4 v17; R3 F17). For the style generation the counterparts are L3 and L1, because the animation phase is one of its writers (§5 "Routed", (a)). |
| L1's P2-D per-PR plan ↔ BX-2, BX-3 | L1 names the dependency per row (PM 1494) | P2's D row has paint and hit testing consume box order. L1's plans have landed (#889 `94f9308f`, #893 `b4563b12`): `2026-12-shadow-slot-downstream-integration.md:13` waits for rendering's "published relation and origin mapping" before migrating downstream traversal, and `:18` records that BX-2 has no landing and that BX-4 starts after it (read at `78c34407`). This memo adds no order; BX-2's and BX-3's memos read L1's rows when they are written. |
| `#11-layout-box-retained-after-display-none` (PM 1510; Owner Layout, on hold in the ledger — 「hold 中、着手は hold の解除の後」, as read 2026-12-06; Re-eval 2026-12-19) → BX-2 | settled: the slot first, as a prerequisite (PM 1561) | PM 1561, a third option, neither OQ-5 reading (a) nor (b) (§8.1): the rule is put now in the single home that BX-2 will own, Layout lands it alone, and BX-2 only inherits it. Two records of this order existed (R1 F11): PM 1561's wording, "pass it first as a prerequisite", which this memo keeps, and `dependency-order.md` X33 as of v17, which said there was no ordering edge. The architect has corrected X33 in v18 (2026-12-06: the edge slot → BX-2 is added, v17 was a copying error), so the two now agree. The box rule itself (CSS Display 3 §2.5: no box for the element or its descendants) is BX-2's, cell C-none. Condition: the fix that lands does not create a rule that BX-2 replaces; the architect's structural review checks it. **Requirement for the slot's per-PR plan** (the architect's criterion, review of `b032e4f3` r1). Inheritable form: one place at the exclusive boundary of the rendering entry (where layout's result is published), in a rendering crate; the key is "did this pass derive a box" for the entity, not its `display` value (an entity for which this pass derived no box holds no layout output: `LayoutBox` and fragment-store entries); the geometry seam only reads. Forms that BX-2 would replace, forbidden: (x) adding removal to the `Display::None` branches of layout algorithms; (y) the seam or a reader looking at `ComputedStyle.display`; (z) walking from the `display: none` element through the `composed_children` family of helpers to remove; (w) placing the removal in `elidex-ecs` teardown or in a DOM crate. The key is the element form G_el of the one box-generation predicate; if the slot's PR is the first slice to land with a caller, it creates that module with R and G_el and its memo picks the crate, agreed with BX-3's and LC-1c2's memos (§5 "Routed", (c); IMP-2, S45-4). The plan states what the same stage removes in the other "did not derive" cases (a `display: contents` element itself; a child no longer assigned to a slot; a subtree that drops out of the flat tree). The plan also states how its stage finds an element that no walk reaches (for example a removed element): a query of `LayoutBox` holders, as generated-content resolution finds its holders by query (§4 table, "Generated text") — receiver: the slot's plan (routed per PM 1744). The slot's acceptance needs only `display: none`, but with the key "did this pass derive a box" the other cases follow the same rule: each place where behaviour changes is a cell, or the plan says why nothing changes. If the inheritable form turns out impossible before BX-2, the plan does not land a near form and returns to the PM (that is OQ-5 reading (b)'s side). **Facts the slot's plan starts from** (R1 F14; inputs read at `78c34407`, not decisions): nothing records today that a screen pass derived a box for an entity; the fragment store is cleared at the start of every screen pass (`elidex-ecs/src/dom/geometry.rs:106-113`), so the stale source is the `LayoutBox` component, which the seam returns as its N = 1 fallback (`:256-261`); `LayoutBox` is written only through `set_layout_box` (`:140`) and `layout_box_mut` (`:169`), and there is no removal entry; probes write `LayoutBox` inside the same pass; publication is `screen_layout_pass` in `elidex-ecs`, so the one point in a rendering crate before it is the end of the closure in `elidex-layout/src/layout/mod.rs:441-446`. |
| `#11-pseudo-generation-on-replaced-originating-element` (open; line-box program, `2026-08-line-box-decorated-inline-content.md`: its replaced-origin pseudo prerequisite PR, required before PR-1a; the slot closes at that PR's landing, as its record says) ↔ BX-3 | a contract, **no ordering edge** (ruling (b) of `rulings/2026-12-06-render-constructs-r2-cross-program-rows.md` r1, PM 1576; its items 2 and 3 replaced by 2′ and 3′ of `rulings/2026-12-06-replaced-origin-suppression-one-predicate.md` r1, PM 1595, and 2′ in turn by 2″ of `rulings/2026-12-06-box-generation-predicate-forms-and-inputs.md` r1, PM 1600, which adds item 7; its 2″-a heading, 2″-b's count and item 7 restated as parts by `rulings/2026-12-12-box-generation-predicate-cause-homes.md` r1, PM 1749) | The suppression of CSS Pseudo 4 §4.1 on a replaced originating element is unimplemented today, and that slot is its one receiver; rev 2.2 listed the case among BX-3's "no box derived" cases without citing it (R2 F6). (1) The replacedness predicate is the one IBP classification; the slot's prerequisite PR and BX-3 both call it (from inside the part C of (2″), which R reads). What C reads is IBP's one answer, "replaced child suppression applies" (F4 minus I1's exemption for a button-layout element's content), not F4 as is; the exemption is written in IBP only, and a creator that lands before IBP includes the same exemption (D of PM 1745, `rulings/2026-12-12-box-generation-predicate-base-case-and-replaced-gate.md` r1; §4 table). (2″) There is one box-generation predicate in one module, written as four parts and three forms (PM 1749): M (in the flat tree of the document being rendered, asked first by every form), S (the subject itself behaves as `none`, one per kind: element, pair, Text, the last empty today), C (replaced child suppression applies: IBP's answer) and R(X) ("X draws its flat-tree children and pseudo-elements by CSS box generation" = ¬S ∧ ¬C ∧ R(parent); R(rendering root) = true, A of PM 1745); the forms G_el, G_pair and G_text. Each cause is written once, in one part; the count of conditions is not an invariant. The replaced suppression is written once, in C, not in a form; every party that asks calls the one module (one of the forms, or R where 2″-d allows it; N4-3) and none looks at `display`, replacedness or the flat tree itself; the parts, the inputs by part and the callers per form are §5 "Routed", (c). (3′) If the prerequisite lands first, it puts the suppression into the predicate at the predicate's home of that time (the module: an earlier creator's, or the one the prerequisite PR creates as a creator of §5 "Routed", (c); until a creator lands, the fact sits on the `generate_pseudo_entity` side), and BX-3 only moves the predicate's callers and does not touch the suppression. If BX-3 lands first, BX-3's predicate does not contain replacedness: the replaced-origin cells — box, outcome and generated text (C-replaced-gen) — are each written "passes once fixed" with the slot as receiver, and the prerequisite PR adds the suppression inside the predicate; no caller changes. Since PM 1600, "the predicate" in (3′) means the predicate's part for the suppression (R's clause; C since PM 1749); the reading of "home of that time" above is memo text (IMP-2, S45-4), the ruling's item is unchanged. **Creator line for the prerequisite PR's memo (S45-4):** if it is the first slice that lands with a caller of the module, it creates the module with R (and the form its own caller uses) and picks the crate, agreed with BX-3's and LC-1c2's memos (§5 "Routed", (c)). (6) One input per pass: §5 "Routed", (c). (7) A new cause of "generates no box" is added once, in one of M, S or C (PM 1749; a cause that behaves as `none` goes in S, which R and the forms read); the list of the parts' contents is the predicate's memo's (BX-3's, agreed with LC-1c2's). (4) The slot is closed by the prerequisite PR's landing. |
| L1's ADR 30 storage plan (`2026-12-animation-state-adr30-migration.md`, #894; slot `#11-animation-state-adr30-side-store`, PM 1503) ↔ the style-target contract | decided, **no edge added** (ruling (c) of the same file; PM 1576) | That plan keeps `ActiveAnimations` "on the target" (its `:18` at `78c34407`), one per entity, with "full ID" as entity identity (`:13`); this memo's target is a pair on the originating element (R2 F8). (1) Key = target ID = (the originating element's full ID, pseudo kind); "full ID" keeps the ADR 30 plan's meaning. (2) A pseudo target's animation state lives per kind in a component on the originating element, never on the box entity; `p` and `p::before` never share an instance. (3) X33 / BX-3 decides identity and lifetime; the ADR 30 migration (L1) decides the storage shape, and animation keeps no origin / kind table of its own. An asymmetry that is intended (R3 F18): when a light child loses its slot assignment, the element's own target continues (that plan's `:11`: "Target component and playback continue"), while its `::before` target disappears, because a pseudo-element is generated only for an origin in the flat tree (C-unassigned-gen). (4) The order stays BX-3 → slice 5; the ADR 30 migration does not wait for BX-3. L1 writes its own counterpart line. |
| LC-1 (LC-1c2, in the per-PR memo `2026-11-lc1-per-element-counter-step.md`, branch `layout-lc1-plan` at `7428cfe0`, not on `main`; its umbrella is `2026-11-list-counter-ua-rule-and-hints.md`) ↔ BX-3 | same walk | Both change the generated-content walk. The traversal order is the shared contract (I-order × I-node); whichever lands second rebases onto it. After BX-3 a pseudo-element's counter operations are read from the pair's resolved style on the origin (§4), in the same stage that skips elements generating no box. The two memos also share the one "does this generate a box" predicate: LC-1's `box_generation(style)` (D-L1-4) and the pseudo side, which LC-1 leaves in the spawner BX-3 deletes (§5 "Routed", (c)): an element's counter operations call the element form or R, per 2″-d, a pseudo-element's the pair form (PM 1600 2″-c). One question stays with LC-1c2's memo (2″-d): whether a `display: contents` element moves counters, read as G_el or as R (§5 "Routed", (c)). Counterpart lines for LC-1's memo: §7 proposal 8. |
| Line-box lane (`2026-08-line-box-decorated-inline-content.md`) ↔ BX-3 | same site | `inline/collect.rs:293` (at `78c34407`; `:295` at `ffd3c0c7`) changes its source from marker + `TextContent` to provenance + `GeneratedText`. The `StyledRun` it produces is unchanged. |
| `#11-dom-text-code-unit-fidelity` (text-characterdata umbrella; DOM-Codex, PM 1630) ↔ BX-3 | **no ordering edge**; the later lander adapts (`dependency-order.md` §4, the row "CharacterData の格納と境界の演算", v26; v27 adds PM 1631's sentence to the same row) | The CharacterData storage is one DOMString type; rendering and accessibility read the one scalar projection of that type and do not write it back. BX-3's generated text (`GeneratedText`) is a scalar producer on that row, not a DOM CharacterData: whichever of BX-3 and the storage change lands second adapts to the other. |
| `#11-forced-style-layout-flush-on-script-read` (X01) | contract + risk, not order (PM 1740; `dependency-order.md` v34, v39) | Once a script read can force layout, every W-row becomes reachable inside a script task. X01 creates no defect and widens reach; no edge puts it after BX-5. Note (ruling (e) of the same file; PM 1576): X01's cells that read geometry over a table or over generated content name this program. That `parentNode`, the child count and live collections do not change right after such a read is C-version's side (BX-5). **Contract (PM 1740, `rulings/2026-12-12-layout-publish-entry-bx2-x01.md` r1):** one entry publishes layout — the same function the frame runs; the hit boundary and X01's script reads join it as callers, with no hit-only or script-only path. The paged path is not a caller: it is a separate entry that does not publish, and the entry gets no paged mode (PM 1749, `rulings/2026-12-12-paged-entry-not-publishing.md` r1; §4). Whichever of BX-2 and X01 lands first creates it; the later one adds only its callers and the paths that reach it. The entry's duties are the same whoever creates it: it contains box construction as a phase (§4; if X01 creates it first, BX-2 adds that phase), and it keeps FU-3 (computed style equal at frame time and forced time) and FU-6 (consumer state continues across calls) — the hit boundary's call breaks neither. Its content (what of "update the rendering" it includes) is written by the creating side's memo and agreed with the other side's owner through the PM. The path from script (the injection boundary of FU-5) and the order with `ScriptSession::flush` (FU-R2) are X01's; BX-2 builds neither even if it lands first, since the shell's hit boundary calls the entry directly. Script geometry getters are condition-2 readers whose receiver is X01: condition 2 holds for them when X01 lands, not when BX-2 does (§5.3). Both are Layout's (FU umbrella). |
| `#11-dom-atomic-move` (X28) | none | After BX-4 rendering performs no move. |
| F-4 (`2026-11-ua-defaults-in-html-element-handlers.md`, branch `layout-ua-defaults-handlers-plan` at `f83cf80b`, not on `main`) ↔ BX-2, BX-3 — the generated-content face | same lane, no order | (1) F-4 records "a host's generated `::before` / `::after` entities are its children" as a defect and names this slot as its receiver (its §0, §1.1, §9.5; PM 1383, PM 1385): BX-3 removes it, and F4-3p-dir's cell for contained-text auto directionality passes without a filter once it has. (2) The UA shadow templates and the forced values that F-4's handlers hold are inputs to box construction; F-4 builds no pseudo path, and R1 F3 does not change that (§4). Counterpart line for F-4's umbrella: §7 proposal 5. |
| F-4 (same memo, `f83cf80b`) ↔ BX-4 — the table-fixup face (R1 F10) | BX-4 receives; no order | F-4 routes a second defect here: table fixup reparents author nodes under anonymous elements, which "can change the parents the cell → table walk climbs after a layout" (its §1.1, `:1099-1102`; §9.5, `:3186-3188`). F4-3p-tbl's plan records a cell taken after a layout pass with this slot as receiver, and says it did not measure whether an anonymous box stops the walk. Rev 2.1 had no BX-4 edge and no cell for it. After BX-4 no author node is moved, so the walk climbs the same parents before and after layout: cell C-tbl-walk. `dependency-order.md` X33 has the same gap: §7 proposal 6. |

### §5.2 Ownership lines (ruling)

Rendering owns the producers, box construction and the box-tree representation. DOM / ECS owns what an ordinary
parent, a child list, a Range index, a slot notification and a public event target mean, and owns the acceptance
tests for them (the "L3" rows of §6). Rendering does not decide those alone: BX-2's public-target query and BX-1's
node predicate are specified by L3 and consumed by rendering. Lanes, each with the record that assigned it (R1
F30): BX-3 is Layout's and BX-4 is L1's, in parallel (PM 1406); BX-1 is L3's (the ruling, as `dependency-order.md`
X33 records it); BX-0, BX-2 and BX-5 are Layout's as the lead of the program (PM 1383). The accessibility walk is
DOM / ECS's crate. Its enumeration, roles, sectioning, hidden test and labelledby traversal stay on the flat /
document tree (§2; BX-2's memo records the classification); BX-3 adds its one new read, generated text, from the pair's content on the originating element; BX-4
changes no accessibility reader. L3 reviews the classification and BX-3's cutover. The shell consumes hit results
at one boundary, `PipelineResult::hit_test`, where the public-target mapping is applied; shell / app has no driver
today, so BX-2's memo owns that cutover and says so. The move of fixup's invocation into BX-2 touches
`elidex-layout-table`, L1's crate for BX-4: Layout makes that change by the agreement of 2026-12-06 (§5).

### §5.3 Facts recorded as inputs since rev 1 (not decisions)

**BX-2's reader population is defined by concept (R1 F1, F2).** It is every production read, in a rendering crate,
of the child direction or the parent direction of the tree: of `TreeRelation` through any `EcsDom` accessor, or of
the composed / flat helpers. Rendering crates are `elidex-style`, the layout crates, `elidex-render`, `elidex-a11y`
and the rendering paths of the shell. Each member moves onto the entry of §4, or BX-2's memo says why it stays
DOM-keyed. Two classes are in the census and do not move, by rule and not by default (R2 F2, F9): readers that run
in the style phase (`elidex-style`: 21 of the 109 raw census lines, where R2 recorded 19; the style walk, counters
and generated-content resolution) read the projection, the flat tree, because the relation of the pass does not exist yet and the
previous one is invalid; and accessibility's document-semantics readers (§2). A helper name is not the definition: rev 2.1 counted the calls of five helpers and so missed the raw
child readers and every parent-direction reader.

Census command, a starting expression that BX-0 widens against the navigation API at its base, as §1 did for the
writers. Raw count at `78c34407`: 109 lines in 43 files (verified 2026-12-06 via
`git grep -n -E '[.:](children|children_iter|children_iter_rev|get_first_child|get_last_child|get_next_sibling|get_prev_sibling|get_parent|flat_tree_parent|first_element_child|last_element_child|next_element_sibling|prev_element_sibling|composed_children|checked_[a-z_]*children|child_list_uncapped|is_ancestor|is_ancestor_or_self|is_child_of|find_tree_root|find_tree_root_composed|traverse_descendants|walk_structural_children)\(|(composed_children_flat|compatibility_children|flatten_contents)\(' 78c34407 -- crates/css/elidex-style crates/layout crates/core/elidex-render crates/dom/elidex-a11y crates/shell ':!*/tests/*' ':!*/tests.rs' ':!*_tests.rs' ':!*/benches/*'`;
control: the 18 known members below and `tree.rs:49`, `names.rs:126` are each returned once). The count is raw:
inline `#[cfg(test)]` modules are still in it, and the production classification by the counting rule of §1 is
BX-0's. The pathspec is not `':!*test*'`: that form drops `elidex-layout/src/hit_test.rs`, a production file.

Known members at `78c34407` (R1's dry-run; each line read for rev 2.2; members, not the definition):

- *Child direction, raw* (6): `elidex-layout-block/src/positioned/mod.rs:194` (absolutely positioned descendants),
  `paint_order.rs:143` (positioned layer bubbling), `elidex-layout/src/layout/mod.rs:235` (`shift_descendants`),
  `elidex-render/src/builder/walk.rs:770` (`is_cell_empty`), `elidex-layout-block/src/helpers.rs:297`,
  `elidex-layout-table/src/helpers.rs:111`. Left on the DOM, an absolutely positioned `::before` is never collected
  and a cell holding only generated content reads as empty (cells C-abs-gen, C-empty-cell).
- *Parent direction, "is root"* (7): `get_parent(entity).is_none()` in `elidex-layout-block/src/block/mod.rs:677`,
  `elidex-layout-flex/src/lib.rs:555`, `elidex-layout-grid/src/lib.rs:585`, `elidex-layout-multicol/src/lib.rs:311`,
  `elidex-layout-table/src/lib.rs:867` (root ⇒ containing block), `elidex-render/src/builder/walk.rs:233` and
  `elidex-layout/src/hit_test.rs:192` (root ⇒ stacking context). Left on the DOM, every box-only entity becomes a
  containing block and a stacking context (cell C-root).
- *Parent direction, membership and ancestor walks* (5): `elidex-layout-table/src/fragment.rs:74`, `lib.rs:128`
  (a row's row group; an anonymous row under `thead`, cell C-frag), `elidex-render/src/builder/paint/mod.rs:795`,
  `builder/walk.rs:486`, `elidex-a11y/src/tree.rs:230` (the sectioning-ancestor walk: it stays on the document
  tree, §2).
- *The five helpers*: 39 production calls at `ffd3c0c7` (scout, static, counting rule of §1; verified 2026-12-03 by
  the scout's `prodgrep.py` run with a known test hit as control): `composed_children` 9, `composed_children_flat`
  13, `compatibility_children` 11, `flatten_contents` 3, `ComposedTraversal::children` 3; `composed_children_flat`
  13 + `flatten_contents` 3 = the 16 flat-helper sites L1's plan cites. Not re-counted at `78c34407`, where
  `generated_content.rs` no longer names `ComposedTraversal`.

- *Accessibility* (read at `78c34407`; R1 F4). The tree walks `composed_children` (`tree.rs:49`, `:133`) and name
  computation does too (`names.rs:126`). Both key text on `TextContent`: `tree.rs:94-100` emits a `TextRun`,
  `names.rs:120-123` appends the text. Neither filters `PseudoElementMarker`, so generated text is in the tree and
  the name today. After BX-3 a pseudo box has no `TextContent`; left alone, generated text would silently leave
  both. That is not a choice left to a per-reader rule: PM
  1406's per-reader rules are caret, selection and Range. ACCNAME 1.2 §4.3.2, "Name From Generated Content",
  requires the `::before` / `::after` text in the name; CSS Content 3 §1.1 recommends generated content in the
  tree, and elidex adopts it. So BX-3 adds the generated-text read from the originating element to both readers
  (C-a11y-gen), gives its node an identity derived from the target ID (today's is the pseudo Text's entity, `tree.rs:90`), and
  removes the child separator that today joins it to the content (`names.rs:126-135`: "x y z"; R3 F1). Everything else these readers ask stays on the flat / document tree (R2 F2): `composed_children`
  does not flatten `display: contents`, so a `ul` with `display: contents` keeps its node; the sectioning walk
  (`tree.rs:230`) and the labelledby text walk, which has no hidden test (`names.rs:107-131`), keep their answers
  (C-a11y-contents, C-a11y-section, C-a11y-labelledby-hidden). On that walk an anonymous box is never met, so it
  has no node (C-a11y-anon). L3 reviews.
- *Hit results* (read at `78c34407`; R1 F5). `PipelineResult::hit_test` (`elidex-shell/src/lib.rs:274-280`) calls `prepare_slot_projections` before every hit (`:278`) and returns the raw result of `hit_test_with_scroll`. That re-prepare is a re-prepare site BX-2 removes (IMP-4). After BX-2 the hit boundary is a geometry reader: in the invalid window it first brings layout up to date through the entry that publishes layout (the frame's function; §5.1 X01 contract), then answers from that layout (§4 condition 2, the ruling's text). At `78c34407` no such entry exists and no geometry reader brings layout up to date: `getBoundingClientRect` and the `offset*` / `client*` getters read `LayoutBox` as they find it (`elidex-dom-api/src/element/layout_query.rs:12-32`, `:138`, `:336-338`; no layout call under `crates/script` or `crates/dom`, control `layout_tree` in `crates/shell`), and a flush on a script geometry read is the open slot `#11-forced-style-layout-flush-on-script-read` (X01, §5.1). So BX-2's memo pins the entry: one rendering entry that publishes layout (§4, "One entry publishes layout; box construction is a phase of every caller that runs layout"; the paged entry is not it, PM 1749), shared by the hit boundary and X01's script reads, not a hit-only path; its call in `PipelineResult::hit_test` in place of `:278`; whichever of BX-2 and X01 lands first creates it, with the duties of the contract (§5.1 X01 row; PM 1740). Its consumers take `hit.entity` as it is: click dispatch
  (`content/event_handlers.rs:39-42`), hover (`content/event_handlers.rs:219-223`, `app/inline.rs:114-118`, into
  `collect_hover_chain`), the wheel-scroll target (`content/scroll.rs:34-36`, into `find_scroll_target`), and the
  iframe paths, which also set focus (`content/event_handlers.rs:852-863`, `content/iframe/thread.rs:137-148`). The
  scout reports the same in `app/events.rs:20-70` (at `ffd3c0c7`, not re-read). These are the census of that one
  boundary. With the mapping applied there, none of them sees a render-only entity; without it, a hover chain or a
  scroll-target walk would start at an entity with no DOM parent. The scout infers (not executed) that today the
  entity is the pseudo Text or the anonymous wrapper itself; BX-0 executes it.

**Entries that can read during the invalid window** (second opinion, static; the list BX-2's condition 2 starts
from): `navigation.rs:436` (parentless scan), `query_by_tag` `:402`, the all-entity scan of `find_roots` when there is
no document root (`elidex-style/src/walk.rs:77`, used by the generated-content pass too; BX-1 replaces it), the hit test
(`hit_test.rs:74-86`, `:193`; after BX-2 it brings layout up to date before it answers, "Hit results" above), the script geometry getters (`getBoundingClientRect`, `offset*` / `client*`; `elidex-dom-api/src/element/layout_query.rs:11-33`, `:138`, `:148`, `:338`, `:348` at `78c34407`; receiver X01 (FU-4), PM 1740 (2): until X01 lands they read the element's own `LayoutBox` as found, an open defect of that slot which BX-2 neither creates nor widens; BX-2 guarantees that in the meantime no getter read reaches a render-only entity, a box-only entity not yet reclaimed (an element's own retained `LayoutBox` is X01's open defect above, not this guarantee; N6-7), or a box of a destroyed origin, and a path that does is BX-2's part of condition 2; after a paged run, whose exit opens this window (§4, PM 1749), the getters read no print state once X01 lands, and until then a getter reads the print-overwritten `LayoutBox`, the defect of `#11-paged-layout-overwrites-shared-components`), the accessibility walk (`tree.rs:49`, `:133`), and the shell's aggregate over every
`LayoutBox` + `ComputedStyle` (`content/scroll.rs:137`), where a box that was not reclaimed widens the scroll extent.
Rev 2.2 adds the geometry seam (R1 F13; read at `78c34407`): `EcsDom::screen_geometry`
(`elidex-ecs/src/dom/geometry.rs:93-97`) is gated only on the store's completed-screen phase, and ECS teardown does
not demote that phase. A box-only entity is not despawned by teardown (condition 3), so until rendering reclaims it
the seam still answers for it, from its fragments or from its `LayoutBox` (`:256-261`). Condition 2 therefore
covers the seam: either its gate learns the box view's validity, or teardown invalidates the phase without naming
a box type (L3's side, the X32 surface). BX-2's memo chooses with L3; C-teardown reads geometry for this reason.

**Inputs to BX-3.**

- (a) *Host order* — L1's gate `gate-3f702acb.md`, "Layout boundary for PM" (the reviewed change, P2 slice C, landed
  as #886, `e1ce7242`). With `#far::slotted(section)::before` / `::after`, where the forwarded leaf is a `section` that is
  itself a shadow host (own open root with a slot, light text "2"), the section's own slot flattens to [text]
  correctly but the display list is **[3] where [2,3,4] is required**; the ordinary-`li` fixture passes with
  [2,3,4]. The existing test (`basic.rs:474` in the gate's words) uses an ordinary `li` and cannot establish the
  order host `::before` / projected content / host `::after`. The gate leaves the observation with BX-3. It is cell
  C-host-gen.
- (b) *P2-D* — PM 1494: L1 writes the per-PR plan for P2's D row (paint / hit testing consume box order; animation
  inheritance the flat parent; focus navigation the assigned slot's scope). D intersects BX-3 (box order) and L3
  (focus / event path); L1's plan names the dependency row by row and separates what can land before BX-3. The
  plans have landed (#889, #893; §5.1 has the rows).
- (c) *Boxes kept after `display: none`* — PM 1510: slot `#11-layout-box-retained-after-display-none` (Owner Layout,
  on hold; Re-eval 2026-12-19). After `display: none` and `re_render`, the geometry seam still returns a principal fragment
  for the element (a srcdoc `iframe`'s parent in L1's reproduction), so "being rendered" (HTML §15.1 Introduction;
  read by CSSOM §7.2 Extensions to the Window Interface, `getComputedStyle` step 5) cannot be decided from the seam.
  The slot requires that `re_render` remove the layout boxes and geometry fragments of the element and its
  descendants. Settled by PM 1561 (OQ-5, §8.1): the slot lands first, in the home BX-2 will own, and BX-2 inherits
  it; the requirement on its per-PR plan is in §5.1.

### §5.4 What "behaviour-neutral" means for BX-2, and how it is measured

The population of §5.3 moves onto one entry in this slice, in both directions. The helpers and raw accessors it
replaces do not return the same sequence today, so "neutral" is a claim per reader, not one global claim. The move
of fixup's invocation (I-window) is inside the claim: fixup then runs once per pass before layout, instead of on dispatch and for probes, and visits exactly the parents that layout dispatch reached at the base — not the whole tree: a table part that dispatch never reaches (under a `display: none` ancestor, for example) is not wrapped by the hoist either (nit 6). The tree it leaves must be the one layout saw before.

- **Cost** — the three counters of PM 1393 (3) (builds, bucket copies, member IDs copied) on L1's intrinsic fixture
  at N = 16 / 32, as §5.1 says.
- **Result** — for each reader family (layout, paint, hit test, and accessibility, whose readers do not move and
  whose output is checked all the same), the sequence it enumerates and its output (fragments, display list, hit entity, accessibility nodes) are equal before and after the cutover, on the
  existing suites of the owning crates and on the §6 fixtures in their pre-BX-3 / pre-BX-4 state (cell C-neutral).
  For the parent direction: every "is root", row-group and ancestor answer is equal. For "is root" this holds because the rendering root, the Document, is a box member and the box root (§4), as it is the root layout walks from today (`elidex-layout/src/layout/mod.rs:517-527` at `78c34407`): `<html>` has a box parent, so it stays not a root for the containing-block test (`elidex-layout-block/src/block/mod.rs:677`) and the stacking-context tests (`elidex-render/src/builder/walk.rs:233`, `elidex-layout/src/hit_test.rs:192`; all at `78c34407`) (rev 2.4.10). The answers stay equal while
  every member is a DOM entity, which is the reason the cutover is made here, before a box-only entity exists. For the
  hoist: the wrappers fixup creates, their order and the DOM they leave are equal with the old dispatch call removed
  (cell C-window), from every caller that runs layout and reaches table layout (§4 rule (ii), the paged entry included).
- **Disposition** — a difference is one of two things. A regression of BX-2 is fixed in BX-2. A place where two
  helpers already disagreed at the base, so that one entry must pick, is listed in BX-2's memo with both answers and
  the rule that selects one; it is not unified silently. Plan-review of BX-2's memo judges that list. If the list
  shows BX-2 cannot be neutral for some reader, that reader's change is named as a behaviour change of BX-2 with its
  own cell.

## §6. Acceptance and regression cells

No cell pins a value that is wrong today. Each is written against the slot, in the form that passes once the
producer is repaired. "Passes" means: the same answer before any render pass, after one, and after repeated passes.
Owner "rendering" is the lane that implements the cell's slice: Layout for BX-0, BX-2, BX-3 and BX-5, L1 for BX-4
(PM 1406).

| Cell | Setup | Required observable | Owner | Slice |
|---|---|---|---|---|
| C-title | `<head style=display:table><title style=display:table-row>Page</title></head>` | `title.text` and `document.title` are "Page"; the Text node's parent is the `title`; a Text inside a child element and generated text are excluded | L3 | BX-4 |
| C-rows | table with two direct `thead`, the first empty, the second holding only a direct `td` | `table.rows.length` is 0 at every point | L3 | BX-4 |
| C-reach | Block A / `display: contents` exposing orphan cell C / B (ledger reproduction) | A, C, B each appear once in box order; C's DOM parent is unchanged; matches the direct-orphan control | rendering | BX-4 |
| C-xy | table with direct cell X; lay out; append direct cell Y; lay out | box order [X, Y] equals the explicit-row control; both cells' DOM parent is the table; X's wrapper identity is unchanged, because its anchor X is. Then prepend direct cell W and lay out: the wrapper may have a new identity (new anchor), and box order [W, X, Y], every DOM parent and every public answer (hit target, accessibility) equal the control | rendering | BX-4 |
| C-cold | after C-xy, a cold entry at the current revision (PM 1248) | source order [X, Y] is provable and matches the control | rendering | BX-4 |
| C-gen | `p::before { content: "x" }`, empty `p`, 0 / 1 / 2 style passes | `childNodes.length` 0, `firstChild` null, `textContent` "", `matches(':empty')` true; the rendered run contains "x" | L3 (reads); rendering (render) | BX-3 |
| C-attr | `content: attr(data-x) counter(c)`; repeat with `display: contents` on the originating element | resolved text uses the originating element's attribute (CSS Values 5 §8.7) and counter scope; both pseudo boxes exist under the nearest boxed ancestor | rendering | BX-3 |
| C-slot | host with a light child styled `table-cell`, shadow tree with a slot inside a block | after layout the child's DOM parent is the host; `assignedNodes()` unchanged; zero slot-change identities; box parent is the anonymous row at the slot's position | L3 (DOM facts); rendering (box) | BX-4 |
| C-range | bound DOM; one Range inside "Page"; one Range at (parent, offset) around cells that fixup wraps; one at (p, 1) with `p::before` | boundaries equal before and after render; positive control: the same reparent done by script adjusts them | L3 | BX-3, BX-4 |
| C-ce | connected custom element inside an orphan cell | zero reactions enqueued by render; control: a script move enqueues one disconnected / connected pair | L3 | BX-4 |
| C-mo | subtree MutationObserver over the table and over `p` | zero records **and** zero dispatcher-entry events from render; control: a script edit produces both. The record count alone passes today and is not sufficient | L3 | BX-0 (probe), BX-5 (standing) |
| C-focus | focused input inside cell X of C-xy; append Y by script; lay out | the input keeps focus | L3 | BX-4 |
| C-version | warmed document, render with no DOM change | no `inclusive_descendants_version` advances; live collections keep their answers; no redraw is requested by the pass itself | L3 | BX-5 |
| C-iter | NodeIterator whose reference is inside a wrapped run | reference and pointer position unchanged by render | L3 | BX-4 |
| C-reach-script | after layout of C-xy | `X.parentNode` is the table; `getElementsByTagName('tr').length` and `querySelectorAll('tr').length` equal their pre-layout values | L3 | BX-4 |
| C-roots | any fixture above | `root_entities()` and the count of node entities are equal before and after render; box-only entity count returns to its baseline when the source is removed. BX-1's part is `root_entities()`: a parentless fixup wrapper is not a root (§5 BX-1). A named change of BX-1 (N5-3): a removed parentless element that still carries `LayoutBox` / `ComputedStyle` is no longer laid out or painted as a root — the display list of a render after removing an element equals the control that never had it; the node count, which fixup's real wrapper elements change until BX-4, and the lifetime are BX-5's. Removed-element sub-case (rev 2.4.10, §5 BX-1): after that render the removed element holds no `LayoutBox`, the geometry seam returns no fragment for it, and the scroll extent equals the control's; "passes once fixed", receiver `#11-layout-box-retained-after-display-none` (PM 1561) | L3 (enumeration); rendering (lifetime; the display-list part of BX-1; the removed-element sub-case) | BX-1 (roots), BX-5; the removed-element sub-case with the PM 1561 slot |
| C-probe | min-content and max-content over a table with orphan cells | zero relation writes and zero tree writes during layout; results equal a fresh derivation | rendering | BX-4 |
| C-frag | one anonymous row broken across two fragmentainers; repeated `thead` | one box, two fragments; repetition unchanged. With an anonymous row inside the repeated `thead`: the row's row group is its box parent, so its height is in the repeated header's height, equal to the explicit-row control | rendering | BX-4 |
| C-hit | point inside generated text; point inside an anonymous cell's padding | public target is the originating element / the nearest author element, in L3's answer type (PM 1406); the boundary for the point on generated text follows the rule L3 writes in BX-3's memo and is never an offset into a DOM Text that does not exist. The same points for the other consumers of the hit boundary: pointer over generated text → `:hover` matches the originating element and its ancestors; wheel over generated text inside a scroll container → that container scrolls, not the viewport; click on generated text of a focusable originating element → it takes focus. A `::before` that creates a stacking context (`position: relative; z-index: 1`) is hit in its paint order: the hit test reads the pseudo box's own `ComputedStyle`. No consumer of `PipelineResult::hit_test` receives a render-only entity | L3 (meaning); rendering (lookup) | BX-2 (query, applied at the one boundary), BX-3, BX-4 |
| C-hit-stale | render and lay out; then, with no pass in between, a script mutation: remove the element under a point; move another one under a different, connected parent; then hit both points | the hit boundary brings layout up to date through the entry that publishes layout (the frame's function; §5.1 X01 contract), then answers (§4 condition 2), so no old geometry or target is read and no projection is prepared by the hit itself: the removed element is not returned; the moved, still-connected element is returned at its new place, not at its old one. Two parts, by slice: the removed element stops being a hit target at BX-1, whose positive roots no longer yield a removed parentless element to `root_entities()` (`elidex-layout/src/hit_test.rs:86` at `78c34407` walks it); the moved element is answered at its new place at BX-2, whose flush replaces the hit's own re-prepare. Neither is a neutral reading (§5 BX-1, BX-2; S45-5) | L3 (meaning); rendering (lookup) | BX-1 (removed), BX-2 (moved) |
| C-idem | style × 0 / 1 / 2 and layout × 1 / 2 on unchanged inputs | identical box identities and order; zero entity creations after the first pass. Repeat with `p::before { content: "x" }` inside a `display: none` ancestor, with `content: none`, with the pair's own `display: none` (`p::before { content: "x"; display: none }`: it fails G_pair's ¬S(pair), PM 1749, so the origin also carries no `GeneratedText` for it; nit 8), and on a replaced originating element (the box part of C-replaced-gen; receiver: the slot of §5.1; if BX-3 lands before the slot's prerequisite PR this sub-case is "passes once fixed", PM 1595 3′): zero pseudo box entities are created in any pass (none is derived), and none is reclaimed | rendering | BX-3, BX-4 |
| C-replaced-gen | `<img src=…>` with `img::before { content: "x"; animation: a 1s infinite }`; style + layout × 2 | three parts, each judged by the one box-generation predicate (§5 "Routed", (c)): (box) zero pseudo box entities in any pass; (outcome) the style pass publishes no target for (`img`'s full ID, `::before`); that no animation instance exists is slice 5's acceptance, as for C-anim-target (NF3-5); (generated text) the origin carries no `GeneratedText` for `::before`, so the accessibility tree and name have none. If BX-3 lands before the slot's prerequisite PR, each part is "passes once fixed" with `#11-pseudo-generation-on-replaced-originating-element` as receiver (§5.1, PM 1595 3′) | rendering (the contract); L1 (slice 5 reads the outcome) | BX-3, and the slot's prerequisite PR |
| C-host-gen | L1's gate fixture, host variant (§5.3 (a)): the forwarded leaf is a `section` with its own open shadow root and slot; `#far::slotted(section)::before` / `::after` | rendered order is host `::before`, projected content, host `::after`, each once ([2,3,4] in the gate's fixture); the same with literal shadow text; the ordinary-`li` control is unchanged | rendering (order); L1 (P2 assignment excludes the pseudo) | BX-3 |
| C-slot-gen | a `::before` generated by a rule of a nested slot (`::slotted(li)::before` through a forwarded slot chain) | the pseudo's style is the cascade over the scope and match result found for the `li`, inheriting from the `li`; it appears exactly once; the pseudo is not visited as a leaf of the projection | rendering; L1 (slice C side) | BX-3 |
| C-order-res | slotted `li` with `display: contents`, `::before { content: attr(data-x) counter(c) }`, a child that increments `c`, `::after { content: counter(c) }` | `attr()` reads the `li` (CSS Values 5 §8.7); the child's counter operation is visible in `::after` and not in `::before`; the answer is the same when resolution runs before any box relation exists | rendering | BX-3 |
| C-fallback-gen | slot with fallback content that has `::before`; assign a node, then clear the assignment | while assigned, no pseudo box, generated text or counter effect of the suppressed fallback exists; the fallback element holds no `PseudoBoxes` link and **no pair data** (resolved style, content), and the pass that suppressed it published *disappear* for the target; after clearing, each exists once, as a fresh target. Nothing but box construction wrote or cleared the link; nothing but the style stage removed the pair's style; nothing but resolution cleared the content, and it found the holder by its query (its walk does not reach a suppressed fallback) | rendering | BX-3 |
| C-unassigned-gen | host with a light child that has `::before { content: "x" }`, a running animation on the `::before` and one on the child itself; the child is assigned to a slot; then its `slot` attribute is changed so that no slot takes it | after the pass that no longer visits the child: no pair data on it, no pseudo box, *disappear* published once for the `::before` target (target ID: the child's full ID, `::before`); the child's own target is not published as gone and continues (§5.1, the ADR 30 row: the intended asymmetry); the child is alive and its DOM parent is the host. Assigned again: a fresh `::before` target | rendering | BX-3 |
| C-teardown | build; destroy the origin (once by single destroy, once by subtree destroy); **before any rebuild** read geometry and accessibility with the IDs held from before, and hit test (from BX-2 a hit is itself a geometry reader that brings layout up to date first, so its part is "no old target", not "before a rebuild"; N5-5); rebuild so that the entity index is reused | zero exposures of an old target or fragment; living author children are handled as author nodes; after repetition the count of orphan box-only entities is zero. Control: detach / reparent, where the origin stays alive | rendering; L3 (the ECS generation, if one is needed) | BX-2 (stale links and views of principal boxes), BX-3, BX-4 (orphans) |
| C-neutral | the existing suites of the owning crates and the fixtures above in their pre-cutover state | per reader family, enumerated sequence and output equal before and after BX-2's cutover — the hit entity included, except BX-2's one named change (C-hit-stale's BX-2 part: a moved element is hit at its new place), so a render → mutation → hit interleaving is not a neutral fixture; the three counters within the bound of §5.1; every base disagreement between helpers is listed (§5.4) | rendering; L3 (accessibility) | BX-2 |
| C-authority | the workspace manifests with all features; the new crate's public API | none of the five DOM crates has a direct dependency on the box-tree crate; its storage type is not nameable from outside; no other crate re-exports a writer or returns one | rendering | BX-2 (standing from then on) |
| C-none | element with boxed descendants; set `display: none`; render; set it back; render | no box-relation membership for the element or any descendant while it is `none`; membership and order are restored afterwards. What the geometry seam returns in between is the acceptance of the slot of PM 1510, which lands before BX-2 (PM 1561, §5.1); BX-2 inherits it and the cell keeps passing | rendering | BX-2 |
| C-abs-gen | `p { position: relative } p::before { content: "x"; position: absolute; left: 10px }` | the pseudo box carries the `ComputedStyle` box construction derived from the pair, so the collector does not take it for a Text: the `::before` is collected as a positioned descendant of `p`, laid out and painted in its layer at the offset; equal to the control where the same box is a real first child | rendering | BX-2 (child readers on the entry), BX-3 |
| C-scroll-gen | a short document with `p::before { content: "x"; display: block; height: 3000px }`; then the rule is removed | the scrollable extent includes the `::before` box and equals the control where the same box is a real first child; after the rule is removed and a pass has run, the extent is the short document's (the box was reclaimed) | rendering | BX-3 |
| C-empty-cell | `td { empty-cells: hide } td::before { content: "x" }`, the `td` has no DOM child | the cell is not empty: its background and border are painted; control: without the `::before` they are hidden | rendering | BX-2, BX-3 |
| C-root | a `::before` with `display: block` holding nothing positioned; an anonymous table wrapper around a cell that has an absolutely positioned child | the box-only entity is not a box root: it is neither a containing block for positioned descendants nor a stacking context by itself; the positioned child's containing block equals the explicit-markup control. Before BX-3 / BX-4: every "is root" answer equals the pre-cutover one. `<html>` (static, no transform) with an absolutely positioned descendant and no positioned ancestor between them: the Document is the box root (§4), so `<html>` is not a containing block by being a root, and the descendant's containing block and the stacking-context answers equal the base (rev 2.4.10) | rendering | BX-2 (is-box-root on the entry), BX-3, BX-4 |
| C-a11y-gen | `button::before { content: "x" } button::after { content: "z" }` with text "y"; an empty `p::before { content: "x" }` | after BX-3 the button's accessible name is "xyz" (ACCNAME 1.2 §4.3.2: prepended and appended without a space). Before BX-3 it is "x y z" — the child separator of `names.rs:126-135`, a known defect whose receiver is BX-3 — so until then the cell is in the form "passes once fixed". Control: a button with two child `span`s keeps today's name (the separator between ordinary children is untouched). The tree has the generated text under the originating element's node (its presence: CSS Content 3 §1.1; its placement: elidex-defined) and no node whose identity is the pseudo box: the node's identity derives from the target ID. Apart from the separator and that identity, name and tree are equal before and after BX-3 | L3 (meaning); rendering (reader) | BX-3 |
| C-a11y-anon | C-xy and C-reach after layout | no accessibility node is a render-only entity; each cell's node is under the node of its flat-tree parent, as before layout; node count equals the pre-layout count. No reader changes for this: the walk is the flat walk | L3 (meaning); rendering (reader) | BX-4 |
| C-a11y-contents | `<ul style="display: contents"><li>a</li></ul>` | the `ul` keeps its node and role, and the `li` is its child (CSS Display 3 §2.5: document semantics unaffected); equal before and after BX-2 | L3 (meaning); rendering (reader) | BX-2 |
| C-a11y-section | `<section style="display: contents"><header>…</header></section>` | the `header` still has its sectioning ancestor, so its role is the one it has without `display: contents` | L3 (meaning); rendering (reader) | BX-2 |
| C-a11y-labelledby-hidden | `<input aria-labelledby="l"><span id="l" style="display: none">Name</span>` | the input's accessible name is "Name" (ACCNAME 1.2 §4.3.2, step 2: a hidden node directly referenced by `aria-labelledby` is traversed). With `#l::before { content: "x" }` the name is still "Name", also when `#l` was rendered with that rule before it became `none`: a pair that generates no box carries no generated text (§4; routed (e), answered in rev 2.4.1, N-1, NF3-3) | L3 (meaning); rendering (reader) | BX-2, BX-3 |
| C-window | a block with an orphan cell and a table with direct cells, laid out by each caller that runs layout and reaches table layout (§4 rule (ii): through the one entry that publishes layout, from `re_render`'s frame and from the initial build, which calls `layout_tree` itself at the base, `elidex-shell/src/pipeline.rs:378-387` at `78c34407`; and the paged entry, which does not publish, PM 1749) and the intrinsic probes inside it; BX-2's memo lists the callers by that rule, and no caller lays out without box construction (rev 2.4.10) | zero `TreeRelation` writes, zero DOM-tree version advances (`inclusive_descendants_version`) and zero dispatcher-entry events from the start of the build of the relation to the end of layout; the relation read during layout is the one stamped; wrappers, order and DOM are equal to the base with the dispatch call removed. Sub-cases where dispatch at the base does not reach a parent (an orphan cell and a direct-cell table under a `display: none` ancestor; the same in a suppressed slot fallback): no wrapper is created and the DOM is unchanged, as at the base (the hoist visits exactly the parents dispatch reached, §5.4). Paged-exit sub-case (`rulings/2026-12-12-paged-entry-not-publishing.md` r1, (3)): after the paged entry has laid the fixtures out for print and returned, the screen pass and the box relation's view are invalid and the style generation has advanced; the next hit, through the publishing entry, answers the same screen-medium target and geometry as a run with no paged pass between, and reads no print `ComputedStyle` or page-fragment geometry (the overwrite itself and its readers, `re_render`'s transition baseline among them: `#11-paged-layout-overwrites-shared-components`, §4). The same holds when the paged entry returns before any layout write (no root, or a page area of zero width or height, `elidex-render/src/builder/paged.rs:136-152` at `78c34407`), where print `ComputedStyle` is written and today the screen pass stays published (§4): that early-return fixture is a requirement on BX-2's per-PR plan | rendering | BX-2 |
| C-reprepare | the fixtures of L1's plan for the mid-table boundary (a slottable reparented between row reads), after BX-2's move | with every projection preparation inside table layout removed (both of §5.1, at `78c34407`: `lib.rs:365` and `grid.rs:247`; W7's `grid.rs:247` of §1.1 is at `ffd3c0c7`), every caller that runs layout (§4 rule (ii)) gives the same rows, order and geometry as with it. This is the acceptance of the BX-2 → BX-4 handoff of PM 1393 condition (2); the re-prepare is deleted only when it passes | rendering (Layout for BX-2, L1 for BX-4) | BX-2 → BX-4 handoff |
| C-tbl-walk | F-4's F4-3p-tbl fixture: a `table` with `cellpadding` and a direct `td` (no `tr`); read the cell's presentational padding before layout, after one, after two | the cell → table walk climbs the same author parents each time and the hint is the same; no anonymous entity is on the walk's path | rendering (L1); Layout (F-4 side) | BX-4 |
| C-counter-nobox | `p::before { counter-increment: c; content: none }`; the same with `content: "x"` inside a `display: none` ancestor; a later `q::after { content: counter(c) }` | neither pseudo-element increments `c` (CSS Lists 3 §4.5); no pseudo box entity exists for either; the answer is read from the pair's style | rendering | BX-3 |
| C-gcs-pseudo | `p::before { content: "x"; color: red }`; read `getComputedStyle(p, "::before").color` when `p` is rendered and when an ancestor is `display: none` | the same resolved colour both times; in the second case no pseudo box entity exists and the read creates none. The read goes through the `GetComputedStyle` handler of `elidex-dom-api`; `host/` only marshals `pseudoElt`. The case where `p` itself is `none` is C-none-self | L3 (the read: slot `#11-get-computed-style-pseudo-element`, PM 1574, whose acceptance this cell is); rendering (the pair's data and its home) | BX-3 supplies the data; the cell passes with the slot, after BX-3 |
| C-none-self | `p::before { content: "x"; color: red }`; `p` is rendered; then `p` itself is set to `display: none`; then the rule is changed to `color: blue; content: "y"`, with two passes; then `p` is shown again | the pair's style on `p` is the current one after each pass (blue at the end, not the colour of the last rendered pass), and `getComputedStyle(p, "::before").color` reflects it; the pass that sets `none` publishes *disappear* for the target and clears the pair's generated text (no stale "x"), and the next pass while `none` publishes nothing; while `none` no pseudo box entity exists and the read creates none; when shown again the generated text is "y" and the target is fresh (N-1, N-2) | rendering (the pair's data, the outcome); L3 (the read, with the slot as in C-gcs-pseudo) | BX-3; the read passes with the slot |
| C-copy-writer | a fixture above with a pseudo box (C-abs-gen) and one with an anonymous box (C-xy); a frame that rebuilds the relation, a frame that only rewrites copies (an animation sample, a `:hover` colour), a frame that does neither | after each frame the `ComputedStyle` on every render-only entity equals what box construction derives from its source at that frame (pseudo: the pair's style after both its writers; anonymous: CSS Tables 3 §2.2.2 from its parent). The interim check of I-writer (b): it finds a second writer by its result — any holder of `world_mut` can write the component, as `elidex-shell/src/animation.rs:556-562` does on animated entities at `78c34407` — and stands until `#11-ecs-component-write-capability` denies one by type (the member PM 1591 adds) | rendering | BX-3 (pseudo), BX-4 (anonymous) |
| C-anim-target | `p` and `p::before` with the same `animation-name`, both running; an unrelated restyle and a relayout that rebuilds the box; then `content: none`; then `content` restored; then an ancestor set to `display: none` and back | two targets and two instances, never one shared: `p`, and the target ID (`p`'s full ID, `::before`). The pseudo target keeps its ID with outcome *continue* across the rebuild; *disappear* at `content: none`; a fresh target after restoring, with nothing moved; *disappear* when the ancestor becomes `display: none` (the pair's resolved style still exists and `getComputedStyle` answers, C-gcs-pseudo; there is no box), nothing published on a second pass while it stays `none` (N-2), and a fresh start when it leaves `none`. *Replace* has no row here: under this key a new originating element is another ID, and cease-then-return over two passes is disappear then fresh; BX-3's memo adds the row or records that no single pass reaches it (§4). What the animation state does at each outcome is slice 5's acceptance (the animation umbrella), not this cell's | rendering (the contract); L1 (slice 5 reads it) | BX-3 |

Supported-surface statement: these cells are engine-independent unit / integration coverage in the owning crates.
No WPT subset is declared by this program; a slice that changes rendered output states its visual coverage in its
own memo.

## §7. Defers and proposals for the PM

Nothing in §5 is deferred. Items that this program touches but does not own:

| Item | Receiver | State |
|---|---|---|
| Type-level write capability for `TreeRelation` and node components, and for the derived `ComputedStyle` copy on render-only entities (R3 F3) | `#11-ecs-component-write-capability` (L3, PM 1385) | existing slot, no new one; this program supplies the mechanical ratchet and, for the copy, the interim cell C-copy-writer. The copy's receiver is settled (PM 1591): L3 adds to X32 the member "the writer of the `ComputedStyle` copy on render-only entities is box construction only", closed by its mechanism (PM 1407, visibility), no dedicated allowlist |
| Positive definition of "a Document that is a rendering root" (the term: §5 "Routed", (c)) | `#11-browsing-context-state-ecs-components` (named in `root_entities`' doc) | the slot ID is kept because code and ledger cite it; its program is folded into B1 (`2026-06-agent-scoped-ecsdom-world.md` §5 req 5). BX-1 adds the node predicate and the positive root query (document roots by component, IMP-3) and leaves this fact — which Documents have a browsing context — where it is. Until then the predicate module reads the rendering root through one accessor, which returns the Document `create_document_root` registered (`EcsDom::document_root()`); BX-1 only marks it as a root and does not choose among several Documents, and this slot replaces the choice in the same accessor (§5 "Routed", (c); N7-3) |
| A mechanical check of this memo's umbrella tables (`plan-memo-umbrella-check.py` exits 2 on it, §9) | CI / tools lane: it decides whether this memo family's tables join the checker's schemas (R1 F20) | no new slot; until then plan-review reads the rows |
| `#11-anonymous-table-fixup-source-preservation` | member of this program (PM 1383) | closes with BX-5, not earlier |
| `getComputedStyle(el, "::before")`: the read with a pseudo argument, unimplemented today (§4) | `#11-get-computed-style-pseudo-element` (Owner L3; PM 1574) | decided by PM 1574: after BX-3; acceptance C-gcs-pseudo. BX-3 supplies the pair's data in a home `elidex-dom-api` can reach. Trigger: BX-3's landing. Re-eval 2026-12-19 in the ledger as read 2026-12-06, where the date is marked provisional, not set by the PM (R3 F11) |
| `::marker` text in the accessible name (ACCNAME 1.2 §4.3.2, a MUST; missing today) | `#11-accname-marker-text` (Owner L3; PM 1574) | decided by PM 1574; not this program's (§0 non-goal (b) covers the styleable box only). The ledger records no trigger; Re-eval 2026-12-19 there, provisional in the same way (R3 F11) |
| Suppression of `::before` / `::after` on a replaced originating element (CSS Pseudo 4 §4.1; unimplemented today) | `#11-pseudo-generation-on-replaced-originating-element` (Layout, line-box program) | open; closed by its prerequisite PR's landing. Contract with BX-3 and no edge: §5.1 (PM 1576; items 2 and 3 as replaced by PM 1595, item 2 again by PM 1600, its 2″-a corrected by PM 1745 and restated as parts by PM 1749) |
| The paged entry overwrites components it shares with the screen (`ComputedStyle`, `LayoutBox`, after BX-2 the box relation) with print state; layout is called from inside `elidex-render` (§4) | `#11-paged-layout-overwrites-shared-components` (Owner Layout; registered by the PM, PM 1749) | pre-existing; the paged program (`2026-11-paged-result-publication.md`'s series) decides the fix; this program gives the paged entry box construction and its exit duty, which close the exposure of the published products only (the screen pass and the box relation's view), not the overwrite (`rulings/2026-12-12-paged-entry-not-publishing.md` r1, (4)); the overwritten components' own readers are this slot's: script geometry getters until X01, `getComputedStyle`, and `re_render`'s transition baseline (§4; whether the baseline is the exit duty's, ruling item 3, or this slot's, item 4, is with the architect, and this memo routes it here until then); none happens in production today, `build_paged_pipeline` having no production caller |
| Public tree primitives that accept a link against the ownership relation | `#11-ecsdom-raw-mutation-primitive-encapsulation` (L3; PM 1428, PM 1450) | existing slot; W1–W15 are in its caller population until this program deletes them. No order, record only (§4) |

Proposals (not registered by this memo; the PM decides and `pmo` records). State per the ruling file's disposition
record (PM 1406): proposals 1, 2 and 4 go to `pmo` after OQ-2, which PM 1410 has now decided; proposal 3 is the
architect's revision (`dependency-order.md`). Proposal 5 is new in rev 2; proposals 6–9 are new in rev 2.2. Rev
2.3 adds none: R2's three cross-program items were ruled by the architect and adopted by PM 1576 (§5.1), and the
architect records them in `dependency-order.md` v20 (two contract lines and the X01 note; not read here). Rev 2.4: proposal 10, a line in 8 and a clause in 9; rev 2.4.1: a clause in 9 (N-3), and 10 applied; rev 2.4.3: that clause of 9 replaced (PM 1595 item 6). The `dependency-order.md` §4 replacedness row's "one call site" becomes "one predicate, callers §5 Routed (c)" in the architect's v24 (PM 1595; not read here), and "three clauses, two forms" in v25 (PM 1600; not read here); v37 (PM 1745; its row read 2026-12-12) adds R(rendering root) = true, the Text form and what R's replaced clause reads; v39 (PM 1749; its two rows read 2026-12-12) writes the predicate row by the parts M, S, C, R and three forms instead of a count, and adds to the layout-publishing-entry row that paged is a separate entry that does not publish.

1. **Facet on `#11-render-constructs-in-dom-tree`**: the additional effects of §1.5 (focus cleared without a
   dispatcher; version advanced; slot re-derivation and a slotted child leaving its host; NodeIterator; `<base>`,
   form-control and handler-attribute consumers), the leaked pool wrapper (W2), script reach to an anonymous element
   through `parentNode`, and `:empty` after a style pass. Rev 2 adds, from the scout (§9.1): the event target of a
   click on generated text or on an anonymous table box is the render-only entity itself (inferred), and the
   accessibility tree contains generated text as a `TextRun` (read). All are static readings until BX-0 executes them.
2. **Corrections to recorded claims** (§1.4): the ruling's per-file counts, PM 1393 (1)'s file list, PM 1385's "two
   marker writer sites", and the slot's line numbers. The same "two marker writer sites" claim stands in L1's
   reader-projection plan (`2026-12-shadow-slot-reader-projection.md:153` at `78c34407`); the correction there is L1's.
3. **`dependency-order.md` §4**, the row "通常の parent / shadow host / flat tree の 3 つの関係と、P2 が持つ
   projection": add the box parent as a fourth relation decided once (the architect's file). **Applied** in v12
   (`dependency-order.md:19`; the row is `:93` as read 2026-12-06 at v19).
4. **One line in L1's reader-projection plan** per §5.1, for PM 1393 condition (2). Its `:52` already says that each
   render-constructs slice that removes a production DOM writer removes its mid-layout or mid-style preparation
   boundary in the same cutover. What rev 2.2 changes is the table case: the invocation leaves layout at BX-2, and
   the re-prepare is deleted after the check C-reprepare, as the BX-2 → BX-4 handoff. Proposed counterpart, for L1
   to word: "the mid-table re-prepare is removed through the BX-2 → BX-4 handoff of
   `2026-12-render-constructs-out-of-dom-tree.md` §5.1, after C-reprepare passes". The agreement goes through the PM.
5. **One line in F-4's umbrella** (Layout's own memo, at its next revision; architect review item 1): "The UA shadow
   templates and forced values of F-4's handlers are inputs to box construction (BX-2 of
   `2026-12-render-constructs-out-of-dom-tree.md`); F-4 builds no pseudo path, and the generated-content defect of
   §1.1 is removed by BX-3."
6. **`dependency-order.md` X33: the BX-4 face of F-4** (R1 F10). X33 records F-4 ↔ BX-2 / BX-3 only. Add: F-4's
   F4-3p-tbl routes the cell → table walk after layout to BX-4 (§5.1, C-tbl-walk); no order. **Applied** in v19
   (`dependency-order.md:26`, item (3)).
7. **`dependency-order.md` X33: the edge slot of PM 1510 → BX-2** per PM 1561 (R1 F11). **Applied** by the architect
   in v18 (2026-12-06); kept here as the record of the disagreement R1 found.
8. **One line in LC-1's per-PR memo** (`2026-11-lc1-per-element-counter-step.md`, Layout's own, at its next
   revision): "LC-1c2 and BX-3 of `2026-12-render-constructs-out-of-dom-tree.md` change the same generated-content
   walk; the traversal order is the shared contract, and after BX-3 a pseudo-element's counter operations are read
   from the resolved pseudo style on the originating element." Second line (rev 2.4): "`box_generation` (D-L1-4) and the
   `content: none` fact held in `generate_pseudo_entity`, which BX-3 deletes, are one predicate, agreed with BX-3's memo; as the element form, `box_generation` also takes the parent's R (rev 2.4.6, N4-5)."
   Third line (rev 2.4.5, PM 1600 2″-d; a question for LC-1c2's memo, which this memo does not answer): "Does a
   `display: contents` element set, reset or increment a counter? CSS Lists 3 §4.5 does not name `contents`; LC-1c2's
   memo writes, as its reading of the specification, whether the element side asks the element form G_el (its own
   box) or R (it draws its children). Either is a function of the one predicate module."
   Fourth line (rev 2.4.8, S45-4): "If LC-1c2 is the first slice that lands with a caller of the predicate module, it creates the module with R and the form its own caller uses, and its memo picks the crate, agreed with BX-3's memo (`2026-12-render-constructs-out-of-dom-tree.md` §5 "Routed", (c))."
9. **One line for the animation umbrella's slice 5** (`2026-12-animation-sampled-value-dependencies.md:56`, L1's;
   X33 → slice 5 in `dependency-order.md`, whose left end v19 narrowed to BX-3, `:26` item (4): that half is
   **applied**): "X33 publishes the generated-style target with BX-3: target ID (the originating element's full
   ID, pseudo kind), origin, kind, and continue / replace / disappear per style pass, keyed on whether the pair
   generates a box (disappear in the pass where it stops, also when the origin or an ancestor becomes `display:
   none` and for an origin the pass no longer visits; nothing on later passes until it generates again). The target
   is data on the originating element and continues across a box rebuild, so ADR 30 state stays attached; a
   recreated carrier of a continuing target has its state moved once before disposal; replace moves nothing;
   disappear cancels; a target that generates for the first time, or first after a disappear, is fresh (rev 2.4;
   keyed on generation, rev 2.4.1). The box entity is a different identity and carries no animation state." The
   wording in L1's memo is L1's and goes through the PM. Also for slice 5 (N-3, replaced by PM 1595 item 6): every
   caller of the box-generation predicate evaluates it on the same input within a pass; whether that is the pair's
   style before or after animation application, and what happens when an animated `content` crosses `none`, BX-3's
   memo decides with slice 5 (NF-5); until then nothing lands with per-stage different inputs (§5 "Routed", (c)).
10. **`dependency-order.md` §4, the version / generation row** (`:98` as read 2026-12-06; the architect's file): it has
    the sample write advance BX-2's style generation. Since rev 2.3 the stamp counts box-construction inputs only: one
    contract, two queries (§4). **Applied** in v23 (PM 1590).
11. **`dependency-order.md` X01 and §4, the layout-publishing entry** (PM 1740, the architect's file): X01 from "risk"
    to "contract + risk", and one §4 contract line (one entry publishes layout; the first of BX-2 / X01 creates it).
    No edge. **Applied** in v34; v39 (PM 1749) adds that the paged path is a separate, non-publishing entry. X01's umbrella, not yet written (Layout's), takes the entry's duties and its own side
    (FU-4 holds inside the box relation's invalid window, through the same entry) when it is written.

## §8. Rulings on the open questions

### §8.1 Settled (record only)

Moved verbatim to the record file `2026-12-render-constructs-out-of-dom-tree-record.md` §8.1 at rev 2.4 (the rulings on OQ-1 … OQ-5 and where each lands).

### §8.2 Open

None. OQ-5, asked in rev 2, is settled by PM 1561 (§8.1).

### §8.3 Plan-review R1 (2026-12-06, on `267d4c93`), R2 (on `5d831175`), R3 (on `cff94389`) and what followed — where each item landed

Moved verbatim to the record file `2026-12-render-constructs-out-of-dom-tree-record.md` §8.3 at rev 2.3 (R1 and R2 maps: where each fix landed). The R3 map is written there directly at rev 2.4, the Step 4.5 map at rev 2.4.1, the pre-push `/code-review` map at rev 2.4.7, the Step 4.5 map on `efc802c0` at rev 2.4.8, the pre-push `/code-review` round 2 map at rev 2.4.10.

## §9. Not verified in this draft

- Nothing was executed. §1.5, §5.3 and proposal 1 are call-path readings, at `ffd3c0c7` unless they say
  `78c34407`. No revision re-ran the census of §1 against a newer `origin/main`.
- Rev 2.2's line citations at `78c34407` were each read in the tree of that commit. Two differ from R1's records:
  `hit_test.rs:192` (R1: `:193`) and `names.rs:120-123` (R1: `:122`). The reader census of §5.3 is a raw `git grep`
  count; its production classification was not done.
- The writer census of §1 uses the pathspec `':!*test*'`, which also drops the production file
  `elidex-layout/src/hit_test.rs` (and the shell's `*_test_support.rs`). At `78c34407` the §1 expression returns 11
  lines in `hit_test.rs`, all inside its `#[cfg(test)]` module (from `:277`), so no production writer is missed
  there; BX-0 uses a pathspec that does not drop it.
- Verified for rev 2.3 at `78c34407`: `getComputedStyle` with a pseudo argument is not implemented (§4). Rev 2.3's
  own gaps: the count "about 129" style readers is R2's and was not re-run; the two new slots' ledger lines were not
  read (PM 1574 as relayed by the driver); ACCNAME's step labels are given by name, as `webref` prints numbers; the
  IBP plan's section for the replaced classification and `dependency-order.md` v20 were not read (the two architect
  records PM 1576 adopts were read in full); the R2 census figure for `elidex-style` was re-run and is 21, not 19.
- Rev 2.4: nothing was executed ("x y z" is a static reading of `names.rs:103-133`). Read at `78c34407`, differing
  from R3's records: the guard is the `if` at `walk.rs:186` under the comment `:185`; the ADR 30 plan's row for the
  unassigned child is `:11` (R3: `:9`). The three slots' ledger lines were read. Not read: whether `contents` computes to `none` on unusual elements today (receiver: BX-3's memo, routed (f)).
- Rev 2.4.1: read at `78c34407`: `names.rs:126-135` (the separator push `:132-135`), `generated_content.rs:106-108`,
  `elidex-shell/src/lib.rs:667-686`, `elidex-style/src/lib.rs:419`. `body css-display-3 box-generation` and `body
  css-pseudo-4 treelike` give no sentence on the content of a pseudo-element of a `none` element (§4, rung 2).
- Not verified for rev 2.2 or 2.3: whether F-4 declares any UA rule or forced value addressed to
  `::before` / `::after` (receiver: BX-3's memo, §4); which W-rows inside `layout_table` can be invoked before layout (BX-2's memo); the form in
  which the style pass publishes continue / replace / disappear; that the CI / tools lane has accepted the
  checker item of §7 (R1 F20 names it as receiver). The L1 positions of §8.3 are as relayed by the PM.
- The MutationObserver record path was not traced; the claim rests on the dispatcher's consumer list containing no
  MutationObserver arm.
- F-4's umbrella was read on its branch at `f83cf80b` for rev 2.2 (`:1097-1103`, `:3184-3189`; rev 2 read
  `ce8c8a0b`); the architect's review cites it at `86906d7a` (`:875-877`), an earlier revision. F-4's handler templates and forced
  values as box-construction inputs is the architect's reading, recorded in §5.1; F-4's slices were not re-read.
- L1's gate observation (§5.3 (a)) is the gate's report; it was not re-run for this memo.
- The tree-model slice names (`ta`, `tc`, `tidx`) are taken from `dependency-order.md` v7, not from the tree-model
  umbrella's own table.
- `.claude/tools/plan-memo-umbrella-check.py` recognises four table schemas of another memo family; on this memo it
  exits 2 (rev 1 … rev 2.4.8), which means **unscanned, not clean**. No mechanical check of this memo's umbrella rows
  exists; plan-review reads them. Receiver of the gap: §7 table (CI / tools lane).
- The second opinion's lists (teardown paths, entries readable in the invalid window) are static readings at
  `origin/main` `99032917`. For this revision the following of that list were read at `ffd3c0c7`: `content/scroll.rs:134-140`,
  `tree.rs:49` / `:133`, `walk.rs:74-80`. The others were not.

### §9.1 Scout answers to rev 1's questions (2026-12-03, `ffd3c0c7`; static unless marked)

Moved verbatim to the record file `2026-12-render-constructs-out-of-dom-tree-record.md` §9.1 at rev 2.4.
