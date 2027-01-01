# The controls of a form, and its entry list

Slice **`fe1`** of `docs/plans/2026-12-form-entry-list-umbrella.md` (§1.1, §5.1), in two PRs:

- **`fe1a`**: one listing of the controls that a form owns. Submission, reset and validation use it.
- **`fe1b`**: the content of the entry list (HTML §4.10.22.4), with the submitter in its place.

Two questions stay apart: *which controls does the form own* (the listing), and *does this step concern this control* (a predicate on one control, whatever the way it was found). The predicates come first, in three PRs before `fe1a`: disabled and `datalist` for validation and entries (`is_effectively_disabled`, `has_datalist_ancestor`); the entries of a `select` with a disabled or no selected option; and the length limits, which hold only for a value that a user edit was the last to change (HTML §4.10.19.3, §4.10.19.4). `fe1a` then changes the listing alone.

What a page gets. `fe1a`: a control outside of its `<form>` that names it in its `form` attribute is sent in its place, reset and validated with the form; a control that belongs to another form is not sent twice or by the wrong one. `fe1b`: `new FormData(form, button)` and `requestSubmit(button)` hold the button's entry; an empty file input is a `File`; `_charset_` names the encoding.

## §0. Decisions

| | Decision | Decided by |
|---|---|---|
| E1 | `form_owned_controls(dom, form)` (NEW) in `crates/dom/elidex-form-core/src/form_owner.rs`, beside `resolve_form_owner`. It gives the **listed** elements (HTML §4.10.2) whose form owner is `form`, in tree order. It walks the tree and does not ask whether an element has a `FormControlState`, so the contents of a `template` are listed like any others; the reset's own way to a `select` (`docs/plans/2026-12-option-selectedness.md`, E12) goes into it. Each reader filters by its own category | HTML §4.10.22.4 step 3, §4.10.23 *reset a form* step 2, §4.10.21.2 step 1: three algorithms, one relation. It is in this crate because `#11-form-owner-ecs-component` replaces the inside of both functions |
| E2 | The field `form_owner` of `FormControlState` goes, with its two writers at creation (`from_input_element`, `from_button_element`) and the `"form"` arm of `crates/dom/elidex-form/src/reconciler.rs`. `is_listed` is then read by the listing alone | the owner is derived from `Attributes` and the tree by `resolve_form_owner`; a stored copy of one attribute is a second source. The umbrella's plan to initialise the field for every listed kind falls away |
| E3 | `static_validation_failures(dom, form) -> Vec<Entity>` (NEW) in `elidex-form` gives the candidates that do not satisfy their constraints, in tree order. The VM host fires `invalid` at each of them and does no more | HTML §4.10.21.2, *statically validate the constraints*, steps 1 to 4 and 6; `CLAUDE.md`, Layering mandate. It is in `fe1a` because the listing is taken inside. `fe3` adds the list of the unhandled ones |
| E4 | A control is **resettable** (`fe1a`) and **submittable** (`fe1b`) by its element (HTML §4.10.2), not by its display kind. `fe1a` adds `is_resettable(dom, entity)` (NEW) and leaves `FormControlKind::is_submittable` as it is. `fe1b` lets it count the buttons, in the same PR as step 5.1, which leaves out each button that is not the submitter. The rule that no button is a candidate of validation becomes a line of its own in `is_constraint_validation_candidate`; its answers do not change | the umbrella's Q1-e and Q1-j |
| E9 | The listing is a function that answers from the tree as it is at the call. Each step calls it at its own time and keeps the result to its own end. No list is carried from one step to the next | HTML §4.10.22.3 steps 5.4, 5.6 and 7; §4.10.23 *reset a form* steps 1 and 2: script runs between them |
| E5 | The submitter is an argument of `collect_entry_list` (NEW) and passes step 5 like every other field. The append in `build_form_submission` goes | step 5.1, *field is a button but it is not submitter* |
| E6 | The two checks of a submitter (submit button, owner) are one function `check_submitter` (NEW) in `elidex-form` with an error enum; the `FormData` constructor and `requestSubmit` turn the error into a `TypeError` or a `NotFoundError` | XHR §4, constructor step 1.1; HTML §4.10.3, `requestSubmit` step 1. The VM host only marshals |
| E7 | The encoding is an argument of type `DocumentEncoding`, the component of `docs/plans/2026-12-document-encoding-in-url-parses.md`. Every caller passes UTF-8 until the serializer has an encoding | step 5.9 needs a name, and the name must be the encoding of the bytes that are sent |
| E8 | The VM keeps `to_scalar` for names and values | HTML §4.10.22.4, *create an entry*, steps 1 and 2: both are converted into a scalar value string |

