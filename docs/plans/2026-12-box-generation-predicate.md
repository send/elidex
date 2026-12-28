# The box-generation predicate: which subjects take part, which have a box, which draw their children

- Draft 3, 2026-12-19. Draft 1 (`fa568f801`) was REVISE with nine findings, draft 2 (`929086f05`) with seven; §11
  maps both. The two departures from the umbrella (§4.2, §6.1) are accepted: PM 1934.
- Owner: Layout. Base: `428263f9d`; code cites were read there.
- Parent: the render-constructs umbrella (`2026-12-render-constructs-out-of-dom-tree.md`), §5 "Routed", item (c).
  PM 1753 gives the text of the formula to Layout and fixes six invariants (§2). Ruling:
  `rulings/2026-12-12-box-generation-predicate-invariants-and-memo-ownership.md` r1.
- This memo takes over from routed (c): the formula, the list of callers, the list of causes, and the list of values
  box construction reads. Routed (c) keeps the six invariants, the creation rule and a pointer here.

## §0. What this decides

Today "does this generate a box?" is answered separately by each reader that tests `Display::None`,
`Display::Contents` or replacedness (`git grep -nE 'Display::(None|Contents)' -- crates` lists them). They
cannot agree by construction. After this program, one module answers, and it answers three different questions:

| Question | Meaning | Example where it differs from the next one |
|---|---|---|
| **P**, participates | it is a live style subject whose content is resolved and passed on | `p::before { content: "x"; display: contents }`: P true, B false |
| **B**, own box | it has a box of its own; for a Text, it may enter a text sequence | `<div style="display: contents">`: B false, D true |
| **D**, draws its flat-tree children | its children are generated as CSS boxes | `<iframe>`: B true, D false |

**Slices.**

