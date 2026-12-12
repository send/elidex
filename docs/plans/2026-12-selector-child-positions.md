# Child positions with a selector list

PR 3 of [X39](2026-12-selector-indexed-and-typed-children-umbrella.md), PM 1783, #11-selector-indexed-and-typed-children. Base a2d5fc13 (#997, including #996). Complete the seven predicates by landing :nth-child() and :nth-last-child() together with optional of S. Consume [PR 0](2026-12-selector-pseudo-class-admission.md)'s identifier admission, [PR 1](2026-12-selector-typed-endpoints.md)'s population tests and [PR 2](2026-12-selector-typed-positions.md)'s arithmetic and traversal. This is the last implementation slice. Keep the slot open through the cross-reader verification.

## §1. One selector for synchronous reads and style

### Parsing and representation

At this base crates/css/elidex-css/src/selector/parse.rs dispatches function tokens in parse_pseudo, under try_parse. Extend that dispatch to recognize the two decoded ASCII case-insensitive names. Keep the adjacency rule after a colon. Share the direction and formula reader with both typed functions. Add a child-position variant of SelectorComponent in selector/types.rs with NthDirection, AnPlusB and an optional nonempty list of Selector values. A vector provides the recursive indirection. Derive Hash for Selector alongside its existing equality so SelectorComponent retains its value semantics. Do not store a second formula parser, argument strings, or references into CSS source.

1. On the nested block use AnPlusB::parse. It leaves tokens after the formula alone, including after the split-minus boundary correction. If exhausted, count all element siblings in any namespace. An explicit universal selector has identical membership. No namespace syntax extension.
2. Only a child function may continue. Require a decoded ident matching of, then a nonempty complex real selector list. Token boundaries matter. Accept `2 of.hit`, `2 OF[hidden]`, `2 of/**/span`, escaped identifiers and comments separating tokens. Reject `2of .hit` (dimension), `n ofhit`, a second formula and any leftover delimiter. A tag named of or even in S is legal.
3. Factor the list loop from selector/mod.rs into a shared parser with explicit context, used by parse_selector_list and the nested call. Each member goes through the same parse_one_selector logic, including whitespace descendants, explicit combinators, attribute blocks and nested functions. Each branch stores its own right-to-left components. Split only on commas at this list's level. Reject leading combinators and leading, trailing or consecutive commas. Keep S strict. Use the existing supported vocabulary, including :not() with one compound. Do not add :is(), :has(), :scope, relative selectors or general selector lists in :not().
4. Keep real-selector mode independent of CompoundContext. Carry it across the first compound, both combinator paths, nested functions and nested lists. Forbid pseudo-elements anywhere in S, including :before, ::after and ::slotted(). Slotted is a component, so checking Selector.pseudo_element alone misses it. The outer selector can still end in ::before or ::after. Start an S branch as a new complex selector, without resetting inherited resource limits. Preserve current direct functional nesting restrictions, e.g. :not(:not(.x)) is unsupported. Test :not(:nth-child(2 of :not(.x))) and a typed argument inside S.
5. Require exhaustion of each inner list, the nested block and the outer list. Use parse_nested_block with a local result and append the component and specificity only on success. A rejected suffix must remain visible to the caller even when try_parse resets to a valid prefix. Keep CSS tokenization and existing end-of-input block recovery. Check malformed attributes, dangling combinators and trailing tokens in both descendant and explicit paths. Do not leave mutations in vectors or specificity after a failed speculative parse.
6. Specificity is one class unit plus the lexicographic maximum over the complete argument list, or zero extra for omission. Use Specificity's derived Ord and saturating_add. Pick one tuple before adding. Do not sum alternatives, take per-field maxima, or choose only matching branches. Keep the cascade's separate maximum over matching **outer** selectors. Test nested lists, negation and pseudo-element addition.

### Membership and context

In selector/matching.rs dispatch from match_simple. A candidate must satisfy EcsDom::is_element and the filter itself. Use any over S with the same host and the full complex matcher on that candidate, even when the outer subject is on a different compound. A candidate that passes two alternatives contributes once. Pass the same membership predicate into selector/traverse.rs matches_position for previous or next element siblings. Expose the helper to its sibling module. Share the step selection with typed positions. Keep the one-based count, early exit for position one and signed i128 calculation. No formula can make a failed subject match. For a detached element there are no other candidates. Preserve non-element parents, physical tree boundaries and existing untyped endpoint fast paths.

Use direct element links in crates/core/elidex-ecs/src/dom/tree/navigation.rs. A slot assignment never changes a leaf's physical index. Complex selectors inside S start at each sibling, can inspect ancestors outside a query subtree, and keep the matching engine's shadow-root stop. Test child and descendant combinators against a Document and DocumentFragment as well. In particular `* > .hit` needs an element parent. At this base match_components passes non-shadow parents to match_simple and Universal unconditionally succeeds. Pin that case before implementing. Ensure combinator candidates are elements in the shared matcher so a universal or negation cannot qualify a non-element ancestor. Check shadow boundaries before walking farther. Preserve #996's DomString comparisons for ID, class tokens and attribute values, including isolated units distinct from U+FFFD. No lossy conversion or cache key.

Separate these two consumers of the current shallow shadow checks.

- DOM policy. In selector/mod.rs make has_shadow_pseudo a recursive occurrence check through Not, HostFunction, Slotted and all filter branches. A direct host, host function or slot already answers yes. In crates/dom/elidex-dom-api/src/document.rs reject_shadow_pseudos uses this check before traversal, as do Matches and Closest through child_node/selectors.rs. Check the complete list even if the first branch matches, including :not(:host) and a host hidden in an unused branch of a nested filter. This is the project's DOM admission policy. Verify the pre-existing direct negation gap separately.
- Stylesheet routing. In crates/css/elidex-style/src/cascade/mod.rs the ordinary rule guard currently calls has_shadow_pseudo. Preserve its existing **outer** test there using has_host and has_slotted, which remain shallow. Preserve collect_shadow_contexts and the origin/leaf split in matches_slot_leaf. A filter mentioning :host does not turn its subject into a host. A plain stylesheet with `span:nth-child(1 of .hit, :host)` must still style a qualifying span. A host rule `:host(:nth-child(1 of :host))` must match only with the supplied host, even after an unrelated preceding sibling. Test `slot::slotted(span:nth-last-child(2 of .hit))` with a following unassigned hit and a slot in another root as a control. A nested ::slotted() in S always fails parsing. X10 retains the general shadow policy.

### Bounds and work per read

Use explicit parse-time limits. These are implementation limits on the supported subset. Never cut off a sibling scan, convert work exhaustion to a false predicate under negation, or return a partial query list.

- Carry a decreasing function depth through every recursive compound and list path, including :host(), :not() and ::slotted(). Allow 16 simultaneous selector functions, reject the seventeenth before recursing. Carry a separate remaining filtered depth of two along each path. This admits a filter containing another filtered position, including mixed directions. Reject a third nested of S at parse time. Parallel branches at the same depth are independent. An unfiltered or typed formula ends a path. The second bound limits repeated scans, which a stack bound alone would allow to compound sixteen times. Cover 2 and 3 with nested of S and 16 and 17 with host functions, including an intervening negation. These finite limits are local admission policy and can reject otherwise valid CSS. Two filtered levels exercise nested lists and both scan directions while limiting the extra powers of m above the PR 2 baseline. Keep the depth for parse_nested_block callbacks separate from the DOM ancestor guard.
- Extend the existing MAX_SELECTOR_COMPONENTS protection to the full subtree of each outer complex selector with a filter. Count simple components, combinators, nested compound components and all S branches together. Use the existing strict less-than-512 boundary. Check on each accepted append, including inside a long single compound. Each branch costs at least one component. Speculative parsing must restore its budget on rollback. Start a fresh allowance per outer selector, never per filter member. Preserve ordinary non-filter list capacity. Test a function with 510 universal branches (511 including the function) and 511 (512), an extra outer component, a long descendant path, many invalid alternatives, and a valid independent next selector. Check the deepest allowed combination on the normal test stack. If additive recursion through match_components is too deep, consume straight simple runs iteratively in the common matcher before proceeding.

### Rank sharing and nested work

The [PR 2 measurement](2026-12-selector-typed-positions.md) timed both directions over repeated spans. One unoptimized style pass at 256, 512 and 1,024 spans took 69.90, 200.35 and 773.72 ms. The two scans examine m(m−1) peers in total. These are observations on a different build profile from the optimized experiments below.

For a single subject, the reference algorithm takes one membership test plus one per directional candidate, constant auxiliary space per active level and no sibling vector. The membership cost matters. For `:nth-child(odd of :nth-child(n of .hit))` with every sibling a hit, without shortcuts the inner filter visits j elements for candidate j. A pass over m subjects visits m(m+1)(m+2)/6 innermost candidates, including subjects. For an inner reverse scan the sum is over (m−j+1)² for j from 1 through m. With an additional unfiltered positional predicate in the innermost list, another factor of m is possible. A general sibling combinator can search multiple candidates too. The depth bound limits repeated scans from nested positions. Work still depends on list width and combinator paths. Test odd/even separately so an always-true n shortcut cannot mask rescans.

Compare these approaches before closing the slice.

- Keep the shared directional predicate as the correctness reference for a single lookup, for arbitrary complex branches and for nonsequential visits. After subject qualification, n can return true without a peer walk. For a constant positive target, a scan can stop when the count exceeds it. Neither shortcut solves repeated parity queries. Keep the existing first-peer visit tests and verify identical answers with shortcuts disabled in a test-only oracle.
- For the experiment use two streaming passes over one physical parent during one immutable read. First collect totals, then maintain counts so far. For each qualifying element its forward rank is the new count and reverse rank is total minus count plus one. Count once per list, including overlaps. For typed ranks group by namespace and exact local name. For nested filters compute inner totals first, then outer totals using inner ranks, then emit the outer results. Reverse inner ranks require their own totals before the next pass. For a chain of d sibling-local predicates this costs at most d+1 linear passes with O(d²m) predicate work and O(d) counters for a single population per level. Distinct expanded types require extra counters proportional to distinct types. A predicate on a different parent or a combinator testing a different subject cannot reuse the current subject's rank.
- Compare in a temporary test driver against the public matcher for every ID, including the reversed, sparse, overlapping and moved cases. Keep totals within the current walk and context. Discard on return. No per-entity match cache, observer, persistent table or new version. A streaming fold can benefit a full sibling walk. QuerySelector can stop at the first result, closest visits ancestors and a projected style walk may visit leaves in a different order from physical siblings. Neither a global cursor nor a count advanced only for elements reaching a particular cascade rule is correct. An order-independent fallback must remain exact.
- For this slice use the common predicate without a new traversal protocol across CSS, style and DOM. Before deciding whether to retain independent scans, compare the visit counts and median full-list times of ordinary matching and the streaming fold at each width, including the quartic case below. Report the speedup and how both costs grow as width doubles. If nested work is impractical at the required widths, bring the measurements and a concrete walk-scoped proposal to PM before landing. If sharing needs new reader APIs or a follow-up, obtain a named owner and record it before closing PM 1783. Do not assume an absolute latency target from a debug sample.

With the PM Cargo slot, record toolchain, profile, widths, command, head, expected and observed visits and elapsed times here and in the PR. In an optimized build run one warmup and report the median of three runs excluding fixture construction and assertions. Measure single lookups at the far end, all sibling lookups and resolve_styles separately. Use 256/512/1024 repeated spans for both typed and unfiltered odd/even and both directions of `odd of .hit`. Use 32/64/128 first for `even of :nth-child(even)`, `odd of :nth-last-child(odd of .hit)` and the all-hit control above. Repeat with alternating hits. Double widths only while feasible and report the last completed width and any incomplete trial. Count visits in a separate instrumented run to avoid timing the counters. Compare equivalent traversal work, keeping style time separate from the isolated fold. Remove instrumentation before commit.

