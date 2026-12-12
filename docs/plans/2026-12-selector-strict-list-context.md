# Separate strict selector grammar from parser limits

PR 0 of [X40](2026-12-selector-is-where-umbrella.md) · #11-selector-is-where · PM 1799 and 1800 · parent 8ea7f494 (code cfa91455)

## §1. Boundary and implementation

Keep the language and all public results of the two strict lists unchanged. Today parse_list_inner resets the component count when filters is zero, and ParseState::allows_pseudo_elements uses that same test. A nested list without an of S filter would accidentally receive outer grammar and a fresh allowance at each comma. Also, copying ParseState on function entry and copying the component count back only on success loses work when a nested parser fails. Strict rejection currently masks that loss.

Change only private parsing code in crates/css/elidex-css/src/selector/parse.rs (610 lines at the base) and its tests. Both current list callers must use the same strict comma loop. No forgiving mode, new pseudo-class, AST change, new public error, UA edit or reader-specific parser in this PR. PR 1 owns argument token validation, recoverable alternatives and the decision about a separate attempt limit. Keep that decision independent of the current component threshold.

### Grammar belongs to the call site

- Pass a private list context with two cases, outer selector list and complex real selector list, from parse_list and parse_position respectively. Pass that context through parse_list_inner and parse_complex into the complex case replacing CompoundContext::Top. Keep Slotted and Functional as the other compound cases. A filter entered from a functional compound starts its own real complex selector grammar.
- Only the outer complex case permits the existing double-colon and single-colon pseudo-element paths. Preserve the terminal ::slotted() handling and optional double-colon before or after suffix. Keep the current :not() restriction on Functional compounds and the permission for ordinary negation in a slotted leaf. List context does not change the supported vocabulary.
- Keep cssparser's parse_comma_separated and its full-member checks at both sites. Preserve parse_one_selector as the test-only outer complex prefix parser. Its caller can observe trailing tokens, as in parse_slotted_with_class_rejected. Public entry points must still reject that suffix.
- The outer comma callback starts a fresh allowance per member. A real-list callback reuses the caller's allowance across the whole list. Only the outer callback may reset work. Neither decision reads filter depth. Keep parse_selector_list and parse_selector_from_str on the same path and parser.rs parse_prelude on parse_selector_list.

### Depth is local and work is shared

Replace the copyable combined state with a short-lived parse frame containing two path counters and an exclusive reborrow of one work record. Allocate the record on the stack at the root. Initialize the test-only single-selector entry identically. A child frame borrows the same record for the duration of a call and takes its own depth values. No clone of the work record, heap allocation for accounting, global counter, undo log or copy-back on success.

| Event | Local frame | Effect on shared work |
|---|---|---|
| Outer member starts | zero function and filter depths | initialize component count to zero and clear exhaustion only for a new outer member |
| Enter :not(), :host(), ::slotted() or any of the four indexed functions | increment function depth once, allow through 16 | mark exhausted on attempted depth 17 |
| Recognize of in an untyped indexed function | increment filter depth once for the entire list, allow through 2 | mark exhausted on attempted depth 3 |
| Finish a child or return an error | discard its path increments | preserve every charge and any exhaustion |
| Consume a charged unit | unchanged | increment once, reject when count reaches 512 |

Retain the exact charge sites. Charge a leading type or universal, each accepted iteration of the simple-selector loop, and each explicit or descendant combinator. A function pays for its children and then the enclosing simple selector. An ordinary terminal pseudo-element costs one iteration. The special suffix parsed inside the slotted iteration adds specificity but no separate charge. Whitespace at a member boundary costs nothing. These are implementation limits and accounting conventions.

Use one sticky exhausted state in the work record for all three limit checks. Exceeding a limit sets it before returning an error. Propagate failure at each speculative boundary that can call a charging or depth-checking parser. In particular check after the slotted and functional trials in parse_pseudo before fallback, and after the simple-selector trial in parse_compound_selector before treating failure as the end of a compound. A hard failure must reach the list caller even when a prefix is complete. Never let a new outer member clear an earlier failure and continue. Keep the public unit error. Check exhaustion before interpreting a failed speculative parse even in the prefix-only helper. Ordinary syntax failure leaves the record usable and preserves charges already spent.

Keep AST, pseudo-element and specificity local to the attempted selector. Retain the full-block checks in parse_functional_inner and the indexed block callback before publishing children. A failure after a valid prefix can roll cssparser's cursor back. The public full-member check discards that partial selector. No selector state is reused for a later member. Preserve typed formula exhaustion and the untyped filter maximum.

## §2. Coupled invariants and evidence

- **G — Grammar.** Outer and real lists are strict. Compound position determines pseudo-element admission.
- **D — Depth.** Function and filter depth follow only the currently active path.
- **W — Work.** Every nested charge belongs to the current outer member, including work before failure.
- **R — Result.** Complete valid members publish the same ordered selectors, pseudo-elements and specificity. Invalid lists fail as a whole.

| Pair | Intersection to test |
|---|---|
| G × D | A real selector inside a function can use combinators and ordinary negation, but no pseudo-element at any compound. |
| G × W | Only an outer comma renews the allowance. A comma inside of S shares it regardless of surrounding functions. |
| G × R | A bad member on either side of a valid one invalidates the rule. A later rule still parses. |
| D × W | Two deep siblings reuse path capacity while their component charges accumulate. |
| D × R | An over-depth function after a valid class cannot become a successful prefix through speculative fallback. |
| W × R | A malformed child discards its AST while preserving charges. Exhaustion survives cursor rollback and rejects the full input. |

### Public characterization on parent and head

