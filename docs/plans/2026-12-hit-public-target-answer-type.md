# The public answer of a box: public target and DOM boundary

Contract note for BX-2 of `docs/plans/2026-12-render-constructs-out-of-dom-tree.md`. Owner: L3 (meaning); Layout
(lookup and code). Read at `9092af773`. It fixes the types only. The rules for a point on generated text come with BX-3's memo.

## 1. The decision

**What it promises, by slice.** In BX-2 every member is `Principal`, also the marked Text of a pseudo-element and a table
wrapper. The wrapped entity can therefore still be one of those, exactly as a hit returns it today, and the type's doc
must not promise an author node yet. BX-3 removes the first case and BX-4 the second. Only then does the doc say "an author DOM node,
never a render-only entity".

Two types. `PublicTarget` (NEW) lands with BX-2 in `elidex-box-tree` (NEW), beside `BoxProvenance`:

```rust
/// The entity that a hit on a box is reported for, as `BoxProvenance` maps it.
pub struct PublicTarget(Entity);            // private field, no public constructor
impl PublicTarget { pub fn entity(self) -> Entity }

impl BoxTree<'_> {
    /// `None` when `member` is not a member of this view.
    pub fn public_target(&self, member: Entity) -> Option<PublicTarget>;
}
```

`PublicBoundary` (NEW) has its shape fixed here and lands with its first producer, in BX-3 (or BX-4, if that one needs it first):

```rust
/// Where a point on a box lies in the DOM.
pub enum PublicBoundary {
    At { node: Entity, offset: usize },    // a DOM boundary point
    NoBoundary,                            // the box has no counterpart in the DOM at that point
}
```

Its crate is BX-3's memo's choice. Its readers (caret, selection, Range) may be DOM crates, and BX-2 forbids those to
depend on `elidex-box-tree`.

**The name.** This is the node a hit is reported for. It is not `event.target`, which dispatch sets and may retarget at a shadow root,
and not the DOM interface `EventTarget` (DOM §2.7).

| Provenance of the box | Public target | From |
|---|---|---|
| `Principal` | the box's own entity | BX-2 |
| `Pseudo` | its originating element | BX-3 |
| `PseudoBoxes`, `Anonymous` | follow the box parent up to the first `Principal` or `Pseudo`, then that row | BX-3, BX-4 |

The last row ends, because the rendering root is `Principal`. An anonymous box inside a generated box therefore maps to
the originating element.

**Why two types and not one with two fields.** BX-2 has no rule for the boundary. A result that carried one would have to
say `NoBoundary` for ordinary text, which is false.

**Why an enum and not `Option`.** "No boundary" is an answer. "Not a member" and "no valid view" are not, and
`Option` is already how the view says those.

`offset` is a boundary point's offset (DOM §5.2): UTF-16 code units in a Text, a child index elsewhere.

## 2. How the shell receives it

`HitTestResult` stays in `elidex-layout` and changes its one field:

```rust
pub struct HitTestResult { pub target: PublicTarget }   // was: pub entity: Entity
```

- **No new dependency edge.** `elidex-shell` already depends on `elidex-layout` and names `HitTestResult` today. It reads
  `hit.target.entity()` and never names `PublicTarget`, so it needs neither an edge to `elidex-box-tree` nor a re-export,
  and BX-2's cell W1 ("no other crate re-exports it") holds.
- **Where the mapping runs.** Inside `hit_test_with_scroll`, after the walk, once. That is where the result leaves
  rendering. The walk keeps the raw entity in a private type. The type ensures it: both public entries of
  `elidex-layout`, `hit_test` and `hit_test_with_scroll`, return `HitTestResult`, whose field only the mapping can fill. A
  new caller gets the same guarantee. Done in the shell instead, `elidex-layout` would still hand out raw entities, and
  the shell would need the edge. The umbrella's wording "applied once at `PipelineResult::hit_test`" becomes "applied
  once in `hit_test_with_scroll`, which `PipelineResult::hit_test` calls".
- **What the type holds.** A consumer cannot be handed an entity that skipped the mapping, because nothing outside
  `elidex-box-tree` can make an `PublicTarget`. What the mapping guarantees grows by slice (§1). It does not promise that the node is an element (a Text is `Principal`), nor that it is
  alive after script has run. Consumers read the entity at once and keep their own `contains` checks.

## 3. Consumers that change

Production callers of `PipelineResult::hit_test` (`crates/shell/elidex-shell/src/`), from
`git grep -nE 'hit_test\(' 9092af773 -- crates/shell`:

| Site | Uses the entity for |
|---|---|
| `app/events.rs:34` (`hit.entity` at :40) | focus, mouse events, link lookup |
| `app/inline.rs:114` (:118) | hover chain |
| `content/event_handlers.rs:39` (:42) | iframe routing, focus, mouse events, form controls, labels, links |
| `content/event_handlers.rs:219` (:223) | hover chain |
| `content/event_handlers.rs:852` (:857, :863) | focus and mouse events inside an in-process iframe |
| `content/iframe/thread.rs:185` (:193, :196) | the same in an out-of-process iframe |
| `content/scroll.rs:34` (:36) | the scroll container lookup |

Each changes only where it reads the entity. What follows keeps taking an `Entity`: focus, hover, links and scrolling
are also reached from paths that have no hit.

Tests: `animation/primitive_pairing_tests.rs:34` in the shell, the unit tests in `elidex-layout`'s `hit_test.rs` (they build
`HitTestResult { entity }`, and compare `target.entity()` instead), and `elidex-render`'s `builder/tests/basic.rs`.

## 4. Cells

| # | Check | Expected | When |
|---|---|---|---|
| P1 | every hit fixture of BX-2, entity before and after | equal | BX-2 |
| P2 | building an `PublicTarget` outside `elidex-box-tree` | does not compile | BX-2 |
| P3 | `public_target` of an entity that is not a member | `None` | BX-2 |
| P4 | a point in generated text; in an anonymous cell's padding; in an anonymous box inside a generated box | the originating element; the nearest author element; the originating element | BX-3, BX-4 (the umbrella's C-hit) |

Mutant for P1: return the box parent for `Principal`.

## 5. Principles

| Principle | What it selects |
|---|---|
| Design first | a constructor only the provenance query can call, over a rule that consumers must check |
| ECS-native | the answer is a query over `BoxProvenance`; nothing is stored, and no table maps boxes to targets |
| One issue, one way | one mapping, in the function that ends the hit test |
| Layering | `elidex-box-tree` knows provenance, `elidex-layout` the walk, the shell only the result |

CSSOM View 1 §5 returns "the associated element" of a box that is a hit target and does not define the term, so the mapping
is decided by these principles and not by a quotation.

## 6. Not decided here

- Boundary, caret and selection rules on generated text: L3, in BX-3's memo.
- Whether an ordinary Text ever has a `LayoutBox` of its own and so is hit today. I did not settle it. BX-2 keeps today's
  answer either way (P1).
- A shared type for the `(node, offset)` pairs in `elidex-dom-api`'s Range code. `PublicBoundary` does not replace them.