| Slice | Content | Who | Waits for |
|---|---|---|---|
| PG-1 | Two style facts the predicate reads: a pair's `content: normal` computes to `none`; `display: contents` on SVG and MathML elements computes as Display 3 Appendix B says (§5) | Layout owns; any lane can write it | nothing |
| PG-2 | The module, created inside BX-2 with its first caller, box construction. It answers B and D **without** the two content-source readings (§4.2) | Layout, BX-2's PR | PG-1 for the pair question; BX-2's own predecessors |
| later callers | BX-3 (resolution, the pair's box and content, generation history), LC-1c2 (counters), the replaced-origin prerequisite (Cp), IBP (Cc, and the decision behind both) | their own memos | each its own |

PG-2 is not a separate PR. A module without a caller would be dead code, and the umbrella says each question lands
with its first caller. If LC-1c2 or the replaced-origin prerequisite lands before BX-2, that PR creates the module
from this memo instead. **PG-1 goes before the first caller that asks about a pair, whichever it is**: without it,
S(pair) would read `content: normal` as generating.

## §1. The formula

Subjects: an element E, a pair (E, kind) for `::before` / `::after`, a Text T. "Parent" is the flat-tree parent.

**Parts.** Each cause is written once, in one part.

- **M(N)**: N is in the flat tree of the document being rendered. That tree starts at the document element of
  `EcsDom::document_root()`, so M is false for any other child of that Document, for every other Document, and for a
  disconnected subtree. Its edges are the direct edges of CSS Shadow 1 §4.1: host to shadow tree, slot to assigned
  nodes or fallback.
- **S(N)**: N itself behaves as `none`. Element: its computed `display` is `none`. Pair: its computed `content` is
  `none` or its computed `display` is `none`. Text: no cause here (see "Left to later stages").
- **Cc(X)**: X's content source is not its flat-tree children.
- **Cp(X)**: X's `::before` and `::after` are suppressed.

**Questions.**

- P(E) = M(E) ∧ ¬S(E) ∧ D(parent)
- P(T) = M(T) ∧ D(parent)
- P(pair) = P(E) ∧ ¬Cp(E) ∧ ¬S(pair)
- B(N) = P(N) ∧ the computed `display` of N is not `contents`. A Text has no `display`, so B(T) = P(T).
- D(X) = X is the rendering root, or P(X) ∧ ¬Cc(X)

**Notes that stop known mistakes.**

1. A pair reads P(E), not D(E). An `img` that represents its alternative text has Cc true and Cp false, and nesting
   the pair call inside "if D(origin)" would lose its pairs.
2. `display: contents` is written in B only. If a `contents` element participates and Cc is false, D is true, so its
   children are drawn. Under a `none` ancestor it does not participate, and D is false like everyone's.
3. The rendering root is a sentinel: D is true, and it is asked neither S nor Cc, because it has no `ComputedStyle`.
4. Cc and Cp are independent. All four combinations occur (§4.2).
5. "Not visited" is not an answer. If the walk stops at a structural error, the subjects behind it have no answer in
   that pass; they are not P false, and nothing may treat them as having disappeared.

6. A walk that also visits what is under `none` (the style pass does) passes D false when it goes down there.

**Which Document is the root** is not decided here. `document_root()` returns the one `create_document_root`
registered, until `#11-browsing-context-state-ecs-components` changes the choice inside that accessor. BX-1's
component marks a Document as a root and does not choose among several.

**Where a new cause goes.** Each is added once, where its meaning fits: N itself behaves as `none` → S, for its kind of
subject; N is not in the flat tree → M; the content source is not the children, or the pairs are suppressed → IBP's
decision. A cause that fits none of these (it needs another ancestor relation, acts on part of a subject, or removes
only the own box) is not forced into a part. It is a change to this memo, and goes back to a ruling only if it changes
an invariant or a contract with another area.

**Left to later stages** (invariant 3). These are not inputs and the module does not answer them:

| Fact | Who answers |
|---|---|
| The final members after table fixup; "did this pass derive a box?" (the key of `#11-layout-box-retained-after-display-none`) | box construction's result |
| Whether a candidate Text ends in a text sequence: empty text (Display 3 §1), white space only in a flex container (Flexbox 1 §4) or a grid container (Grid 2 §6) | text-sequence assembly |
| Continue, replace or disappear for a style target | the style pass, with P as one input (BX-3) |
| The top layer | `#11-dialog-top-layer`; its program goes back to a ruling |
| `content-visibility` skipping | `#11-content-visibility-skip-contents` |

## §2. Coupled invariants

| # | Invariant (PM 1753) | Where it is held |
|---|---|---|
| I1 | One module of pure functions over one settled input; nothing stored or carried across passes | §4.1: functions take values and return values |
| I2 | One fact, one definition; a caller asks the question it needs and does not test `display`, replacedness or the flat tree itself | §4.1 types; §6 list |
| I3 | Eligibility at the generation stage only | §1 "Left to later stages" |
| I4 | Replacedness and the content source have one home, IBP, with two readings | §4.2: neither reading enters the module before it has a source that is right for its caller |
| I5 | The ground is the specifications; where they leave a case open, this memo records the choice as rung 2 | §3, §7 |
| I6 | The rendering root is the sentinel | §4.1 `DrawsChildren::root` (NEW), built from `document_root()` only |

Intersections that decide the shape:

- **I1 × I2.** D depends on every ancestor. Recomputing it per call would be quadratic in depth, and storing it
  breaks I1. So the walker carries the parent's answer as an argument, in a type that only this module can make.
- **I1 × BX-3.** The style pass evaluates P on values before the animation sample, box construction on values after
  it (PM 1757). So the functions take the style values as arguments and do not read `ComputedStyle` from the World.
- **I1 × I6 and I2 × M.** The answer for a child comes from the parent's token, and the only token that is not
  computed is the root's, which only `document_root()` can give. So a walk that starts elsewhere (a removed subtree,
  a second Document, the inside of a suppressed fallback) cannot start. What types do not hold is the edge: a caller
  could pass the token of X to something that is not X's flat child. The one edge accessor is
  `checked_composed_children`; a flattened list (`assigned_nodes(true)`, `flatten_contents`) is not an edge, because
  it skips a slot that may be `none`. Cell G10 and review hold this.
- **I3 × I6.** With no document root, or a root with no document element, the result is an empty relation. The
  parentless scan in `elidex-style`'s `find_roots` is not a second entry: BX-1 removes it.