Not changed, as the umbrella says: the predicates on one control, the entries of a `select`, the value of a `textarea`, `dirname`, image buttons, the `formdata` event of the constructor (`fe2`), the way the shell submits (`fe5`), `form.elements` and `form.length`.

### §0.1 Ways not taken

- **A query over all `FormControlState`, sorted by tree order.** `fieldset`, `object` and the elements in the contents of a `template` have no such component. §4 names the query that takes the place of the walk if the walk costs too much.
- **A component on the form with the list of its controls.** It is a second copy of the relation, with five kinds of writes that make it stale. `#11-form-owner-ecs-component` puts the owner on the control and asks by query.
- **One PR.** The listing is a relation with three readers; the entry list is one algorithm with four callers. Each is reviewed against another part of the spec.

## §1. `fe1a`

1. `form_owned_controls`: walk the tree of `form` (from `find_tree_root(form)`, with `traverse_descendants`, which does not enter a shadow tree and has no limit of depth) and keep the listed elements that `form` owns. A form that has no ID or is not connected owns only descendants, so there the walk starts at the form (§4).
2. `collect_form_data` runs over it. Its walk of the descendants (`walk_form_descendants`), the second query by the `form` attribute and `owned_form_descendants` go.
3. `reset_form` runs over it with `is_resettable`. A `<button>` is not reset any more; an `<input type=submit>` is.
4. `static_validation_failures` runs over it with the candidate test. `run_form_check_validity` in `crates/script/elidex-js/src/vm/host/html_form_proto.rs` calls it once and fires (E3). It asks once which radio button groups have a checked member (§4).
5. The field `form_owner` goes (E2). Tests that set it set the attribute.

An intermediate state is not left: the three readers change in one PR. If only submission changed, an external control would be sent without being validated.

## §2. Coupled invariants

| | Invariant |
|---|---|
| J1 | One relation: `c` is in `form_owned_controls(f)` exactly if `c` is listed, in the tree of `f`, and `resolve_form_owner(c) = f` |
| J2 | One order: tree order, everywhere |
| J3 | Each control once |
| J4 | Whether a control is barred from validation and from the entry list is asked by the same predicates, each time on the tree of that moment. A control that a listener of `submit` adds or empties is sent as it is: step 7 follows step 5.6 |
| J5 | The submitter has no path of its own through step 5 |
| J6 | Script runs between the steps and not inside a list: the failures, the entries and the controls to reset are three lists of three moments (E9) |