Include `:nth-child(odd of :nth-child(even of :nth-child(even)))` at widths 32, 64, 128 and 256 in the optimized comparison. This combines two filters with a terminal unfiltered position. The inner predicate selects even positions, the middle selects multiples of four and the outer selects positions 4, 12, 20, … . Require both algorithms to return exactly those IDs in document order.

For the ordinary full-list scan, count every innermost element visit including the subject. Each inner call at position j costs j visits. The middle predicate checks its subject first and scans predecessors only for even subjects. The outer predicate scans predecessors only for subjects divisible by four. This yields quartic work. Check the instrumented ordinary scan against these calculated counts. Record the fold's actual counts across all passes separately, including setup. Investigate any mismatch before using the timings.

| Span children | Expected innermost visits across all subjects |
|---:|---:|
| 32 | 10,692 |
| 64 | 126,024 |
| 128 | 1,694,608 |
| 256 | 24,691,488 |

### Measurement record at 766b9b0d

Temporary probes on the implementation above used rustc 1.99.1. I removed the counters before timing and removed both probes before Stage 2.

- `cargo test -p elidex-css --all-features -j 2 ordinary_walk_probe -- --show-output` counted innermost visits, including subject checks. An independent prefix sum of costs in each direction checked every count. Start at one per element. At each level keep the subject cost on a miss, otherwise replace it by the cumulative cost through that subject. An identity n keeps only the subject cost. Compute membership in the next population by parity of the qualifying rank. All 45 counts and ordered ID lists agreed, including the four quartic predictions.
- `cargo test -p elidex-style --all-features --release -j 2 position_time_probe -- --show-output` used the release profile, one warmup and the median of three timed calls per column. One div contained m spans. Single tests the last element for forward scans and the first for reverse scans. In alternating rows the last element fails the class filter immediately. Ordinary and fold both walked the physical elements and consumed each entity and result. Style timed a separate resolve_styles call with the ordinary matcher, a child combinator and a red text declaration. Construction, parsing and result checks were outside the timers. Every result matched the fold, including after moving the last child to the front. The style check compared every child's color before that move.
- The isolated streaming fold used fixed populations and parity operations for these expressions, one total pass per level plus one output pass. Fold visits include all passes, counted separately. The type experiment had one expanded name. It did not measure a general name table, arbitrary selector compilation or integrating the fold into style. Ratios describe this experiment only. The first type+ sample was noisy and small samples are timer-sensitive.
- Type and all use forward odd (+) and reverse even (−) over same-type and all siblings respectively. Hit uses odd of .hit from each end. Even is even of :nth-child(even), reverse is odd of :nth-last-child(odd of .hit), identity is odd of :nth-child(n of .hit), quartic is the three-position case above and overlap is odd of .hit,.also. Hits carry both classes. Alt marks only odd-numbered elements as hits. All time columns are in microseconds. Gain divides ordinary by fold. Growth gives the respective time ratios against half the width.

| Case | m | Ordinary visits | Fold visits | Single | Ordinary | Fold | Style | Gain | Growth ordinary / fold |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| type+ | 256 | 32896 | 512 | 24.42 | 3163.17 | 47.38 | 1690.67 | 66.8 | — |
| type+ | 512 | 131328 | 1024 | 12.46 | 3236.21 | 27.08 | 5081.75 | 119.5 | 1.02 / 0.57 |
| type+ | 1024 | 524800 | 2048 | 25.17 | 13538.83 | 56.67 | 18757.21 | 238.9 | 4.18 / 2.09 |
| type- | 256 | 32896 | 512 | 6.17 | 873.33 | 13.92 | 1669.75 | 62.8 | — |
| type- | 512 | 131328 | 1024 | 12.42 | 3580.13 | 27.92 | 5378.92 | 128.2 | 4.10 / 2.01 |
| type- | 1024 | 524800 | 2048 | 25.38 | 14710.83 | 58.25 | 19183.83 | 252.5 | 4.11 / 2.09 |
| all+ | 256 | 32896 | 512 | 3.33 | 456.21 | 7.83 | 1402.75 | 58.2 | — |
| all+ | 512 | 131328 | 1024 | 7.08 | 1799.25 | 16.21 | 3864.21 | 111.0 | 3.94 / 2.07 |
| all+ | 1024 | 524800 | 2048 | 15.50 | 7517.08 | 32.67 | 11481.79 | 230.1 | 4.18 / 2.02 |
| all- | 256 | 32896 | 512 | 3.92 | 526.88 | 8.21 | 1378.00 | 64.2 | — |
| all- | 512 | 131328 | 1024 | 7.79 | 2046.79 | 16.21 | 3691.83 | 126.3 | 3.88 / 1.97 |
| all- | 1024 | 524800 | 2048 | 15.88 | 7194.42 | 32.46 | 11147.00 | 221.6 | 3.51 / 2.00 |
| hit+ | 256 | 32896 | 512 | 8.17 | 1042.42 | 17.38 | 2241.29 | 60.0 | — |
| hit+ alt | 256 | 16512 | 512 | 0.08 | 671.83 | 18.58 | 1837.96 | 36.2 | — |
| hit+ | 512 | 131328 | 1024 | 20.38 | 5208.08 | 46.42 | 8368.92 | 112.2 | 5.00 / 2.67 |
| hit+ alt | 512 | 65792 | 1024 | 0.08 | 2618.46 | 39.75 | 5075.38 | 65.9 | 3.90 / 2.14 |
| hit+ | 1024 | 524800 | 2048 | 37.75 | 20794.29 | 79.13 | 24883.54 | 262.8 | 3.99 / 1.70 |
| hit+ alt | 1024 | 262656 | 2048 | 0.04 | 9367.88 | 73.42 | 20723.79 | 127.6 | 3.58 / 1.85 |
| hit- | 256 | 32896 | 512 | 9.58 | 1465.17 | 18.88 | 3686.88 | 77.6 | — |
| hit- alt | 256 | 16640 | 512 | 9.29 | 597.21 | 18.00 | 1924.88 | 33.2 | — |
| hit- | 512 | 131328 | 1024 | 19.75 | 5253.63 | 42.21 | 7751.58 | 124.5 | 3.59 / 2.24 |
| hit- alt | 512 | 66048 | 1024 | 17.00 | 2488.38 | 40.71 | 4741.21 | 61.1 | 4.17 / 2.26 |
| hit- | 1024 | 524800 | 2048 | 35.79 | 19272.25 | 77.08 | 27550.42 | 250.0 | 3.67 / 1.83 |
| hit- alt | 1024 | 263168 | 2048 | 37.33 | 9490.42 | 80.33 | 15162.46 | 118.1 | 3.81 / 1.97 |
| even | 32 | 3384 | 96 | 9.75 | 65.58 | 1.96 | 208.04 | 33.5 | — |
| even | 64 | 24432 | 192 | 36.08 | 432.29 | 4.08 | 703.33 | 105.9 | 6.59 / 2.08 |
| even | 128 | 185056 | 384 | 136.42 | 3132.75 | 7.25 | 3729.63 | 432.1 | 7.25 / 1.78 |
| reverse | 32 | 6120 | 96 | 20.42 | 248.50 | 4.08 | 419.96 | 60.8 | — |
| reverse alt | 32 | 1784 | 96 | 0.08 | 67.96 | 3.71 | 210.17 | 18.3 | — |
| reverse | 64 | 46288 | 192 | 74.00 | 1717.83 | 7.08 | 2450.17 | 242.5 | 6.91 / 1.73 |
| reverse alt | 64 | 12528 | 192 | 0.08 | 452.83 | 6.88 | 796.96 | 65.9 | 6.66 / 1.85 |
| reverse | 128 | 359840 | 384 | 316.54 | 13757.13 | 14.67 | 16432.46 | 938.0 | 8.01 / 2.07 |
| reverse alt | 128 | 93664 | 384 | 0.08 | 3985.83 | 17.33 | 4864.83 | 230.0 | 8.80 / 2.52 |
| identity | 32 | 528 | 96 | 1.54 | 26.54 | 3.75 | 172.00 | 7.1 | — |
| identity alt | 32 | 272 | 96 | 0.08 | 14.58 | 3.75 | 152.92 | 3.9 | — |
| identity | 64 | 2080 | 192 | 2.96 | 106.33 | 7.42 | 376.29 | 14.3 | 4.01 / 1.98 |
| identity alt | 64 | 1056 | 192 | 0.04 | 53.63 | 7.21 | 306.42 | 7.4 | 3.68 / 1.92 |
| identity | 128 | 8256 | 384 | 6.54 | 433.42 | 15.54 | 952.04 | 27.9 | 4.08 / 2.10 |
| identity alt | 128 | 4160 | 384 | 0.08 | 220.29 | 15.71 | 693.50 | 14.0 | 4.11 / 2.18 |
| quartic | 32 | 10692 | 128 | 68.92 | 220.79 | 2.58 | 332.58 | 85.4 | — |
| quartic | 64 | 126024 | 256 | 461.33 | 2637.08 | 5.54 | 2457.96 | 475.9 | 11.94 / 2.14 |
| quartic | 128 | 1694608 | 512 | 3023.13 | 28818.25 | 10.13 | 28757.58 | 2846.2 | 10.93 / 1.83 |
| quartic | 256 | 24691488 | 1024 | 23807.00 | 434932.00 | 20.04 | 369151.75 | 21702.1 | 15.09 / 1.98 |
| overlap | 128 | 8256 | 256 | 4.33 | 286.58 | 8.67 | 838.21 | 33.1 | — |
| overlap alt | 128 | 4160 | 256 | 0.08 | 178.29 | 11.04 | 651.04 | 16.1 | — |

**Landing decision for PM.** Independent rescans are impractical for the quartic case. At 256 siblings one far-end lookup took 23.807 ms and style took 369.152 ms. Doubling from 128 raised full matching time 15.09 times while the fold grew 1.98 times. The two-filter admission limit alone does not solve this. Retain the ordinary matcher as the reference. Evaluate a sibling-local rank calculation inside the common CSS matcher before expanding the reader API. For a nested chain whose rank inputs all use the same physical parent, compute the inner totals and advance counters in document order under the same host. A single lookup can run that fold through the requested subject. A complete sequential read can consume all outputs while the same parent and context are active. In either case discard counters at the end of the read. Complex branches that change subject require an independent correctness check before sharing. The fold experiment establishes no timing for those branches. Resolve the implementation boundary and ownership with PM before landing.

### PM 1794 amendment · share ranks within one match

Base dae2e5be after the #999 merge. The pre-amendment implementation and its measurements above are the baseline. PM 1794 blocks landing that implementation. This amendment replaces the pending decision above and the independent nested scans in §1. Grammar, limits, specificity, DOM admission, style routing and the seven-function acceptance matrix stay unchanged.

#### Unit of work and ownership

One read is one evaluation of a filtered child position on one subject by the common matcher in crates/css/elidex-css/src/selector/matching.rs. The input is an immutable DOM, the borrowed occurrence of the position in the parsed selector, a physical parent and the current host, including None. Release all working storage on return, including early return. A detached element is its own singleton population. Two parentless elements never form one group. A non-element fails before any walk.

Use this path for nested positions in matches_in_context, matches_slot_leaf and their compound and complex subcalls. An independent DOM query or cascade invocation starts fresh. Never retain an answer on a selector, entity, VM or thread. Keep the public selector API, style walk, projection order and ScriptSession unchanged. No persistent table, match cache, registry, new version or mutation hook. In particular, a caller can skip arbitrary elements or revisit the same element after a state change. The measured linear fold over a complete batch is a comparison point. With m independent public lookups the production goal here is at most quadratic total sibling visits for a fixed sibling-local expression.

#### Compute inner ranks on demand

