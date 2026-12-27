# Computed background URLs from linked sheets (B3 PR 1)

Draft, 2026-12-26. Base `aa9f4e6a1`. Implements the sheet-location part of
[Document images §§4 and 7](2026-12-document-images.md). The invalidation
contract for document base changes is still open (U3). No image request is
issued by this change.

## §0. Sheet location and screen reuse

Keep the existing CSSOM read path and eligibility checks. After the normal
screen update or a geometry read that updates layout, a held declaration
serializes the published computed value for background-image and background.
This change adds no synchronous style update on a property read.

**One reuse decision.** Extend `screen.rs::Inputs.links` from the projection
(version, source Arc identity) to (version, source Arc identity, final href by
value), still indexed by full owner entity. Read the same projection at entry,
finish and reuse. Keep the existing count and owner tests. A replacement can
preserve the version and source allocation but change only the final location.
It must miss. An equal href in a new allocation must compare equal. Store
the captured string once per snapshot and compare the live borrowed string
on the hit path. Allow the snapshot projection to compare by reference for
this row so an unchanged screen check need not allocate one string per link.
Keep source identity checks for same-version source replacements.

The location belongs to style inputs. The document's normal update reason
still schedules screen work. The only production loader attachment at this
base occurs before publication. A synthetic raw replacement in the test calls
the update explicitly. A future dynamic link publisher must also
schedule the owning document's update. Do not manufacture a DOM mutation
when updating the derived sheet cache.

## §1. Data and ownership

| Fact | Owner and lifetime | Producer and readers |
|---|---|---|
| External sheet location | LinkStylesheet.href, attached to the link | `elidex-navigation/src/loader.rs::publish_document` already records the final sheet URL. Read it from the same owner as the text, never from the author's href attribute |
| Cached cascade input | CollectedStylesheet on the owner in `elidex-dom-api/src/cssom_collect.rs` | Include the raw location in this cache stamp with version, source identity and registry. Keep the same collection order and non-instrumented cache write |
| Location during matching | Optional parsed location on `elidex_css::Stylesheet` (NEW field, absent by default) | Attach on collection, before publishing the parsed Arc. A stylesheet clone keeps it. Ordinary parsing and embedded sheets start without it |
| Candidate context | A borrowed location and optional static image cell on CascadeEntry | Transfer it with the grammar registry from the matching sheet. Keep it out of CascadePriority, equality of declarations and specified text |
| Computed result | ComputedStyle background lists | Resolve the winning URL tokens once. Store the resulting strings in the existing BackgroundImage representation. The resolved-value and paint readers consume the same list |

Use the workspace URL parser. Store an optional shared parsed URL on the
stylesheet so declaration matching borrows it without repeated parsing or
reference-count traffic. Add the direct workspace dependency where its type
is named in elidex-css and elidex-style. The parser receives no DOM reference.
Audit the constructors of Stylesheet, CascadeEntry and the collection stamp
including test fixtures. Use a missing location for unattached parser input.
A malformed attached location must not silently switch to the document base.

On this base, the `parse_prelude` method of RuleListParser in `elidex-css/src/parser.rs` rejects `@import`, so there are no imported sheets to handle.

### §1.1 Collection, invalidation and specified values

1. In `collect_with_registry`, project the link's location and source together
   while borrowing the component. A hit requires both the existing source check
   and equal location. Keep the parsed Arc on a hit. A location-only miss can
   reparse once using the normal registry-aware parse function. Set location on
   the fresh result before sharing it. If a callback returns an already shared
   parse, use copy-on-write to avoid changing another owner's context. Repeated
   reads of an unchanged sheet must not clone its rules.
2. `pipeline.rs` initial preparation, the `begin` method of Screen, and the print sheet
   collection use `screen_sheets`. Preserve the metadata through
   `screen_cascade` and the print clone. No second URL lookup by flattened
   sheet index. The sheet index used for priority is local to a cascade scope.
3. Keep the CSSOM rule cache in `cssom_sheet.rs` keyed by its existing source
   and version. A location-only replacement need not discard a rule wrapper
   when its source identity is unchanged. A declaration edit changes the
   owner's source version and the next collection uses the live location.
   Do not rewrite link source, CSS rules, inline style, variable tokens or
   declaration serialization. The dependency on location belongs to the
   collected cascade input, not to the specified rule text.

