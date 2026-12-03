# `#11-render-constructs-in-dom-tree` — render-phase constructs are not written into DOM tree relations (umbrella plan-memo)

Revision 1, 2026-12-03. Base `origin/main` `ffd3c0c7`. Adopted as a program by PM 1383 (architect ruling
`rulings/2026-12-02-render-constructs-in-dom-tree.md` r1 with its second-opinion additions). Owner: rendering, lead
Layout, Codex lane L1. DOM / ECS (L3) owns the ordinary-tree contract and its acceptance tests. This is an umbrella:
it fixes the census, the target model, the invariants and the slice order. It implements nothing. Every slice in §5
gets its own per-PR memo and its own `/elidex-plan-review` (edge-dense rule). This draft goes to the PM for the
architect's structural review before any plan-review (`/drive` §2).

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
  from. It is prepared at an exclusive boundary. Readers, including intrinsic probes, never write it.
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
| I-order × I-node | Counter inheritance (CSS Lists 3 §4.4.1) takes values from the preceding element in tree order. Today the walk gets pseudo-elements into that order only because they are DOM children (`generated_content.rs:175-178`). It reads the box-source sequence instead, and BX-3's memo pins the pseudo positions against the specification text. |
| I-order × I-public | Hit testing and caret mapping return positions in author content. Generated text has no DOM offsets; a reader may not assume a DOM Text of equal length exists. |
| I-phase × I-node | Render-only entities are owned by the pass that derives them. A source that disappears takes its boxes with it; no pooled entity outlives its run (W2's leak has no counterpart). |
| I-phase × I-public | A public mapping is answered against the prepared relation of the current phase. A stale relation yields "not prepared", never an entity of the previous pass. |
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
| CSS LISTS 3 §4.4.1 Inheriting Counters | value source | the immediately preceding element in tree order (parent, preceding sibling, or a descendant of it); where a pseudo-element sits in that order is pinned by the per-PR memo, not here | generated-content walk | partial: order only | yes |
| CSS LISTS 3 §4.5 Counters in elements that do not generate boxes | boxless elements | `display: none`; `display: contents` | same walk | partial | yes |
| CSS SHADOW 1 §4.1 Flattening the DOM into an Element Tree | flat tree as input | assigned; fallback; host children not assigned | P2 projection consumed, not re-derived | ✓ (P2) | yes |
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

**Breadth**: K = 10 specs, M = 23 entries (verified 2026-12-03 by `preflight.py`). **Split decision**: K ≥ 6 → split is the default, and this memo is the
split: no slice in §5 touches more than four of these specs. "per-PR" in the Full-enum column means the per-PR memo
enumerates every branch; this umbrella names the rule set only. Number ↔ title pairs were looked up with
`.claude/tools/webref` (`heading` / `dfn` / `body`) on 2026-12-03. CSS Content 3 §2 (the `attr()` grammar) is not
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

| Fact | Representation | Writer |
|---|---|---|
| Author parent / siblings | `TreeRelation` (existing) | parser, ScriptSession-dispatched DOM operations, ECS-internal DOM operations |
| Flat-tree order and origin | P2's verified projection (existing program) | ECS slot producer |
| Box parent / ordered box children | `BoxRelation` (NEW) on each box-bearing entity | box construction (rendering) |
| Why a box exists | `BoxProvenance` (NEW) on the box entity: `Principal`, `Pseudo { originating, kind }`, `Anonymous { rule, context, run }` | box construction; style for pseudo identity |
| An element's pseudo-elements | `PseudoBoxes` (NEW) on the originating element: the inverse of `Pseudo` | style |
| Generated text | `GeneratedText` (NEW) on the pseudo box entity | generated-content resolution |
| Geometry | fragments keyed by box identity (existing seam, C-3a / C-4) | layout |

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
  hit testing read the same `GeneratedText` and the pseudo box's own style.
- *`root_entities`.* It selects parentless entities from the whole World (`navigation.rs:436-449`). DOM enumerations
  (`root_entities`, `query_by_tag`, tag and text queries) require a node component (I-node); that contract is
  DOM / ECS's and lands before the first box-only entity exists (BX-1).

**Box construction is a phase.** It runs after style and generated-content resolution and before layout, at an
exclusive boundary, and produces the relation for one (DOM version, style generation). It consumes the projection
for order and origin, then applies omission, contents replacement, generation and fixup. Table fixup becomes one
implementation of CSS Tables 3 §2.2.1 over box children, owned by `elidex-layout-table` (the layout-side
responsibility the repository rule names), invoked from box construction and no longer from `dispatch_inner` or
`layout_table`. Layout, paint, hit testing and the accessibility walk enumerate box children through one entry.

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
| **BX-2** Box relation and the single render-children entry | Layout | `BoxRelation` and `BoxProvenance` with `Principal` only; box construction phase; all rendering child enumeration (layout, paint, hit test, accessibility walk) reads box children through one entry; public-target query defined (identity for principal boxes). Behaviour-neutral: while W1–W15 still exist, DOM-linked constructs appear through the projection as today. | rendering's direct composed-children reads | BX-1; P2 slice "reader projection sharing" (X29) landed |
| **BX-3** Generated content out of the DOM | Layout; L1 and L3 review the ECS deletions | `::before` / `::after` are box-only entities with `Pseudo` provenance, `PseudoBoxes` inverse and `GeneratedText`. Resolution, `attr()`, counters, inline collection, inline paint and hit testing read provenance. | W12–W15, E4, E5; K1–K5; `PseudoElementMarker`; L1's protected pseudo handoff and in-walk re-prepare; absorbs #832's "Generated pseudo links" row | BX-2 |
| **BX-4** Table fixup as box-tree fixup | Layout | One CSS Tables 3 §2.2.1 implementation over box children; anonymous boxes are box-only entities with `Anonymous` provenance and run-derived identity; author nodes are never moved; `ensure_table_wrappers` leaves layout dispatch. | W1–W11, E1–E3; `AnonymousTableMarker`; the pool; L1's mid-walk table re-prepare (PM 1393 condition (2)); `#11-anonymous-table-fixup-source-preservation`'s reproductions | BX-2 |
| **BX-5** Closure | Layout; L3 signs the contract cells | Allowlist empty and absolute. "A render pass emits zero dispatcher-entry events and advances zero versions" becomes a standing check. Re-run §1 at landing. Close `#11-render-constructs-in-dom-tree` and `#11-anonymous-table-fixup-source-preservation`. | the ratchet's allowlist | BX-3, BX-4 |

BX-3 and BX-4 do not depend on each other. BX-1 can land as soon as BX-0 has; it does not wait for rendering.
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
| P2 slice C ↔ BX-3 | open | See OQ-1. |
| LC-1 (`2026-11-list-counter-ua-rule-and-hints.md`, LC-1c2) ↔ BX-3 | same walk | Both change the generated-content walk. The traversal order is the shared contract (I-order × I-node); whichever lands second rebases onto it. |
| Line-box lane (`2026-08-line-box-decorated-inline-content.md`) ↔ BX-3 | same site | `inline/collect.rs:295` changes its source from marker + `TextContent` to provenance + `GeneratedText`. The `StyledRun` it produces is unchanged. |
| `#11-forced-style-layout-flush-on-script-read` (X01) | risk, not order | Once a script read can force layout, every W-row becomes reachable inside a script task. X01's cells that read geometry over a table or generated content should cite this program. |
| `#11-dom-atomic-move` (X28) | none | After BX-4 rendering performs no move. |
| F-4 handler UA defaults | not established | No edge was found in the inputs read for this draft; see §9. |

### §5.2 Ownership lines (ruling)

Rendering owns the producers, box construction and the box-tree representation. DOM / ECS owns what an ordinary
parent, a child list, a Range index, a slot notification and a public event target mean, and owns the acceptance
tests for them (the "L3" rows of §6). Rendering does not decide those alone: BX-2's public-target query and BX-1's
node predicate are specified by L3 and consumed by rendering.

## §6. Acceptance and regression cells

No cell pins a value that is wrong today. Each is written against the slot, in the form that passes once the
producer is repaired. "Passes" means: the same answer before any render pass, after one, and after repeated passes.

| Cell | Setup | Required observable | Owner | Slice |
|---|---|---|---|---|
| C-title | `<head style=display:table><title style=display:table-row>Page</title></head>` | `title.text` and `document.title` are "Page"; the Text node's parent is the `title`; a Text inside a child element and generated text are excluded | L3 | BX-4 |
| C-rows | table with two direct `thead`, the first empty, the second holding only a direct `td` | `table.rows.length` is 0 at every point | L3 | BX-4 |
| C-reach | Block A / `display: contents` exposing orphan cell C / B (ledger reproduction) | A, C, B each appear once in box order; C's DOM parent is unchanged; matches the direct-orphan control | Layout | BX-4 |
| C-xy | table with direct cell X; lay out; append direct cell Y; lay out | box order [X, Y] equals the explicit-row control; both cells' DOM parent is the table; X's wrapper identity is unchanged | Layout | BX-4 |
| C-cold | after C-xy, a cold entry at the current revision (PM 1248) | source order [X, Y] is provable and matches the control | Layout | BX-4 |
| C-gen | `p::before { content: "x" }`, empty `p`, 0 / 1 / 2 style passes | `childNodes.length` 0, `firstChild` null, `textContent` "", `matches(':empty')` true; the rendered run contains "x" | L3 (reads); Layout (render) | BX-3 |
| C-attr | `content: attr(data-x) counter(c)`; repeat with `display: contents` on the originating element | resolved text uses the originating element's attribute and counter scope; both pseudo boxes exist under the nearest boxed ancestor | Layout | BX-3 |
| C-slot | host with a light child styled `table-cell`, shadow tree with a slot inside a block | after layout the child's DOM parent is the host; `assignedNodes()` unchanged; zero slot-change identities; box parent is the anonymous row at the slot's position | L3 (DOM facts); Layout (box) | BX-4 |
| C-range | bound DOM; one Range inside "Page"; one Range at (parent, offset) around cells that fixup wraps; one at (p, 1) with `p::before` | boundaries equal before and after render; positive control: the same reparent done by script adjusts them | L3 | BX-3, BX-4 |
| C-ce | connected custom element inside an orphan cell | zero reactions enqueued by render; control: a script move enqueues one disconnected / connected pair | L3 | BX-4 |
| C-mo | subtree MutationObserver over the table and over `p` | zero records **and** zero dispatcher-entry events from render; control: a script edit produces both. The record count alone passes today and is not sufficient | L3 | BX-0 (probe), BX-5 (standing) |
| C-focus | focused input inside cell X of C-xy; append Y by script; lay out | the input keeps focus | L3 | BX-4 |
| C-version | warmed document, render with no DOM change | no `inclusive_descendants_version` advances; live collections keep their answers; no redraw is requested by the pass itself | L3 | BX-5 |
| C-iter | NodeIterator whose reference is inside a wrapped run | reference and pointer position unchanged by render | L3 | BX-4 |
| C-reach-script | after layout of C-xy | `X.parentNode` is the table; `getElementsByTagName('tr').length` and `querySelectorAll('tr').length` equal their pre-layout values | L3 | BX-4 |
| C-roots | any fixture above | `root_entities()` and the count of node entities are equal before and after render; box-only entity count returns to its baseline when the source is removed | L3 (enumeration); Layout (lifetime) | BX-1, BX-5 |
| C-probe | min-content and max-content over a table with orphan cells | zero relation writes and zero tree writes during layout; results equal a fresh derivation | Layout | BX-4 |
| C-frag | one anonymous row broken across two fragmentainers; repeated `thead` | one box, two fragments; repetition unchanged | Layout | BX-4 |
| C-hit | point inside generated text; point inside an anonymous cell's padding | public target is the originating element / the nearest author element | L3 (meaning); Layout (lookup) | BX-2 (query), BX-3, BX-4 |
| C-idem | style × 0 / 1 / 2 and layout × 1 / 2 on unchanged inputs | identical box identities and order; zero entity creations after the first pass | Layout | BX-3, BX-4 |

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

Proposals (not registered by this draft; the PM decides and `pmo` records):

1. **Facet on `#11-render-constructs-in-dom-tree`**: the additional effects of §1.5 (focus cleared without a
   dispatcher; version advanced; slot re-derivation and a slotted child leaving its host; NodeIterator; `<base>`,
   form-control and handler-attribute consumers), the leaked pool wrapper (W2), script reach to an anonymous element
   through `parentNode`, and `:empty` after a style pass. All are static readings until BX-0 executes them.
2. **Corrections to recorded claims** (§1.4): the ruling's per-file counts, PM 1393 (1)'s file list, PM 1385's "two
   marker writer sites", and the slot's line numbers.
3. **`dependency-order.md` §4**, the row "通常の parent / shadow host / flat tree の 3 つの関係と、P2 が持つ
   projection": add the box parent as a fourth relation decided once (the architect's file).
4. **One line in L1's reader-projection plan** per §5.1, mirroring PM 1393 condition (2).

## §8. Open questions for the PM

**OQ-1. Who owns the position of generated content in the rendering traversal once BX-3 lands?**

- Reading (i): P2 slice C derives "forward / inverse flat topology including generated content" from DOM-linked
  pseudo nodes as written, and BX-3 re-homes it afterwards.
- Reading (ii): pseudo positions are a box rule. P2's projection covers elements and text; BX-3 supplies before /
  after. P2 slice C's wording is narrowed, or BX-3 lands first.
- Precedents for (i): P2 umbrella rev 4 §3 row "CSS PSEUDO 4 §4.1 … composed walk and paint" and §4 slice C
  ("including generated content"), ratified; plan #832 §4 "Generated pseudo links" (ratified interim, not
  overturned).
