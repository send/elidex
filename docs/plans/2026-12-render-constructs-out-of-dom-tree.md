# `#11-render-constructs-in-dom-tree` — render-phase constructs are not written into DOM tree relations (umbrella plan-memo)

Revision 2.1, 2026-12-06 (rev 2: `b032e4f3`; rev 1: 2026-12-03, `4632868a`). Base `origin/main` `ffd3c0c7`; the
census of §1 was not re-run for rev 2 or rev 2.1 (BX-0 re-runs it). Adopted as a program by PM 1383 (architect ruling
`rulings/2026-12-02-render-constructs-in-dom-tree.md` r1 with its second-opinion additions). Owner: rendering, lead
Layout, Codex lane L1. DOM / ECS (L3) owns the ordinary-tree contract and its acceptance tests. This is an umbrella:
it fixes the census, the target model, the invariants and the slice order. It implements nothing. Every slice in §5
gets its own per-PR memo and its own `/elidex-plan-review` (edge-dense rule).

**Rev 2 folds in** (§8 has the record; nothing below reopens them):

- The rulings on rev 1's four open questions, `rulings/2026-12-03-render-constructs-umbrella-oq.md` r1: OQ-1 =
  **PM 1409** (pseudo position is a box rule), OQ-2 = **PM 1410** (user decision, 「OQ-2 は b です」: a new
  rendering-owned crate, three conditions on BX-2), OQ-3 = **PM 1406** (the answer type before BX-2's memo, the
  per-reader rules with BX-3), OQ-4 = **PM 1406** (BX-3 Layout, BX-4 L1, in parallel).
- The architect's structural review of rev 1 (PASS, `reviews/2026-12-render-constructs-out-of-dom-tree.md-4632868a.md`
  r1) and its four items for plan-review: the F-4 edge (§5.1), accessibility and the shell handler as BX-2 readers
  (§5, §5.3), what "behaviour-neutral" means for BX-2 and how it is measured (§5.4), the checker's exit 2 (§9).
- The second opinion's three items (`second-opinion/2026-12-03-render-constructs-umbrella-oq.md@r1.answer.md`): the
  slice-C × BX-3 cell, the resolution order of counters and strings, the teardown → read → rebuild example (§4, §6).
- Scout answers to rev 1's §9 questions (§9.1), and three facts recorded since rev 1 as inputs to BX-3 (§5.3).

**Rev 2.1 folds in** (record in §8.1; nothing below reopens it):

- OQ-5 = **PM 1561**, a third option, neither OQ-5 reading (a) nor (b): the slot of PM 1510 passes first, as a
  prerequisite, in the single home BX-2 will own, and BX-2 only inherits it (§5.1, §8.1).
- The architect's structural review of rev 2 (PASS, `reviews/2026-12-render-constructs-out-of-dom-tree.md-b032e4f3.md`
  r1): its criterion for PM 1561's condition, as the requirement on the slot's per-PR plan (§5.1), and its note
  that condition 2's ECS generation is the same surface as X32's version contract (§4, §5.1).