Each collected location owns a sparse set of lazy cells for declarations
containing static background URLs. The key combines a style rule ID or a
physical page and optional margin box index with the declaration position.
Count page rules before media filtering. Rebuild this state on reattachment
or structural edits, including on both sides of a detached group. A clone
of an unchanged sheet can share the cells.

### §1.2 Winner and computation

In `elidex-style/src/cascade/mod.rs`, pass the sheet context through
`push_block` for ordinary and pseudo matches, contextual matches and
`push_page_block`. Inline declarations, presentational hints and synthetic
defaults have no linked-sheet location. Keep a scope's own sheet context
for shadow and slotted rules. A rule with no location must never borrow the
adjacent document sheet's base. No new shadow sheet discovery is required.

`resolve/var_resolution/mod.rs::resolve_in_context` already retains the winning
CascadeEntry beside a borrowed or owned CssValue in its ordinary map.
After all candidates compete, before the `ordinary` method of Resolved drops their source
information, normalize just the winning background-image value in this
temporary map. A static declaration initializes its cell on the first win.
Store the changed value only when serialization differs. An unchanged
result reuses the original declaration. Substituted values depend on the
element and are resolved after replay without using a static cell. Keep
this step shared by the ordinary walk, pseudo generation and page consumers.
[CSS Values 5 Appendix A](https://drafts.csswg.org/css-values-5/#substitution-in-shorthands)
requires reparsing the shorthand after substitution. Its expansion gives each expanded member the consuming
candidate's context. Do not use the custom property's defining sheet.
Invalid substitution keeps the existing unset result. A losing declaration
does not supply the URL base or perform work.

For each direct URL member of the value or its layer list, run §4. Do not
descend into unrelated function arguments. Preserve none, gradients, layer
order, list length and CSS-wide keywords. In particular, leave inherit to
`resolve_background_lists`, which takes the parent's computed list.
`elidex-css-background/src/resolve.rs::resolve_bg_image` continues to consume
the resulting URL. No URL joining during painting or serialization.
Neither list-style-image nor content is in scope.

## §2. Invariants and intersections

| Pair | Required result | Cell |
|---|---|---|
| Source identity × location | Equal text and version at a different final URL change computed style. Unchanged reads hit | L1, L2 |
| Declaration × substitution | The declaration receiving substituted tokens determines the URL. Specified text survives | V1, V2 |
| Cascade × scope | Priority remains unchanged. No adjacent sheet or losing layer supplies provenance | V2, V3 |
| Inheritance × location | A child does not rebase an inherited list | V4 |
| CSSOM × eligibility | Warm reads add no pass. Disconnected declarations are empty | S2 |
| Resolution failure × serialization | Failure is local to one layer. Local and empty references preserve their special form | U4 |
| Derived state × lifecycle | A cached parse or reused owner never lends location to another owner | L2, L3 |

## §3. Spec coverage map

These five modules describe one value from its declaration to its first
observable read after publication. Shipping the location without the reuse check would leave
a stale value on a cache hit. Keep both in this slice. U3 and all image work
remain separate. The section names below are from webref.

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Values 4 §4.5.4 | url-processing, base 1–5 and resolution 1–2 | Parent rule and linked sheet location | §1, §4 | Partial, U3 open | yes |
| CSS Values 4 §4.5.1 and §4.5.1.1 | relative-urls and local-urls | Relative, absolute, unresolved and fragment | §4 | Supported URL syntax | yes |
| CSS Values 4 §4.5.2 | url-empty | Empty URL | §4 | url() | yes |
| CSS Variables 1 §2.1 | syntax | Use-site base across sheets | §1.2 | URL tokens | yes |
| CSS Variables 1 §3 | using-variables | Substitution and fallback | §1.2 | Existing replay | yes |
| CSS Cascade 5 §4.4 | computed | Inheritance of computed URLs | §1.2 | Background images | yes |
| CSS Backgrounds 3 §2.3 | background-image | List members | §1.2 | Supported images | yes |
| CSSOM §7.2 | getComputedStyle step 5 | Live declaration and target eligibility | §0 | Existing targets | yes |
| CSSOM §9 | resolved-values | Default computed result | §0 | Background and background-image | yes |

### §3.1 User-input touch audit

CSS strings and variable substitution are author-controlled. Resolve token values
already admitted by the property grammar. Never concatenate serialized CSS and
parse it as a declaration to compute a URL. Use the existing CSS string escaper
on output. No URL logging, network work, CSSOM side effects or new APIs. Existing
limits on parsing and variable expansion remain in force.

## §4. URL cases and the open document-base boundary

[CSS Values 4 §4.5.4](https://drafts.csswg.org/css-values-4/#url-processing)
takes a declaration through its parent rule to the sheet. A supplied sheet
base precedes location. This slice handles the final location of an attached
external sheet. There is no new override mechanism. For those sheets:

1. Preserve an empty string. It must serialize as `url("")`, never the sheet URL.
2. Preserve a leading # and its fragment-only serialization. Do not resolve it
   against the external sheet. Element lookup and new image syntax are outside
   this slice.
3. Resolve other URL strings using the URL parser with UTF-8 and the final
   sheet location. Use its serialized absolute result, including query and
   fragment. If parsing fails retain the specified URL value. Preserve proper
   CSS escaping via the existing CssValue serializer.

For a source without a sheet location keep its existing computation. In
particular do not substitute the top-level URL for embedded, inline, shadow or
synthetic inputs. U3 remains open under
[the document-base program](2026-12-document-base-url-umbrella.md).
Once its invalidation contract lands, take the effective base from the
document owner's existing functions and extend the style input row.
The common URL step will take that supplied base where no sheet base or
location applies.

After PR 1, a separate L1 change under
`#11-forced-style-layout-flush-on-script-read` will use one read path for
all properties without a property-name table. Before choosing the design,
measure cost per read over 1,000 unchanged reads on a 5,000-element document
and compare with repeated alternating writes and reads on the same fixture.
The same-task guarantee in Document images §4 and U3 requires that follow-up.
U3 also requires document-base invalidation.

## §5. Acceptance and verification

Use local fixtures with known URLs and explicit render passes. Capture failures
before changing production. Count passes and parses independently of string
comparisons.

| Cell | Fixture | Expected observation |
|---|---|---|
| L1 | On /doc/ redirect the link attribute /a/t.css to /b/t.css. Declare url(tile.png) | Initial and subsequent computed strings use /b/tile.png on the final origin. Link CSSOM retains the declaration's relative text |
| L2 | Replace only the final href, preserving source Arc and version. Repeat with equal href text in a fresh allocation. After each replacement run the next screen update or force it with a geometry read, then read the held declaration | The changed href causes one miss and changes the absolute URL. Equal text reuses both pass and parsed Arc. Count reparses independently. Edit selectorText on a held rule containing url(y) to make it win and verify /b/y after update |
| L3 | Share a source Arc across two link owners, return one shared parsed Arc for both /a/ and /b/ and verify /a/x and /b/x simultaneously, remove one, then clone or replace an owner | No location crosses owners. Detached input no longer participates. A clone without attached source contributes no linked style |
| V1 | /a/a.css defines --tile: url(x.png). /b/b.css uses it directly and in background with a fallback | Both resolve under /b/ even with an unrelated last sheet. Check the missing-variable fallback and unchanged custom property tokens |
| V2 | Same spelling under /b/ important and /a/ normal in both orders, group activation, invalid substitution | Winning source determines each URL. Unset remains unset. Priority does not change |
| V3 | Mixed URL, none and gradient list on an element and its generated before box | Check background-image for the same base and order, independent of pseudo entity recreation. Inspect computed components for generated boxes |
| V4 | Explicit inherit on a child styled by a different sheet | The parent's complete computed list survives byte-for-byte |
| S2 | Read twice on a warm screen and again after disconnect | No extra pass on the warm screen. The disconnected declaration is empty |
| U4 | Empty, fragment, bad absolute URL, query-only, escaped quote, non-ASCII and an unaffected second layer | Compare exact computed serialization with the URL parser's UTF-8 output, special spellings and CSS escaping. No damage to the second layer |

For U1 run L1–L3 and S2. For U2 run V1–V4. Run the forced screen
comparison on the equal-location hit after independently checking the miss.
Run the affected crate suites including the parser, style, DOM API,
shell, CSS background and JS integration fixtures. Inspect WPT's
explicit resolution path for parity. Check both Clippy configurations,
private rustdoc, formatting and trip-wires before the implementation PR.

Compare full style recomputation with the base revision for 5,000 elements
using one linked declaration with url(x), a 10 KiB base64 data URL and
a control without URLs. Record
time, allocated bytes, allocation count, URL resolutions and instructions.
Target at most 1.02 times baseline instructions in each case. Verify one
resolution per static declaration and zero on subsequent passes. With the forced
comparison disabled and many long hrefs, check that 1,000 warm Screen::current
calls add no allocations or reparses relative to the base.
