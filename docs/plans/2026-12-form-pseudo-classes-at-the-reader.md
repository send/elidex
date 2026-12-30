# Form pseudo-classes read the state itself (Slice 1)

Slice 1 of the landed umbrella `docs/plans/2026-07-form-derived-state-reconciliation.md`.

- Lane: DOM/form (L3). One PR. Base for code cites: `edb27fb2e`. Everything here was read, not run.
- What a page gets: a style on `:checked`, `:indeterminate`, `:disabled`, `:enabled`, `:required`, `:optional`, `:read-only` or `:read-write` follows what a script does: `input.checked = true`, `button.disabled = false`, `fieldset.disabled = true`, `form.reset()`. Tabs, switches and custom check boxes are made with these.
- Closes `#11-input-live-pseudo-state-elementstate-reconciliation`, and `#11-form-state-script-write-no-redraw` with test 12.

## §0. What this decides

| # | Decision | Basis |
|---|---|---|
| D1 | The seven form bits of `ElementState` and all their writers go. The selector engine asks a predicate in `elidex-form-core`. | Umbrella §3: one source of the state, derived where it is read. |
| D2 | `FormControlState` on the element says that it is an HTML form control. An element without it matches none of the form pseudo-classes; `:read-only` and `:read-write` treat it as any other element. | Each path that makes an HTML element attaches it: `createElement`, the parse, a clone, a fragment, an inert document. What has none is an element of another namespace. This replaces the umbrella's I3′ and the five flips of I6: there is no element in a page to which they apply. |
| D3 | `:disabled` is the element's own attribute or its `fieldset` ancestry, read at the time of the match. | HTML §4.10.19.5. |
| D4 | `:read-write` for a control needs a kind to which `readonly` applies. A button, a check box or a `select` is `:read-only`. | HTML §4.16.3, the three categories of `:read-write`. |
| D5 | `:indeterminate` matches a check box whose indeterminateness is true and a `progress` without a `value` attribute. For a radio button it does not match, as today. | HTML §4.16.3. The radio case needs the group, whose search reads all controls: §7. |
| D6 | One function writes the checkedness. It sets the other radio buttons of the group to false. The `checked` setter, a click and the arrow keys call it. | HTML §4.10.5.1.16: "The element's checkedness state is set to true (for whatever reason)". Today only a click does it, so `radio.checked = true` leaves two checked ones, and with D1 both would match `:checked`. |
| D7 | The entry list and constraint validation ask the same disabledness predicate as `:disabled`, in this PR. | HTML §4.10.22.4 and §4.10.19.5: a control that looks disabled is not submitted, and one that does not is validated. |
| D8 | `:valid` and `:invalid` answer as today, without a bit: true and false for a control. | Slice 3 gives them the constraints, with its own measurement. |

## §1. Readers and writers at the base

| What | Where | After |
|---|---|---|
| readers of the bits | `crates/css/elidex-css/src/selector/matching.rs`, through `form_element_state`; no other in production | the predicates of §4 |
| writers | `apply_element_state_flags` and `create_form_control_state` (`crates/dom/elidex-form/src/init.rs`), `disable_descendants` (`fieldset.rs`), `toggle_radio` (`radio.rs`), the clone steps (`clone.rs`), `toggle_checkbox_if_needed` (`crates/shell/elidex-shell/src/content/form_input.rs`) | gone |
| writes of `checked` | the setter in `crates/script/elidex-js/src/vm/host/html_input_value.rs`, `toggle_radio`, `toggle_checkbox_if_needed` | `set_checkedness` (NEW) |
| the same, for one control and from its own data | `FormControlState::reset_value`, the type change in `crates/dom/elidex-form-core/src/input.rs`, the clone steps | stay |
| who sees that a pass is out of date | `Inputs::states` (`crates/shell/elidex-shell/src/screen.rs`) and `BackgroundFrame::states` (`screen_list.rs`) compare `ElementState` | a row for (`checked`, `indeterminate`) beside it (§4.3) |

Found with `git grep -nP 'ElementState::(DISABLED|CHECKED|REQUIRED|READ_ONLY|VALID|INVALID|INDETERMINATE)' -- crates` and `git grep -nP '\.(checked|indeterminate)\s*=[^=]' -- crates`.

## §2. Coupled invariants

