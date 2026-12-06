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

Put the capped traversal in the shared parsing layer of `elidex-css`, an
existing dependency of `elidex-css-anim`. Scan component values with
cssparser's comma delimiter, draining each bounded segment and passing its
complete source slice to the caller. Quoted strings, comments, escapes and
nested functions retain their internal commas. Yield empty segments, including
the final segment after a separator. Accept a caller-supplied item cap and
stop before scanning or allocating the remainder once the cap is reached.
The media and page parsers already use cssparser's token boundaries.

Replace the character scan in `crates/css/elidex-css-anim/src/resolve.rs`.
Route every string-list caller of `split_comma_list` through the shared
traversal: timing functions, animation names, transition properties, iteration
counts, and the direction, fill-mode and play-state keyword lists. Each
caller owns conversion, accepted value variants, recovery and the 1024-item
cap. Typed time lists continue through `resolve_times`.

**Identifier storage and lookup.** The name and property parsers obtain
decoded identifiers. A decoded opening parenthesis written verbatim can
turn the next outer comma into part of a function on re-tokenization.
Use cssparser's CSSOM identifier serializer on each decoded name or property
*before* joining items with comma-space into RawTokens. Use one list writer
for both longhands, the transition shorthand in parse.rs, and the animation
shorthand's `extract_animation_lists` in lib.rs. Preserve the existing
property normalization, animation-name case and keyword handling.

After shared traversal, parse the original bounded slice as one complete CSS
identifier and use its decoded value for keyframe lookup or transition-property
matching. Let the parser consume surrounding CSS whitespace so escaped
trailing spaces survive. For malformed internal items retain the caller's
existing trimmed-slice conversion and defaults. Preserve the String, RawTokens
and Keyword inputs these two resolvers currently accept.

| Boundary | Responsibility | Observable check |
|---|---|---|
| Longhand/shorthand declaration → stored value | Existing declaration parsers validate and serialize authored functions. | Exercise each property spelling through parse and resolve. |
| Stored string/raw tokens → typed list | Preserve order, parser nesting and the resolver's per-item default for an unparseable item. Preserve its existing prefix acceptance inside a malformed internal item. | A bad middle entry retains one position. Empty input, trailing comma and non-string input retain the existing default behavior. |
| Typed list → style and sampling | Existing animation and transition consumers index the resolved list. Keyframe-local easing already has its own typed path. | Check list lengths and entries directly, then sample element-authored easing with no keyframe override. |

The bounded traversal must consume the whole segment to satisfy cssparser's
exhaustion check. On its complete slice the timing resolver calls the existing
`parse_timing_function` and keeps a valid prefix or defaults a failed item.
Authored declarations still require a valid whole list. Substitution and
consumer list matching below are verification targets. Their existing
implementations own cascade invalidity and used-value selection.

**Follow-up (PM 1634).** A character-split audit on the base finds
`crates/css/elidex-style/src/resolve/font.rs` splits direct raw font-family
input `"A,B", serif` inside the quoted family. L1 owns the registered slot
#11-css-font-family-raw-comma-boundary as its next task after this shared
traversal lands. Verify stylesheet reachability in that follow-up.
The legacy HTML font face attribute has its own input grammar. Repeat the CSS
list-input audit on the implementation diff and report additional contracts
separately. Weighted and integer interpolation remain in their existing slots.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS SYNTAX 3 §5.4.10 Parse a comma-separated list of component values | Divide list at outer comma | First, subsequent and last item | shared CSS traversal → all string-list resolvers | ✓ | yes |
| CSS SYNTAX 3 §5.5.10 Consume a function | Consume function contents | Nested comma stays in arguments | parse_timing_function | ✓ | yes |
| CSS ANIMATIONS 1 §4.3 The animation-timing-function property | Read easing list | Keyword and functional entries | parse_timing_function_list → resolver | ✓ | yes |
| CSS ANIMATIONS 1 §4.9 The animation shorthand property | Expand each single animation | Easing in shorthand | animation shorthand → same resolver | ✓ | yes |
| CSS TRANSITIONS 1 §2.3 The transition-timing-function Property | Read easing list | Keyword and functional entries | parse_timing_function_list → resolver | ✓ | yes |
| CSS TRANSITIONS 1 §2.5 The transition Shorthand Property | Expand each single transition | Easing in shorthand | transition shorthand → same resolver | ✓ | yes |
| CSS EASING 1 §2.2 Cubic Bézier easing functions | Parse control points | Four arguments in a single item | parse_timing_function | ✓ | yes |
| CSS EASING 1 §2.3 Step easing functions | Parse count and optional position | Explicit position, omitted position, keyword aliases | parse_timing_function | ✓ | yes |
| CSS VALUES 4 §2.3 Component Value Multipliers | Comma multiplier | Outer repetition of complete items | shared CSS traversal | ✓ | yes |
| CSS VARIABLES 1 §3 Using Cascading Variables | Substitute winning declaration | Valid value, fallback, invalid computed list | registered style walk | ✓ | yes |
| CSS ANIMATIONS 1 §4 Declaring Animations | Match lists to animation names | Repeat shorter easing list or omit excess used entries | animation_spec | ✓ | yes |
| CSS TRANSITIONS 1 §2 Transitions | Match lists to transition properties | Repeat shorter easing list or omit excess used entries | transition detection | ✓ | yes |
| CSSOM §2.1 Common Serializing Idioms | Serialize an identifier | Escape punctuation within each stored list member | name/property longhand and shorthand writers | ✓ | yes |
| CSS SYNTAX 3 §4.3.7 Consume an escaped code point | Decode identifier token | Escaped opening parenthesis, comma or space | name/property resolver | ✓ | yes |
| CSS ANIMATIONS 1 §4.1 The animation-name property | Identify keyframes | Preserve decoded name and following member | animation name resolution | ✓ | yes |
| CSS TRANSITIONS 1 §2.1 The transition-property Property | Retain property indices | Unrecognized property precedes opacity | transition property resolution and detection | ✓ | yes |