Against rev 1 the slice set is unchanged (BX-0 … BX-5). What changed in the graph: BX-2 gains one predecessor outside
the program (L3's answer type, PM 1406), BX-4's owner is L1, the P2 slice C edge is settled, and four edges are new
(F-4, L1's P2-D, L3's ECS generation for condition 2, the slot of PM 1510 — settled in rev 2.1 by PM 1561). No
question is open.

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
- CSS Tables 3 §2.2.1 Fixup Algorithm: every rule generates an anonymous *box* around a sequence of *boxes*.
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
list-item element and is the form this program generalises; `::marker` as a styleable box is not in scope.
(c) `ShadowRoot` stored as a child and hidden by accessors belongs to the tree-model program (X10). (d) Writes of
`ComputedStyle`, `LayoutBox` and other non-relation components on author entities are not tree-relation writes.
(e) Paged-media margin-box counters stay in render (`generated_content.rs` module doc).

## §1. Census at `ffd3c0c7`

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

### §1.3 Readers that already compensate for render-only nodes in the DOM tree — 9 sites (verified 2026-12-03 via the marker `git grep` of §1.2)

These exist only because §1.1 / §1.2 put render constructs in the tree. They are the reader-side form the ruling
rejected as a design (option C) and that plan #832 ratified as P2's interim. Each is deleted by the slice that removes
its producer.

| # | Site | Layer | What it filters |
|---|---|---|---|
| K1 | `crates/core/elidex-ecs/src/dom/tree/mutation.rs:132` | ECS tree writer | pseudo children do not trigger `evaluate_summary_slots` (#832 "Generated pseudo links") |
| K2 | `crates/core/elidex-ecs/src/dom/slot/mod.rs:55`, `:199` | ECS slot | pseudo nodes are not slottables |
| K3 | `crates/core/elidex-ecs/src/dom/slot/mutation.rs:140`, `:191` | ECS slot | pseudo links bypass slot assignment and fallback signals |
| K4 | `crates/dom/elidex-dom-api/src/char_data/document_props.rs:257` | DOM API | `child_text_content` skips pseudo Text |
| K5 | `crates/css/elidex-style/src/walk.rs:70` (`is_generated_pseudo`) | style | the walk skips them; shadow stylesheet text excludes them; `walk.rs:148-151` removes them before cascade "so `:empty` … don't see generated content children" |
| K6 | `crates/layout/elidex-layout-block/src/inline/collect.rs:295`, `crates/core/elidex-render/src/builder/inline.rs:206` | rendering | consume the pseudo's text and style (legitimate readers; they move to the provenance of §4) |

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

Six invariants hold at once. Names are used in §5 and §6.

- **I-author** — `TreeRelation` is written only by the parser, by ScriptSession-dispatched DOM operations and by
  ECS-internal DOM operations (shadow attach, clone, teardown). A style / layout / paint pass performs zero tree
  writes, emits zero `MutationEvent`s and advances zero versions.
- **I-source** — every box has exactly one provenance: an element's principal box, a pseudo-element of an
  originating element, or an anonymous box generated for a named fixup rule over a named source run. Identity is a
  function of provenance, not of creation or pool order.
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
  wrapper, event target, Range container or accessibility owner is ever a render-only entity.

| Pair | Joint obligation |
|---|---|
| I-author × I-source | Fixup records the source run by identity instead of moving it. The author parent of a wrapped cell is still its author parent, and the wrapper can name its run without reading `TreeRelation` back. |
| I-author × I-order | Order comes from the projection at the stamped version. A box rule may not reorder or re-anchor by writing a sibling link. W3 / W4's discarded insertion failure has no counterpart: there is no anchor to fail. |
| I-author × I-phase | A probe that needs fixup output reads the prepared relation. `ensure_table_wrappers` leaves `dispatch_inner`; there is no topology write for a mid-walk re-prepare to follow. |
| I-author × I-node | Removing the DOM link is not enough: an unlinked wrapper is parentless and `root_entities` enumerates parentless entities. Node-ness, not linkage, is the predicate. |
| I-author × I-public | A script that walks `parentNode` from a cell reaches an author node. No JS wrapper is ever created for a render-only entity, so none can be mutated. |
| I-source × I-order | A `display: contents` element has no principal box but its `::before` / `::after` still generate at its position; a slotted light child's box parent differs from its DOM parent. Flat parent, box parent and DOM parent are three separate queries. |
| I-source × I-phase | Re-running style or layout on unchanged inputs yields the same box identities. A changed run (append Y after X) changes the run's membership, never the owner of X. |
| I-source × I-node | Provenance is a component on the box entity and an inverse on the source. It replaces `AnonymousTableMarker` / `PseudoElementMarker` + "who is my DOM parent" (`generated_content.rs:195` reads the originating element through `get_parent`). |
| I-source × I-public | The public target of a pseudo box is its originating element; of an anonymous box, the nearest ancestor box with an element provenance. Both are derived from provenance, not from tree position. |
| I-order × I-phase | The relation is valid for one (DOM version, style generation). A bucket lookup copies one child list, never the whole relation (PM 1393 condition (3) carried over). |
| I-order × I-node | Counter inheritance (CSS Lists 3 §4.4.1) takes values from the preceding element in tree order. Today the walk gets pseudo-elements into that order only because they are DOM children (`generated_content.rs:175-178`). It reads the *source* sequence instead: the projection's children of an origin, with the origin's `PseudoBoxes` at entry (`::before`) and exit (`::after`). Counter and string resolution run before box construction, so they never read the built `BoxRelation` back (§4 "Resolution order"). BX-3's memo pins the pseudo positions against the specification text. |
| I-order × I-public | Hit testing and caret mapping return positions in author content. Generated text has no DOM offsets; a reader may not assume a DOM Text of equal length exists. |
| I-phase × I-node | Render-only entities are owned by the pass that derives them. A source that disappears takes its boxes with it; no pooled entity outlives its run (W2's leak has no counterpart). ECS teardown despawns DOM entities and does not know box-only ones, so the reclaiming is rendering's, done before a rebuilt relation is published (PM 1410 condition 3). |
| I-phase × I-public | A public mapping is answered against the prepared relation of the current phase. A stale relation yields "not prepared", never an entity of the previous pass. Stale includes a source destroyed without any notification (PM 1410 condition 2; cell C-teardown). |
| I-node × I-public | Fragments are keyed by box identity. A fragment of an anonymous or pseudo box reports its public target through provenance; a reader of fragments never needs the box to be a DOM node. |

**OO idioms translated.** A box object with parent pointers owned by the object → a relation component on the box
entity and a query. An anonymous box inserted into the node tree → an entity with a provenance component and no node
component. A pseudo-element as a child node → an entity plus an inverse link component on the originating element.
A "needs rebuild" dirty bit → a version stamp compared at the exclusive boundary. A per-reader filter over markers →
a positive node predicate.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS DISPLAY 3 §1 Introduction | box tree construction | principal box; multiple boxes per element; anonymous box; text sequence; fragments of one box | box relation and provenance (NEW) | ✓ | yes |
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | `none`, `contents` | no box and no descendants; no own box but children and pseudo-elements participate; markup relationships unaffected | box rules over the projection | ✓ | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | stage 1 remove irrelevant boxes | children of column / column-group; whitespace-only anonymous inline boxes | one fixup over box children | per-PR | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | stage 2 generate missing child wrappers | rules 1–3 (table-root, row-group, row) | W6–W11 replaced | per-PR | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | stage 3 generate missing parents | rule 1 (cells); rule 2 (misparented proper table children, inline-table vs table); rule 3 (table wrapper box) | W1–W5 replaced | per-PR | yes |
| CSS TABLES 3 §2.2.2 Characteristics of fixup boxes | style of fixup boxes | inheritance through the box tree | `inherit_for_anonymous` | per-PR | yes |
| CSS PSEUDO 4 §4 Tree-Abiding Pseudo-elements | fit within the box tree | inherit from the originating element | pseudo provenance | ✓ | yes |
| CSS PSEUDO 4 §4.1 Generated Content Pseudo-elements: ::before and ::after | box generation | `content` none; before first; after last; empty originating element | W12–W15, E4 replaced | ✓ | yes |
| CSS CONTENT 3 §1 Inserting and Replacing Content: the content property | resolve `content` | string; `attr()` against the originating element; `counter()` / `counters()` | E5, `resolve_pseudo_content` | per-PR | yes |
| CSS LISTS 3 §4.4.1 Inheriting Counters | value source | the immediately preceding element in tree order (parent, preceding sibling, or a descendant of it); where a pseudo-element sits in that order is pinned by the per-PR memo, not here | generated-content walk over the source sequence (origin entry / exit), before box construction | partial: order only | yes |
| CSS LISTS 3 §4.5 Counters in elements that do not generate boxes | boxless elements | `display: none`; `display: contents` | same walk | partial | yes |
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
| WHATWG HTML §2.1.4 DOM trees | HTML element removing steps | focused-area reset | acceptance only | ✓ | yes |

**Breadth**: K = 10 specs, M = 24 entries (verified 2026-12-06 by `preflight.py`). **Split decision**: K ≥ 6 → split is the default, and this memo is the
split: no slice in §5 touches more than four of these specs. "per-PR" in the Full-enum column means the per-PR memo
enumerates every branch; this umbrella names the rule set only. Number ↔ title pairs were looked up with
`.claude/tools/webref` (`heading` / `dfn` / `body`) on 2026-12-03 (rev 2's additions on 2026-12-06: CSS Shadow 1
§3.2.4; HTML §15.1 and CSSOM §7.2, cited in §5.3 (c) only). CSS Content 3 §2 (the `attr()` grammar) is not
cited by number: its title did not print in full in the lookup. Existing comments cite "CSS 2.1 §17.2.1"; the
citation the repository rule names is CSS Tables 3 §2.2, and BX-4 corrects them when it rewrites those files.

### §3.1 User-input touch audit

Author-controlled inputs that reach a box rule: `display` on any element (including `head`, `title`, slot and host
elements), `content`, `counter-*`, `slot` / `name` attributes, shadow mode, and every tree mutation. Adjacent
pre-existing surface whose exposure changes: `Node.parentNode`, `childNodes`, `textContent`, `getElementsByTagName`,
`querySelector*`, `matches(':empty')`, `Range`, `Selection`, `NodeIterator`, `document.activeElement`, hit-test
targets. All of them stop observing render constructs; none gains a new input.

## §4. Target model

**Two relations, one World.** The DOM tree relation stays `TreeRelation`. The box tree is a second relation owned by
rendering. Both are components; neither is a side-store.

| Fact | Representation | Defined in | Writer |
|---|---|---|---|
| Author parent / siblings | `TreeRelation` (existing) | `elidex-ecs` | parser, ScriptSession-dispatched DOM operations, ECS-internal DOM operations |
| Flat-tree order and origin | P2's verified projection (existing program) | `elidex-ecs` (does not move, PM 1410) | ECS slot producer |
| Box parent / ordered box children | `BoxRelation` (NEW) on each box-bearing entity | the box-tree crate (NEW, PM 1410) | box construction (rendering), through that crate's typed operations |
| Why a box exists | `BoxProvenance` (NEW) on the box entity: `Principal`, `Pseudo { originating, kind }`, `Anonymous { rule, context, run }` | the box-tree crate | box construction; style for pseudo identity |
| An element's pseudo-elements | `PseudoBoxes` (NEW) on the originating element: the inverse of `Pseudo` | the box-tree crate (it is provenance's inverse) | style |
| Generated text | `GeneratedText` (NEW) on the pseudo box entity | named by BX-3's memo under condition 1 below; not `TextContent` (I-node) | generated-content resolution |
| Geometry | fragments keyed by box identity (existing seam, C-3a / C-4) | `elidex-ecs` (does not move, PM 1410) | layout |

**Home of the box relation (PM 1410, user decision; ruling r1 OQ-2 (b)).** The user's words: 「OQ-2 は b です」. The
effect the PM recorded: the box-tree relations and the operations that write them live in a **new rendering-owned
crate above `elidex-ecs`**, which `elidex-style`, the layout crates, `elidex-render` and `elidex-a11y` depend on
directly; the fragment store and the projection do not move. The crate's name is fixed in BX-2's memo. From the
ruling's text for (b):

- The new crate holds the representation of the relation and its integrity operations only (one parent, no cycle,
  enumeration). The box *rules* (fixup, generation, `display: contents`) stay where they are (`elidex-layout-table`,
  `elidex-style`), the same split as the tree link's representation and the DOM algorithms. There is no edge from the
  new crate to a layout crate; table fixup calls the typed operations from `elidex-layout-table`'s side.
- A new crate alone does not close the writer: `elidex-dom-api` already depends on `elidex-style`. BX-2's memo
  therefore states three conditions, and each is a check, not a convention:
  1. **Writer authority.** The storage type is private. The five DOM crates (`elidex-dom-api`,
     `elidex-script-session`, `elidex-js`, `elidex-form`, `elidex-custom-elements`) have no direct dependency on the
     new crate. No crate re-exports its writers, returns a value from which a writer can be inferred, or offers a
     delegating "edit anything" function. Where a reader and a producer import the same crate, a phase capability
     handed to the producer only narrows editing. BX-2's memo names who issues that capability. Checked over the
     manifests with all features and over the public API (cell C-authority).
  2. **Invalidate before read.** The relation is published only at the exclusive boundary, as a versioned result.
     A reader gets a view only while root, DOM / slot input and style generation match. A vanished root, a move to
     another root and a teardown that notifies nobody also invalidate; one parent version does not detect them all.
     If a structural-change generation that does not depend on box types is needed from ECS, it is L3's contract,
     agreed in BX-2's memo, and it is the same surface as L3's `#11-ecs-component-write-capability` (X32) version
     contract (§5.1). After invalidation no old geometry or target is returned. BX-2's memo lists every
     entry that can read during the invalid window; §5.3 has the list the second opinion started.
  3. **Reclamation is rendering's.** Before publishing, the members of the private provenance are matched against
     the new result; render-only entities that are no longer derived are reclaimed, and stale links on living
     principal boxes are cleared. The responsibility and the moment are rendering's. `elidex-ecs` teardown is not
     taught box types.

Not decided by PM 1410 and left to BX-2's memo: the crate's name, who issues the phase capability, the form of the
ECS generation in condition 2. `InlineFlow`, `ListItemMarker` and the fragment store stay in `elidex-ecs`; each is a
different fact with its own single writer, so two homes do not make two writers of one fact.

An element's principal box reuses the element's entity: it already carries `ComputedStyle` and its fragments. A
render-only box is its own entity with `BoxProvenance`, `ComputedStyle` and `BoxRelation`, and with no `NodeKind`,
`TreeRelation`, `TagType`, `TextContent`, `Attributes` or node document. That is I-node, and it is why `GeneratedText`
is a separate component rather than `TextContent`.

**What the second opinion established, and where it lands.**

- *A fragment store alone is insufficient.* Intrinsic measurement needs table participants and generated strings
  before the first fragment exists, and one box breaks into several fragments. `BoxRelation` is the pre-layout input;
  the fragment store is the post-layout output keyed by box identity.
- *Accessor-hiding is rejected.* K1–K5 are deleted, not extended. No DOM-layer crate learns a rendering component.
- *`display: contents`.* The element has no `BoxRelation` membership. Its flat children and its `PseudoBoxes` become
  box children of the nearest ancestor that has a box.
- *Slotted light children.* DOM parent = host (`TreeRelation`); flat parent = slot (projection); box parent = the box
  the rules place it under. Three queries, three answers, none derived from another by reading it back.
- *Generated content.* `attr()` resolves against `Pseudo.originating`. Layout measurement, line breaking, paint and
  hit testing read the same `GeneratedText` and the pseudo box's own style. Where a pseudo box sits is a box rule,
  not a fact of the flat tree (PM 1409): P2's projection covers elements and text, and rendering assembles
  "before, projected content, after" once, also when the originating element is a shadow host.
- *`root_entities`.* It selects parentless entities from the whole World (`navigation.rs:436-449`). DOM enumerations
  (`root_entities`, `query_by_tag`, tag and text queries) require a node component (I-node); that contract is
  DOM / ECS's and lands before the first box-only entity exists (BX-1).

**Resolution order (second opinion, adopted in ruling r1).** Counter and string resolution
(`generated_content.rs`) run before layout and before box construction. They walk the source sequence: at an
origin's entry its `::before`, then the projection's children, at its exit its `::after`. Box construction uses the
same entry / exit order. Nothing in resolution reads the built box tree back, so there is no cycle. Two consequences
BX-3's memo carries as cells: on a slotted `li` with `display: contents`, the `::before`'s `attr(data-x)` reads the
`li` and a child's counter operation precedes the `::after` (C-order-res); when the assignment switches, no pseudo of
a suppressed fallback remains (C-fallback-gen).

**Box construction is a phase.** It runs after style and generated-content resolution and before layout, at an
exclusive boundary, and produces the relation for one (DOM version, style generation). It consumes the projection
for order and origin, then applies omission, contents replacement, generation and fixup. Table fixup becomes one
implementation of CSS Tables 3 §2.2.1 over box children, owned by `elidex-layout-table` (the layout-side
responsibility the repository rule names), invoked from box construction and no longer from `dispatch_inner` or
`layout_table`. Layout, paint, hit testing and the accessibility walk enumerate box children through one entry.

**The public mapping has one answer type (PM 1406; ruling r1 OQ-3).** L3 decides the type before BX-2's memo is
written. It has two parts: (1) the event target — a generated box maps to its originating element, an anonymous box
to the nearest author element (C-hit); (2) a DOM boundary — a node and an offset, or "no boundary". BX-2 lands the
query for (1) and the type only for (2). The rules for caret, selection and Range at a point on generated text are
L3's, in BX-3's memo. "No boundary" is what keeps a reader from assuming a DOM Text of the glyphs' length.

**Structural enforcement.** The exit criterion is held by a mechanical ratchet, not by review: an allowlist of
W1–W15 and E1–E4 that only shrinks, with the same counting rule as §1 (enclosing test items excluded by extent, not
by file name). BX-0 lands it; each producer slice deletes its rows; BX-5 lands it empty. Where the check lives
(`trip-wires` or `tools`) follows the `tools` job comment in `.github/workflows/ci.yml` and is fixed in BX-0's memo.
Type-level denial of `TreeRelation` writes belongs to the existing slot `#11-ecs-component-write-capability` (L3).

## §5. Slices

Each slice has its own per-PR memo and `/elidex-plan-review`. A slice converges its whole concern: no slice leaves
one producer half on the relation and half on the DOM.

| Slice | Owner | Owned change and cutover | Removes | Depends on |
|---|---|---|---|---|
| **BX-0** Census ratchet, executed effects, contract cells | Layout (ratchet, measurements); L3 (form of the contract cells) | Land the shrinking allowlist over §1.1 / §1.2. Execute every row of §1.5 and the hypotheses of §9 on a bound DOM with a dispatcher-entry counter and a positive control. Land the §6 cells in the form L3 uses for "passes once fixed" cells that reference the slot. No behaviour change. | nothing; freezes W1–W15, E1–E5 | — |
| **BX-1** Node predicate for DOM enumerations | L3 (contract and implementation); Layout reviews | DOM enumerations select by node component, not by "has no parent" or by tag alone. `root_entities` keeps its fragment and inert-document exclusions. | the possibility that an unlinked or box-only entity is a root or a tag hit | BX-0; shares the accessor definition with tree-model `ta` / `tc` (X10) |
| **BX-2** Box relation and the single render-children entry | Layout; L3 reviews the accessibility reader and specifies the answer type | The box-tree crate (NEW, PM 1410) with `BoxRelation` and `BoxProvenance`, `Principal` only; box construction phase; all rendering child enumeration reads box children through one entry — layout, paint, hit test, the accessibility walk and name computation (§5.3 has the population); public-target query in L3's answer type (identity for principal boxes), boundary part as a type only (PM 1406). The memo states PM 1410's three conditions (§4) and the entries readable during the invalid window. Behaviour-neutral per reader, measured as §5.4 says: while W1–W15 still exist, DOM-linked constructs appear through the projection as today. The rule of `#11-layout-box-retained-after-display-none` is inherited, not replaced (PM 1561, §5.1): BX-2 changes only where "the set this pass derived" comes from, to box membership. | rendering's direct composed-children reads (the population of §5.3) | BX-1; P2 slice "reader projection sharing" (X29) landed; **L3's answer type for the public mapping (PM 1406)**; the slot of PM 1510 passes first (PM 1561, §5.1) |
| **BX-3** Generated content out of the DOM | Layout (PM 1406); L1 and L3 review the ECS deletions; L3 writes the per-reader boundary rules (PM 1406) | `::before` / `::after` are box-only entities with `Pseudo` provenance, `PseudoBoxes` inverse and `GeneratedText`. Resolution, `attr()`, counters, inline collection, inline paint and hit testing read provenance. Pseudo position is this slice's box rule (PM 1409), in the resolution order of §4. Inputs recorded since rev 1, not decisions (§5.3): (a) the host order observation of L1's gate (display list [3] where [2,3,4] is required); (b) L1's P2-D plan names its dependencies on this slice row by row (PM 1494); (c) the slot of PM 1510, which lands before BX-2 and which BX-2 inherits (PM 1561, §5.1). | W12–W15, E4, E5; K1–K5; `PseudoElementMarker`; L1's protected pseudo handoff and in-walk re-prepare; absorbs #832's "Generated pseudo links" row | BX-2 |
| **BX-4** Table fixup as box-tree fixup | L1 (PM 1406) | One CSS Tables 3 §2.2.1 implementation over box children; anonymous boxes are box-only entities with `Anonymous` provenance and run-derived identity; author nodes are never moved; `ensure_table_wrappers` leaves layout dispatch. | W1–W11, E1–E3; `AnonymousTableMarker`; the pool; L1's mid-walk table re-prepare (PM 1393 condition (2)); `#11-anonymous-table-fixup-source-preservation`'s reproductions | BX-2 |
| **BX-5** Closure | Layout; L3 signs the contract cells | Allowlist empty and absolute. "A render pass emits zero dispatcher-entry events and advances zero versions" becomes a standing check. Re-run §1 at landing. Close `#11-render-constructs-in-dom-tree` and `#11-anonymous-table-fixup-source-preservation`. | the ratchet's allowlist | BX-3, BX-4 |

BX-3 and BX-4 do not depend on each other and run in parallel in two lanes (PM 1406: BX-3 Layout, BX-4 L1). BX-1
can land as soon as BX-0 has; it does not wait for rendering. BX-0 and BX-1 do not wait for PM 1410's conditions;
BX-2's memo does. BX-1 lands before the first box-only entity exists.
If BX-4's plan-review finds it too large, the one seam it may use is the specification's own: stage 3 (missing
parents, today `anonymous_table.rs`) and stages 1–2 (inside a table, today `grid.rs` / `lib.rs`), in that order,
with the rule that no author node is moved by either half from the first half on.

**File-size rule.** No file in §1 exceeds 1000 lines at the base (`elidex-layout-table/src/lib.rs` 899,
`elidex-render/src/builder/inline.rs` 862, `tree/mutation.rs` 822). A slice that would push one past 1000 splits it
first, as a standalone prerequisite.

### §5.1 Edges to other programs

| Edge | Direction | Statement |
|---|---|---|
| P2 / X09, X29 → BX-2 | P2 first | Box construction consumes the shared verified projection for order and origin. It adds no second flat-tree derivation and no local slot table. |
| BX-3, BX-4 → L1 reader-projection plan | this program removes | L1's plan `:40` and `:52`: the mid-style pseudo handoff disappears with BX-3; the mid-layout table re-prepare disappears with BX-4. Each line is removed in the same cutover as its producer. Counterpart line for L1's plan: "removed by BX-3 / BX-4 of `2026-12-render-constructs-out-of-dom-tree.md`". |
| PM 1393 (1) | shared | One writer population: §1.1. L1's table already classifies the other files as fixtures. |
| PM 1393 (3) | carried | BX-2's entry is measured with the same three counters (builds, bucket copies, member IDs copied) on L1's intrinsic fixture at N = 16 / 32; copies are bounded per pass and never proportional to the whole root per lookup. |
| Tree-model X10 (`ta` / `tc`) ↔ BX-1 | one contract | "What a child accessor returns" is decided once. BX-1 adds the node predicate for enumerations; it does not redefine the ShadowRoot exclusion that tree-model retires. |
| X18 / C-4 ↔ BX-2, BX-4 | shared contract | Fragments stay keyed by box identity. With fixup out of `dispatch_inner`, a probe performs no topology write, which is the I-phase fact C-3a §2 records. No ordering is required in either direction. |
| P2 slice C ↔ BX-3 | settled, no order (PM 1409) | Pseudo position is a box rule. P2's projection covers elements and text; slice C derives no generated content whether it lands before or after BX-3. The erratum to P2's umbrella (six places, rev 1 line numbers `:58` `:61` `:76` `:77` `:85` `:110`) is L1's; this memo records it and does not write it. Read at `origin/main` `78c34407`: P2's umbrella `:61` names "joint P2 assignment and BX-3 box-order fixture" and `:79` the rendering dependency (X33). Until BX-3 lands, DOM-linked pseudo nodes keep #832's interim classification. If slice C lands first it keeps only the handoff the old rendering needs and adds no pseudo to the verified P2 API. The joint cells are C-slot-gen and C-host-gen. |
| L3's answer type → BX-2 | L3 first (PM 1406) | The type of the public mapping (event target; boundary or "no boundary") is decided by L3 before BX-2's memo is written. The per-reader rules come with BX-3's memo. |
| L3 ↔ BX-2 (condition 2) | contract | If invalidation needs a structural-change generation from ECS, its form is L3's and it does not name a box type. Agreed in BX-2's memo. It is the same surface as the version contract L3 builds in `#11-ecs-component-write-capability` (X32: a writer of a rendering input advances a version on success; the animation umbrella's time-only frame reads the same version). BX-2's memo names X32, and L3 decides the two as one contract; no second way of counting the generation (architect review of `b032e4f3` r1, note 1; `dependency-order.md` §4 v17). |
| L1's P2-D per-PR plan ↔ BX-3 | L1 names the dependency per row (PM 1494) | P2's D row has paint and hit testing consume box order. L1's plan separates what it can implement before BX-3 lands from what waits. This memo adds no order; BX-3's memo reads L1's rows when it is written. |
| `#11-layout-box-retained-after-display-none` (PM 1510; Owner Layout, Re-eval 2026-12-19) → BX-2 | settled: the slot first, as a prerequisite (PM 1561) | PM 1561, a third option, neither OQ-5 reading (a) nor (b) (§8.1): the rule is put now in the single home that BX-2 will own, Layout lands it alone, and BX-2 only inherits it. The box rule itself (CSS Display 3 §2.5: no box for the element or its descendants) is BX-2's, cell C-none. Condition: the fix that lands does not create a rule that BX-2 replaces; the architect's structural review checks it. **Requirement for the slot's per-PR plan** (the architect's criterion, review of `b032e4f3` r1). Inheritable form: one place at the exclusive boundary of the rendering entry (where layout's result is published), in a rendering crate; the key is "did this pass derive a box" for the entity, not its `display` value (an entity for which this pass derived no box holds no layout output: `LayoutBox` and fragment-store entries); the geometry seam only reads. Forms that BX-2 would replace, forbidden: (x) adding removal to the `Display::None` branches of layout algorithms; (y) the seam or a reader looking at `ComputedStyle.display`; (z) walking from the `display: none` element through the `composed_children` family of helpers to remove; (w) placing the removal in `elidex-ecs` teardown or in a DOM crate. The plan states what the same stage removes in the other "did not derive" cases (a `display: contents` element itself; a child no longer assigned to a slot; a subtree that drops out of the flat tree). The slot's acceptance needs only `display: none`, but with the key "did this pass derive a box" the other cases follow the same rule: each place where behaviour changes is a cell, or the plan says why nothing changes. If the inheritable form turns out impossible before BX-2, the plan does not land a near form and returns to the PM (that is OQ-5 reading (b)'s side). |
| LC-1 (`2026-11-list-counter-ua-rule-and-hints.md`, LC-1c2) ↔ BX-3 | same walk | Both change the generated-content walk. The traversal order is the shared contract (I-order × I-node); whichever lands second rebases onto it. |
| Line-box lane (`2026-08-line-box-decorated-inline-content.md`) ↔ BX-3 | same site | `inline/collect.rs:295` changes its source from marker + `TextContent` to provenance + `GeneratedText`. The `StyledRun` it produces is unchanged. |
| `#11-forced-style-layout-flush-on-script-read` (X01) | risk, not order | Once a script read can force layout, every W-row becomes reachable inside a script task. X01's cells that read geometry over a table or generated content should cite this program. |
| `#11-dom-atomic-move` (X28) | none | After BX-4 rendering performs no move. |
| F-4 (`2026-11-ua-defaults-in-html-element-handlers.md`, branch `layout-ua-defaults-handlers-plan`, rev 5.3 `ce8c8a0b`, not on `main`) ↔ BX-2, BX-3 | two faces, same lane, no order | (1) F-4 records "a host's generated `::before` / `::after` entities are its children" as a defect and names this slot as its receiver (its §0, §1.1, §9.5; PM 1383, PM 1385): BX-3 removes it, and F4-3p-dir's cell for contained-text auto directionality passes without a filter once it has. (2) The UA shadow templates and the forced values that F-4's handlers hold are inputs to box construction; F-4 builds no pseudo path. Counterpart line for F-4's umbrella: §7 proposal 5. |

### §5.2 Ownership lines (ruling)

Rendering owns the producers, box construction and the box-tree representation. DOM / ECS owns what an ordinary
parent, a child list, a Range index, a slot notification and a public event target mean, and owns the acceptance
tests for them (the "L3" rows of §6). Rendering does not decide those alone: BX-2's public-target query and BX-1's
node predicate are specified by L3 and consumed by rendering. Lanes (PM 1406): BX-0, BX-2, BX-3 and BX-5 are
Layout's, BX-4 is L1's, BX-1 is L3's. The accessibility walk is DOM / ECS's crate and a BX-2 reader: L3 reviews its
cutover. The shell's event handlers are a consumer of the public-target query; shell / app has no driver today, so
BX-2's memo owns that cutover and says so.

### §5.3 Facts recorded as inputs since rev 1 (not decisions)

**BX-2's reader population** (scout, `ffd3c0c7`, static; counting rule of §1; verified 2026-12-03 by the scout's `prodgrep.py` run with a known test hit as control; re-run
by BX-2's memo). In total 39 production calls of the five child-enumeration helpers in rendering crates: `composed_children` 9 (`elidex-a11y` 3,
`elidex-layout-block` 3, `elidex-layout-table` 2, `elidex-layout` 1), `composed_children_flat` 13,
`compatibility_children` 11, `flatten_contents` 3, `ComposedTraversal::children` 3 (`generated_content.rs:95`, `:127`,
`:177`). By crate: `elidex-style` 3, `elidex-render` 3, `elidex-layout-block` 10, `elidex-layout` 11, flex 1, grid 1,
multicol 1, `elidex-layout-table` 6, `elidex-a11y` 3. `composed_children_flat` 13 + `flatten_contents` 3 = the 16
flat-helper sites L1's plan cites. `elidex-style/src/walk.rs:423` `checked_composed_children` is not in the count.

- *Accessibility* (read at `ffd3c0c7` for this revision): the tree walks `composed_children` (`tree.rs:49`, `:133`)
  and name computation does too (`names.rs:126`). It emits a `TextRun` for any entity with `TextContent`
  (`tree.rs:94-100`) and has no filter for `PseudoElementMarker`, so generated text is in the tree today. Whether
  the accessible name includes generated text after BX-3 is not decided here; it is a per-reader rule (PM 1406).
- *Shell handler* (read at `ffd3c0c7`): `content/event_handlers.rs:35-42` takes `hit.entity` from
  `hit_test_with_scroll` and `:103` passes it to `DispatchEvent::new_composed` unchanged; the scout reports the same
  path in `app/events.rs:20-70`. So today's event target is whatever entity the hit test returns. The scout infers
  (not executed) that this is the pseudo Text or the anonymous wrapper itself; BX-0 executes it.

**Entries that can read during the invalid window** (second opinion, static; the list BX-2's condition 2 starts
from): `navigation.rs:436` (parentless scan), `query_by_tag` `:402`, the all-entity scan of `find_roots` when there is
no document root (`elidex-style/src/walk.rs:77`, used by the generated-content pass too), the hit test
(`hit_test.rs:74-86`, `:193`), the accessibility walk (`tree.rs:49`, `:133`), and the shell's aggregate over every
`LayoutBox` + `ComputedStyle` (`content/scroll.rs:137`), where a box that was not reclaimed widens the scroll extent.

**Inputs to BX-3.**

- (a) *Host order* — L1's gate `gate-3f702acb.md`, "Layout boundary for PM" (the reviewed change landed as #886,
  `e1ce7242`). With `#far::slotted(section)::before` / `::after`, where the forwarded leaf is a `section` that is
  itself a shadow host (own open root with a slot, light text "2"), the section's own slot flattens to [text]
  correctly but the display list is **[3] where [2,3,4] is required**; the ordinary-`li` fixture passes with
  [2,3,4]. The existing test (`basic.rs:474` in the gate's words) uses an ordinary `li` and cannot establish the
  order host `::before` / projected content / host `::after`. The gate leaves the observation with BX-3. It is cell
  C-host-gen.
- (b) *P2-D* — PM 1494: L1 writes the per-PR plan for P2's D row (paint / hit testing consume box order; animation
  inheritance the flat parent; focus navigation the assigned slot's scope). D intersects BX-3 (box order) and L3
  (focus / event path); L1's plan names the dependency row by row and separates what can land before BX-3.
- (c) *Boxes kept after `display: none`* — PM 1510: slot `#11-layout-box-retained-after-display-none` (Owner Layout,
  Re-eval 2026-12-19). After `display: none` and `re_render`, the geometry seam still returns a principal fragment
  for the element (a srcdoc `iframe`'s parent in L1's reproduction), so "being rendered" (HTML §15.1 Introduction;
  read by CSSOM §7.2 Extensions to the Window Interface, `getComputedStyle` step 5) cannot be decided from the seam.
  The slot requires that `re_render` remove the layout boxes and geometry fragments of the element and its
  descendants. Settled by PM 1561 (OQ-5, §8.1): the slot lands first, in the home BX-2 will own, and BX-2 inherits
  it; the requirement on its per-PR plan is in §5.1.

### §5.4 What "behaviour-neutral" means for BX-2, and how it is measured

The population of §5.3 moves from five helpers onto one entry in this slice. The five helpers do not return the same sequence today, so
"neutral" is a claim per reader, not one global claim.

- **Cost** — the three counters of PM 1393 (3) (builds, bucket copies, member IDs copied) on L1's intrinsic fixture
  at N = 16 / 32, as §5.1 says.
- **Result** — for each reader family (layout, paint, hit test, accessibility), the sequence it enumerates and its
  output (fragments, display list, hit entity, accessibility nodes) are equal before and after the cutover, on the
  existing suites of the owning crates and on the §6 fixtures in their pre-BX-3 / pre-BX-4 state (cell C-neutral).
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
| C-xy | table with direct cell X; lay out; append direct cell Y; lay out | box order [X, Y] equals the explicit-row control; both cells' DOM parent is the table; X's wrapper identity is unchanged | rendering | BX-4 |
| C-cold | after C-xy, a cold entry at the current revision (PM 1248) | source order [X, Y] is provable and matches the control | rendering | BX-4 |
| C-gen | `p::before { content: "x" }`, empty `p`, 0 / 1 / 2 style passes | `childNodes.length` 0, `firstChild` null, `textContent` "", `matches(':empty')` true; the rendered run contains "x" | L3 (reads); rendering (render) | BX-3 |
| C-attr | `content: attr(data-x) counter(c)`; repeat with `display: contents` on the originating element | resolved text uses the originating element's attribute and counter scope; both pseudo boxes exist under the nearest boxed ancestor | rendering | BX-3 |
| C-slot | host with a light child styled `table-cell`, shadow tree with a slot inside a block | after layout the child's DOM parent is the host; `assignedNodes()` unchanged; zero slot-change identities; box parent is the anonymous row at the slot's position | L3 (DOM facts); rendering (box) | BX-4 |
| C-range | bound DOM; one Range inside "Page"; one Range at (parent, offset) around cells that fixup wraps; one at (p, 1) with `p::before` | boundaries equal before and after render; positive control: the same reparent done by script adjusts them | L3 | BX-3, BX-4 |
| C-ce | connected custom element inside an orphan cell | zero reactions enqueued by render; control: a script move enqueues one disconnected / connected pair | L3 | BX-4 |
| C-mo | subtree MutationObserver over the table and over `p` | zero records **and** zero dispatcher-entry events from render; control: a script edit produces both. The record count alone passes today and is not sufficient | L3 | BX-0 (probe), BX-5 (standing) |
| C-focus | focused input inside cell X of C-xy; append Y by script; lay out | the input keeps focus | L3 | BX-4 |
| C-version | warmed document, render with no DOM change | no `inclusive_descendants_version` advances; live collections keep their answers; no redraw is requested by the pass itself | L3 | BX-5 |
| C-iter | NodeIterator whose reference is inside a wrapped run | reference and pointer position unchanged by render | L3 | BX-4 |
| C-reach-script | after layout of C-xy | `X.parentNode` is the table; `getElementsByTagName('tr').length` and `querySelectorAll('tr').length` equal their pre-layout values | L3 | BX-4 |
| C-roots | any fixture above | `root_entities()` and the count of node entities are equal before and after render; box-only entity count returns to its baseline when the source is removed | L3 (enumeration); rendering (lifetime) | BX-1, BX-5 |
| C-probe | min-content and max-content over a table with orphan cells | zero relation writes and zero tree writes during layout; results equal a fresh derivation | rendering | BX-4 |
| C-frag | one anonymous row broken across two fragmentainers; repeated `thead` | one box, two fragments; repetition unchanged | rendering | BX-4 |
| C-hit | point inside generated text; point inside an anonymous cell's padding | public target is the originating element / the nearest author element, in L3's answer type (PM 1406); the boundary for the point on generated text follows the rule L3 writes in BX-3's memo and is never an offset into a DOM Text that does not exist | L3 (meaning); rendering (lookup) | BX-2 (query), BX-3, BX-4 |
| C-idem | style × 0 / 1 / 2 and layout × 1 / 2 on unchanged inputs | identical box identities and order; zero entity creations after the first pass | rendering | BX-3, BX-4 |
| C-host-gen | L1's gate fixture, host variant (§5.3 (a)): the forwarded leaf is a `section` with its own open shadow root and slot; `#far::slotted(section)::before` / `::after` | rendered order is host `::before`, projected content, host `::after`, each once ([2,3,4] in the gate's fixture); the same with literal shadow text; the ordinary-`li` control is unchanged | rendering (order); L1 (P2 assignment excludes the pseudo) | BX-3 |
| C-slot-gen | a `::before` generated by a rule of a nested slot (`::slotted(li)::before` through a forwarded slot chain) | the pseudo's style is the cascade over the scope and match result found for the `li`, inheriting from the `li`; it appears exactly once; the pseudo is not visited as a leaf of the projection | rendering; L1 (slice C side) | BX-3 |
| C-order-res | slotted `li` with `display: contents`, `::before { content: attr(data-x) counter(c) }`, a child that increments `c`, `::after { content: counter(c) }` | `attr()` reads the `li`; the child's counter operation is visible in `::after` and not in `::before`; the answer is the same when resolution runs before any box relation exists | rendering | BX-3 |
| C-fallback-gen | slot with fallback content that has `::before`; assign a node, then clear the assignment | while assigned, no pseudo box, generated text or counter effect of the suppressed fallback exists; after clearing, it exists once | rendering | BX-3 |
| C-teardown | build; destroy the origin (once by single destroy, once by subtree destroy); **before any rebuild** read hit, geometry and accessibility with the IDs held from before; rebuild so that the entity index is reused | zero exposures of an old target or fragment; living author children are handled as author nodes; after repetition the count of orphan box-only entities is zero. Control: detach / reparent, where the origin stays alive | rendering; L3 (the ECS generation, if one is needed) | BX-2 (stale links and views of principal boxes), BX-3, BX-4 (orphans) |
| C-neutral | the existing suites of the owning crates and the fixtures above in their pre-cutover state | per reader family, enumerated sequence and output equal before and after BX-2's cutover; the three counters within the bound of §5.1; every base disagreement between helpers is listed (§5.4) | rendering; L3 (accessibility) | BX-2 |
| C-authority | the workspace manifests with all features; the new crate's public API | none of the five DOM crates has a direct dependency on the box-tree crate; its storage type is not nameable from outside; no other crate re-exports a writer or returns one | rendering | BX-2 (standing from then on) |
| C-none | element with boxed descendants; set `display: none`; render; set it back; render | no box-relation membership for the element or any descendant while it is `none`; membership and order are restored afterwards. What the geometry seam returns in between is the acceptance of the slot of PM 1510, which lands before BX-2 (PM 1561, §5.1); BX-2 inherits it and the cell keeps passing | rendering | BX-2 |

Supported-surface statement: these cells are engine-independent unit / integration coverage in the owning crates.
No WPT subset is declared by this program; a slice that changes rendered output states its visual coverage in its
own memo.

## §7. Defers and proposals for the PM

Nothing in §5 is deferred. Items that this program touches but does not own:

| Item | Receiver | State |
|---|---|---|
| Type-level write capability for `TreeRelation` and node components | `#11-ecs-component-write-capability` (L3, PM 1385) | existing slot; this program supplies the mechanical ratchet only |
| Positive definition of "a Document that is a rendering root" | `#11-browsing-context-state-ecs-components` (named in `root_entities`' doc) | existing slot; BX-1 adds the node predicate and leaves this fact where it is |
| `#11-anonymous-table-fixup-source-preservation` | member of this program (PM 1383) | closes with BX-5, not earlier |

Proposals (not registered by this memo; the PM decides and `pmo` records). State per the ruling file's disposition
record (PM 1406): proposals 1, 2 and 4 go to `pmo` after OQ-2, which PM 1410 has now decided; proposal 3 is the
architect's revision (`dependency-order.md`). Proposal 5 is new in rev 2.

1. **Facet on `#11-render-constructs-in-dom-tree`**: the additional effects of §1.5 (focus cleared without a
   dispatcher; version advanced; slot re-derivation and a slotted child leaving its host; NodeIterator; `<base>`,
   form-control and handler-attribute consumers), the leaked pool wrapper (W2), script reach to an anonymous element
   through `parentNode`, and `:empty` after a style pass. Rev 2 adds, from the scout (§9.1): the event target of a
   click on generated text or on an anonymous table box is the render-only entity itself (inferred), and the
   accessibility tree contains generated text as a `TextRun` (read). All are static readings until BX-0 executes them.
2. **Corrections to recorded claims** (§1.4): the ruling's per-file counts, PM 1393 (1)'s file list, PM 1385's "two
   marker writer sites", and the slot's line numbers.
3. **`dependency-order.md` §4**, the row "通常の parent / shadow host / flat tree の 3 つの関係と、P2 が持つ
   projection": add the box parent as a fourth relation decided once (the architect's file).
4. **One line in L1's reader-projection plan** per §5.1, mirroring PM 1393 condition (2).
5. **One line in F-4's umbrella** (Layout's own memo, at its next revision; architect review item 1): "The UA shadow
   templates and forced values of F-4's handlers are inputs to box construction (BX-2 of
   `2026-12-render-constructs-out-of-dom-tree.md`); F-4 builds no pseudo path, and the generated-content defect of
   §1.1 is removed by BX-3."

## §8. Rulings on the open questions

### §8.1 Settled (record only)

Ruling file for OQ-1 … OQ-4: `rulings/2026-12-03-render-constructs-umbrella-oq.md` r1 (kept at r1 after the second
opinion). Rev 1's text of the four questions is at `4632868a`, §8. OQ-5 was asked in rev 2 (its text, readings and
precedents are at `b032e4f3`, §8.2) and ruled by PM 1561.