- **I4 × crate order.** When the two readings come, they must be readable below `elidex-style` (§4.3).
- **I4 × I2 at `button`.** Its own children are its content whatever IBP answers about replacedness, so a single
  "replaced" flag would drop the label or pass the pair.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | definitions | `none`: no boxes for it or its descendants | S(E), and D false for its children | ✓ | yes |
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | definitions | `contents`: no own box; children and pseudo-elements as normal | B | ✓ | yes |
| CSS LISTS 3 §4.5 Counters in elements that do not generate boxes | whole section | `display: none`, a pseudo-element's `content: none`; replaced descendants undefined | B, asked by LC-1c2 | ✓ | yes |
| CSS PSEUDO 4 §4.1 Generated Content Pseudo-elements: ::before and ::after | suppression | replaced originating element | Cp | ✓ | yes |
| CSS CONTENT 3 §1 Inserting and Replacing Content: the content property | computed value | `normal` on `::before` / `::after` computes to `none`; `none` inhibits the pseudo-element | PG-1 in `elidex-style`; S(pair) | ✓ | yes |
| CSS CONTENT 3 §1 Inserting and Replacing Content: the content property | `<content-replacement>` | an image makes the element replaced | not implemented; a section of IBP's decision when it is | partial | no |
| CSS DISPLAY 3 §2.8 The Root Element’s Principal Box | computed value | `contents` on the root computes to `block`; `none` stays `none` | PG-1 keeps `StyleSubject::DocumentElement` first | ✓ | yes |
| CSS SHADOW 1 §4.1 Flattening the DOM into a Flat Tree | edges | host, slot with assigned nodes, slot with fallback | the walker's edge accessor | ✓ | yes |
| CSS GRID 2 §6 Grid Items | white space | a sequence of white space only is not rendered | none: left to assembly | partial | yes |
| CSS FLEXBOX 1 §4 Flex Items | white space | a sequence of white space only is not rendered | none: left to assembly | partial | yes |

Display 3 Appendix B ("Effects of display: contents on Unusual Elements") is cited by name and not by number. It says
of itself that it is non-normative; PG-1 follows it as a rung 2 choice, as the HTML list in `element_subject` does.
Its branches are in §5. Where it meets §2.8, which is normative, §2.8 wins.

## §4. Design

### §4.1 The module

All names are NEW.

```rust
/// D of a flat-tree parent. Only this module makes one.
#[derive(Clone, Copy)]
pub struct DrawsChildren(Parent);          // private: enum Parent { Root, Draws, Hidden }

impl DrawsChildren {
    /// The rendering root (I6): `EcsDom::document_root()`, and nothing else.
    pub fn root(dom: &EcsDom) -> Option<(Entity, Self)>;
}

pub struct ElementGeneration { /* private */ }
impl ElementGeneration {
    pub fn own_box(&self) -> bool;           // B
    pub fn children(&self) -> DrawsChildren; // D, for the walker to pass down
}

pub fn element(parent: DrawsChildren, display: Display) -> ElementGeneration;
pub fn pair(origin: &ElementGeneration, content: &ContentValue, display: Display) -> PairGeneration;
pub fn text(parent: DrawsChildren) -> bool;  // P = B; false directly under the root
```

- That is what BX-2 calls. Each later question is added by its first caller, whichever PR that is: `participates` (P)
  by BX-3 or the replaced-origin prerequisite, Cp by the prerequisite or IBP, Cc by IBP.
- Evaluating an element gives all its answers at once. `pair` takes the origin's answer, so the caller cannot ask
  about a pair with the wrong ancestor state. Types do not stop a caller from making the call only when D is true;
  cell G6c does, from the moment Cc exists.
- `Root` is separate from `Draws` so that `text` can answer false for a Text directly under the Document.
- Apart from `root`, the functions take values and no World access.

### §4.2 The content source: not before it has a right answer

**Decision (PM 1934).** BX-2 adds neither Cc nor Cp. A reading that is not there yet counts as false: without Cc, D(X)
is P(X); without Cp, P(pair) is P(E) ∧ ¬S(pair). If the replaced-origin prerequisite lands first, Cp is there already
and BX-2 keeps it.

**This departs from the umbrella**, which says that a creator landing before IBP "puts Cc and Cp on that time's
replaced source as the two readings". Draft 1 did that, and the review showed two things wrong with it.

