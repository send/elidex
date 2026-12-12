# Match :is() across strict selector boundaries

X40 PR 1 · #11-selector-is-where · PM 1799 and 1800 · planning base 4b137691 (#1008) · [approved umbrella](2026-12-selector-is-where-umbrella.md) · [parser prerequisite](2026-12-selector-strict-list-context.md)

## §1. Surface and ownership

Enable one standard function from selector text through the ordinary DOM and style readers. Its alternatives share a subject and a tree context. The matching branch determines membership, while the strongest retained branch determines the function's specificity. A sheet and a synchronous query use the same parsed selector representation. Keep the existing DOM shadow restriction visible as a known exception. PR 2 owns :where() and the two nesting orders. Keep :matches(), :has() and :scope unsupported, retain the current :not() argument subset, and leave UA rules unchanged.

This is the first consuming slice of the umbrella. Splitting admission from matching or enabling only the stylesheet reader would allow valid rules to start participating with incorrect results. The cross-spec breadth comes from observing this one selector through existing readers. No changes to VM algorithms, mutation reporting, stylesheet ownership, selector registries, namespace support or persistent ECS state.

At this base the production work is in crates/css/elidex-css/src/selector/ and crates/css/elidex-style/src/cascade/mod.rs. The strict parser already separates list context, stack depth and shared work. The matcher already evaluates ordered alternatives for of S. Extend those paths. The DOM handlers, CSSOM bridge and shell supply integration tests. Check file sizes again at implementation. Use cohesive child modules for new test groups. Split an over-1000-line file with a real boundary in a standalone prerequisite before editing it.

## §2. Coupled invariants

- **A — Admission.** Validate the argument token stream, then retain complete valid complex real selectors in source order. An empty result is valid.
- **B — Weight.** Compute the maximum over those retained selectors before matching.
- **C — Context.** Evaluate a branch on the original subject. Keep grammar, DOM policy and featureless host eligibility distinct.
- **D — Work.** Bound failed attempts across a whole outer selector. Preserve lazy position evaluation and the current invocation's scratch.

| Pair | Required intersection |
|---|---|
| A × B | A failed ID prefix contributes nothing. A valid empty inner function can still belong to a retained compound with an ID. |
| A × C | Drop ::slotted(*) in a real selector. Keep :host and run the DOM restriction over all remaining branches. |
| A × D | Cursor rollback discards branch output but preserves spent charges and exhaustion. A bad token in a skipped tail can invalidate the entire function. |
| B × C | A valid nonmatching ID, including one in a host-ineligible branch, still participates in the maximum. |
| B × D | Fold once over the parsed tree. No expansion into products, repeated parsing during matching or summing overlapping alternatives. |
| C × D | A pending branch blocks later branches. Rank replay, totals and shifted-subject lookups must use the same evaluation context as the request. |

### 2.1 One strict loop with local recovery

In parse.rs parse_pseudo accept an adjacent decoded Function token for is with ASCII-insensitive comparison. Enter ParseState::function once. Keep the ordinary compound charge for the resulting component. Allow invocation inside supported compounds including :not(), :host() and the leaf of ::slotted(). Do not broaden the direct grammar of those functions. In particular :not(.a,.b) still fails, while :not(:is(.a,.b)) is a supported compound argument.

