# `:checked` and `:indeterminate` read the state itself (Slice 1b)

Slice 1b of the landed umbrella `docs/plans/2026-07-form-derived-state-reconciliation.md` (§6).

- Lane: DOM/form (L3). One PR, on top of Slice 1a. Base for code cites: `edb27fb2e`. Everything here was read, not run.
- What a page gets: a style on `:indeterminate` follows `input.indeterminate = true`. `:checked` follows a script since Slice 1a, whose one writer keeps the bit; here its answer comes from the state, for which no bit has to be kept. Tabs, switches and custom check boxes are made with these.
- Closes `#11-input-live-pseudo-state-elementstate-reconciliation` for these two (the others: Slices 1c and 1d). `#11-form-state-script-write-no-redraw` stays open: test 10 covers the writes from a `fetch` answer, and its table of the other entries is not made here.

## §0. What this decides

| # | Decision | Basis |
|---|---|---|
| D1 | `ElementState::CHECKED` and `ElementState::INDETERMINATE` go, with all their writers. The selector engine asks a predicate in `elidex-form-core`, which reads `FormControlState`. | Umbrella §3: one source of the state, derived where it is read. |
| D2 | The one writer of the checkedness is the one of Slice 1a (`crates/dom/elidex-form/src/checkedness.rs` (NEW)): a radio button that is set to true unchecks the others of its group, also when it was true already. A click and the arrow keys go through it before they ask whether to fire events. | HTML §4.10.5.1.16: "The element's checkedness state is set to true (for whatever reason)". |
| D3 | A check box with a `switch` attribute is not `:indeterminate`. The attribute is read at the time of the match. | HTML §4.16.3. |
| D4 | A click on a check box also sets its indeterminateness to false. When it does so does not change: after the listeners, as today. | HTML §4.10.5 *legacy-pre-activation behavior* step 1 sets both. The time before the listeners is the work of PR SW of the activation program. |
| D5 | The Document has a version of the state that a selector sees and that is neither an attribute nor the tree. Its named writers advance it, and a kept style pass compares it. | ECS: a version counter, not a comparison of each control. `authored_revision` would also do the layout again. |

## §1. Readers and writers at the base

| What | Where | After |
|---|---|---|
| readers of the two bits | `crates/css/elidex-css/src/selector/matching.rs`; no other in production | the predicates of §4.1 |
| writers of the bits | `apply_element_state_flags` (`crates/dom/elidex-form/src/init.rs`), the writer of Slice 1a, the clone steps (`clone.rs`) | gone |
| writers of `checked` | the writer of Slice 1a, which the setter, a click, the arrow keys, a type change, a reset and the `checked` attribute use | the same; it also advances the version |
| writer of `indeterminate` | the setter in `crates/script/elidex-js/src/vm/host/html_input_value.rs`; the click (D4) | `set_indeterminateness` (NEW) |
| the clone steps | `clone.rs` | stay: the copy is not in a tree yet, and its insertion moves `authored_revision` |

Found with `git grep -nP 'ElementState::(CHECKED|INDETERMINATE)' -- crates` and `git grep -nP '\.(checked|indeterminate)\s*=[^=]' -- crates`.

## §2. Coupled invariants

- **A. One answer.** `checked`, `:checked` and the check of a required control say the same. The entry list reads the same component; which controls it takes is `fe1`'s.
- **B. A read is never late.** `matches()` and `getComputedStyle()` right after a write see it; so does the next frame.
- **C. At most one radio button of a group is checked** after a write of the checkedness.
- **E. A page pays only for what it writes.** No match looks for a group; no pass compares all controls for this.