- Precedents for (ii): ruling r1 "影響" ("plan #832 の「Generated pseudo links」の扱いは program が来た時に吸収する対象として slot に 1 行"); second opinion §2 ("先に
  P2 の projection から順序と由来を受け、その上で box の省略・生成・fixup を適用する"); PM 1385 (the marker's writer
  belongs to this program).
- Where the lenses split: One issue, one way and ECS-native first select (ii) (one owner of pseudo position). (ii)
  changes the wording of a ratified umbrella slice, which this draft may not do. Kept: (i) keeps P2's umbrella
  intact and costs one re-homing; (ii) keeps a single owner and costs a P2 umbrella revision through the architect.

**OQ-2. Where do `BoxRelation` and its typed operations live?**

- Reading (a): in `elidex-ecs`, with every existing component.
- Reading (b): in a rendering-owned crate below `elidex-style`.
- Precedents for (a): `AnonymousTableMarker`, `PseudoElementMarker`, `ListItemMarker`, `InlineFlow` are rendering
  components defined in `elidex-ecs`; PM 1385 keeps ShadowRoot's writes behind typed ECS operations; L1's projection
  components are private ECS components.
- Precedents for (b): ruling r1's Layering line (the DOM layer does not hold rendering knowledge); PM 1383's
  ownership line (rendering owns the box-tree representation); PM 1356 (domain boundaries).
