# Typed sibling positions and An+B

PR 2 of [X39](2026-12-selector-indexed-and-typed-children-umbrella.md), PM 1783, `#11-selector-indexed-and-typed-children`. Base 0d62af35 (#994). [PR 0](2026-12-selector-pseudo-class-admission.md) owns identifier admission and [PR 1](2026-12-selector-typed-endpoints.md) owns type identity. This slice enables :nth-of-type() and :nth-last-of-type() together. PR 3 owns :nth-child() and :nth-last-child() including optional of S, their specificity, nesting limits and selector context. Keep PM 1783 open.

## §1. From input to a live sibling position

### Parse once

At this base parse_pseudo in crates/css/elidex-css/src/selector/parse.rs recognizes :host() and :not() as single-colon functions. Add the two typed functions at that dispatch, comparing decoded function names ASCII case-insensitively. Preserve the adjacent colon rule. Accept them wherever a simple pseudo-class is allowed, including a compound inside :not(), :host() or ::slotted(). Keep the shadow dispatch policy intact. No new valid bare names, pseudo-elements or functions with whitespace between their name and parenthesis.

Store the direction (from start or from end) and a parsed pair of signed coefficients in one new typed-position variant of SelectorComponent in selector/types.rs. Keep the identifier enum closed. Give the formula and direction value semantics including Eq and Hash and re-export public field types through src/lib.rs. Do not store the argument text for matching. Keep the rule's existing selector_text source path. PR 3 can reuse these values without assuming that a typed argument accepts a filter.

Use the workspace's cssparser 0.37.0 parse_nth on the nested parser. A shared formula reader consumes the formula prefix only. The typed caller requires exhaustion of the nested block. Parser::parse_nested_block uses parse_entirely, so propagate its result before adding any component or specificity. A leftover token, even after a valid integer, invalidates the function. Keep the parse under the same rollback boundary as :not(). Check outer exhaustion through parse_selector_list and nested exhaustion through parse_functional_inner. Do not reuse the compound parser to parse a formula. Keep the selector-list error path shared by parse_selector_from_str, parse_single_rule and the qualified rule prelude. One accepted function adds one saturating class unit. No selector argument contributes to it.

**Integer boundary.** The dependency returns (i32, i32). Its tokenizer's consume_numeric clamps integer tokens and nth.rs reparses the negative suffix in an n-dash-digits token. Preserve signed i32 endpoints exactly. Document saturation beyond that representation as an implementation limit, not a CSS validity rule. [CSS Values 4 §5.1](https://drafts.csswg.org/css-values-4/#numeric-ranges) discusses finite implementation ranges. Do not infer integer syntax from the rounded f32 token value.

There is a concrete asymmetry to test first. For `2n-2147483648` the attached suffix includes its sign. For `2n - 2147483648` and `2n- 2147483648`, parse_signless_b multiplies an already clamped positive token by -1. With the raw dependency these paths can disagree on parity. Pin the dependency result separately during development. All three spellings and `2n -2147483648` must ultimately match even positions. For `2n - 2147483647` require odd positions. Include comments between sign and magnitude and leading zeroes. If confirmed, correct only the ambiguous B = -2147483647 after successful parse. Use the consumed formula slice, ending before any future filter, and cssparser token boundaries to distinguish a final signless integer from a signed number or dimension/identifier suffix. Compare its significant decimal digits with 2147483647, mapping a larger negative magnitude to i32::MIN. Never examine digits from a comment, escape, selector or subsequent token. Keep parse_nth as the sole grammar decision and put the correction in the shared reader. Check signed overflow at both ends, including very long digits, without decimal accumulation or allocating a normalized copy. Record the chosen finite limits and any discrepancy in the PR.

### Match using one population

Refactor selector/traverse.rs is_type_endpoint's directional loop into one lazy walk over previous or next element siblings, strictly excluding the subject. Keep advancement separate from membership. Start with a live element and borrow its stored local name with with_tag_name. Require a name and use namespace_of and has_tag for exact same-type membership. Keep the borrow inside its callback. Preserve the original physical tree policy, including detached elements, fragments, shadow roots and slot projection. Exclude non-elements before counting. Apply the same type predicate to endpoints and positions. Endpoint checks stop on the first peer and :only-of-type short-circuits. Do not turn the existing untyped endpoints into full scans.

In selector/matching.rs match_simple dispatches the new component. The one-based position equals one plus the count of qualifying siblings encountered in the chosen direction. The subject itself must qualify, including in the generalized filtered walk in PR 3. For a detached element both positions are one. A text or comment node cannot match even n. Keep a single directional position calculation callable with a membership predicate, with no unused filter variant or VM entry point. No ancestor-depth bound on breadth, sibling vectors, retained index, second version counter or mutation listener.

Evaluate a positive position i by widening the position and both coefficients before arithmetic. Use i128 on supported targets so every usize index and i minus B fit. For A = 0 require i = B. Otherwise let delta = i minus B, require zero remainder modulo A and a nonnegative quotient. Zero delta is valid for either sign. Exclude zero indices explicitly or through a nonzero input type. Avoid negating i32::MIN, taking its absolute value, casting a negative value to an unsigned index, floating point or enumerating n. Work per calculation is constant after a linear directional walk with constant auxiliary space.

## §2. Acceptance and failure controls

### Red on the parent and grammar matrix

Before changing production code, add public tests against 0d62af35. Capture both parse results for `span:nth-of-type(2)` and `span:nth-last-of-type(1)`, the DOM SyntaxError and the missing style rule. Preserve first-of-type as a passing control. For tests requiring new types, keep the initial red fixtures independent of those types and add internal assertions after implementing the parser. Rerun the identical public filters on the new head.

For both functions test odd, EVEN, n, N, +n, -n, signed constants, integer dimensions, compact negative suffixes, split signs, CSS comments and escapes. Include `5N-5`, `+n-5`, `-n-5`, `n +5`, `n- 5`, `-n + 2`, `2n/**/+/**/1` and an escaped letter in the function name. Verify parsed pairs and direction independently of matching. Reject empty or whitespace-only input, bare names, `+ n`, `3 n`, `+ 2`, `2.0n`, `1e2`, `n 1`, `1 - n`, `n+`, `n + -1`, `n- +1`, `2n--1`, `odd extra`, `2,3`, `calc(2)`, `2 of span` and a nested function. Test misplaced pseudo-elements and unexpected closing tokens after a valid function using the public parser. Preserve the existing tokenizer's CSS end-of-input recovery.

Pair a matching selector with a bad function in both list orders, put a bad function after a valid class and inside negation, and combine a valid typed function with :x-unknown both in a list and in :not(). Require whole-rule discard, a white fallback and a surviving later blue text declaration. Require parse_single_rule to fail. Require a SyntaxError DOMException from matches, closest, querySelector and querySelectorAll even for a query on an empty subtree. A valid nonmatching index must give false, null, null and an empty list. Keep :nth-child() and :nth-last-child() rejected until PR 3, with temporary probes for those two names.

### Independent matching oracle

In selector/tests add a focused module. Use spans with IDs a, c, d, f in that order among em siblings b and e, text and comments. Restrict the result to spans and return IDs in document order, including when counting from the end.

| Formula | From start | From end |
|---|---|---|
| 1 | a | f |
| 2 or 0n+2 | c | d |
| odd or 2n-1 | a d | c f |
| even | c f | a d |
| -n+2 | a c | d f |
| -2n+4 | c f | a d |
| 2n+3 | d | c |
| n or +n | a c d f | a c d f |
| 0, -2, -n, 0n+0 or 5 | empty | empty |
| -2147483648n+2 | c | d |
| 2147483647n-2147483646 | a | f |
| 2n-2147483648 | c f | a d |

Cross-check small signed coefficients and offsets from -5 through 5 for indices 1 through 20 against a test-only explicit enumeration of n = 0 through 25. The bound covers the smallest nonzero step and the largest distance. Add a direct usize::MAX arithmetic case and signed minimum and maximum offsets. A = -1 with B = i32::MAX matches all four spans. Check n = 0, rejected negative n and exact divisibility separately.

Extend the PR 1 typed.rs fixtures to compare forward 1, reverse 1 and their conjunction with first, last and only across every move. Require index 2 in neither direction on a singleton. Repeat the comparisons on detached elements, non-elements, fragment and shadow populations, reassigned slots, HTML/SVG/MathML siblings and case-distinct foreign names. Repeat with the parsed SVG x:a and a fixture on both HTML parser paths. With 10,002 same-type children, evaluate the last in forward order and the first in reverse at 10,002 and 10,003. Retain PR 1's immediate-hit, far-hit and no-hit visit counts. Measure a full style walk at doubled widths with both directions on one repeated type, separately from single lookups. Record build mode, widths, observed times and expected candidate counts. Without caching, each full-direction pass over m peers can examine m(m−1)/2 candidates. PR 3 owns the nested-filter measurement.

**Full style walk measured for PR 2.** A temporary elidex-style test timed one `resolve_styles` call per width on the implementation in `98ca8c84` (rustc 1.99.1, unoptimized test profile). A single div contained m span children. The rules `div > span:nth-of-type(n)` and `div > span:nth-last-of-type(n)` set color and background color respectively. Tree construction, stylesheet parsing and checks of both properties on every span were outside the timed interval. The expected candidate counts are derived from m(m−1) across both directions.

| Span children | Expected candidates | Elapsed time |
|---:|---:|---:|
| 256 | 65,280 | 69.90 ms |
| 512 | 261,632 | 200.35 ms |
| 1,024 | 1,047,552 | 773.72 ms |

### DOM, cascade and the ordinary shell turn

In elidex-dom-api exercise Matches and Closest on a span and a descendant, QuerySelector through SessionCore and the standalone query_selector_all function. In elidex-js verify the four public APIs including exception identity. Use an old static query result, mutate and compare a fresh result within the same eval_script call. Check the selected node's identity and the list order. Separate script invocations for later edits must perform fresh queries.

For each direction check specificity (0,1,0) alone, (0,1,1) with a tag, (0,2,1) for a conjunction on a tag and (0,1,0) inside :not(). In elidex-style compare a matching typed span rule against span.x in both source orders. A stronger conjunction placed first must win. Exercise a non-subject compound targeting an i child. Check valid :host() and ::slotted() compounds in their existing tree contexts, without changing host or slot admission.

Extend crates/shell/elidex-shell/src/content/event_loop/tests/typed.rs. Keep the existing endpoint assertions. In fresh runs for each direction put green on matching spans, white on other participants, and keep the :first-child color check on a separate property. The initial p has a:span, text, b:em, comment, c:span. The second parent q has d:span and the untouched third parent has e:span. Include all connected participants in computed-style checks. The following columns show the selected span IDs across the whole document.

| Edit | nth-of-type(2) | nth-last-of-type(2) | nth-last-of-type(1) |
|---|---|---|---|
| Initial | c | a | c d e |
| Remove a | empty | empty | c d e |
| Append a after c | a | c | a d e |
| Move a before d under q | d | a | c d e |
| Return a before b under p | c | a | c d e |
| Append d under p | c | c | d e |

In a separate sequence prepend a span before a, then an em before it. The second span becomes a and stays a. From the initial tree append a span after c, then an em. The second span from the end becomes c and stays c. Check removal restores the preceding result. Include empty result sets in the JS oracle by comparing querySelector with null when the list is empty. Derive detached matches from the subject's own singleton position and tag. The PR 1 shortcut that any detached item is a hit applies only to its endpoint cases.

For each edit inspect synchronous JS results before pumping. Check document version movement, PRE_VERSION_RENDER false and absent timer, animation, scroll and canvas causes. Drive pump_turn, expect one delivered display list, verify every connected style in both parents and the control, and require last_render_dom_version to catch up. A second idle turn must deliver none. No forced restyle, geometry read or manual dirty flag. If a read is stale compare the untyped control and trace the version and cascade paths from the umbrella before changing ownership.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Syntax 3 §6 | [An+B](https://drafts.csswg.org/css-syntax-3/#anb-microsyntax) | positive indices, nonnegative n | formula evaluator | positive, negative and zero steps | formula to predicate |
| CSS Syntax 3 §6.2 | [token production](https://drafts.csswg.org/css-syntax-3/#anb-production) | sign, adjacency and digits | parse_nth caller | keywords, dimensions, identifiers, numbers | function argument |
| CSS Selectors L4 §13.4 | [typed positions](https://drafts.csswg.org/selectors-4/#typed-child-index) | type identity | selector/traverse.rs | namespace and local name | physical DOM |
| CSS Selectors L4 §13.4.1 | [forward](https://drafts.csswg.org/selectors-4/#the-nth-of-type-pseudo) | qualifying predecessors | match_simple | singleton and mixed types | style and DOM |
| CSS Selectors L4 §13.4.2 | [reverse](https://drafts.csswg.org/selectors-4/#the-nth-last-of-type-pseudo) | qualifying successors | match_simple | singleton and mixed types | style and DOM |
| CSS Selectors L4 §13.4.3 | first equals forward 1 | first peer | is_type_endpoint | hit and miss | equivalence tests |
| CSS Selectors L4 §13.4.4 | last equals reverse 1 | last peer | is_type_endpoint | hit and miss | equivalence tests |
| CSS Selectors L4 §13.4.5 | only equals both | conjunction | match_pseudo_class | both, either, neither | equivalence tests |
| CSS Selectors L4 §15 | [specificity](https://drafts.csswg.org/selectors-4/#specificity-rules) | one class per function | parse_pseudo | tie and stronger compound | cascade |
| CSS Selectors L4 §3.9 | invalid list | one failed member | parse_selector_list | list, single and nested | stylesheet and DOM |
| CSS Selectors L4 §17.1 | parse steps 1–3 | full input | parse_selector_from_str | success and failure | public parser |
| WHATWG DOM §4.9 | matches and closest | parse failure | Matches and Closest | both methods | JS |
| WHATWG DOM §1.3 | scope-match steps 1–2 | parse failure | QuerySelector and query_selector_all | first and all | JS |
| WHATWG DOM §4.2.6 | querySelectorAll | static results | query_selector_all_snapshot | old and fresh | JS |

## §4. Verification and handoff

At the base the production selector modules parse.rs, matching.rs, types.rs and traverse.rs are 544, 625, 133 and 56 lines. The existing typed CSS and shell turn fixtures are 231 and 151 lines. The style pseudo tests are 485 lines, DOM document tests share a 777-line module and shell tests are 778 lines. Recheck file sizes before editing. Keep new arithmetic cases in their own module. Use the existing test modules for shared fixtures. No new dependencies.

Run `cargo test -p elidex-css -p elidex-dom-api -p elidex-style -p elidex-js -p elidex-shell --all-features -j 2 --no-fail-fast -- typed_positions typed_endpoints pseudo_class_admission` on the base with tests and again after implementation. Include every new public test in these filters. Then run the same five crates unfiltered and all-target Clippy with warnings denied, format, run Stage 2 and record the head and results. Keep timing instrumentation out of the commit.

WPT source inspection at [8d34b5f8](https://github.com/web-platform-tests/wpt/tree/8d34b5f8e6cf9ec426ecb24594a29bbdf17d7378/css) gives these local equivalents. The local WPT harness lacks testharness.js execution. Record which assertions ran locally without claiming upstream passes.

- css-syntax/anb-parsing.html exercises the production alternatives via nth-child and selectorText. Mirror its acceptance and rejection cases for both typed functions and compare coefficients. Canonical CSSOM serialization is outside this parser change.
- selectors/nth-of-type-namespace.html checks the hundredth span of each namespace. Construct 100 siblings of each HTML, SVG and MathML type with equal local names and test both directions at 100. Compare computed style as well as matches.
- selectors/nth-last-of-type-namespace.html checks an isolated type following 40 same-spelled foreign siblings. Cover HTML versus foreign and two foreign namespaces, with exact-case controls. The ECS namespace set cannot express arbitrary URI strings and JS lacks createElementNS at this base.
- selectors/child-indexed-during-parse.html exercises a last div while its parent is still open. Test matches and both query readers on the current prefix tree and after appending another div. Parser-blocking script timing and :scope are outside this fixture.
