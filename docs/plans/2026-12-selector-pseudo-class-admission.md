# Reject unsupported pseudo-class names during selector parsing

Standalone PR 0 of [X39](2026-12-selector-indexed-and-typed-children-umbrella.md), PM 1786, `#11-selector-unknown-pseudo-class-accepted`. Base 58b8b69d. This fixes a defect observable with :first-child today. PR 1 can then enable typed endpoints without making invalid rules start matching. PM 1783 remains open for the seven new selectors.

## §1. One vocabulary at the parser boundary

In `crates/css/elidex-css/src/selector/parse.rs`, parse_pseudo accepts any adjacent identifier after the dedicated host and pseudo-element paths. The resulting PseudoClass string reaches the false fallback in match_pseudo_class. A sibling list branch can still win the cascade, and :not() can invert that false into true. Reject unsupported names before building a component or incrementing specificity. A supported pseudo-class on an ineligible subject remains valid and can match false.

Replace the open string payload in `crates/css/elidex-css/src/selector/types.rs` with a closed identifier enum (new) and re-export it with SelectorComponent. Define the spelling-to-variant mapping once. Use decoded CSS identifiers with ASCII case-insensitive comparison. Make matching exhaustive over those variants, including the existing form and state dispatch. Keep dynamic state and form eligibility tests in their existing systems. A flag name alone does not establish support. Migrate the parser tests, direct matcher tests and the link and visited inspections in elidex-style/src/ua.rs in this PR. No free-form constructor, fallback variant, parallel string matcher, VM list or runtime registry.

The baseline inventory comes from match_pseudo_class and match_form_pseudo_class in selector/matching.rs. Pin every spelling in a parser acceptance table and retain its existing matching tests.

| Group | Identifier spellings |
|---|---|
| Structural | root, first-child, last-child, only-child, empty |
| State | hover, focus, active, link, visited |
| Form and editing | disabled, enabled, indeterminate, valid, invalid, checked, required, optional, read-only, read-write |
| Definition | defined |

Keep :host, :host(), :not(), ::slotted(), ::before and ::after on their dedicated paths, including supported single-colon before and after. Exercise each path and an unknown name inside each supported compound argument. Preserve the current shadow-context policy. Bare :not, unsupported functions and misplaced pseudo-elements must not enter the identifier vocabulary. PR 3 owns the grammar and contextual checks for of S. It will call the same identifier parser.

Trace both failure exits. parse_compound_selector uses try_parse and may stop after a valid prefix. parse_functional_inner requires block exhaustion. parse_selector_list must reject an unconsumed suffix or a failed member and propagate failure through parse_selector_from_str and the qualified rule prelude in elidex-css/src/parser.rs. Test failure after a tag and after a valid class, in each list position and inside negation. No prefix-only success, skipped member or partially committed specificity. A discarded stylesheet rule must leave the next rule parseable. Keep @page on its separate grammar.

## §2. Acceptance and impact audit

### Red before the fix

Use a document with a div whose only child is a span with class probe. Run each row independently. Give the span a white fallback, the tested selector a red background and a following valid rule an unrelated property. Use equal or lower specificity for the fallback, for example a preceding universal selector. Verify the parsed rule list as well as the computed values.

| Selector | Base failure or control | Required result |
|---|---|---|
| `span:first-child, :x-unknown` | first member matches | discard entire rule, white |
| `span:first-child:not(:x-unknown)` | negation matches | discard entire rule, white |
| `:x-unknown, span:first-child` | last member matches | discard entire rule, white |
| `span.probe:x-unknown` | accepted but false | discard entire rule, white |
| `span:first-child` | positive after removing the unknown branch or negation | keep rule, red |
| `span:first-child:not(.absent)` | valid negation | keep rule, red |
| `span:first-child:not(.probe)` | valid nonmatch | keep rule, white |

For every invalid row require a SyntaxError DOMException from span.matches, span.closest, document.querySelector and document.querySelectorAll, even on an empty query root. At the base the first two rows return successful matches and a selected span. For each positive row require true, self, the span and a singleton result respectively. For the valid nonmatch expect false, null, null and an empty list. Invoke the matches, closest and querySelector handlers in elidex-dom-api/src/child_node/selectors.rs and document.rs. Test document.rs's standalone query_selector_all directly. Exercise all four through JS, including the direct call to query_selector_all in vm/host/dom_bridge.rs, and verify the exception name and DOMException identity through script in elidex-js. Keep error conversion in the shared bridge. Exercise the connected author rule through initial style resolution in elidex-shell. No mutation signal is needed to reject syntax.