1. Before dependency discovery or rank setup, handle the identity formula n (a = 1, b = 0, as in matches_position). At the root and at every reached inner occurrence in either direction, return just the current element's population membership. Evaluate its filter once in the ordinary order, including any genuinely needed inner positions or shifted searches. For a typed identity require a valid name. Allocate no cursor or counter for the identity, walk no peers for it, replay no gap and request no opposite total. Look through its filter when discovering dependencies for an enclosing rank. For any other filtered NthChild in match_simple, inspect its filter branches for positional dependencies on the current candidate. Follow the rightmost compound in each right-to-left selector and the entire forward compound in Not and HostFunction. Stop at each combinator. Include nested NthChild, NthOfType and first/last/only-of-type, including those inside negation and alternative branches. The untyped first/last/only checks may keep their immediate neighbor probes. If there is no such dependency, keep the existing single directional walk through matches_position. Keep the standalone typed endpoint early exit. Avoid allocating or collecting a sibling list to detect the case.
2. Discover syntax only. Do not evaluate a predicate, collect totals or start a shifted search during discovery. Preserve the matcher's order of list alternatives, simple tests, negation and host guards. Only when execution reaches a position may it create that occurrence's counter and cursor in this read's scratch space. Compute its dependencies on demand from the inside out. Associate scratch slots by occurrence in the borrowed syntax tree, independent of the order in which short-circuiting actually calls match_simple. A safe reference identity comparison within this read is sufficient. No address may escape the borrow. Keep a single implementation of class, attribute, state, host, negation, combinator and selector-list matching. Return the computed inner predicate to the requesting matcher for that candidate. Do not re-enter the root occurrence from its own membership test. A child filter uses the logical union of its full branches, counting a candidate at most once.
3. Check the requested subject before opening the root walk. Use the shared matcher in a mode that can return a third outcome, “needs traversal”. Run the ordered membership test on this element only. Apply class, tag, attribute, state, host and other local guards normally, recursively testing population membership even for a non-identity position encountered during the outer check. A failed membership makes that position false. A successful membership makes an identity true and any other position pending because its rank is still unknown. An unresolved membership stays pending. For example, a missing typed name fails without a rank. Negate a definite answer normally and try the next alternative after a definite branch failure. Stop at the first required rank, neighbor probe or combinator step. Propagate this pending outcome unchanged through negation, compounds and lists without trying any later test. A definitive miss returns false immediately, before any sibling access, inner setup or total. On a definitive hit reuse true for the subject's membership in the walk. On pending, evaluate membership normally when the walk reaches the subject, repeating only the local prefix. Never treat pending as false or precompute the subject's nested ranks in a separate pass. Apply the same check on demand at j before advancing an inner filtered rank. On a definitive miss leave its cursor where it was, so a later demand can still count the intervening population. When counting that population, test each member normally. The guard check does no physical walk and must not invoke a shifted search twice.
4. Walk physical elements from the start for a forward root or the end for a reverse root, using EcsDom's first/last element child and next/previous element sibling operations. For an element that qualifies, increment the population's count before testing its formula. In the direction of travel rank equals that count. In the opposite direction rank equals total minus count plus one. A failed member leaves the count unchanged and yields false. Use AnPlusB::matches on a positive rank. For a typed occurrence, use the same stored namespace and exact local name as matches_type_position. Start type counting only on demand. Share per-name counts for the same cursor, advancing a type only once per candidate even when several typed tests occur. Borrow names with with_tag_name and own spelling only for a new distinct key. Treat a missing name as a failed typed predicate. A first/last/only-of-type test needs the respective rank of one or both ranks of one.
5. Walk the root through the requested subject only if step 3 did not reject it. On first demand for an actual rank at j, bring the occurrence up to date from the physical start of this walk through j, counting its own qualifying population even for candidates skipped by the enclosing filter. Apply normal short-circuiting inside that population. Keep the last processed element and running count. On a later demand advance only over the missing interval. Use the current outer candidate directly for a contiguous step, and reuse the result if already at j. Never advance an unused branch at the end of a walk. A gap must neither lose earlier members nor count any twice. Cursors advance independently so a replay cannot overwrite another branch's current result.
6. Obtain an opposite-direction total only when the reached occurrence needs it. Count its own membership over the parent with the same short-circuit rules. Its inner dependencies use separate running cursors for that total pass within this read. Discard those cursors before resuming the suspended pass. Share only completed totals for the identical occurrence, parent and host. Never subtract from a partial total. Do not launch setup for an unreached alternative just because another alternative needs a total.
7. For a single local chain, two filtered levels plus one terminal position give at most two distinct total computations and one final pass. Charge all replay steps to the visit budget. Across parallel branches each reached occurrence advances at most once per element per pass. Work for a fixed expression remains linear per read with a factor for its reached occurrences. A forward-only chain needs no preparatory pass. Keep memory proportional to parsed position occurrences and distinct expanded names, independent of the number of repeated siblings. No vector of sibling IDs or per-entity results. Reuse traversal and the existing positional arithmetic in selector/traverse.rs and selector/nth.rs. Keep the rank machinery in a focused private selector module. Preserve the original independent traversal as a test oracle for nested positions and as the production primitive for simple cases. No second production selector interpreter.

#### Separate verification for changes of subject

The scratch results apply only to the current element in the current pass. On Child, Descendant, AdjacentSibling or GeneralSibling, clear access to those results before matching the left side. Even an adjacent sibling with the same parent and host has a different rank. Match the shifted compound through the shared matcher under the original host, starting a separate local calculation if it contains nested positions. Restore the caller's current element on return. A slot origin and its assigned leaf likewise use separate subjects. Never cross a shadow root or treat the projected order as sibling order. A shifted branch must not disable sharing for independent local branches in the same list.

- With eight span children numbered 1 through 8, `:nth-child(2 of :nth-child(even) + span)` yields 5. The qualifying positions are 3, 5 and 7. `:nth-last-child(2 of :nth-child(4) ~ span)` yields 7. Interleave comments and text. Repeat with an extra local even branch, reversed list order and negation, checking the union against independent IDs.
- Put two groups under a common parent. Only the second group passes `.group:nth-child(2) > span`. Repeat with an intervening wrapper and a descendant combinator. Move a group, then move a child between groups. Check a local positional branch alongside the shifted branch, each alone and both together. Query below the tested ancestor. Repeat the slot and host fixtures with a positional filter inside a negation, with different hosts and reassigned leaves. Check synchronous DOM output where admitted, then ordinary style turns.
- Count shifted work separately, including inner walks. Exercise the adjacent and general sibling examples above and `:nth-child(odd of :nth-child(even of :nth-child(even)) + span)` at 32/64/128/256. Record single, full and style medians and growth. The local bound below cannot be inferred for combinator searches. Require exact IDs, no reuse across subjects and zero stale results. Treat a full or style median above 25 ms at 256, or growth above 6× from 128 to 256, as a stop for PM review before landing. Report the exact expression, visits and times and propose a scoped remedy. Never change a valid answer or silently omit a branch to meet a timing target.

#### Short-circuit regression and independent counts

Require these single-read regressions on 256 spans. Instrument each occurrence separately so that a required search inside a filter cannot hide an unnecessary rank pass.

- Remove hit only from span 256. At 256 evaluate `:nth-child(odd of .hit, :nth-child(n of :nth-child(4) ~ span))`. All 256 qualify, so the result is false. The identity filter runs once, on 256 alone. The shifted test tries 255 down through 4, giving 252 starts and 32,634 innermost visits with the baseline primitive. Repeat with nth-last-child for the identity, then reverse the outer rank too (true at 256). Test each identity directly as the root at 256 (true) and at 4 (false). In every case require zero sibling visits, cursor advances, replay steps and total passes attributed to n itself. Check the shifted work separately against enumeration. Also test n of .hit directly in both directions on a hit and a miss with zero sibling visits overall.
- Give only spans 1 through 255 class active. At 256 evaluate `:nth-child(odd of :nth-child(even of :nth-child(4) ~ span).active)`. The rightmost .active fails. Mirror with only 2 through 256 active and nth-last-child at 1. Both must return false with zero root sibling visits, zero inner rank starts, zero replay or total visits and zero shifted starts or visits. Repeat both zero-work checks with the guard inside the inner filter, using `:nth-child(odd of :nth-child(even of :nth-child(4) ~ span.active))` and its reverse-root counterpart. The outer check reaches even, finds that its subject fails .active before the combinator and rejects the root without starting either rank. Add a later matching alternative to verify that one failed branch alone does not reject the subject, and a negated rank to verify that pending survives negation.

Use `:nth-child(odd of .hit, :nth-child(even of :nth-child(4) ~ span))` on m spans. Count actual entries to the second alternative, independent starts of the shifted :nth-child(4) and innermost element visits including its subject. Count all three separately from outer rank steps. Compare every ID and the counters with a small independent enumeration. Run the same 32/64/128/256 release timings and **the same 25 ms and 6× stop conditions** as the other shifted cases, including the reversed branch order. Never infer that a correct ID list means a branch was skipped.

- All spans have class hit. Require odd IDs and exactly zero second-alternative entries, zero rank setup or replay for it, zero shifted starts and zero innermost visits across the full list. Repeat with an opposite-direction inner rank to catch eager total passes, and with a failed earlier simple test and an inactive host argument guarding the expensive occurrence.
- Remove hit only at t = m/2+1 and t+1. The inner population starts at position 5. At t its rank is t−4 (odd), at t+1 it is even. Thus only t is missing from the outer population. Expect odd IDs below t and even IDs above t. No demand before t. At t include all earlier candidates needed for the rank. At t+1 continue without repeating them. For a subject at the far end require two entries to the expensive alternative, with no trailing catch-up after t+1. Also test a later third gap to exercise resumption after a skip.
- Restore all hits and put the expensive branch first. Require odd IDs and exercise the shifted search on every candidate of the forward walk. Repeat with the two gaps and require the same IDs as in the original order with gaps. Reverse the outer direction and mirror the gap schedule separately against enumeration.

For a full sequence of independent forward reads at subjects i = 1 through m, the last demanded inner position h is zero for all hits with .hit first, zero before t and min(i,t+1) thereafter for the two gaps, and i for expensive-first. For each j from 1 through h, the general sibling search tries k from j−1 down to 1, stopping after k = 4 if reached. Each k starts one independent position test and the baseline primitive examines k elements. The following are calculated totals for the lazy walk with the current shifted primitive. Require the starts and visits below or document and verify a smaller count from a deliberate shortcut against the same oracle. The zero requirements are unconditional.

| m | All hits, cheap first (starts / visits) | Two gaps, cheap first | Expensive first |
|---:|---:|---:|---:|
| 32 | 0 / 0 | 1,762 / 14,013 | 4,238 / 43,940 |
| 64 | 0 / 0 | 15,042 / 203,125 | 38,190 / 709,740 |
| 128 | 0 / 0 | 125,314 / 3,039,973 | 326,254 / 11,312,380 |
| 256 | 0 / 0 | 1,024,770 / 46,761,413 | 2,700,526 / 180,161,052 |

#### Mandatory performance and correctness checks

Use the same machine, rustc 1.99.1 release profile, two build jobs, one warmup and median of three timed calls as the baseline. Run the full 45-row matrix again on the production matcher. Add the mirrored quartic chain with all directions reversed, mixed inner directions, nested typed predicates over repeated and mixed names, sparse hits and overlapping alternatives. Measure the public selector on a far-end subject, a complete sequence of independent public calls, and resolve_styles separately. No batch-only entry in the measured path. Exclude creation, parsing, counters and assertions from timing. Record exact head, commands, widths, raw medians and doubling ratios alongside the baseline. Keep deterministic visit and equivalence tests in the repository. Remove temporary timing code.

