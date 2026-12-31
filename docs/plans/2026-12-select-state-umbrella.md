# The state of a `select`: one home for the selectedness of an option

Umbrella of two PRs. Slots: `#11-select-value-split-sot`, `#11-select-single-entry-list`, `#11-select-required-placeholder-validity`, `#11-select-selectedindex-long-cap`.

## §1. The shape

The *selectedness*, the *dirtiness* and the *cached nearest ancestor select element* of HTML §4.10.10 are one component on the option. The `selected` content attribute is only the default. The `select` keeps no copy of its options.

What a page gets when both PRs are in: a `select` whose options a script fills or replaces shows the option that is selected, submits it if it is not disabled, and is validated with it.

## §2. Decisions for all PRs

| | Decision | Rests on |
|---|---|---|
| D1 | The state is a component on each HTML `option`. It is `Send + Sync` and holds no VM handle | HTML §4.10.10; `CLAUDE.md`, side-store rule |
| D2 | One module holds the component, its one reader and its one writer. It is in `crates/dom/elidex-form-core`, below selector matching, collections, forms, layout and paint, and its fields are private, so the compiler keeps the rule | `CLAUDE.md`, one issue one way |
| D3 | An option that becomes selected, or is added selected, wins in a `select` without `multiple` | HTML §4.10.7, *whenever an option element … has its selectedness set to true, and whenever an option element with its selectedness set to true is added* |
| D4 | One *list of options* and one *display size* | HTML §4.10.7 |
| D5 | What submission and validation ask is a function on one control. The callers do not look inside | a border with the form-entry program (`docs/plans/2026-12-form-entry-list-umbrella.md`); no order between the two |

## §3. PRs

| PR | Content | Closes |
|---|---|---|
| se1 | D4, and `selectedIndex` and `index` as IDL `long` | `#11-select-selectedindex-long-cap` |
| se2 | D1, D2, D3: the component, all writers, all triggers, all readers, and with the readers the entries of a `select` (HTML §4.10.22.4 step 5.6) and *suffering from being missing* (HTML §4.10.7). One PR: with a part of the readers, the page and the submission would answer differently. Plan: `docs/plans/2026-12-option-selectedness.md` | `#11-select-value-split-sot`, `#11-select-single-entry-list`, `#11-select-required-placeholder-validity` |

## §4. Outside

`selectedcontent` with its queue, the `Option()` constructor, the picker, and *send select update notifications*. The algorithm returns whether it changed anything, as in the specification, so that `selectedcontent` can be added at its callers.