| OQ | Decision | Number | Rung | Where it lands here |
|---|---|---|---|---|
| OQ-1 owner of generated content's position | Reading (ii): pseudo position is a box rule. P2's projection covers elements and text; BX-3 supplies before / after. No order between P2 slice C and BX-3. L1 writes the erratum to P2's umbrella (six places); this memo does not. User gate: none. | **PM 1409** | 1 (spec): CSS Pseudo 4 §4.1 | §4 "Generated content"; §5 BX-3; §5.1 row "P2 slice C ↔ BX-3"; C-slot-gen, C-host-gen |
| OQ-2 home of `BoxRelation` and its operations | Reading (b), **user decision** — the user's words: 「OQ-2 は b です」. A new rendering-owned crate above `elidex-ecs`, depended on directly by style / layout / render / a11y. BX-2's memo states three conditions: writer authority (storage type private; the five DOM crates do not depend on the new crate; writers are not re-exported), invalidate before read, reclamation by rendering. The fragment store and the projection do not move. | **PM 1410** | 2 (principles; the lenses split, so it went to the user) | §4 table and "Home of the box relation"; §5 BX-2; C-authority, C-teardown |
| OQ-3 when the public mapping is decided | The answer type (event target; DOM boundary or "no boundary") by L3 before BX-2's memo. The per-reader rules (caret, selection, Range on generated text) by L3 in BX-3's memo. | **PM 1406** | 2 (principles) | §4 "The public mapping"; §5 BX-2 Depends, BX-3 Owner; §5.1; C-hit |
| OQ-4 assignment and order | BX-3 owner Layout, BX-4 owner L1, in parallel. | **PM 1406** | — (assignment) | §5 Owner column; §5.2; §6 owner note |
| OQ-5 owner of `#11-layout-box-retained-after-display-none` (PM 1510) | A third option, neither reading (a) (a separate slot) nor (b) (BX-2 owns it). The PM's words (translated from the PM's message): "Pass it first as a prerequisite. Put the rule now in the single home that BX-2 will own (memo §5.1's edge), and Layout lands it alone. BX-2 only inherits it. This way One issue, one way and 'zero silently-wrong slots in production' choose the same option. Condition: the fix that lands must not create a rule that BX-2 replaces (with cell C-none). The architect's structural review checks this condition too." The architect's criterion for the condition is the requirement on the slot's per-PR plan (§5.1). If the inheritable form turns out impossible before BX-2, it returns to the PM; that is reading (b)'s side. | **PM 1561** | 2 (principles): One issue, one way and the paydown rule select the same option | §5 BX-2, BX-3 (c); §5.1 row of the slot; §5.3 (c); C-none |