1. At the start of the argument save the cssparser cursor. Validate the **entire** argument as optional arbitrary contents before selector interpretation. Walk tokens including skipped branches and nested functions and blocks using parse_nested_block and Token::is_parse_error. A bad string, bad URL or unmatched closer fails this function even after an earlier successful alternative. Semicolon and exclamation tokens alone pass this check. Preserve tokenizer EOF closure. Reset the cursor for interpretation after success. No byte splitting or serialization. A bad token inside a nested :is() is also inside the outer argument, so the outer token check fails.
2. Bound the validation walk independently of the selector grammar. Use a checked descent through at most 32 nested blocks below the argument, counting all four opening token kinds. Reject descent 33 through shared Work exhaustion, including inside unknown functions. This engine guard leaves room for all 16 supported function levels and attribute blocks. It bounds stack use where cssparser 0.37's expect_no_error_token would recurse without a guard. On error let cssparser consume residual nested blocks with its iterative block skipper. Never use recursive scanning of untrusted depth. Test the boundary and a much deeper balanced input on the normal test stack. Validation incurs no selector charges. A token is revisited by at most the enclosing 16 supported functions.
3. Use one comma loop in parse_list_inner for outer strict, real strict and real forgiving lists. Keep the grammar decision explicit in ListContext and derive pseudo-element permission only from the outer case. Use cssparser's parse_until_before with Delimiter::Comma and its full-consumption check. Its consume-on-error behavior skips the remaining member through nested blocks. After each result inspect Work before any recovery. On success push the returned Selector. On ordinary failure reject strict lists and omit just this member in forgiving lists. Consume a comma and repeat, including a final empty member, or finish at exhaustion. Reject unexpected delimiters. Preserve the existing leading whitespace handling. Never reset work except at an outer member boundary. A blanket ignore-errors callback cannot abort promptly on exhaustion.
4. Keep member-local components, pseudo-element and weight. A malformed block, trailing tokens, unsupported name, relative selector, forbidden pseudo-element or invalid strict inner list loses the whole branch. A successful empty function stays a component. A hard limit aborts the outer list even through parse_pseudo and compound try_parse rollback. Keep the existing public Result and stylesheet recovery at the next rule.
5. Add one Is(Vec<Selector>) variant to SelectorComponent in types.rs with derived equality and hashing. Compute the retained maximum through one helper shared with parse_position. Empty gives zero. Use Specificity::saturating_add and add no class for :is(). The indexed wrapper still contributes its own class. Keep parser.rs parse_prelude's raw trimmed selector_text for CSSOM, including discarded branches. Update selector/mod.rs module documentation.

### 2.2 Decision on attempted members

Adopt **reject on attempt 512** per outer selector. Count one attempt before each forgiving member, including empty input, either side of a comma, malformed members and nested attempts actually reached. A rejected enclosing branch cannot refund inner attempts. A block skipped as part of an invalid selector is token-validated but never parsed as another selector list. Do not count commas in strings or nested non-selector blocks. Keep the counter in Work and use its sticky require check. Strict lists do not spend this allowance.

The existing component count alone charges nothing for a run of empty or unsupported members. A per-function reset would multiply that uncharged work across adjacent calls. Sharing the component counter would instead halve the accepted width for valid one-component branches. A separate allowance uses the same ceiling as charged components and accepts every all-valid nonempty list tree within the old budget because each such attempted member must contribute at least one component. Empty or failed branches can now hit a distinct limit. This is an engine limit on parser attempts, not a bound on source length or a grammar rule. Keep component rejection at 512, function rejection at 17 and filter rejection at 3.

### 2.3 Evaluation, scope and routing

In matching.rs match_simple call member with a present slice for Is, including an empty slice. Keep omitted of S as None. The same local, shift and member functions evaluate each complex branch right to left. Keep the current mode, subject and host. A definite success stops evaluation. Propagate pending through :is() and :not() with no inversion or fallback until resolved. Do not invoke a fresh public match from inside a branch. A selector that matches twice enters its population once.

In rank.rs depends inspect nested alternatives using nested, including under identity filters, negations and host functions. Retain the cutoff at a child or descendant combinator on each branch's own path. A shifted suffix goes through the same Mode::shift, including sibling.rs replay. Do not create new persistent tables. A pass is for one immutable read. Preserve occurrence identity for child cursors, type stream owners, reverse totals, sibling witnesses and completed parent searches. Equal text at different AST occurrences must remain distinct. No cursor survives a DOM edit.

**DOM.** Extend Selector::has_shadow_pseudo through all retained Is branches, including those under Not and NthChild. In document.rs and child_node/selectors.rs retain the shared post-parse reject_shadow_pseudos for querySelector, querySelectorAll, matches and closest. The resulting SyntaxError on valid :host is the existing defect #11-dom-selector-api-rejects-shadow-pseudos (L3). Report the new manifestation to PM using the existing addendum. If L3 removes the restriction first, follow that change and update the control with PM. No DOM mode in the parser.

**Style.** Keep the outer host and slot predicates separate from recursive DOM admission. In collect_matching_rules retain the outer direct-host and slotted exclusions. A host token buried in an alternative must not disqualify the ordinary route. Keep matches_in_context with the author sheet's own host or none. In collect_shadow_contexts route the host subject by eligibility of the rightmost compound, excluding slotted subjects. Leave matches_slot_leaf responsible for slot origin and assigned leaf. Preserve pseudo-element filtering, context rank and maximum among matching outer selectors. A mixed list can serve different subjects without duplicating a declaration for one subject.

