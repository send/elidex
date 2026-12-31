# The selectedness of an option has one home

PR se2 of `docs/plans/2026-12-select-state-umbrella.md`. It comes after se1, which gives `list_of_options`, `display_size` and `OptionWalk` in `crates/dom/elidex-form-core/src/select.rs`.

What a page gets when this PR is in: a `select` whose options a script adds or replaces after the `select` is in the page shows the selected option, submits it if it is not disabled, and is validated with it. `selectedIndex = -1` shows none. The reset of a form gives the default selection back to each `select` inside of the form that it owns.

## §0. The change

1. The *selectedness*, the *dirtiness* and the *cached nearest ancestor select element* of an `option` (HTML §4.10.10) are one component on it, `OptionState` (NEW). The `selected` attribute is only the default.
2. One module, `crates/dom/elidex-form-core/src/selectedness.rs` (NEW), holds the component, its reader and its writer.
3. The `select` keeps no copy of its options (§5.2).

Not taken: to make a copy on the `select` again at each insert. It would stay a second home, with as many triggers as the component has.

## §1. Decisions

| | Decision | Rests on |
|---|---|---|
| E1 | `OptionState { selected, dirty, select: Option<Entity> }`, all fields private to the module. An option without it has the selectedness of its creation, true exactly if it has the attribute, and no dirtiness. `is_selected` (NEW) knows this rule alone, and no other code can see that the component is missing | HTML §4.10.10, creation |
| E2 | An option that becomes selected, or is added selected, wins in a `select` without `multiple`: the same write clears the others. Of several that come selected in one insert the last one in tree order stays, by the algorithm | HTML §4.10.7, *whenever an option element … has its selectedness set to true, and whenever …* |
| E3 | The writer is in the module of the component and not in `elidex-form`: only there can the fields be private. It needs the list, the display size and the disabledness of an option of the list. The last is `disabled` on the option or on the `group` of its `OptionStep`, since that group is the only ancestor in the list that can disable it | HTML §4.10.10, *disabled*; one writer kept by the compiler |
| E4 | The label of an option is a component, `OptionLabel` (NEW), for layout and paint. `option.label` and `option.text` do not read it: they read the tree, so they are right in the same task as a change of the text. Its writer is `refresh_option_label` (NEW) in `crates/dom/elidex-form-core/src/option_text.rs`, beside the function that computes the label | HTML §4.10.10; §15.5.16 |
| E5 | `SelectedOption(Entity)` (NEW) on a `select` without `multiple` is a hint, private to the module and written in the same call as the option. It is used only after a check: the entity is an option, it is selected, and its cached select is this one. Else the list is walked | cost, §6 |
| E6 | The getters make up no default. A `select` can have no selected option after `selectedIndex = -1`, and stays so until the next trigger | HTML §4.10.7, *This can result in no element having a selectedness set to true* |
| E7 | What submission and validation ask of one `select` are two functions on the control. `select_entries` (NEW): an entry for each option that is selected and not disabled, with and without `multiple`. `select_is_missing` (NEW): no option is selected, or the placeholder label option is the only one. `fe1` calls the first and keeps no branch of its own for a `select` | HTML §4.10.22.4 step 5.6; §4.10.7, *placeholder label option* and *Constraint validation* |
| E8 | The value and the text of an option are pure reads. `option_value_string` and `option_text` move from `elidex-form` to `elidex-form-core`, where E7, the getters and the setters use the same ones | HTML §4.10.10, *value*, *text*; no second test for an empty value |
| E9 | One function, `settle_created_selects(dom, root)` (NEW), finishes the selects of a subtree that was just made. Whatever its options hold by then, it gives each one the state of its creation (selected exactly if it has the attribute, no dirtiness), sets the cached select from the tree, and runs the algorithm once for each `select`. No script runs while a subtree is made, so nothing that a script chose is lost. It walks template contents, nested ones too, and shadow trees. Every way to make a subtree calls it: the parse of a document (`init_form_controls`), the parse of a fragment and **a clone** (both arms of `CreationCause`, matched without a wildcard, so a new cause does not compile without an answer), and `DOMParser` (`parse_into_inert_document`) | HTML §4.10.10, insertion steps, for a parser and a clone that make the whole subtree at once |
| E10 | A made subtree and an insertion are told apart by the event, not by the state of the options. `cloneNode` and `importNode` insert the nodes one by one and not in tree order, before the event of the made subtree; what those insertions chose is replaced by E9. An insertion or a removal looks only at the options whose cached select changes. It looks for them only where a `select` is around the parent, since no other select can come or go for an option of the subtree. To attach `FormControlState` runs nothing, so a `select` that a script left without a selected option keeps none when it is inserted later | HTML §4.10.10, *update an option's nearest ancestor select* step 4 |
| E12 | The reset of a form takes a `select` by its element, HTML `select`, with the form as its owner, and does not ask whether it has a `FormControlState`. Template contents of a fragment have none. `fe1a` makes the listing of all controls independent of that state | HTML §4.10.23, *reset a form* step 2 |
| E11 | The setters `select.value`, `select.selectedIndex`, `options.selectedIndex` and `option.selected` are synchronous operations of the `ScriptSession`: a `DomApiHandler` for each, in `elidex-dom-api`, whose registry the VM calls. The handler calls the writer, and the version has moved when it returns. The VM host converts the argument and does no more. They write no attribute, so they give no mutation record | `CLAUDE.md`, ScriptSession as the sole Script↔ECS boundary, Layering mandate |