Add mixed-case and escaped spellings of both a supported and an unknown name. Test :first-child() and whitespace after the colon. Check selector lists inside a stylesheet, a standalone rule and the DOM parser. Capture the failing selector, rule count and exception outcome on the parent before changing code. Losing the complete invalid rule and retaining the rule after it are separate assertions.

### All unsupported names and the interval before PR 1

PR 0 applies to every unsupported identifier in an ordinary selector list. Between PR 0 and PR 1, :first-of-type, :last-of-type and :only-of-type are rejected too. The four nth functions remain unsupported until PRs 2 and 3. Probe all seven at the PR 0 head, both alone and beside a matching member. Keep the permanent unknown-name controls independent of these probes. Each later PR changes the corresponding positive probes to supported tests and retains invalid mixed lists.

| Input population at 58b8b69d | Inventory and landing check |
|---|---|
| Core UA_CSS in elidex-style/src/ua.rs | :link, :visited, :disabled and functional :not() are supported. Compare the ordered selector texts and declarations before and after. Retain the grouped disabled and input exclusion rules. |
| LEGACY_UA_CSS in elidex-dom-compat/src/legacy_ua.rs | strike, big and center have no pseudo-class. Compare all three rules. Neither sheet currently needs an unknown identifier to silently fail. |
| Existing tests and harness | A literal scan of parse_sel, parse_list, parse_selector_from_str, parse_stylesheet, matches, closest and querySelector calls found supported spellings, including :not(:host). The :unknown page tests belong to @page. The WPT harness uses parse_selector_from_str and must see parse failure for invalid selectors. |

Repeat the inventory on the implementation base. Locate UA producers with `git grep -n 'Origin::UserAgent' -- crates` and component consumers with `git grep -n 'PseudoClass(' -- crates`. Include generated inputs, multiline CSS and script strings missed by literal scans. In a test-only baseline run record the distinct decoded names reaching the generic false arm of match_pseudo_class, with their originating tests. Run in isolated test processes and exclude the new red fixtures from the existing-test census. Use an injected :x-unknown as a positive logging control and :first-child as a negative control. Also record accepted but unevaluated unknown names at the parser boundary, since short-circuit matching can hide a later list member. Remove instrumentation before committing. For each hit record the sheet or test, original list, observed dependency and corrected assertion or rule. Reject silently dropping supported UA declarations. Route any new UA policy question to its owner before landing.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Selectors L4 §3.5 | [pseudo-class syntax](https://drafts.csswg.org/selectors-4/#pseudo-classes) | identifier or function | parse_pseudo | supported names, case, escapes, adjacency | CSS and DOM text |
| CSS Selectors L4 §3.9 | [invalid selectors](https://drafts.csswg.org/selectors-4/#invalid) | unsupported name invalidates list | parse_selector_list | single, member, nested | author and UA sheets |
| CSS Selectors L4 §17.1 | [parse steps 1–3](https://drafts.csswg.org/selectors-4/#parse-selector) | list or failure | parse_selector_from_str | valid match, nonmatch, invalid | query strings |
| WHATWG DOM §4.9 | [matches](https://dom.spec.whatwg.org/#dom-element-matches) and [closest](https://dom.spec.whatwg.org/#dom-element-closest) steps 1–2 | failure throws | Matches and Closest | both methods | script |
| WHATWG DOM §4.2.6 | [ParentNode queries](https://dom.spec.whatwg.org/#dom-parentnode-queryselector) | scope-match before returning | QuerySelector handler and query_selector_all function | first and all | script |
| WHATWG DOM §1.3 | [scope-match steps 1–2](https://dom.spec.whatwg.org/#scope-match-a-selectors-string) | failure throws | shared query parser | populated and empty root | script |

## §4. Verification

Record failing tests and the input inventory before the implementation. Rerun the same filters and all-feature tests and all-target Clippy for elidex-css, elidex-style, elidex-dom-compat, elidex-dom-api, elidex-js, elidex-shell and elidex-wpt. Recount touched modules before edits and apply the repository split rule. Record supported invalid-selector WPT cases and any runner gaps alongside the direct public tests. Recheck the next plan on the landed PR 0 base. The typed endpoint tests will then start with a parse failure for the new names.