One correction the ruling file records (2026-12-03): BX-4 passes the reproductions of
`#11-anonymous-table-fixup-source-preservation`; the slot closes with BX-5. §5 and §7 already said so.

### §8.2 Open

None. OQ-5, asked in rev 2, is settled by PM 1561 (§8.1).

## §9. Not verified in this draft

- Nothing was executed. §1.5, §5.3 and proposal 1 are call-path readings at `ffd3c0c7`. Rev 2 did not re-run the
  census of §1 against a newer `origin/main`.
- The MutationObserver record path was not traced; the claim rests on the dispatcher's consumer list containing no
  MutationObserver arm.
- F-4's umbrella was read on its unpushed branch (`ce8c8a0b`, rev 5.3) at the lines its §0 and §1.1 name this slot;
  the architect's review cites it at `86906d7a` (`:875-877`), an earlier revision. F-4's handler templates and forced
  values as box-construction inputs is the architect's reading, recorded in §5.1; F-4's slices were not re-read.
- L1's gate observation (§5.3 (a)) is the gate's report; it was not re-run for this memo.
- The tree-model slice names (`ta`, `tc`, `tidx`) are taken from `dependency-order.md` v7, not from the tree-model
  umbrella's own table.
- `.claude/tools/plan-memo-umbrella-check.py` recognises four table schemas of another memo family; on this memo it
  exits 2 (rev 1, rev 2 and rev 2.1), which means **unscanned, not clean**. No mechanical check of this memo's umbrella rows
  exists; plan-review reads them.
