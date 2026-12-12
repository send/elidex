# Typed sibling endpoints on the live DOM tree

PR 1 of [the indexed selector program](2026-12-selector-indexed-and-typed-children-umbrella.md) (PM 1783, X39, `#11-selector-indexed-and-typed-children`). The planning baseline is 58b8b69d. [PR 0](2026-12-selector-pseudo-class-admission.md) must land first under PM 1786. Recheck the closed vocabulary on its merge commit before implementation. PR 2 owns positional formulas and PR 3 owns selector-list filtering. Landing PR 1 unblocks L2's document rule `details > summary:first-of-type { display: list-item }` (PM 1785, `#11-ua-details-summary-first-of-type-display`). This PR leaves the UA stylesheet unchanged.

## §1. Matching and ownership

PR 0 replaces the open PseudoClass string at the identifier branch of parse_pseudo in `crates/css/elidex-css/src/selector/parse.rs`. Extend that same vocabulary with :first-of-type, :last-of-type and :only-of-type. Add their exhaustive match arms together in `crates/css/elidex-css/src/selector/matching.rs`. Retain ASCII case folding and one class unit per identifier. No second allowlist, element component, persistent match state or JS algorithm.

Test element membership first. Use `with_tag_name` to borrow the subject's local name and `namespace_of` to read its namespace. A missing subject name cannot establish a type. For each candidate require both the same namespace and the same stored local name, using `has_tag` for exact comparison. EcsDom's absent namespace means HTML for an element. An SVG `a` and an HTML `a` are different types. Preserve the case of foreign names. Do not lowercase the borrowed local name or split it at a colon.

### Type identity at the planning base

At the baseline, build_element_data in elidex-html-parser/src/convert.rs projects name.local and the strict parser's tree_builder/insert.rs passes its foreign tag to create_element_ns. That constructor stores TagType and the sparse Namespace. Test the stored names for parser-produced SVG and HTML and exercise distinct foreign case through direct ECS creation. The existing foreign type-selector spelling policy remains separate.