| Sibling-local case | Required visits | Release median limit at 256 spans | Growth from 128 to 256 |
|---|---|---|---|
| Original quartic and its mirror | At most m per single call and m(m+1)/2 across all calls, at most 32,896 at 256 | Single ≤0.25 ms, full ≤15 ms, style ≤20 ms | Single ≤3×, full and style each ≤5× |
| Dense unbranched chains only, up to two inner ranks demanded on every candidate, including mixed directions and typed endpoints | At most 3m per call and 3m² across all calls, at most 196,608 at 256 | Single ≤0.50 ms, full ≤25 ms, style ≤30 ms | Single ≤3×, full and style each ≤5× |
| Sparse or branched local filters, including overlapping alternatives, with up to two inner ranks | At most 6m per call and 6m² across all calls including replay, at most 393,216 at 256 | Single ≤0.50 ms, full ≤25 ms, style ≤30 ms | Single ≤3×, full and style each ≤5× |
| Sparse or branched local filters with r > 2 inner rank occurrences | At most Bm per call and Bm² across all calls, B = 1 + 2r + r(r−1)/2 | Single ≤0.50 ms, full ≤25 ms, style ≤30 ms | Single ≤3×, full and style each ≤5× |

Count r statically across all local branches, excluding the root and identities but including positions inside identity filters. Charge one root walk, at most r completed total passes and at most r gap walks in the root pass. Within a total pass only strict descendants of its owner can need gap walks. Each ancestor–descendant pair therefore adds at most one m across all gaps, by monotone cursor advancement and reuse of completed totals. Charge every revisited element, even when a gap triggers another gap. A contiguous update using the current candidate adds no physical visit. The dense 3m bound assumes no gaps.

For a tighter regression, give only spans 1 through 199 of 256 class hit. Match `:nth-child(odd of .hit, :nth-last-child(odd of :nth-last-of-type(odd)))` at 256. The first inner demand is at 200. The qualifying suffix is 200, 204, …, 256, so the final rank is 214 and the result is false. Count 256 root visits, 199 replay visits and two totals of 256 each, or 967 visits with the prescribed walks. Neither typed cursor has a gap within its input stream. Require that breakdown or verify a deliberate reduction by independent enumeration. Repeat full and style measurements at each width with the first floor(199m/256) hits. Check all IDs and the branched bounds above.

PM 1795 requires permanent counted regressions for every case in this amendment, including the counterexamples from all four review rounds. Measure visit bounds and stop conditions in release builds, with instrumentation disabled for timing. Report any exceeded bound to PM before landing. The independent implementation review must check these results against the plan.

Count an element once on entry to each physical rank pass, including the subject and all setup passes. Also count any independent inner traversals, including visits by typed endpoints. Assert zero such rescans for the local chains. Check candidate growth at each doubling from 32 through 256, at most 2× per far-end call and 4× for full calls on the fixed dense chains. Use a far-end hit for timing ratios that depend on membership. Record early misses separately. The original quartic example must return positions 4, 12, 20, … and the mirror must reflect those positions in document order. The full 15 ms target requires more than 28× improvement against 434.932 ms and the 20 ms style target more than 18× against 369.152 ms. These are local engineering gates, not CSS requirements or promises for other machines. Reproduce any miss in isolation and report it before landing. Passing the fold experiment alone cannot satisfy the gate.

Cross-check the production results against direct enumeration and the pre-amendment algorithm on small lists in both directions. Include zero and negative steps, signed extremes, a failed subject under negation, all/none/alternating hits, repeated tests in one compound, short-circuited alternatives, mixed namespaces and foreign case, missing names, detached nodes, fragments, repeated reads in a different order and unchanged siblings after mutations. Require identical IDs and specificity, the original four API error cases and unchanged computed styles. Run the five-crate checks and Stage 2 again at the new head. No implementation until independent plan approval and PM go.

### PM 1795 measurements at 4400af89

Single, full and style are release medians in microseconds. Growth compares each to half the width in the same order. Same protocol and machine as the 766b9b0d baseline. The style test links the production CSS matcher with test counters absent. Each timed column has its own warmup. Independent ID and computed color checks run outside the timers.

- `cargo test -p elidex-css --all-features --release -j 2 child_positions -- --show-output` checks counts. Both dense quartic directions took 32,896 visits over 256 reads, with no replay or total. Late reverse demand at 256 took 256 + 199 + 512 = 967 visits. The guard misses took zero and the identity case only needed the original 252 shifted starts and 32,634 shifted visits. The four widths reproduced the independent alternative counts above.
- `cargo test -p elidex-style --all-features --release -j 2 position_time_probe -- --show-output --test-threads=1` ran the original 45 rows successfully. In the separate extension the first harness incorrectly expected ID 7 for every width of general, the answer for eight children. Correcting only the harness to expect m−1 and running `cargo test -p elidex-style --all-features --release -j 2 position_time_probe_more -- --show-output --test-threads=1` produced the extension below.
- Mirror reverses all three quartic directions. Mixed uses forward odd over reverse odd over reverse odd. Typed uses the same expression with a terminal reverse odd of type. Names alternates span and b in that test. Endpoint filters forward odd by last of type. Late is the sparse reverse type regression above. For these cases the single read tests the last element except the first for mirror.
- Adj, general and nestedadj use the three shifted expressions in the verification section in order. Their single reads use m−1, 5 and m−3 respectively to exercise the long walk with a qualifying subject. All and gaps use the cheap alternative first, first and firstgaps the expensive alternative first, with the latter of each pair missing the two hits. These four test the last span. The extension uses a div child rule with a universal subject so the mixed names participate.

| Case | m | Single | Full | Style | Growth |
|---|---:|---:|---:|---:|---:|
| type+ | 256 | 25.38 | 3397.13 | 1904.58 | — |
| type+ | 512 | 14.00 | 3581.88 | 5580.25 | 0.55 / 1.05 / 2.93 |
| type+ | 1024 | 29.71 | 15024.54 | 19461.17 | 2.12 / 4.19 / 3.49 |
| type- | 256 | 7.71 | 985.79 | 2111.92 | — |
| type- | 512 | 15.92 | 4058.88 | 6256.17 | 2.06 / 4.12 / 2.96 |
| type- | 1024 | 30.46 | 15425.00 | 21549.42 | 1.91 / 3.80 / 3.44 |
| all+ | 256 | 4.50 | 578.17 | 1608.71 | — |
| all+ | 512 | 8.13 | 2202.13 | 4237.08 | 1.81 / 3.81 / 2.63 |
| all+ | 1024 | 15.71 | 8952.63 | 13534.21 | 1.93 / 4.07 / 3.19 |
| all- | 256 | 4.38 | 553.29 | 1573.79 | — |
| all- | 512 | 8.08 | 2142.25 | 4425.75 | 1.85 / 3.87 / 2.81 |
| all- | 1024 | 17.21 | 8457.33 | 12809.88 | 2.13 / 3.95 / 2.89 |
| hit+ | 256 | 9.50 | 1274.58 | 2446.92 | — |
| hit+ alt | 256 | 0.08 | 617.08 | 1661.79 | — |
| hit+ | 512 | 19.83 | 5103.63 | 8693.75 | 2.09 / 4.00 / 3.55 |
| hit+ alt | 512 | 0.08 | 2357.96 | 4746.00 | 0.99 / 3.82 / 2.86 |
| hit+ | 1024 | 39.50 | 21338.83 | 26999.92 | 1.99 / 4.18 / 3.11 |
| hit+ alt | 1024 | 0.13 | 10649.29 | 14022.21 | 1.51 / 4.52 / 2.95 |
| hit- | 256 | 9.67 | 1223.17 | 2501.21 | — |
| hit- alt | 256 | 9.67 | 613.79 | 1639.08 | — |
| hit- | 512 | 20.42 | 5165.13 | 7624.92 | 2.11 / 4.22 / 3.05 |
| hit- alt | 512 | 17.08 | 2214.21 | 5508.96 | 1.77 / 3.61 / 3.36 |
| hit- | 1024 | 40.75 | 26017.79 | 29244.79 | 2.00 / 5.04 / 3.84 |
| hit- alt | 1024 | 45.50 | 11476.67 | 14709.25 | 2.66 / 5.18 / 2.67 |
| even | 32 | 1.33 | 22.08 | 166.00 | — |
| even | 64 | 2.38 | 84.79 | 347.75 | 1.78 / 3.84 / 2.09 |
| even | 128 | 4.83 | 331.17 | 875.58 | 2.03 / 3.91 / 2.52 |
| reverse | 32 | 3.58 | 83.00 | 239.00 | — |
| reverse alt | 32 | 0.08 | 44.00 | 185.17 | — |
| reverse | 64 | 6.54 | 300.29 | 683.92 | 1.83 / 3.62 / 2.86 |
| reverse alt | 64 | 0.08 | 166.04 | 428.71 | 1.01 / 3.77 / 2.32 |
| reverse | 128 | 13.54 | 1220.21 | 1679.33 | 2.07 / 4.06 / 2.46 |
| reverse alt | 128 | 0.08 | 694.75 | 1187.00 | 0.99 / 4.18 / 2.77 |
| identity | 32 | 1.71 | 28.50 | 182.29 | — |
| identity alt | 32 | 0.04 | 15.33 | 156.25 | — |
| identity | 64 | 3.38 | 110.58 | 409.92 | 1.98 / 3.88 / 2.25 |
| identity alt | 64 | 0.08 | 59.29 | 322.75 | 1.98 / 3.87 / 2.07 |
| identity | 128 | 7.08 | 454.08 | 1049.13 | 2.10 / 4.11 / 2.56 |
| identity alt | 128 | 0.13 | 232.17 | 737.38 | 1.51 / 3.92 / 2.28 |
| quartic | 32 | 2.38 | 41.63 | 188.46 | — |
| quartic | 64 | 4.88 | 157.25 | 417.33 | 2.05 / 3.78 / 2.21 |
| quartic | 128 | 9.75 | 614.83 | 1127.63 | 2.00 / 3.91 / 2.70 |
| quartic | 256 | 19.33 | 2846.13 | 3779.17 | 1.98 / 4.63 / 3.35 |
| overlap | 128 | 5.71 | 373.71 | 1018.71 | — |
| overlap alt | 128 | 0.13 | 217.33 | 797.75 | — |
| mirror | 32 | 6.71 | 113.50 | 405.25 | — |
| mirror | 64 | 12.96 | 431.58 | 929.33 | 1.93 / 3.80 / 2.29 |
| mirror | 128 | 25.00 | 1702.83 | 862.13 | 1.93 / 3.95 / 0.93 |
| mirror | 256 | 13.96 | 1868.33 | 2662.96 | 0.56 / 1.10 / 3.09 |
| mixed | 32 | 3.83 | 89.67 | 211.83 | — |
| mixed | 64 | 7.46 | 355.46 | 570.17 | 1.95 / 3.96 / 2.69 |
| mixed | 128 | 14.83 | 1450.71 | 2020.46 | 1.99 / 4.08 / 3.54 |
| mixed | 256 | 29.29 | 4716.63 | 5700.38 | 1.97 / 3.25 / 2.82 |
| typed | 32 | 12.33 | 293.50 | 411.33 | — |
| typed | 64 | 24.25 | 1134.33 | 1345.33 | 1.97 / 3.86 / 3.27 |
| typed | 128 | 47.42 | 4495.71 | 5021.96 | 1.96 / 3.96 / 3.73 |
| typed | 256 | 95.71 | 18091.25 | 19199.75 | 2.02 / 4.02 / 3.82 |
| names | 32 | 11.96 | 282.29 | 413.25 | — |
| names | 64 | 23.38 | 1135.21 | 1419.29 | 1.95 / 4.02 / 3.43 |
| names | 128 | 45.04 | 4525.96 | 5070.17 | 1.93 / 3.99 / 3.57 |
| names | 256 | 93.42 | 17959.13 | 19580.21 | 2.07 / 3.97 / 3.86 |
| endpoint | 32 | 5.75 | 118.67 | 215.63 | — |
| endpoint | 64 | 11.29 | 465.50 | 651.17 | 1.96 / 3.92 / 3.02 |
| endpoint | 128 | 21.79 | 1810.25 | 2203.38 | 1.93 / 3.89 / 3.38 |
| endpoint | 256 | 43.00 | 7123.17 | 8527.88 | 1.97 / 3.93 / 3.87 |
| late | 32 | 12.71 | 100.42 | 216.50 | — |
| late | 64 | 24.79 | 398.13 | 608.63 | 1.95 / 3.96 / 2.81 |
| late | 128 | 48.96 | 1480.21 | 1946.42 | 1.97 / 3.72 / 3.20 |
| late | 256 | 109.04 | 5946.17 | 6879.00 | 2.23 / 4.02 / 3.53 |
| adj | 32 | 8.63 | 56.54 | 167.58 | — |
| adj | 64 | 33.17 | 387.25 | 567.75 | 3.85 / 6.85 / 3.39 |
| adj | 128 | 123.92 | 2716.83 | 3262.96 | 3.74 / 7.02 / 5.75 |
| adj | 256 | 460.54 | 20107.71 | 22033.92 | 3.72 / 7.40 / 6.75 |
| general | 32 | 88.92 | 1842.46 | 1976.75 | — |
| general | 64 | 659.83 | 31081.58 | 30954.29 | 7.42 / 16.87 / 15.66 |
| general | 128 | 5020.33 | 618212.46 | 645687.21 | 7.61 / 19.89 / 20.86 |
| general | 256 | 51456.50 | 10061942.92 | 8779940.29 | 10.25 / 16.28 / 13.60 |
| nestedadj | 32 | 18.54 | 75.88 | 225.79 | — |
| nestedadj | 64 | 80.58 | 534.67 | 829.08 | 4.35 / 7.05 / 3.67 |
| nestedadj | 128 | 299.63 | 3556.50 | 4219.75 | 3.72 / 6.65 / 5.09 |
| nestedadj | 256 | 1154.50 | 31038.75 | 29050.00 | 3.85 / 8.73 / 6.88 |
| all | 32 | 1.58 | 22.54 | 175.29 | — |
| all | 64 | 2.50 | 84.79 | 374.92 | 1.58 / 3.76 / 2.14 |
| all | 128 | 5.00 | 324.63 | 915.08 | 2.00 / 3.83 / 2.44 |
| all | 256 | 10.25 | 1325.92 | 2637.54 | 2.05 / 4.08 / 2.88 |
| gaps | 32 | 20.04 | 322.58 | 621.54 | — |
| gaps | 64 | 132.79 | 4248.67 | 4927.58 | 6.63 / 13.17 / 7.93 |
| gaps | 128 | 1083.21 | 63795.92 | 62282.33 | 8.16 / 15.02 / 12.64 |
| gaps | 256 | 6007.21 | 741210.58 | 712987.17 | 5.55 / 11.62 / 11.45 |
| first | 32 | 103.54 | 873.17 | 1175.17 | — |
| first | 64 | 846.42 | 17278.54 | 16163.33 | 8.17 / 19.79 / 13.75 |
| first | 128 | 7044.04 | 209577.25 | 203960.71 | 8.32 / 12.13 / 12.62 |
| first | 256 | 47816.04 | 2701072.92 | 2909990.00 | 6.79 / 12.89 / 14.27 |
| firstgaps | 32 | 93.88 | 815.46 | 1019.83 | — |
| firstgaps | 64 | 753.58 | 12406.83 | 11140.46 | 8.03 / 15.21 / 10.92 |
| firstgaps | 128 | 5332.17 | 200991.21 | 208831.00 | 7.08 / 16.20 / 18.75 |
| firstgaps | 256 | 47955.92 | 2998448.92 | 2700926.58 | 8.99 / 14.92 / 12.93 |

