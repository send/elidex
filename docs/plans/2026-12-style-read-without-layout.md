# The style of a new element is resolved for the read alone

- **What gets better**: fewer synchronous layouts when script reads the style of an element it has just added (`getComputedStyle(e).display`).
- **Base for every code cite**: `e5197bdc9` (`origin/main`). Paths are under `crates/shell/elidex-shell/src/` unless they start with `crates/`. Everything here was read, not run, unless a line says otherwise.
- **Not in this PR**: a style that exists but is old, when nothing was added (`#11-forced-style-layout-flush-on-script-read`); a document in a frame that is not rendered (`#11-computed-style-in-unrendered-frame`); reads of `width`, `transform-origin`, `background`, `background-image` and `innerText`, which run a pass as today, for a detached element too.
- One PR of two commits: the function of §2 with its comparison, then the entrance of §4. The function has no user without the entrance.

## §0. What this PR decides

1. **The read resolves one path and publishes nothing.** For an element without a `ComputedStyle`, the styles from the document down to it are resolved with the function that the pass uses, and the last one answers. It changes no published style or box, no generated node, no animation record, and nothing that a pass compares (versions, the rows of `Inputs`, the publication). It may keep what is derived from the DOM as it is now, under a key that decides when it is derived again: the collected sheets, the list of their owners and the slot projections, as reads do today.
2. **The published styles and the published boxes stay those of one pass.** The engine's own users of boxes (hit tests, the caret, layout observers, lazy frames, fragments, lists) rest on that. A design that ran the style half of a pass broke it, and every user would have had to be found; that design is dropped.
3. **Two marks say what such a read left open.** Today it runs a whole pass, so every style and box that script reads next is as new as that read. The first mark says that styles are answered by their paths; the second says that the boxes owe a pass. They end at different times (§4).
4. **The path starts at the document, not at the nearest styled ancestor** (§2.2).

## §1. Where things live

| File | Symbol | Change |
|---|---|---|
| `crates/css/elidex-style/src/walk/traversal.rs` | `enter`; `resolve_path` (NEW) | `enter` takes from its caller what is done with the style: the walk of a pass writes it, `resolve_path` keeps it. The rest of entering (sheets of the scope, slot rules, host sheet, font and display context) is one function for both |
| `crates/css/elidex-style/src/walk.rs` | `resolve_style` (NEW), `overflow_source` (NEW) | the parts of `resolve_and_attach_style` and `propagate_root_overflow` that write nothing, used by both |
| `crates/css/elidex-style/src/lib.rs` | `resolve_style_path` (NEW), `StyleInputs` (NEW) | the entrance next to `resolve_styles_with_compat`; both take one value with the sheets, hints, viewport, media and base; `keeps_auto_minimum` takes the styles of the ancestors from the caller |
| `crates/script/elidex-script-session/src/session.rs` | `LayoutReader`, `SessionCore` | the caller says what it needs: a style, boxes that are as new as the last answered style, or a pass |
| `crates/dom/elidex-dom-api/src/computed_style.rs` | `GetComputedStyle` | §4 |
| `crates/dom/elidex-dom-api/src/element/layout_query.rs` | box members | §4 |
| `crates/dom/elidex-dom-api/src/cssom_collect.rs` | `SheetElements` (NEW), `collect_with_registry` | the elements that can own a sheet, in tree order, kept on the document with the version of its tree. The collection of a pass and of a read is the one function, and the only writer. What each owner has (its version, source, location, registry) is compared at every collection, as today. The walk keeps its own stack |
| `lib.rs` | `ScreenRead` | answers the three needs with the viewport, media, registry and mode it holds; for a path it collects the sheets and takes the base URL at each read, as a pass does, so a rule changed just before the read counts |
| `screen.rs` | `AnsweredByPath` (NEW), `BoxesOwed` (NEW) | the marks, components on the document; `Screen::begin` removes them |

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
| sheets of the document, base URL | collected when the pass begins | collected at the read, by the same function |
| hints, media, mode | arguments | the same values, held by `ScreenRead` |
| implicit list counters | written into the style after the cascade | the same function |
| `::before` and `::after` nodes of the element | removed before its cascade | they may still be there; they are text nodes, so sibling and child matching passes over them, and `:empty` counts authored text only (`matches_empty`) |
| overflow of `html` and `body` | moved to the viewport after the walk | the pure part of `propagate_root_overflow`; both are on every path that needs it |

Elements under `display: none` get a style in the pass (the walk enters them), so they are read like others.

Two contexts of the pass depend on what it entered before and not on the path: the limit that the pass sets on the CSS of all shadow trees together, and whether an earlier assigned sibling of a slot could be entered in a damaged tree. A page that meets one of them can get another value from its path than from the pass (§5, 3 and 4). For every other element the two are equal.

### §2.2 Why from the document

