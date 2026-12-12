# Child-indexed and typed selectors on the ECS tree

L1 · PM 1783 · `#11-selector-indexed-and-typed-children` · planning base 58b8b69d (#990)

## §1. Purpose and order

The same element must give the same structural answer to a synchronous DOM query and the next style pass over the same tree. This tests whether ordinary ECS links and document versions suffice as sibling membership and selector inputs. It extends the supported CSS surface before B1 and M4-13 without changing either milestone's exit criteria. The implementation stays in the engine-independent selector layer, in line with [DOM and CSSOM §12.1.3](../design/ja/12-dom-cssom.md). No VM-specific selector state or compatibility path is needed.

At the base, `crates/css/elidex-css/src/selector/parse.rs` accepts identifier pseudo-classes generically. The three typed names below reach the false fallback in `matching.rs`. The functional dispatch in parse_pseudo admits :not() and :host() but none of the four indexed functions. #990 delivered the untyped first, last and only predicates, including detached elements. Keep them as positive controls throughout.

**Erratum (PM 1786, dependency-order.md v51, X39).** The 80c897e4 structure placed shared pseudo-class identifier admission in PR 3. At 14c3510e the plan review showed that enabling :only-of-type first would activate invalid lists and negations. Move only that shared check into [standalone PR 0](2026-12-selector-pseudo-class-admission.md) before PR 1. It applies to all unsupported names. Keep of S grammar, recursion and context checks in PR 3. No other implementation boundary changes.

Land **0 → 1 → 2 → 3**. Each row owns a separate per-PR plan, reviewed at its implementation base before code, and a separately reviewed implementation. The umbrella establishes the boundaries. Record the failing public tests on each parent before applying its fix and run the same tests on the proposed head.

| PR | Surface and invariant | What the next PR consumes |
|---|---|---|
| 0 | Reject unsupported identifier pseudo-classes at parse time. Inventory UA and test inputs relying on silent false. | One supported-name vocabulary shared by all ordinary selector entry points. |
| 1 | :first-of-type, :last-of-type, :only-of-type. Define the same-type population and directional sibling search. | A single element-only traversal with a same-type predicate and first-match stopping. |
| 2 | :nth-of-type() and :nth-last-of-type(). Add An+B parsing and one-based arithmetic over that population. | One parsed formula and directional index calculation shared by both functional families. |
| 3 | :nth-child() and :nth-last-child(), including optional of S. Filter before counting and carry the list's specificity into cascade. | Complete the seven selectors and close PM 1783 after the cross-reader tests pass. |

The cut separates name admission, element identity, arithmetic and selection by another selector. Splitting forward from reverse would duplicate each invariant. Shipping an unfiltered nth-child first would leave two admission rules for one grammar. PR 1 does useful matching without anticipating an unused formula API. PR 2 extends its walk and keeps the cheap endpoint cases. PR 3 adds the selector-list input to the same walk.

## §2. Ownership and reevaluation

**Membership.** Use EcsDom's is_element, prev_element_sibling and next_element_sibling in the physical tree. Check the subject first. A parentless element still participates, a non-element never does. A Document, DocumentFragment or ShadowRoot parent changes no counting rule. Do not follow the host link or substitute flattened slot assignments, generated content or layout boxes. For typed matching compare the namespace and local name of each element with the subject. At this base inspect namespace_of and TagType, including the foreign-element constructor in elidex-ecs/src/dom/mod.rs. Use the actual local name, excluding any prefix. Require a same-local-name, different-namespace fixture and a case-sensitive foreign-name fixture. If the representation loses a required distinction, bring that concrete producer gap to the DOM owner before implementation. No tag-only approximation.

**One read path.** Keep the parsed expression and specificity on the selector. Read sibling links on demand. An endpoint asks whether any qualifying sibling precedes or follows the subject. A positional test starts at one and counts qualifying predecessors, or successors in reverse. Never truncate wide sibling lists at an ancestor-depth limit. Reuse #990's element checks for the unfiltered case and share traversal between typed endpoints and positions. Record the cost on a wide list and a nested filter in the per-PR plans. Avoid allocating a sibling vector per subject. A persistent position table would require invalidation for moves, namespace changes and arbitrary filter dependencies. Add no registry, match cache, version counter or mutation observer for these seven selectors.

**Immediate reads.** Element.matches and closest in `crates/dom/elidex-dom-api/src/child_node/selectors.rs` and the query readers in `crates/dom/elidex-dom-api/src/document.rs` use the common selector entry. Exercise the matches, closest and querySelector handlers through ScriptSession. Test the standalone query_selector_all function directly and exercise querySelectorAll through JS via vm/host/dom_bridge.rs. After each mutation read the same node before a rendering opportunity. A fresh query must see the change. Keep a previous static query result unchanged. Do not install a second algorithm in the VM.

**Style reads.** Reuse the path that already reevaluates :first-child. At 58b8b69d tree edits and attribute writes advance ancestor versions through advance_descendants_version in elidex-ecs/src/dom/mod.rs. The shell's content/event_loop.rs compares the document's inclusive_descendants_version with last_render_dom_version and requests rendering. The re_render and resolve_with_mode path in elidex-shell/src/lib.rs reaches resolve_styles_with_compat in elidex-style/src/lib.rs. Its walk_tree visits the current tree. The cascade in elidex-style/src/cascade/mod.rs calls matches_in_context. This is a fresh style walk, with no per-selector subscription. Use the existing render signal for stateful selectors too. Check the actual scheduling path for each mutation in the child plan. If a supported input fails to schedule a pass, repair the shared signal with its owner before landing that reader.

PRs 1–3 must each exercise a connected shell document through the ordinary turn, without forcing a restyle or setting a dirty flag in the test. Use a non-inherited property such as background-color with distinct fallback and matching values. Check the original subject and both affected neighbors after insertion, removal and a move between parents. Compare the immediate DOM result with the computed result after the turn. Include an unchanged control and an existing :first-child rule on the same edits. A direct selector test or a manually invoked style walk alone cannot establish reevaluation.

## §3. Red tests and landing conditions

### PR 0 · Identifier admission

A span that is its parent's first element matches the valid branch of `span:first-child, :x-unknown` and the negation in `span:first-child:not(:x-unknown)` at the base. Both must lose the complete rule and raise SyntaxError on matches and querySelector. Removing the unknown branch or negation restores valid matches. PR 0 checks UA sheets and test inputs across all unsupported names. The seven new selectors are rejected until their respective slices land.

### PR 1 · Typed endpoints

With element children `a:span, b:em, c:span` (letters denote IDs), expect first-of-type on a and b, last-of-type on b and c, only-of-type on b. After PR 0 the typed names fail to parse. Admit all three with matching in the same change. Repeat the invalid list and negation controls above with span:only-of-type on a sole span. Interleave text and comments. Remove a and require c to gain first and only immediately. The detached a matches all three. Reattach it after c and check both directions. Repeat under a fragment and shadow root, with a light child on the host as an outside control. Type identity must separate HTML and SVG elements with the same local name. For the connected fixture verify that moving a changes the background on c. Check a single pseudo-class specificity for each endpoint, including only-of-type.

### PR 2 · Typed positions

Use the same mixed list. Expect `span:nth-of-type(2)` and `span:nth-last-of-type(1)` to select c, and `span:nth-last-of-type(2)` to select a. These valid functions fail to parse at the parent. Prepending another span moves the second position to a. Prepending an em leaves it there. Check the reverse move at the tail. For a singleton, both directions match 1 and neither matches 2.

Use cssparser 0.37's parse_nth and require exhaustion of the typed argument. Verify odd, even, 0n+2, -n+2, 2n-1, zero and negative constants against explicit ordered IDs. Check signs, whitespace, malformed tails and rejected `of S` on both typed functions. Derive membership with nonnegative n, using widened signed arithmetic before subtraction or negation. Include minimum signed coefficients, large offsets and a list beyond 10,000 children. Never iterate to a coefficient's magnitude. Cross-check the endpoints against position 1 in either direction and their conjunction. Each function contributes one pseudo-class to specificity.

### PR 3 · Child positions and filtered lists

Start with siblings `a.hit, b, c.hit, d.hit`. The parent rejects these functions. Require `:nth-child(2)` → b, `:nth-child(2 of .hit)` → c, `.hit:nth-child(2)` → no match and `:nth-last-child(2 of .hit)` → c. Make b a hit without touching any links. The forward result becomes b and the reverse result stays c. Remove the class from d and the reverse result becomes b. Test the subject failing its own filter, a sibling satisfying two list branches counted once, and a complex branch such as `.group > .hit` whose ancestor class changes. Check all these through both read paths. Include a detached singleton, unfiltered endpoint equivalence, and reverse-direction parity with PR 2's formula cases.

Parse the optional list as a nonempty complex real selector list using the existing selector parser, including nested functions and commas at their proper depth. Require full input consumption. Reject dangling of, empty members, pseudo-elements, unknown pseudo-classes and malformed formulas, including one invalid member alongside a valid one. Pin invalid DOM query errors and stylesheet rule rejection. Reuse PR 0's shared identifier admission within of S. PR 3 owns the list grammar and recursive checks for contextual restrictions. Audit has_shadow_pseudo, has_host and has_slotted so a nested list cannot bypass the existing DOM policy or change the outer subject's scope. Pass the current matching context to each branch. Track nesting and work limits in the child plan, with a valid nested case and a defined failure boundary. Do not broaden unrelated selector support.

Reset the original four siblings and add the class target to c. Add the largest argument specificity once, even if another branch matches. For `:nth-child(2 of .hit, #absent)` expect (1,1,0) and a win over a later `.hit.target` rule on c before the edits. Drop the ID branch and require a tie resolved by source order. Repeat for nth-last-child. Exercise selector readback and reparsing through existing stylesheet readers wherever they expose this grammar.

## §4. Crossings, dependencies and evidence

| Crossing | Owner and required evidence |
|---|---|
| Identifier admission × list validity | PR 0 rejects unknown names with :first-child. PR 1 repeats both cases with :only-of-type. PR 3 repeats them inside of S. |
| Type identity × live membership | PR 1 moves a same-type sibling across a different type and checks CSS and DOM. PR 2 repeats with forward and reverse positions. |
| Grammar × specificity | PR 2 checks typed formulas and trailing input. PR 3 checks list maxima, invalid members and competing declarations. |
| Filter × mutation × order | PR 3 changes class membership and ancestor state without moving the subject, then moves a qualifying sibling between parents. Record both parents' results. |
| Tree scope × dispatch | PR 1 covers non-element parents. PR 3 checks nested selectors in DOM and stylesheet contexts, keeping shadow and light populations separate. |

Dependency-order.md v51 places X39 after #990 in the order PR 0 → PR 1 → PR 2 → PR 3. PR 1 also unblocks L2's document rule `details > summary:first-of-type { display: list-item }` (PM 1785, `#11-ua-details-summary-first-of-type-display`, [UA rule context](2026-11-list-counter-ua-rule-and-hints.md)). The declaration and marker behavior retain their owners.

There is no ordering edge with X38 V. Only the existing selector inside PR 3's of S reads attributes. The later change must recheck that reader on its new base. X10 retains tree-root and shadow admission policy. No unlanded MQ conversion or X35 task delivery is needed. A future incremental style walk must preserve the sibling and filter dependencies tested here.

Each child records the exact base, public red and green commands, affected crate tests, shell turn evidence, supported WPT assertions and any runner gaps. Recount the touched modules before each slice and split cohesive over-limit files separately. Reuse the prior slice's fixtures through the last landing. Keep PM 1783 open until all seven have production readers and the final matrix passes.

## §5. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Selectors L4 §13 Tree-Structural pseudo-classes | [count elements](https://drafts.csswg.org/selectors-4/#structural-pseudos) | PRs 1–3, parentless and non-element parents | match_simple | element and non-element | DOM tree |
| CSS Selectors L4 §13.3 Child-indexed Pseudo-classes | [inclusive siblings](https://drafts.csswg.org/selectors-4/#child-index) | PR 3, unfiltered endpoints as controls | matches_in_context | first, last, only and both directions | DOM order |
| CSS Selectors L4 §13.4 Typed Child-indexed Pseudo-classes | [same type](https://drafts.csswg.org/selectors-4/#typed-child-index) | PRs 1–2, namespace and local name | match_simple | three endpoints and both directions | element names |
| CSS SYNTAX 3 §6 The An+B microsyntax | [parse and evaluate](https://drafts.csswg.org/css-syntax-3/#anb-microsyntax) | PRs 2–3, n ≥ 0 | parse_pseudo | both signs, zero, odd, even | CSS and DOM selector text |
| CSS Selectors L4 §13.3.1 | [filter before counting](https://drafts.csswg.org/selectors-4/#the-nth-child-pseudo) | PR 3, forward | matches_in_context | omitted, single and multiple branches | sibling and ancestor changes |
| CSS Selectors L4 §13.3.2 | [filter from the end](https://drafts.csswg.org/selectors-4/#the-nth-last-child-pseudo) | PR 3, reverse | matches_in_context | same list cases | sibling and ancestor changes |
| CSS Selectors L4 §3.9 Invalid Selectors and Error Handling | [reject invalid lists](https://drafts.csswg.org/selectors-4/#invalid) | PR 0 unknown names, PR 1 regression, PRs 2–3 bad arguments | parse_selector_list | invalid member and trailing input | CSS and DOM selector text |
| CSS Selectors L4 §15 Calculating a selector’s specificity | [count pseudo-class and argument maximum](https://drafts.csswg.org/selectors-4/#specificity-rules) | PRs 1–3, with and without filter | parse_pseudo and cascade | matching and nonmatching maximum | competing rules |
