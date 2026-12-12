# Forgiving selector lists in :is() and :where()

L1 · PM 1799 · slot #11-selector-is-where · planning base cfa91455 (#1004)

## §1. Purpose and order

An author can put a selector the engine does not support beside a working alternative. The working alternative should still select the same ECS entities in synchronous DOM reads and the next style pass. Choosing :where() instead of :is() changes how competing declarations win even when the selected entities are identical. These standard functions belong in the shared CSS selector implementation described in [DOM and CSSOM](../design/ja/12-dom-cssom.md). No VM algorithm, plugin registry, new mutation path or persistent per-entity state is needed.

At the base, crates/css/elidex-css/src/selector/parse.rs rejects both functions in parse_pseudo. Its parse_list_inner uses filter depth to decide when to reset the component budget. ParseState::allows_pseudo_elements also consults that depth. The new argument lists can be nested outside a position filter and contain filters themselves. Neither permission follows from filter depth anymore.

Land **0 → 1 → 2**. Review this umbrella first. Each row requires a separate plan at the landed parent, an independent plan gate before implementation and a full implementation review. Check file sizes there and split any over-1000-line file with a real cohesion boundary in a standalone prerequisite before touching it.

| PR | Deliverable | Evidence at that boundary |
|---|---|---|
| 0 | Separate list grammar, path depth and work accounting in the two existing strict contexts. Keep accepted syntax unchanged. | Compare parent and head on the same valid, invalid and limit corpus. Exercise rollback and siblings of nested calls. Both new functions remain rejected. |
| 1 | Deliver :is() through parsing, specificity, contextual admission, matching, rank evaluation, DOM and style. | Capture failing public cases on PR 0, then pass them through both readers. Keep :where() as an unsupported-branch control. |
| 2 | Deliver :where() on the same path with zero contribution. Exercise both nesting orders and finish the cross-reader matrix. | Capture failing cases on PR 1. Prove equal membership with different winners, including the change when a previously unsupported branch becomes valid. |

PR 0 removes the existing coupling using only live callers. PR 1 introduces forgiving recovery with its first consumer. Each enabled function ships with its complete behavior. PR 2 changes the admitted name and specificity policy while retaining one argument representation, parser and evaluator. Keep UA rules unchanged. Inventory existing stylesheet fixtures and UA inputs at each admission change and report any unintended activation before landing.

## §2. Coupled invariants

- **A — Admission.** A function accepts a forgiving list of complex real selectors. The surrounding grammar determines the fate of a failing function.
- **B — Specificity.** Each retained selector has one computed weight independent of which element matches.
- **C — Evaluation.** Each branch tests the same subject in its current tree context. Position filters use the union of the matches.
- **D — Bounds.** A single outer selector pays for nested work. Depth follows a path. Matching scratch belongs to one invocation.

| Pair | Required intersection |
|---|---|
| A × B | Reject a whole failed branch including any parsed ID prefix. Empty and all-invalid lists contribute zero. |
| A × C | Discard grammar-invalid alternatives at their nearest forgiving boundary. Retain valid nonmatches, including :host. Apply the existing DOM restriction only after parsing. |
| A × D | A failed parse can rewind tokens and discard its AST. It cannot refund work or hide an exceeded limit. |
| B × C | A nonmatching valid ID can determine the winning :is() rule. Two matching branches still contribute one match and one filtered sibling. |
| B × D | Fold maxima over retained children and saturating sums over compounds without expanding the selector into products. |
| C × D | Carry the same host, subject, pending rank requests and scratch through alternatives. Stop on proven success, never on an unresolved probe. |

### Argument boundary and cost

Use cssparser blocks and top-level comma delimiters within each block. Parse a whole member with the existing complex-selector parser. No string splitting or reparsing serialized selector text. Keep the stylesheet prelude in parser.rs (selector_text) separate from the retained selector tree. A discarded alternative must not lose the rest of a rule or alter its source text.