1. **It is not neutral.** Layout stops at a control only where it runs block layout on it. Everywhere else it reads
   the children today, so an answer "does not draw its children" removes content:

   | Route | Today | With component presence as the source | This memo, BX-2 |
   |---|---|---|---|
   | an inline box (the default for `output`, `meter`, `progress`, `iframe`; `display: inline` set on `textarea`, `select`, `button`, or on `img` with data) | `collect_inline_items_inner` tests no component: the Text below it is laid out as ordinary text | the text disappears and nothing replaces it, since an inline control has no box to paint | as today |
   | script-added children of an inline `input` or `img` | the same | the same | as today |
   | `::before` on an inline `button` | its text is collected | disappears through Cp | as today. If the prerequisite landed first, it is already gone, and BX-2 does not bring it back |
   | block layout of the control: `inline-block` or `block`, also when floated or absolutely positioned | `replaced_size` answers, the children are not laid out | the same | as today: the early return stays |
   | an absolutely positioned child of a control, inline or not | `collect_inner` stops at a parent with a component, so the child is not found. Its inline siblings are | the same | as today: that guard stays |
   | `display: flex`, `grid` or `table` (and their inline forms) on a control | another layout runs and lays the children out, also when the control is absolutely positioned | the children disappear | as today |

   The table is from reading the code. One measurement bears on it: BX-0's H5 (L1's branch, test `h5_replaced`, not
   landed; its fixture read for this memo, the result as L1 reports it). A `div` added by script to an `img` with no
   `src`, or to a `video`, gets a box and a fragment; added to an `input`, neither. The `img` and `video` there carry
   no component, and the `input` is `inline-block`. So H5 confirms the block-layout row and the second reason below.
   It does not cover a component-bearing control that is inline, nor an `img` with data. G11 does.

2. **It is wrong where no component exists yet.** HTML §15.4.2 makes an `img` without data replaced in some cases, a
   text in others and nothing in others; `video`, `embed` and `canvas` are replaced with no component, or before one
   appears (a canvas gets its `ImageData` at its first sync). A list of exceptions on top of component presence would
   be a second definition of replacedness, which I4 forbids.

So the module waits for a source, and today's readers keep their own early returns until then: `replaced_size` in block
and positioned layout, the intrinsic-size readers, and the `is_replaced` guard of `collect_inner`. No question lands
without a caller, and none lands with a wrong answer. What the umbrella wanted to prevent does not arise: no button
label is dropped, because nothing new drops it, and a replaced origin's pair is passed exactly as it is today, with
its slot as the receiver.

**Who brings each reading.** This is the requirement on them:

| Reading | Brought by | Must state |
|---|---|---|
| Cp | `#11-pseudo-generation-on-replaced-originating-element`'s PR, or IBP if it lands first | for which origins it answers today. An `img` whose image is not decoded, a `video`, an `embed` and a `canvas` before its first sync are not covered by component presence, so that PR does not close the rule for them. IBP-layout's PR of the next row replaces that source with the decision and deletes it; when that is done is stated in `2026-12-ibp-classify.md` §5.6 |
| Cc, and the decision as a function | IBP-layout, in the PR that replaces layout's early returns | the route table above, each row's value after, and why |
| the decision's facts and its table | IBP-classify, CL5's plan-memo | one row per element, in `2026-12-ibp-classify.md` §5.6, which is the one copy. It covers the four combinations: ordinary (false, false); `button`, if answered replaced (false, true); a broken `img` with a non-empty `alt` (true, false); replaced (true, true). The outermost `svg` has no value until CL5's probe. It names the rows that cannot be reached today: an `object` that represents loaded content has no producer, and its receiver is `#11-object-element-replacedness` |
| upstream of S | IBP's user-agent sheet part | Two separate rules. `input type=hidden`: HTML §15.3.1, `display: none !important` in the user-agent sheet; today it has a box of size zero, so B is true and its counters count. `audio`: HTML §15.4.1 makes its `display` compute to `none`, "irrespective of CSS rules", when it is **not exposing a user interface**. The condition is not the missing `controls` attribute: with scripting disabled the user agent shows its interface without it (HTML §4.8.11.13), so an attribute selector would hide one that must show. IBP's cells: no `controls` with scripting on and off, and an author's `display: block` on a hidden one |

`IframeDisplayList`, on which paint stops descending, is a fact of compositing and not a content source: an `iframe`
before its load has `IframeData` and no display list.

### §4.3 Home

