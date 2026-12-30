# The style of a new element is resolved for the read alone

- **What gets better**: a page whose script adds elements and asks for their style (`getComputedStyle(e).display`) no longer waits, at each such read, for style and layout of the whole page.
- **Base for every code cite**: `e5197bdc9` (`origin/main`). Paths are under `crates/shell/elidex-shell/src/` unless they start with `crates/`. Everything here was read, not run, unless a line says otherwise.
- **Not in this PR**: a style that exists but is old, when nothing was added (`#11-forced-style-layout-flush-on-script-read`); a document in a frame that is not rendered (`#11-computed-style-in-unrendered-frame`); reads of `width`, `transform-origin`, `background` and `innerText`, which run a pass as today.
- One PR: the function of §2 has no user without the entrance of §4.

## §0. What this PR decides

1. **The read resolves one path and writes nothing.** For an element without a `ComputedStyle`, the styles from the document down to it are resolved with the function that the pass uses, and the last one answers. No style, box, generated node or animation record changes.
2. **The published styles and the published boxes stay those of one pass.** The engine's own users of boxes (hit tests, the caret, layout observers, lazy frames, fragments, lists) rest on that. A design that ran the style half of a pass broke it, and every user would have had to be found; that design is dropped.
3. **A mark says that such a read took place.** Today it runs a whole pass, so what script reads next is new. While the mark is there, a box read runs the pass, and a style read is resolved like the first one (§4).
4. **The path starts at the document, not at the nearest styled ancestor** (§2.2).

## §1. Where things live

| File | Symbol | Change |
|---|---|---|
| `crates/css/elidex-style/src/walk/traversal.rs` | `enter`; `resolve_path` (NEW) | `enter` is split into what it opens (sheets of the scope, slot rules, host sheet, font and display context) and what it does with the style; the walk of a pass writes, `resolve_path` keeps the style |
| `crates/css/elidex-style/src/walk.rs` | `resolve_and_attach_style`, `propagate_root_overflow` | each gets its pure part as a function, used by both |
| `crates/css/elidex-style/src/lib.rs` | `resolve_style_of` (NEW) | the entrance next to `resolve_styles_with_compat`, with the same arguments and a target; `keeps_auto_minimum` takes the styles of the ancestors from the caller |
| `crates/script/elidex-script-session/src/session.rs` | `LayoutReader`, `SessionCore` | the caller says what it needs: a style, boxes that are as new as the last answered style, or a pass |
| `crates/dom/elidex-dom-api/src/computed_style.rs` | `GetComputedStyle` | §4 |
| `crates/dom/elidex-dom-api/src/element/layout_query.rs` | box members | §4 |
| `lib.rs` | `ScreenRead` | answers the three needs with the sheets, viewport, media and mode it already holds |
| `screen.rs` | `AnsweredWithoutPass` (NEW) | the mark, a component on the document; `Screen::begin` removes it |

## §2. The path

`resolve_path` goes through the flat-tree parents of the target, which `in_document_flat_tree` has already verified, and enters them from the document down. The order of the frames is that of the pass, so each context comes from the frame above.

### §2.1 What the pass gives to one element, and where the path gets it

| Context | In the pass | On the path |
|---|---|---|
| parent style | the frame above | the same |
| sheets of the scope, their depth, the host | `child_scope` of the frame above | the same: a shadow host on the path opens its scope, an assigned node goes back to the outer one |
| `:host` rules | `host_stylesheet` of the element | the same |
| `::slotted()` rules | the consecutive slot frames above | the same |
| root font size, em base | the `ctx` of `WalkState`, from the frames above | the same |
| display of the box parent | `effective_parent` | the same |
| document element | the first element child of the document | the same |
| hints, media, mode, base URL | arguments | the same values, held by `ScreenRead` |
| implicit list counters | written into the style after the cascade | the same function |
| `::before` and `::after` nodes of the element | removed before its cascade | they may still be there; they are text nodes, so sibling and child matching passes over them, and `:empty` counts authored text only (`matches_empty`) |
| overflow of `html` and `body` | moved to the viewport after the walk | the pure part of `propagate_root_overflow`; both are on every path that needs it |

Elements under `display: none` get a style in the pass (the walk enters them), so they are read like others.

Two contexts of the pass are not on a path. Both need input that is damaged or extreme, and stay as named limits:
- The limit on shadow CSS (`MAX_SHADOW_CSS_SIZE`, 1 MB) counts all hosts entered before; the path counts its own. The two differ only on a page with more than 1 MB of CSS in shadow trees.
- A slot whose earlier assigned sibling could not be entered passes no `::slotted()` rules to later siblings (`complete` of `Frame`). That needs a damaged tree.

### §2.2 Why from the document

Starting at the nearest styled ancestor would inherit from the last pass. Today the read runs a pass, so after `parent.style.color = 'red'; parent.append(e)` the color of `e` is red. It has to stay red. The published style of an ancestor also differs from what its children inherit in the pass, where an animation was sampled into it or its overflow went to the viewport. From the document, neither case exists. The cost is one cascade for each ancestor, against one for each element of the page.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSSOM §7.2 | step 5 | declarations hold the resolved value | `GetComputedStyle` | no: an old style without a mark is a defect against the spec, received by `#11-forced-style-layout-flush-on-script-read` | yes |
| CSSOM §9 | used-value properties | `width`, `transform-origin` need layout | `needs_screen_geometry` | unchanged | yes |
| CSS Shadow 1 §4.1 | flat tree | inheritance along the flat tree | `resolve_path` | yes | yes |
| CSS Transitions 1 §3 | style change event | the baseline is that of the last event | none: the path writes no style | unchanged | no |
| CSSOM View §6 | `client*` | boxes of the last layout, or of the entrance | `layout_query.rs` | no: same receiver as the first row | yes |
| CSSOM View §7 | `offset*` | the same | `layout_query.rs` | no: the same | yes |