The original quartic case improved from 434.932 to 2.846 ms full and 369.152 to 3.779 ms style. Both directions met their limits. In the interrupted first extension, typed full took 25.298 ms and names style 37.473 ms at 256. The complete rerun measured 18.091 and 19.580 ms respectively. The variation warrants another isolated check before landing.

**Stop for PM review.** Adj exceeds 6× growth despite the second 256 medians falling below 25 ms. Its first run took 29.846 / 31.022 ms full / style. General, nestedadj, gaps, first and firstgaps exceed both the time and growth limits. The 256 full runs perform the following shifted work, excluding outer population tests.

| Case | Shifted starts | Inner visits |
|---|---:|---:|
| adj | 16,384 | 1,406,272 |
| general | 5,366,136 | 526,884,907 |
| nestedadj | 8,256 | 711,360 |
| all | 0 | 0 |
| gaps | 1,024,770 | 46,761,413 |
| first and firstgaps, each | 2,700,526 | 180,161,052 |

For adjacent tests count the predecessor's full prefix at each qualifying subject and each earlier candidate reached, including one subject check on a miss. For general count each predecessor down to 4 or exhaustion for the subject and, on a hit, each later candidate. The terminal position runs independently after every shift. The local rank fold therefore helps nestedadj but cannot remove repeated left-side walks. A possible next step is a separate, demand-driven stream per sibling combinator occurrence within the read. It would compute predecessor ranks on their own subjects and accumulate whether any earlier left side matched for general siblings. Reverse demand needs a separate proof of how to preserve short-circuiting and handle gaps. Keep changes behind PM review.

### PM 1796 amendment · sibling combinators inside a filtered rank

The six stops at 4400af89 block landing. This replaces the independent restart for + and ~ in the PM 1794 rank walk. Keep the grammar, host rules, identity shortcut, guard probe, subject isolation and release limits. No change to the DOM or style APIs. Implement in the private CSS matcher after independent plan review and PM confirmation.

#### Scope of one stream

Selectors 4 §§14.3–14.4 use physical element siblings under the same parent. Number the elements 1 through m in document order, ignoring intervening text and comments. For a right subject j, + tests exactly j−1 if present. For ~ the answer is whether the complete left suffix matches any k < j. In both cases each left match starts at k under the original host and continues right to left through the remaining selector. Never use j's rank for k.

- During syntax discovery in rank.rs, encountering + or ~ in a candidate's component sequence is itself sufficient to select the streaming root, even when all positions lie beyond that combinator. Include alternatives and identity filters. Discovery stops at a child or descendant shift. Keep direct matching for a standalone identity and for calls outside a rank stream. Keep the old independent walk as a test oracle. A probe still stops before navigation. A definitive miss, inactive host, earlier failing simple selector or earlier winning alternative cannot open a skipped stream.
- In matching.rs dispatch on reaching the combinator in stream mode. Key the state by the borrowed combinator occurrence within this input pass. Its private left pass has the same physical parent, host, traversal direction and origin element, and separate cursors, type counts and completed totals. Use the combinator as stream owner for typed tests. Pass the left element and its own absolute walk index to the shared matcher. This includes any further sibling combinator in the suffix. Child and descendant navigation use the shared parent search below, with fresh ranks on the new population. Leave the suspended caller unchanged.
- Create the left pass only on a real demand with a predecessor. A total pass and a normal pass each start their own sibling streams. No partial totals, right results or witness state cross that boundary. A nested population replay can demand an earlier j than another branch, never earlier than its own last demand in walk order. Assert this invariant per occurrence. On an equal demand reuse only that same occurrence's answer for that identical subject in this pass. Drop all state when the read ends. Store one cursor and witness per active occurrence per pass, with rank slots and distinct expanded names as before. No table indexed by siblings, retained state, registry or VM work.

#### Demand intervals and stopping

Use walk index d = j forward and d = m−j+1 in reverse. These are existing one-based pass indices. No preliminary length scan is needed. The caller's next demand has larger d even across gaps. An adjacent predecessor has index d−1 forward or d+1 in reverse. In either direction the physical first element has no predecessor.

1. For + ask EcsDom for the previous element sibling only at the demanded j. If absent return false. Evaluate the suffix only at that predecessor. Gaps skip the suffix entirely for unused pairs. A reached inner position catches up its own population over the missing walk indices, including index 1 on the first reverse demand if needed. Never invoke the entire suffix merely to fill a rank gap.
2. For forward ~ start with an empty examined prefix. With no witness yet, extend from the first unexamined element up to but excluding j, in increasing order, stopping at the first left match. If no match exists, remember the exhausted prefix through j−1. On demand b > j this tests only j through b−1, including skipped right elements because they are now eligible left elements. Once a witness exists, all later demands in this pass succeed with no further left evaluation. This order may find a different witness from nearest-first search. Only the existential result is observable. Count the cost of late first demand separately.
3. For reverse ~ start just before j and search toward the start of the document. Stop at the nearest left match and remember its walk index w, or mark the prefix empty of matches on exhaustion. A later demand at index e still has that witness strictly to its left exactly when e < w. At equality or after crossing it, discard it and start immediately before the new right element, at e+1 if present. Do not evaluate the crossed interval. All its elements are now ineligible. Exhaustion stays false because each later prefix is a subset. The searched intervals are disjoint and monotone in walk index. Internal ranks in the suffix still count any skipped elements needed for their own populations.
4. For either ~ direction, a reached suffix can demand a rank opposite to the stream. Compute its completed total once in that left pass using the existing total procedure. Never restart it per right candidate. Do not finish any unused suffix after a witness, an earlier alternative or the end of a read. The root n performs no walk of its own. An inner n encountered in an active stream may demand a combinator for its membership only.

For example, with witnesses at 2, 5 and 9 among 12 elements, reverse demands at 12, 10, 9, 4, 2, 1 test respectively [11,10,9], [], [8,7,6,5], [3,2], [1], []. The result is true four times then false twice. Forward demands at 1, 2, 5, 12 test [], [1], [2], [] and return false, false, true, true. Exercise these schedules through guarded alternatives. Also demand only at 12, with the sole witness at 11, and separately no witness. Compare the exact evaluated intervals, including the absence of a trailing scan.

#### One parent or ancestor search per reached occurrence

Selectors 4 §§14.1–14.2 start the child or descendant search above the current element. All elements in a physical sibling population have the same parent and ancestor chain. For a fixed host and immutable DOM, after the right compound succeeds, the remaining search from that parent is independent of which sibling reached it. Only this completed Boolean is common. The right compound, including its guards and ranks, must still run for each demanded candidate.

1. When a stream actually reaches > or the descendant combinator, consult a read-local slot for that borrowed occurrence, physical input parent and host. On a miss run the existing child or ancestor navigation once, preserving the depth limit, shadow boundary, element checks and nearest-first ancestor order. Record true or false only when that entire search returns. In particular a failed test of one ancestor cannot settle the descendant search. A guard probe returns pending before navigation and never records a result. If no parent exists, fail without starting a search.
2. Keep these completed answers in the read's shared scratch alongside completed totals, accessible across gaps, sibling substreams on this same population and total passes, even when the first demand is inside a total. Pass this scratch through the calls separately from each pass's private rank state. A different parent, occurrence, host or independent read starts fresh. Do not index by the individual sibling. Store no ancestor list, rank, witness or partial answer here. Discard the slots on return, including on early exit.
3. Within this first search, match each actual ancestor as a separate subject. Directly re-running a positional test at every predecessor of the parent would still be cubic across the m public reads in the example below. If the ancestor compound reaches ~, use the same forward sibling fold with a single right demand on the ancestor's own population. Start at its parent's first element, stop before the ancestor by identity or on the first witness, and give each predecessor its one-based forward index. There is no need to determine the ancestor's index first. Use fresh rank state for that population, including its own opposite totals. Keep + on a single ancestor demand as a single predecessor check. Do not open either search before reaching it or carry the original span population into it. Reuse the shared matcher and preserve the direct test oracle.

Build m sibling divs under one container with m spans under only the last div. Evaluate `:nth-child(odd of :nth-child(257) ~ div > span + span)` for every span. For m ≤ 256 no span matches. Write A = m(m−1)/2. The original independent path makes (m−1)A innermost visits. Restarting the parent for every adjacent pair would make A². Require exactly m−1 completed parent searches, one for each read after the first. Each tests m−1 preceding divs in one forward stream, with no independent rank restarts. Count the T = m(m+1)/2 root steps, A adjacent entries and (m−1)² div entries separately from the parent searches.