**The box-tree crate that BX-2 creates** (PM 1410), as one module.

| Candidate | Result |
|---|---|
| the box-tree crate | Below `elidex-style`, layout, render and accessibility, all of which may depend on it. It needs `elidex-ecs` and `elidex-plugin`, later `elidex-form-core` |
| `elidex-style` | `elidex-layout-block` does not depend on it, and box construction should not need the cascade |
| `elidex-ecs` | cannot see `FormControlState` |

When Cp or Cc reads `FormControlState`, it must come from `elidex-form-core`, where it is defined, and not through
`elidex-form`: `elidex-form` depends on `elidex-dom-api`, which depends on `elidex-style`, so that edge would close a
cycle. PM 1410's condition 1 still holds: the DOM crates gain no direct dependency on the box-tree crate. BX-2 itself
needs only `elidex-ecs` and `elidex-plugin`.

If another slice creates the module first, it creates this crate with only the module in it.

## §5. PG-1: two computed-value fixes

Both are style facts that S and B read. They go first so that BX-2 stays behaviour-neutral.

1. **`content: normal` on a pair.** `resolve_content` leaves the default `ContentValue::Normal` for every subject, and
   `generate_pseudo_entity` compensates by accepting only `Items`. Add a pair to `StyleSubject` and compute `normal`
   to `None` for it. S(pair) is then "`content` is `None`" with no special reading of `Normal`. Nothing visible
   changes. The spawner keeps its test in this slice; BX-3 deletes the spawner.
2. **`display: contents` on SVG and MathML.** `element_subject` returns `UnusualHtml` for HTML names only, so these
   keep `contents`. The order of the tests is part of the fix:

   | Order | Subject | `contents` computes to | Ground |
   |---|---|---|---|
   | 1 | the document element, in any namespace | `block` | Display 3 §2.8, normative. Appendix B names the root `svg` as `none`; §2.8 wins, or a standalone SVG or MathML document would have no root box |
   | 2 | an `svg` with CSS box layout, including one under HTML, MathML, a shadow root or `foreignObject`. Only an `svg` whose parent is an SVG element other than `foreignObject` passes to row 3 | `none` | Appendix B, SVG elements with CSS box layout |
   | 3 | another SVG element that is a container and renderable (`a`, `g`, `switch`, a nested `svg`), a text content child (`tspan`, `textPath`), or `use` | stays `contents` | Appendix B |
   | 4 | any other SVG element (`text`, `defs`, `symbol`, shapes, …) | `none` | Appendix B |
   | 5 | any MathML element | `none` | Appendix B |

   `display: none` on a root stays `none`. `symbol` is renderable only as the instance root of a `use` shadow tree,
   which elidex does not build; the program that builds it adds the case. The names are from SVG 2: container element
   (`webref dfn SVG2 "container element"`, anchor `#container-element`), renderable element (`#TermRenderableElement`)
   and text content child element (`#TermTextContentChildElement`). The shortname is `SVG2`, in capitals. "Parent" is
   read at each style pass, so moving the element or its parent re-decides it.

   **What changes for a page**, beyond children no longer being hoisted: the element's own pairs are not generated, its
   counters do not count, `getComputedStyle(el).display` reads `none`, and a child with `display: inherit` gets
   `none`.

**What PG-1's tests look at.** A pair whose `content` is not `Items` is dropped right after it is resolved, and
`getComputedStyle` ignores its pseudo-element argument. So neither script nor "no pair was generated" shows fix 1. The
test reads the resolved style before it is dropped, for `content` undeclared, `normal`, `initial`, `unset` and
`inherit`, with an inherited `Items` as the control. On an ordinary element `normal` is untouched.

The third divergence that routed (c) names, the early return for `contents` in `resolve_tree` that drops the content
of a pair whose own `display` is `contents`, is BX-3's: it moves that whole walk.

## §6. Who asks what

This is the authoritative list. A caller not listed here may not test these facts itself.

