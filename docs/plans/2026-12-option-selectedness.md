# The selectedness of an option has one home

PR se2 of `docs/plans/2026-12-select-state-umbrella.md`. It comes after se1, which gives `list_of_options`, `display_size` and `OptionWalk` in `crates/dom/elidex-form-core/src/select.rs`.

What a page gets: a `select` whose options a script adds or replaces after the `select` is in the page shows the selected option, submits it and is validated with it. `selectedIndex = -1` shows none. The reset of a form gives the default selection back.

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
| E4 | The label of an option is a component, `OptionLabel` (NEW), for layout and paint. `option.label` and `option.text` do not read it: they read the tree, so they are right in the same task as a change of the text. Its writer is the function that computes the label in `crates/dom/elidex-form/src/select/mod.rs` | HTML §4.10.10; §15.5.16 |
| E5 | `SelectedOption(Entity)` (NEW) on a `select` without `multiple` is a hint, private to the module and written in the same call as the option. It is used only after a check: the entity is an option, it is selected, and its cached select is this one. Else the list is walked | cost, §6 |
| E6 | The getters make up no default. A `select` can have no selected option after `selectedIndex = -1`, and stays so until the next trigger | HTML §4.10.7, *This can result in no element having a selectedness set to true* |
| E7 | What submission and validation ask of one `select` are two functions, `select_entries` (NEW) and `select_is_missing` (NEW). This PR puts the present rules on the live options; se3 gives them the rules of HTML §4.10.22.4 step 5.6 and §4.10.7 | umbrella D5 |

## §2. Coupled invariants

| | Invariant |
|---|---|
| J1 | One home: selectedness is read by `is_selected` alone |
| J2 | A `select` without `multiple` has at most one selected option after each step that a script can see |
| J3 | At display size 1 it has one if an option is enabled, unless a setter took it away since the last trigger |
| J4 | Only the page writes the `selected` attribute |
| J5 | The cached select of an option is what the tree says after each insertion and removal |
| J6 | To fill a `select` with N options costs O(N) runs of constant work |
| J7 | A changed selection asks for a new style pass, a new picture and a new `selectedOptions` |

| Pair | Meeting point |
|---|---|
| J1 × J4 | A clone copies the attributes and not the component, so it starts from its default: §4.10.10 has no cloning steps. The options of a cloned `select` were inserted into the clone, so the algorithm runs once for each cloned `select` |
| J1 × J7 | `selectedOptions` keeps its result until the version of its subtree moves, and a write of the component moves no such version. That collection keeps the selector state version of the document beside it |
| J2 × J3 | The *selectedness setting algorithm*, at the triggers of §4 and nowhere else |
| J2 × J5 | An insertion is one event for the root of a subtree. The walk first sets the cached select of each option in it, then runs the algorithm once for each `select` that got or lost one. The specification runs it for each option. No script runs between, and the result differs only through E2: if a new option is selected, the walk first clears the one that was selected before |
| J3 × J5 | The removal of the selected option leaves its `select` with none; the run for the old `select` chooses the first enabled one. An option that is inserted again in its own `select` is removed first (DOM §4.2.3), so it goes through both |
| J5 × removal | The event comes after the unlink and names the removed subtree, so the old `select` is found by the cached value only |
| J5 × despawn | The old `select` can be gone by then. A cached select is used only if the entity exists and is an HTML `select` |
| J5 × `optgroup` | A change of `disabled` on an `optgroup` uses its nearest ancestor select in the tree, not a cached one (§4.10.9 step 2) |
| J7 × paint | `RenderInputs` and `PipelineResult::needs_update` in `crates/shell/elidex-shell/src/task_turn.rs` compare the selector state version of the document, which each write that changes a selectedness moves. The label moves with the tree, whose version they compare already |
| J7 × size | The width of the control is that of the longest label. The retained layout inputs in `crates/shell/elidex-shell/src/screen.rs` take the size through the function that reads the options from the world |
| J6 × J2 | E5. An option that is added unselected can change nothing while the hint holds, so the insertion does not walk |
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
| WHATWG HTML §4.10.22.4 Constructing the entry list | step 5.6 | the present rules, through E7 | `submit.rs` | se3 | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | insert, remove | one node, fragment, subtree | `MutationEvent::Insert`, `MutationEvent::Remove` | ✓ | yes |
| WHATWG DOM §4.4 Interface Node | clone a node | an option, a select | `MutationEvent::SubtreeCreated` | ✓ | yes |