- **A. One answer.** What `checked`, `disabled` and the others say to a script, what a selector matches and what is submitted come from one state.
- **B. A read is never late.** `matches()` and `getComputedStyle()` right after a write see it; so does the next frame.
- **C. At most one radio button of a group is checked** after a write of the checkedness.
- **D. Disabledness depends on the tree.** An insertion, a move or a change of a `fieldset` changes it for the descendants.
- **E. A page without forms pays nothing**, and one with many controls little.

| Pair | Where they meet | What holds |
|---|---|---|
| A × B | `matches()` does not go through a style pass | the predicate reads the component and the attribute at that moment |
| B × the kept pass | a write of `checked` or `indeterminate` moves no revision of the tree | the row of §4.3 makes the pass out of date. `disabled`, `required`, `readonly` and the tree move `authored_revision` already |
| B × the turn | who asks for a frame | `RenderInputs` (`task_turn.rs`) compares both values already |
| A × C | two checked radio buttons | `set_checkedness` is the one writer for a script and for the user, so `:checked`, the entry list and `required` see one |
| A × D | `FormControlState::disabled` is a copy that misses a later change of the ancestry | `:disabled`, the entry list and validation do not read it (D7). The readers that stay: §7 |
| D × E | a climb for each match of `:disabled` and `:enabled` | after the tag and the own attribute; only such selectors climb |
| C × E | the group is found by a query of all controls | at a write only, never at a match (D5) |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.16.3 Pseudo-classes | :checked | check box; radio button; option | `is_checked` (NEW); the option by its attribute, as today | ✗ (an option's selectedness: `#11-select-value-split-sot`) | yes |
| WHATWG HTML §4.16.3 Pseudo-classes | :indeterminate | check box; radio group; progress | `is_indeterminate` (NEW) | ✗ (radio group, §7) | yes |
| WHATWG HTML §4.16.3 Pseudo-classes | :enabled, :disabled | own attribute; ancestry | `is_effectively_disabled` (NEW) | ✗ (`#11-css-form-pseudo-class-disableable-categories`) | yes |
| WHATWG HTML §4.16.3 Pseudo-classes | :required, :optional | input, select, textarea | `is_required` (NEW) | ✗ (inputs to which required does not apply, as today) | yes |
| WHATWG HTML §4.16.3 Pseudo-classes | :read-write, :read-only | input; textarea; editable; other | `is_read_write` (NEW) | ✓ | yes |
| WHATWG HTML §4.10.19.5 Enabling and disabling form controls: the disabled attribute | a form control is disabled | attribute; fieldset; first legend | `is_effectively_disabled` (NEW) | ✓ | yes |
| WHATWG HTML §4.10.5.1.16 Radio Button state (type=radio) | the five phenomena | checkedness set to true | `set_checkedness` (NEW) | ✗ (the other four: `#11-input-type-change-radio-group`) | yes |
| WHATWG HTML §4.10.22.4 Constructing the entry list | 5.1 | the field is disabled | `collect_control_entry` | ✓ | yes |
| WHATWG HTML §4.10.21.1 Definitions | barred | disabled | `is_constraint_validation_candidate`, `check_required` | ✓ | yes |

**Breadth**: K=1, M=9. One PR. It is not cut by pseudo-class: the engine would then read two sources.

### §3.1 User-input touch audit

The attributes and the setters come from the page. They reach no parser and no new place; what changes is who reads them. A control that a script enabled by moving it out of a disabled `fieldset` is now submitted and validated.

## §4. Design

### §4.1 The predicates: `crates/dom/elidex-form-core/src/pseudo_class.rs` (NEW)

Each takes `(entity, dom)`, gives `Option<bool>`, and `None` for an element that is no control (D2).

| Function | Answer |
|---|---|
| `is_effectively_disabled` | the `disabled` attribute, or `is_fieldset_disabled` |
| `is_checked` | the kind is a check box or a radio button, and `checked` |
| `is_indeterminate` | D5 |
| `is_required` | the `required` attribute |
| `is_read_write` | `readonly_applies`, no `readonly` attribute, not disabled |

- `elidex-css` gets a dependency on `elidex-form-core`, which depends on `elidex-ecs` and `elidex-plugin` only. `matching.rs` keeps its tag filters and loses `form_element_state`.
- Attributes are read from the attributes, not from their copies in `FormControlState`.

### §4.2 The write: `set_checkedness(dom, entity, checked)` (NEW, `crates/dom/elidex-form/src/radio.rs`)

It writes `checked`; for a radio button that becomes true it first sets the others of `find_radio_group_scoped` to false. The dirty checkedness flag of Slice 4 has its place here. `toggle_radio` and the shell's check box toggle keep their conditions and call it.

### §4.3 The pass

A type `SelectorStates` (NEW, `screen.rs`) holds the two snapshots, `ElementState` and (`checked`, `indeterminate`). `Inputs`, `Screen::current` and `BackgroundFrame` use it where they have `states`. As with `states`, `match_for_layout` leaves it out: such a state changes a box only through a style.

### §4.4 Layering

Algorithms are in the two form crates. `vm/host/` loses a write and calls `set_checkedness`. No new component; seven constants and one writing function go.

## §5. Tests

| # | Test | On main |
|---|---|---|
| 1 | `i.checked = true`, `false`: `matches(':checked')`, and `getComputedStyle` of a sibling styled by `:checked +`, in the same script | red |
| 2 | `indeterminate` the same; a radio button does not match; a `progress` with and without `value` | red |
| 3 | `disabled`, `required`, `readOnly` set and removed by a script: all six pseudo-classes | red |
| 4 | `fieldset.disabled` set and removed; a control moved in, out and into the first `legend`; the `disabled` attribute removed inside a disabled `fieldset` | red |
| 5 | In each state of 4: `:disabled`, the entry list, `willValidate` and `requestSubmit()` agree | red |
| 6 | `form.reset()`: `:checked` follows `defaultChecked`, `:indeterminate` ends | red |
| 7 | Three radio buttons: `b.checked = true` unchecks `a`, not one of another form or name; the entry list has one | red |
| 8 | A button, a check box and a `select` are `:read-only`; a text input is `:read-write` | red |
| 9 | An SVG element named `input`: no form pseudo-class but `:read-only` | stays |
| 10 | A clone keeps `checked` and `indeterminate` and matches so | stays |
| 11 | A click on a check box and on a radio button changes the style of a sibling | stays |
| 12 | A `fetch` answer writes `checked`, a selection, `select.selectedIndex`, and calls `reset()`: one frame each, and none for a write of the same value | stays; if one is red, the row stays open under its slot |
| 13 | A write of `checked` between two frames: a second pass runs, layout is kept if the style changes only a color | the first half is red |

Mutants: the row of §4.3 left out (13, and 1 in its style half); the ancestry left out (4, 5); the group left out (7).

The unit tests of `matching.rs` that insert bits attach a `FormControlState` instead.

## §6. Speed

No hot path of a page without controls changes: the tag filter comes first. Measured against main: the style pass of a page with 2,000 controls and ten rules with `:disabled`, `:checked` and `:enabled`, 20 levels deep; the ratio of the medians is at most 1.05. If the climb is over it, the plan comes back; no cache is added on the way.

## §7. Known differences that stay

| Difference | Until |
|---|---|
| A radio button is `:indeterminate` while its group has no checked one | a slot of its own, to be registered with this PR |
| `:valid` and `:invalid` | Slice 3 |
| `checked` as an attribute does not change the live state; `checked` after a change by the user | Slice 4 |
| Focus, clicks, typing and the caret of the shell, `autofocus` and the radio keys read `FormControlState::disabled`, which misses a later change of the ancestry: a control enabled by a move may not take a click yet, as on main | the next PR of the umbrella: they ask `is_effectively_disabled`, and the field and `propagate_fieldset_disabled` go |

The next PR follows at once. The umbrella made that deletion wait for the focus program too; `is_actually_disabled` (`crates/dom/elidex-dom-api/src/focus/predicate.rs`) reads the attribute and not the field, so it does not hold it up.

## §8. Other work; stop line

- `docs/plans/2026-12-form-entry-list-umbrella.md`: this PR lands before `fe1`, which uses the predicate.
- A small PR about `formaction` changes another function of `submit.rs`.
- The typed test for HTML elements (`#11-html-element-type-tests-without-namespace`) changes `is_fieldset_disabled` later; the predicates here do not test a namespace themselves (D2).
- Stop and re-plan at 300 production lines, or at an invariant that is not in §2.