- The second opinion's lists (teardown paths, entries readable in the invalid window) are static readings at
  `origin/main` `99032917`. For this revision the following of that list were read at `ffd3c0c7`: `content/scroll.rs:134-140`,
  `tree.rs:49` / `:133`, `walk.rs:74-80`. The others were not.

### §9.1 Scout answers to rev 1's questions (2026-12-03, `ffd3c0c7`; static unless marked)

| # | Question (rev 1) | Answer | State |
|---|---|---|---|
| 1 | Crates that style, layout, render, hit test and a11y can all depend on | From the scout's per-crate lists the intersection is `elidex-ecs` and `elidex-plugin` (`elidex-style` depends on neither `elidex-form` nor `elidex-text`; the scout's own summary line adds those two and contradicts its lists). The architect read the nine manifests and found the same two. Hit test is `elidex-layout/src/hit_test.rs`. Features and dev-dependencies not read. | answered; consumed by PM 1410 |
| 2 | Every production world query enumerating by `TagType`, `TextContent`, `NodeKind` or bare `Entity`, with its component set | **Unfinished.** 59 production hits of a query-shaped expression (102 raw, 43 in test items) across 16 crates, but the component set of each hit was not classified, so the 59 are not BX-1's population. | **to be recut for BX-1's memo**; no classification is asserted here |
| 3 | What the hit test returns on pseudo text and on an anonymous table box, and how the shell makes an event target of it | `hit_test_subtree` returns the deepest entity whose border box contains the point (`hit_test.rs:171-173`); `:193`'s `get_parent` read only decides a stacking-context flag. The shell passes `hit.entity` to the event unchanged (§5.3). That the entity is the pseudo Text / the wrapper element is inferred from both having `ComputedStyle` and a layout box; not executed. | answered in part; BX-0 executes; input to L3's answer type |
| 4 | Whether the accessibility builder walks DOM or composed children, and whether it names generated text | Composed children, in the tree and in name computation; generated text is emitted as `TextRun` (§5.3). | answered (read); input to BX-2's reader list |
| 5 | Production callers of the five child-enumeration helpers in rendering crates | 39 (§5.3), control: a known test hit is classified as test. Matches L1's 16 flat-helper sites. | answered; BX-2's memo re-runs it |
| 6 | Whether a style pass over `::before` advances the version the event loop compares, and what the next tick does | The pass advances it (`pseudo.rs` → `rev_version`). `content/mod.rs` reads the version again after `re_render` and stores it as `last_render_dom_version` (`:366-371`, read for rev 2), so the advance is absorbed inside the same render and the next tick's comparison (`event_loop.rs:441-448`) is false. No redraw loop is expected. | inferred, not executed; BX-0 executes (C-version) |