| Pair | Where they meet | What holds |
|---|---|---|
| A × B | `matches()` does not go through a style pass | the predicate reads the component at that moment |
| B × the kept pass | such a write moves no revision of the tree | the version of D5 is a row of `Inputs` and `BackgroundFrame`; both places of `screen.rs` that compare `states` compare it, and `screen_list.rs` where it stores and where it compares |
| B × the turn | who asks for a frame | `RenderInputs` (`crates/shell/elidex-shell/src/task_turn.rs`) compares both values already |
| A × C | a group whose members became one by a change of a name, with two checked | the next write of true to one of them unchecks the others, also if it was true, and the version advances if any of them changed |
| C × the form | a form resets a control inside it that another form owns | it does not: a reset walks the controls that the form owns (Slice 1a), so it does not reach the group of another form |
| C × E | the group is found by a query of all controls | only at a write of true to a radio button |
| B × E | a write of the same value | does not move the version |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.16.3 Pseudo-classes | :checked | check box; radio button; option | `is_checked` (NEW); the option by its attribute, as today | ✗ (an option's selectedness: `#11-select-value-split-sot`) | yes |
| WHATWG HTML §4.16.3 Pseudo-classes | :indeterminate | check box without `switch`; radio group; progress | `is_indeterminate` (NEW) | ✗ (the radio group, §7) | yes |
| WHATWG HTML §4.10.5.1.16 Radio Button state (type=radio) | the five phenomena | checkedness set to true; type change | `set_checkedness` (NEW) | ✗ (name, form owner and connection: `#11-radio-group-exclusivity-on-name-owner-insertion`) | yes |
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
| `:checked` | `option` | its `selected` attribute, by its tag and the HTML namespace in `matching.rs` |
| `:indeterminate` | `input` as check box | the component and the `switch` attribute: `is_indeterminate` |
| `:indeterminate` | `progress` | its `value` attribute, by its tag and the HTML namespace |

`FormControlState` is attached by the HTML namespace and the local name (`is_html_namespace` comes first at both places of `init.rs`), so an SVG element named `input` has none and matches neither. A control in the contents of a `template` that a fragment parse made has none either (`#11-form-control-state-template-contents-fragment-parse`): the predicates answer false for it, as today, and nothing takes a missing component for "not an HTML element". The typed test for HTML elements (`#11-html-element-type-tests-without-namespace`) replaces the test at the two places when it is there.

`elidex-css` gets a dependency on `elidex-form-core`, which depends on `elidex-ecs` and `elidex-plugin` of this workspace only. No cycle.

### §4.2 The writes: `checkedness.rs` of Slice 1a

- The writer loses its bit. It tells whether a value of any control changed, and then advances the version once, after the borrow of the component has ended.
- `toggle_radio` calls it also for a button that is checked, and returns whether that button changed, which decides on the events.
- `set_indeterminateness(dom, entity, value)` (NEW) writes the component and advances the version if the value changed.
- The exclusivity needs no order: it takes the members without a sort. One pass resolves the form owner of the button once.

### §4.3 The version

`SelectorStateVersion(u64)` (NEW) is a component on the Document, in `crates/core/elidex-ecs/src/components.rs`. A write advances the one of the element's node document; a missing one counts as 0. `Inputs` and `BackgroundFrame` hold its number beside `states`. As `states`, `match_for_layout` leaves it out: such a state changes a box only through a style.

**Two ways of notice stand side by side**: hover, focus and active are still found by the comparison of `ElementState`. They move to this version under `#11-pointer-state-restyle-by-comparison`.

### §4.4 Layering

The algorithms are in the two form crates. The two setters of `vm/host/` call them. The shell's toggle keeps its condition and calls them too.

## §5. Tests

| # | Test | On Slice 1a |
|---|---|---|
| 1 | `getComputedStyle` of a sibling styled by `:checked +` is read, then `i.checked = true`, then read again in the same script; the same with `false`; a sibling in a shadow tree; `matches(':checked')` | stays |
| 2 | The same for `indeterminate`; `switch` set and removed on such a check box; a `progress` with and without `value` | red |
| 3 | Three radio buttons: `b.checked = true` unchecks `a`; two that are checked under two names get one name, then `b.checked = true` again and a click on `b`: `a` is unchecked, a style of a sibling of `a` that was read before is new, and no event fires | red in the click |
| 4 | `a` is required and checked, `b.checked = true`: the form is valid and `requestSubmit()` sends it | stays |
| 5 | `form.reset()`: `:indeterminate` stays; of two default radio buttons of a group the last is checked | red in `:indeterminate` |
| 6 | A click on an indeterminate check box, on its label, and Space: `:indeterminate` and `indeterminate` are false afterwards; a listener of that click reads the values as before; a prevented click changes neither | red in `indeterminate` afterwards |
| 7 | A click and the arrow keys change the style of a sibling | stays |
| 8 | A clone keeps both values and matches so, also while it is not in a document; an SVG `input`, `progress` and `option` match neither (elements made in Rust with their namespace) | stays |
| 9 | Between two frames, a write of `indeterminate`: a second pass runs. Layout runs if the style of an element changes, also only by a color, and is kept if none does. A write of the same value runs no pass | the first part is red |
| 10 | A `fetch` answer writes `checked`, a selection, `select.selectedIndex`, and calls `reset()`, each in a turn of its own: the frame differs; one without a write sends none | stays |
| 11 | A background image under `:checked`: the frame that has only its pixels to paint is made anew after a write; the same with `:indeterminate` | red for the second |

Mutants: the version not advanced (1, 9); its row left out of `BackgroundFrame` (11); the group left out (3); the condition for `switch` left out (2); the exclusivity left out for a button that is checked (3); the namespace left out (8).

The unit tests that insert the two bits (`matching.rs`, `clone.rs`) attach a `FormControlState` instead.

## §6. Speed

A match of the two reads one component instead of another. The style pass and the comparison of the inputs are measured against main on a page with 2,000 check boxes and rules with both, and on one without a form: ratio of the medians at most 1.05. Two writes are measured too: a click on one of 2,000 radio buttons that all have a `form` attribute whose ID is at the end of the tree, and the reset of 2,000 default ones in groups. If one is over 1.05 of main, the owners are resolved once for all.

## §7. Known differences that stay

| Difference | Until |
|---|---|
| A radio button is `:indeterminate` while its group has no checked one. The search of the group at each match would be too much | `#11-css-radio-indeterminate-pseudo-class` |
| The group after a change of the name or the form owner, or an insertion | `#11-radio-group-exclusivity-on-name-owner-insertion` |
| The time of the change at a click, and its cancelling | PR SW of the activation program |

## §8. Stop line

- Stop and re-plan at 250 production lines, or at an invariant that is not in §2.
- The other pseudo-classes keep their bits here; none gets a second source.
