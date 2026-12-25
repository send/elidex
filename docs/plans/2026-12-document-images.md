# Document images and CSS backgrounds (umbrella B3)

Draft, 2026-12-26. Baseline `85b3182f1`. Tracks `#11-css-background-images-never-loaded`.

## §0. What this decides

A parsed `<img src="tile.png">` and a box painted with `background-image: url(tile.png)`
can use one image. The document owns the result. A consumer can stop using it without
changing what another consumer sees. A slow background never holds up the first paint.

The three PRs separate URL computation, document ownership and the decision to load a
background. Each has a plan and review before implementation. This work covers URL
layers in the supported background syntax. Gradients keep their current painter.
Image selection, new formats, SVG fragment rendering, dynamic HTML image selection
and fetching for markers or generated content are outside these changes.

### The two paths on main

1. Top-level and frame navigation reach `elidex-navigation/src/loader.rs::publish_document`.
   After sheets and scripts, `load_images` reads `resource.rs::extract_image_sources` in
   document order. Each source goes through `resolve_and_fetch_binary` and
   `resolve_and_fetch` with the final document URL. The latter parses data URLs locally
   or calls `NetworkHandle::fetch_blocking`. A non-ok status is logged and its bytes
   still reach `decode_image`. The element receives an RGBA8 `ImageData`. Repeated
   sources pay again. The document is published after these attempts finish.
2. The only caller of `fetch_background_images` is a test in
   `elidex-shell/src/pipeline/author_background.rs`. It supplies its own string-keyed
   cache to a scan of all computed styles. Production paints URL layers only if
   `BackgroundImages` already holds pixels. Thus even a correctly parsed layer can
   paint nothing. Calling that scan after every cascade would also block painting
   and confuse two sheets with the same relative spelling.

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
access. An attempt id belongs to a request. A published reference generation
changes when its binding or drawable result changes, even for equal dimensions.

**Layout inputs.** In PR 2, introduce one element-level accessor for the natural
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
| Deliberate non-copy | ImageRef, BackgroundImages | A clone obtains its own bindings when eligible in its destination. No request or subscription is copied |

A move across documents releases the old binding before the new owner resolves it.
The reader checks the owner even if an old reference survives until reconciliation.
A detached clone alone starts no request.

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
| Lifetime × memory | A previous display list retains an evicted image | Account for the live buffer until release. Never reuse its identity for other pixels |
| Completion × load | A parsed img and a background share a result | The HTML caller retains its own timing. A CSS consumer adds no wait |

## §3. Spec coverage map

This is an umbrella across three PRs (§7). For CSS labels outside the preflight
dictionary, the webref section anchors are included in the step column.

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Values 4 §4.5.1, §4.5.1.1, §4.5.2 | relative-urls, local-urls, url-empty | Absolute, relative, unresolved, empty and local | PR 1 | Partial, no new fragment renderer | yes |
| CSS Variables 1 §2.1 | syntax, substitution | Definition and use in different sheets | PR 1 | Partial, URL use | yes |
| CSS Values 4 §4.5.4 | url-processing, base steps 1–5, resolve steps 1–2, fetch steps 1–8 | Declaration, sheet or document context, image request | PRs 1–2 | Partial, existing request fields | yes |
| CSS Images 4 §2.3 | fetching-images | Consume a byte stream | PRs 2–3 | Image requests | yes |
| CSS Images 3 §2 | image-values | Loading, failed or decoded | PRs 2–3 | Partial, supported decoders | yes |
| CSS Backgrounds 3 §2.1, §2.3, §2.11.1–2 | layering, background-image, root-background, body-background | Used URL, empty layer, no box | PR 3 | Partial, no occlusion test | yes |
| HTML §2.1.2 | Critical subresources | CSS background | PR 3 | Partial, load timing | yes |
| HTML §4.8.4.3.5 | Steps 21 and 27 | HTML users | PR 2 | Partial, parsed src only | yes |
| DOM §4.4 | Clone a single node | Derived state on document and element | PR 2 | Partial, component policy | yes |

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
The effective base is a style input in the Screen decision. A change invalidates
values that depend on it. Changing only a background URL need not invalidate
layout. A parse of unchanged source text can still be reused.