## §2. Coupled invariants

| | Invariant |
|---|---|
| J1 | One home: selectedness is read by `is_selected` alone |
| J2 | A `select` without `multiple` has at most one selected option after each step that a script can see |
| J3 | At display size 1 it has one if an option is enabled, unless a setter took it away since the last trigger |
| J4 | Only the page writes the `selected` attribute |
| J5 | The cached select of an option is what the tree says after each insertion and removal |
| J6 | To add or remove an option that is not selected takes constant work for the selection if the `select` has a selected option or a display size other than 1 |
| J7 | A changed selection asks for a new style pass, a new picture and a new `selectedOptions` |

| Pair | Meeting point |
|---|---|
| J1 × J4 | A clone copies the attributes and not the component, so it starts from its default: §4.10.10 has no cloning steps. The options of a cloned `select` were inserted into the clone, so the algorithm runs once for each cloned `select` (E9) |
| J1 × J7 | `selectedOptions` keeps its result until the version of its subtree moves, and a write of the component moves no such version. That collection keeps the version of the selection beside it, also while it is read in part: its cursor starts again. That version is a component of the `select` (`selection_version` (NEW)), so it goes with the `select` into another document, and a write in one `select` leaves the collections of the others as they are. The one function that writes the selectedness of an option moves it |
| J2 × J3 | The *selectedness setting algorithm*, at the triggers of §4 and nowhere else |
| J2 × J5 | An insertion is one event for the root of a subtree. The walk first sets the cached select of each option in it, then runs the algorithm once for each `select` that got or lost one. The specification runs it for each option. No script runs between, and the result differs only through E2: if a new option is selected, the walk first clears the one that was selected before |
| J3 × J5 | The removal of the selected option leaves its `select` with none; the run for the old `select` chooses the first enabled one. An option that is inserted again in its own `select` is removed first (DOM §4.2.3), so it goes through both |
| J5 × removal | The event comes after the unlink and names the removed subtree, so the old `select` is found by the cached value only |
| J5 × despawn | The old `select` can be gone by then. A cached select is used only if the entity exists and is an HTML `select` |
| J5 × `optgroup` | A change of `disabled` on an `optgroup` uses its nearest ancestor select in the tree, not a cached one (§4.10.9 step 2) |
| J7 × paint | `RenderInputs` and `PipelineResult::needs_update` in `crates/shell/elidex-shell/src/task_turn.rs` compare the selector state version of the document. A call of the writer compares the selection before and after it and moves the version once if they differ, so a setter that clears all options and sets the same one again moves nothing. Its dirtiness stays. The label moves with the tree, whose version they compare already |
| J7 × size | The width of the control is that of the longest label. The retained layout inputs in `crates/shell/elidex-shell/src/screen.rs` take the size through the function that reads the options from the world |
| J6 × J2 | At most one is selected, so the algorithm cannot clear anything that E2 has not cleared, and it can only select the first enabled option at display size 1. So an option that is not selected asks for a run, when it is added and when it is removed, only at display size 1 without a hint that holds. After `selectedIndex = -1` the removal of another option selects the first enabled one. A run stops at the first enabled option. That no option is selected is not kept anywhere: it could not be checked without a walk (§6) |
| J3 × E9 | The walk of a made subtree is the only place that runs for a `select` as a whole. If markup without an option is exchanged inside of a `select`, no cached select changes and nothing runs, so `selectedIndex = -1` stays |
| J4 × observers | `selectedIndex` and `value` write no attribute, so an observer of attributes gets no record from them, and `selected_snapshots` in `html_select_proto.rs` goes |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.10.10 The option element | creation | attribute present or absent | `is_selected` | ✓ | yes |
| WHATWG HTML §4.10.10 The option element | update an option's nearest ancestor select, 1–6 | same, old only, new only, both | `selectedness.rs`, from `FormControlReconciler` | ✓ but `selectedcontent` | yes |
| WHATWG HTML §4.10.10 The option element | attribute change steps 1–7 | `selected` with and without dirtiness; `disabled`; value replaced | `handle_attribute_change` | ✓ | yes |
| WHATWG HTML §4.10.10 The option element | selected getter and setter | with and without a select | `html_option_proto.rs` | ✓ | yes |
| WHATWG HTML §4.10.9 The optgroup element | attribute change steps 1–4 | `disabled` added, removed, replaced; no select | `handle_attribute_change` | ✓ | yes |
| WHATWG HTML §4.10.7 The select element | selectedness setting algorithm 1–7 | `multiple`; two selected; none selected; none enabled; display size | `selectedness.rs` | ✓ | yes |
| WHATWG HTML §4.10.7 The select element | attribute change steps 1–4 | `size`; `multiple` added, removed | `handle_attribute_change` | ✓ but step 5 | yes |
| WHATWG HTML §4.10.7 The select element | selected index, value: getters and setters | match, no match | `select/mod.rs` | ✓ but `selectedcontent` | yes |
| WHATWG HTML §4.10.7 The select element | reset algorithm 2, 3 | attribute present or absent | `reset_form` | ✓ | yes |
| WHATWG HTML §4.10.7 The select element | pick an option 1, 4, 5 | the arrow keys | `event_handlers.rs` | steps 6, 7 outside | yes |
| WHATWG HTML §4.10.7 The select element | selectedOptions | — | `live_collection` | ✓ | yes |
| WHATWG HTML §4.16.3 Pseudo-classes | `:checked` | an option | `matching.rs` | ✓ | yes |
| WHATWG HTML §15.5.16 The select element | the drop-down box | an option is selected; none is | `emit_select`, `sizing.rs` | ✓ | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.6 | selected; disabled; none; with and without `multiple` | `select_entries` (NEW), from `submit.rs` | ✓ | yes |
| WHATWG HTML §4.10.7 The select element | Constraint validation | none selected; only the placeholder; another empty value | `select_is_missing` (NEW), from `validation/mod.rs` | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | insert, remove | one node, fragment, subtree | `MutationEvent::Insert`, `MutationEvent::Remove` | ✓ | yes |
| WHATWG DOM §4.4 Interface Node | clone a node | an option, a select | `MutationEvent::SubtreeCreated` | ✓ | yes |

