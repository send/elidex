# Document images and CSS backgrounds (umbrella B3)

Draft, 2026-12-26. Baseline `85b3182f1`. Tracks `#11-css-background-images-never-loaded`.

## §0. What this decides

A parsed `<img src="tile.png">` and a box painted with `background-image: url(tile.png)`
can use one image. The document owns the result. A consumer can stop using it without
changing what another consumer sees. A slow background never holds up the first paint.

Four PRs separate URL computation, asynchronous work, image publication and
background demand. Each has a plan and review before implementation. This work covers URL
layers in the supported background syntax. Gradients keep their current painter.
Image selection, new formats, SVG fragment rendering, dynamic HTML image selection
and fetching for markers or generated content are outside these changes.

### Migration surface

Keep `elidex-navigation/src/loader.rs::publish_document` and
`resource.rs::extract_image_sources` as the entry for parsed images. In PR 2a
switch the body of `load_images` to the new driver and keep publication after all
parsed attempts settle. Remove `resolve_and_fetch_binary`, the loader's
`decode_image`, `fetch_background_images` and `fetch_and_cache` in the same PR.
Keep the text path for scripts and sheets. Replace the only background helper
call in `elidex-shell/src/pipeline/author_background.rs` with driver tests.
PR 2b changes how the same results are stored and read. PR 3 exercises actual background selection through the public pipeline.

## §1. Where things live

Names marked NEW are proposals. A component holds data that its readers can use
without a network handle. Only the document's loading code starts work.

| Owner | Data or operation | Readers and lifetime |
|---|---|---|
| dom-api `cssom_collect.rs`, shell `screen_sheets`, CSS cascade | A parsed author sheet paired with its base source. Keep the location from `LinkStylesheet.href` even on a parse-cache hit | The winning declaration supplies the context for §4. The sheet's text and CSSOM declaration stay specified |
| elidex-ecs, Document entity | `DocumentImages` (NEW), a map from request key to a generation and state. A ready entry owns one `ImageData` | Stays in the ECS world through `LoadedDocument` and activation. Each frame document has its own table |
| elidex-ecs, consumer entity | `ImageRef` (NEW) with the published natural dimensions for a parsed img. `BackgroundImages` holds an optional reference per source layer, including empty positions | References carry document identity, entry and generation. Layer replacement drops the old binding. An element can have both kinds |
| elidex-navigation | One image request operation, dispatch and decode. Transport ids stay with the loading document, outside ECS | Parsed images and background layers join the same operation. Workers return data with the document and entry generations. Only the document owner publishes results |
| elidex-shell | Reconcile background consumers after screen layout. Drain completions on the owning turn and request paint | Initial publication in `pipeline.rs`, subsequent frames in `lib.rs::re_render`, including the child document's own update |
| Layout and render | Layout reads dimensions on the element. Paint resolves a ready reference. Canvas retains its direct bitmap | `elidex-layout-block/src/helpers.rs`, `elidex-layout-multicol/src/fill.rs`, `screen.rs`, render `builder/{walk,canvas,paint/mod,paint/track}.rs` |

**One writer.** Keep the image component types and their mutation operations in
elidex-ecs, with private storage. One operation on the document applies a batch
of changes (bind, release, complete or retire). It validates generation and current
uses before committing the table transition and publishing references together.
Navigation and shell submit changes to this operation. Neither gets mutable entry
access. From PR 2b only the document table answers whether a key is pending.
Outside ECS keep only transport bookkeeping such as channel and attempt ids.
An attempt id belongs to a request. A published reference generation
changes when its binding or drawable result changes, even for equal dimensions.

**Layout inputs.** In PR 2b, introduce one element-level accessor for the natural
size of a ready img or a canvas. The former comes from ImageRef, the latter from
ImageData. Layout never reads DocumentImages. Use the accessor for both replaced
sizing paths in layout-block and for multicol's monolithic predicate. Move
`screen.rs::Inputs.images` to the new img component's published dimensions and
retain a canvas dimensions row. In that same PR extend `screen/check.rs::observe`
to record the accessor's answer alongside each observed node. Check presence as
well as size on a forced pass. Background references and pixel identities are
paint inputs only.

**Cloning.** Keep ImageData in the deliberate non-copy row. Move BackgroundImages
to the explicit reference row and add the new components to the policy in
`elidex-ecs/src/dom/tree_clone.rs`. Deep and shallow clones use the same rule.