Starting at the nearest styled ancestor would inherit from the last pass. Today the read runs a pass, so after `parent.style.color = 'red'; parent.append(e)` the color of `e` is red. It has to stay red. The published style of an ancestor also differs from what its children inherit in the pass, where an animation was sampled into it or its overflow went to the viewport. From the document, neither case exists. The cost is one cascade for each ancestor, against one for each element of the page.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSSOM §7.2 | step 5 | declarations hold the resolved value | `GetComputedStyle` | no: an old style without a mark is a defect against the spec, received by `#11-forced-style-layout-flush-on-script-read` | yes |
| CSS Transforms 1 §4 | `transform-origin` | the used value for a transformable element | `needs_screen_geometry` | unchanged | yes |
| CSSOM §9 | used-value properties | `width`, `transform-origin` need layout | `needs_screen_geometry` | unchanged | yes |
| CSS Shadow 1 §4.1 | flat tree | inheritance along the flat tree | `resolve_path` | yes | yes |
| CSS Transitions 1 §3 | style change event | the baseline is that of the last event | none: the path writes no style | unchanged | no |
| CSSOM View §6 | `client*` | boxes of the last layout, or of the entrance | `layout_query.rs` | no: same receiver as the first row | yes |
| CSSOM View §7 | `offset*` | the same | `layout_query.rs` | no: the same | yes |

## §4. What a read does

| Mark | Set by | Removed by |
|---|---|---|
| `AnsweredByPath` | a style read that resolved a path | the pass of a frame |
| `BoxesOwed` | a style read that resolved the path of an element without a `ComputedStyle` | every pass |

A pass for boxes leaves the first mark, because it can give a style to an element that script then changes and reads for the first time; today that read is what runs the pass.

| Read | No mark | With marks |
|---|---|---|
| style, element without `ComputedStyle` | path, set both | path, set both |
| style, element with one | the component, as today | `AnsweredByPath`: path; an element with an effect of its own (§4.1): what `BoxesOwed` asks for, then the component |
| `width`, `transform-origin`, `background`, `background-image`, `innerText` | as today | as today |
| box members (§4.2) | as today: the boxes of the last layout | `BoxesOwed`: the entrance of today, then the boxes |

### §4.1 Animations

Samples are written into styles after the cascade. An element without a `ComputedStyle` has no running effect, so its path needs none; the pass, too, lets children inherit the style without the sample. An element with an effect of its own (`has_active`: running, paused or filled) answers with its published style, because its sample is written only there, and a pass that is owed runs first. When `#11-animation-sampled-value-dependency-reads` lets children inherit a sample, the condition grows to the ancestors; a cell of P1 turns red then.

A read starts no transition, today and after this PR. Today it takes the baseline of the frame before its pass changes the styles. The path changes none, so the frame takes the baseline itself, from the same styles.

### §4.2 Box members

Script can reach `offsetWidth`, `offsetHeight`, `offsetTop`, `offsetLeft`, `offsetParent`, `clientWidth`, `clientHeight`, `clientTop` and `clientLeft`. The other box readers in `layout_query.rs` have no member in the VM yet and get the same line.

### §4.3 Passes against today

`BoxesOwed` is set only where today's read ran a pass, and that pass laid out, because an insertion moves the authored revision. For a sequence that adds elements, reads their style and then reads boxes or draws, with no removal in between, the first pass after it takes the place of the one that today's read ran, so neither styles nor layouts become more. Two sequences are outside that statement:

- An element is added, read, removed, a box is read, it is inserted again and read. Today it keeps the style of the first read. Here the box read runs its pass while the element is away, so the second style read sets `BoxesOwed` again. That is one layout more.
- How many layouts are saved up to the first picture depends on the page: where today's reads leave boxes that the frame can keep, the frame lays out here and did not there.

## §5. Known differences

1. **The engine's own users of boxes** see the last pass until the next update, as after any script that changed the tree and read nothing. Today a style read of a new element happened to refresh them. Two examples: an observer callback inserts a spacer and reads its `display`, and the intersection observers of the same update still see the boxes before the spacer; a mouse listener does the same, and the caret goes where the text was shown. Accepted until `#11-forced-style-layout-flush-on-script-read`.
2. **A width that is changed and changed back in one script.** A new element has the width 100, its `display` is read, the width is set to 200, `offsetWidth` is read, the width is set back to 100, `offsetWidth` is read again. The base answers 100 and 100, because it never sees the 200. This PR answers 200, which is right, and then 200, which is old: the pass took the mark away. Accepted until the same slot, whose acceptance tests take this example.
   The same holds where the pass for the box gave an element its style, and script changes the element, reads its style and then a box: the style is the new one, the box is that of the pass. No test here fixes a value of this kind.
3. **The limit on the CSS of all shadow trees.** The pass counts the trees in the order in which it enters them, and leaves out rules once the limit is reached. The path counts the trees on the path, so it can have a rule that the pass left out.
4. **An element that the pass cannot enter** in a damaged tree has no style after a pass and reads as the empty string today. The path answers with a style.
5. **An effect that stands still, and a color that is changed and changed back.** An element has a paused or filled effect on its opacity. A new element is read, the color of the first is changed, a box is read, the color is changed back and read. The base never publishes the color in between; here the pass for the box did, and the element answers with its published style because of its effect. Accepted until `#11-animation-sampled-value-dependency-reads` and `#11-forced-style-layout-flush-on-script-read`.