**Breadth**: K = 2 specifications, M = 16 rows: one PR. A cut between readers would make the page and the submission answer differently.

## §4. The triggers, and their tests

*Runs*: the selectedness setting algorithm runs. Each row is a test.

| Trigger | Runs | Specification |
|---|---|---|
| an option is inserted, alone, in a fragment, in an `optgroup`, in a wrapper | yes, for the new select | §4.10.10, insertion steps |
| an option is removed, alone or with its `optgroup` | yes, for the old select | §4.10.10, removing steps |
| an option is inserted into another `select` | yes, for both | *update an option's nearest ancestor select* step 6 |
| the `select` itself is inserted or removed | no: the cached select stays | step 4 |
| `selected` is added or removed, without dirtiness | yes, after the option follows the attribute | §4.10.10, attribute change steps 4, 7 |
| `selected` is added or removed, with dirtiness | yes; the option keeps its selectedness | steps 4, 7 |
| `selected` or `disabled` gets another value | no | step 2 |
| `disabled` of an option is added or removed | yes | steps 1, 7 |
| `disabled` of an `optgroup` is added or removed | yes, for its nearest ancestor select | §4.10.9, attribute change steps |
| `size` of the `select` | yes | §4.10.7, attribute change step 1 |
| `multiple` is added | it returns at its first step | step 4 |
| `multiple` is removed | yes, after all but the first selected one are cleared | steps 3, 4 |
| `option.selected = v` | yes, after dirtiness | §4.10.10, setter |
| `selectedIndex = n`, `value = s` | no: they clear all, then set at most one option and its dirtiness | §4.10.7, setters |
| the reset of the form | yes, after the default of each option | §4.10.7, reset algorithm |
| the arrow keys | no: the new option is set with dirtiness and wins by E2 | *pick an option* 4, 5 |
| the parser, `innerHTML`, `DOMParser` | yes, once for each `select` | §4.10.10, insertion steps |
| a clone of a `select` | yes, once for each `select`, after each option starts from its attribute | DOM §4.4; §4.10.10 |

Rows for E2: a selected option inserted before the selected one wins; of two selected ones in one fragment the last one wins; `add` of a selected option to a `select` with `multiple` clears none.

Rows for the pairs: `selectedOptions` read before and after a setter; a timer that sets `selectedIndex` gives one new picture, and one that sets the same index gives none; an observer of attributes gets no record from a setter; `option.text` in the same task as a change of the text; an option whose old `select` is gone.

End to end, in the shell: a `select` that a script fills, and one whose options a script replaces by `innerHTML`, give the same value, picture, validity and request as the parsed one.

## §5. The code

### §5.1 Where

- `crates/dom/elidex-form-core`: `OptionState`, `OptionLabel`, `SelectedOption`, `is_selected`, the writer, `select_is_missing`.
- `crates/dom/elidex-form`: the reconciler and the walk that attaches `FormControlState` call the writer for the rows of §4; `select/mod.rs` keeps the getters and the labels; `submit.rs` calls `select_entries`, and `reset_form` the reset.
- `crates/css/elidex-css`, `crates/dom/elidex-dom-api`: `:checked` and `selectedOptions` read `is_selected`.
- `crates/core/elidex-render`, `sizing.rs`: they read the options through a function that takes the world.
- `crates/script/elidex-js`: `option.selected` gets accessors of its own; `defaultSelected` stays the reflection of the attribute.
- `crates/shell/elidex-shell`: the arrow keys call the writer, with the live disabledness; §2 for `task_turn.rs` and `screen.rs`.

### §5.2 What goes

The fields `options` and `selected_index` of `FormControlState`, `SelectOption`, `init_select_options`, `select_option`, `navigate_select` on the state of the control, the use of `FormControlState::value` for a `select`, `selected_snapshots`, `select_uses_implicit_default`, and the search for a default option in the cursor of the collection.

## §6. Cost

To be measured before the code review, against the parent, with N = 10,000 options: N calls of `appendChild` with the `select` in the page; one fragment of N; `innerHTML`; one layout and one picture of the result. Limit for each: 1.05. Also measured, without a limit: N calls with options that are all disabled, where the algorithm of the specification walks the list each time.

## §7. Outside

`selectedcontent`; the `Option()` constructor; the picker; the `change` event of the arrow keys (`#11-select-keyboard-change-event`); the name of an `optgroup` in the list (`#11-optgroup-display-label`).