| Policy | Components | Reason |
|---|---|---|
| Deliberate non-copy | DocumentImages | A cloned document starts without work, consumers or decoded entries |
| Deliberate non-copy | ImageRef, BackgroundImages | Reconcile CSS uses in the destination. Parsed img registration does not run on clone insertion |

In `dom/tree/adoption.rs`, release every old use on the moved subtree, including
descendants, through the one writer before replacing document ownership. Do the
same before despawn in `dom/tree/teardown.rs`. For a temporary pseudo entity
use the logical lifetime in §6. A root notification after the move
cannot identify all those old uses. Both the dimension accessor and the pixel
reader reject a reference with the wrong owner. A clone or adopted img obtains
a new selection only under `#11-img-dynamic-image-request`. This change does
not add dynamic selection. CSS bindings follow §6.

**Canvas.** The other bitmap writer is `elidex-api-canvas/src/component.rs`
through `sync_dirty_canvases` in `task_turn.rs`. Preserve that direct path and
the JS ImageData object's independent lifetime. Never satisfy an img lookup
from an injected canvas bitmap.

**Drawing.** While building a list, borrow the ready entry from the document, read
its dimensions and clone the existing `Blob<u8>` into `DisplayItem::Image`, as in
`builder/paint/mod.rs`. The drawing thread receives a shared buffer handle. No ECS
borrow crosses threads. A new decode gets a new blob id. A list already sent can
outlive the document and keeps its own pixels until the last handle drops.

## §2. Invariants and where they meet

| Pair | Boundary | Required result |
|---|---|---|
| URL × cascade | Same tokens in different sheets, or variable defined elsewhere | The consuming declaration determines the base once. Inheritance preserves the result |
| URL × sharing | Two spellings resolve to one request, or equal spellings resolve differently | Only equivalent requests in the same document share pending work and pixels |
| Use × identity | Two layers and an img share a key. One layer disappears | The remaining references stay valid. No index shifts across gradients or none |
| Use × layout | A style change removes a box or transfers the canvas background | Release stale subscriptions and bind the actual painting source |
| Completion × identity | A → B → A, frame replacement, or entry reuse | A late result cannot replace a newer attempt, even for the same URL |
| Lifetime × memory | A previous list retains an image after its last consumer leaves | Account for the live buffer until release. Never reuse its identity for other pixels |
| Completion × load | A parsed img and a background share a result | The HTML caller retains its own timing. A CSS consumer adds no wait |

## §3. Spec coverage map

This is an umbrella across four PRs (§7). For CSS labels outside the preflight
dictionary, the webref section anchors are included in the step column.

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Values 4 §4.5.1, §4.5.1.1, §4.5.2 | relative-urls, local-urls, url-empty | Absolute, relative, unresolved, empty and local | PR 1 | Partial, no new fragment renderer | yes |
| CSSOM §7.2 | getComputedStyle step 5 | Eligibility and fresh resolved style | PR 1 | Partial, background URLs | yes |
| CSS Variables 1 §2.1 | syntax, substitution | Definition and use in different sheets | PR 1 | Partial, URL use | yes |
| CSS Values 4 §4.5.4 | url-processing, base steps 1–5, resolve steps 1–2, fetch steps 1–8 | Declaration, sheet or document context, image request | PRs 1 and 2a | Partial, URL resolution and request construction | yes |
| CSS Images 4 §2.3 | fetching-images | Consume a byte stream | PRs 2a–3 | Image requests | yes |
| CSS Images 3 §2 | image-values | Loading, failed or decoded | PRs 2a–3 | Partial, supported decoders | yes |
| CSS Backgrounds 3 §2.1, §2.3, §2.11.1–2 | layering, background-image, root-background, body-background | Used URL, empty layer, no box | PR 3 | Partial, no occlusion test | yes |
| HTML §2.1.2 | Critical subresources | CSS background | PR 3 | Partial, load timing | yes |
| HTML §4.8.4.3.5 | Steps 21, 27 and 29 | HTML users | PRs 2a–2b | Partial, parsed src only | yes |
| DOM §4.4 | Clone a single node | Derived state on document and element | PR 2b | Partial, component policy | yes |

### §3.1 User-input touch audit