1. PR 0 makes the outer list and strict real list explicit in parse_list_inner and parse_position. Only an outer member resets accounting. Only an outer selector in the permitted compound position may carry a pseudo-element. Preserve the existing functional compound restrictions, including those in parse_functional_inner.
2. PR 1 validates the complete function argument against [CSS Syntax 3 §7.2](https://drafts.csswg.org/css-syntax-3/#any-value), including tails skipped after a selector error. Bad strings, bad URLs and unmatched closers invalidate the containing function. A semicolon or exclamation mark alone does not fail this token check. Bound traversal of skipped nested blocks without unbounded Rust recursion. Test the tokenizer's EOF behavior separately.
3. Within a valid argument, discard invalid, empty, relative, pseudo-element and partially consumed members independently. Keep a valid empty list distinct from an omitted filter. A strict list fails on any bad member. If that list is inside a forgiving branch, discard that branch. A nested valid empty function remains a real selector, even inside negation.
4. Keep the existing rejection at component charge 512, at a seventeenth function and at a third nested of S on a path. Carry hard failure through speculative parsing and nested blocks up to the outer parse result. Preserve spent charges on failure. The PR 1 plan gate must decide the work limit for attempted forgiving members, including empty and malformed ones. Evaluate a separate shared counter rejecting attempt 512 per outer selector, with no refunds, against direct and nested exhaustion and valid wide lists. Record the rationale and exact boundaries there. These limits are engine policy.

### One tree for weights and matching

Represent a logical function in selector/types.rs as one SelectorComponent owning a list of Selector values. Preserve equality and hashing for rank sharing. In PR 2 encode which function owns the list at that site. Use the maximum lexicographic specificity over retained branches for :is(), zero for :where(), and no extra class for either. Compose with Specificity::saturating_add, including the one class plus filter maximum for indexed children. Preserve the separate maximum among actually matching outer selectors in cascade.

In selector/matching.rs reuse the complex-list membership evaluation in member from match_simple. Evaluate against the current entity even for a complex branch. Distinguish an absent filter from a present empty list. Thread the existing evaluation mode through negation, combinators, slot compounds and nested functions. Preserve pending work until a definite answer is available. Extend selector/rank.rs dependency traversal (depends) through all alternatives, including those inside filters. Preserve the lazy sibling and ancestor walks from [the indexed children plan](2026-12-selector-child-positions.md).

### Context and reader ownership

**DOM (PM 1800, existing defect #11-dom-selector-api-rejects-shadow-pseudos, L3, PM 794).** Keep the shared parser independent of DOM policy. Extend Selector::has_shadow_pseudo through every retained alternative just as for :not() and of S in #1004. Keep document.rs reject_shadow_pseudos after parsing for querySelector and querySelectorAll and the same check in child_node/selectors.rs for matches and closest. A retained shadow pseudo anywhere rejects the entire input even if an earlier branch would match. Discarding :host during parsing would silently lose potential matches in a shadow tree and add a second place for L3 to change when lifting the restriction.

Ask PM to record :is(:host, .hit) and :where(:host, .hit) throwing SyntaxError as new manifestations of that slot. Both parse successfully. [DOM §1.3](https://dom.spec.whatwg.org/#scope-match-a-selectors-string) throws on parse failure, and a valid :host outside a shadow tree simply fails to match. Keep this divergence visible until L3 removes the restriction. If that change lands first, use its result and never reintroduce the check.

**Stylesheets (PM 1800, #11-shadow-tree-style-isolation).** This program owns routing and featureless-subject eligibility for alternatives of the two new functions, including the evaluation context passed into a host argument. The existing isolation owner retains the current stop at the shadow root during parent traversal, any change to how traversal reaches the host, and the underlying :host predicate that tests only the correct host entity. Neither program requires the other to land first. The later change adapts to the landed routing and traversal interfaces and reruns mixed-list and direct-host controls. Keep the existing owners.

- Stylesheets retain valid host selectors. In crates/css/elidex-style/src/cascade/mod.rs, collect_matching_rules and collect_shadow_contexts must allow the ordinary and host alternatives of a mixed list to participate in their respective contexts. A recursive search for any host token cannot decide subject eligibility. A host token inside a position filter does not route the outer rule to a host.
- Apply [Selectors 4 §3.2.1](https://drafts.csswg.org/selectors-4/#featureless-elements) at the subject compound. All simple selectors must be eligible, a list needs an eligible branch and negation must check eligibility before inversion. For :is(:host(.x), .hit), an ordinary child may match .hit. A featureless host lacking .x cannot win via .hit. Test the inner .x in the host's normal context per [CSS Shadow 1 §3.2.3](https://drafts.csswg.org/css-shadow-1/#host-selector). Keep the host's identity separate from that evaluation context.
- **PR 1 (L1)** owns this switch in the shared HostFunction arm of selector/matching.rs match_simple. Check host identity in the calling context, then evaluate the argument and all its nested filters in the host's normal context. For a host under document main the argument has no shadow host. Apply the same rule to direct calls and calls inside logical functions. Ensure pending rank work uses the argument context and that returning to a sibling selector restores the caller's context. PR 0 preserves the current behavior.
- Preserve [CSS Shadow 1 §3.2.4](https://drafts.csswg.org/css-shadow-1/#slotted-pseudo) routing through matches_slot_leaf. Test a logical function in the slot origin and in the leaf compound. A slotted pseudo-element inside an argument is invalid. Retain existing slot membership, tree boundaries and host traversal ownership.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Selectors L4 §3.9 | [invalid selector](https://drafts.csswg.org/selectors-4/#invalid) | PR 0–2 strict lists | parse_list_inner | outer and filter | selector text |
| CSS Selectors L4 §4.2 | [matches any](https://drafts.csswg.org/selectors-4/#matches) | PR 1 | parse_pseudo and match_simple | empty, one, many | author and DOM |
| CSS Selectors L4 §4.3 | [negation](https://drafts.csswg.org/selectors-4/#negation) | PR 1–2 supported compound | parse_functional_inner | true and false | nested functions |
| CSS Selectors L4 §4.4 | [zero specificity](https://drafts.csswg.org/selectors-4/#zero-matches) | PR 2 | parse_pseudo | both nesting orders | author and DOM |
| CSS Selectors L4 §13.3.1 | [forward filter](https://drafts.csswg.org/selectors-4/#the-nth-child-pseudo) | PR 0–2 | parse_position and member | omitted, strict, nested | sibling order |
| CSS Selectors L4 §13.3.2 | [reverse filter](https://drafts.csswg.org/selectors-4/#the-nth-last-child-pseudo) | PR 0–2 | parse_position and member | same as forward | sibling order |
| CSS Selectors L4 §15 | [calculate](https://drafts.csswg.org/selectors-4/#specificity-rules) | PR 1–2 | parse_pseudo and collect_matching_rules | maximum, zero, saturation | competing rules |
| CSS Selectors L4 §16.1 | [forgiving list](https://drafts.csswg.org/selectors-4/#forgiving-selector) | PR 1–2 | parse_list_inner | valid, mixed, all invalid | arguments |
| CSS SYNTAX 3 §7.2 | [any value](https://drafts.csswg.org/css-syntax-3/#any-value) | PR 1–2 whole block | parse_pseudo | invalid tokens and balanced controls | skipped input |
| CSS Selectors L4 §17.3 | [match](https://drafts.csswg.org/selectors-4/#match-against-element) | PR 1–2 | matches_in_context | subject and combinators | ECS tree |
| DOM §1.3 | [scope match](https://dom.spec.whatwg.org/#scope-match-a-selectors-string) | PR 1–2 | query_selector_all | first and static all | DOM text |
| DOM §4.9 | [matches](https://dom.spec.whatwg.org/#dom-element-matches) and [closest](https://dom.spec.whatwg.org/#dom-element-closest) | PR 1–2 | Matches and Closest | hit, miss, error | DOM text |

## §4. Acceptance matrix

Run the PR 1 rows for both names in PR 2 with the specified weight difference. Preserve strict controls and existing indexed, typed and shadow tests throughout, with exactly two corrections in PR 1. In selector/tests/child_positions.rs, physical_tree_and_shadow_context and combined_limits_on_the_normal_stack currently encode a defect against CSS Shadow 1 §3.2.3 by expecting the outer host identity to survive inside its argument. L1 changes those two positive expectations to misses and retains positive coverage as follows.

| Boundary | Required observation |
|---|---|
| Tokenization | Mixed case, escaped names and commas, comments, quoted attribute commas and nested blocks preserve branch boundaries. Pair malformed skipped tails with balanced unsupported functions. |
| Recovery | :is(, .hit, :unknown, ) selects .hit. :is() and :is(::before, ::slotted(*)) are valid misses. :not(:is()) succeeds on ordinary elements. :is(.hit)::before remains an outer pseudo-element. |
| Strictness | .hit,:unknown fails. :nth-child(2 of :is(.hit),:unknown) fails. :nth-child(2 of :is(.hit,:unknown)) counts .hit. :is(.hit,:nth-child(2 of .hit,:unknown)) keeps only .hit. Repeat in reverse. |
| Weight | :is(.hit,#absent) beats a later .hit. :where(.hit,#absent) loses to an earlier .hit. A discarded #id:unknown adds nothing. Check both nesting orders, compound sums, ties and filtered positions numerically and by computed color. |
| Context | While the L3 restriction remains, all four DOM readers throw on :is(.hit,:host), including through :not() and of S, but accept :is(.hit,::slotted(*)) after grammar recovery. Pair with document, shadow child, featureless host and assigned leaf style cases. Include :not(:is(.hit)), host arguments, pseudo-element targets and non-subject host occurrences. |
| Host argument | With the host second under main, :host(:nth-child(1 of :host)) misses. Give only the host class target and require :host(:nth-child(1 of .target)) to match. Check both selectors directly and wrapped in :is() in PR 1 and :where() in PR 2. A wrong host identity must still fail. |
| Combined limits | Keep the 14 nested :host() calls around two filtered positions and 495 copies of .x. Parsing succeeds and matching misses. For a full-depth hit keep the outer :host() and replace the inner 13 calls with singleton :is() calls (also :where() in PR 2). Both shapes reach depth 16, two filters and 511 charges. Reject one extra class, and independently test depth 17 with one fewer class and one extra wrapper. Preserve the long combinator control. |
| Rank | Compare exact ordered IDs with a direct small-tree oracle for both directions, multiple matching branches, non-elements, detached subjects, typed selectors, and alternative lists on either side of combinators. |
| Work | In :nth-child(odd of :is(.hit,:nth-child(even of :nth-child(4) ~ span))) an all-hit population visits the second branch zero times. Count sparse misses, repeated probes, sibling and ancestor walks at increasing sizes. Repeat with reversed order and with :where(). |
| Mutation | Through ScriptSession change class, ID, ancestor and sibling position. Check matches, closest, querySelector and querySelectorAll immediately, keep an earlier static result, then verify computed winners after the normal shell turn using the same sheet. Undo changes and repeat. |

Use local cases mapped to the supported portions of css/selectors WPT is.html, is-specificity.html, is-where-pseudo-elements.html, parse-where.html and where.html. Record upstream runs separately from local equivalents. Child plans pin fixtures, expected IDs, work counters, release measurements and crate commands before implementation. Compare the indexed-child controls on identical inputs and investigate any renewed repeated traversal before landing. No global linear bound is claimed for independent calls over every element.

Completion requires both readers, the shadow and rank controls, and the same-sheet mutation evidence for both functions. The supported branch vocabulary remains the engine's existing selectors plus these two functions. Expansion of :not() grammar, :has(), :scope, UA rule edits, new shadow traversal and changes to live collection semantics are outside this unit.
