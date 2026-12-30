# `:checked` and `:indeterminate` read the state itself (Slice 1b)

Slice 1b of the landed umbrella `docs/plans/2026-07-form-derived-state-reconciliation.md` (§6).

- Lane: DOM/form (L3). One PR, on top of Slice 1a. Base for code cites: `edb27fb2e`. Everything here was read, not run.
- What a page gets: a style on `:checked` or `:indeterminate` follows `input.checked = true`, `input.indeterminate = true` and `form.reset()`. Tabs, switches and custom check boxes are made with these.
- Closes `#11-input-live-pseudo-state-elementstate-reconciliation` for these two (the others: Slices 1c and 1d), and `#11-form-state-script-write-no-redraw` if test 10 is green.

## §0. What this decides

| # | Decision | Basis |
|---|---|---|
| D1 | `ElementState::CHECKED` and `ElementState::INDETERMINATE` go, with all their writers. The selector engine asks a predicate in `elidex-form-core`, which reads `FormControlState`. | Umbrella §3: one source of the state, derived where it is read. |
| D2 | One function writes the checkedness. If it sets a radio button to true, it sets the others of the group to false, also when it was true already. The `checked` setter, a click, the arrow keys, a type change and a reset go through it. | HTML §4.10.5.1.16: "The element's checkedness state is set to true (for whatever reason)". |
| D3 | A check box with a `switch` attribute is not `:indeterminate`. The attribute is read at the time of the match. | HTML §4.16.3. |
| D4 | A click on a check box also sets its indeterminateness to false. When it does so does not change: after the listeners, as today. | HTML §4.10.5 *legacy-pre-activation behavior* step 1 sets both. The time before the listeners is the work of PR SW of the activation program. |
| D5 | The Document has a version of the state that a selector sees and that is neither an attribute nor the tree. Its named writers advance it, and a kept style pass compares it. | ECS: a version counter, not a comparison of each control. `authored_revision` would also do the layout again. |

## §1. Readers and writers at the base

| What | Where | After |
|---|---|---|
| readers of the two bits | `crates/css/elidex-css/src/selector/matching.rs`; no other in production | the predicates of §4.1 |
| writers of the bits | `apply_element_state_flags` (`crates/dom/elidex-form/src/init.rs`), `toggle_radio` (`radio.rs`), the clone steps (`clone.rs`), `toggle_checkbox_if_needed` (`crates/shell/elidex-shell/src/content/form_input.rs`) | gone |
| writers of `checked` | the setter in `crates/script/elidex-js/src/vm/host/html_input_value.rs`, `toggle_radio`, `toggle_checkbox_if_needed`, `reset_form` (`submit.rs`), the type change (`reconciler.rs`) | `set_checkedness` (NEW) |
| writer of `indeterminate` | the setter in the same file; the click (D4) | `set_indeterminateness` (NEW) |
| the clone steps | `clone.rs` | stay: the copy is not in a tree yet, and its insertion moves `authored_revision` |

Found with `git grep -nP 'ElementState::(CHECKED|INDETERMINATE)' -- crates` and `git grep -nP '\.(checked|indeterminate)\s*=[^=]' -- crates`.

## §2. Coupled invariants

- **A. One answer.** `checked`, `:checked`, the entry list and `required` say the same.
- **B. A read is never late.** `matches()` and `getComputedStyle()` right after a write see it; so does the next frame.
- **C. At most one radio button of a group is checked** after a write of the checkedness.
- **E. A page pays only for what it writes.** No match looks for a group; no pass compares all controls for this.

