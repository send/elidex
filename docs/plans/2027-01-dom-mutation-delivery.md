# DOM mutation delivery: a consumer that keeps components lives as long as the DOM

Status: plan, revised after the structural review and before implementation. Slot:
`#11-unbound-attribute-writes-bypass-consumers`. Lane: DOM/form.
Every path and symbol is at `7a625a5aa` (main) unless it names another revision; a symbol or path marked (NEW) does
not exist at that revision. A cell marked **[read]** was read in the code and not run. Landed since: PR S (#1748),
PR 0 (#1750) and the state of controls in template contents (#1763), so each later PR reads its sites again at its
own base.
This plan is the prerequisite of the form owner plan (`#11-form-owner-ecs-component`), and it states what child C4 of
[2026-12-vm-unbind-held-object-state.md](2026-12-vm-unbind-held-object-state.md) restates against it (§7).

## §0. The rule and what changes

**The rule.** Every DOM mutation reaches every mutation consumer, in one fixed order.

**The shape.** The consumers are of two kinds, and the kind is decided by two facts about a consumer, not by a list:

- (i) its state is a component in the World, and not a row or a queue of a `Vm`;
- (ii) a write of the render pass leaves it where the reference leaves it: for the same first state and the same
  sequence of operations, every value a page can read and every effect still pending is equal to that of the
  reference arrangement of §1.3, at the end of the pass and at the next read, with nothing derived in between.

A consumer for which (i) and (ii) both hold, and which has the cells of §1.3 to show (ii), is in the **document
group**: its system is installed once in the World and stays until the World is dropped. Every other consumer is
in the **binding group**, whose lifetime belongs to the `Vm`. A consumer that is in doubt goes to the binding
group, and (ii) is not loosened to let one through. Both groups remain after this plan and after C4; C4 changes
the lifetime of the binding group only.

All nine are fields of one composer, `ConsumerDispatcher`
(`crates/script/elidex-js/src/vm/consumer_dispatcher.rs`). After this plan:

| | Document group | Binding group |
|---|---|---|
| Members | canvas, script element (PR 1); form control creation (PR I, §1.5) | live range, NodeIterator, base URL, form control (without its creation arms from PR I on), event handler attributes, insertions, custom elements |
| Composer | `DocumentConsumers` (NEW), crate `elidex-dom-consumers` (NEW, §1.5) | `ConsumerDispatcher`, where it is |
| Installed | once per World (§1.5) | by the `Vm`'s bind; its lifetime is C4's subject |
| State of a new Document | by the creation event of its root, or, for a root without one, by one initialization of that Document (§1.5) | the binding's own passes |

Form control is in two parts until PR 2. Its work at a creation event (`SubtreeCreated`) is a consumer of its own in
the document group from PR I on, because the render pass sends no such event. Its other arms stay in the binding
group: (ii) does not hold for them while the render pass moves an author's node. They move when that write is gone (BX-4 of `#11-render-constructs-in-dom-tree`), in PR 2, with the same cells
(§1.3, §6). Event handler attributes move by a plan of their own under this slot, after PR I (§1.5).

Not in this plan: the lifetime of the binding group (C4, after BX-3 and BX-4); taking the writes of the render
pass out of the DOM tree (that program); a mechanism that mutes a consumer while the render pass runs (rejected:
it is a second mechanism for what that program repairs at the writer).

## §1. Design

### §1.1 Why two lifetimes, and why they are final

A component is a fact of an entity. The system that keeps it must run for as long as the entity can change, and a
`Vm` being bound is not a fact of the entity **[principle: ECS-native first; Layering mandate]**. A row in a
`Vm`'s table can exist only while the `Vm` does, so its consumer follows the `Vm`.

Until BX-3 and BX-4 land the render pass writes the DOM tree in three ways. **P**: it destroys and rebuilds the
`::before` / `::after` entities of an element at a style resolution (CSS Pseudo-Elements 4 §4.1;
`crates/css/elidex-style/src/pseudo.rs:17`, `:80-:86`). Table fixup (CSS Tables 3 §2.2) puts an anonymous wrapper
into the tree and moves an author's node under it with `insert_children_before`
(`crates/layout/elidex-layout-table/src/fixup.rs:235`, `:452`), which is a `Remove` and an `Insert` of that node:
**W**, the wrapper is under the node's own parent, so the node's ancestors are the same but for the wrapper; **F**,
the wrapper is under another parent (the `foreign` branch, `fixup.rs:194-:199`), so the node loses and gains
ancestors. None of the three is a DOM mutation. A consumer whose reaction cannot be undone (a boundary point
collapsed by a remove, a queued callback) must not hear them, which is why the binding group waits for BX-3 and
BX-4. Whether a consumer of components may hear them is fact (ii), and it is shown by cells, not assumed: a
consumer that decides again from the tree can still arrive somewhere else than the reference, because between the
`Remove` and the `Insert` the node is out of the tree.

### §1.2 Each consumer and its group

Order today (the `dispatch` of `ConsumerDispatcher`): live range, NodeIterator, base URL, form control, event handler
attributes, canvas, script element, insertions, custom elements.

| Consumer | State, and where it is | (i) | (ii), by reading, and the code | Goes to |
|---|---|---|---|---|
| live range (`LiveRangeBridge`, `crates/dom/elidex-dom-api/src/range/live.rs`) | boundary points in the `Vm`'s registry | no | no: a remove collapses a boundary and an insert does not bring it back | binding |
| NodeIterator (`NodeIteratorAdjuster`, `crates/dom/elidex-dom-api/src/traversal/node_iterator.rs`) | reference and pointer in a table shared with the `Vm` | no | no: the pre-remove steps move the reference | binding |
| base URL (`BaseUrlMaintainer`, `crates/dom/elidex-dom-api/src/element/document_base.rs`) | `BaseFrozenUrl` on a `base`, `DocumentBaseUrl` on the Document | yes | **no [read]**: the value frozen at the parse is history, so it cannot be derived again from the tree; an F move can also change which `base` is the first | binding (§7, §8 Q2) |
| form control (`FormControlReconciler`, `crates/dom/elidex-form/src/reconciler.rs`) | `FormControlState`, the option and select state of `elidex-form-core` | yes | **no while W and F exist**. The absence guard is inside `handle_insert` only (`reconciler.rs:146-:156`); `update_nearest_selects` and `sync_child_text` run at every `Remove` and `Insert` (`:47-:55`), and between the two the node has no `select` or `textarea` above it. The W and F cells of §1.3 | binding; document in PR 2, after BX-4 |
| form control creation (`FormControlCreation` (NEW), PR I; at the base it is the `SubtreeCreated` arm of the row above) | `FormControlState`, the option and select state, of the nodes of a new root | yes | expected yes **[read]**: its only arm is `SubtreeCreated`, which only a clone and the close of a take window send; an anonymous wrapper and a pseudo entity come from neither | document (PR I) |
| event handler attributes (`EventHandlerAttributeConsumer`, `crates/script/elidex-script-session/src/event_handler_consumer.rs`) | `EventListeners`, the markers `HandlerAttrsProcessed` and `PreBindHandlerAttrsProcessed` | yes, once the removal notices are settled (§1.5) | expected yes **[read]**: no arm for `Remove`; the `Insert` arm walks the subtree and skips a processed element; a pseudo entity is a Text node and an anonymous wrapper has no attributes. Holds only if every author's element is processed before the pass (§1.5) | binding; document by its own plan (§1.5) |
| canvas (`CanvasReconciler`, `crates/api/elidex-api-canvas/src/component.rs`) | `Canvas2dContext` | yes | expected yes **[read]**: its only arm is `AttributeChange` of `width` / `height`, and the render pass writes no attribute of an author's node | document (PR 1) |
| script element (`handle_mutation`, `crates/dom/elidex-script-element/src/consumer.rs`) | `ScriptState` | yes | expected yes **[read]**: arms for `AttributeChange` of `async` and for `SubtreeCreated` only; an insertion does no work here (preparing a script is the next row, which stays) | document (PR 1) |
| insertions (`Insertions`, same file) | entries in `ScriptLists` on the Document, drained by the `Vm`; a stamp shared with the reaction queues | no: the drain and the stamp are the `Vm`'s | no: an entry is a request to prepare a script | binding |
| custom elements (`CustomElementReactionConsumer`, `crates/dom/elidex-custom-elements/src/consumer.rs`) | an element's reactions in its `CustomElementState` (a component; `crates/dom/elidex-custom-elements/src/reaction.rs`); which elements have reactions (`ElementQueues`) and the registry are with the `Vm` | in part | no: a queued callback runs | binding |

A later consumer is placed by the same two facts and needs its own cells to enter the document group. This
includes a consumer of another plan (§7): it shows (i) and (ii) for itself, in its own plan.

### §1.3 The cells of (ii)

One cell per consumer that moves, per kind of render write and per timing, in
`crates/shell/elidex-shell/src/render_constructs_cells/delivery.rs` (NEW), beside the cells of the
render-constructs program, because the writes must come from the real style and layout passes and not from a
fixture that imitates them.

- **The reference.** A twin World with the same first state and the same sequence of operations, whose consumers
  are arranged as at the base revision: the consumer under test is a field of the binding composer, and nothing
  is derived again after the pass. The twin is built by the cell (a test-only composer); the product gets no
  switch that mutes a consumer (§0). It is arranged so from before its first bind: it gets the initialization of
  the base revision and none of the new one, and the World under test gets the new one only.
- **Two timings.** The reference is taken at two timings of the pass: **T-out**, the pass runs between two
  brackets; **T-in**, the pass runs inside a bracket. The World under test is run at the same two timings. A
  read of a box does not by itself make layout run, so a T-in cell starts the pass with a read whose value
  depends on boxes (`innerText`, or a `getComputedStyle` value that needs them) and asserts, as every cell does,
  that the write happened.
- **What is compared.** Values a page can read through the script API (a control's value, selectedness and
  default; whether and how often a listener runs; a bitmap's size and pixels; how often a script is prepared) and
  effects still pending (queued tasks and microtasks, entries waiting to be prepared, removal notices). They are
  read at the end of the pass and again at the first script read after it in a later bracket, before anything is
  derived again. Pending effects are also read before the unbind of the bracket they arose in, because an unbind
  empties some of them. An identifier (a listener's, an entity's) is compared before and after inside one World,
  never by its number across the two.
- **Kinds of write, kept apart.** P, W and F of §1.1, one cell each. Each cell asserts that the write happened to
  its subject: the generated text or the anonymous box exists, and the common counter of §6 PR 0 recorded the
  event for the subject node with the old and the new parent (`Remove` from one, `Insert` under the other; for P,
  the pseudo entity under its element). A cell without that event fails; it does not pass empty.
- **Two controls, and both are needed.** *Of the move*: the write of the render pass happened to the subject (the
  item above). *Of the consumer*: in the same World, a write to which this consumer reacts is made by script, is
  counted by the same counter, and changes the state as the specification says: for a canvas with a drawn bitmap,
  `width` set to the value it has clears it (HTML §4.12.5); for a `script` made by script, `async` is added and
  removed, and `async` reads false afterwards (HTML §4.12.1); for form control creation (PR I), a fragment with an
  `input` gives the `input` its state; for form control (PR 2), an `option`
  is inserted and the selectedness follows. A move by itself makes canvas and script element do nothing, so a cell with the
  first control only would stay green without the consumer. Each PR that moves a consumer shows once, by taking
  the consumer out of the composer, that the second control of each of its cells turns red.
- **State with history.** Each cell is run with state that no derivation can produce (a dirty value and a
  selection in a text control, a selectedness chosen by script, a drawn bitmap, a handler set through the IDL
  attribute) and without it.
- **Once.** For a consumer that works at an insertion: a second pass, and a second move made by script, do the
  work zero more times (processing of handler attributes, counted by the marker and by the listener's identity;
  attach of `FormControlState`).
- **Differences.** Every value that is not equal to the reference at the same timing is a row of the cell's list:
  the value, and whether it equals the reference at T-out, at T-in, or neither. Each row gets one disposition,
  and none passes unlisted:
  (a) the consumer is changed so that it arrives at the reference's value;
  (b) the consumer stays in the binding group;
  (c) the difference is part of a gap that `#11-render-constructs-in-dom-tree` already holds, and the row shows
  the value is no worse than the reference's.
  A value is "no different" only if it equals the reference at **both** timings. A value that equals the
  reference at one timing and is worse than it at the other counts as worse.
  A consumer with a row left that is worse than the reference does not move.
- **E1 (from the tree), narrowed.** "State after the pass equals the state derived from the tree as it then is"
  is asserted only for a component that has an entry which computes it again from the tree. An entry that
  returns at a marker, or attaches only where state is absent, is not such an entry and shows nothing. At this
  revision that leaves the selectedness of a `select` (`settle_created_selects`); canvas, script element and
  event handler attributes have none, and their cells are the comparison with the reference and the two controls.
- **After BX-3 and BX-4.** When a writer is gone, its cells change form and stay: the pass sends zero events at
  the common counter, and the script control still counts. P cells change at BX-3, W and F cells at BX-4.

Cells by consumer:

| Consumer | P | W | F |
|---|---|---|---|
| canvas | an element with `::before` beside a canvas with a drawn bitmap | a canvas with a table display type and a drawn bitmap | the same, moved to another parent |
| script element | an element with `::before` beside a `script` made by script | a `script` made by script, with and without `async`, with a table display type; then `async` added and removed | the same; the entries of the insertions consumer are compared as a pending effect |
| form control creation (PR I) | `input`, `select` and `textarea` with state that has a history: the consumer is called zero times and every value is that of the reference | the same | the same |
| form control (PR 2) | `textarea`, `option` and `output` with `::before`: value, label and default | an `option` with a table display type in a `select` whose selection script cleared: `selectedIndex`, `value` | an `option` under a disabled `optgroup` with `display: contents` in a `select` with a table display type: its selectedness; a `textarea` with a table display type and text: its value |

The three W / F cells of form control are the reason it stays: each has a row that is worse than the reference,
so disposition (b) applies and (ii) is not loosened. Beside them stand the controls of the green side, cells of
the same shapes that have no row: the `textarea` after a value was typed; the `select` whose second option
script selected; a `select` and a `textarea` whose only render write is generated text (P); and a page that needs
no fixup, where the counter records no event. They show that a red cell is red for its own write and for nothing
else. All of them are checked in with this plan for the timing T-out, on PR 0's counter, the red three as
`#[ignore]`d tests naming the cell C-form of `#11-render-constructs-in-dom-tree`; PR 2 adds T-in.
After BX-4 the W and F cells have the zero-event form, and PR 2 moves form control with them.

A consumer that fails a cell after it moved goes back to the binding group in the PR that finds it, and the cell
stays as an `#[ignore]`d test naming the receiver. The rule reaches whatever depends on the consumer: a plan
whose prerequisite is "this consumer is in the document group" has its prerequisite unsupplied from then on, so
a consumer with such a dependent is not moved back alone — the two are settled in one change, and the edge to a
dependent is not opened before the cells are green. The form owner plan adds its own cells for the owner (§7); its
one stated difference (the parser's association does not survive an F move, the same value as before that plan)
is recorded on `#11-render-constructs-in-dom-tree`, and this plan makes no exception for it.

### §1.4 Two groups behind one chokepoint, and the order

`EcsDom` keeps one place from which events leave, `dispatch_event`
(`crates/core/elidex-ecs/src/dom/mod.rs:326`). Its slot becomes a pair, document and binding, each absent or
installed; an event goes to the document group first and then to the binding group. Each group is one typed
composer with its consumers as fields, so the order inside a group is the order of the fields and is visible at
compile time; the two share one re-entry counter and one restore guard. No list of subscribers and no
registration at run time is added **[principle: ECS-native first — systems in a fixed order, not an observer
registry]**. A single slot whose document composer calls an inner binding composer before and after its own
fields was considered and not taken: it keeps today's exact order by giving a type that must not know the `Vm` a
hole in the shape of the `Vm`'s consumers, for an order that nothing observes.

**Which pairs change sides.** Inside each group the relative order is today's. Across the groups:

R = live range, N = NodeIterator, B = base URL, F = form control, H = event handler attributes, C = canvas,
S = script element, K = form control creation (the creation events of F until PR I).

| Step | Pairs that change sides in this step | Of these, back in today's order | Pairs that differ from today after it |
|---|---|---|---|
| PR 1 | {C, S} × {R, N, B, F, H}: 10 | — | the same 10 |
| PR I | K × {R, N, B, C, S}: 5 | K × {C, S}: 2 | {C, S} × {R, N, B, F, H} and K × {R, N, B}: 13. K is before H, as F is today; K and F have no event in common |
| PR 2 | F × {R, N, B, C, S}: 5 | F × {C, S}: 2 | {C, S} × {R, N, B, H} and F × {R, N, B}: 11 |

The plan that moves H derives its own row, from the order it finds at its base.

The order of every pair above cannot be observed,
because no consumer of one side reads in a dispatch what the other writes, and no consumer may write the tree in
a dispatch (the re-entry contract of `MutationDispatcher`). **[read]**: the bodies of all nine at `7a625a5aa`,
by the lane and again, independently, in the review.

| Consumer | Reads in a dispatch | Writes in a dispatch |
|---|---|---|
| live range | the event's values; its own rows (it does not read the `EcsDom`) | its own rows |
| NodeIterator (`Remove` only) | the tree; its own rows | its own rows |
| base URL | the light tree, `href`, `AboutBaseUrl`, the encoding | `BaseFrozenUrl`, `BaseFrozenAtParse`, `DocumentBaseUrl` |
| form control | the tree, attributes, its own components | its own components; `ElementState`; the selection and selector versions; it removes `ClonedFrom` |
| form control creation (PR I) | the tree and attributes of the new root, which of its nodes have state, and for a clone the state of the source | the components of form control on the nodes of the new root; the selector state version of its Document; it removes `ClonedFrom` |
| event handler attributes | the tree, attributes, its markers | `EventListeners`, its markers, the removal notices |
| canvas | `width`, `height`, `PlaceholderCanvas` | `Canvas2dContext`, its dirty mark |
| script element | tag, namespace, `async` | `ScriptState` |
| insertions | tag, namespace, connectedness, whether the document is live | `ScriptLists`, the stamp |
| custom elements | the tree, `CustomElementState`, the registry | reactions in `CustomElementState`; `ElementQueues`; the state of a clone |

Insertions and custom elements share a stamp that orders their work; both stay in the binding group in today's
order. `git grep -n -e 'CustomElement' -- crates/dom/elidex-form crates/api/elidex-api-canvas
crates/dom/elidex-script-element crates/script/elidex-script-session/src/event_handler_consumer.rs` finds no read
of `CustomElementState` by a document-side consumer (2027-01-01; control: the same expression hits the comment at
`crates/dom/elidex-form/src/reconciler.rs:127`).

**The rule of direction.** A document-group consumer reads no state of the binding side in a dispatch: no row of a
`Vm`, and no component that a binding-group consumer keeps (`BaseFrozenUrl`, `DocumentBaseUrl`, reactions, and
`FormControlState` for as long as form control is there). Fact (i) alone does not give this, because the binding
side keeps components too. One exception, from PR I to PR 2: `FormControlState` is written by form control creation
at a creation event and kept by form control in the binding group at every other event. The two are divided by the
kind of the event, so no event is heard by both, and creation reads of that state only what an earlier event left:
whether a node of the new root has state, and the state of the source of a clone. The opposite read — a binding-group consumer reading, in a dispatch, a component that the
document group wrote for the same event — is allowed, and does not exist at this revision; the first one makes the
order of the groups something that is observed, and is written on the field and in §2 ORDER when it is added. Each
PR that moves a consumer, in either direction, re-derives from the code at its base every pair that the move makes
change sides (the second column of the table above, not only what differs from today) and adds a comment on the
field naming what it reads and writes.

**The three sites that ask the slot first.** `link_children` and `finish_insertion`
(`crates/core/elidex-ecs/src/dom/tree/mutation.rs:194`, `:209`) and `destroy_entity`
(`crates/core/elidex-ecs/src/dom/tree/teardown.rs:183`) ask the slot whether there is a receiver before
they compute connectedness. The question becomes "is either group installed, or is a dispatch running", in all
three; §4 measures it.

**Re-entry.** While an event is dispatched, to either group, both groups are out of the slot and the one counter is
not zero. A consumer of either group that writes the tree breaks the contract of `MutationDispatcher`: each of the
three sites and `dispatch_event` then reaches the counter's debug assertion. Work that needs a
write is queued by the consumer and done after the borrow of the `EcsDom` has ended.

### §1.5 The system, the initialization of a Document, windows

Two things have two lifetimes and are two functions.

**The crate and its layer.** `crates/script/elidex-dom-consumers/` (NEW). It is an assembly layer: above the dom
crates (`elidex-form`, `elidex-script-element`), the api crates (`elidex-api-canvas`) and `elidex-script-session`,
all of which it depends on; below `elidex-js`, `elidex-shell` and `elidex-navigation`, which depend on it. It is
not under `crates/dom/`, because a dom crate does not depend on api crates; `crates/script/` is the directory
whose crates already stand on both. It names no `Vm`, and since `elidex-js` depends on it, an edge back is a
dependency cycle that does not build. `ConsumerDispatcher` was put in the VM's crate for the same reason of
dependencies (its module comment); the binding composer stays there **[principle: Layering mandate]**.

**The system: once per World.** `DocumentConsumers::install` (NEW) puts the composer into the document slot of
an `EcsDom`. It is called once for a World, where the World's page document is finished after its parse:
`crates/shell/elidex-shell/src/pipeline.rs:523`, `:639`, `:746` and
`crates/shell/elidex-navigation/src/loader.rs:400` (`git grep -n -e 'finish_parsed_document(' -- crates`,
production hits, verified 2027-01-01), through one function of the new crate that those four call. It does not
walk the World and makes no state. A second install on one World is a bug and panics in debug builds.

**The state of nodes that were built without `Insert` events: one way for each root.** One state of one node is
derived by one way only. Which way it is depends on whether the root that was built has a creation event:

- **A root with a creation event** (`SubtreeCreated`, sent at the close of the take window it was built in, or by a
  clone): the consumers of the document group derive the state in their arm for that event, for the nodes of that
  root. These are the roots of a fragment parse, the `head` and `body` of a `DOMParser`
  result, and clones. `initialize_document` is not called for them.
- **A root without one** (the parse of the page's document, which runs before the install):
  `initialize_document` (NEW, PR I) derives it, once, for the nodes of that root. It never queries the whole World
  and never replaces state that exists.

**The nodes of a root** are the root itself and its descendants, those in shadow trees included, and the contents of every `template`
among them, and so on down. The contents of a `template` are in the tree of an inert Document that other templates
share (HTML §4.12.3), so the boundary is not "the same node document": nothing that derives state for one root
writes to another fragment of that inert Document, nor to any other node outside the root.
One number is not state of a node and is the exception: the selector state version of the Document that owns the
root, which a first selection advances. It makes the next style pass compare again and changes no value.

`initialize_document` runs in the same function as the install and before it, so that no write falls between the
two; for the error document it runs when the page is still empty, and the text that is appended afterwards is an
ordinary insertion. No bind derives this state, and a bind that is not a
worker's asserts in debug builds that the system is installed **[principle: One issue, one way]**.

What PR I changes for form control state. Two changes land before it and are not made again: the disabledness of a
control is read from the attributes and the tree and is no part of its state (Slice 1d of
[2026-07-form-derived-state-reconciliation.md](2026-07-form-derived-state-reconciliation.md)), so state that is made
before the placement has nothing about an ancestor to renew; and the `FragmentParse` arm attaches the state in
template contents (`#11-form-control-state-template-contents-fragment-parse`, a PR of its own).

- **The creation arms move.** The `SubtreeCreated` arm of `FormControlReconciler`
  (`crates/dom/elidex-form/src/reconciler.rs`) becomes `FormControlCreation` (NEW), a field of `DocumentConsumers`.
  It is moved and not copied: the reconciler has no arm for that event afterwards. In PR 2 the other arms join it in
  the same composer.
- **What it does.** For a fragment parse: it attaches the state to every control of the root that has none, then
  settles the selects of the root, once. For a clone: it first copies the state of the source for the elements with
  cloning steps, as today, then does the same two things, so a control without cloning steps has state as well. The
  `Insert` arm's guard later finds the state present.
- **A difference that stays: a deep clone.** A clone links the nodes of its copy one by one and each link sends an
  `Insert`, so form control in the binding group can make the state of a copied child before the creation event, and
  creation then replaces it. No script runs between the two, and creation decides from the source and the attributes
  alone, so every value and the presence of state are the same. Only the number of derivations and the selection and
  selector versions differ. PR I leaves both as they are at the base. Receiver: `#11-clone-notifies-while-building`, which
  makes the copy known only when it is complete, for all consumers.
- `init_form_controls` (`crates/dom/elidex-form/src/init.rs:30`) queries every entity of the World and writes state
  over state, and is called apart from the document's finish (`pipeline.rs:525`, `:641`, `:748`, `:866`). It
  becomes the member of `initialize_document`, for one root, and never over state that exists.
- `parse_into_inert_document` has a walk of its own that attaches the state and settles the selects
  (`crates/dom/elidex-form/src/inert_document.rs:175-:198`), and the close of its window then settles them again by the
  creation event. The walk goes. Its unit tests install the document group, as every World of the product has it;
  there is no second way for a test.
- Canvas and script element need nothing: their state is made at element creation. A parser also sets the *force
  async* flag of a script that it makes, so the consumer does not set it again at a `FragmentParse` event; it does
  at a clone and at a change of `async` (PR 1's plan). The base URL passes stay with
  the binding group (§1.2).

**Event handler attributes: a plan of their own.** They keep components, and they are expected to satisfy (ii)
(§1.2), but their move changes three other things: which way processes an element (a creation event ignores the
marker and sets again, an initialization does not, so the rule above decides), which Window a delegated handler
goes to, and which `Vm` retires a listener. That plan is under this slot, after PR I, goes to the structural
review with the owners of the VM as readers, and has these entry conditions:

1. *One decision about the Window*, used by the content attribute and by the IDL attribute (HTML §8.1.8.1,
   *determine the target of an event handler*, steps 3 and 4): null unless the element's node document is
   active, whether or not the element is connected.
2. *The relation Document → Window ends* when the document is replaced and when it is destroyed; its existence
   alone does not mean that the document is active.
3. *A path to the holder of the registration.* A World can have more than one binding. A removal reaches the
   binding that holds the listener wherever the element is by then, and what is held is collected when that
   binding is destroyed.
4. *The test of 3*: a handler compiled under binding A, its element adopted into the document of B, the attribute
   removed; binds in the order B, A, with a collection and an unbind: A retires it, once, and B does nothing.
5. *An unbound collection reads no DOM.*
6. The raw source stays in the World; deciding whether scripting is allowed and compiling stay with the `Vm`, at
   the first read or call. The policy that selects the handlers is one value for the content attribute and the
   IDL side.

Inputs for its means: a component on the Document for 2; a component on the Window root that the `Vm` resolves at its
bind for 3; the policy as one value given to both constructors, with an assertion at the bind.

**Take windows** (`DispatcherTake`, `crates/core/elidex-ecs/src/dom/dispatcher_take.rs`). A window takes both
groups and puts both back; its queue of `FragmentParse` creation events is dispatched to both at the close. What
a window drops stays dropped for both groups, by the window's contract: the nodes are not yet placed, or are
being reclaimed. In a nest of windows only the outermost restores and dispatches the queue, in order, for the roots
that are still alive; an unwind restores and dispatches nothing. `clear_mutation_dispatcher` clears the binding
group only, also inside an open window: the window then puts back the document group and dispatches the queue to
it, and it does not bring the cleared binding group back.

**Worker.** `bind_worker` installs no dispatcher, and the Document of a worker's World is empty (§1.6): neither group.

**`DOMParser`'s inert document.** `parse_into_inert_document` builds inside a take window in the page's World; the
state of its nodes is made by the creation events that the close of the window sends, before it returns, and from
then on the groups hear its mutations. The rest of its parse and its scripts are the subject of
`#11-domparser-full-document-parse-fidelity` and do not change here.

**End.** The document group is dropped with the `EcsDom`. Its consumers hold no pointer to a host.

### §1.6 Who writes, and how the write arrives

Derived from the recorder of §6 PR 0 and from
`git grep -n -E '\.(append_child|insert_before|insert_children_before|remove_child|replace_child|destroy_entity|despawn_subtree|set_attribute|remove_attribute|set_text_data|replace_text_data|adopt)\('`
over `crates/dom/elidex-a11y`, `crates/script/elidex-wasm-runtime`, `crates/shell`, `crates/css/elidex-style`,
`crates/layout` and `crates/api` (2027-01-01; control: the expression hits
`crates/css/elidex-style/src/pseudo.rs:17`). The search sees direct calls only; the recorder's list replaces it.

The table is about the document group. The binding group's side is the subject of C4's plan (§7).

| Writer | Kind | Document group |
|---|---|---|
| script, through the VM host and the engine-independent crates | all | the event |
| the parse of the page's document (both backends), the error document | insert | `initialize_document`, then the install |
| a fragment parse, the inert document, `despawn_subtree` | insert / destroy inside a take window | one `SubtreeCreated` per root at the close, from which the state is derived (§1.5); reclaimed nodes: none, by contract |
| the style pass: `generate_pseudo_entity`, `remove_pseudo_entities` (P) | insert / destroy of pseudo entities | the event, and its members have shown (ii); none once BX-3 lands |
| table fixup (W, F) | insert of a wrapper; remove + insert of an author's node | as above; none once BX-4 lands |
| the shell's dialog close (`close_the_dialog`, from `crates/shell/elidex-shell/src/content/form_input.rs:169`) | attribute | the event |
| the shell's form reset (`reset_form`, from `form_input.rs:284`) | remove / insert under an `output` | the event; §1.7 puts the whole algorithm in the bracket of the `reset` event |
| the session's flush (`apply_set_attribute` and the other `Mutation` variants) | all | the event |
| accessibility (`crates/dom/elidex-a11y`), `crates/api`, `crates/core/elidex-render` | — | no production write found by the search (hits are in `mod tests`) |
| wasm (`crates/script/elidex-wasm-runtime`) | through the session's handlers | the event |

**Every maker of a Document.** What each one gets; a row that is not in the table is a question for the PR that
finds it, not a default. "Creation events" are the `SubtreeCreated` events that a take window sends at its close.

| Maker | Install | `initialize_document` | Notes |
|---|---|---|---|
| the page's document, from a URL, `srcdoc` or `about:blank`: the three builders of `crates/shell/elidex-shell/src/pipeline.rs` (`:523`, `:639`, `:746`) and `load_document` (`crates/shell/elidex-navigation/src/loader.rs:400`, whose result becomes a pipeline in `build_pipeline_from_loaded_for_activation`, `pipeline.rs:844`) | yes | yes | the frames of `content/iframe/load.rs` use the same functions, on the page's thread and on their own; both parser backends insert through `append_child` before the install |
| the error document (`crates/shell/elidex-shell/src/pipeline/error_document.rs:89`) | yes, as an empty page through a builder above | yes, there | its text is appended after that (`make_error_document`): a mutation, heard by the group and not part of the initialization |
| a `DOMParser` result (`parse_into_inert_document`) | no: the page's World has it | no | creation events for its `head` and `body` at the close of the window; §1.5 |
| the inert Document of template contents (`appropriate_template_contents_owner_document`, `crates/core/elidex-ecs/src/dom/template_owner.rs`) | no | nothing to do: it is empty when it is made | the contents get their state with the template: in the initialization of its Document, or in the creation event of its root |
| a clone of a Document (`crates/core/elidex-ecs/src/dom/tree_clone.rs`) | no | no | creation event with the cause `Clone` |
| the throwaway Document of a fragment parse (`begin_detached_fragment`, `crates/core/elidex-ecs/src/dom/tree/teardown.rs`) | no | no | the Document is destroyed in the window; the roots get creation events |
| the empty Document of a worker (`crates/script/elidex-js/src/vm/worker_thread.rs`, `sw_thread.rs`) | no | no | `bind_worker` installs neither group |
| a World driven by wasm (`HostState::bind`, `crates/script/elidex-wasm-runtime/src/host/state.rs`) | no | no | it uses the World it is given |
| the harness of the test suite (`crates/tools/elidex-wpt/src/harness.rs`), a tool that parses and renders without a `Vm` | PR 1's plan decides, with Q7 | with the install | not a page of the product |
| Documents made by fixtures of `elidex-ecs` (`crates/core/elidex-ecs/src/dom/mod.rs`, `crates/core/elidex-ecs/src/images.rs`) | no | no | tests only; counted with Q7 |
| a dispatcher put in the slot by a check or a fixture (`crates/shell/elidex-shell/src/screen/check.rs`, `render_constructs_effects/mod.rs`) | — | — | it replaces and puts back; PR 1 gives it the pair, and lists it with the fixtures of §8 Q7 |

### §1.7 The reset of a pressed button is one algorithm in one bracket

HTML §4.10.23 makes the reset algorithms of the controls part of the same algorithm as the `reset` event, and
for an `output` (HTML §4.10.12) the reset replaces its children, a DOM mutation like any other. `form.reset()`
does it that way: event, then `reset_form`, then the records through `commit_notify_records`
(`crates/script/elidex-js/src/vm/host/html_form_proto.rs:580-:589`). The pressed button
(`handle_form_reset`, `form_input.rs:274`) goes through the same entry, in the event's bracket:

- **One delivery of the records.** The records of the body go through `commit_notify_records` and through
  nothing else. The shell's delivery of records after the event (`handle_form_reset` →
  `deliver_records_and_drain`, `form_input.rs:281-:286`) is removed in the same change; leaving it beside the
  in-bracket path would report one mutation twice. `deliver_records_and_drain` has a second caller,
  `run_queued_tasks` (`crates/shell/elidex-shell/src/lib.rs:511`), which passes no records and runs the queued
  tasks; that work stays, and the function loses its parameter.
- **Order.** The listeners of `reset`; then, if the event was not cancelled, the owned controls are listed once
  and reset (an `output`: its children are replaced); the reactions of custom elements that the replacement
  queued; the MutationObserver callbacks at the microtask checkpoint. A task that a listener posted runs after
  all of these, outside the bracket.
- **Microtasks of a listener.** After each listener the checkpoint runs only if no script is on the stack (HTML
  §8.1.4.4 *clean up after running script*, step 3). For a pressed button the stack is empty, so a promise callback of
  a `reset` listener runs before the body and sees the old values; for `form.reset()` called by a script the
  caller is on the stack, so it runs after the body and sees the reset values. The shared entry keeps both.
- **Kept.** A cancelled `reset` runs no reset algorithm; a MutationObserver gets the records in the same
  microtask checkpoint as for `form.reset()`.
- **Tests R1 and R2** (§5).

This is PR 4 of §6, one PR of this plan like the others. The form entry list umbrella's `fe5` names the same move
and finds it done.

## §2. Invariants and their intersections

| Name | Invariant |
|---|---|
| ALL | every DOM mutation is dispatched to every installed group; nothing but a take window drops an event |
| KIND | a consumer is in the document group iff (i) and (ii) hold and its §1.3 cells are green |
| LIFE | the system is installed once per World and stays until the World is dropped |
| ORDER | the order inside a group is fixed; a document-group consumer reads no binding-side state in a dispatch, but for form control creation from PR I to PR 2, which is divided from form control by the kind of event (§1.4) |
| BUILD | nodes built without `Insert` events get their state before any reader: by the creation event of their root if it has one, else by `initialize_document`, on the nodes of that root only (§1.5) |
| ONCE | one state of one node is derived by one way, once, however often the node is inserted. The one exception reaches the same value whatever the order and has a receiver (a deep clone, §1.5) |
| NOTREE | no consumer writes the tree in a dispatch (existing) |

Seven axes, so this is edge-dense work: a program of PRs, each with its own plan review (§6).

| Pair | Where they meet | Answer |
|---|---|---|
| ALL × KIND | a render write reaches the document group | allowed only for a consumer whose cells are green; the list of differences has no row without a disposition |
| ALL × LIFE | a write, and the life of a `Vm` | the document group does not depend on a `Vm`; the binding group's lifetime is C4's |
| ALL × ORDER | one event, two groups | document first, always; a take window takes and restores both together |
| ALL × BUILD | nodes built before the install or inside a window | before the install: `initialize_document`, in the same function as the install; inside a window: the creation event at its close |
| ALL × ONCE | the same node inserted by a parse, then moved by fixup, then by script | each consumer's guard (absence of state, marker) is per element, not per event |
| ALL × NOTREE | a consumer that needs a tree write | queues it; unchanged |
| KIND × LIFE | a consumer fails a cell after it moved | back to the binding group in the PR that finds it, with its dependents (§1.3) |
| KIND × ORDER | a consumer changes group, either way | every pair that changes sides is derived again in that PR (§1.4) |
| KIND × BUILD | E1 needs an entry that computes again | asserted only where such an entry exists; elsewhere the reference comparison is the whole cell |
| KIND × ONCE | insertion work heard twice in a frame | the Once assertion of §1.3 |
| KIND × NOTREE | — | no meeting: (ii) is about state, and tree writes are forbidden to all |
| LIFE × ORDER | a bind while the system is installed | the bind installs the binding group only; the debug assertion on a displaced dispatcher is per group |
| LIFE × BUILD | a second Document in the World (inert, template contents, a clone) | one system per World; its nodes get their state from creation events or insertions, and nothing that derives it touches a node outside the root that was built (§1.5) |
| LIFE × ONCE | a second bind of one World | a bind derives no state of a document-group consumer |
| LIFE × NOTREE | — | no meeting |
| ORDER × BUILD | the members of `initialize_document` | in field order; for the page's document, before the install |
| ORDER × ONCE | — | no meeting: the guards are per consumer |
| ORDER × NOTREE | a nested dispatch | cannot happen; the one re-entry assertion covers both groups |
| BUILD × ONCE | a creation event, an initialization and an `Insert` can each reach one element | one way for each root (§1.5): a root has a creation event or it is initialized, never both; a later `Insert` finds the state present. State that a script has set since (a `selectedIndex`, a value) is not derived again |
| BUILD × NOTREE, ONCE × NOTREE | — | no meeting |

## §3. Spec coverage map

The specification has no dispatcher: each algorithm names its own steps. The map lists the steps whose elidex
carrier is a `MutationEvent` and what this plan changes about who hears it.

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.2.3 Mutation algorithms | *insert*: insertion steps, children changed steps, post-connection steps | a node, a fragment's children | who hears `Insert` / `InsertionFinished`; no step changes | 3 of 3 hooks named | a click that inserts (§1.7) |
| WHATWG DOM §4.2.3 Mutation algorithms | *remove*: removing steps | connected or not | who hears `Remove` | 1 of 1 | the same |
| WHATWG DOM §4.9 Interface Element | *handle attribute changes* (attribute change steps) | set, change, remove | who hears `AttributeChange` | 1 of 1 | the dialog close of a submit |
| WHATWG DOM §4.10 Interface CharacterData | *replace data* | whole string, splice | who hears `TextChange` / `ReplaceData` | 1 of 1 | none |
| WHATWG HTML §2.1.4 DOM trees | insertion, removing and attribute change steps for the HTML Standard | — | carrier only; the moving steps are `#11-dom-atomic-move` | 3 of 4; *move* not implemented | none |
| WHATWG HTML §4.10.18.3 Association of controls and forms | insertion of a form-associated element | — | form control: binding group until PR 2; built nodes by form control creation (§1.5, PR I) | n/a | none |
| WHATWG HTML §4.10.7 The select element | *selectedness setting algorithm* on option insertion and removal | — | form control; the W and F cells of §1.3 | n/a | none |
| WHATWG HTML §4.10.23 Resetting a form | *reset*: event, then each *reset algorithm* | cancelled or not | §1.7: one bracket, one delivery of records | both callers (the shell, `form.reset()`) | a pressed reset button |
| WHATWG HTML §4.10.12 The output element | *reset algorithm*: replace all | value or default mode | §1.7 | 2 of 2 | the same |
| WHATWG HTML §8.1.8.1 Event handlers | attribute change steps → event handler content attributes | set, remove | not changed here; entry conditions of the plan that moves the consumer (§1.5) | n/a | none |
| WHATWG HTML §4.12.5.1 The 2D rendering context | *set bitmap dimensions* | `width`, `height` | canvas: document group (PR 1) | 2 of 2 | none |
| WHATWG HTML §4.12.1.1 Processing model | attribute change of `async`; *prepare the script element* at insertion | — | script element: document group (PR 1); preparing stays with insertions | n/a | none |
| WHATWG HTML §4.2.3 The base element | *set the frozen base URL* | first `base` with `href` changes, `href` changes | not moved (§1.2) | n/a | none |
| WHATWG HTML §2.4.3 Document base URLs | *fallback base URL* | — | read only | n/a | none |
| WHATWG HTML §13.2.6.1 Creating and inserting nodes | *create an element for a token* | — | built without events; BUILD | n/a | none |
| WHATWG HTML §8.5.1 The DOMParser interface | `parseFromString` | — | inert document: state from creation events (§1.5) | n/a | none |
| WHATWG DOM §5.6 Interface Range | *live range pre-remove steps* | — | unchanged: binding group | n/a | none |
| WHATWG DOM §6.1 Interface NodeIterator | *NodeIterator pre-remove steps* | — | unchanged: binding group | n/a | none |
| WHATWG HTML §4.13.7 Custom element reactions | *enqueue a custom element callback reaction* | — | unchanged: binding group; §1.7 keeps it to one enqueue | n/a | none |

Where the specification is silent — it has no install time, no group and no take window — the choice follows
the design principles: a component's system lives as long as its entities (§1.1). No behaviour of another engine
is an input.

## §4. Cost

What costs: (a) the three sites of §1.4 compute connectedness, which walks the ancestors, and dispatch for every
insertion and every `destroy_entity` outside a take window; (b) each event of the render pass runs the document group's consumers.
Canvas and script element look at the event's kind and return; form control (PR 2) adds its subtree walk and its
walks to the ancestors only after the render pass has stopped moving nodes. The pseudo rebuild pays (a) and (b) at
every style resolution of an element with generated content; fixup pays once per moved node.

- **Measured**, at each PR's base and head, release build, same machine, interleaved runs: the time of one
  style + layout pass, first and repeated, and the time of a subtree removal and of a batch insertion made
  outside script.
- **Pages**: a text page with generated content on many elements (list markers and quotes); a page whose tables
  are built from `display` values and need fixup; a form page with a few hundred controls and several selects; a
  page with none of these (the floor); a document whose nesting is at the deep end of what the page corpus
  holds; a page that is deep and has `::before` and `::after` at every level; a page in which fixup wraps large
  subtrees at several nested levels.
- **Bound work** is measured with mutations: appends, removals and attribute writes in a bracket, on a World that
  went through the install, at both revisions. `crates/script/elidex-js/benches/dom_collection.rs` binds a World
  built by hand and times reads of collections only, so it is run as well but is not that control.
- **Removal** outside a window (`remove_child`, `destroy_entity`) and `despawn_subtree`, which runs inside a
  window, are timed apart.
- **Counts beside times**: the number of events and of nodes visited by the consumers, at base and head, from the
  counter of PR 0, so that a time can be read against the work done.
- **Limit**: head ≤ 1.05 × base on each page and each measure. The numbers go in the PR description. Each PR's
  plan fixes, before the first run, the number of runs, the statistic that is compared, and when a run is
  repeated.
- **Over the limit**: the PR does not merge, and the finding goes back to the structural review with the
  measure that failed. Lowering what a consumer hears during rendering is not among the answers (§0). The
  candidates are in the event's own cost — connectedness as a cached fact of the tree, the subtree walk shared by
  the consumers of one event — and each would be its own slot and PR, in front.

## §5. Tests

Red first, per PR (§6): the test is written before the change and is green only with what the PR adds.

| # | Test | Shows | PR |
|---|---|---|---|
| N1 | the recorder's list equals the checked-in list; a script mutation is counted by the same counter | the common counter, with its positive control | 0 |
| D2 | in a World without a `Vm`, a write of `width` on a canvas with a context resizes its bitmap, and a write of `async` on a script updates `ScriptState` | the system needs no `Vm` | 1 |
| O1 | a recording composer in each group: one event reaches document, then binding; inside a group, field order | the pair of groups | 1 |
| W1 | a take window with both groups installed restores both, and a queued creation event reaches both at the close; the same for a nest of windows (only the outermost dispatches), for an unwind (both are restored, nothing is dispatched), for a queued root that is despawned before the close (skipped), and for a clear of the binding group inside the window (the document group still gets the queue, the binding group does not return) | the pair of groups | 1 |
| W2 | a consumer of each group that inserts, removes or destroys a node in its dispatch hits the assertion in a debug build; the same work queued and done after the dispatch reaches both groups | re-entry | 1 |
| L1 | bind, unbind, bind on one World: the system is the same object throughout, and a second install panics in debug | once per World | 1 |
| I1 | a World with a first Document that has an edited `input`, a `select` whose selection script cleared, and a `fieldset`. Then, each time comparing the first Document's state before and after: a page Document is initialized beside it; `DOMParser` builds one with controls, a disabled `fieldset` and a `template` with controls; the edited `input` and the cleared `select` are adopted into that Document and stay as they were (`selectedIndex` is still -1); a subtree and a Document are cloned. Every control of every new root has its state. Run at each stage of the life of a `Vm`: the same values and the same presence of state each time (not the versions and the number of derivations, §1.5) | one way for each root; nothing outside the root is written; a bind makes no difference | I |
| I3 | contents of a `template`, from `innerHTML`, `DOMParser` and a clone: a typed value, a checkedness and a selection made there (`selectedIndex` 1, and -1) stay at the later insertion and at a move. `cloneNode` and `importNode` copy the value and the checkedness; the original keeps its selection, and the clone has the default one from its attributes; what is then selected or cleared in the clone stays at its insertion and at a move; the child text of a `textarea`; a `select` that is filled after its creation; two templates of one Document, where the creation in one leaves an edited control in the other as it is. The tests of `#11-form-control-state-template-contents-fragment-parse` are among them, unchanged | the boundary of §1.5 | I |
| I4 | `innerHTML` under a disabled `fieldset`, and in its first `legend`: the new `input` is disabled, and is not; a radio button created in one fragment changes no group outside it | state made before the placement | I |
| I2 | the page's document: a control written right after the function that initializes and installs has state | no write between the two | I |
| ii | the §1.3 cells of what the PR moves, at both timings, with both controls and the list of differences; the second control turns red when the consumer is taken out | fact (ii) | 1, 2 |
| D1, D4 | in a World without a `Vm`: a write of `value` on an `input` updates `FormControlState`; a control inserted twice is attached once | form control in the document group | 2 |
| R1 | a pressed reset button on a form with an `output` in value mode, read inside the bracket of the `reset` event after the body: a Range that a listener of that `reset` made over the output's old child has both boundary points at `(output, 0)`; a custom element child of the output gets one `disconnectedCallback`; a cancelled event changes nothing; a MutationObserver gets one batch. The same through `form.reset()` as the control | one algorithm, one delivery | 4 |
| R2 | the log of one reset, as a sequence: listener, list of owned controls (a control that the listener added to the form is reset), replacement, `disconnectedCallback`, observer, then a task the listener posted. A promise callback queued by the listener that reads `output.value`: the old value for a pressed button, the reset value for `form.reset()` called by a script | the order, and the two checkpoints | 4 |

Existing suites that must stay green without edits to their expectations: the VM's range, NodeIterator and
custom element suites (the binding group did not move), `crates/dom/elidex-form/src/reconciler.rs` tests, the
event handler timing tests. Supported surface: no new WPT subset; the tests above are engine-independent unit
and shell cells.

## §6. PRs

Each PR has its own plan and plan review. "Axes" are the invariants a PR changes, at most two beyond ALL. Every PR
that moves a consumer also has these to verify, which are checks and not changes: the cells of §1.3 (KIND), the
pairs re-derived as in §1.4 (ORDER), the Once assertion (ONCE), and its rows of §5.

| PR | Content | Axes | Depends on |
|---|---|---|---|
| 0 | the recorder: in test and fixture builds a counter in `dispatch_event` before a group is chosen, and at each of the three sites of §1.4 records each event once, with its call path; a checked-in list with one disposition per row; a test that the two are equal, and a script mutation as the positive control of the same counter. No behaviour change. **Landed: #1750.** The form control cells of §1.3 and their green-side controls are checked in with this plan | ALL | — |
| S | move the dispatcher slot, its restore guard and the install / clear / dispatch entries out of `crates/core/elidex-ecs/src/dom/mod.rs` into `dom/dispatcher_slot.rs` (NEW). Pure move. **Landed: #1748** | — | — |
| 1 | the pair of groups in `EcsDom`; the new crate; the install, once per World, and its boundary with initialization (the install makes no state); fixtures through it; canvas and script element move (no insertion work, no initialization, nothing from the `Vm`); the pairs of §1.4 | LIFE, ORDER | S, 0 |
| I | one way for each root (§1.5): form control creation leaves `FormControlReconciler` for the document group, with its cells of §1.3; `initialize_document` for the parse of the page's document; the walk over the World and the walk of the inert document go. No other consumer changes group | BUILD, ONCE | 1, Slice 1d, `#11-form-control-state-template-contents-fragment-parse` |
| 4 | §1.7: the pressed reset through the shared entry, one delivery of records, the shell's delivery removed | ALL | — |
| 2 | form control moves, with its cells in the zero-event form and the Once assertion. **After BX-4** | KIND, ONCE | I, BX-4 |

Until PR 2 lands, anything whose prerequisite is "form control is in the document group" has that prerequisite
unsupplied; another PR number being merged does not supply it. The form owner plan does not have that
prerequisite (§7): it needs PR 1 and PR I. If a consumer of PR 1 fails a cell, it stays, the PR lands without it,
and §1.3's rule on dependents applies.

**Not a PR of this plan: event handler attributes.** Their move is a plan of its own under the same slot, started
after PR I, with the entry conditions of §1.5. Until it lands they stay in the binding group and the pass at the
bind stays.

Files and the 1000-line rule (`wc -l`, 2027-01-01):

| File | Lines | In which PR | Split |
|---|---|---|---|
| `crates/core/elidex-ecs/src/dom/mod.rs` | 996 | S, 0, 1 | PR S is the split, before the feature; PR 0's counter goes in after S if it would pass 1000 |
| `crates/core/elidex-ecs/src/dom/tree/mutation.rs` | 796 | 0, 1 (two conditions) | no |
| `crates/core/elidex-ecs/src/dom/tree/teardown.rs` | 479 | 0, 1 (one condition) | no |
| `crates/core/elidex-ecs/src/dom/dispatcher_take.rs` | 145 | 1 | no |
| `crates/script/elidex-js/src/vm/consumer_dispatcher.rs` | 177 | 1, 2 (fields leave) | no |
| `crates/script/elidex-js/src/vm/vm_api.rs` | 849 | 1 | no |
| `crates/script/elidex-js/src/vm/host/html_form_proto.rs` | 642 | 4 | no |
| `crates/shell/elidex-shell/src/lib.rs` | 921 | 4 (lines leave) | no |
| `crates/shell/elidex-shell/src/content/form_input.rs` | 352 | 4 | no |
| `crates/shell/elidex-shell/src/pipeline.rs` | 939 | 1, I (call sites; lines leave in I) | no: a PR that would pass 1000 splits first |
| `crates/shell/elidex-navigation/src/loader.rs` | 667 | 1 | no |
| `crates/dom/elidex-form/src/init.rs` | 247 | I | no |
| `crates/dom/elidex-form/src/inert_document.rs` | 461 | I | no |
| `crates/dom/elidex-form/src/reconciler.rs` | 385 | I (the creation arm leaves) | no |

## §7. What this gives to others

**C4** ([2026-12-vm-unbind-held-object-state.md](2026-12-vm-unbind-held-object-state.md), §5 C4). Its edges
{BX-3, BX-4} → C4, its one landing unit and its landing condition are unchanged. What its plan restates against
this one:

- **Landing condition, as it stands there**: a render pass alone (style, layout, paint; the first build and a
  repeated one) delivers zero events. With two groups it is counted in `dispatch_event` **before a group is
  chosen**, by the counter of PR 0, which also counts at the three sites of §1.4, and the same counter
  must count a script mutation as its positive control. A count taken at the binding group's entry alone does
  not show that the render pass has stopped writing, and is not the condition.
- Item (1): "installed once per document" is about the binding group. The system of the document group is
  installed already and a bind never installs it. `initialize_consumers`' two delegates, the handler pass and the
  base URL pass, are both C4's to place, unless the handler plan has landed before it.
- Item (2): the rows of a consumer that this plan has moved — canvas and script element, which that table does
  not list, with PR 1 — are this plan's from then on. The event handler attributes row stays C4's until the handler
  plan lands, and the form control row until PR 2. The form reset row: the body runs in the event's bracket (§1.7).
- Item (8), the row of this slot: the event handler attribute consumer's part is the handler plan's, and only when
  that lands. What remains with C4 is the binding group's lifetime and the base URL consumer.
- Item (9): unchanged; it is about the binding group.
- §7 of that plan: the row of this slot points here.

**The form owner plan.** The owner's writer is a consumer of its own in the document group, not a call from the
arms of `FormControlReconciler`. Its prerequisites here are PR 1 (the group) and PR I (the owners of a Document
built without events are made by a member of `initialize_document`, and not by a pass of its own); it does not
wait for form control to move.
It shows (i) and (ii) for itself with its own cells in its own plan, and it reads the tree and attributes only,
never `FormControlState`, which satisfies the rule of direction of §1.4 while form control is in the binding
group. If its cells have a row worse than the reference, the owner waits for BX-4 as form control does. Where its
field stands in the document composer is that plan's to say, with the pairs it makes change sides.

**`#11-base-url-rewalked-on-every-bind`** receives the base URL consumer's move (§8 Q2).

**`#11-element-lifecycle-hooks`**: the lifetime it can rely on for a component-keeping consumer is the document
group's.

## §8. Decided, and open

Decided at the structural review: two groups with the document group first (§1.4); the crate's layer and the edge
from `elidex-navigation` that follows from it (§1.5); this plan carries the reset (§1.7); a consumer that fails
after it moved is moved back, with its dependents (§1.3); a value that equals the reference at one timing only is
"no different" only if it is not worse at the other (§1.3); event handler attributes have a plan of their own
(§1.5).

| # | Question | Leaning, and why |
|---|---|---|
| Q2 | When does base URL leave the binding group? | With `#11-base-url-rewalked-on-every-bind`, which receives it, with the same cells as any other consumer |
| Q7 | How many fixtures build a World without the install, and does the assertion at a bind hold for all? | Not counted; a count by search is an input of PR 1's plan. If the number makes PR 1 too large, the fixture change goes in front as its own PR with the assertion added last |
| Q9 | Does the page's parse send events (so that an install before the parse would be heard), and which other code makes a Document (a document made by script, the error document)? | The makers are the table of §1.6, and the parse is before the install; what is left for PR 1's and PR I's plans is to derive that table again at their base |

## §9. Lens

- ECS-native first: a component's keeper is a system of the World, installed once. Two typed composers in a
  fixed order; no registry. A relation (Document → Window) is a component, not a pair held by a host.
- Layering mandate: engine-independent consumers leave the VM crate's composer; the assembly crate names no
  `Vm`, and the build enforces it.
- One issue, one way: one install per World, one initialization entry per Document, one delivery of a reset's
  records; no pass at a bind to make up for either; membership by two facts and cells, not by a migration list.
- Concurrency by ownership and phases: the render pass's writes are heard only by consumers whose cells show
  that hearing them changes nothing a page can read; removing those writes stays with the render-constructs
  program.
- Ideal over pragmatic: form control is not moved early and (ii) is not loosened for it; the cost limit is a
  gate, not a reason to mute.
- Supported-surface testing: §5; no expectation is taken from another engine.
