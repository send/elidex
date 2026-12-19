# The box-generation predicate: which subjects take part, which have a box, which draw their children

- Draft 2, 2026-12-19. Draft 1 (`fa568f801`) was REVISE (CRIT 0 / IMP 7 / MIN 2); §11 maps the nine findings to
  their fixes. One change departs from a sentence of the umbrella and needs the PM: §4.2.
- Owner: Layout. Base: `428263f9d`; code cites were read there.
- Parent: the render-constructs umbrella (`2026-12-render-constructs-out-of-dom-tree.md`), §5 "Routed", item (c).
  PM 1753 gives the text of the formula to Layout and fixes six invariants (§2). Ruling:
  `rulings/2026-12-12-box-generation-predicate-invariants-and-memo-ownership.md` r1.
- This memo takes over from routed (c): the formula, the list of callers, the list of causes, and the list of values
  box construction reads. Once it lands, routed (c) keeps a pointer here and the six invariants.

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

- That is what BX-2 calls. Each later question is added by its first caller: `participates` (P) by BX-3, Cp by the
  replaced-origin prerequisite, Cc by IBP.
- Evaluating an element gives all its answers at once. `pair` takes the origin's answer, so the caller cannot ask
  about a pair with the wrong ancestor state. Types do not stop a caller from making the call only when D is true;
  cell G6 does, from the moment Cc exists.
- `Root` is separate from `Draws` so that `text` can answer false for a Text directly under the Document.
- Apart from `root`, the functions take values and no World access.

### §4.2 The content source: not before it has a right answer

**Decision.** BX-2 creates the module without Cc and Cp. Until they exist, D(X) is P(X), and P(pair) is
P(E) ∧ ¬S(pair).

**This departs from the umbrella**, which says that a creator landing before IBP "puts Cc and Cp on that time's
replaced source as the two readings". Draft 1 did that, and the review showed two things wrong with it.

1. **It is not neutral.** Layout stops at a control only where it runs block layout on it. Everywhere else it reads
   the children today, so an answer "does not draw its children" removes content:

   | Route | Today | With component presence as the source | Draft 2 |
   |---|---|---|---|
   | an inline box (the default for `output`, `meter`, `progress`, `iframe`; `display: inline` set on `textarea`, `select`, `button`, or on `img` with data) | `collect_inline_items_inner` tests no component: the Text below it is laid out as ordinary text | the text disappears and nothing replaces it, since an inline control has no box to paint | as today |
   | script-added children of an inline `input` or `img` | the same | the same | as today |
   | `::before` on an inline `button` | its text is collected | disappears through Cp | as today |
   | block layout: `inline-block`, `block`, a float, absolute positioning | `replaced_size` answers, the children are not laid out | the same | as today: the early return stays |
   | `display: flex`, `grid` or `table` (and their inline forms) on a control | another layout runs and lays the children out | the children disappear | as today |

   The table is from reading the code. One measurement bears on it: BX-0's H5 (L1's branch, test `h5_replaced`, not
   landed; its fixture read for this memo, the result as L1 reports it). A `div` added by script to an `img` with no
   `src`, or to a `video`, gets a box and a fragment; added to an `input`, neither. The `img` and `video` there carry
   no component, and the `input` is `inline-block`. So H5 confirms the block-layout row and the second reason below.
   It does not cover a component-bearing control that is inline, nor an `img` with data. G11 does.

2. **It is wrong where no component exists yet.** HTML §15.4.2 makes an `img` without data replaced in some cases, a
   text in others and nothing in others; `video`, `embed` and `canvas` are replaced with no component, or before one
   appears (a canvas gets its `ImageData` at its first sync). A list of exceptions on top of component presence would
   be a second definition of replacedness, which I4 forbids.

So the module waits for a source, and today's readers keep their own early returns until then. No question lands
without a caller, and none lands with a wrong answer. What the umbrella wanted to prevent does not arise: no button
label is dropped, because nothing new drops it, and a replaced origin's pair is passed exactly as it is today, with
its slot as the receiver.

**Who brings each reading.** This is the requirement on them:

| Reading | Brought by | Must state |
|---|---|---|
| Cp | `#11-pseudo-generation-on-replaced-originating-element`'s PR, or IBP if it lands first | for which origins it answers today. An `img` whose image is not decoded, a `video`, an `embed` and a `canvas` before its first sync are not covered by component presence, so that PR does not close the rule for them; IBP does |
| Cc | IBP-layout, in the PR that replaces layout's early returns | the route table above, each row's value after, and why |
| the decision | IBP-classify / IBP-layout | the four combinations: ordinary (false, false); `button`, if answered replaced (false, true); an `img` that represents its alternative text (true, false); replaced, or an `img` that represents nothing (true, true). Also `object` (fallback or not), and `canvas` (whether it represents embedded content does not depend on a drawing) |
| upstream of S | IBP's user-agent sheet part | HTML §15.3.1 and §15.4.1 give `display: none` to `input type=hidden` and to `audio` without controls. Today they have a box of size zero, so B is true and their counters count |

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
   | 2 | an SVG element with CSS box layout: an `svg` whose parent is an HTML element, and an `svg` whose parent is a `foreignObject` | `none` | Appendix B; the second by its "has CSS box layout" |
   | 3 | another SVG element that is a container and renderable (`a`, `g`, `switch`, a nested `svg`), a text content child (`tspan`, `textPath`), or `use` | stays `contents` | Appendix B |
   | 4 | any other SVG element (`text`, `defs`, `symbol`, shapes, …) | `none` | Appendix B |
   | 5 | any MathML element | `none` | Appendix B |

   `display: none` on a root stays `none`. `symbol` is renderable only as the instance root of a `use` shadow tree,
   which elidex does not build; the program that builds it adds the case. The element names are the review's reading of
   SVG 2 §5.2.1, §3.2.1 and §11.1.1; `webref` has no anchor for those definitions, so the writer of PG-1 checks them
   against the section text. "Parent" is read at each style pass, so moving the element or its parent re-decides it.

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
| Style pass: generation history, on pre-sample values | P | BX-3 |
| Counter set, reset and increment, element and pair | B | LC-1c2 |