| Pair | Where they meet | What holds |
|---|---|---|
| A × B | `matches()` does not go through a style pass | the predicate reads the component at that moment |
| B × the kept pass | such a write moves no revision of the tree | the version of D5 is a row of `Inputs` and `BackgroundFrame` |
| B × the turn | who asks for a frame | `RenderInputs` (`crates/shell/elidex-shell/src/task_turn.rs`) compares both values already |
| A × C | before D2, `b.checked = true` leaves `a` checked too | one writer. Validation reads the group (Slice 1a), so a required `a` that is unchecked this way does not stop the form |
| C × E | the group is found by a query of all controls | only at a write of true to a radio button |
| B × E | a write of the same value | does not move the version |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.16.3 Pseudo-classes | :checked | check box; radio button; option | `is_checked` (NEW); the option by its attribute, as today | ✗ (an option's selectedness: `#11-select-value-split-sot`) | yes |
| WHATWG HTML §4.16.3 Pseudo-classes | :indeterminate | check box without `switch`; radio group; progress | `is_indeterminate` (NEW) | ✗ (the radio group, §7) | yes |
| WHATWG HTML §4.10.5.1.16 Radio Button state (type=radio) | the five phenomena | checkedness set to true; type change | `set_checkedness` (NEW) | ✗ (name, form owner and connection: §7) | yes |
| WHATWG HTML §4.10.5 The input element | legacy-pre-activation behavior | check box; radio button | `toggle_checkbox_if_needed`, `toggle_radio` | ✗ (its time and its cancelling: PR SW) | yes |
| WHATWG HTML §4.10.5 The input element | reset algorithm | the checkedness | `reset_form` | ✓ | yes |

**Breadth**: K=1, M=5. One PR.

### §3.1 User-input touch audit

A setter and the attributes come from the page. They reach no parser and no new place; what changes is who reads them.

## §4. Design

### §4.1 The predicates: `crates/dom/elidex-form-core/src/pseudo_class.rs` (NEW)

| Pseudo-class | Element | Where its state is |
|---|---|---|
| `:checked` | `input` as check box or radio button | the component: `is_checked` |
| `:checked` | `option` | its `selected` attribute, by its tag in `matching.rs`, as today |
| `:indeterminate` | `input` as check box | the component and the `switch` attribute: `is_indeterminate` |
| `:indeterminate` | `progress` | its `value` attribute, by its tag |

`FormControlState` is attached by the HTML namespace and the local name (`is_html_namespace` comes first at both places of `init.rs`), so an SVG element named `input` has none and matches neither. A control in the contents of a `template` has none either (`#11-form-control-state-template-contents-fragment-parse`): the predicates answer false for it, as today, and nothing takes a missing component for "not an HTML element". The typed test for HTML elements (`#11-html-element-type-tests-without-namespace`) replaces the test at the two places when it is there.

`elidex-css` gets a dependency on `elidex-form-core`, which depends on `elidex-ecs` and `elidex-plugin` of this workspace only. No cycle.

### §4.2 The writes: `crates/dom/elidex-form/src/checkedness.rs` (NEW)

- `set_checkedness(dom, entity, checked)`: writes the component, then `uncheck_other_members` (Slice 1a) for a radio button that is true now.
- `set_indeterminateness(dom, entity, value)`: writes the component.
- Both advance the version if a value changed. `reset_form` gives each control its default checkedness in tree order through the first one, so of two default ones the last stays.
- The dirty checkedness flag of Slice 4 has its place in the first one.

### §4.3 The version

`SelectorStateVersion(u64)` (NEW) is a component on the Document, in `crates/core/elidex-ecs/src/components.rs`. A write advances the one of the element's node document; a missing one counts as 0. `Inputs` and `BackgroundFrame` hold its number beside `states`. As `states`, `match_for_layout` leaves it out: such a state changes a box only through a style.

**Two ways of notice stand side by side**: hover, focus and active are still found by the comparison of `ElementState`. They move to this version under `#11-pointer-state-restyle-by-comparison`.

### §4.4 Layering

The algorithms are in the two form crates. The two setters of `vm/host/` call them. The shell's toggle keeps its condition and calls them too.

## §5. Tests

| # | Test | On main |
|---|---|---|
| 1 | `getComputedStyle` of a sibling styled by `:checked +` is read, then `i.checked = true`, then read again in the same script; the same with `false`; `matches(':checked')` | red |
| 2 | The same for `indeterminate`; `switch` set and removed on such a check box; a `progress` with and without `value` | red |
| 3 | Three radio buttons: `b.checked = true` unchecks `a`, not one of another form, name or tree; the entry list has one; a second `b.checked = true` keeps it | red |
| 4 | `a` is required and checked, `b.checked = true`: the form is valid and `requestSubmit()` sends it | stays |
| 5 | `form.reset()`: `:checked` follows a changed `defaultChecked`, `:indeterminate` stays; of two default radio buttons of a group the last is checked | red |
| 6 | A click on an indeterminate check box ends `:indeterminate`; a listener of that click reads the values as on main | stays |
| 7 | A click and the arrow keys change the style of a sibling | stays |
| 8 | A clone keeps both values and matches so; an SVG `input` matches neither; one made by `createElementNS` with the HTML namespace matches | stays |
| 9 | Between two frames, a write of `checked`: a second pass runs. Layout runs if the style of an element changes, also only by a color, and is kept if none does. A write of the same value runs no pass | the first half is red |
| 10 | A `fetch` answer writes `checked`, a selection, `select.selectedIndex`, and calls `reset()`: one frame each | stays; if one is red, the row stays open under its slot |
| 11 | A background image under `:checked`: the frame that has only its pixels to paint is made anew after a write | red |

Mutants: the version not advanced (1, 9); its row left out of `BackgroundFrame` (11); the group left out (3); the condition for `switch` left out (2); the group at a reset left out (5).

The unit tests that insert the two bits (`matching.rs`, `clone.rs`) attach a `FormControlState` instead.

## §6. Speed

A match of the two reads one component instead of another. The style pass and the comparison of the inputs are measured against main on a page with 2,000 check boxes and rules with both, and on one without a form: ratio of the medians at most 1.05.

## §7. Known differences that stay

| Difference | Until |
|---|---|
| A radio button is `:indeterminate` while its group has no checked one. The search of the group at each match would be too much | a slot of its own, to be registered with this PR |
| The group after a change of the name or the form owner, or an insertion | a slot of its own, to be registered with this PR |
| The `checked` attribute does not change the live state; `checked` after a change by the user | Slice 4 |
| The time of the change at a click, and its cancelling | PR SW of the activation program |

## §8. Stop line

- Stop and re-plan at 250 production lines, or at an invariant that is not in §2.
- The other pseudo-classes keep their bits here; none gets a second source.