## §6. Tests

| Cell | Page and acts | Expected | On the base |
|---|---|---|---|
| P1 | the elements reached through the flat tree are listed; after the cascade and before the samples each is resolved by its path | equal to its `ComputedStyle`; an element without one fails, and so does one without a path (the pages meet neither exception of §2.1); `min-width` and `min-height` also compared as text | new |
| P1b | two documents of the same page, a parent and a sheet changed after the pass; one resolves by path, the other runs a pass | equal, so a path that reads a published style fails | new |
| P1 pages | nested blocks 200 deep; `rem`, `em` and `lh`; custom properties; `@media`; hints; lists; tables with `th`; `display: none` and `contents`; flex and grid items; `overflow` and `overflow: inherit` on `html`, `body` and a child; generated nodes; shadow trees with `:host`, `::slotted()`, nested and forwarded slots, fallback; an element below an ancestor with a running animation; the own pages of the site rounds | | |
| P2 | a read of a new element, with a cold sheet cache and with a warm one | styles, boxes, generated nodes, both revisions, the rows of `Inputs`, the publication, `UsesDocumentBase`, `SinceLayout`, `BeforeChange` and the animation records are as before the read | red |
| P2b | the same page twice, one with a read before the pass | the output of the pass is the same | new |
| P2c | a rule is changed, added or removed through the sheet and through the text of `style`, right before the read of a new element | the value of the new rule, pass 0 | red by count |
| P3 | add an element, read `display`, `color`, `min-width` in a flex container; twice | pass 0, right values | red by count |
| P4 | after `parent.style.color` changed: the color of a new child, then of a styled sibling | the new color, pass 0 | red by count |
| P4b | A added and read, B added, a box read, B changed and its color read; the same after a frame | the new color; after a frame as on the base | values |
| P5 | add an element, read `display`, then each box member on a page of its own, of the new element and of one it moved | the values of the base, one pass | values |
| P6 | as P5, with a tree change before the member; then a member, a change, a member with no style read between | the values of the page at the first member; the second as on the base | red; values |
| P8 | a transition on an old element, a read of a new one, frame | it starts once, in the frame, from the style of the last frame | values |
| P9 | an effect on an element (running; paused with a negative delay and no fill; filled; a transition), a read of a new one, then of that one and of its child | the sampled value; for the child the value of the pass | values |
| P10 | passes and real layouts for: reads in a row; read, box member, frame; read, `width`; read, state change, box member, frame | not more than the base in either number | record beside the base |
| P10b | the removal sequence of §4.3 | one layout more than the base, and no more | record |
| P10c | many elements added at once and each read once; one leaf read again and again; chains of doubling depth; a tree collected again and again without a change, and after one; a page with many links that have not loaded, and one new element read again and again | cascades and parses grow as §6.1 says; the nodes visited for the owners of the sheets are those of one walk for each version of the tree | record beside the base |
| P11 | no renderer; a detached element; an element outside the flat tree | the empty string | values |

Mutations that must turn a cell red: the path writes a style (P2); the path starts at the nearest styled ancestor (P4); no scope change at an assigned node, no slot rules, no font context of the root, no box parent (P1); `BoxesOwed` not set, or not asked (P5); `AnsweredByPath` not set, or removed by a pass for boxes (P4b); `BoxesOwed` not removed (P10); the sheets of the last pass are used (P2c).

P5, P8, P9 and P11 keep what the base does; P2 to P4 are the ones that show the change.

**Measured before and after** on one own page (400 rows, six added elements, each read once), up to the first picture: passes, real layouts and seconds, each on its own.

### §6.1 Cost of a read

One cascade for each ancestor, and one parse of the sheet of each shadow host on the path. A chain of N elements that is read at each level costs N² cascades in all. Today it costs N passes over the page where each element is added and read before the next one is added; where the whole chain is there before the first read, that read runs one pass and the others find a style. For many elements that are added at once and each read once, today the first read runs a pass and the others collect nothing; here each read goes through the elements that can own a sheet and resolves its path. These elements are the `style` elements and every `link`, also one of another kind or one that has not loaded, so R reads cost R times their number. The tree is walked for them once, because no read moves its version. The numbers of P10c go into the PR.

## §7. Landing

- The rule index of `elidex-css` and the cascade key change `cascade/mod.rs` in the same time. This PR changes `walk.rs` and `traversal.rs` and calls the cascade as it is.
- `getBoundingClientRect` is being rewritten in `layout_query.rs`; whichever lands second keeps the line of §4.2.
- `#11-forced-style-layout-flush-on-script-read` can answer a style read by its path where the element has no effect of its own.
- A plan that adds size container queries must say that the path needs the layout of the container.