- Where the lenses split: "reuse the existing abstraction" selects (a); Layering and the ownership line select (b).
  Kept: (a) keeps one component home and puts rendering's writer inside DOM / ECS's crate; (b) keeps ownership and
  write capability aligned and adds a crate. A fact is missing (§9, scout question 1).

**OQ-3. The public mapping from generated or anonymous boxes to DOM targets and boundaries.** The ruling gives the
meaning to DOM / ECS. §6 C-hit states the smallest contract this draft could derive (originating element; nearest
author element). Caret and selection boundaries for a point inside generated text have no rule here.

- Reading (a): L3 specifies the rule per reader before BX-2's memo is written.
- Reading (b): BX-2 lands the target query only, and the caret / selection rule is specified with BX-3.
- Precedents: second opinion §2 ("reader ごとに検証する … 生成 glyph に同じ長さの DOM Text があると仮定してはならない");
  ruling's ownership addition (rendering does not decide the public event target alone). No recorded precedent
  selects (a) or (b).

**OQ-4. Assignment and order.** BX-3 and BX-4 are independent. Which lane implements each (Layout or L1), and which
goes first, is the PM's. Technical inputs: BX-4 retires the larger L1 boundary and the older slot; BX-3 retires five
compensations inside ECS and DOM API.

## §9. Not verified in this draft

