# Match :where() with zero specificity

X40 PR 2 · #11-selector-is-where · PM 1799 / 1800 · base 3f6b6b0f (#1016) · [approved umbrella](2026-12-selector-is-where-umbrella.md) · [PR 1 controls](2026-12-selector-is.md)

## §1. Change and boundary

Authors can lower the weight of a selector without changing its membership. Admit one decoded function name at the existing logical-list site. Keep the complete PR 1 controls and repeat the [umbrella acceptance matrix](2026-12-selector-is-where-umbrella.md) for both names. PR 2 finishes the approved slice. A separate admission-only change would expose a selector before its cascade weight is correct.

Only crates/css/elidex-css/src/selector/ needs production logic. Replace SelectorComponent::Is with a single MatchesAny component carrying a kind (Is or Where) and the same owned list. Define the kind alongside the component in types.rs with structural equality and hashing, and expose it with SelectorComponent through selector/mod.rs and the crate root. Check all consumers. Preserve branch order, identity and each branch's own specificity, including IDs under :where(). Equal membership or equal final weight must not erase the kind. No compatibility alias.

In parse.rs classify the decoded function name once, ASCII case insensitive. Use one parse_pseudo arm, one function entry, the same validate_argument and ListContext::Forgiving loop and the same component charge. Add maximum with saturating_add for Is and add zero for Where. Never reset specificity already earned in the compound. Keep the maximum of retained alternatives separate from the maximum of matching selectors in an outer rule. Matching, rank dependency analysis and both recursive shadow checks must destructure the same list regardless of kind. No new traversal, context, persistent ECS state, style pass, VM algorithm or UA rule.

