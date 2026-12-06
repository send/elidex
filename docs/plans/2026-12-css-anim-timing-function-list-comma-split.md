# Preserve function arguments in element timing-function lists

**Slot**: #11-css-anim-timing-function-list-comma-split (PM 1628). Base: #912, `7cb23a52`.

## §1. Failure and acceptance criterion

For an element animating opacity from 0 to 1 over one second, authored
`steps(2, jump-start)` must produce 0.5 at 250 ms. The property parser
recognizes the function, but the resolver splits its serialized form at the
argument comma. The first fragment parses as steps with the default end
position and the second contributes a spurious list entry. A four-argument
cubic suffers the same loss of list boundaries. With multiple animations or
transitions, a spurious entry can also change which easing the next item uses.

The completion criterion is an ordered typed list with one entry per outer
list item, plus the expected sampled opacity through the production style
pipeline. #912 supplies the separate keyframe-local and fill-phase controls.

## §2. Implementation boundary

In `crates/css/elidex-css-anim/src/resolve.rs`, change
`resolve_timing_function_list` to read either string-bearing input with one
cssparser parser. Bound each item at the next top-level comma using the
parser's delimiter API. Within that boundary reuse `parse_timing_function`
from `crates/css/elidex-css-anim/src/parse.rs`, which already consumes each
function's nested argument block. Consume the outer separator before moving
to the next item. Stop at the existing 1024-item cap, counting complete
items. Avoid allocating a vector proportional to an over-limit input.

| Boundary | Responsibility | Observable check |
|---|---|---|
| Longhand/shorthand declaration → stored value | Existing declaration parsers validate and serialize authored functions. | Exercise each property spelling through parse and resolve. |
| Stored string/raw tokens → typed list | Preserve order, parser nesting and the resolver's per-item default for an unparseable item. Preserve its existing prefix acceptance inside a malformed internal item. | A bad middle entry retains one position. Empty input, trailing comma and non-string input retain the existing default behavior. |
| Typed list → style and sampling | Existing animation and transition consumers index the resolved list. Keyframe-local easing already has its own typed path. | Check list lengths and entries directly, then sample element-authored easing with no keyframe override. |

Keep the ordinary scalar list splitter for its other callers. The declaration
parser's fail-on-error list helper and the resolver's recover-per-item behavior
serve different callers. Share the single-function grammar. This PR needs no
storage migration, changes to easing arithmetic, fill handling, or changes to
the deferred weighted and integer interpolation slots.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS SYNTAX 3 §5.4.10 Parse a comma-separated list of component values | Divide list at outer comma | First, subsequent and last item | resolve_timing_function_list | ✓ | yes |
| CSS SYNTAX 3 §5.5.10 Consume a function | Consume function contents | Nested comma stays in arguments | parse_timing_function | ✓ | yes |
| CSS ANIMATIONS 1 §4.3 The animation-timing-function property | Read easing list | Keyword and functional entries | parse_timing_function_list → resolver | ✓ | yes |
| CSS ANIMATIONS 1 §4.9 The animation shorthand property | Expand each single animation | Easing in shorthand | animation shorthand → same resolver | ✓ | yes |
| CSS TRANSITIONS 1 §2.3 The transition-timing-function Property | Read easing list | Keyword and functional entries | parse_timing_function_list → resolver | ✓ | yes |
| CSS TRANSITIONS 1 §2.5 The transition Shorthand Property | Expand each single transition | Easing in shorthand | transition shorthand → same resolver | ✓ | yes |
| CSS EASING 1 §2.2 Cubic Bézier easing functions | Parse control points | Four arguments in a single item | parse_timing_function | ✓ | yes |
| CSS EASING 1 §2.3 Step easing functions | Parse count and optional position | Explicit position, omitted position, keyword aliases | parse_timing_function | ✓ | yes |

**Breadth**: K=4, M=8 (verified 2026-12-06 with webref coverage-map).
**Split decision**: One PR. Both property families converge on the same
resolver. Syntax supplies the boundary and Easing supplies the item grammar;
the only production change is their composition at that resolver.

### §3.1 User-input touch audit

Stylesheet and inline declarations can supply arbitrarily many items, function
arguments, comments and whitespace. Count outer items only. Exercise both
stored string representations. The existing declaration grammar continues to
own invalid authored values; resolver recovery tests use internal values
directly so they do not imply acceptance of invalid CSS declarations.

## §4. Regression and verification

1. On the base, demonstrate the wrong typed list and element sample. Round-trip
   animation and transition longhands and shorthands. Use a mixed list of
   `steps(2, jump-start)`, `cubic-bezier(0.25, 0, 0.75, 0)` and `linear`;
   assert length, order, step position and all four control points. For
   shorthand, pair each easing with a distinct name/property and verify its index.
2. Directly test both resolver input forms, whitespace and comment commas,
   keyword-only and single-function inputs, omitted step position, invalid
   middle item between valid neighbors, empty/trailing items and the 1024/1025
   boundary with a functional item in the last retained position.
3. Extend the shell animation frame tests with an element-authored steps case.
   With one second of delay and backwards fill, expect 0 at 500 ms, then 0.5
   at 1000 ms and 1250 ms. Leave the starting keyframe free of easing. Check
   a transition of opacity from 0 to 1 with the cubic above: at 500 ms into
   a one-second transition the parameter is exactly 1/2 and opacity is 1/8.
   Establish the initial style, trigger the change, and advance from the actual
   transition start. These values distinguish the intended functions from the
   base's fallbacks.
4. After implementing, repeat the red probes and #912's keyframe-local and
   fill tests. Run the css-anim and shell crate tests with all features and
   four jobs, formatting and targeted Clippy. Submit the implementation head
   for independent review before the scheduled workspace CI.