- Nothing was executed. §1.5 and proposal 1 are call-path readings at `ffd3c0c7`.
- The MutationObserver record path was not traced; the claim rests on the dispatcher's consumer list containing no
  MutationObserver arm.
- F-4's handler UA defaults: no memo on `main` was found under that name, and no edge appears in the inputs read.
- The tree-model slice names (`ta`, `tc`, `tidx`) are taken from `dependency-order.md` v7, not from the tree-model
  umbrella's own table.
- `.claude/tools/plan-memo-umbrella-check.py` recognises four table schemas of another memo family; a memo without
  them exits 2, which means unscanned, not clean.

Facts for a scout (questions, not assumptions):

1. Which crates can `elidex-style`, the layout crates, `elidex-render`, the hit-test code and `elidex-a11y` all
   depend on, other than `elidex-ecs` and `elidex-plugin`? (OQ-2.)
2. Every production world query that enumerates by `TagType`, `TextContent`, `NodeKind` or bare `Entity`, with the
   component set it requires. (BX-1's population.)
3. What entity the hit test returns for a point on pseudo text and on an anonymous table box today, and how
   `content/event_handlers.rs` turns it into an event target. (OQ-3; `hit_test.rs:193` reads `get_parent`.)
4. Whether the accessibility tree builder walks DOM children or composed children, and whether it names generated
   text. (BX-2's reader list.)
5. Every production caller of `composed_children`, `composed_children_flat`, `compatibility_children`,
   `flatten_contents` and `ComposedTraversal::children` in rendering crates, with the counting rule of §1. (BX-2's
   cutover population; L1's plan cites 16 flat-helper sites from #850.)
6. Whether a style pass over an element with `::before` advances the version that
   `content/event_loop.rs` compares for redraw, and what the next tick does. (§1.5, hypothesis.)
