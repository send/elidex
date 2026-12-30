# A read of a style runs style and leaves layout for later

- **What gets better**: a page whose script adds elements and asks for their style (`getComputedStyle(e).display`) no longer waits for a layout of the whole page at each such read.
- **Base for every code cite**: `e5197bdc9` (`origin/main`). Paths are under `crates/shell/elidex-shell/src/` unless they start with `crates/`. Everything here was read, not run, unless a line says otherwise.
- **Not in this PR**: styles that exist but are old (`#11-forced-style-layout-flush-on-script-read`); style of the added subtree only; a document in a frame that is not rendered (`#11-computed-style-in-unrendered-frame`).
- One PR. It changes when a pass runs, not what a pass computes.

## §0. What this PR decides

1. **One entrance, and the caller names what it needs.** `LayoutReader::refresh` and `SessionCore::refresh_layout` take a required argument, `ReadNeeds` (NEW), with three values and no default:
   - `Style`: the styles are those of the present inputs.
   - `BoxesOfStyles`: the boxes are not older than the styles that are there now.
   - `Layout`: the boxes are those of the present inputs.

   For a property of `getComputedStyle`, `elidex_style::needs_screen_geometry` alone decides between `Style` and `Layout`. The box members use `BoxesOfStyles`.
2. **A read that needs `Style` never touches `Published`.** It leaves its own facts in a second component, `StylesAhead` (NEW), on the document. `StylesAhead` is there exactly while the styles on the nodes are newer than the boxes.
3. **Whoever needs boxes asks `StylesAhead` first.** Today such a style read also lays out, so what follows it sees new boxes. That must stay true (§4).
4. **A layout that was put off runs alone** when the styles are still current, so the two halves together cost no more than the one pass of today.

Why a second component and not a second field: with `StylesAhead` absent, every question about `Published` is the one asked today. All new behaviour needs the component to be present.

## §1. Where things live

| File | Symbol | Change |
|---|---|---|
| `crates/script/elidex-script-session/src/session.rs` | `ReadNeeds` (NEW), `LayoutReader`, `SessionCore::refresh_layout` | the argument of §0; the answer "does the property apply to the box" moves to the caller that reads such a property |
| `crates/dom/elidex-dom-api/src/computed_style.rs` | `GetComputedStyle` | the condition for a refresh is unchanged; it passes `Style` or `Layout` |
| `crates/dom/elidex-dom-api/src/element/layout_query.rs` | `offset*`, `client*`, `getBoundingClientRect`, `getClientRects`, `scrollWidth`, `scrollHeight`, `scrollIntoView` | pass `BoxesOfStyles` before reading a box |
| `screen.rs` | `StyleFacts` (NEW) | the part of `Published` that says what the styles were made from: `generated`, `screen`, `inputs`, `overflow` |
| `screen.rs` | `StylesAhead(Option<StyleFacts>)` (NEW) | `None` when the inputs cannot be compared (`Inputs::eligible`) |
| `screen.rs` | `Screen::current`, `Screen::styles_current` (NEW), `Pass::finish_style` (NEW), `Pass::finish`, `unpublish` | §2 |
| `lib.rs` | `ScreenRead` | the three needs; the put-off layout |
| `task_turn.rs`, `content/update.rs`, `content/scroll.rs` | `needs_update`, `settle_backgrounds`, the first scroll | §4.2 |
| `screen/check.rs` (test only) | `Rerun` | a reuse for `Style` runs style again and compares the styles |

## §2. The states, and who moves between them