**Breadth**: K = 2 specifications, M = 17 rows: one PR. A cut between readers would make the page and the submission answer differently.

## §4. The triggers, and their tests

*Runs*: the selectedness setting algorithm runs. Each row is a test.

*By*: **a** calls the algorithm itself; **r** goes through *reset a select's selectedness*, which calls it and then updates `selectedcontent`. The selection is the same.

| Trigger | Runs | By | Specification |
|---|---|---|---|
| an option is inserted, alone, in a fragment, in an `optgroup`, in a wrapper | yes, for the new select | a | §4.10.10, insertion steps |
| an option is removed, alone or with its `optgroup` | yes, for the old select | a | §4.10.10, removing steps |
| an option is inserted into another `select` | yes, for both | a | *update an option's nearest ancestor select* step 6 |
| an option is inserted again in its own `select` | yes, twice: it is removed and then inserted. A selected one wins again by E2 | a | DOM §4.2.3 |
| markup without an option is exchanged inside of a `select` | no: no cached select changes | — | step 4 |
| the `select` itself is inserted, removed or moved, alone or with an ancestor | no: the cached select stays | — | *update an option's nearest ancestor select* step 4 |
| `selected` is added or removed, without dirtiness | yes, after the option follows the attribute | r | §4.10.10, attribute change steps 4, 7 |
| `selected` is added or removed, with dirtiness | yes; the option keeps its selectedness | r | steps 4, 7 |
| `selected` or `disabled` of an option, `disabled` of an `optgroup`, or `multiple` gets another value | no | — | §4.10.10 step 2, §4.10.9 step 1, §4.10.7 step 2 |
| `disabled` of an option is added or removed | yes | r | steps 1, 7 |
| `disabled` of an `optgroup` is added or removed | yes, for its nearest ancestor select | r | §4.10.9, attribute change steps |
| `size` of the `select` is added, removed or set, to the same value too | yes | r | §4.10.7, attribute change step 1 |
| `multiple` is added | it returns at its first step | r | step 4 |
| `multiple` is removed | yes, after all but the first selected one are cleared | r | steps 3, 4 |
| `option.selected = v` | yes, after dirtiness | r | §4.10.10, setter |
| `selectedIndex = n`, `value = s` | no: they clear all, then set at most one option and its dirtiness | — | §4.10.7, setters |
| the reset of the form | yes, after the default of each option. Nothing if the `reset` event is canceled | a | §4.10.7, reset algorithm |
| the arrow keys | no: the new option is set with dirtiness and wins by E2. Nothing with `multiple` or in a disabled `select` | — | *pick an option* 1, 4, 5 |
| the parse of a document, `innerHTML`, `DOMParser`, a `template` in each of them | yes, once for each `select` (E9) | a | §4.10.10, insertion steps |
| a clone of a `select`, in the tree or not, in a `template` or a shadow tree | yes, once for each `select` (E9), after each option starts from its attribute | a | DOM §4.4; §4.10.10 |

