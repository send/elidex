# BX-1: one document root, marked by a component

- Draft 4, 2026-12-23 (accepted as draft 3, PM 2018; the additions of §1.1, PM 2746). Owner: L3; Layout reviews. Base: `d1692a60f`; code cites were read there, except in §1.1.
- Parent: `2026-12-render-constructs-out-of-dom-tree.md` (the umbrella), §5 row BX-1, §5 "Routed" (c), cells C-roots and
  C-hit-stale, §7 "Positive definition".
- Waits for BX-0. Lands before the first box-only entity exists, and before VM P4's last unbind step.

## §0. What this decides

Which entity do style, layout, paint and the hit test start from? Today there are three answers:

| Reader | Starts from |
|---|---|
| style walk, generated content, root overflow: `find_roots` (`elidex-style/src/walk.rs:82`) | `EcsDom::document_root()`; without one, every parentless entity |
| layout (`elidex-layout/src/layout/mod.rs:450`), paint (`elidex-render/src/builder/mod.rs:182`), hit test (`elidex-layout/src/hit_test.rs:86`) | `EcsDom::root_entities()`: every parentless entity except a `DocumentFragment` and the inert template document |
| viewport fonts, page setup, flat-tree membership, iframe activation | `EcsDom::document_root()` |

After BX-1 there is one: `EcsDom::document_root()`.

| # | Decision |
|---|---|
| D1 | The component is `DocumentRoot` (NEW), a private unit marker in `elidex-ecs`. `create_document_root` writes it and nothing else does. |
| D2 | It is the only store of the fact. The field `EcsDom::document_root` (`dom/mod.rs:85`) goes away, and the accessor of the same name becomes the query. |
| D3 | `root_entities` and the three `find_roots` are deleted. Their readers call `document_root()`. |
| D4 | No new node predicate is added. `is_element`, `node_kind` and `NodeKind::is_node` stay the classifier. §4 says why none is needed. |
| D5 | `query_by_tag` has test callers only, so it moves behind `cfg(any(test, feature = "fixtures"))`. |

## §1. Census

Rule: `git grep` at `d1692a60f` over `crates/`, then each hit in a file that is not a test module was read, and hits inside
`#[cfg(test)]` modules were dropped by reading.

**Readers of `root_entities`**: 3 production functions (`git grep -n 'root_entities()'`): the layout and paint `find_roots` and
`hit_test_with_scroll`. Those two `find_roots` are called from `layout/mod.rs:272`, `:442`, `builder/mod.rs:163` and
`builder/paged.rs:70`, `:136`, `:243`.

**Readers of style's `find_roots`**: 3 (`generated_content.rs:47`, `lib.rs:387`, `walk.rs:553`).

**Readers of `document_root()`**: `dom/iframe_connection.rs:17`, `dom/slot/mod.rs:313`, `elidex-style/src/lib.rs:400`, `page.rs:225`,
`walk.rs:83`, `walk.rs:265`.

**Creators of a Document**

| Creator | Parentless with children? | A root today | After BX-1 |
|---|---|---|---|
| `create_document_root`: both parsers, worker and service-worker threads | yes | yes | **yes** |
| `parse_into_inert_document` (`elidex-form/src/inert_document.rs:123`): `DOMParser` is its only caller (elidex has no `createHTMLDocument`) | yes | visited by layout, paint and the hit test, but nothing is drawn (below) | no |
| `clone_subtree` of a Document (`dom/tree_clone.rs`) | yes | the same | no |
| `begin_detached_fragment` (`dom/tree/teardown.rs:366`) | yes, until the parse ends | no pass runs meanwhile (read) | no |
| the inert template document (`dom/template_owner.rs:112`) | if a script appends | no (excluded by name) | no |

**Why a parsed or cloned Document is not drawn today.** By accident, not by a rule. Style starts from `document_root()`, so no element of such a Document gets
a `ComputedStyle`. Layout starts at the Document, and `collect_inline_items_inner` (`elidex-layout-block/src/inline/collect.rs`) passes over a child that has
neither a `ComputedStyle` nor a `TextContent`. So `<html>` is dropped with everything under it, and paint and the hit test find no box. Run: no box in that Document,
and display list and hits equal to the control's, for both rows (§6 R2, R3).