| State | `Published` | `StylesAhead` | Meaning |
|---|---|---|---|
| S0 | absent | absent | nothing to compare with (load, print, inputs not comparable) |
| S1 | present | absent | styles and boxes are of one pass (today's published state) |
| S2 | as it was | `Some(facts)` | styles are of `facts`; the boxes are older |
| S3 | as it was | `None` | as S2, and the styles must be made again at the next question |

| Event | What happens | Next state |
|---|---|---|
| style read, `styles_current` | nothing | same |
| style read otherwise | `begin` without taking `Published`, samples, `finish_style` | S2 or S3 |
| `Layout` or `BoxesOfStyles` in S2 with `styles_current` | the layout half only: `finish` with the facts of `StylesAhead` | S1 |
| `Layout`, or a frame, otherwise not `current` | the whole pass of today; it takes both components | S1 or S0 |
| `BoxesOfStyles` in S0 or S1 | nothing | same |
| `BoxesOfStyles` in S3, or in S2 when the inputs moved | the whole pass: layout must not meet a node that has no style yet | S1 or S0 |
| `unpublish` (print styles) | `Published` goes; `StylesAhead`, if there, becomes `None` | S0 or S3 |

- `current` (boxes) = `StylesAhead` absent, and the question of today.
- `StylesAhead` is how the record of the boxes says which styles it stands on: absent, the ones that are there.
- `styles_current` = in S1 the question of today with `FrameDuties::Open`; in S2 the same comparisons with the facts of `StylesAhead`; else false.

### §2.1 Invariants and where they meet

- **I1 Boxes**: `Published` describes the last layout. Only a pass that ends in `finish` writes it or takes it.
- **I2 Changes since layout**: `SinceLayout` compares with the styles that the last layout saw. Only `finish` settles it.
- **I3 Styles**: the styles on the nodes are those of the present inputs whenever `styles_current` says so.
- **I4 Baseline**: `BeforeChange` holds the styles of the last frame. Only a frame starts transitions and animations.
- **I5 Box readers**: nobody reads boxes or builds a list in S2 or S3 without first leaving it, except the readers named in §4.3.

| Pair | Where they meet | What holds | Cell |
|---|---|---|---|
| I1 × I2 | layout, style read that widens a box, frame | `finish_style` does not settle, so `style_outputs_changed` is true and the frame lays out | T3 |
| I1 × I3 | hover on, style read, hover off, frame. No revision counts a state, so the inputs of `Published` match again while the styles are those of the hover | `StylesAhead` is present, so `current` is false | T5 |
| I1 × I4 | style read, then a frame with equal inputs | the frame is a whole pass with duties `Done` | T7 |
| I1 × I5 | style read, then a box read | `BoxesOfStyles` leaves S2 | T4, T6 |
| I2 × I3 | style A, layout, style B, style A | the value that layout saw stays in `SinceLayout`; the comparison at the end finds it equal, so the boxes are kept | T8 |
| I2 × I4 | samples are written in a style read | `edit_style_output` keeps the value that layout saw | T7 |
| I2 × I5 | print between a style read and a frame | `Published` is gone, so the next pass lays out whatever `SinceLayout` says | T9 |
| I3 × I4 | an animation exists, also a paused or filled one | the inputs are not comparable, S3: each such read runs style again, as today, and never layout | T10 |
| I3 × I5 | the tree changes between the style read and the box read | the styles are not current, so the whole pass runs | T6 |
| I4 × I5 | an observer callback reads a style while an animation runs | the page asks for an update; the list is not built from the old boxes | T11 |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSSOM §7.2 `getComputedStyle()` | step 5 | declarations hold the resolved value | `GetComputedStyle` | no: an existing old style is a defect against the spec, received by `#11-forced-style-layout-flush-on-script-read` | yes |
| CSSOM §9 Resolved Values | used-value properties | `width`, `transform-origin` need layout | `needs_screen_geometry` | unchanged | yes |
| CSS Transitions 1 §3 | style change event | the baseline is that of the last event | `capture_before_change` | no: a read does not start transitions, as today; the frame does | no |
| CSSOM View §6 | `client*` | boxes of the last layout, or of a put-off one | `layout_query.rs` | no: same receiver as the first row | yes |
| CSSOM View §7 | `offset*` | the same | `layout_query.rs` | no: the same | yes |

**Breadth**: K=3 specs, M=5 rows. Single PR.

### §3.1 User-input touch audit

No new input reaches the engine. A page can now cause a style pass without a layout, never more layouts than before.

## §4. Who reads the boxes

### §4.1 Script

Only three reads lay out by themselves today: `getComputedStyle` of `width` and `transform-origin`, `innerText`, `outerText`. Script can also reach `offsetWidth`, `offsetHeight`, `offsetTop`, `offsetLeft`, `offsetParent`, `clientWidth`, `clientHeight`, `clientTop` and `clientLeft`, which read the last boxes. After a read that styles a new element these are right today, for that element and for others it moved. They pass `BoxesOfStyles`, which does nothing unless a style read put a layout off. The other handlers of `layout_query.rs` have no member in the VM yet; they get the same line, so that they are right when they do.

Cost against today, for any script: layouts are at most as many, because each `BoxesOfStyles` that lays out follows a style read that would have laid out. Styles are at most as many, plus one where the tree changed between the style read and the box read.

### §4.2 Lists built without a pass

A style pass makes the nodes of `::before` and `::after` anew, so in S2 they have no boxes. A list built then loses them.

| Caller of `rebuild_screen_list` without a pass | In S2 or S3 |
|---|---|
| `content/event_loop.rs`, only pixels changed | `needs_update` is true, so the update runs instead |
| `content/iframe/render.rs`, only pixels changed | the same |
| `content/update.rs`, `settle_backgrounds` | sets `update_due` and builds nothing |
| `content/scroll.rs`, the first scroll away from 0 | `BoxesOfStyles` first |

`needs_update` gains the condition "styles are ahead". It cannot repeat for ever: the update ends in S1 or S0.

### §4.3 Readers that stay as they are

Hit tests, the origin of mouse events, lazy frames and scrolling to a fragment read the boxes of the last layout, today also after script changed the tree. The update that `needs_update` asks for gives them the new ones. The layout observers collect right after the layout of the update.

## §5. Elements that get no style

The style walk gives a style to every element it enters, also under `display: none`. It leaves one out where it stops, at a slot cycle or in a damaged tree. Such an element is read as the empty string. In S1 and S2 a second read of it does nothing (T2). In S3 it runs style again.

## §6. Tests (each red on the base, unless marked)

| Cell | Page and acts | Expected |
|---|---|---|
| T1 | add an element, read `display`, `color` | style 1, layout 0, right values |
| T2 | the same read again; an element that gets no style read twice | style 0, layout 0 |
| T3 | change a class that widens a box, add an element and read its `display`, frame | the frame lays out; the list has the new width |
| T4 | after T1, read `width` | layout 1, style 0, the new width |
| T5 | hover on, style read, hover off, frame | the styles without hover; the list equals that of a new page |
| T6 | after T1, each of the nine members, on the new element and on one it moved; again with a tree change between | the values of today (green on the base) |
| T7 | a transition, two style reads, `width`, frame | the transition starts once, in the frame, from the style of the last frame (green on the base) |
| T8 | style A, layout, style read of B, back to A, frame | the boxes are kept |
| T9 | style read, print, frame | the frame lays out |
| T10 | a filled animation, two style reads | style 2, layout 0 |
| T11 | `::before` text, a running animation, an observer callback that reads a style | the text stays in every list |

The check of every reuse (`screen/check.rs`) is on in all shell tests and also covers the new reuse.
Mutations that must turn a cell red: `finish_style` settles (T3); `current` ignores `StylesAhead` (T5); a style read takes `Published` (T8); no `BoxesOfStyles` in one member (T6); no condition in `needs_update` (T11).

**Measured before and after** on one own page (400 rows, six added elements, each read once): passes, layouts and seconds up to the first picture.

## §7. Landing

- Other PRs in the same files: none known in `screen.rs`. `getBoundingClientRect` is being rewritten in `layout_query.rs`; whichever lands second keeps the `BoxesOfStyles` line.
- `#11-forced-style-layout-flush-on-script-read` widens the condition for calling the entrance, turns every `BoxesOfStyles` into `Layout`, and deletes that value.
- A plan that adds size container queries must say that a style read of an element that depends on a container needs the layout of that container (`needs_screen_geometry` is where that goes).