Keep custom properties as tokens. Under
[CSS Variables 1 §2.1](https://drafts.csswg.org/css-variables-1/#syntax), a value
`--tile: url(x.png)` from `/a/a.css` used by `background: var(--tile)` in
`/b/b.css` names `/b/x.png`. Resolve after substitution and shorthand expansion,
with the winner's base, before publishing the URL in `resolve_bg_image`. The
computed value and CSSOM resolved value expose the absolute URL even for a box
that will never paint. If resolution fails, retain the specified value and suppress
the request. Preserve the local flag for fragment-only references. Empty URLs are
invalid resources. Neither case may accidentally request the containing stylesheet.

## §5. One request and one allocation per live key

[CSS Images 4 §2.3](https://drafts.csswg.org/css-images-4/#fetching-images)
invokes the style resource fetch with destination image and mode no-cors. The
credentials mode is the same as for `<img>`. The client is the declaration's
settings object, the origin comes from that object and the referrer is client.
The sheet location used to resolve a URL does not become the referrer for this mode.
Apply the existing Fetch policy. Keep the initiating context at the single request
construction site so destination, client and referrer can be passed there as the
network API grows. This program adds no fields to `elidex_net::Request`.

1. The caller supplies the resolved URL, effective request conditions and a use.
   Compare URL records and request conditions within the document. Keep the full
   URL, including any fragment needed to interpret the resource. The use and layer
   number identify subscribers, separate from the key. A second use of a pending
   key joins it. A ready hit shares its blob. A failed hit draws nothing.
2. An absent key gets a fresh attempt id before dispatch. Both consumers use the
   same asynchronous operation. Keep `extract_image_sources`, existing formats and
   document order. Use the existing local parser for data URLs and
   `NetworkHandle::fetch_async` for network bytes. An HTTP response with a decodable
   body still displays for img, including a 404. A network error or undecodable
   bytes leave the image unavailable. Remove the image call to `fetch_blocking`.
   The parsed img caller drives the same completions to settlement before publishing
   the document. CSS returns immediately. Publication must not depend on an active
   document turn that can only run after publication.
3. Use a separate broker response channel for image work via a sibling handle
   owned by the document loader. Create it once, pass it through activation and
   unregister it with the document. The script VM's `fetch_tick` drains fetch
   responses on its own handle. The two drains must never take one another's
   replies. Route transport and decode completions through a shared completion
   operation. For an active document enqueue it as a task in
   `content/event_loop.rs` using the document-turn entry and PR F's frame turn.
   Wake the owner on arrival. Never poll for results inside `re_render`.
4. The broker's `MAX_CONCURRENT_FETCHES` protects the whole network process.
   Admit two image jobs per document from request through decode so one page
   cannot consume every broker slot or queue unlimited completed bodies. Use
   the same admission for data URLs. Limit runnable decode jobs process-wide
   before dispatch to the shared pool (§5.1). Queued keys retain metadata.
   There is no cap on the number of distinct images.
5. The owner checks the document generation and attempt id, then each current binding.
   Ignore stale results and release their reservations. On terminal failure suppress
   retries for unchanged bindings. Removing a single use cannot cancel another use.
   If the last pending use goes away, withdraw queued work or cancel the live fetch.
   Rebinding the same URL after cancellation gets a fresh attempt id.

### §5.1 Decoder and process accounting

Move `loader.rs::decode_image` into a replaceable `elidex-navigation/src/image_decode.rs`
module. Keep the built-in set on main (PNG, JPEG, GIF and WebP) and static dispatch
over a closed format enum. Do not add a dynamic registry. Follow
[the decoder design](../design/en/18-image-decode.md) in two stages.

1. `read_header` selects the decoder and returns dimensions and the prepared input.
   Check decoder limits and checked arithmetic for width × height × 4. Reserve
   decoded bytes before starting the second stage. Fail without allocation on
   overflow. Include an explicit limit on decoder scratch and avoid a second
   full RGBA copy.
2. `decode` consumes the prepared input and reservation. Verify dimensions and
   length before publication. Transfer the reservation to the blob's backing owner
   on success. Release on error, cancellation or the final drop. Dropping a table
   entry releases only its handle. A list can still own the allocation.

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

### §5.2 Memory experiment before PR 2

Start with **256 MiB per image and 512 MiB across the renderer process** for
decoded bytes. These are candidates. A 4000 × 3000 RGBA8 image needs 48,000,000
bytes. Before PR 2, generate a page with 40 distinct photos and a variant with
repeated URLs. Measure baseline peak RSS and a bounded decode experiment, then
repeat on the implementation. Include a split across frame documents, a retained
old list, scrolling and departure. Record live and reserved bytes, pending bodies,
decoder scratch, decode count and visible successes. Stop each test at 6 GB of
process memory. Record the measurements and settle the limits before PR 2.

On pressure, owners release unreferenced entries first and then pixels for uses
without boxes. Preserve the published natural dimensions. A process pressure
notification asks the other owners to do the same on their own turns. Retry
admission after reclaimed bytes return. Never block a turn waiting on another
document. When a box returns, reacquire pixels for an evicted use. Prefer visible
uses to offscreen work. Keep deferred work dormant until visibility or budget
changes. Fail a visible use only if it cannot fit after reclamation. A previous
list that still holds pixels must be able to retire while this happens.

## §6. Which background to request

Background demand is one stage between publication of boxes and list construction.
Its inputs are the computed layer URLs (including order and painting source) and
box participation. Ask the single Screen decision for this stage's answer.
Run on first publication and on changes of either input, including a style-only
pass with reused layout. With the current coarser decision, reconcile on a fresh
style/layout pass. A paint-only update with unchanged inputs reuses the bindings.
Do not add another screen predicate or scan every box every frame.

Put one enumeration of painting sites in elidex-render. Both demand and the
display-list builder call it. It owns the canvas propagation now in
`builder/canvas.rs`, regular boxes and the track cases in `builder/walk.rs`.
The shell wires stages and never repeats those rules. Yield the paint box,
source and original layer index before looking for pixels. The consumer key
is **(box, layer index)**, even if a different element supplies the canvas
background. Follow the published box relation when available, including
generated and anonymous boxes. Multiple fragments of one use share a binding.

- A losing declaration, unmatched rule, suppressed subtree or boxless element
  contributes no use. Visit the children of `display:contents`. Offscreen placement
  alone does not exclude a box. This is the permitted invisible-image optimization
  in [CSS Backgrounds 3 §2.3](https://drafts.csswg.org/css-backgrounds-3/#background-image).
  It applies only to the CSS use. Parsed img discovery stays independent of boxes.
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
owner's list. An unchanged parent can retain its own list. Background completion
alone leaves `Screen::current` true for style and layout.

### §6.1 Loading and departure

HTML [§2.1.2](https://html.spec.whatwg.org/multipage/infrastructure.html#critical-subresources)
tentatively defines a sheet's critical subresources as its transitive imports.
CSS Images 4 §2.3 and Values 4 §4.5.4 add no load delay. No CSS consumer sets
`DelaysLoadEvent`. An eager img has its own HTML
[§4.8.4.3.5](https://html.spec.whatwg.org/multipage/images.html#updating-the-image-data)
timing. Preserve publication after parsed img attempts in PR 2. Moving that
caller to tasks belongs to `#11-img-dynamic-image-request` and the
[window load wait](2026-12-window-load-waits.md). A screenshot harness can wait
for terminal image uses and their paint separately from the window event.

Extend the exit table of the [frame display-list plan](2026-12-frame-display-lists.md)
and the corresponding queued frame navigation step in PR F of the window load
program. Use their existing document retirement. A navigation request that might
still fail does not retire the active document.

| Existing transition | Image state removed at that transition |
|---|---|
| Page commit or frame document replacement | Retire the outgoing document's generation, remove subscriptions, withdraw waiting jobs and call `cancel_fetch` on outstanding ids. Reject late callbacks |
| Frame disconnect, including removal and reinsertion in one turn | The old connection loses its document's work through the same retirement. The new connection cannot adopt it |
| Frame thread exit or tab close | Release document-owned work on the existing teardown path. Already delivered lists retain their blobs |
| Provisional navigation abandoned, same-document navigation | Keep the active document's subscriptions. Release only work owned by a discarded candidate |

## §7. PRs and acceptance cells

PRs 1 and 2 can proceed independently. PR 3 requires both.

- Start PR 1 with sheet location. Effective document-base changes follow the
  document-base program's functions and invalidation contract. If unavailable,
  land the sheet part first. Never introduce a second base algorithm.
- PR 2 leaves no parsed img attempt pending at publication and can precede PR F.
  It supplies the operation for later dynamic img work. It requires no network
  request type change.
- The frame retirement part of PR 3 follows PR F. Integrate with the document-turn
  owner at the one task entry in `content/event_loop.rs`. The existing list and
  screen contracts allow paint-only completion without waiting for further
  layout reuse work.
- Future list-style-image and generated content add consumers at the same entry.
  A marker with natural dimensions follows the element-side layout input rule
  in §1. Marker placement belongs to the box program. Neither consumer ships here.


| PR | Change and boundary | Acceptance |
|---|---|---|
| 1. Computed URLs | Carry base provenance through `cssom_collect.rs`, `cssom_sheet.rs`, shell sheet collection, style substitution and CSS background resolution. Coordinate with document-base work | U1–U4 |
| 2. Document images | Add the table and references, migrate parsed img and pixel readers. Remove `load_images` as a separate pipeline, `resolve_and_fetch_binary`, `fetch_and_cache` and `fetch_background_images`. Retain text loading. Coordinate `loader.rs` and broker use with network work | R1–R5. Move the helper test's decode-sharing and failure checks to the shared operation in this PR |
| 3. Background consumers | Bind eligible layers and handle completion, redraw and retirement. Coordinate `pipeline.rs`, `screen.rs`, `content/iframe/{load,lifecycle}.rs` with frame work and image readiness with capture tooling | B1–B5. Replace synthetic attachment with a public pipeline test in `pipeline/author_background.rs` |

| Cell | Fixture | Observable result |
|---|---|---|
| U1 | Redirect a linked sheet to another directory. Reuse its parsed source | Final sheet URL supplies the base on both passes |
| U2 | Define a variable in one sheet and consume it in another, including a shorthand fallback | Computed URL uses the consumer. Variable and specified CSSOM values keep their original tokens |
| U3 | Change document base with inline, embedded, inherited and external values | Only dependent values change. Reused screen cannot hide the change |
| U4 | Empty, invalid, fragment-only and non-ASCII URLs | No spurious sheet request. Unresolvable computed value retains its spelling. URL parsing uses UTF-8 |
| R1 | Two img sources plus a simulated layer subscription to the same request. Repeat in another document and with a different policy | One fetch and decode per document. A different request context cannot join |
| R2 | 404 with a valid image, 200 with corrupt bytes, data URL, disconnected broker | Parsed img still shows the valid body and data image. Failures terminate without blocking publication |
| R3 | More than 256 distinct small images. Then a large photo and oversized dimensions | All small images fit. Admit a 4000 × 3000 photo. Reject arithmetic overflow before allocation |
| R4 | Clone, adopt, and replace a document while an earlier list is held | No copied subscriptions. Old pixels remain drawable and are charged once |
| R5 | The §5.2 experiment and an allocation failure during decode | Record measured peaks. Release reservations, preserve visible images where possible, no retry loop |
| R6 | Concurrent script fetch and image fetch. Cancel one, reverse the replies, disconnect the other | Each channel settles its own work. Publication needs no active turn. No synchronous image fetch remains |
| R7 | Change img dimensions, then canvas dimensions. Replace pixels at equal size | Screen check agrees with forced layout in both cases. Pixel-only replacement changes the list |
| B1 | Unmatched, overridden, none, contents with a painted child, then reveal | Only used layers request bytes. Revealing a box starts its missing request |
| B2 | Delayed layer above a gradient and color. Also test propagated body and table backgrounds | Initial paint and window load precede release of the held response. Completion repaints without a layout pass |
| B3 | Hover A → B → A. Reorder layers and deliver responses in reverse | Latest binding wins. Another consumer of B survives. An idle page wakes |
| B4 | Navigate a frame with a pending request, detach it, then reconnect | Old work retires once, no stale paint in the new document or parent |
| B5 | Local reproduction of a page with an external sheet and image. Hold one response until after load | Assert request count and actual painted pixels. Capture waits for the new list, bounded by the harness deadline |
| B6 | Style-only URL change with reused boxes, then a paint-only completion, then an unrelated turn | Demand updates once. RenderInputs sees completion. Only the owner builds a new list. No further scan |
| B7 | A parsed img and two CSS layers resolve to the same request in the actual pipeline | One transfer and one decode. Removing either layer leaves the other uses intact |

The per-PR plans must settle the base propagation signature, buffer reservation
lifetime, completion delivery on the owning turn and the exact screen source walk
against the landed versions of those interfaces. No implementation starts from
this draft alone.