| Caller | Question | Lands in |
|---|---|---|
| Box construction: element principal box | B | BX-2 |
| Box construction: descend to the flat-tree children | D | BX-2 |
| Box construction: Text as a candidate member | B (= P) | BX-2 |
| Box construction: today's pseudo entity, where the walk meets one, until BX-3 (§6.1) | B of the pair | BX-2 |
| Box construction: pseudo box, and the pair's content as members | B, and P for the content | BX-3 |
| Generated-content resolution: keep or clear a pair's text; `counter()` reads | P | BX-3 |
| Marker text of a list item, element or pair | B of the holder | BX-3 |
| Today's spawner, if the replaced-origin prerequisite lands before BX-3 (§6.1) | P | that prerequisite |
| Style pass: generation history, on pre-sample values | P | BX-3 |
| Counter set, reset and increment, element and pair | B | LC-1c2 |

- **The style of a pair** is not decided here. BX-3 resolves it also under an origin with `display: none`, and no
  question of this module may stop that.
- **LC-1.** Its memo plans `box_generation(style)`, which sees only the element's own style. It must ask this module
  with the parent's D. None of its code is on `main`.
- **Two counter drivers, one B.** Besides the walk before layout, `elidex-render`'s `walk` processes counters again
  when it paints pages, for the margin boxes, with its own `display: none` test. Requirement on LC-1c2: both drivers
  carry D down and ask B of this module. The paged one must not use box membership: an element under a
  `table-column` has B true and loses its box in fixup, so membership would count a different set (G12). What a
  continuation fragment repeats (today it skips only the increments) is LC-1's I3 × I9 to state.
- **`ListItemMarker`** is written and cleared by the same walk as the counters (`resolve_tree`). The holder is whatever
  has `display: list-item` and a visible `list-style-type`: an element, or a pair (CSS Pseudo 4 §4.2 gives a pair a
  marker). The question is **the holder's own B**. In `div { display: contents }` with
  `div::before { display: list-item }`, the element's B is false and the pair's is true, and today the pair's entity
  has its marker. Requirement on BX-3, which takes that entity away: the origin keeps one marker value per holder
  (itself, `::before`, `::after`), paint gets each from the box it draws, and when one holder stops being a list item
  only its value is cleared (G16). The marker as a box that can be styled stays outside this program.
- **Readers of a finished box** (layout, paint, hit test) do not call the module. They read membership through
  BX-2's single entry, and their own `Display::None` tests go away there.
- **Readers of published output that do not walk** gain nothing from the entry. The shell's scroll extent
  (`scroll.rs`) goes over every `LayoutBox`, so an old descendant's box still counts. Receiver:
  `#11-layout-box-retained-after-display-none`.
- **Accessibility** keeps its own hidden test: document semantics are not box generation (umbrella §2).

**Values box construction reads** (the (i) list of the umbrella's §4 "Style generation"; a change to one of these is
a box-construction input, whoever writes it): the computed `display` of an element or pair; a pair's computed
`content`, any change of it; the inputs of the content-source decision for an element and its ancestors. Flat-tree
membership is structure and belongs to the other generation.

### §6.1 A pair has three steps, and today one entity does all three

| Step | Question | Today | BX-2 | BX-3 |
|---|---|---|---|---|
| Create the pair's holder | does it take part? (P) | the spawner, if the origin is not `none` and `content` is `Items`. It does not test the pair's own `display` | unchanged | no entity: pair data on the origin |
| Hold its content | P | resolution writes it to that entity's `TextContent`, except where the pair is `contents` | unchanged | resolution, on the origin |
| Give it a box | B | layout, where it meets the entity in a child list | box construction asks B(pair), with the entity's DOM parent as origin | box construction, from the origin |

**If the replaced-origin prerequisite comes before BX-3**, its spawner asks **P**, not B. The entity is the only holder
of the content, so asking B would discard a `contents` pair for good. The umbrella lists the spawner under B; that
line changes with this memo (PM 1934).

In BX-2 a marked entity is met as a Text in a child list. Box construction tests the marker first and asks the pair
question, never the Text question. These are the pairs of today, and what BX-2 does with them:

| Pair | Today | BX-2 | Fixed by |
|---|---|---|---|
| on an ordinary element | in the child list, has a box | the same | — |
| with its own `display: none` | created, then skipped | B false: the same result. With a spawner that asks P there is no entity | — |
| with its own `display: contents` | created, its content is never resolved | B false: the same result | BX-3 |
| on a shadow host | inserted among the host's light children, so it is in no composed child list | not met: the same | BX-3 (C-host-gen) |
| on a slot with assigned nodes | inserted among the slot's own children, so it is not in the list either | not met: the same | BX-3 (C-slot-gen) |
| out of flow (`position: absolute`), on a shadow host or such a slot | found, because the positioned collection walks physical children | **depends on an earlier PR**: `#11-layout-physical-children-in-shadow-hosts` changes that walk and must keep these pairs, or it takes away content that shows today | stated in BX-2's memo |
| on a replaced origin | as any other | the same | the prerequisite slot |