## §4. What a read does

The mark is set by a style read that resolved a path, and removed by `Screen::begin`, that is by every pass.

| Read | No mark | Mark |
|---|---|---|
| style, element without `ComputedStyle` | path, set the mark | path |
| style, element with one | the component, as today | path; an element with running or filled animations: the pass (§4.1) |
| `width`, `transform-origin`, `background`, `innerText` | as today | as today (they run a pass, because an element was added) |
| box members (§4.2) | as today: the boxes of the last layout | the entrance of today, then the boxes |

### §4.1 Animations

Samples are written into styles after the cascade. An element without a `ComputedStyle` has no running effect, so its path needs none; the pass, too, lets children inherit the style without the sample. An element with effects that is read while the mark is there takes the pass, as every such read does today.

A read starts no transition, today and after this PR. Today it takes the baseline of the frame before its pass changes the styles. The path changes none, so the frame takes the baseline itself, from the same styles.

### §4.2 Box members

Script can reach `offsetWidth`, `offsetHeight`, `offsetTop`, `offsetLeft`, `offsetParent`, `clientWidth`, `clientHeight`, `clientTop` and `clientLeft`. The other box readers in `layout_query.rs` have no member in the VM yet and get the same line.

### §4.3 Passes against today

The mark is set only where today's read ran a pass. That pass laid out for certain, because an element without a style was inserted after the last one and an insertion moves the authored revision. The first pass that this PR runs after a mark takes the place of that one. All others run where they run today. So neither styles nor layouts can become more.

## §5. Known differences

1. **The engine's own users of boxes** see the last pass until the next update, as after any script that changed the tree and read nothing. Today a style read of a new element happened to refresh them. Two examples: an observer callback inserts a spacer and reads its `display`, and the intersection observers of the same update still see the boxes before the spacer; a mouse listener does the same, and the caret goes where the text was shown. Accepted until `#11-forced-style-layout-flush-on-script-read`.
2. **A width that is changed and changed back in one script.** A new element has the width 100, its `display` is read, the width is set to 200, `offsetWidth` is read, the width is set back to 100, `offsetWidth` is read again. The base answers 100 and 100, because it never sees the 200. This PR answers 200, which is right, and then 200, which is old: the pass took the mark away. Accepted until the same slot, whose acceptance tests take this example.
3. **An element that the pass cannot enter** in a damaged tree has no style after a pass and reads as the empty string today. The path answers with a style.

## §6. Tests

| Cell | Page and acts | Expected | On the base |
|---|---|---|---|
| P1 | after a pass, each element with a style is resolved by its path | equal to its `ComputedStyle`, for every page below | new |
| P1 pages | nested blocks 200 deep; `rem`, `em` and `lh`; custom properties; `@media`; hints; lists; tables with `th`; `display: none` and `contents`; flex and grid items; `overflow` and `overflow: inherit` on `html`, `body` and a child; generated nodes; shadow trees with `:host`, `::slotted()`, nested and forwarded slots, fallback; the own pages of the site rounds | | |
| P2 | a read of a new element | styles, boxes, generated nodes, both revisions, `SinceLayout`, `BeforeChange` and the animation records are as before the read | red |
| P3 | add an element, read `display`, `color`, `min-width` in a flex container; twice | pass 0, right values | red by count |
| P4 | after `parent.style.color` changed: the color of a new child, then of a styled sibling | the new color, pass 0 | red by count |
| P5 | add an element, read `display`, then each box member on a page of its own, of the new element and of one it moved | the values of the base, one pass | values |
| P6 | as P5, with a tree change before the member | the values of the page as it is at the member | red |
| P7 | the example of §5, 100 to 200 and back | 200, 200 | red; the PR for the slot changes it to 200, 100 |
| P8 | a transition on an old element, a read of a new one, frame | it starts once, in the frame, from the style of the last frame | values |
| P9 | a running animation on an element, a read of a new one, then of the animated one | the sampled value | values |
| P10 | passes and real layouts for: reads in a row; read, box member, frame; read, `width`; read, state change, box member, frame | not more than the base in either number | record beside the base |
| P11 | no renderer; a detached element; an element outside the flat tree | the empty string | values |

Mutations that must turn a cell red: the path writes a style (P2); the path starts at the nearest styled ancestor (P4); no scope change at an assigned node, no slot rules, no font context of the root, no box parent (P1); no mark (P5, P4); the mark is not removed (P10).

**Measured before and after** on one own page (400 rows, six added elements, each read once): passes and real layouts up to the first picture, which must be six fewer, and the seconds.

## §7. Landing

- The rule index of `elidex-css` and the cascade key change `cascade/mod.rs` in the same time. This PR changes `walk.rs` and `traversal.rs` and calls the cascade as it is.
- `getBoundingClientRect` is being rewritten in `layout_query.rs`; whichever lands second keeps the line of §4.2.
- `#11-forced-style-layout-flush-on-script-read` can answer every style read by its path, which needs no pass. Then the mark goes.
- A plan that adds size container queries must say that the path needs the layout of the container.