Run the same tests before changing production code and again on the implementation. Expect green on both. A language change is a failure of this refactor. Add cases under selector/tests/child_positions.rs (411 lines) using the existing helpers and preserve strict_lists_at_every_depth, filter_and_function_limits, combined_limits_on_the_normal_stack and the slotted prefix tests. Use the full returned vector for multi-member assertions. Exercise both nth-child and nth-last-child.

| Input family | Expected result |
|---|---|
| .a, :nth-child(2 of .x, #y)::before | Two selectors in order. Specificities (0,1,0) and (1,1,1). Only the second has Before. Preserve filter order, direction and formula. |
| :not(:nth-child(1 of div > :not(.x))) and ::slotted(:not(.x))::after | Accept both. The former has specificity (0,2,1), the latter (0,1,2) and After. Direct :not(:not(.x)) still fails. |
| ::before, :after, slot::slotted(*) | Accept all three in the outer list. Reject each inside of S, directly and after a descendant or child combinator. Reject pseudo-elements inside :host() and :not(). |
| Invalid member first, middle or last | Use empty members, .x:unknown, .x >, [a=b tail], .x junk() and ::slotted(*).tail. Reject the complete list at both levels. Include malformed trailing tokens in :host(.x .y) and :nth-of-type(2 of .x). |
| Outer budget | Repeat .x 511 times in each of two comma-separated members. Accept both. Add one .x to either member and reject the entire list. |
| Filter budget | For a filter with 510 universal branches the wrapper makes 511. Add a branch or prefix the wrapper with .x to reach 512 and fail. Repeat with the valid wrapper twice across an outer comma. |
| Charge locations | 509 classes followed by space and a type totals 511, as does replacing the space with >. One more class fails. 509 classes followed by ::slotted(*)::before totals 511. 510 classes plus ::before totals 511. Test the next charge in each case. |
| Path reuse | Inside one of S put two branches each wrapping .x in 15 :host() calls. Accept at depth 16. A sixteenth wrapper in either branch fails. Repeat two adjacent 16-deep host functions in one compound to check return to the parent frame. |
| Filter reuse | Two sibling filters inside an outer filter reach depth two independently. For example use :nth-child(1 of :nth-child(1 of :nth-child(1)), :nth-last-child(1 of .x)). The unfiltered indexed function at filter depth two remains valid. A third of S in either sibling fails, including through :not(). |
| Temporary admission probes | On both revisions reject :is(.hit), :where(.hit) and both names with .hit,::slotted(*) as arguments, alone and inside of S. Record these as transition probes for PRs 1 and 2. Keep permanent unknown-function tests independent of these names. |

For every list case compare parse_selector_from_str with parse_single_rule on the same prelude. Also place representative syntax, depth and component failures between two valid stylesheet rules in parse_stylesheet with author origin. Assert the surviving ordered selector texts and declarations. For a valid middle rule preserve its trimmed prelude and selector vector. Use the existing DOM tests for the unchanged string reader. No new matching behavior, mutation policy or WPT surface is introduced.

### Private rollback evidence

Before the refactor add a focused test inside parse.rs using the existing private state. Parse a strict list with :host(.x .y) using parse_list_inner and inspect the caller's component count after rejection. The inner .x was consumed before block exhaustion failed. Expect one spent charge. The parent loses it when the child copy is dropped, so record this specific red separately from public parity. Adapt only the invocation and state access to the new private representation. Preserve the same input and expected count.

On the new code also exercise a real list directly at zero filter depth with an existing charge. Verify that it refuses ::before and shares work across .x,.y. Check the complementary outer case with a fresh allowance. Inspect ordinary failure versus exhausted work after a valid prefix followed by excessive nesting, an oversized filter or a third of S. Assert failure and exhaustion in all three cases, the parent's original path counters after return, and an unpoisoned independent parse. Tests use private access only. Keep no instrumentation or public test hooks.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Selectors L4 §3.9 | [invalid lists](https://drafts.csswg.org/selectors-4/#invalid) | complete consumption and rejection | parse_list_inner | both strict contexts | DOM text and author rules |
| CSS Selectors L4 §13.3.1 | [forward filter](https://drafts.csswg.org/selectors-4/#the-nth-child-pseudo) | complex real list | parse_position | omitted and present | nth-child argument |
| CSS Selectors L4 §13.3.2 | [reverse filter](https://drafts.csswg.org/selectors-4/#the-nth-last-child-pseudo) | complex real list | parse_position | omitted and present | nth-last-child argument |
| CSS Selectors L4 §15 | [filter maximum](https://drafts.csswg.org/selectors-4/#specificity-rules) | preserve class plus maximum | parse_position | both directions | computed selector weight |

## §4. Execution and exit

After independent plan approval and a PM Cargo allocation, capture the public baseline and private red separately. Use the same named public test group (strict_list_context) for both runs and a separate rollback group (strict_list_work). Keep the temporary admission probes in the comparison log and remove them before the final suite. Record rejected inputs and exact expected vectors in assertions. Run the changed crate and DOM control before the full local gate.

~~~sh
cargo test -p elidex-css --all-features -j 2 strict_list_context
cargo test -p elidex-css --all-features -j 2 strict_list_work
cargo test -p elidex-css --all-features -j 2
cargo test -p elidex-dom-api --all-features -j 2 child_positions_filter_against_ancestors_outside_query_root
cargo fmt --all
git diff --check
~~~

Check that each filter selects tests and the private red is an assertion failure. Retain logs for the parent and candidate. Verify no production diff outside selector/parse.rs, no UA or fixture edits and no changes to public parser signatures. Run the standard pre-push CI and independent implementation gate. Ship the approved umbrella and this plan in PR 0. PR 1 starts from the landed parser and requires its own reviewed plan.