| Pair | Meeting point |
|---|---|
| J1 × cost | the walk compares the `form` attribute with the ID of `form` before it resolves the owner (§4). The comparison may only leave out what `resolve_form_owner` would refuse; a test compares both over the cases of §4 |
| J1 × connected | *reset the form owner* reads the `form` attribute only of a connected element. In a tree that is not connected the ancestor decides, so the comparison is skipped there |
| J1 × shadow | an ID is looked up in the element's own tree; the walk starts at the root of the form's own tree. A form inside a shadow tree owns only controls of it |
| J1 × parser | HTML §4.10.18.3 has a *parser inserted flag*: the parser can associate a control with a form that is no ancestor. Neither function knows it; it is a known difference of the umbrella's §1.6, for `#11-form-owner-ecs-component` |
| J4 × J6, validation | the failures are fixed before the first `invalid`. A listener that removes a later one does not take its event away |
| J4 × J6, entries | the entry list is made from a new listing after `submit`. A control that the listener moved to another form has no entry; one that it added has one, without a second validation. For the submitter itself this holds from `fe1b` on: until then `build_form_submission` appends it |
| J1 × J6, reset | the listing is taken after `reset` is fired. A control that the listener moved belongs to its new owner |
| J1 × J4 | the predicates look at the control and its ancestors, so a control outside of the form gets the same answer as one inside: a disabled fieldset, a `datalist`, a disabled option |
| J5 × disabled | a disabled submitter is legal for `requestSubmit` and has no entry |
| J5 × value | the submitter's value is the *value of the field element* (step 5.10), not the `value` attribute. They differ only for an `input` whose value was changed before its type became `submit` |
| J6 × `File` | the value of an empty file input is made by the VM when it takes the entries; the engine-independent entry holds name, type and bytes |
| reset × J1 | the walk is over before the first control is reset, because the reset of an `<output>` changes the tree |
| Slice 1d, 1e | `:disabled`, clicks and focus are 1d's. Both start from this listing. `fe1a` lands first |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.10.2 Categories | listed, submittable, resettable | by element | `is_listed`, `is_resettable` (NEW), `is_submittable` | form-associated custom elements are missing in the engine | yes |
| WHATWG HTML §4.10.18.3 Association of controls and forms | reset the form owner | `form` attribute; ancestor | `form_owned_controls` (NEW), `resolve_form_owner` | without the parser's flag | yes |
| WHATWG HTML §4.10.21.2 Constraint validation | statically validate 1, 3, 6 | candidates; failures; `invalid` | `static_validation_failures` (NEW), `run_form_check_validity` | ✓ | yes |
| WHATWG HTML §4.10.23 Resetting a form | reset a form 2 | each resettable element | `reset_form` | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | 3 | submittable, by owner | `collect_entry_list` (NEW) | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | 5.1 | datalist ancestor; disabled; button; unchecked | the same | datalist and disabled: before `fe1a`; button: `fe1b` | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | 5.2, 5.3 | image button; custom element | comment with `#11-input-image-state`; none | no | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | 5.4 to 5.7 | name; `select`; checkbox, radio | the same; a `select` through `select_entries` of `docs/plans/2026-12-option-selectedness.md` | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | 5.8, 5.9, 5.10 | empty file; `_charset_`; value | the same | 5.8.2: `#11-input-file-shell-staging` | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | 5.11 | `dirname` | comment with `#11-form-entry-dirname` | `fe6` | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 7 | the submitter reaches step 5 | `requestSubmit`, `handle_form_submit` | ✓ | yes |
| WHATWG XHR §4 Interface FormData | constructor 1.1 | conversion of the arguments; not a submit button; another owner | `native_form_data_constructor` | ✓ | yes |

**Breadth**: K=2, M=12, in two PRs.

### §3.1 User-input touch audit

All of it reads what the page wrote. The entry list feeds `encode_form_urlencoded`, which does not change. Nothing new is sent without a user's or a script's submission.

## §4. The cost of the listing

A submission, a reset and a validation each walk the tree of the form at most once.

- **The walk**: one visit per node of the tree, one name test per element.
- **The owner of a listed element without a `form` attribute**: the climb to the nearest `form`.
- **The owner of one with the attribute**: `find_by_id` walks from the root to the first element with the ID. With many external controls that would be one walk each. So the attribute is compared first with the ID of `form`: if they differ the element is not owned, and if they are equal all of them have the same answer in one tree, which is looked up once.

So the cost is nodes + (listed elements × their depth) + one lookup. It is paid once per submission, reset or `checkValidity()` of a form, never per frame, per style pass or per key.

The listing is one part. The PR measures the whole calls in release, against the parent. A page can call `checkValidity()` at each input event, so the first row has to stay under 1 ms.

| Page | Call | Parent | `fe1a` |
|---|---|---|---|
| 10,000 nodes, 100 controls inside the form and 100 outside | `checkValidity()` | 0.11 ms | 0.96 ms |
| the same | `requestSubmit()` | 0.23 ms | 1.9 ms |
| the same | `reset()` | 0.08 ms | 0.89 ms |
| 100,000 nodes, the same controls | `checkValidity()` | 1.9 ms | 9.7 ms |
| the same | `requestSubmit()` | 2.1 ms | 18 ms |
| the same | `reset()` | 1.9 ms | 9.6 ms |
| 100 forms with 10 controls each in 10,000 nodes, no IDs | `checkValidity()` on each | 0.99 ms | 1.3 ms |
| the same, each form with an ID | `checkValidity()` on each | 0.99 ms | 79 ms |