**Breadth**: K=7, M=16. The breadth default recommends splitting. PM's
disposition keeps the shared boundary and all its resolver callers in one
PR so they switch together. The additional cascade and matching rows exercise
existing consumers. CSS Values 4 Appendix A (Coordinating List-Valued
Properties) distinguishes their computed lists from their used values.
The identifier writers and readers must switch together to preserve boundaries
through storage. The writer follows [CSSOM identifier serialization](https://drafts.csswg.org/cssom/#serialize-an-identifier).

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
   fill tests. Run the shared CSS, css-anim, style and shell crate tests with all features and
   four jobs, formatting and targeted Clippy. Submit the implementation head
   for independent review before the scheduled workspace CI.

**Resolver compatibility.** Pin internal `linear junk, steps(2, start)` to
Linear and Steps(2, JumpStart). For `linear, unknown(a,b), step-end` expect
three positions with Ease in the middle. Empty input yields one Ease;
`linear,` yields Linear then Ease. Unsupported `linear(0, 1), step-end`
yields Ease then Steps(1, JumpEnd). Test the shared scanner with quoted,
escaped, comment and nested commas. For each migrated scalar grammar assert
the prior conversions on a plain list and that a nested comma consumes only
one item position, including for a malformed count or keyword.

**Authored identifier round trips.** Pass each pair below through the registered
stylesheet parser, stored longhands and style resolution. Inspect the stored
RawTokens as CSS tokens (identifier, separator, identifier) and assert the
decoded entries in AnimStyle. A scanner-only test misses the producer failure.

| Longhand | Equivalent shorthand | Expected decoded list |
|---|---|---|
| `animation-name: a\(, b` | `animation: 1s a\(, 2s b` | `["a(", "b"]` |
| `transition-property: x\(, opacity` | `transition: x\( 1s, opacity 2s` | `["x(", "opacity"]` |
| `animation-name: a\,b, c` | `animation: 1s a\,b, 2s c` | `["a,b", "c"]` |
| `transition-property: x\,y, opacity` | `transition: x\,y 1s, opacity 2s` | `["x,y", "opacity"]` |

For the transition longhands set durations to 1s, 2s. Change opacity and
assert that the detected transition uses the second duration (2s) for both
spellings. Keep the unknown first property in the computed list. Add a
trailing escaped space case to check decoding precedes any lossy trimming.

**Registered style walk.** Parse a stylesheet with
`--curves: steps(2, jump-start), linear` and use `var(--curves)` in an
element timing longhand. In the other timing longhand use
`var(--missing, cubic-bezier(0.25, 0, 0.75, 0), linear)`. Inspect both
ordered typed lists on the element's AnimStyle. With an earlier valid
`linear` declaration, a later literal list containing a bad middle item
leaves Linear as the winner. In a separate case, a winning var() that
substitutes that same invalid list yields the initial Ease for the
non-inherited timing property. Exercise both cases for both longhands.

**Unequal lists at use time.** Resolve independent longhands in both
families with A = steps(2, jump-start) and B = linear. For three distinct
animation names or three distinct changed transition properties, observe
A, B, A in the generated specs or detected transitions. With one name or
property and two easings, observe one consumer using A and verify the
computed list still contains both A and B. Keep the equal-length shorthand
test for expansion. Compare typed entries exactly; for samples use PM 1626's
per-step binary64 reference and PM 1623's final binary32 allowance of one ulp.