| m | Parent searches | Div entries | Original visits | Restart per pair | Root + adjacent + div entries |
|---:|---:|---:|---:|---:|---:|
| 32 | 31 | 961 | 15,376 | 246,016 | 1,985 |
| 64 | 63 | 3,969 | 127,008 | 4,064,256 | 8,065 |
| 128 | 127 | 16,129 | 1,032,256 | 66,064,384 | 32,513 |
| 256 | 255 | 65,025 | 8,323,200 | 1,065,369,600 | 130,561 |

Repeat with a descendant combinator and an intervening non-div wrapper, with a reachable witness at position 4, and with a skipped alternative. For the positive case spans 2, 4, … match. Require zero searches on a fully skipped branch. Exercise reverse demands, a total pass followed by replay, two distinct ancestor occurrences yielding opposite answers, and moving a child to another parent between reads. Count whole ancestor searches separately from candidate ancestors tried. Include the all-miss fixture in the same release protocol at all four widths with a span subject rule, checking empty IDs and unchanged colors. Apply the same 25 ms full and style limits and 6× growth stops to it. Report any breach to PM before landing.

#### Counted acceptance and release checks

Preserve the old enumerations as baseline costs. Replace assertions that require the old work on the optimized path with the counts below. Count actual suffix entries by occurrence, physical root steps, gap visits, total visits and independent traversals separately. A suffix entry includes its candidate. A rank update on that supplied candidate adds no second physical visit. Assert zero independent left rank restarts in these six cases. Verify every ID against independent enumeration at 32, 64, 128 and 256, plus the original matcher on small lists. Each row is a full sequence of m public reads. T = m(m+1)/2 and t = m/2+1.

| Case from the PM 1795 measurements | Left entries | Entries at 256 | Additional work beyond T root steps and left entries |
|---|---:|---:|---|
| adj and nestedadj, each | T−m | 32,640 | zero |
| general | m(m−4)+12 | 64,524 | m first-index gap visits and m² total visits |
| all | 0 | 0 | zero |
| gaps | 4(m−t+1) | 512 | (t−1)(m−t+1) inner gap visits |
| first and firstgaps, each | 4m−10 | 1,014 | zero |

For general each read starts at m. It tests m−1 down to 4, then only the four reads whose subject is at or below 4 also test 3 through 1. The terminal forward rank starts at reverse index 2 and needs the full population. Thus at 256 the total including root steps is 163,212. For gaps the expensive branch is first reached at t. Its rank needs 1 through t−1, but the forward ~ witness at 4 suffices from 5 onward. Expensive-first needs min(i−1,4) left entries for a read ending at i. A deliberate reduction must be proved against the same oracle. Each of these cases must stay within 4m per call and 4m² overall counting all passes. More generally charge at most m left entries per sibling occurrence per input pass, including nested streams. Accumulate each separate pass and its inner gap and total costs. Do not apply the six-case constant to arbitrary selectors.

- Keep the zero-work guard cases, negations, opposite totals, all-hit skips, two and three gaps, swapped branches and both root directions. For the identity regression at 256 require four suffix evaluations in a forward stream (1 through 4) or 252 in reverse (255 down through 4) when the enclosing rank streams. The direct identity root retains the baseline primitive. Never charge an identity rank or total. Repeat with a missed guard on the left and one on the right, and with a skipped expensive branch inside the suffix.
- Compare + and ~ with chained siblings, intervening text and comments, no predecessor, reverse typed predicates, namespaced elements, an enclosing opposite total, host changes, slot reassignment, detached nodes and sibling moves. Verify independent IDs through DOM queries where admitted and computed styles after ordinary turns. Keep the parser's combined-depth and component-limit tests on the normal stack.
- Repeat the release matrix and isolated misses at the new head, including the typed and mixed-name outliers, with the same commands and timing protocol. Require all six shifted cases and the all-hit control to meet **both** full and style medians ≤25 ms at 256 and growth ≤6× from 128 to 256. Keep the previous local targets and report any miss to PM before landing. Then run the five-crate checks, Stage 2 and independent implementation review. No push without PM go.

### PM 1796 release checks at 9f7a65db

The production matcher now advances a separate stream for each reached sibling combinator. Only completed parent searches are shared across those streams within one immutable read. At fe17aec9 all six shifted stops and the parent regression met their limits. Typed and names took 26.093 and 25.068 ms full on the first run, above 25 ms. The isolated extension rerun measured 18.377 and 17.893 ms. The final implementation takes the updated count directly from the type cursor to avoid a second lookup of the current name.

The tests in `selector/tests/child_positions/ranks.rs` exercise the actual public path with counting enabled. The measured visit breakdown at 256 agreed with the tables above, including 163,212 visits for general and 255 parent searches with 130,561 root, adjacent and div entries in the all-miss case. The reverse interval test follows the same three witnesses across gaps. Moving a span between parents also exercises fresh DOM queries and ordinary style turns in the shell.

- `cargo test -p elidex-css --all-features --release -j 2 child_positions -- --show-output` checks the release counters.
- `cargo test -p elidex-style --all-features --release -j 2 position_time_probe -- --show-output --test-threads=1` runs the temporary style probes without CSS test instrumentation. The 45 baseline rows and 52 additional rows use the PM 1795 protocol above. The four parent rows add m divs under body with m spans in the last div and the all-miss selector above. Single tests the last span. The stylesheet targets spans under divs. Each probe checks the selector and computed colors outside timing. Temporary probes are removed before the five-crate checks.
- Table values are medians in microseconds. Growth is single / full / style against half width. Ratios for sub-microsecond early misses are especially noisy.

| Case | m | Single | Full | Style | Growth |
|---|---:|---:|---:|---:|---:|
| type+ | 256 | 24.79 | 3245.38 | 1715.00 | — |
| type+ | 512 | 12.50 | 3331.29 | 4815.58 | 0.50 / 1.03 / 2.81 |
| type+ | 1024 | 24.96 | 14395.75 | 18652.88 | 2.00 / 4.32 / 3.87 |
| type- | 256 | 9.29 | 796.21 | 2088.75 | — |
| type- | 512 | 11.92 | 3312.79 | 5241.83 | 1.28 / 4.16 / 2.51 |
| type- | 1024 | 27.58 | 14406.92 | 17177.92 | 2.31 / 4.35 / 3.28 |
| all+ | 256 | 3.08 | 404.83 | 1329.25 | — |
| all+ | 512 | 8.04 | 1653.54 | 3298.46 | 2.61 / 4.08 / 2.48 |
| all+ | 1024 | 14.38 | 7692.63 | 10630.08 | 1.79 / 4.65 / 3.22 |
| all- | 256 | 3.42 | 513.83 | 1327.88 | — |
| all- | 512 | 6.63 | 1896.08 | 3441.63 | 1.94 / 3.69 / 2.59 |
| all- | 1024 | 14.00 | 7608.71 | 10760.38 | 2.11 / 4.01 / 3.13 |
| hit+ | 256 | 7.92 | 1287.71 | 1776.75 | — |
| hit+ alt | 256 | 0.04 | 489.46 | 1276.04 | — |
| hit+ | 512 | 15.08 | 4241.96 | 5872.29 | 1.91 / 3.29 / 3.31 |
| hit+ alt | 512 | 0.04 | 1921.08 | 3518.96 | 1.00 / 3.92 / 2.76 |
| hit+ | 1024 | 35.96 | 16581.42 | 21572.75 | 2.38 / 3.91 / 3.67 |
| hit+ alt | 1024 | 0.08 | 8626.63 | 11886.71 | 1.98 / 4.49 / 3.38 |
| hit- | 256 | 10.88 | 1005.04 | 1868.21 | — |
| hit- alt | 256 | 6.88 | 447.25 | 1212.46 | — |
| hit- | 512 | 17.21 | 4173.38 | 6030.33 | 1.58 / 4.15 / 3.23 |
| hit- alt | 512 | 14.58 | 2052.63 | 3669.13 | 2.12 / 4.59 / 3.03 |
| hit- | 1024 | 32.75 | 17211.17 | 20398.83 | 1.90 / 4.12 / 3.38 |
| hit- alt | 1024 | 32.21 | 8078.17 | 11497.21 | 2.21 / 3.94 / 3.13 |
| even | 32 | 1.17 | 18.63 | 124.04 | — |
| even | 64 | 1.83 | 66.54 | 268.71 | 1.57 / 3.57 / 2.17 |
| even | 128 | 3.71 | 245.29 | 743.83 | 2.02 / 3.69 / 2.77 |
| reverse | 32 | 3.33 | 75.42 | 199.96 | — |
| reverse alt | 32 | 0.08 | 44.96 | 155.67 | — |
| reverse | 64 | 5.88 | 225.50 | 433.08 | 1.76 / 2.99 / 2.17 |
| reverse alt | 64 | 0.04 | 119.25 | 325.04 | 0.51 / 2.65 / 2.09 |
| reverse | 128 | 11.25 | 976.92 | 1310.29 | 1.91 / 4.33 / 3.03 |
| reverse alt | 128 | 0.08 | 570.46 | 876.92 | 1.98 / 4.78 / 2.70 |
| identity | 32 | 1.25 | 22.71 | 161.21 | — |
| identity alt | 32 | 0.08 | 13.96 | 137.13 | — |
| identity | 64 | 3.04 | 99.42 | 352.67 | 2.43 / 4.38 / 2.19 |
| identity alt | 64 | 0.08 | 50.79 | 278.38 | 1.01 / 3.64 / 2.03 |
| identity | 128 | 5.00 | 317.25 | 777.96 | 1.64 / 3.19 / 2.21 |
| identity alt | 128 | 0.08 | 170.21 | 615.79 | 0.99 / 3.35 / 2.21 |
| quartic | 32 | 2.00 | 33.33 | 148.08 | — |
| quartic | 64 | 3.67 | 114.63 | 325.71 | 1.83 / 3.44 / 2.20 |
| quartic | 128 | 6.83 | 459.25 | 839.75 | 1.86 / 4.01 / 2.58 |
| quartic | 256 | 16.33 | 2058.00 | 2730.08 | 2.39 / 4.48 / 3.25 |
| overlap | 128 | 4.29 | 277.92 | 730.50 | — |
| overlap alt | 128 | 0.04 | 178.67 | 548.88 | — |
| mirror | 32 | 2.04 | 36.50 | 146.38 | — |
| mirror | 64 | 3.54 | 129.67 | 330.29 | 1.73 / 3.55 / 2.26 |
| mirror | 128 | 6.88 | 456.00 | 871.50 | 1.94 / 3.52 / 2.64 |
| mirror | 256 | 15.79 | 1941.29 | 2824.42 | 2.30 / 4.26 / 3.24 |
| mixed | 32 | 4.42 | 96.71 | 222.75 | — |
| mixed | 64 | 6.79 | 303.04 | 530.21 | 1.54 / 3.13 / 2.38 |
| mixed | 128 | 14.08 | 1395.25 | 1786.33 | 2.07 / 4.60 / 3.37 |
| mixed | 256 | 29.67 | 5414.46 | 6384.83 | 2.11 / 3.88 / 3.57 |
| typed | 32 | 11.17 | 272.79 | 357.63 | — |
| typed | 64 | 20.88 | 974.25 | 1207.83 | 1.87 / 3.57 / 3.38 |
| typed | 128 | 41.21 | 3910.38 | 4257.33 | 1.97 / 4.01 / 3.52 |
| typed | 256 | 81.92 | 15994.33 | 16655.54 | 1.99 / 4.09 / 3.91 |
| names | 32 | 10.42 | 251.46 | 372.79 | — |
| names | 64 | 21.04 | 1018.17 | 1226.88 | 2.02 / 4.05 / 3.29 |
| names | 128 | 40.42 | 3909.88 | 4324.67 | 1.92 / 3.84 / 3.52 |
| names | 256 | 77.29 | 15000.13 | 16745.92 | 1.91 / 3.84 / 3.87 |
| endpoint | 32 | 5.33 | 118.88 | 228.71 | — |
| endpoint | 64 | 9.92 | 435.00 | 639.67 | 1.86 / 3.66 / 2.80 |
| endpoint | 128 | 19.38 | 1670.63 | 2084.42 | 1.95 / 3.84 / 3.26 |
| endpoint | 256 | 38.42 | 6578.13 | 7415.42 | 1.98 / 3.94 / 3.56 |
| late | 32 | 11.33 | 92.67 | 207.63 | — |
| late | 64 | 22.71 | 353.88 | 543.83 | 2.00 / 3.82 / 2.62 |
| late | 128 | 38.54 | 1210.88 | 1655.50 | 1.70 / 3.42 / 3.04 |
| late | 256 | 76.96 | 4741.75 | 5708.38 | 2.00 / 3.92 / 3.45 |
| adj | 32 | 2.17 | 42.58 | 138.63 | — |
| adj | 64 | 3.88 | 132.50 | 332.83 | 1.79 / 3.11 / 2.40 |
| adj | 128 | 8.42 | 566.92 | 914.71 | 2.17 / 4.28 / 2.75 |
| adj | 256 | 15.42 | 1983.00 | 2934.17 | 1.83 / 3.50 / 3.21 |
| general | 32 | 2.38 | 62.25 | 167.96 | — |
| general | 64 | 4.88 | 255.04 | 449.13 | 2.05 / 4.10 / 2.67 |
| general | 128 | 9.75 | 980.71 | 1355.08 | 2.00 / 3.85 / 3.02 |
| general | 256 | 18.17 | 3649.04 | 4788.96 | 1.86 / 3.72 / 3.53 |
| nestedadj | 32 | 3.17 | 60.21 | 169.38 | — |
| nestedadj | 64 | 5.46 | 196.71 | 425.83 | 1.72 / 3.27 / 2.51 |
| nestedadj | 128 | 11.38 | 766.58 | 1182.50 | 2.08 / 3.90 / 2.78 |
| nestedadj | 256 | 26.54 | 3485.00 | 4197.33 | 2.33 / 4.55 / 3.55 |
| all | 32 | 1.13 | 19.42 | 141.63 | — |
| all | 64 | 2.00 | 67.17 | 302.13 | 1.78 / 3.46 / 2.13 |
| all | 128 | 3.92 | 257.50 | 724.92 | 1.96 / 3.83 / 2.40 |
| all | 256 | 7.46 | 1000.88 | 2016.58 | 1.90 / 3.89 / 2.78 |
| gaps | 32 | 2.21 | 35.67 | 161.46 | — |
| gaps | 64 | 3.33 | 107.29 | 362.46 | 1.51 / 3.01 / 2.24 |
| gaps | 128 | 6.42 | 405.17 | 903.38 | 1.92 / 3.78 / 2.49 |
| gaps | 256 | 12.13 | 1741.08 | 2686.88 | 1.89 / 4.30 / 2.97 |
| first | 32 | 2.79 | 66.67 | 200.50 | — |
| first | 64 | 6.33 | 220.17 | 464.96 | 2.27 / 3.30 / 2.32 |
| first | 128 | 10.58 | 748.46 | 1335.13 | 1.67 / 3.40 / 2.87 |
| first | 256 | 19.38 | 2905.79 | 3532.25 | 1.83 / 3.88 / 2.65 |
| firstgaps | 32 | 3.00 | 58.21 | 175.33 | — |
| firstgaps | 64 | 5.33 | 194.08 | 416.79 | 1.78 / 3.33 / 2.38 |
| firstgaps | 128 | 11.17 | 719.67 | 1135.25 | 2.09 / 3.71 / 2.72 |
| firstgaps | 256 | 18.67 | 2485.71 | 3670.46 | 1.67 / 3.45 / 3.23 |
| parent | 32 | 3.38 | 71.38 | 301.88 | — |
| parent | 64 | 6.29 | 269.33 | 714.79 | 1.86 / 3.77 / 2.37 |
| parent | 128 | 12.88 | 1052.58 | 1972.71 | 2.05 / 3.91 / 2.76 |
| parent | 256 | 24.38 | 4201.88 | 5891.13 | 1.89 / 3.99 / 2.99 |