Author CSS, attributes, the document base, redirects and response bytes enter here.
Use the existing URL parser and network policy, including on redirects. Keep URLs
out of error text except through the existing redacted formatter. Decode dimensions,
allocation arithmetic and queue admission are checked before allocating the output.
No script can inspect another document's entries. An invalid URL or corrupt body
affects its own layer and cannot erase the color or sibling layers.

## §4. Resolve before deciding whether to fetch

[CSS Values 4 §4.5.1](https://drafts.csswg.org/css-values-4/#relative-urls) and
[§4.5.4](https://drafts.csswg.org/css-values-4/#url-processing) give precedence to
the sheet base, then its location, then the relevant settings object's API base.
An external sheet carries its final response URL through redirects. Embedded sheets
and inline declarations use the existing document-base program's
`elidex_dom_api::api_base_url` and `document_base_url` as appropriate
([document base plan](2026-12-document-base-url-umbrella.md)). The document side
owns fallback, about documents and changes to base. PR 1 passes those values through.
Treat the effective base and the final link location as style inputs in
`screen.rs::Inputs`, even if the source Arc and version stay equal. Use the
same provenance on initial cascade, recollection and synchronous CSSOM reads. A change invalidates
values that depend on it. Changing only a background URL need not invalidate
layout. A parse of unchanged source text can still be reused.

Keep custom properties as tokens. Under
[CSS Variables 1 §2.1](https://drafts.csswg.org/css-variables-1/#syntax), a value
`--tile: url(x.png)` from `/a/a.css` used by `background: var(--tile)` in
`/b/b.css` names `/b/x.png`. Resolve after substitution and shorthand expansion,
with the winner's base, before publishing the URL in `resolve_bg_image`. The
computed value and CSSOM resolved value expose the absolute URL even for a box
that will never paint, subject to [CSSOM §7.2](https://drafts.csswg.org/cssom/#dom-window-getcomputedstyle)
step 5. The target must exist, be connected and in the flat tree, and its
shadow-including root must have a browsing context whose container, if any,
is being rendered. Otherwise the declaration list is empty. The engine ensures
fresh style for `dom-api/computed_style.rs` before reading the value, including
in the same task as a base mutation. The VM delegates. This read starts no fetch.

Use UTF-8 for URL parsing. If resolution fails, keep the specified spelling.
A leading # sets the local flag. Match an element ID in its tree, other fragments
against the current document, and serialize only the fragment. Empty URLs are
invalid and serialize with the specified function and empty string, e.g. `url("")`.
Do not fetch the sheet for either case. Values §4.5.3 defines no modifiers.
No new function syntax is introduced here.

## §5. One request and one allocation per live key

[CSS Images 4 §2.3](https://drafts.csswg.org/css-images-4/#fetching-images)
uses the style resource algorithm and loads only a byte stream. Use the request
built by `make_get_request` unchanged. This program adds or changes no fields.

The key is the resolved URL record, including a fragment needed to interpret
the resource, and effective request conditions in this document. Distinct
conditions never join. A consumer is separate from the key. Join pending work
and share ready results. A failed use stays failed while its binding is unchanged.
A new binding may initiate a new attempt for that key. Keep existing failed
bindings terminal by checking their attempt generation on every read. Drop a row as soon as its last reference goes away.
Compute a whole batch's additions and removals before deciding which rows
have no references. Keep the same operation for both consumers. Only the caller's
decision to wait for publication differs.

### §5.1 Admission and completion

**Order and capacity.** Submit distinct parsed src requests in document order,
preserving the first occurrence. The proposed window is six fetches per document
to limit how much one page can occupy. The broker's `MAX_CONCURRENT_FETCHES`
bounds the whole transport. A full broker yields a typed admission result and
a place in a fair queue. This admission policy applies to all broker callers.
Saturation alone never fails an image. Register for capacity and recheck
under the broker's admission synchronization. On release, rotate waiting owners
and retry their oldest requests first. Preserve the attempt and its capacity deadline across retries.
Do not infer saturation from an error string. No cap applies to total image count.

Limit the document's body backlog by reserving one of six body positions before
dispatch and releasing it on handoff to a decoder or discard. Bound running
header/decode jobs separately at two per process. Keep bytes queued without a
CPU permit. Parse data URLs off the paint turn through the same bounded service,
preserving the parser's size checks. Prepare the sibling registration outside
the paint path. The UI never waits on broker registration to draw a first list.

**One wait.** Use a dedicated sibling response channel for images.
Its separate client id belongs to the same document record. Script
`fetch_tick` drains all fetch replies on its own handle. A shared drain filtered
afterwards would lose replies. Register an owner-scoped attempt before dispatch.
After `fetch_async` returns, record its id and immediately drain buffered and
channel results, including mock, registration and send failures. Retain early
events until the mapping exists. For real and buffered results, publish a
persistent ready bit under the same lock as waiter registration. Signal the
wait set and, once active, the owner loop after publication. The broker's receiving API must distinguish
empty from disconnected. No synchronous image fetch survives the migration.

| Driver | Inputs and progress |
|---|---|
| Before publication | One wait set for the dedicated receiver, decode completions, cancellation, capacity and earliest deadline. Drain ready events, refill capacity and wait only if work remains. No active frame, paint, VM task or other document's turn is required |
| Active document | Enqueue before signalling the owning loop, including for immediate buffered replies. The broker signals on arrival and disconnect. Arm the earliest deadline as a timer. A task in `content/event_loop.rs` runs the same drain through the document turn and PR F's frame turn |
| Both | Disarm the pending wake and recheck every source under the queue lock or an equivalent sequence counter before sleeping. An arrival during disarm either keeps the drain running or owns a fresh wake |

**Two deadlines.** Use monotonic time. Entering the document window starts a
30-second capacity wait. A retry or capacity notification never resets it.
At broker acceptance, atomically retire the capacity timer and start a fresh
30-second response deadline from the acceptance timestamp. Local work without
broker admission starts the response clock at dispatch. Keep that deadline
through decode so a missing worker reply also expires. Check the attempt and
phase on timer delivery. A stale capacity timer cannot expire accepted work.

**Exactly one terminal result.** Identify work by a unique owner incarnation
across worlds and an attempt generation. Expiry of either active deadline races
with acceptance or completion under the same synchronization. A single
transition from pending wins for success, error, cancellation, disconnect,
timeout or worker panic. A lost reply expires. Disconnect fails all outstanding
transport waits on that receiver. Convert unwinds at the worker boundary to
terminal errors. A timeout covers a worker that exits without sending
a reply. On cancellation during CPU work release the logical document slot
but keep the worker permit and allocated bytes until actual exit. Withdraw queued work and cancel a live fetch on expiry or
last release. Forget the transport mapping, release the document position once,
wake the next eligible request and publish only to still matching bindings.
Late and duplicate events only drop their own payloads. Count actual executing
jobs against CPU permits until they finish, even after logical cancellation.
An expired attempt never needs its worker's acknowledgement to finish publication.

Parallel submission preserves start order, not response order. Results that
depend on earlier responses can differ. Repeated pending uses also share a
failure even if a separate later request would have succeeded. Test both differences.

### §5.2 Decoder and process accounting

Move `loader.rs::decode_image` into a replaceable `elidex-navigation/src/image_decode.rs`
module. Keep the built-in set on main (PNG, JPEG, GIF and WebP) and static dispatch
over a closed format enum. Do not add a dynamic registry. Follow
[the decoder design](../design/en/18-image-decode.md) in two stages.

1. `read_header` selects the decoder and returns dimensions and the prepared input.
   Check decoder limits and checked arithmetic for width × height × 4. Reserve
   decoded bytes before starting the second stage. Fail without allocation on
   overflow. Use separate hard limits for header preparation and conversion
   scratch (trial ceilings 16 MiB and 512 MiB per executing job respectively).
   Enforce decoder limits and check conversion space before use. Include these
   ceilings in §5.3 and avoid a second full RGBA copy.
2. `decode` consumes the prepared input and a non-cloneable reservation guard.
   Verify dimensions and length before publication. Keep the guard with the
   allocation, including when publication loses a race.

| Exit | Owner of the charge |
|---|---|
| Queued, fetch error, bad header or rejected reservation | No output charge |
| Submission failure after reservation, decode error, wrong length or unwind | The current guard owner drops it exactly once |
| Cancellation during decode | Invalidate the attempt. The worker keeps the charge until it stops writing and drops or transfers the allocation |
| Successful decode | Move the guard into the backing owner of the immutable blob. Every handle shares that one charge |
| Failed result send or stale completion | Drop the payload. Neither the receiver nor the canceller separately refunds bytes |
| Table, display list and renderer scene | Release only on final backing drop, even if a scene outlives the list |

Use a scope guard for the CPU permit on every worker exit, including panic and
failed submission. Signal the next queued task on release. No queued request
holds a CPU permit while awaiting transport or a response from another owner.

The renderer process owns **one** injected byte account across all documents,
tabs and frame threads ([storage and cache §22.7](../design/en/22-storage-cache.md)).
The document table owns request state. No process map of elements or cross-document
reuse of request results is needed. Put the shared CPU service at shell startup
(`elidex-shell/src/app/mod.rs`, alongside process services). Pass clones of the
same service and budget into navigation, pipelines, headless runs and frame creation.
If this is the first client, initialize one general-purpose Rayon pool there per
process. Use submission permits (initially two concurrent decodes per process),
independent of the worker count. No image-specific threads or pool. Workers own
their inputs and send results to the owner. They never borrow a document.

### §5.3 Memory experiment before PR 2a

Try **512 MiB per image and 2 GiB per renderer process** for decoded bytes.
Before PR 2a, generate a page with 40 distinct 4000 × 3000 photos and a variant
with repeated URLs. One RGBA8 photo needs 48,000,000 bytes. Measure baseline
and bounded decode peak RSS, first-paint successes, reserved and live bytes,
body backlog, header and conversion scratch. Record the result and decide
limits before implementation. Repeat with the implementation, including a
9000 × 8000 flat PNG. Stop each test process at 6 GB. Compare 100 independent
images for publication latency with one and six fetches and several frames.

- Keep all referenced results, including parsed img uses before any boxes exist.
  Drop an unreferenced row immediately. Retire any outgoing table already safe
  to release at commit. A still-displayed old list retains its own charge.
- Reservation atomically succeeds or fails now. Never wait for a viewport,
  a frame, a previous scene's destruction or another document to release memory.
  Failure ends that attempt only. Continue with later keys. No automatic retry
  on a paint or on memory release. A changed binding can start a new attempt.
- Require equal initial success counts for the ordinary photo fixture within
  budget. A fixed cap can omit an image that would otherwise decode. Accept
  that difference only for an explicit limit failure. Force that case with
  injected small budgets in R3–R5. No eviction of live references or automatic
  refetch is part of these PRs.

## §6. Which background to request

Background demand is one stage after publication and before list construction.
Use the single Screen decision. Reconcile on first publication, style changes
even with reused layout, and changes of the published box or fragment generation.
Inputs include propagation, visibility, collapse, empty-cell suppression,
opacity-dependent track placement and generated boxes. A retained LayoutBox
alone is no evidence of participation. On an unchanged screen reuse the bindings.
Paint-only completion does not trigger another demand walk.

Use one side-effect-free enumeration in elidex-render for both demand and
list construction. It takes output mode and publication or page generation.
It must not advance counters or mutate pagination. The shell wires stages.
Each result separates three identities.

| Identity | Meaning |
|---|---|
| Paint site | Canvas, ordinary fragment or a table track painted over a particular cell |
| Reference | **(computed style source, original layer index)**. A source can be a generated or anonymous box. Keep one reference for the union of all sites that need it |
| Document entry | The request key of §5. Different references can share this row |

**Recreated sources in PR 3.** A style pass replaces the entities for
`::before` and `::after`. Match their uses across passes by originating element,
pseudo kind and original layer index. Keep the logical use in the document
through the pass. Destruction of the temporary entity drops its physical
reference only. In the writer batch, rebind the new entity to the same attempt
and result, including failure, when computed URL and request conditions match.
Release an absent use after reconciliation or on destruction of the origin.
A changed key starts or joins the new request. Remove this translation when
the boxes themselves persist across passes.

Thus a row group, row and cell painting layer zero on the same cell have three
references. Removing a single cell cannot remove a track's surviving use.
Use the published box relation as it becomes available. Preserve source indices
through none, gradients and failures. A missing pixel buffer does not turn a
URL into none.

- A losing declaration or unmatched rule contributes nothing. Skip suppressed
  subtrees and boxless ordinary sites, while visiting children of `display:contents`.
  Offscreen placement alone does not exclude a box. This is the optional
  optimization in [CSS Backgrounds 3 §2.3](https://drafts.csswg.org/css-backgrounds-3/#background-image).
  Parsed img discovery is independent of boxes.
- For the canvas use the painter's §§2.11–2.11.2 rule. An HTML root with no
  image and transparent color takes the first HTML body child's background.
  A body with `display:contents` can supply it. Position on the root and suppress
  duplicate painting. A source with `display:none` yields a transparent canvas.
  Containment disables the special body propagation where supported. Do not add
  a separate containment implementation. Reevaluate even for a root color change.
- Reconcile the new set before releasing obsolete uses. A change of hover, CSSOM,
  media, animation or effective base can change the URL. Moving a URL to another
  layer in the same update preserves its attempt. An unchanged published screen
  reuses its bindings. A query for computed style alone starts no network work.
- [CSS Images 3 §2](https://drafts.csswg.org/css-images-3/#image-values) permits
  a transparent loading image with no natural dimensions. Use that behavior and
  skip the failed layer on error. Preserve the background color, clip, gradients,
  layer indices and other images. When the current result arrives, wake the owning
  document even on an idle page. Coalesce completions in a turn into one paint.
  A background does not change layout. A changed img natural size enters the
  existing screen input comparison and invalidates layout when necessary.

**One observable write.** A completion changes the reference generation through
the writer in §1. Include that generation in `task_turn.rs::RenderInputs` and in
the owning document's display-list invalidation. A document-level revision can
publish the batch of changed reference generations without scanning every box.
Use the same change to set the document's update reason in the frame display-list
program (§§6.2 and 7.2). A same-size pixel replacement must still build the
owner's list. Parent delivery follows §6.1. Background completion
alone leaves `Screen::current` true for style and layout.

### §6.1 Owners, readiness and output modes

Capture the render comparison baseline **before** consuming image completions.
An image task makes an otherwise idle turn runnable, even with an empty VM queue.
Validate generations, apply one writer batch, then request an update only if the
published result changed. Use the common `run_turn` path. A stale result alone
does not dirty the list. Do not drain the queue during rendering.

| Path | Owner, wake and delivery |
|---|---|
| Top-level activation | Transfer the selected broker lifetime, dedicated receiver, owner token and service handles with the document. Wake the content loop |
| Same-thread child | Child owns the table. Wake the parent's loop to run the child's turn |
| Separate-thread child | Transfer the broker lifetime and image receiver together with the loaded document, independently of the child VM handle. Wake the child on completion and the parent on list delivery |
| Interactive inline HTML or app | Create the same owner in `pipeline.rs` even without a LoadedDocument. Route completions through its host turn and wake the app when idle |
| One-shot `build_pipeline` in elidex-shell/src/lib.rs | `finish_static_tasks` drives the same turns, including image tasks. Preserve the script turn bound. Use the bounded capture rule below |

Until `#11-parent-display-list-holds-child-lists` delivers child lists
independently, a parent may rebuild to embed a new child list. PR F alone does not remove that need.
After independent delivery, an unchanged parent retains its list.

For one-shot capture start a 30-second absolute deadline on first screen demand.
Track the current demand generation and the revision of its last terminal result.
Finish when its uses have settled and the returned list includes that revision,
including any delivered child updates. A replacement generation supersedes the old
one without resetting the deadline. On expiry report incomplete capture and return
the latest painted list. Waiting for an event consumes no script message turn.
A live window never waits for this condition.

**Screen scope.** Paged output starts no background requests. It may use a ready
reference only when the current page's URL and request conditions match the
entry. Read each page against its own generation before geometry is reused.
Leave screen subscriptions untouched. An img uses its existing entry. Print-only
backgrounds remain outside the program.

### §6.2 Loading and departure

HTML [§2.1.2](https://html.spec.whatwg.org/multipage/infrastructure.html#critical-subresources)
tentatively defines a sheet's critical subresources as its transitive imports.
CSS Images 4 §2.3 and Values 4 §4.5.4 add no load delay. No CSS consumer sets
`DelaysLoadEvent`. HTML [§4.8.4.3.5](https://html.spec.whatwg.org/multipage/images.html#updating-the-image-data)
steps 27 and 29 delay load for Eager **or** disabled scripting until the
networking task runs. Waiting for all parsed src attempts before publication
is a separate compatibility choice. Moving that caller to tasks belongs to
`#11-img-dynamic-image-request` and the [window load wait](2026-12-window-load-waits.md).

Extend the exit table of the [frame display-list plan](2026-12-frame-display-lists.md)
and the corresponding queued frame navigation step in PR F of the window load
program. Use their existing document retirement. A navigation request that might
still fail does not retire the active document. At retirement invalidate the unique
owner token first, withdraw queued work, cancel live ids and only then drop the
receiver and release broker ownership. Never reuse a token across worlds even
if entity and attempt numbers repeat.

| Existing transition | Image state removed at that transition |
|---|---|
| Page commit or frame document replacement | Retire the outgoing document's generation, remove subscriptions, withdraw waiting jobs and call `cancel_fetch` on outstanding ids. Reject late callbacks |
| Frame disconnect, including removal and reinsertion in one turn | The old connection loses its document's work through the same retirement. The new connection cannot adopt it |
| Frame thread exit or tab close | Release document-owned work on the existing teardown path. Already delivered lists retain their blobs |
| Provisional navigation abandoned, same-document navigation | Keep the active document's subscriptions. Release only work owned by a discarded candidate |

## §7. PRs and acceptance cells

PR 1 can run alongside PR 2a → PR 2b. PR 3 requires PR 1 and PR 2b.
Complete §5.3's baseline experiment before PR 2a. In PR 2a the driver's only
publication target is the existing per-element ImageData. Preserve parsed img
appearance on the baseline pages and the publication boundary. Use a temporary
load-scoped map of request keys to attempts and results to share duplicate
sources. PR 2b replaces that map with DocumentImages and migrates the readers
together. No second map survives. Include data URL parser boundary
checks at and above the existing size limit in 2a and rerun them in 2b.

| PR | Change and boundary | Acceptance |
|---|---|---|
| 1. Computed URLs | Carry provenance through `cssom_collect.rs`, `cssom_sheet.rs`, initial and subsequent cascade, CSSOM and CSS background resolution | U1–U4 |
| 2a. Request driver | Switch `load_images` to asynchronous submission and settlement before publication. Integrate broker, decoder, service and accounting. Remove the old helpers and test call in §0 | R1–R3, R5–R6 through parsed publication |
| 2b. Document and img | Migrate to the document table, reference writer, layout inputs, paint readers and fixtures | Add R4 and R7. Rerun R1–R3 and R5–R6 with the table |
| 3. Background uses | Reconcile screen demand, deliver completions and handle departure in every owner. Add the public pipeline test in `pipeline/author_background.rs` | B1–B10 |

- Start PR 1 with sheet location. Effective base changes follow the document-base
  program. Its existing functions alone do not settle all changes of base. Keep
  U3 open until that invalidation contract lands. Preserve the parsed src
  resolution, timing and encoding handoff to that program's c1/d/f steps when
  switching the driver in PR 2a.
- PRs 2a and 2b settle parsed img attempts before publication and can precede PR F.
  Coordinate the broker changes in PR 2a with network work. The frame retirement
  part of PR 3 follows PR F. Integrate at the one document-turn task entry in
  `content/event_loop.rs`. Coordinate the static capture condition with tooling.
- Future list-style-image and generated content add consumers at the same entry.
  Marker dimensions follow the element-side layout input rule in §1. Marker
  placement belongs to the box program. Neither consumer ships here.

### §7.1 Fixture migration

In PR 2b audit every Rust occurrence of ImageData and BackgroundImages. Use
one fixture that drives the table writer for img and CSS layers. Keep direct
bitmap fixtures for canvas only. Include shell's inline replaced, frame timing,
screen and frame reuse tests, render's Vello, columns, styling, canvas and paint
tests, layout-block and layout fixture constructors and grid reference tests.
Keep JS canvas and held-object tests on their own bitmap path. Carry forward
the sharing and failure coverage moved into the production driver tests in PR 2a.

### §7.2 Acceptance cells

| Cell | Fixture | Observable result |
|---|---|---|
| U1 | Redirect a linked sheet, then change only href with equal text identity and version | Both the initial cascade and the cache hit use the final location |
| U2 | Define a variable in another sheet, consume it via shorthand and inherit into a child with a different base | Resolve at the use site once. Inheritance keeps the absolute URL. Specified values keep tokens |
| U3 | Change document base and synchronously read inline, embedded and external styles before paint. Also query a disconnected element | Dependent URLs are fresh in the same task. External location is stable. Ineligible declarations are empty. No image request |
| U4 | Empty, unresolvable, local and non-ASCII URLs in an external sheet | Assert empty function, specified spelling, fragment-only serialization and UTF-8 absolute URL respectively |
| R1 | Join pending requests in one document. Equal spellings under two bases, different spellings resolving alike, distinct conditions and a second document | Two requests for differing bases, one for equivalent uses, isolation across contexts and documents. A corrupt first reply settles both joined uses. A new binding may succeed |
| R2 | Regression test for response status and body combinations | Preserve the regression baseline |
| R3 | Over 256 small images, a large photo and a deliberately tiny injected limit. Include 100 ordered sources and many frames saturating admission | Count alone never drops an image. FIFO first submissions, fair resumption on capacity, compare ordered and response-dependent results. Only the refused attempt fails and the next fits. Check the capacity timeline below |
| R4 | Clone, adopt a parent with image descendants and destroy a subtree. Retain an old list and scene across replacement | Old uses and dimensions disappear, clone starts empty. A held blob remains charged until final drop. Same-size replacement has a new blob id |
| R5 | §5.3 experiment, arithmetic overflow, all §5.2 guard exits, running cancellation versus completion and worker panic | Check permit and byte balances at every exit, including stale delivery and scene retention. Old list, parent publishing child and two simultaneous owners near the cap all finish without releasing live uses |
| R6 | Script fetch in parallel. Mock immediate reply, registration or send failure, arrival during wake disarm, post-send disconnect, silence, panic, cancellation and late reply | Each attempt settles once with a controlled clock. No stolen replies. Capacity returns and subsequent work progresses. No active turn required for publication. Check permanent saturation and stale timers below |
| R7 | Change img and canvas dimensions independently, including absence, then replace pixels at equal size | Screen observation agrees with a forced pass. Equal-size replacement changes the list without relayout |
| B1 | Unmatched, overridden, hidden subtree and contents child. Reveal, hide, then remove the last site | Only used layers subscribe. Last removal alone cancels |
| B2 | Delayed URL, none and gradient between differently positioned layers. Change only root color with a boxless body | First paint shows the other layers and correct positions. Canvas propagation changes uses without a duplicate. Completion repaints without layout |
| B3 | Hover A → B → A, reorder layers, reuse an entry slot and deliver responses in reverse | Current binding wins. A surviving B subscriber keeps its image. An idle page wakes |
| B4 | Replace, disconnect and reconnect both kinds of frame. Repeat entity and attempt numbers in a new world | Each old owner retires once. No stale result paints. A separate-thread child retains its broker and delivers to the parent |
| B5 | Inline interactive HTML and one-shot build_pipeline with empty VM queue. Delay or withhold the final image of an external sheet | Check actual pixels and the matching list revision under §6.1, including deadline expiry |
| B6 | Style-only URL change, paint-only completion, then unrelated turn | One demand update. RenderInputs sees completion. Parent may rebuild until independent delivery, then only the child list changes. No extra demand scan |
| B7 | Hold parsed img reply, then apply two CSS layers sharing its key and another slow CSS URL | No publication before img settles. Both layers hit the ready entry. Window load fires before the other reply. One transfer and decode for the shared key |
| B8 | Group, row and cell all paint index zero. Remove one of two cells, vary empty-cells, collapse and row opacity | Three distinct sources. A surviving site keeps its track reference. Final removal releases it |
| B9 | Screen A → multiple printed pages with B at the same index and an unchanged layer → screen A | No new print fetch and no substitution of A for B. Matching pixels remain available. Screen bindings survive |
| B10 | Paint a failing URL on `::before`, settle it, then force a second style pass that recreates the entity | One request across both passes. The replacement sees the failed result |

**R3 and R6, controlled clock.** Hold 63 of 64 broker slots until second 20.
Two small images enter the document window at second 0. Each takes 16 seconds
after acceptance. A occupies the last slot immediately. B takes it at second 16
and its response deadline is second 46. Deliver the retired capacity timer at
second 30. Both images display after B arrives at second 32. In a second run
no slot opens. Expire the capacity wait at second 30, remove the waiter and
ignore a later notification. Also admit a silent request at second 16 and
verify one timeout at second 46 even with a late response. Assert exactly one
terminal result and one release per attempt in every run.

### §7.3 Follow-up scope

- `#11-decoded-image-memory-pressure`. If measurements show visible failures from
  retained invisible uses, design eviction and reacquisition with first-paint,
  dimensions and old-list accounting tests. Until then referenced entries stay.
- `#11-print-only-background-images`. A paged-output change should aggregate demand from
  successive page generations without replacing screen subscriptions. Test
  different print and screen URLs at the same layer and delayed page resources.

Each implementation plan checks these boundaries against the interfaces on main.