Rows for E2: a selected option inserted before the selected one wins; of two selected ones in one fragment the last one wins; `add` of a selected option to a `select` with `multiple` clears none.

Rows for the pairs: `selectedOptions` read before and after a setter; a timer that sets `selectedIndex` gives one new picture, and one that sets the same index gives none; an observer of attributes gets no record from a setter; `option.text` in the same task as a change of the text; an option whose old `select` is gone.

Rows for E9, one for each way to make a subtree: the first option is selected before the subtree is put anywhere; with two `selected` ones the last. For `cloneNode` and `importNode`: an option A in an `optgroup` and an option B after that group, both enabled and without the attribute, give A. After `selectedIndex = -1`: the `select` is put into the page and still has none; another option is removed, and the first enabled one is selected.

Row for E12: a form with a `select` in the contents of a `template` that `innerHTML` made: `selectedIndex = -1`, `form.reset()`, then the form is put into the page; the default option is selected.

Rows for E7, in `select_entry_tests.rs`: the option that is selected has an entry, also with an empty value; a disabled one has none, also if it or its `optgroup` is disabled later; no selected option, no entry; of two options with the `selected` attribute, the first of them disabled, the last has the entry. A script that adds a disabled selected option to an empty `select` sends nothing for it. Required: a second option with an empty value satisfies it, the placeholder does not; there is no placeholder with a size of 2, with `multiple` and no `size` (a display size of 4), or if the first option is in an `optgroup`. With `multiple` and `size=1` there is one, and it alone does not satisfy the attribute.

Rows for `size="0"`, a display size of 0: a `select` made with it selects no option by default and has no entry; written later, it leaves the selected option as it is.

Rows for the list: an option in a wrapper belongs to the `select`; one below a `datalist`, an `hr`, an option, a `selectedcontent`, a second `optgroup` or a shadow root does not.

End to end, in the shell: a `select` that a script fills, and one whose options a script replaces by `innerHTML`. Each asserts fixed answers and not only that two pages agree: the URL of the request, the shown label with labels of different lengths, the validity, and all getters, read before the page settles and after.

The tests of the default selection in `crates/dom/elidex-dom-api/src/live_collection/tests.rs` move to a file of their own in a commit before the change. Their fixtures then go through the writer.

## §5. The code

### §5.1 Where

- `crates/dom/elidex-form-core`: `OptionState`, `OptionLabel`, `SelectedOption`, `is_selected`, the writer, `settle_created_selects`, `select_entries`, `select_is_missing`, and the reads of E8.
- `crates/dom/elidex-form`: the reconciler calls the writer for the rows of §4, and the four ways of E9 call `settle_created_selects`, apart from the walk that attaches `FormControlState`; `select/mod.rs` keeps the getters and finds the options whose label a change can concern; `submit.rs` calls `select_entries`, and `reset_form` the reset.
- `crates/css/elidex-css`, `crates/dom/elidex-dom-api`: `:checked` and `selectedOptions` read `is_selected`. The handlers of E11 are in `elidex-dom-api`, in a file of their own.
- `crates/core/elidex-render`, `sizing.rs`: they read the options through a function that takes the world.
- The `AttributeChange` arm of the reconciler gets the old value, and asks for an option, an `optgroup` and a `select` before it asks for the state of a control, which an option does not have.
- `crates/script/elidex-js`: the setters call the handlers through `invoke_dom_api`; `option.selected` gets accessors of its own; `defaultSelected` stays the reflection of the attribute.
- `crates/shell/elidex-shell`: the arrow keys call the writer, with the live disabledness; §2 for `task_turn.rs` and `screen.rs`.

### §5.2 What goes