All final thresholds passed. At 256 the general case fell from 10,061.94 to 3.65 ms full and 8,779.94 to 4.79 ms style. For the six shifted cases, all-hit control and parent regression, the largest full and style medians were 4.20 and 5.89 ms. The largest corresponding growth factors were 4.55 and 3.55. The isolated extension rerun (`cargo test -p elidex-style --all-features --release -j 2 position_time_probe_more -- --show-output --test-threads=1`) also met its limits. Typed and names measured 15.125 and 16.859 ms full there. These measurements cover fixed selectors and widths, with no general bound on arbitrary selector complexity.

### Verification after review of 29cdfae0

At eea6d267 the production matcher is unchanged. These rows supersede the four corresponding series above. The CSS counting test and temporary style timing probe use identical definitions of RANK_INPUTS, rank_input and rank_input_key from selector/tests/child_positions/ranks.rs. Both check every actual tag before emitting the input key. I joined all 12 count and timing rows on case, width, full expression, tag order, span and b counts, and match count. The parent series uses the separate fixture from the preceding table.

- `cargo test -p elidex-css --all-features --release -j 2 child_positions -- --show-output` validates every subject i against the IDs 4, 12, 20, … for mixed, typed and names. Each lookup visits i root elements and m terminal total elements. The middle total adds m visits once the first terminal match is reached, at 2 for mixed and typed or 3 for names. The test compares every counter, including zeros, for each read. Equal output IDs alone would miss a change from alternating names to one repeated name.
- `cargo test -p elidex-style --all-features --release -j 2 child_positions_ -- --show-output --test-threads=1` times the last element, every element, and resolve_styles separately. Each warmup and each of three timed calls produces an answer checked after the timer stops. The full walk writes each answer to a preallocated buffer. Style checks all computed colors. The table reports medians in microseconds, then doubling ratios in column order. All limits passed.
- For parent, each width starts with m divs and m spans in the last div. After timing the all-miss case the test inserts 258−m divs immediately before that parent. It reuses the parsed stylesheet, DOM and span identities. With the parent now at position 258, only even spans turn red. After removing those divs every original color returns. The three red counts were 0/16/0, 0/32/0, 0/64/0 and 0/128/0 respectively. The permanent test retains this control without timing.

Root and total are physical visits across all m lookups. Replay and independent rank visits were zero throughout. Parent also incurs the adjacent and preceding div entries in the parent-search table above. In the tag column the two counts are span / b.

| Case | Selector | m | Tags and counts | Hits | Root | Total | Single | Full | Style | Growth |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| mixed | `:nth-child(odd of :nth-last-child(odd of :nth-last-child(odd)))` | 32 | `span*` 32 / 0 | 4 | 528 | 2016 | 3.21 | 76.96 | 178.58 | — |
| mixed | `:nth-child(odd of :nth-last-child(odd of :nth-last-child(odd)))` | 64 | `span*` 64 / 0 | 8 | 2080 | 8128 | 6.92 | 309.13 | 499.54 | 2.16 / 4.02 / 2.80 |
| mixed | `:nth-child(odd of :nth-last-child(odd of :nth-last-child(odd)))` | 128 | `span*` 128 / 0 | 16 | 8256 | 32640 | 12.96 | 1188.08 | 1550.17 | 1.87 / 3.84 / 3.10 |
| mixed | `:nth-child(odd of :nth-last-child(odd of :nth-last-child(odd)))` | 256 | `span*` 256 / 0 | 32 | 32896 | 130816 | 26.25 | 4493.00 | 5459.96 | 2.03 / 3.78 / 3.52 |
| names | `:nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))` | 32 | `(span,b)*` 16 / 16 | 4 | 528 | 1984 | 9.75 | 241.42 | 355.08 | — |
| names | `:nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))` | 64 | `(span,b)*` 32 / 32 | 8 | 2080 | 8064 | 18.79 | 918.67 | 1124.67 | 1.93 / 3.81 / 3.17 |
| names | `:nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))` | 128 | `(span,b)*` 64 / 64 | 16 | 8256 | 32512 | 35.79 | 3626.88 | 4080.54 | 1.90 / 3.95 / 3.63 |
| names | `:nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))` | 256 | `(span,b)*` 128 / 128 | 32 | 32896 | 130560 | 72.13 | 14407.50 | 15171.13 | 2.02 / 3.97 / 3.72 |
| parent | `:nth-child(odd of :nth-child(257) ~ div > span + span)` | 32 | `span*` 32 / 0 | 0 | 528 | 0 | 12.67 | 232.50 | 861.54 | — |
| parent | `:nth-child(odd of :nth-child(257) ~ div > span + span)` | 64 | `span*` 64 / 0 | 0 | 2080 | 0 | 21.29 | 906.42 | 1506.96 | 1.68 / 3.90 / 1.75 |
| parent | `:nth-child(odd of :nth-child(257) ~ div > span + span)` | 128 | `span*` 128 / 0 | 0 | 8256 | 0 | 12.08 | 1801.46 | 2944.83 | 0.57 / 1.99 / 1.95 |
| parent | `:nth-child(odd of :nth-child(257) ~ div > span + span)` | 256 | `span*` 256 / 0 | 0 | 32896 | 0 | 27.50 | 3999.25 | 5223.04 | 2.28 / 2.22 / 1.77 |
| typed | `:nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))` | 32 | `span*` 32 / 0 | 4 | 528 | 2016 | 9.96 | 243.71 | 340.96 | — |
| typed | `:nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))` | 64 | `span*` 64 / 0 | 8 | 2080 | 8128 | 18.71 | 921.92 | 1094.71 | 1.88 / 3.78 / 3.21 |
| typed | `:nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))` | 128 | `span*` 128 / 0 | 16 | 8256 | 32640 | 36.79 | 3582.63 | 3928.46 | 1.97 / 3.89 / 3.59 |
| typed | `:nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))` | 256 | `span*` 256 / 0 | 32 | 32896 | 130816 | 82.79 | 15001.00 | 15348.83 | 2.25 / 4.19 / 3.91 |

## §2. Acceptance matrix

### Parsing, specificity and errors

Before production edits add public tests on a2d5fc13. Record rejection of both unfiltered and filtered functions, DOM SyntaxError on a valid selector and the dropped style rule. Confirm :first-child and :nth-of-type(2) pass. Also pin the baseline behavior of :not(:host) in DOM reads. Run the same public filters on the implementation.

For each direction replay PR 2's signed arithmetic, signed minima with all four minus spellings before of S, odd/even, zero, negative and large constants and nested commas. Compare parsed direction, pair, selector order, right-to-left combinators and specificity. Include `2 of [data-x="a,b"], .g > :nth-child(odd of .a,.b)`. Require a single component in the outer selector and two branches at both inner list levels. Exercise an outer comma as well.