## §7. Choices where the specifications are silent (rung 2)

1. **Counters under a replaced element**: Lists 3 §4.5 leaves them undefined. They follow B. Before Cc exists they
   count, as today; with Cc they do not, except inside a `button`, whose children are drawn.
2. **`counter()` with no counter in scope** creates one (Lists 3 §4.7), so a read has an effect. Reads follow P.
3. **`contents` on SVG and MathML**: Appendix B, although it is non-normative, after §2.8.

Counters on a `display: contents` element are not a choice: §4.5 is about every element without a box, so they do not
move. That is rung 1.

## §8. Cells

Unit cells run on the pure functions. Walk cells build a DOM and run box construction in BX-2.

| Cell | Input | Expected | Kind |
|---|---|---|---|
| G1 | ordinary element under a drawing parent, with a Text and a pair | B and D true; `text` true; the pair's B true | unit |
| G2 | `display: none` element, its child, its Text, its pair | all false | unit |
| G3 | `display: contents` element under a drawing parent | B false, D true; its pair's B true | unit |
| G4 | `div > p`, `p::before { content: "x"; display: contents }`, `p` has a Text child | B false. In BX-3, P true: the text "x" is a member of **`p`'s own box**, before `p`'s Text, with no pseudo box, and maps back to (`p`, before). Only if `p` is itself `contents` does it go to the box of `div` | unit; BX-3 walk |
| G5a | pair with `content: none` on a visible origin | false | unit |
| G5b | pair with `Items` and its own `display: none` on a visible origin | false | unit |
| G6a | all four (Cc, Cp) as plain values | D follows Cc only, the pair follows Cp only | unit; when both readings exist |
| G6b | Cp alone (it landed first): a `button` and an ordinary element, each with a pair and a child | `button`: no pair, its child kept; the other: both | walk; with Cp |
| G6c | Cc, from IBP's real decision, standards mode: an `img` with a non-empty `alt` whose image is **not** expected, given a child and a pair; control: the same `img` while its image is expected | child not drawn **and pair drawn**; control: neither. This is the cell for a walker that asks about pairs only below D | walk; with Cc |
| G7 | under the root: the document element; a Text | true; false | unit |
| G8 | `none` above `contents` above an element | B and D false at every level from the `none` down | unit |
| G9 | ordinary `<div>` with Text, a `<span>` and a comment between | membership in order, without the comment | walk |
| G10 | a host with a slot: child assigned; assignment removed (the fallback returns); an intermediate slot that is `display: none`; the host removed from the document; a second Document | assigned child only; fallback only; nothing below that slot; nothing; nothing | walk |
| G11 | every row of §4.2's route table. Controls through `init_form_controls`; `ImageData` (decoded `img`) and `IframeData` attached as their loaders do, since that function does neither | three things compared with the commit before BX-2, separately: the children enumerated, the boxes and their places, the display list. And against fixed values, so that two equal wrong answers fail: the text is present in the inline rows, the positioned child is absent, and `button::before` is present without Cp and absent with it | walk |
| G12 | `<div style="display: table"><div style="display: table-column"><b>x</b></div></div>` | `b`: B true before fixup **and** no membership after it. In LC-1c2, with `counter-increment` on `b`: it counts, in both drivers | walk, BX-4; LC-1c2 |
| G13 | a visible origin with a Text and `::before { content: "x" }`, then with the pair `none`, the pair `contents`, the origin `none`, an ancestor `none`; and the shadow rows of §6.1 | entities holding the pair / boxes for it: 1 / 1; 1 / 0 (0 / 0 with a spawner that asks P); **1 / 0**; 0 / 0; 0 / 0; shadow rows 1 / 0. Both numbers are exact, not upper bounds | walk |
| G14 | PG-1: each row of §5's table, `contents` set; `svg` in HTML and nested `svg`; `text` and `tspan`; `defs` and `g`; a standalone SVG document and a standalone MathML document; `display: none` on a root; then the element moved to a parent of the other kind | the computed `display`, read through `getComputedStyle` | style test |
| G15 | PG-1 fix 1, as §5 describes | `None` for a pair in the five cases; `Items` for the control | style test |
| G16 | `list-item` with `decimal` on: an `li`; its `::before`; its `::after`; `::before` of a `display: contents` element. Then one of them set to `none` | each holder has its own marker text; after the change only that one is gone | BX-3 walk |

