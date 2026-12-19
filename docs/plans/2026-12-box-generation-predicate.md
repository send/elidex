# The box-generation predicate: which subjects take part, which have a box, which draw their children

- Draft 1, 2026-12-19. Owner: Layout. Base: `428263f9d`; code cites were read there.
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
| PG-2 | The module, created inside BX-2 with its first caller, box construction | Layout, BX-2's PR | PG-1 for the pair question; BX-2's own predecessors |
| later callers | BX-3 (resolution, the pair's box and content, generation history), LC-1c2 (counters), IBP (the content-source decision) | their own memos | each its own |

PG-2 is not a separate PR. A module without a caller would be dead code, and the umbrella says each question lands
with its first caller. If LC-1c2 or the replaced-origin prerequisite lands before BX-2, that PR creates the module
from this memo instead.

## §1. The formula

Subjects: an element E, a pair (E, kind) for `::before` / `::after`, a Text T. "Parent" is the flat-tree parent.

**Parts.** Each cause is written once, in one part.

- **M(N)**: N is in the flat tree of the document being rendered. That tree starts at the document element, so M is
  false for any other child of the Document.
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
2. `display: contents` is written in B only. D of a `contents` element is true, so its children and pairs are drawn.
3. The rendering root is a sentinel: D is true, and it is asked neither S nor Cc, because it has no `ComputedStyle`.
4. Cc and Cp are independent. All four combinations occur (§4.2).

**Left to later stages** (invariant 3). These are not inputs and the module does not answer them:

| Fact | Who answers |
|---|---|
| The final members after table fixup; "did this pass derive a box?" (the key of `#11-layout-box-retained-after-display-none`) | box construction's result |
| Whether a candidate Text ends in a text sequence: empty text (Display 3 §1), white space only in a flex or grid container (Flexbox 1 §4) | text-sequence assembly |
| Continue, replace or disappear for a style target | the style pass, with P as one input (BX-3) |
| The top layer | `#11-dialog-top-layer`; its program goes back to a ruling |
| `content-visibility` skipping | its own stage |

## §2. Coupled invariants

| # | Invariant (PM 1753) | Where it is held |
|---|---|---|
| I1 | One module of pure functions over one settled input; nothing stored or carried across passes | §4.1: functions take values and return values |
| I2 | One fact, one definition; a caller asks the question it needs and does not test `display`, replacedness or the flat tree itself | §4.1 types; §6 list |
| I3 | Eligibility at the generation stage only | §1 "Left to later stages" |
| I4 | Replacedness and the content source have one home, IBP, with two readings | §4.2: one function, replaced by IBP |
| I5 | The ground is the specifications; where they leave a case open, this memo records the choice as rung 2 | §3, §7 |
| I6 | The rendering root is the sentinel | §4.1 `DrawsChildren::root` (NEW) |

Intersections that decide the shape:

- **I1 × I2.** D depends on every ancestor. Recomputing it per call would be quadratic in depth, and storing it
  breaks I1. So the walker carries the parent's answer as an argument, in a type that only this module can make.
- **I1 × BX-3.** The style pass evaluates P on values before the animation sample, box construction on values after
  it (PM 1757). So the functions take the style values as arguments and do not read `ComputedStyle` from the World.
- **I2 × M.** The answer for a child comes from the parent's token and the child relation the walker already follows.
  A walker that starts at the rendering root and follows the flat-tree child accessor has M by construction, and
  there is no separate flat-tree test to forget. This rests on the walker using that accessor: review checks it at
  each asking site (§6).
- **I4 × crate order.** The content source must be readable below `elidex-style` (§4.3).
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
| CSS FLEXBOX 1 §4 Flex Items | white space | a sequence of white space only is not rendered | none: left to assembly | partial | yes |

Display 3 Appendix B ("Effects of display: contents on Unusual Elements") is cited by name and not by number. It says
of itself that it is non-normative; PG-1 follows it as a rung 2 choice, as the HTML list in `element_subject` does.

## §4. Design

### §4.1 The module

All names are NEW.

```rust
/// D of a flat-tree parent. Only this module makes one.
#[derive(Clone, Copy)]
pub struct DrawsChildren(Parent);          // private: enum Parent { Root, Draws, Hidden }

impl DrawsChildren {
    /// The rendering root (I6).
    pub fn root() -> Self;
}

pub struct ElementGeneration { /* private */ }
impl ElementGeneration {
    pub fn participates(&self) -> bool;    // P
    pub fn own_box(&self) -> bool;         // B
    pub fn children(&self) -> DrawsChildren; // D, for the walker to pass down
}

pub fn element(parent: DrawsChildren, display: Display, source: ContentSource) -> ElementGeneration;
pub fn pair(origin: &ElementGeneration, content: &ContentValue, display: Display) -> PairGeneration; // P and B
pub fn text(parent: DrawsChildren) -> bool;  // P = B; false directly under the root
```

- Evaluating an element gives all its answers at once. `ElementGeneration` carries ¬Cp privately, so `pair` takes the origin's answer and a caller cannot pass the wrong
  one. Note 1 of §1 holds by type: `pair` does not accept a `DrawsChildren`.
- `Root` is separate from `Draws` so that `text` can answer false for a Text directly under the Document.
- The functions take no World access. `ContentSource` is read once per element by the walker's caller (§4.2).
- A caller that asks for one entity without walking has no entry point, because none exists today. The first one that
  needs it adds it here, by walking the ancestors through these same functions.

### §4.2 The content source until IBP

`ContentSource { not_flat_children: bool, suppresses_pairs: bool }` (NEW) is Cc and Cp. One function,
`content_source(dom, entity)` (NEW), returns it. It sits in its own file, which IBP replaces when its decision lands.
Nothing else in the module names a component or an element.

Its interim source is the fact layout uses now: `ImageData`, `FormControlState` or `IframeData` is present
(`with_replaced_content` in `elidex-layout-block`). That fact alone is not enough:

| Element | Today's components | Cc | Cp | Why |
|---|---|---|---|---|
| ordinary element | none | false | false | |
| `img` with decoded data; `iframe` | `ImageData`; `IframeData` | true | true | replaced |
| `img` without decoded data | none | false | false | today's behaviour; "represents its alternative text" is IBP's to decide |
| `input`, `textarea`, `select` | `FormControlState` | true | true | drawn by the control painter; DOM children are not drawn |
| `meter`, `progress` | `FormControlState` | true | true | their DOM children are fallback. The painter draws nothing for them today; that gap is not this memo's |
| `button` | `FormControlState` | **false** | true | HTML §4.10.6: "a button labeled by its contents" |
| `output` | `FormControlState` | **false** | **false** | HTML §4.10.12 gives it no widget: its children are its content. Today layout stops at it because of the component, and the painter draws nothing, so its text is missing from the page (by reading, not run) |

`FormControlKind` cannot separate `<button>` from `<input type=submit>`: both are `SubmitButton`. So the two exceptions
read the HTML element name, in that one file. Cp for `button` follows today's component presence; IBP decides it
(its F4 and D1).

Layout keeps its own replaced early return until IBP-layout, so a `button`'s or `output`'s children get membership in
BX-2 and still no geometry. That is neutral for painting and is checked by cell G11.

### §4.3 Home

**The box-tree crate that BX-2 creates** (PM 1410), as one module.

| Candidate | Result |
|---|---|
| the box-tree crate | Below `elidex-style`, layout, render and accessibility, all of which may depend on it. It needs `elidex-ecs`, `elidex-plugin` and `elidex-form-core` |
| `elidex-style` | `elidex-layout-block` does not depend on it, and box construction should not need the cascade |
| `elidex-ecs` | cannot see `FormControlState` |

The interim source must read `FormControlState` from `elidex-form-core`, where it is defined, and not through
`elidex-form`: `elidex-form` depends on `elidex-dom-api`, which depends on `elidex-style`, so that edge would close a
cycle. PM 1410's condition 1 still holds: the DOM crates gain no direct dependency on the box-tree crate.

If another slice creates the module first, it creates this crate with only the module in it.

## §5. PG-1: two computed-value fixes

Both are style facts that S and B read. They go first so that BX-2 stays behaviour-neutral.

1. **`content: normal` on a pair.** `resolve_content` leaves the default `ContentValue::Normal` for every subject, and
   `generate_pseudo_entity` compensates by accepting only `Items`. Add a pair to `StyleSubject` and compute `normal`
   to `None` for it. S(pair) is then "`content` is `None`" with no special reading of `Normal`. Nothing visible
   changes. The spawner keeps its test in this slice; BX-3 deletes the spawner.
2. **`display: contents` on SVG and MathML.** `element_subject` returns `UnusualHtml` for HTML names only, so these
   keep `contents`. Appendix B: every MathML element computes to `none`. In SVG, `contents` is kept for container
   elements that are also renderable (an `svg` with CSS box layout is excluded), for text content child elements and
   for `use`; every other SVG element computes to `none`. The plan for this slice takes the element lists from SVG 2
   through `webref`, not from memory. This is a visible change: today such an element's children are hoisted.

The third divergence that routed (c) names, the early return for `contents` in `resolve_tree` that drops the content
of a pair whose own `display` is `contents`, is BX-3's: it moves that whole walk.

## §6. Who asks what

This is the authoritative list. A caller not listed here may not test these facts itself.

| Caller | Question | Lands in |
|---|---|---|
| Box construction: element principal box | B | BX-2 |
| Box construction: descend to the flat-tree children | D | BX-2 |
| Box construction: Text as a candidate member | B (= P) | BX-2 |
| Box construction: today's pseudo entity, until BX-3 deletes it | B of the pair | BX-2 |
| Box construction: pseudo box, and the pair's content as members | B, and P for the content | BX-3 |
| Generated-content resolution: keep or clear a pair's text; `counter()` reads | P | BX-3 |
| Style pass: generation history, on pre-sample values | P | BX-3 |
| Counter set, reset and increment, element and pair | B | LC-1c2 |

- **The spawner.** `generate_pseudo_entity` runs inside the style walk and tests no replacedness. Suppressing the
  pair there is the replaced-origin prerequisite's (`#11-pseudo-generation-on-replaced-originating-element`). In BX-2
  such a pair gets no box because box construction asks B.
- **LC-1.** Its memo plans `box_generation(style)`, which sees only the element's own style. It must ask this module
  with the parent's D. LC-1's memo changes at its next revision; none of its code is on `main`.
- **Readers of a finished box** (layout, paint, hit test) do not call the module. They read membership through
  BX-2's single entry, and their own `Display::None` tests go away there.
- **Accessibility** keeps its own hidden test: document semantics are not box generation (umbrella §2).

**Values box construction reads** (the (i) list of the umbrella's §4 "Style generation"; a change to one of these is
a box-construction input, whoever writes it): the computed `display` of an element or pair; a pair's computed
`content`, any change of it; the inputs of the content-source decision for an element and its ancestors. Flat-tree
membership is structure and belongs to the other generation.

## §7. Choices where the specifications are silent (rung 2)

1. **Counters under a replaced element** (Lists 3 §4.5 says undefined): they follow B. Under Cc true nothing counts;
   inside a `button` the children are drawn, so they count.
2. **Counters on `display: contents`**: they follow B, so they do not move. §4.5 names `display: none` and a
   pseudo-element's `content: none` only as examples; LC-1c2's memo writes that reading.
3. **`contents` on SVG and MathML**: Appendix B, although it is non-normative.

## §8. Cells

Unit cells run on the pure functions. "Walk" cells build a DOM and run box construction in BX-2.

| Cell | Input | Expected | Kind |
|---|---|---|---|
| G1 | ordinary element | P, B, D true | unit |
| G2 | `display: none` element, its child, its Text, its pair | all false | unit |
| G3 | `display: contents` element | P true, B false, D true; its pair B true | unit |
| G4 | pair with `display: contents` | P true, B false | unit |
| G5 | pair with `content: none`; with `content: normal` after PG-1 | P false | unit; PG-1 style test |
| G6 | all four (Cc, Cp) | D = ¬Cc; pair P = ¬Cp, in each of the four | unit |
| G7 | under the root: document element; Text | true; false | unit |
| G8 | `none` above `contents` above an element | false at every level below `none` | unit |
| G9 | `<button>label</button>`; `<input type=submit>` with a script-added child | child has membership; child has none | walk |
| G10 | light child with no slot; the same child assigned; a suppressed fallback | no membership; membership; no membership | walk |
| G11 | `button` and `output` with children | the display list is equal before and after BX-2 | walk |
| G12 | `<div style="display: table"><div style="display: table-column"><b>x</b></div></div>` | `b` has B true and no membership after fixup | walk, BX-4 |

**Mutants** (each must turn its cell red): put `contents` in S → G3, G4. Let a pair read D → G6. Read one replaced flag
for Cc and Cp → G6, G9. Drop the parent's D from `element` → G8. Answer `text` true under the root → G7. Drop the
`button` exception → G9.

## §9. Out of scope, with receivers

| Item | Receiver |
|---|---|
| Which elements are replaced; the per-element content-source table, with `output`, `meter` and `progress` added to the list routed (c) gives | IBP's plan |
| Pair data on the originating element, the pair's box and members | BX-3 |
| `content` with an image on an element | IBP's decision, when implemented |
| Layout's own replaced early returns, and with them the missing text of `output` | IBP-layout |
| Top layer | `#11-dialog-top-layer` |

This memo carves no slot.

## §10. What the PM needs to route

1. **Who writes PG-1.** It is small and has no predecessor.
2. **Agreement of the two other parties** (PM 1600 item 7): LC-1c2's and IBP's memos are both Layout's. LC-1 takes
   §6's requirement and IBP takes §4.2's table, each at its next revision.
3. **The umbrella edit**: routed (c) becomes a pointer, in the same docs PR as this memo, together with PM 1918's two
   corrections to the C-hit row.