| Input in either function | Required result |
|---|---|
| 2, 2 of *, 2 of .hit, 2 of .hit.target | (0,1,0), (0,1,0), (0,2,0), (0,3,0) respectively |
| 2 of .hit, #absent | (1,1,0) even when only .hit matches |
| 2 of .hit.target, div#absent, .hit | (1,1,1) for every matching subject |
| 2 of :nth-child(odd of #absent, .hit), .target | (1,2,0) |
| empty, of .hit, 2of .hit, n + of .hit, 2 .hit, 2 of, 2 of .hit > | reject |
| 2 of > span, 2 of .hit,,.x, 2 of .x followed by a trailing comma, 2 of .hit + | reject |
| 2 of .hit, :x-unknown and the opposite list order | reject the entire list |
| 2 of :not(:x-unknown), 2 of :nth-child(1 of .x, ::after), 2 of span:before, 2 of ::slotted(*) | reject |
| 2 of :host, 2 of :not(:host(.x)), 2 of .hit, :nth-child(1 of :host) | parse for style, reject for DOM |

With a matching span and a later blue declaration, require a bad selector to lose its complete rule and leave the white fallback. Check both outer list orders, bad arguments following a matching class and inside negation. Test parse_selector_from_str, parse_single_rule, qualified rule parsing and all four script methods including empty query roots. Require a SyntaxError DOMException, and false, null, null and an empty static list for valid misses. A valid `:nth-child(2 of .item)::before` retains its outer pseudo-element. Keep typed functions unable to accept of S.

Test raw selector_text through crates/css/elidex-css/src/parser.rs parse_prelude, stylesheet serialization and reparse. Through style.sheet insertRule and cssRules check selectorText, cssText, reparsing and invalid insertion leaving the rule count unchanged. Include nested commas and quoted attribute text. Use a child test module of tests_cssom_sheet.rs to reuse run_with_css. Its base file has 986 lines. Preserve existing source capture and CSSOM error policy.

### Independent population and cascade tests

On four elements a.hit, b, c.hit.target, d.hit with interleaved text and comments, require unfiltered position 2 to select b and reverse 2 to select c. Forward and reverse 2 of .hit both select c. The selector `.hit:nth-child(2)` selects nothing. A filter `.hit, .target` still counts c once, so forward 3 selects d. Repeat with .group > .hit, a descendant, adjacent and general sibling selectors and attribute presence. Check `:nth-child(even of :nth-child(even))` against positions 4 and 8 on eight elements. Use a test-only vector of IDs with known membership and direct enumeration of n for independent expected results. Keep output in document order even when counting from the end.

On c compare `:nth-child(2 of .hit, #absent)` against a later .hit.target. The earlier rule wins. Dropping the ID branch ties and the later rule wins. Reverse source order, reverse the direction, and verify an unrelated nonmatching high-specificity **outer** branch cannot raise a rule's specificity. Exercise a non-subject compound targeting an i inside c.

Compare unfiltered position one to first-child and last-child, and their conjunction to only-child. Include detached matching and nonmatching singletons, text and comments, fragments, a document element, physical shadow children, reassigned light children, mixed namespaces and 10,002 siblings with a late hit. Verify that `:nth-child(1 of .hit)` fails for a non-hit even if no earlier hit exists. Use Matches, Closest from a descendant, QuerySelector through SessionCore and query_selector_all in document order. Preserve the existing element-only traversal and session boundary.

### Mutation and ordinary shell turns

Extend the existing shell turn fixtures in crates/shell/elidex-shell/src/content/event_loop/tests/typed.rs or a sibling test module. Put the four spans above under p.group, e.hit and f.hit under q.group, and a singleton g.hit under an untouched third .group. Keep all IDs distinct. Add text and comments. Use a fresh document per direction and filter, and check all connected participants, including non-hits. The columns are the second hit in document order within each parent, returned across the document. F and R use .hit. GF and GR use .group > .hit. The control uses span:first-child.

| Sequential edit | F | R | GF | GR | Control |
|---|---|---|---|---|---|
| Initial | cf | ce | cf | ce | aeg |
| Set class hit on b | bf | ce | bf | ce | aeg |
| Remove class on d | bf | be | bf | be | aeg |
| Remove class on p | bf | be | f | e | aeg |
| Restore group on p | bf | be | bf | be | aeg |
| Move c before f in q | bc | ac | bc | ac | aeg |
| Remove a | c | c | c | c | beg |
| Insert a before b in p | bc | ac | bc | ac | aeg |
| Return c before d in p | bf | be | bf | be | aeg |
| Remove hit on b | cf | ae | cf | ae | aeg |
| Restore hit on d | cf | ce | cf | ce | aeg |

Check a second run with b's membership controlled by an attribute rather than class, including present empty versus absent. Mutate an ancestor without touching the target. Include an isolated UTF-16 unit followed by a space and hit in a class value. The hit token must survive and a replacement character selector must not match the isolated unit. Preserve the original units on readback.

In a separate select with the multiple attribute, use three option children a, b and c in order. Initially only a and c have the selected attribute. Set an empty selected attribute on b, then remove it from b. The option branch of :checked reads attribute presence directly in crates/css/elidex-css/src/selector/matching.rs. With no changes to sibling links, require the following IDs in synchronous queries and in matching styles after the ordinary turn. Use a separate style run for each direction.

| Step | option:checked | option:nth-child(2 of :checked) | option:nth-last-child(2 of :checked) |
|---|---|---|---|
| Initial | ac | c | a |
| Add selected to b | abc | b | b |
| Remove selected from b | ac | c | a |

Dynamic :disabled synchronization is outside PR 3's acceptance criteria. At this base the disabled attribute arm in crates/dom/elidex-form/src/reconciler.rs updates FormControlState.disabled but leaves ElementState::DISABLED stale. The :disabled matcher reads that bit. This existing defect belongs to #11-form-control-state-at-every-cascade-entry ([form state audit, B18](2026-11-ua-defaults-in-html-element-handlers.md)). Keep its repair with that owner.

Within one eval_script capture the old querySelectorAll entries, mutate, assert old length, identity and order, then check fresh queries, first result or null, matches and closest for every item. Use a new snapshot for the next edit. Include a query restricted to a parent with a qualifying ancestor outside it. A detached a keeps singleton position one but fails position two. Confirm no links changed on the class-only edits. Compare both parents and the document versions on moves, and the document version on every effective edit. Attribute writes pass through advance_attribute_version in crates/core/elidex-ecs/src/dom/attribute.rs and advance_descendants_version in dom/mod.rs. Class edits use rev_version_preserving_assignment. The ordinary turn in crates/shell/elidex-shell/src/content/event_loop.rs compares inclusive_descendants_version with last_render_dom_version. Check PRE_VERSION_RENDER is false, no timer, animation, scroll or dirty canvas, one display-list delivery, green versus white backgrounds, independent first-child text color, caught-up version and zero deliveries on the next idle turn. No geometry reads, manual invalidation or forced style pass. Trace any stale reads against the shared paths before proposing a change to their owner.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Selectors L4 §13 | [elements](https://drafts.csswg.org/selectors-4/#structural-pseudos) | non-elements | match_simple | element and other nodes | physical DOM |
| CSS Selectors L4 §13.3 | [inclusive siblings](https://drafts.csswg.org/selectors-4/#child-index) | detached and attached | matches_position | first, last and only controls | tree changes |
| CSS Selectors L4 §13.3.1 | [forward](https://drafts.csswg.org/selectors-4/#the-nth-child-pseudo) | subject then predecessors | match_simple | absent, single, list and nested S | selector to rank |
| CSS Selectors L4 §13.3.2 | [reverse](https://drafts.csswg.org/selectors-4/#the-nth-last-child-pseudo) | subject then successors | match_simple | same populations | selector to rank |
| CSS Selectors L4 §14.1 | [descendant](https://drafts.csswg.org/selectors-4/#descendant-combinators) | ancestor chain and shadow boundary | local, shift | complete search | filtered rank |
| CSS Selectors L4 §14.2 | [child](https://drafts.csswg.org/selectors-4/#child-combinators) | same parent or none | local, shift | parent predicate | filtered rank |
| CSS Selectors L4 §14.3 | [next sibling](https://drafts.csswg.org/selectors-4/#adjacent-sibling-combinators) | predecessor or none | local, shift | adjacent element | filtered rank |
| CSS Selectors L4 §14.4 | [subsequent sibling](https://drafts.csswg.org/selectors-4/#general-sibling-combinators) | witness, crossing and exhaustion | local, shift | preceding elements | filtered rank |
| CSS Syntax 3 §6 | [formula](https://drafts.csswg.org/css-syntax-3/#anb-microsyntax) | prefix and nonnegative n | AnPlusB | zero, either sign and limits | formula to predicate |
| CSS Selectors L4 §16 | [complex real lists](https://drafts.csswg.org/selectors-4/#grammar) | nested list boundaries | parse_selector_list | all supported combinators, no pseudo-elements | tokens to branches |
| CSS Selectors L4 §3.9 | [invalid selectors](https://drafts.csswg.org/selectors-4/#invalid) | any invalid alternative | parse_pseudo | inner and outer lists | rule discard |
| CSS Selectors L4 §17.1 | [parse steps 1–3](https://drafts.csswg.org/selectors-4/#parse-selector) | full input | parse_selector_from_str | return or fail | DOM and CSS |
| CSS Selectors L4 §17.3 | [right-to-left matching](https://drafts.csswg.org/selectors-4/#match-against-element) | each candidate | match_components | child, descendant and siblings | context to membership |
| CSS Selectors L4 §15 | [maximum](https://drafts.csswg.org/selectors-4/#specificity-rules) | pseudo plus maximum | parse_pseudo | omitted and nonmatching maximum | parsed tuple to cascade |
| WHATWG DOM §4.9 | [matches](https://dom.spec.whatwg.org/#dom-element-matches) and [closest](https://dom.spec.whatwg.org/#dom-element-closest) | parse failure and success | Matches and Closest | self and ancestor | JS to session |
| WHATWG DOM §1.3 | [scope-match steps 1–2](https://dom.spec.whatwg.org/#scope-match-a-selectors-string) | syntax failure | QuerySelector and query_selector_all | populated and empty | query text |
| WHATWG DOM §4.2.6 | [static result](https://dom.spec.whatwg.org/#dom-parentnode-queryselectorall) | old and new list | query_selector_all_snapshot | before and after edit | script-visible order |

## §4. Verification and landing

Base module sizes in selector are parse.rs 561, mod.rs 144, types.rs 152, matching.rs 659 and traverse.rs 87 lines. Cascade mod.rs has 489, style selectors_pseudo.rs 592, DOM document.rs 831, JS subtree query tests 282 and shell typed.rs 214. Add focused selector, style and shell test modules as needed. Keep DOM algorithms and formula handling out of the VM. No production CSSOM, style scheduling or attribute representation change is planned. Recount files before editing.

Use the same public command before and after implementation. Name every new public test with the child_positions filter or use the listed existing fixtures.

```sh
cargo test -p elidex-css -p elidex-dom-api -p elidex-style -p elidex-js -p elidex-shell --all-features -j 2 --no-fail-fast -- child_positions typed_positions typed_endpoints pseudo_class_admission
```

Run all five crates unfiltered, all-target Clippy with warnings denied and formatting. Run the measurements with the PM slot, remove probes, record results and run Stage 2. Present the seven-function matrix, shell evidence, plan delta and performance decision at landing. A missing scheduling path or a new owner requires PM coordination before closing the slot.

[WPT source sample](https://github.com/web-platform-tests/wpt/tree/8d34b5f8e6cf9ec426ecb24594a29bbdf17d7378/css/selectors) maps to local assertions. The runner does not execute upstream testharness.js or compare pixels.

- nth-of-invalid.html and nth-child-of-no-space-after-of.html cover invalid formula/list boundaries, a valid tag named even, comments and adjacent class or attribute syntax.
- nth-child-of-complex-selector.html and nth-child-of-attribute.html exercise complex alternatives, sibling combinators, negation and attribute populations. Reproduce a 4n match with the first paragraph excluded by p+p and a 3n−1 match at qualifying positions 2, 5 and 8.
- nth-child-of-nth-child.html and nth-last-child-of-nesting.html exercise every fourth element and reverse 2n−2 among targets selected by an inner n of .target. Test explicit expected IDs.
- nth-child-specificity-2.html and nth-of-selector-before.html exercise an ID alternative and a pseudo-element **after** the function. Verify cascade values and parsed outer pseudo-element placement independently.