[HTML §13.2.6.5](https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-inforeign) inserts the adjusted foreign token with its namespace. In [§13.2.6.1, create an element for a token](https://html.spec.whatwg.org/multipage/parsing.html#create-an-element-for-the-token), the prefix defaults to null and step 7 takes the token's tag name as localName. In the strict path, insert_foreign_start_tag in tree_builder/modes/foreign.rs calls adjust_foreign_start_tag before insertion. Attribute prefix processing does not split the element name. For HTML input `<svg><x:a/><a/><x:a/></svg>`, assert the three SVG local names x:a, a, x:a on both parser paths. Check their endpoint tuples TFF, TTT, FTF respectively using bare pseudo-classes. A colon occurring in this HTML token is part of its local name.

The ECS represents HTML, SVG and MathML and has no separate element prefix in TagType. The current document factory in elidex-js/src/vm/host/document.rs exposes createElement and has no createElementNS entry. A true XML prefix and an arbitrary namespace URI cannot be inferred from these fields. Never synthesize a local name by stripping text from the stored string. If a new producer supplies a separate prefix or namespace representation before this lands, use its canonical expanded name in consultation with the DOM owner. Include the constructor controls above alongside the parser tests so the absence of an XML creation path cannot mask a namespace comparison bug.

### Matching cost and direction

Scan prev_element_sibling for first and next_element_sibling for last, starting strictly outside the subject. Stop on the first candidate of the same type. `:only-of-type` requires both searches to find no such candidate and short-circuits on the first hit. Keep direction and membership separate so PR 2 can consume the same sequence. Use the existing untyped sibling steps and preserve their immediate-neighbor cost. Avoid cloning tag strings, collecting a sibling vector, following a host link or walking assigned nodes. Text, comments and generated text entities never count. A detached element has no competing sibling in either direction.

Record visited candidates for an immediate match and for a far match separated by 10,001 elements of a different type. Verify both directions and the no-match case. A single directional search examines at most the siblings on that side and needs constant additional space. A stylesheet evaluating many distinct names can still perform quadratic work across the list. Measure the full walk on doubled widths and report this separately from one lookup. No per-entity cache is introduced.

### PR 0 regression at the point of enabling typed names

On a sole span run `span:only-of-type, :x-unknown` and `span:only-of-type:not(:x-unknown)` as independent tests. Require the entire rule to be absent, the following valid rule to survive and the fallback color to remain. For both selectors require a SyntaxError DOMException from matches, closest, querySelector and querySelectorAll using the [PR 0 matrix](2026-12-selector-pseudo-class-admission.md). Remove the unknown branch or negation and require `span:only-of-type` to apply, matches to return true and querySelector to return the span. Also require a valid negation with :not(.absent). At the PR 0 base the positives fail to parse, so failure of the invalid cases alone cannot prove that name admission works. Keep the :first-child controls from PR 0. PR 3 still owns the of S grammar and contextual restrictions.

## §2. Acceptance and failure controls

### Same tree, three predicates

Add the focused cases in a sibling test module under elidex-css/src/selector/tests and declare it in that directory's mod.rs. Keep the existing matching.rs tests for #990 unchanged. Parse all three selectors and use the same ordered tuple (first, last, only). Use div parents p and q. Initially q contains only d:span. Reuse the selectors and entity IDs throughout the sequence. At the PR 0 base all three parses fail. Capture those failures before asserting tuples on the implementation. Capture the assertion output with only tests added.

| Tree or action | Expected tuples |
|---|---|
| Detached span a | a = TTT. Detached Text and Comment = FFF. |
| Under p place a:span, text, b:em, comment, c:span | a = TFF, b = TTT, c = FTF. The untyped :first-child matches only a. |
| Remove a | a = TTT, b = TTT, c = TTT. The untyped :first-child now matches b under p. |
| Append a after c | c = TFF, a = FTF, b = TTT. |
| Move a to q before d:span | c = TTT, a = TFF, d = FTF. |
| Move a back before b | Restore the original tuples under p. d = TTT. |
| Append d after c under p | a = TFF, c = FFF, d = FTF, b = TTT. |

Repeat the mixed population under DocumentFragment and ShadowRoot. Add a light child of the same type under the host and check that it does not enter the shadow population. A document element with neighboring comments matches all three. A slot assignment that changes only projection keeps the physical typed order. Verify HTML a, SVG a, MathML a, HTML a in that order yield TFF, TTT, TTT, FTF. Verify distinct SVG names differing only in case are each TTT. Use direct constructor fixtures for names that HTML parsing normalizes. Keep a positive control with two identical foreign names.

### Public reads and cascade

In elidex-dom-api/src/child_node/tests/selectors.rs use the Matches and Closest handlers through the existing session fixture. Query `span:first-of-type` on c before and after removing a. Closest on a descendant of c must change from null to c when no other span ancestor exists. Check all three typed selectors on detached a. In a connected document, retain a static querySelectorAll result for `#p > span:first-of-type` across removal. The original list keeps a and a fresh call returns c.

Check bare selectors and mixed-case pseudo names at specificity (0,1,0), and `span:only-of-type` at (0,1,1). In elidex-style/src/tests/selectors_pseudo.rs give a sole span class x. A later `span.x` wins a tie with `span:only-of-type`. Reverse source order to reverse the winner. A leading `span:first-of-type:last-of-type` outranks both. Check negation and a non-subject compound using `span:first-of-type > i` as a and c exchange order.

### Actual invalidation

Use the content/event_loop.rs test pattern script_only_slot_assignment_redraws_the_current_frame in elidex-shell. Build the connected p and q sequence above with build_test_content_state. Use fresh runs for each predicate so their declarations do not mask each other. Give the direct children a white background by default and green when matching. Include an independent :first-child control on a different property and an untouched third parent. Use eval_script to mutate through DOM APIs and inspect matches, closest and the query results synchronously before pumping. Check the root version moved and PRE_VERSION_RENDER was false before the version comparison, with no timer, animation, canvas change or pending scroll. Drive pump_turn normally. Assert one display-list delivery and the expected ComputedStyle backgrounds of every connected participant in both parents. Require last_render_dom_version to catch up. A second idle turn without edits must deliver no new list. Do not assert a style on the detached node. Do not call re_render, resolve_styles or a layout getter to provoke the pass in this test.

The render trigger remains the document version comparison in content/event_loop.rs. The normal shell re_render path enters resolve_with_mode, resolve_styles_with_compat and walk_tree. The cascade calls matches_in_context on the current entities. If an edit is missed, compare the :first-child control and inspect the shared version path before changing the matcher. No selector-specific notification channel.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Selectors L4 §13 | [element positions](https://drafts.csswg.org/selectors-4/#structural-pseudos) | skip non-elements | match_pseudo_class | element, text, comment | DOM nodes |
| CSS Selectors L4 §13.4 | [same type](https://drafts.csswg.org/selectors-4/#typed-child-index) | namespace and name | EcsDom sibling navigation | HTML, SVG, MathML | element names |
| CSS Selectors L4 §13.4.3 | [first](https://drafts.csswg.org/selectors-4/#the-first-of-type-pseudo) | no prior same type | matches_in_context | hit, miss, detached | insertion and removal |
| CSS Selectors L4 §13.4.4 | [last](https://drafts.csswg.org/selectors-4/#the-last-of-type-pseudo) | no later same type | matches_in_context | hit, miss, detached | sibling order |
| CSS Selectors L4 §13.4.5 | [only](https://drafts.csswg.org/selectors-4/#the-only-of-type-pseudo) | both endpoint predicates | matches_in_context | both, one, neither | moves across parents |
| CSS Selectors L4 §15 | [one class unit](https://drafts.csswg.org/selectors-4/#specificity-rules) | endpoint and conjunction | parse_pseudo and cascade | tie and unequal | rule order |
| WHATWG HTML §13.2.6.1 | create an element for a token, step 7 | local name and default prefix | foreign element creation | adjusted and colon-bearing token | HTML markup |
| WHATWG HTML §13.2.6.5 | any other start tag | insert in current namespace | insert_foreign_start_tag | SVG and MathML | HTML markup |
| CSS Selectors L4 §3.9 | invalid list | PR 0 rejection after adding typed names | parse_pseudo | single, negated and list | author sheet and query |
| WHATWG DOM §4.9 | matches and closest steps 1–2 | invalid typed list | DOM handlers | both methods | script |
| WHATWG DOM §1.3 | scope-match steps 1–2 | invalid typed list | querySelector and querySelectorAll | both methods | script |

### Citation check for the program

The webref heading and body lookups on this base resolve the draft anchors in the umbrella to [Selectors 4 §13.3.1 :nth-child() pseudo-class](https://drafts.csswg.org/selectors-4/#the-nth-child-pseudo), [§13.3.2 :nth-last-child() pseudo-class](https://drafts.csswg.org/selectors-4/#the-nth-last-child-pseudo), [§3.9 Invalid Selectors and Error Handling](https://drafts.csswg.org/selectors-4/#invalid), [§15 Calculating a selector’s specificity](https://drafts.csswg.org/selectors-4/#specificity-rules) and [CSS Syntax 3 §6 The An+B microsyntax](https://drafts.csswg.org/css-syntax-3/#anb-microsyntax). The nth functions and microsyntax are dependencies for the later plans. PR 1 checks equivalent endpoint populations without requiring those functions to parse.

## §4. Verification and handoff

At 58b8b69d the CSS selector matching test file is 938 lines, selector matching code 640, the style pseudo tests 412 and the shell event loop 807. Before implementation, recheck touched module sizes and the placement of shell tests. Use a dedicated child test module if adding the fixture would overgrow event_loop.rs. Run the new tests against the unchanged implementation, then run the same filters and `cargo test --all-features -p elidex-css -p elidex-dom-api -p elidex-style -p elidex-shell` on the fixed tree. Include all-target Clippy for these crates. If parser-path assertions live in parser crates, run their all-feature tests and Clippy too. Record the WPT revision and applicable assertions for first-of-type.html, last-of-type.html, only-of-type.html and negated-last-of-type-invalidation.html linked by Selectors 4 §13.4. Report unavailable runner features explicitly and map each affected assertion to a local test. Keep the fixtures for PR 2's endpoint equivalence checks. PM 1783 remains open.