**Mutants**, each with the cell that must turn red: put `contents` in S → G3. Drop the pair's own `none` → G5b. Drop
its `content` test → G5a. Answer `text` always false → G1, G9. Answer it true under the root → G7. Drop the parent's D
from `element` → G8. Start the walk at any parentless entity → G10. Walk flattened slot lists → G10 (the `none` slot).
Put component presence back into D → G11. Ask the Text question of a marked entity → G13 (the
`contents` pair: held, no box). Ask B in a spawner that should ask P → G13 (the same pair: not held). Ask the origin's B
for a pair's marker → G16. Ask about pairs only where D is true → G6c.
Test Appendix B before the root → G14. Remove the SVG and MathML rows → G14. Swap Cc and Cp → G6a, G6b.

## §9. Out of scope, with receivers

| Item | Receiver |
|---|---|
| Which elements are replaced, and the per-element content-source table | IBP's plan (§4.2 lists what it must state) |
| Pair data on the originating element, the pair's box and members | BX-3 |
| `content` with an image on an element | IBP's decision, when implemented |
| Layout's own replaced early returns | IBP-layout; `output` alone earlier, by `#11-output-text-lost-in-block-or-atomic-layout` |
| `meter` and `progress` are not painted | `#11-meter-progress-not-painted` (IBP-layout) |
| Top layer | `#11-dialog-top-layer` |

This memo carves no slot.

## §10. The umbrella edit that goes with this memo

Done in rev 2.4.11 of the umbrella, in the same docs PR (PM 1934, PM 1938, PM 1941):

1. Routed (c) becomes a pointer here and the six invariants.
2. The sentences that put Cc and Cp on "that time's replaced source": in routed (c), in §4's row "Whether an element is
   replaced", and in the contract row of `#11-pseudo-generation-on-replaced-originating-element` in §5.1.
3. The spawner asks P: in routed (c) and in the "creator line" of that same contract row.
4. PM 1918's two corrections to the C-hit row.
5. BX-3's rule that a pair's style resolves under a `display: none` origin stays as it is.

LC-1c2 takes §6's two-driver requirement and IBP takes §4.2's table, each at its next revision. PG-1 is released to CS
(PM 1938).

## §11. Where the findings of draft 1 landed

| Finding | Landed in |
|---|---|
| F1 inline routes | §4.2 route table; the cause is removed (no content source in BX-2); G11 |
| F2 wrong interim answers | §4.2, second reason; "who brings each reading" names IBP's items and the user-agent part |
| F3 entry and edges | §1 M and note 5; §2 I1 × I6, I3 × I6; §4.1 `root`; G10 |
| F4 pairs | §6.1; G13 |
| F5 paged counters, published output | §6: two drivers (LC-1c2), `ListItemMarker` (BX-3), scroll extent (its slot); §4.2 on `IframeDisplayList` |
| F6 root and SVG | §5 fix 2; §3 rows; G14 |
| F7 cells that stay green | §8 rewritten |
| F8 observing `normal` | §5 "What PG-1's tests look at"; G15 |
| F9 wording and grounds | §1 note 2 and the later-stages table; §3; §7 |

| Finding of draft 2 | Landed in |
|---|---|
| 1 Cp landed first; P's first user | §4.1; §4.2 decision and the `::before` row; G11, G13 |
| 2 marker of a pair | §6 `ListItemMarker` (requirement on BX-3); G16 |
| 3 G4 one box too far out | G4 |
| 4 G6 cannot fail | G6a, G6b, G6c; §4.2 the `img` combination |
| 5 `audio` | §4.2 "upstream of S" |
| 6 the positioned guard | §4.2 route table and the list of early returns |
| 7 SVG 2 anchors | §5 |