- **A form without an ID** can own no control outside of itself, and neither can one that is not connected. The listing walks only its descendants then. A form with an ID walks the tree: 0.8 ms a call on that page.
- **Radio buttons**: the cost of the question for a radio button group belongs to `#11-form-owner-ecs-component`. `static_validation_failures` reads once which names have a checked member in the listing. All of its controls have the same form owner and the same tree, so the name alone tells the group (HTML §4.10.5.1.16), and the answer is that of `validate_control` for each control; a test compares both. The set lives only inside the call and no write goes through it.

If the walk itself becomes too slow for a page, the listing starts from a query for the names of the elements (`TagType`), keeps the listed ones of the form's tree, and sorts. It does not start from `FormControlState`: a listed element without one, as in the contents of a `template`, stays in the listing (J1). `form.length` and `form.elements` do not use the listing.

## §5. `fe1b`

1. `collect_entry_list(dom, form, submitter, encoding)` (NEW) takes the place of `collect_form_data` and `collect_control_entry`, with the steps 3 to 5 in the order of the spec. `crates/dom/elidex-form/src/submit.rs` is split first, in a commit of its own: the entry list goes to a file `entry_list.rs` (NEW).
2. `EntryValue` (NEW): `String(DomString)` or `File { name, type, bytes }`. The urlencoded serializer writes the name of a file (HTML §4.10.22.6, step 2.2), so its output for an empty file input stays the same.
3. `build_form_submission` takes the entries. `handle_form_submit` in `crates/shell/elidex-shell/src/content/form_input.rs` calls `collect_entry_list` with the pressed submit button as the submitter. An implicit submission (Enter in a text control) of a form without a submit button has none, and is submitted from the form itself (HTML §4.10.22.2 step 3; the umbrella's Q4-g); with one, the default button is clicked and is the submitter. While an image button is no button yet (`#11-input-image-state`), a form whose default button is one is submitted from itself, without a click.
4. The `FormData` constructor (XHR §4): argument 1 is a form, or missing, as which `undefined` counts; everything else is a `TypeError`. Argument 2 is an `HTMLElement`, `null` or `undefined`; everything else, an SVG element too, is a `TypeError`. Both are converted before step 1, also if there is no form. `check_submitter` runs only if there is a form and a submitter.
5. `requestSubmit` passes its submitter.
6. A `File` entry becomes a `File` object in the VM, by a constructor without arguments from script beside `create_blob_from_bytes`. `materialise` in `crates/script/elidex-js/src/vm/host/multipart.rs` takes the file name from the object if the entry has none.

`fe1b` waits for `fe1a` and for the PR of the document's encoding (E7).

## §6. Tests

The cells are those of the umbrella's §5.3, by their names there. Each is new behaviour unless marked *pin*: a pin passes on the parent too, and is kept in a group of its own. The tests of the listing are in `crates/dom/elidex-form-core/src/form_owner_listing_tests.rs` (NEW), those of the entry list in `crates/dom/elidex-form/src/entry_list_tests.rs` (NEW).

**`fe1a`**: `fe1-tree-order-external`, `fe1-descendant-own-form-attr-once`, `fe1-descendant-owned-elsewhere`, `fe1-external-select-textarea`, `fe1-reset-external-control`, `fe1-reset-external-output`, `fe1-reset-resettable-by-element` (2, 3), `fe1-shadow-tree-control-excluded`, `fe1-button-kinds-not-candidates` (*pin*), and new:

| Cell | Case |
|---|---|
| `fe1a-template-contents` | a form with an input, in the contents of a `template` made by `innerHTML` in an element: the input has no `FormControlState`, and the listing holds it. The elements that a reset goes through (the listing with `is_resettable`) hold it too; both are asked in unit tests. A reset gives an `output` there its default value like any other: it is resettable by its element (E4), and the reset does not ask for a `FormControlState` |
| `fe1a-listing-agrees-with-owner` | for each listed element of one tree, `form_owned_controls(f)` holds it exactly if `resolve_form_owner` gives `f`: no attribute; own form; another form; an empty attribute; an ID that no element has; an ID whose first element is no form; two forms with one ID; a tree that is not connected; a form in a shadow tree |
| `fe1a-listed-by-element` | `fieldset`, `object` and `output` are in the listing; `meter`, `progress`, `label` and an SVG element named `input` are not |
| `fe1a-external-control-is-validated` | an empty required input outside of the form: `form.checkValidity()` is false, `invalid` is fired at it, and `requestSubmit()` fires no `submit` |
| `fe1a-external-default-length` (*pin*) | `<input form=f maxlength=3 value=hello>` outside of the form: `requestSubmit()` fires `submit` and no `invalid`; the same with a value that a script set |
| `fe1a-foreign-control-is-not-validated` | the same input inside of the form with the `form` attribute of another one: neither |
| `fe1a-failures-before-events` | the first control's `invalid` listener makes the second one valid: `invalid` is fired at both, and the result is false. The other way round, a listener that makes a valid one invalid does not add an event |
| `fe1a-listener-removes-a-failure` | the first `invalid` listener removes the second failing control: `invalid` is fired at it all the same |
| `fe1a-entries-after-submit` | a `submit` listener moves one control to another form and adds an empty required one: the first has no entry, the second has one, and no `invalid` is fired. Asked with `new FormData(form)` after the listener, and in the shell with the request |
| `fe1a-reset-after-reset-event` | a `reset` listener moves a control to another form: it keeps its value |
| `fe1a-external-disabled` (*pin*) | a control outside of the form, in a fieldset that a script disables: no entry, not validated |
| `fe1a-external-datalist` | an empty required control in a `datalist` outside of the form: it does not hold the submission back and has no entry; `reset()` resets it |
| `fe1a-external-disabled-option` (*pin*) | an external `select` whose selected option is disabled: no entry |
| `fe1a-buttons-without-submitter` (*pin*) | `new FormData(form)` with a submit button and an `<input type=reset name>`: the entries are those of the parent |
| `fe1a-radio-group` | the checked member of the group of a required radio button is outside of the form, has another owner, is in another tree, has no name, or is disabled: the list of the failures agrees with the validity of each control |
| `fe1a-deep-tree` | a control 2,000 levels below its form is found |

`fe1-form-owner-init-all-listed` goes with the field.

**`fe1b`**: the other cells of `fe1`, with `fe1-charset-encoding-param` through `DocumentEncoding`; `fe1b-checks-agree`: the constructor and `requestSubmit` refuse the same submitters with the same exceptions; `fe1b-constructor-arguments`: `new FormData(undefined, svg)` is a `TypeError`, `new FormData(undefined, button)` is empty; `fe1b-one-entry-for-the-submitter`: a pressed `<button name>` has one entry, and the other buttons and an `<input type=reset name>` have none; `fe1b-submitter-moved-on-submit`: a `submit` listener moves the pressed button to another form. The entries that a `formdata` listener sees after `requestSubmit(button)`, and the URL that a click sends, do not hold the button; `new FormData(form)` after the event would not show whether the submission took a new listing. A click on the button in a shell test, beside those in `crates/shell/elidex-shell/src/content/event_order_tests.rs`: the sent URL holds the button between its neighbours, and nothing of a disabled button. The cells about disabled fieldsets that need the predicate belong to Slice 1d, as the umbrella's Q1-g says.

Mutants: each line of §1 and each branch of step 5 that this plan touches.

## §7. Slots

| Slot | |
|---|---|
| `#11-form-validation-snapshot-before-invalid-events` | closed by `fe1a` (E3); it was `fe3`'s |
| `#11-form-owner-ecs-component` | stays open, and asks for a radio button group by a query of the owner and the name. The comments about external controls in `crates/dom/elidex-form/src/submit.rs` and `crates/script/elidex-js/src/vm/host/html_form_proto.rs` go |
| `#11-form-requestsubmit-submitter-entry`, `#11-form-entry-hidden-charset` | closed by `fe1b` |
| `#11-constraint-validation-candidate-coverage` | stays; its line in the candidate test is now explicit |
| `#11-form-entry-dirname`, `#11-input-image-state`, `#11-input-file-shell-staging` | stay; the comments move with the code |

`form.elements` and `form.length` still list the descendants only. They are live collections with a cache by version, so they need more than the listing; the umbrella's §7.2 (H8) names their receiver.