The accident does not cover an element that already has a style and a box. If a script moves one from the page into a parsed Document, all three passes still
reach it (read, not run: R2b). A removed element is the same defect, and that one was run (R1). BX-1 makes it a rule: only the marked Document is visited.

**Two Documents in one World.** Only a unit test replaces the rendered Document in a live World. A navigation builds a new pipeline with its own World
(`document_activation.rs`), and so does an iframe. `PipelineResult::document` keeps the ID its pipeline was built with, and stylesheets and animations are collected from it. If a later change
replaces the root in place, that field has to follow it. BX-1 states the contract of the ECS only.

**Readers that ask something else**, and keep their own answer: the accessibility tree (a given Document's composed children), selector matching of `:root`, the tree
walkers and event paths (connection), focus and animation (membership of a given Document), the VM's bound document.

**Entities outside the tree**: Window, Worker and OffscreenCanvas entities have no parent, so `root_entities` returns them
today. The walks find no child, style or box on them, so they cost a visit and nothing else. VM P4's World entity (C1) would join them.

**Style with no Document**: every production caller of the style entry gets its DOM from a parser, and both parsers call
`create_document_root` (`elidex-html-parser/src/convert.rs:20`, `elidex-html-parser-strict/src/tree_builder/mod.rs:132`); the WPT
harness too (`elidex-wpt/src/harness.rs:38`). Worker DOMs are never styled. So the fallback of style's `find_roots` serves tests only.

**Enumerations of the whole World in DOM code**: all the others select by a component (§4).

### §1.1 What changed on main before the code (read at `978424cb5`)

- The readers of `root_entities` and of style's `find_roots` are the same functions.
- `document_root()` has more readers. Paint's canvas background and layout's `principal_writing_mode` ask once per pass. Seven places in layout ask
  "is this box the rendered Document" for each box they visit (`block/mod.rs`, `positioned/layout.rs` three times, `layout/fixup_walk.rs` twice,
  `dispatch_layout_child`). With a query behind the accessor each of them would search the archetypes, so they ask `is_document_root(entity)`, which
  reads the marker on that one entity (§5).
- `fixup_before_layout` starts from the root as layout does, so its branches for a root that is an element go with those of `layout_root`.
- `layout_tree` writes `ScreenViewport` on the Document, and the positioned descendants of the initial containing block are laid out last. Both stay.
- BX-1 closes `#11-find-roots-css-root-predicate`, whose defect is named change 1 of §5.

## §2. Coupled invariants

- **I1 One.** At most one entity carries `DocumentRoot`. Its writer keeps this: `create_document_root` removes the old marker before it inserts the new one.
- **I2 Alive.** The root is a live entity or there is none. Today the field keeps the ID of a destroyed root.
- **I3 Positive.** An entity is the root because it carries the marker, never because something else is absent.
- **I4 One answer.** Every pass of one frame starts from the same entity.
- **I5 Choice elsewhere.** Which Document has a browsing context stays with `#11-browsing-context-state-ecs-components`.

| Pair | Intersection |
|---|---|
| I1 × I2 | Destroying the root removes the marker with the entity. Nothing has to clear a field, and a later `create_document_root` starts clean. |
| I1 × I5 | A second `create_document_root` moves the marker, so the last one created is the root, as the field behaves today. BX-2's stamp comparison relies on this (its cell S1b (a)). That slot replaces the writer, not the readers. |
| I1 × I4 | One marker gives one start. With two, the `debug_assert!` fails in the first pass that asks. |
| I2 × I5 | Destroying the rendered Document leaves no root. It does not choose another Document. |
| I3 × I5 | The marker says "rendered", `NavigableDocument` says "has a navigable". Neither is read for the other. |
| I4 × I5 | A change of the rendered Document happens between frames, so no frame sees two. |
| I1 × I3 | `clone_subtree` copies named components (`dom/tree_clone.rs`), and the marker is not one of them. A cell pins it, because a copied marker would break both. |
| I2 × I4 | With no root, every pass visits nothing. Today style would fall back and the others would not. |
| I3 × I4 | No "except X" list exists that one pass could have and another lack. |
| I2 × X32 | The cached-collection stamp asks "is the root alive and still `document_root()`". With I2 the second half implies the first. Its text needs no change. |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Display 3 §2.8 The Root Element's Principal Box | root element | blockified, and establishes an independent formatting context | none: which Document is rendered is the engine's choice, and this text governs its document element after that | ✓ | yes |
| WHATWG DOM §4.2.1 Document tree | document element | an element child, or none | R8 (no children), R8b (a comment only) | ✓ | yes |
| WHATWG HTML §8.5.1 The DOMParser interface | a Document from `parseFromString` | has no browsing context, so it is not rendered | R2 | ✓ | yes |
| WHATWG HTML §4.12.3 The template element | inert template document | has no browsing context | R4 | ✓ | yes |
| WHATWG DOM §4.4 Interface Node | clone a node | a Document copy | R3 | ✓ | yes |

**Breadth**: K=3, M=5. Two PRs (§5).

### §3.1 User-input touch audit

Script can create any number of parentless subtrees and Documents. None can carry the marker: the component is private to
`elidex-ecs`, and no script path calls `create_document_root`.

## §4. Why no new node predicate

The umbrella's contract is that a DOM enumeration never returns a box-only entity. The census
(`git grep -nP 'query(_mut)?::<' -- crates`, test files dropped by name) has two enumerations that select by no component at all:
`root_entities` and the fallback in style. BX-1 deletes both. Every other one names a component.

From BX-2 on, the contract rests on the writer: **a box-only entity carries only the components of a closed set**, the box crate's own types and
the output of rendering. The set is written once, beside the box crate's one function that creates such an entity, and R9 compares the
entity's component types with it (`hecs::EntityRef::component_types`). The rule does not list what DOM readers select by. Such a list would
need an edit for each new reader, which is the defect of `root_entities`.

- R9 applies to that one function, not to each slice that calls it.
- Types do not stop other code from inserting a node component later. Receiver: `#11-ecs-component-write-capability`.
- An `is_node(entity)` helper would have no reader today, and is not added.

Left alone, with the reason:

- `invalidate_world_projections` (`dom/slot/evidence.rs:35`) visits every entity. It removes projection caches, and an entity without them is unaffected.
- `ComputedStyle` and `LayoutBox` queries (`animation.rs`, `content/scroll.rs`, `loader.rs`) are rendering readers. They are in BX-2's population. The question there is whether a reader hands the entity it gets to the DOM side, such as an event dispatch.
- `get_parent(entity).is_none()` as "is this the root" in five layout crates (block, flex, grid, multicol, table), in
  `builder/walk.rs:233` and in `elidex-layout/src/hit_test.rs:192`. This is "is box root", a question of BX-2's single entry. After BX-1 the only parentless entity
  a pass starts from is the Document. BX-2 takes all seven (its §6).

## §5. The change

```rust
/// Marks the Document that is rendered. Written by `create_document_root` only.
struct DocumentRoot;

pub fn document_root(&self) -> Option<Entity>;   // the entity carrying the marker
pub fn is_document_root(&self, entity: Entity) -> bool;   // whether this one carries it
```

- **Two markers.** Only a bug in `create_document_root` can produce them. `document_root()` then fails a `debug_assert!`; a release build returns the first one the query yields.
- **Cost.** A query looks through the archetypes, where the field was one load. Counted by reading: the style entry asks four times, print style twice more, layout and paint once each, paged paint
  once for each page that is not blank, the hit test once per call. The entry that already has the root passes it on: style's four become one, and paged paint asks once.
  `in_document_flat_tree` is asked for each property read of a `getComputedStyle` object, so N elements with M properties ask N × M times. It stops needing the root up front: it follows the flat
  parents as now, and at the end of the path reads the marker on the last entity. No result is kept between two property reads. `activate_iframe_containers` and the seven places of §1.1 read the marker on the one
  entity they have. A cached field is not put back.
- **Layout.** `layout_tree` lays out the root if there is one. The filter "styled or has children" goes: a Document has no
  `ComputedStyle`, and with no children it lays out nothing.
- **Printing.** It has two entries: `layout_paged`, and `build_paged_display_lists_interleaved`, which the shell's print function calls and which does not go through the first. Both
  ask one function in `elidex-layout` for the Document to print: the root if it has a child of any kind, otherwise none, which gives no page. Today both filter this way, each with its own `find_roots`. Without
  the rule an empty Document would give one page, because the fragmentation loop always pushes its first outcome. `build_paged_display_lists` takes its pages from the caller, so for an
  empty Document it paints the margin boxes of the pages it is given and no content.
- **Dead branches.** `layout_root`'s branches for a root with a `ComputedStyle`, and `find_html_entity`'s "the root itself is `<html>`", serve roots that are elements.
  Both go.
- **Style.** Generated content resolves one tree with one counter state.

**Named changes of behaviour**

1. A removed element is no longer laid out, painted or hit (umbrella, N5-3 and C-hit-stale).
2. Its old `LayoutBox` stays, as today, but its values differ. Today the next layout lays the removed element out again, against the viewport. After BX-1 nothing updates it, so it keeps the
   position and width it had when connected. Both are wrong: without a box, `offsetWidth` and the client rectangles are zero (CSSOM View §7 and §6). The readers are those two, and the resize and
   intersection observers, which can notify differently. The scroll extent is not one of them: it is a fact about the page that is shown, and a stale edge would leave the page scrolled past its end. It is
   computed from the document root's flat tree (below). Receiver: `#11-layout-box-retained-after-display-none` (umbrella). No test pins the old values.
3. Not in the umbrella: an element moved from the page into another Document is no longer painted or hit. Documents from `DOMParser` and `cloneNode` look the same as before; they are just no longer visited.
4. Printing with an empty rendered Document gives no page even if another parentless tree exists. Today that other tree is printed.
5. Fixtures that style, lay out, paint or hit a tree with no Document build one.

**The scroll extent follows the rule too.** `content/scroll.rs` took the greatest edge over every `LayoutBox` in the World. That was right only because layout moved a removed element's box to the origin at each pass. Now it is one
walk of the document root's flat tree, which stops at `display: none` as paint does. Two old errors go with it: boxes kept inside an element that is no longer displayed, or that is no longer slotted, stretched the page.

Not checked here: absolutely positioned and fixed boxes inside a shadow tree. Layout does not collect the absolute ones (`#11-layout-physical-children-in-shadow-hosts`), and the fixed ones were not run, so the shadow and slot cells of R1d use boxes in the flow.

Every production query over the World that reads a box or a style (searched as typed queries across line breaks at `da3181411`, 78 queries in all, with the one below as the positive control):

| Site | What it reads | Verdict |
|---|---|---|
| `content/scroll.rs`, the extent | every box, one maximum | changed here |
| `animation.rs`, `record_rendered_targets` | every style | stays: it looks for the elements that the walk from the document did **not** reach, to mark them |
| `animation.rs`, `capture_before_change` | every style | stays: one snapshot per element, of elements that the mark above does not exclude; nothing is summed |
| `animation.rs`, the start of animations | every `AnimStyle` | stays, for the same reason |
| `elidex-navigation`, `fetch_background_images` | every style | stays: one component per element, and only a test calls it |

**Two PRs.**

1. **Tests only.** 80 unit tests call a pass on a DOM with no Document: 50 in `elidex-layout`, 16 in `elidex-style`, 14 in `elidex-render` (run: every pass made to
   panic without a Document, over the 8 crates that depend on style, layout, render or shell; the other 5 have none). They are of three kinds, and the PR counts each:
   - **No Document is the subject**: `empty_dom_returns_none`, `empty_dom_empty_display_list`, and the second half of `a_zero_write_paged_early_return_leaves_the_phase_alone`, which checks that a print attempt
     without a root does not demote the published screen pass. They stay as they are, and the panic run lists exactly them. `counters_independent_across_roots` tests the fallback itself; BX-1 removes it with the fallback.
   - **The tree is only input**: it is built under `create_document_root`. No expected value changes.
   - **A Document changes the subject**: for example `new_paged_run_starts_at_first_child_after_style_change`, where the three children are the direct children of the fragmented box. One level more can turn three pages into one.
     Such a test keeps its subject by calling the function one level lower on the same box (`layout_fragmented`, `dispatch_layout_child`), and a second test covers the same content under a real Document. If that
     second test shows a wrong result, it is a defect of today's engine with a real page, and goes to the PM as one.

   A test whose value changes is never fixed by changing the expectation. Done when every one of the 80 is in one of the three kinds by name, the panic run lists the first kind only, and no expected value changed.
   Landed as #1064. Ten tests added to `main` since then had no Document either (nine in `intrinsic_pr1.rs`, one in the render crate's `paged.rs`). They are of the second kind and BX-1 builds them one.
2. **BX-1**: the marker, the accessor, the deletions and the cells of §6.

**VM P4.** C1 lands after BX-1 (PM 1982) and needs no change to any root enumeration. R5 pins that.

## §6. Cells

| # | Fixture | Expected | Today |
|---|---|---|---|
| R1a | render; remove an element that has a box; hit its old place with no pass in between | not returned | read: fails |
| R1b | the same, then the shell's whole re-render (style, layout, paint); the element has a sibling below it that moves up | the display list equals the control's that never had the element; a hit at the sibling's new place returns the sibling | **run without the sibling, paint only: fails** |
| R1c | after R1b | the removed element has no `LayoutBox`, the geometry seam has no fragment for it, the scroll extent equals the control's | no fragment and an equal scroll extent now; the `LayoutBox` part passes once `#11-layout-box-retained-after-display-none` lands (PM 1561), so the cell stays ignored and does not pin today's values |
| R1d | two `div`s of 600 px; scroll to the end; remove the second; render | `scrollY` is 0. Boxes that are absolute or fixed (outside a shadow tree), in the flow of a shadow tree, or slotted still count; those inside `display: none` or no longer slotted don't | passes for the removal, by accident; the last two fail |
| R2 | a page that keeps `new DOMParser().parseFromString('<p>x</p>', 'text/html')`; render; hit the top of the viewport | no `LayoutBox` in that Document; display list and hit equal the control's | **run: passes**; a guard, not a proof that the Document is not visited (R5 is) |
| R2b-1 | replace the `<html>` of a parsed Document by a styled element with a box from the page (a second element child would be refused, DOM §4.2.3). Check first that the move succeeded: parent, node document. Hit its old place at once; then re-render; hit its old and its new place | never returned, never painted. Its `LayoutBox` is not rewritten | read: fails. Layout reaches it and gives it a new position, so a miss at the old place alone proves nothing |
| R2b-2 | append such an element to the `<body>` of a parsed Document; the same steps | the same | read: fails for another reason. Layout stops at the unstyled `<html>`, but paint and hit test go through elements without a box and find it at its old place |
| R3 | R2 with `document.cloneNode(true)` | the same | **run: passes**; a guard |
| R4 | `template.content.ownerDocument.append(div)` | as R2 | read: passes |
| R5 | the rendered Document next to decoys that would show if visited: an unmarked Document with a styled child, a styled detached element, each with `::before` and a counter; plus a Window, a Worker, an OffscreenCanvas and an entity with one private component | after each pass on its own: style gives the decoys no `ComputedStyle`; generated content none; layout no `LayoutBox`; paint no item in their colour when they are given a box; the hit test returns none of them at a point only they cover; the overflow of a decoy `<html>` does not reach the viewport | read: style passes, layout, paint and hit test fail |
| R6 | `clone_subtree` and `clone_node_shallow` of the root | the copy has no marker; `document_root()` is unchanged | — |
| R7 | destroy the root; then create another | `None`; then the new one | read: fails, the field keeps the old ID |
| R7b | create a second root while the first is alive | one marker, on the second; the first has none; every entry starts from the second | read: passes for the field's readers, fails for layout, paint and hit test |
| R8 | no marker in the World, but the decoys of R5 with box and colour | each of style, generated content, overflow, layout, paint and hit test leaves them as they were. An empty World is not enough: the old fallback finds nothing there either | **run: fails** (the tests of §5) |
| R8b | both print entries, with a positive page area: no marker; a marked Document without children; with a comment only; with content of several pages next to an unmarked Document with content | no page; no page; one blank page, as today; the pages of the marked one only | read: passes, fails if an unmarked tree exists, passes, fails if the unmarked one comes first |
| R9 | an entity made by the box crate's creating function | its component types are within the closed set of §4 | written with that function (BX-2 or the first slice that creates one) |
| R10 | the wrappers of table fixup, over renders and a change of the runs (BX-0's `bx1::c_roots_pool`) | `document_root()` is the same entity before and after. Since BF-1 fixup leaves no parentless wrapper, so the case that asked for one is gone | C-roots, BX-1 part |

**Mutants**: copy the marker in the clone → R6. Leave the old marker when a second root is created → R7b. Put the parentless scan back in one of layout, paint or hit test → R5, its part for that pass. Put style's fallback back
in the walk, in generated content or in the overflow lookup → R8, one part each. Drop the empty rule in one print entry → R8b. Clean up the removed element's box only in paint → R1a. Take the extent from every box in the World → R1d.

## §7. Alternatives rejected

| Alternative | Rejected by |
|---|---|
| Keep `root_entities`, add names to its exclusions | I3. Each new kind of Document is a root until someone remembers it. `DOMParser` documents are one today, and only a missing style hides it. |
| Keep the field and add the marker beside it | One issue, one way: two stores of one fact, and the field breaks I2. |
| Keep the field and no marker | ECS-native first: a fact about one entity is a component on it. The umbrella asks for one, and I2 would need clearing code in the destroy path. |
| Use `NavigableDocument` (`dom/iframe_connection.rs`) | It is installed after the parse, when the navigable is activated, and means "has a navigable". That is I5's fact, and layout can run before it. |
| Select by `NodeKind::Document` | It returns every Document. |
| Keep a `Vec` of roots | No pass has a use for the second one, and a loop over one element invites it back. |

## §8. Text for the umbrella

For Layout's next revision:

- Row BX-1 and C-roots: "`root_entities()`" becomes "`document_root()`". The equality before and after a render is of that one entity and of the node count.
- Row BX-1: "adds the node predicate" becomes "shows that every DOM enumeration already selects by a node component, and states the closed set for box-only entities (R9)".
- §4, row "Is a DOM node": keeps the property and drops the means: "a DOM enumeration never returns a box-only entity. Enumerations select by component; box-only entities carry only the closed set (BX-1 §4)".
- C-hit-stale: the removed element is not reached because the hit test starts from `document_root()`.
- §5 "Routed" (c): "BX-1 only marks it as a root" stays true. The mark is also where the accessor reads it.
- A new line for named change 3.
- BX-2's population: the seven parentless checks of §4, which BX-2 already lists.

## §9. Results

Run on 2026-12-23 on the code of this PR with `main` at `c350b1ffc`:

- The tests of the 16 crates named in the push check pass, among them the cells of §6 and BX-0's `bx1::c_hit_stale_removed` and `bx1::c_roots_display`.
- Every pass made to panic without a Document, over style, layout and render: the three tests of the first kind in §5 and the six new tests that have no Document on purpose. No other test runs a pass without one.
- Each mutant fails at least one test: the marker copied by the deep and by the shallow clone; the old marker left on a second root; the parentless scan put back in layout, in the hit test, in paint and in paged paint; style's
  fallback put back in the walk, in generated content and in the overflow lookup; the empty rule of the print entries dropped; the extent taken from every box again. The scan mutants are the old behaviour, so they stand for the red run before the change.

Not run, only read:

- Fixed boxes inside a shadow tree, for the scroll extent (§5).
- R9. It comes with the first function that creates a box-only entity.
- That no pass runs while `begin_detached_fragment` is open.
- That every production caller of the style entry has a Document. `elidex-shell`'s tests agree with it but do not prove it.