- **The spawner** is not a caller in BX-2. See §6.1.
- **LC-1.** Its memo plans `box_generation(style)`, which sees only the element's own style. It must ask this module
  with the parent's D. None of its code is on `main`.
- **Two counter drivers, one B.** Besides the walk before layout, `elidex-render`'s `walk` processes counters again
  when it paints pages, for the margin boxes, with its own `display: none` test. Requirement on LC-1c2: both drivers
  carry D down and ask B of this module. The paged one must not use box membership: an element under a
  `table-column` has B true and loses its box in fixup, so membership would count a different set (G12). What a
  continuation fragment repeats (today it skips only the increments) is LC-1's I3 × I9 to state.
- **`ListItemMarker`** is written and cleared by the same walk as the counters (`resolve_tree`). It asks the element's
  B for the write, and clears otherwise. It moves with that walk, in BX-3.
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
line changes with this memo.

In BX-2 a marked entity is met as a Text in a child list. Box construction tests the marker first and asks the pair
question, never the Text question, so it is counted once. These are the pairs of today, and what BX-2 does with them:

| Pair | Today | BX-2 | Fixed by |
|---|---|---|---|
| on an ordinary element | in the child list, has a box | the same | — |
| with its own `display: none` | created, then skipped | B false: the same result | — |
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
| G4 | pair with `display: contents` and `Items` | B false. In BX-3: P true, and the resolved text is a member of the origin's box parent | unit; BX-3 walk |
| G5a | pair with `content: none` on a visible origin | false | unit |
| G5b | pair with `Items` and its own `display: none` on a visible origin | false | unit |
| G6 | all four (Cc, Cp) | D follows Cc only, the pair follows Cp only. Plus one cell per source: a real `img`, `button` and `textarea` through `init_form_controls`, checking child membership and the pair directly | unit and walk; lands with each reading |
| G7 | under the root: the document element; a Text | true; false | unit |
| G8 | `none` above `contents` above an element | B and D false at every level from the `none` down | unit |
| G9 | ordinary `<div>` with Text, a `<span>` and a comment between | membership in order, without the comment | walk |
| G10 | a host with a slot: child assigned; assignment removed (the fallback returns); an intermediate slot that is `display: none`; the host removed from the document; a second Document | assigned child only; fallback only; nothing below that slot; nothing; nothing | walk |
| G11 | every row of §4.2's route table, through `init_form_controls` | display list and enumerated children equal before and after BX-2, and for the inline rows the text is present in both | walk |
| G12 | `<div style="display: table"><div style="display: table-column"><b>x</b></div></div>` | `b`: B true before fixup **and** no membership after it. In LC-1c2, with `counter-increment` on `b`: it counts, in both drivers | walk, BX-4; LC-1c2 |
| G13 | every pair row of §6.1 | as its BX-2 column; each pair met at most once | walk |
| G14 | PG-1: each row of §5's table, `contents` set; `svg` in HTML and nested `svg`; `text` and `tspan`; `defs` and `g`; a standalone SVG document; then the element moved to a parent of the other kind | the computed `display`, read through `getComputedStyle` | style test |
| G15 | PG-1 fix 1, as §5 describes | `None` for a pair in the five cases; `Items` for the control | style test |

**Mutants**, each with the cell that must turn red: put `contents` in S → G3. Drop the pair's own `none` → G5b. Drop
its `content` test → G5a. Answer `text` always false → G1, G9. Answer it true under the root → G7. Drop the parent's D
from `element` → G8. Start the walk at any parentless entity → G10. Walk flattened slot lists → G10 (the `none` slot).
Put component presence back into D → G11. Ask the Text question of a marked entity → G13 (the pair with its own
`none`). Test Appendix B before the root → G14. Remove the SVG and MathML rows → G14. Swap Cc and Cp → G6.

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

## §10. What the PM needs to route

1. **§4.2's departure from the umbrella**: BX-2 creates the module without Cc and Cp. Recommended. The alternative is
   the umbrella's sentence as written, with the third column of the route table as named changes of BX-2.
2. **§6.1's spawner line**: P instead of B.
3. **The umbrella edit**: routed (c) becomes a pointer here, in the same docs PR, together with 1, 2 and PM 1918's two
   corrections to the C-hit row.
4. **The two other parties** (PM 1600 item 7), both Layout's own memos: LC-1c2 takes §6's two-driver requirement, IBP
   takes §4.2's table, each at its next revision.

PG-1 goes to CS once this memo passes (PM 1924, PM 1928).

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