## §2. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Selectors L4 §4.4 | [zero weight](https://drafts.csswg.org/selectors-4/#zero-matches) | same behavior as :is() | parse_pseudo | Is, Where | strings and rules |
| CSS Selectors L4 §4.2 | [match any](https://drafts.csswg.org/selectors-4/#matches) | alternative membership | match_simple | none, one, many | DOM and style |
| CSS Selectors L4 §16.1 | [recover](https://drafts.csswg.org/selectors-4/#forgiving-selector) | complete members only | parse_list_inner | empty, valid, invalid | nested functions |
| CSS Selectors L4 §15 | [calculate](https://drafts.csswg.org/selectors-4/#specificity-rules) | nested maxima | parse_pseudo and parse_position | sum, zero, clamp | cascade |
| CSS Selectors L4 §3.2.1 | [featureless](https://drafts.csswg.org/selectors-4/#featureless-elements) | host eligibility | allows_shadow_host | subject and branch | shadow sheet |
| CSS Shadow 1 §3.2.3 | [host argument](https://drafts.csswg.org/css-shadow-1/#host-selector) | normal context | match_simple | right, wrong, absent | shadow sheet |
| CSS Shadow 1 §3.2.4 | [assignment](https://drafts.csswg.org/css-shadow-1/#slotted-pseudo) | physical parent | matches_slot_leaf | origin and leaf | assigned node |

The inherited grammar, indexed position, DOM and syntax rows of PR 1 §3 still apply unchanged. The shadow rows test existing paths. Only the zero-weight policy is new.

## §3. Intersections and failing controls

Run public cases first with only test edits on 3f6b6b0f. Record a failure in each affected crate before production edits. Add private shape assertions after the representation changes. Keep direct :is() controls. Use local equivalents for the supported portions of css/selectors parse-where.html, where.html, is-specificity.html, is-where-pseudo-elements.html, is-where-error-recovery.html and is-where-shadow.html. Report any upstream runs separately.

**Admission × recovery.** Replace where_is_still_unsupported in selector/tests/selector_is.rs and the matching JS false control. On the parent a standalone :where(.hit) fails. In :is(.other,:where(.hit)) only .other survives. Require two retained branches, both classes independently matching and overall weight (0,1,0). Keep :unknown as a permanently invalid control. Verify both nesting orders, mixed case, escaped names, comment boundaries, nested and quoted commas, empty lists, all-invalid lists and negation of an empty list. Drop ::slotted(*) and ::before inside, preserve an outer ::before. Preserve rejection of an invalid outer list and a strict of S list. Repeat PR 1 §4.1 token, EOF, rule survival, parse_single_rule and CSSOM source/reinsertion controls for :where().

**Recovery × work.** Repeat PR 1 parser boundaries for both names. Mix wrappers along one path. Reject attempt 512, component 512, function 17, filter 3 and validation descent 33 even through discarded branches. Accept one below each independently. Retain the full-depth normal-stack hit with one outer :host(), 13 wrappers, two filters and 495 classes. Reject an extra class and separately an extra wrapper with one class removed. Keep the all-host miss and long sibling chain. Preserve spent work on failed alternatives and reset only at the outer comma.

**Weight × membership.** On a span.hit with no matching ID, assert these numeric weights and computed winners using green for the selector under test and red for its competitor. Use one origin and layer. Repeat with an actual ID match and the same class. For positions use the only child.

| Green selector | Weight | Red competitor and source order | Winner |
|---|---|---|---|
| :where(.hit,#absent) | (0,0,0) | earlier .hit | red |
| :is(.hit,#absent) | (1,0,0) | later .hit | green |
| :is(:where(#absent,.hit),span) | (0,0,1) | earlier .hit | red |
| :where(:is(#absent,.hit)) | (0,0,0) | later * | red |
| .hit:where(#absent,span) | (0,1,0) | earlier .hit | green |
| :nth-child(1 of :where(#absent,.hit)) | (0,1,0) | later .hit | red |
| :nth-last-child(1 of :is(#absent,.hit)) | (1,1,0) | later .hit | green |

Also reverse ties, test a discarded #id:unknown, and test the outer rule :where(.hit),#absent against .hit before and after assigning that ID. Preserve saturation outside the zero contribution. Verify inequality of the two parsed kinds even for :is(*) and :where(*).

**Context × admission.** Repeat PR 1 §4 DOM, style, assigned leaf and host argument cases with both names using shared fixtures. Retained :host inside either nesting order still triggers the existing post-parse SyntaxError across querySelector, querySelectorAll, matches and closest (#11-dom-selector-api-rejects-shadow-pseudos, L3). A discarded pseudo-element branch does not. If L3 removes that restriction first, use the revised behavior. Reuse all eight selector_is_shadow_host_stops_combinators cases and selector_is_slotted_parent_uses_light_tree including class mutation. Require .h and :where(.h) to agree on the physical parent. Keep the shadow boundary intact. Reuse the host identity, reverse population and wrong-host controls. Keep shadow_compat.rs below 1000 lines by sharing inputs or placing new groups in a child module.

**Mutation × cascade.** Parameterize the existing shell A/B/C test over both names with the same sheet per run. Keep all PR 1 §4 edits and ordered IDs A, AB, BA, B, BA, AB, A, empty, A. Check all four synchronous reads and the earlier static list at each step. For span:where(.group > .hit,#chosen,:unknown), the later span.hit keeps A red whenever A has class hit, even while A matches. A turns white on class removal. B is green only while chosen, C stays white. Preserve the :is() winners, DOM version and idle-turn checks. Repeat the sibling and ancestor mutation fixtures with equivalent weights on the fallback so the selected set remains observable.

## §4. Counts, inventory and exit

Apply PR 1 §5 to :where() with the same fixture generators, expected IDs and direct controls. At widths 32, 64, 128 and 256 compare every Counts field per subject and in aggregate in both directions, both alternative orders and with and without the two center gaps. Include the all-hit zero second-branch case, mixed direction, typed, alternating names, ancestor searches and same-sheet parent insertion/removal (red counts 0, m/2, 0). Compare independent small-tree traversal including detached nodes, non-elements, namespaces and pending branches. Check all hits and colors before accepting timing rows. In one release binary pair direct and wrapped last subject, full walk and resolve_styles. Exclude parsing and inspection, warm once, use median of three and join to work counts. Repeat noisy rows and investigate full or style ratios above 2 at 256 or growth above 5 from 128 to 256. Escalate a confirmed change requiring new evaluation strategy.

Before changing admission trace decoded where tokens in existing suites, with separate mixed-case and escaped positives and a bare negative. Account for the two intentional CSS and JS controls separately from generated rules, fixtures and UA input. Compare ordered core and legacy UA rule text and declarations before and after. Report unexpected activation to PM. Remove temporary tracing and measurement code.

Under PM allocation run each targeted group separately on parent and candidate, check nonzero selection, then release controls and all affected suites. Keep the new public tests selectable by selector_where. Keep logs with revision, inputs, counts, timing and commands.

~~~sh
cargo test -p elidex-css --all-features -j 2 selector_where
cargo test -p elidex-dom-api --all-features -j 2 selector_where
cargo test -p elidex-style --all-features -j 2 selector_where
cargo test -p elidex-js --all-features -j 2 selector_where
cargo test -p elidex-shell --all-features -j 2 selector_where
cargo test -p elidex-css --all-features --release -j 2 child_positions -- --show-output
cargo test -p elidex-style --all-features --release -j 2 selector_where_timing -- --show-output --test-threads=1
cargo test -p elidex-css -p elidex-dom-api -p elidex-style -p elidex-js -p elidex-shell --all-features -j 2
cargo fmt --all
git diff --check
~~~

Run local CI and independent implementation review. Report completion of #11-selector-is-where only after landing and retain the separate L3 restriction. No extension to :not() grammar, new pseudo-elements or UA changes.