The fields `options` and `selected_index` of `FormControlState`, `SelectOption`, `init_select_options`, `select_option`, `navigate_select` on the state of the control, the use of `FormControlState::value` for a `select`, `parse_option`, `clear_all_selected`, `selected_snapshots`, `select_uses_implicit_default`, `is_option_disabled`, which `OptionStep::is_disabled` replaces, and the search for a default option in the cursor of the collection. A `value` attribute on a `select` is written to no state any more, and the reset of a `select` does not go through `FormControlState::reset_value`.

### §5.3 Who reads and writes

| | Sites |
|---|---|
| write, by script | the handlers of E11, in place of `select_set_value` and `select_set_selected_index` |
| write, by the page | the reconciler's arms for insertion, removal, attributes and creation (a clone, a fragment); `init_form_controls`; `parse_into_inert_document` |
| write, by the user | the arrow keys in `event_handlers.rs`. A click only opens and closes |
| write, by a reset | `reset_form`, from `html_form_proto.rs` and from `form_input.rs` |
| read | `select_get_value`, `select_selected_index`, `option.selected`, `selectedOptions` (`live_collection/cursor.rs`), `:checked` (`matching.rs`), `emit_select`, the size of the control (`sizing.rs`, asked by `elidex-layout-block` and by `screen.rs`), `RenderInputs`, the entry list, validation |
| neither | the accessibility tree reads the role only; the history keeps no copy of a selection |

## §6. Cost

Measured in release against the parent, with N = 10,000 options, as the ratio of the medians. The first group ran twice on each side, the second one eight times in turn.

| Case | Parent | With the writer | Ratio |
|---|---|---|---|
| N calls of `appendChild`, enabled options | 1020 ms | 983 ms | 0.96 |
| the same, all disabled | 1.0 s | 4.7 s | 4.7 |
| the same, into a list box | 1074 ms | 1036 ms | 0.97 |
| one fragment of N | 56.8 ms | 65.3 ms | 1.15 (0.8 µs for each option) |
| `innerHTML` | 934 ms | 1004 ms | 1.08 |
| a clone | 860 ms | 900 ms | 1.05 |
| the first one removed, N times | 57.4 ms | 55.8 ms | 0.97 (by the least of the runs 1.27, 1.1 µs for each option) |
| 300 options, each inside the one before | 33.0 ms | 29.8 ms | 0.90 |
| N `div` elements added; a tree of N `div` inserted and removed 20 times | 917 ms; 104 ms | 928 ms; 101 ms | 1.01; 0.97 |
| one layout and one picture | 45.5 ms | 48.2 ms | 1.059 |
| 20 values typed in a text control of the same page | 92.4 ms | 98.0 ms | 1.061 |
| `:checked` in a rule, 1,000 `select` elements, one changes, 5 updates | 204 ms | 219 ms | 1.074 |
| a kept `selectedOptions` of each of 1,000 `select` elements, one changes, 20 times | 6.9 ms | 7.5 ms | 1.080 |

The limit is 1.05 for the picture, the typing and `:checked`, and 1.2 or 1 µs for each option elsewhere. The three rows of the first kind and the removal are over it and are accepted for this PR; `#11-select-width-counts-options-every-layout` starts with a profile of the three. The disabled options are the square that the table below counts.

Where J6 does not hold, the algorithm of the specification has to look for an enabled option. Options visited by the writer, for N = 10,000 added or removed one by one, by the rules of §2; the tests count them:

| Case | Visits |
|---|---|
| display size 1, enabled options, added | at most one for each |
| display size other than 1, or `multiple`, none selected, added | none |
| display size 1, all options disabled, added | N(N+1)/2 = 50,005,000 |
| display size 1, the first and selected option removed, the next one enabled | one for each |
| display size 1, no option selected and all disabled, removed one by one from the end or the start | N(N−1)/2 = 49,995,000 |
| display size 1, no option selected, an enabled one stays, another one removed | up to the first enabled one, once; then the hint holds |

The insertion of a node visits siblings by itself (`crates/core/elidex-ecs/src/dom/tree/mutation.rs`); the parent's times above are those without the writer. A fragment is one insertion event for each of its children.

## §7. Outside

`:valid` and `:invalid`, which read `ElementState` and follow no validation function (`docs/plans/2026-07-form-derived-state-reconciliation.md`); the controls outside of a form in its reset (`docs/plans/2026-12-form-entry-list-umbrella.md`, Q1-e); `Node.moveBefore()`, which the engine does not have; `selectedcontent`; the `Option()` constructor; the picker; the `change` event of the arrow keys (`#11-select-keyboard-change-event`); the name of an `optgroup` in the list (`#11-optgroup-display-label`).