- Use one CSS-side eligibility predicate over the subject compound, stopping at the first combinator in right-to-left storage. Require a nonempty compound and every simple selector to be eligible. Host and HostFunction qualify. Not requires its argument compound to qualify before inversion. Is requires at least one eligible alternative. Ordinary classes, types, universal, structural tests and identity filters cannot grant eligibility. A host token in a left compound or position filter is insufficient.
- Use that predicate for host routing and again when selecting alternatives on the featureless host. Skip ineligible branches before evaluation, including within negation. A branch that is eligible but false cannot let an ineligible class rescue it. Keep the underlying context-aware physical rank evaluator usable by existing direct probes such as host_and_slot_keep_separate_populations. Host stylesheet routing and alternative eligibility are distinct from the raw rank predicate. Do not change the existing parent stop at a shadow root or invent a traversal to a host. #11-shadow-tree-style-isolation keeps those decisions and host identity ownership.
- In the shared HostFunction arm test the calling host identity first. Evaluate its argument on that entity in its normal context, with the exposing shadow host removed. In a document this means None. For a host inside another shadow tree use its containing tree's context, never its own attached root. Resolve that context once per invocation using EcsDom::find_tree_root and shadow_host. Validate any enclosing host against checked_shadow_root before using it. Pass it by value into local and through child guards, reverse totals, sibling shifts and ancestor replay. Restore the caller naturally on return. Do not cache an answer across contexts. Each host function occurrence can pass the identity check for only the calling host in that read. Exercise identical nested filters inside and outside a host argument to detect aliasing.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Selectors L4 §3.2.1 | [eligibility](https://drafts.csswg.org/selectors-4/#featureless-elements) | featureless subject | collect_shadow_contexts and member | compound, list, negation | shadow rules |
| CSS Selectors L4 §3.9 | [reject](https://drafts.csswg.org/selectors-4/#invalid) | ordinary lists | parse_list_inner | empty, unsupported, trailing | DOM and CSS |
| CSS Selectors L4 §4.2 | [match any](https://drafts.csswg.org/selectors-4/#matches) | real selectors | parse_pseudo and match_simple | zero, one, many | DOM and CSS |
| CSS Selectors L4 §4.3 | [invert](https://drafts.csswg.org/selectors-4/#negation) | supported compound | local | true, false, pending | nested CSS |
| CSS Selectors L4 §13.3.1 | [filter forward](https://drafts.csswg.org/selectors-4/#the-nth-child-pseudo) | membership | parse_position and member | omitted, strict, nested | siblings |
| CSS Selectors L4 §13.3.2 | [filter reverse](https://drafts.csswg.org/selectors-4/#the-nth-last-child-pseudo) | membership | parse_position and member | same and opposite directions | siblings |
| CSS Selectors L4 §15 | [replace weight](https://drafts.csswg.org/selectors-4/#specificity-rules) | list maximum | parse_pseudo | empty, maximum, sum, clamp | competing rules |
| CSS Selectors L4 §16.1 | [parse and remove failures](https://drafts.csswg.org/selectors-4/#forgiving-selector) | invalid members | parse_list_inner | mixed, all, contextual | CSS and DOM |
| CSS Selectors L4 §17.1 | [parse](https://drafts.csswg.org/selectors-4/#parse-selector) | string entry | parse_selector_from_str | success and failure | scripts |
| CSS Selectors L4 §17.3 | [right-to-left match](https://drafts.csswg.org/selectors-4/#match-against-element) | same subject | local and shift | all four supported combinators | ECS reads |
| CSS SYNTAX 3 §7.2 | [arbitrary contents](https://drafts.csswg.org/css-syntax-3/#any-value) | complete argument | parse_pseudo | bad tokens, matched blocks, EOF | CSS and DOM |
| CSS Shadow 1 §3.2.3 | [normal context](https://drafts.csswg.org/css-shadow-1/#host-selector) | host identity then argument | match_simple | correct, wrong, absent | shadow rules |
| CSS Shadow 1 §3.2.4 | [assigned subject](https://drafts.csswg.org/css-shadow-1/#slotted-pseudo) | origin and leaf | matches_slot_leaf | in and out of slot | shadow rules |
| DOM §1.3 | [scope match](https://dom.spec.whatwg.org/#scope-match-a-selectors-string) | query roots | query_selector_all | first, static all, error | script text |
| DOM §4.9 | [matches](https://dom.spec.whatwg.org/#dom-element-matches) and [closest](https://dom.spec.whatwg.org/#dom-element-closest) | element reads | Matches and Closest | self, ancestor, miss, error | script text |

**Breadth decision for PM.** Four specifications cover a single admitted name in this approved three-PR program. Keep this slice together. The DOM rows observe existing consumers, CSS Syntax supplies the grammar used by Selectors, and host eligibility determines whether a retained alternative may match. An intermediate state with acceptance but incorrect scope or cascade would expose incorrect behavior to authors. A possible further cut would move the shared host argument correction and its direct controls to a prerequisite. That would change the approved PR 1 assignment and still require all mixed-list context tests here.

## §4. Acceptance before and after

### 4.1 Parent evidence and admission

Before production edits use only existing public interfaces on 4b137691. Capture failing tests per reader, including the incorrect host positives. Keep passing strict, shadow and limit controls distinct. Repeat those tests unchanged after implementation. Add private AST and counter assertions once the new variant exists. Use local equivalents of the supported portions of css/selectors WPT is.html, parse-is.html, query-is.html, is-specificity.html, is-where-error-recovery.html, is-where-pseudo-elements.html and is-where-shadow.html. Record upstream harness runs separately.

At the base a literal search for the two functional names in Rust and CSS under crates returned no hits. Recheck decoded names, generated CSS, multiline inputs, core and legacy UA sheets and selector fixtures. Compare ordered rule text and declarations for both UA sheets before and after. Use temporary parser tracing of decoded is and where Function tokens during existing suites, with positive mixed-case and escaped controls and a negative bare identifier. Separate newly added tests from existing inputs. Record every activation and remove tracing before commit. A UA policy change returns to PM.

Use parse_selector_from_str, parse_single_rule and parse_stylesheet. Pin retained member order and weights, pseudo-element association and following-rule survival on complete, balanced rule inputs. Use the string entry for unmatched delimiters and EOF. Cross-check CSSOM insertion, selectorText, cssText and re-insertion in crates/script/elidex-js/src/vm/tests/tests_cssom_sheet/child_positions.rs. An invalid outer list throws and leaves rule count unchanged.

| Case | Required observation |
|---|---|
| Function admission | :IS(.hit), escaped i in the function name and comments between complete tokens work. A space between colon and function, a bare :is, a space before the opening parenthesis and unsupported aliases fail. Preserve escaped commas in class names and commas inside quoted attribute values. |
| Branch boundaries | :is(, .hit, :unknown(a,b), [x="a,b"], .bad >, > .x, ) retains .hit then the attribute. Include unknown functions with nested square, curly and parenthesis blocks. A branch with a valid prefix and junk loses its entire prefix. |
| Empty | :is(), :is(,,), :is(:unknown) and :is(::before) parse, contain zero alternatives and miss. :not(:is()) matches ordinary elements. :is(:is(),.hit) retains two branches. |
| Pseudo-elements | On the parent :is(.hit,::slotted(*)) fails entirely. On the candidate it keeps exactly .hit, matches it and never trips DOM shadow rejection. :is(::slotted(*)) becomes a valid miss. Repeat after a combinator, under :not() and inside of S. Also drop :before, ::after and ::slotted(*)::before. Keep :is(.hit)::before as an outer target. |
| Token errors | Pair :is(.hit,:unknown(])) and a bad URL or newline-broken string after an invalid prefix with balanced :unknown(a,b). The former fail the whole function. Test errors several blocks below a skipped member and inside a nested :is(). Semicolon and ! as failing selector members leave .hit. At EOF :is(.hit closes implicitly. A stray closing token after a completed function still fails the outer list. |
| Strict lists | .hit,:unknown fails. :nth-child(2 of :is(.hit),:unknown) fails. :nth-child(2 of :is(.hit,:unknown)) counts .hit. :is(.hit,:nth-child(2 of .hit,:unknown)) keeps only .hit. Repeat for reverse positions, invalid typed of S and nested negation within the supported subset. |
| Weight | :is(.hit,#absent) weighs (1,0,0) even on .hit alone. :is(.hit,#bad:unknown) weighs (0,1,0). :is(#kept:is()) weighs (1,0,0) and misses. .x:is(.hit,#absent):is(div,.y) weighs (1,2,0). :nth-child(2 of :is(.hit,#absent)) weighs (1,1,0). Verify saturation at the helper boundary with constructed values. |

### 4.2 Hard limits and stack

Use generated inputs. Independently assert spent attempts, component count and sticky exhaustion at the private parser boundary. For strict public failures append a valid outer member and require failure of the whole list. Place a good alternative first and last inside the over-limit function to prove that matching order cannot rescue parsing.

| Construction | Expected boundary |
|---|---|
| 510 commas then .hit in one argument | 511 attempts and two components succeed. One more comma fails. Repeat using unsupported functions with internal commas instead of empty members. |
| Two adjacent calls with 255 and 256 empty members | Succeed with 511 attempts. Increase the first by one and fail. Across an outer comma two 511-attempt calls succeed. Across strict filter branches the two calls still share the allowance. |
| Inner call of 509 empty members followed by junk in the first outer branch, then .hit | Outer two plus inner 509 succeed. One more inner attempt is fatal even though that branch would be dropped. |
| 510 valid universal branches | 511 components including the wrapper succeed. One more branch fails on components before the attempt cap. Repeat with 509 classes then an unknown pseudo in a discarded branch followed by .hit. Its 509 spent charges still count. |
| 16 nested calls around .hit | Success. A seventeenth recognized call fails even behind .hit. Two nested of S filters with :is() interleaved succeed. A third fails through recovery. |
| Unknown balanced function and nested blocks beside .hit | Total validation depth 32 under the function succeeds and drops the unknown member. Depth 33 and a 10,000-block case fail safely. Verify on the ordinary debug test stack including an enclosing recognized path near its own limit. |

In selector/tests/child_positions.rs combined_limits_on_the_normal_stack retain the parsed 14-host, two-filter, 495-class case and correct the match to false. Keep the original long child chain. For a successful deep evaluation replace only the inner 13 host functions with singleton :is() calls. Pin 511 charges, depth 16, two filters, one extra class, and separately one extra wrapper with one class removed. Also run a near-budget sibling chain within a logical branch to exercise combined matcher frames.

### 4.3 DOM and style

Use crates/dom/elidex-dom-api/src/child_node/tests/selectors.rs, document.rs controls and crates/script/elidex-js/src/vm/tests/tests_element_subtree_query.rs. For a parent .group and a single .hit child, check true, self, child and singleton for :is(.hit,:unknown), then false, null, null and empty for :is(). The child finds its parent via closest(:is(.group)). Check syntax errors on empty roots too. While the L3 restriction holds, :is(.hit,:host), :is(:host,.hit), retained host under negation and a valid host in an of S filter throw across all four APIs. An invalid branch containing :host followed by junk is removed before admission. Prove that an earlier match does not hide a retained forbidden branch.

In elidex-style tests/selectors_pseudo.rs use equal origin, layer and importance. Put red :is(.hit,#absent) before blue .hit and require red. Replace the ID branch with #bad:unknown and require blue by source order. Compare a matching .hit and nonmatching #absent as separate outer selectors against a later .hit to require blue. Check multiple matching alternatives against a later equal class and a competing two-class rule. Verify one-based forward and reverse winners with overlapping branches and generated ::before at the outer subject.

In tests/shadow_compat.rs check both matching and computed values. Use a non-inherited property, contrasting fallback and positive values, and an isolated sheet for each route.

- A document rule :is(:host,.hit) matches .hit normally. A shadow sheet with that rule reaches its host and a .hit shadow child but no unassigned light child. A host with .hit and no .x misses :is(:host(.x),.hit). Adding .x makes the host match. Check :not(:is(.hit)), :not(:is(:host(.x),.hit)), an empty function under negation, a class conjoined with :host, and a host token only on the left of a combinator. The featureless subject cannot gain eligibility through negation or an ordinary class.
- In physical_tree_and_shadow_context give only the second div class target. :host(:nth-child(1 of :host)) must miss where the parent incorrectly succeeds. :host(:nth-child(1 of .target)) must hit only for the correct host. Test both directly and wrapped in :is(). Add a nested shadow host, absent context and a host argument with reverse filtered rank. Preserve the existing slot and rank controls. These and the deep test above are the two approved expectation corrections.
- Verify :is(slot,.other)::slotted(:is(.hit,:unknown)) on assigned .hit, unassigned .hit and assigned miss. Preserve a slotted leaf's physical rank and an origin mismatch. Check a nested :is() in the host argument, a matching and missing host branch alongside ordinary alternatives, and no duplicate declarations when alternatives overlap.

### 4.4 Same-sheet changes

Use the ScriptSession path in crates/shell/elidex-shell/src/content/event_loop/tests/child_positions.rs. Reuse exercise for the four existing EDITS columns with each filter replaced by :is(original-filter,:unknown) and also wrap the indexed selector itself. Retain the independently specified IDs after each edit, including moves between p and q, removal, reinsertion, class changes and ancestor changes.

Add a separate stable-reference sequence with .group containing three spans A, B, C in that order. Only A starts with class hit. Match span:is(.group > .hit,#chosen,:unknown). Keep the same parsed sheet with a white span fallback, green test rule and later red span.hit. Use handles independent of the changing ID.

| Edit | Ordered matches and green subjects |
|---|---|
| initial | A |
| set B's ID to chosen | A B |
| move B before A | B A |
| clear the parent class | B (A is red) |
| restore the parent class | B A |
| move B before C | A B |
| restore B's ID | A |
| remove then restore A's class | empty then A |

Immediately after each edit check matches and closest per handle, first and ordered all results, and the previous static list's identities and order. Verify the normal pump_turn observes the new DOM version and computed colors. Require the next idle turn to produce no extra display list. Keep tree order unchanged for attribute-only edits. No forced restyle or fresh sheet.

## §5. Work and release evidence

Extend selector/tests/child_positions/ranks.rs with the existing compare and measure helpers. Compare every subject against the independent traversal mode and explicit ordered IDs on small trees. Cover detached elements, text and comments, mixed types and namespaces, all-hit and all-miss alternatives, early pending then success, identity formulas, negation, both directions, gaps, and a nested list on either side of sibling and ancestor combinators. Retain the direct X39 controls.

For widths m = 32, 64, 128, 256, pair each existing shifted_alternative_counts input with the same filter list wrapped in :is(). Use exactly the same sibling fixture and order. The expensive branch is :nth-child(even of :nth-child(4) ~ span). Test both orders with and without the two gaps at t = m/2 + 1 and t + 1. Compare all Counts fields and IDs to the unwrapped input. In particular:

- With .hit first and no gaps, select odd indices and require zero second-branch visits, replay and totals. Across all reads root visits equal m(m+1)/2. With gaps remove t before taking every other member. The last read requests the second branch twice and replays t−1 positions.
- Keep the existing expected general sibling, second-branch, replay and root formulas in both orders. Repeat paired inputs with reverse outer direction and compare exact per-subject counts against the direct list. For the ancestor case wrap :nth-child(257) ~ div > span + span in :is() inside the existing odd filter and verify the same completed parent searches. Keep the same sheet across the parent insertion and removal from the X39 control (red counts 0, m/2, 0).
- Repeat mixed direction, typed and alternating-name RANK_INPUTS with an :is() around a nested position, preserving actual tags, order and all IDs. Require no independent scans newly introduced by the wrapper. Check that a failed subject guard never launches a rank stream. Use the ordinary stack for the long-chain cases.

For timing, use temporary release probes in elidex-style on the same inputs and an unwrapped control in the same binary. Record revision, command, build profile, selector, width, tags, gap indices and verified hit IDs. Time the last subject, the complete ordered walk into a preallocated buffer and resolve_styles separately. Warm up once, then take the median of three timed calls with parsing and result inspection outside the timer. Check every result and color after each call. Join the counter and timing rows by input, including the parent control. At width 256 investigate and resolve a median exceeding twice its paired control for the full walk or style, or growth above 5× from 128 to 256. Repeat noisy rows in isolation. Stop for PM if confirmed regressions require a different evaluation strategy. No bound on arbitrary independent selector queries follows from these measurements. Remove timing code before the final suite.

## §6. Verification and exit

Use selector_is in new test names or module paths in all five crates. Check nonzero selected counts. Run the public groups on the parent and candidate, then release controls and complete affected suites under PM's Cargo allocation. Retain separate logs for parent failures, green cases, decoded-name inventory and release measurements. Keep direct controls for previously supported selectors.

~~~sh
cargo test -p elidex-css --all-features -j 2 selector_is
cargo test -p elidex-dom-api --all-features -j 2 selector_is
cargo test -p elidex-style --all-features -j 2 selector_is
cargo test -p elidex-js --all-features -j 2 selector_is
cargo test -p elidex-shell --all-features -j 2 selector_is
cargo test -p elidex-css --all-features --release -j 2 child_positions -- --show-output
cargo test -p elidex-style --all-features --release -j 2 selector_is_timing -- --show-output --test-threads=1
cargo test -p elidex-css -p elidex-dom-api -p elidex-style -p elidex-js -p elidex-shell --all-features -j 2
cargo fmt --all
git diff --check
~~~

Run the local CI and independent implementation review. Record any plan delta before publication. The slot remains open for :where(), including the change from an unsupported branch inside :is() to a retained zero-weight branch. No alias, UA edits, VM-only matching path or change to DOM shadow policy is part of this slice.
