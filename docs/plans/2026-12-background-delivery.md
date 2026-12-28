# Selecting and delivering document backgrounds

Draft against `5101e6cc2`. This refines PR 3 of
[Document images §§5–7](2026-12-document-images.md). Use the shipped
[request driver §§1–1.2 and 4.1](2026-12-image-request-driver.md) for
admission, deadlines, conversion and memory. The request is built by
`make_get_request` unchanged.

## §0. Landing order

| Change | Observable effect | Acceptance in the umbrella |
|---|---|---|
| 3a. Selection | Share canvas, fragment and track eligibility with list construction. No requests | Selection in B1, B2 and B8. Median list construction time at most 1.05 times the base |
| 3b. Live documents | Enable the top-level loaded document and same-thread children together with wake, release, cancellation and retirement in the last step below | B1–B3, same-thread B4, B6–B8 and B10 |
| 3c. Other hosts | Enable separate-thread children, interactive inline documents and bounded capture. Give print read-only access to matching entries | Remaining B4, B5 and B9 |

Within 3b the identifiers name interfaces. Land in the following order.
Each change before ④b must pass on its own with pictures unchanged.

| Step | Prerequisite | First consumer |
|---|---|---|
| ② Finite steps and CPU dispatch | The subscription receive migration in navigation (register, ready_deadline and try_recv) | Parsed publication keeps blocking registration. No dependency on ① |
| ②b Forced close | Shared CPU and fetch steps | Parsed publication can exit on family retirement |
| ③ Document-relative images | Winning image values and the live document base | Style and screen invalidation without transport |
| ① Registration | The broker registration migration in admission and handle, including separate request and acknowledgement | Synchronous subscription uses both halves |
| ④a Screen list builder | Retained layout. Independent of ③ | Combine the four callers with identical pixels and pass counts |
| ④b Active turns | All preceding steps | Top-level and same-thread children. Other hosts start no CSS requests through this step |

### §0.1 Interface changes

| Current interface | Change |
|---|---|
| In elidex-render, the walk, canvas and table emitters look up pixels by original slot | Select on the current published screen generation. Every painted URL is selected. An empty clip or zero size can suppress a selected layer. Skip counter processing and pagination |
| In elidex-navigation, Driver borrows a DOM through publication and drains to empty | Pass the DOM to a finite step. Keep scheduling state between steps and use the same step in the blocking caller and active turns |
| In elidex-ecs, DocumentImages binds parsed sources and fixtures populate BackgroundImages | Reconcile uses in one writer batch. Publish a document paint revision and return newly pending attempts and last releases |
| In elidex-net, subscribe_fetches waits for registration | Reuse the broker's split registration to begin and finish a subscription with the same cleanup |
| In elidex-shell, PipelineResult owns DocumentGeneration. RenderInputs lacks an image revision | Carry forward each document's request source and lifetime. Hold only execution state with the pipeline. Include the document revision in the turn comparison |
| LocalChannel waits for a message. Fetch and CPU already use Select after the receive migration | Expose wait registration for LocalChannel and the registration reply. Extend the wait set in §4. No extra notification channel |

## §1. Independently testable steps

### §1.1 Step ②. Finite work and CPU progress

Keep the six body positions and two process permits. A step accepts a
budget of 64 operations per document turn. Charge one operation per consumed event,
inspection or retry including submission, immediate failure, expiry
snapshot or expired row. Never poll between resolution and submission. Save
the next operation when the budget runs out, including a failure ready
to publish. Parsed publication runs another step immediately while
runnable and blocks only when no progress is possible. Keep its current
subscription call until ①. No timer expires CPU conversion.
Forced family shutdown alone settles all rows once in linear time.

Drain queued events before replenishing the window or expiring a wait.
If interrupted, resume draining first. Capture the time just before the
poll that finds Empty. Freeze the set of expired mappings at that time
and remove them before cancellation. Finish this bounded set before
refilling. Resume draining after submission or cancellation. A disconnected
receiver leaves the wait set after its queued events. Settle unsent work
under budget too. Re-evaluate deferred work on the last peer's departure.
A fresh operation identifies its ImageAttempt. Reuse of a position alone
cannot authorize a notice. Release the position once on start or discard.

Share one FIFO of weak job references, one callback cap of two and the
existing Rayon pool across parsed and active work. Claim only at execution
under a permit. Dispatch on enqueue, permit return and callback exit.
Remove cancelled and claimed candidates. Inline progress in a blocking
caller claims the oldest eligible job from this same queue, including an
older active job, then rechecks its own results. No repeated preference
for the waiting document. Keep unwind guards around claim and execution.
There is no cycle through a waiting pool worker because active turns
run on script threads (content/mod.rs lines 543–563 and script_thread.rs
lines 26–34), a blocking caller can take work itself (image_requests.rs
lines 104–117 and 162–166), and queued callbacks hold no permit
(image_requests/cpu.rs lines 106–125, baseline above).

| Intersection | Check |
|---|---|
| Budget × deadline | Last event is Started with an on-time reply behind it. Do not expire until Empty. An expired set stays fixed across later arrivals |
| Cancellation × refill | Flood late replies and cancel the last peer. Drain before new submissions, retain the six-position bound and resume deferred work |
| Disconnection × fairness | Thousands of immediate failures yield after the budget. Another owner progresses |
| Callback × inline | One-worker nested publication, two occupied permits, dropped task and racing claims. No starvation or double release |

### §1.2 Step ③. Document-relative image URLs

For [Computed background URLs §4](2026-12-computed-background-urls.md)
use the existing PipelineResult::api_base_url at each read, including
a synchronous read immediately after a history write within the same
callback. Never freeze the base at bracket entry. Relative base href
values use the same result as other callers and change with them in
[Document base §5, c2](2026-12-document-base-url-umbrella.md).
Pass it into the shared winning-value computation when there is no sheet
base or location. Preserve sheet precedence and scope any cached result
to its actual base. No retry against a different base after a failed join.
Only a resolved absolute URL from a nonempty, non-fragment-only reference
can enter acquisition. Preserve original positions for all other values.
Include the effective base in render and screen comparisons, including a
pushState without DOM edits. Recompute style and demand and repaint on a
change. The remaining getComputedStyle work stays
with the base and style-read programs.

### Step ④b. Demand and the writer

Supply the step with the next attempt and URL and a lookup of the original URL for retries.
Deduplicate by computed source and original slot across all sites.
Compare full keys in the document bucket. Keep logical pseudo edges on
the origin by kind and index. Record before versus after at creation in
the style pseudo pass. Destruction of a temporary box drops only the
physical binding. Match a continuing use to its original attempt first,
including a terminal result. After exact matches, pair disappearing
and arriving slots one-to-one within the same origin, kind and full key.
An added edge without a departing counterpart is a new use. Attach new
edges before retiring absent ones. Remove logical edges on destruction
or adoption of the origin. Queue final releases even if no box survives.
Move the background fixture through this same batch with supplied pixels.

| Intersection | Check |
|---|---|
| Base × winning value | Relative inline URL, linked sheet, empty, fragment only and failed join. Change only history path and observe the new inline URL and unchanged sheet URL |
| Source × slot | Track shared by two cells, reorder around a gradient and remove one cell. Keep surviving edges |
| Generated source × completion | Replace both pseudo entities during a pending attempt. Preserve the logical uses and reject the old physical bindings |
| Adoption × last use | Release the old document's last edge and select afresh in the new document |

### §1.3 Step ①. Subscription registration

Use the broker registration split after its callers have migrated.
Begin sends the request once. Finish consumes its acknowledgement and
installs the subscription. Synchronous subscribe_fetches waits between
those two operations. Expose registration of the reply receiver with
Select. Keep the smaller of 500 ms and the remaining start budget.
Unregister on abandonment, timeout and late acknowledgement. Check
family liveness before granting a sender.

| Intersection | Check |
|---|---|
| Reply × retirement | Close before acknowledgement and during handoff. A late answer cannot grant a usable sender |
| Time × retry | Drain buffered replies first. Retry within the original budget. The next registration succeeds after abandonment |
| Blocking × active | Both modes produce the same private FIFO and cleanup. Local-only work skips registration |

## §2. Owner and departure

The retirement order below applies on every terminal path. Take the owner
out of the pipeline and invalidate its live token first. Withdraw deferred
rows, pending registrations and unclaimed jobs. Remove live fetch mappings
and cancel their ids through the subscription. Then drop the receivers,
subscription and finally the selected broker lifetime. Keep this sequence
in an idempotent owner operation with a Drop fallback for abandoned
construction and unwinding. Place the owner before the broker in field order.
A running conversion retains its own permit and byte charge until exit.
Late notices cannot reach a replacement, even with identical entity numbers.

| Owner and transition | Existing path and retirement point |
|---|---|
| Top-level replacement, including error page and cross-document history | content/navigation.rs replace_document calls unload_with_frames before installing the next pipeline. Retire in pipeline/document_end.rs destroy after unload callbacks. commit_document updates history later |
| Top-level close and channel loss | content/message_dispatch.rs unload_with_frames for shutdown. content/event_loop.rs run_event_loop calls destroy_all and destroy on disconnect |
| Same-thread successful replacement | content/iframe/lifecycle.rs try_load_iframe_entity takes the old entry only after load_iframe succeeds. unload_entries calls unload then destroy. Activate the new owner at register_iframe_entry before the first published list |
| Same-thread disconnect or remove and reinsert within one turn | retire_iframe_connection removes the old entry. destroy_iframe_handle calls destroy without events. run_frame_turns checks is_current before dispatch, even before reconciliation. Parent teardown reaches the same exits through unload_frames or destroy_all |
| Separate-thread replacement, disconnect or parent exit | In 3c, content/iframe/thread.rs handle_navigate unloads before replacement. iframe_thread_main unloads on Unload and destroys on loop exit, including Shutdown and disconnect. The parent joins the retired thread. Reject old deliveries by navigable and document generation |
| Inline owner and one-shot result | In 3c retire on replacement, application exit and capture return, including deadline expiry. Returned lists retain their blobs |
| Same-document step, abandoned candidate, deferred lazy load or retained frame after unsuccessful load | Preserve the active owner. Discard only the candidate's resources. beforeunload alone has no retirement effect |
| Forced tab close after the five-second grace period, including before loop entry | app/tab_close.rs leave_behind ends the network family. Apply the revocation below even if the script thread never returns |

### §2.1 Step ②b. Forced close during publication or active work

Separate the authority to end a document from acquisition failure.
For forced close, put revocable ownership of both drivers' queued
payloads under the existing family lifetime. Use weak cleanup handles
beside the existing broker targets, pruned on owner exit. Check liveness
under the same synchronization at attachment, job claim and result
deposit. End detaches the handles, closes deposits and drops unread
payloads outside the family lock. Use the existing completion queue with
revocable payload slots. A queued notice alone cannot hold a blob. Apply
the same rule to queued bodies and unclaimed local inputs. A running job
releases its byte charge and permit at exit. Neither the ECS of a stuck
thread nor values already on its stack can be destroyed remotely.
Under the family lock only invalidate and detach. Never take queue,
cancellation or job locks or run destructors under that lock. Reclaim
unread Response and Finished payloads as well as unclaimed inputs. Send
a payload-free terminal notice through the existing CPU receiver even if
the last local job is still running. A blocking step exits on revocation
without waiting for a worker acknowledgement or sender disconnection.

| Intersection | Check |
|---|---|
| Revocation × final job | Block publication on one running local job. Retire and verify prompt exit, then release the worker and verify its permit |
| Delivery × forced close | Race a queued body, unread pixels and a new submission with retirement. Reclaim queued charges and prevent new starts |

The normal paths converge at destroy for both active owners in 3b.
For these paths this updates the sequencing in §7 of the umbrella. Queuing navigation in the [window load program](2026-12-window-load-waits.md)
must preserve the same commit and destruction boundaries. A queued intent
has no authority to retire the outgoing document.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Backgrounds 3 §2.1, §2.3, §2.11.1–2 | layering, background-image, root-background, body-background | Effective URL layers and propagated canvas | §1.1 selection | Partial, existing paint sites | yes |
| CSS Values 4 §4.5.1.1, §4.5.2, §4.5.4 | local-urls, url-empty, url-processing base 4–5 and fetch 1 | Effective base and skipped inputs | §1.2 computation | Partial, render inputs | yes |
| CSS Tables 3 §5.3.2 | Track backgrounds | Group, row, cell | §1.1 selection | Partial, existing row tracks | yes |
| CSS Images 3 §2 | image-values | Loading and decoded layers | §4 publication | Partial, supported decoders | yes |
| CSS Images 4 §2.3 | fetching-images | Consume bytes | §4 driver | Partial | yes |
| HTML §2.1.2 | Critical subresources | CSS image | §4 loading | Partial | yes |
| HTML §7.3.1.6 | Destroy a child navigable | Frame disconnect | §2 retirement | Partial | yes |
| HTML §7.5.9, §7.5.10 | Unload and destroy | Replacement and shutdown | §2 retirement | Partial | yes |

Verified the CSS headings on 2026-12-28 with webref, including
[URL processing](https://drafts.csswg.org/css-values-4/#url-processing),
[Drawing cell backgrounds](https://drafts.csswg.org/css-tables-3/#drawing-cell-backgrounds),
[image values](https://drafts.csswg.org/css-images-3/#image-values),
[fetching images](https://drafts.csswg.org/css-images-4/#fetching-images)
and [canvas propagation](https://drafts.csswg.org/css-backgrounds-3/#special-backgrounds).

### §3.1 User-input touch audit

Style URLs, redirected sheet bases, data URLs and remote bytes use the
[computed URL](2026-12-computed-background-urls.md) and request driver
checks. Retain parser limits, checked size arithmetic and decode accounting.
Keep URL contents out of diagnostics. Bound event consumption per turn.

## §4. Screen publication and active turns

### §4.1 Step ④a. One publication boundary

Combine the initial list in pipeline.rs,
re_render in lib.rs, the post-observer and frame-load rebuild in
content/mod.rs and the first scroll wrapper in content/scroll.rs at
one mutable screen list builder in elidex-shell. No production screen
builder bypass remains. The offset patch on an existing list builds
nothing. Keep screen/check.rs diagnostic replay read-only.

Preserve initial caret visibility and zero scroll, and the existing
caret and scroll inputs elsewhere. This extraction adds no pass.

| Intersection | Check |
|---|---|
| Caller × paint | Replay initial, ordinary, post-observer and first scroll builds. Compare pixels and pass counts with the base |

### Step ④b. Refresh before selection

Enable only the hosts in §0. Do not call re_render from list construction.
On a changed input reuse an existing valid Open pass or run at most one
Open pass as for a synchronous geometry read. Update dimensions, clamp
the offset and echo the result before building the list. For the first
scroll check the refreshed extent before deciding whether it moves.
Never repeat Done transition starts or observer callbacks in the builder.
After callbacks compare the live effective base with the one used by
the last list. Schedule the next draw on mismatch even when the frame
set is unchanged and the next turn would start idle.

Obtain a current publication before reading demand. Reuse the pass
just finished when entering directly from publication. After callbacks
or a scroll rebuild check live inputs again, including authored children,
generated revision and effective base. Refresh stale style or geometry
before selecting. A synchronous layout read can have published a newer
pass. Compare its stamp on the next draw without fetching on the read.
Distinguish a valid pass that cannot be retained across frames from
invalid geometry. An active animation can prevent retention. Never
retry publication in a loop merely because it cannot be retained.

Reconcile once before the list using the final style, geometry and
fragment publication revisions, effective base and live child membership.
An empty cell gaining a child changes demand even without new box
coordinates. A style-only publication can change demand with retained
layout. Preserve the current binding set on an unchanged stamp.
Step ④a records sites while painting. Determine absence from that same
walk so generated and animated styles, canvas and tracks need no separate
query or marker. Only a current publication can establish an empty batch.
Unknown requires a walk. Even an empty batch releases the previous uses.
Keep the added cost within 1% of list construction on 2,000 boxes without URLs.

On 2,000 boxes with zero or one URL, a separate computed-style query
took 3.22 or 3.09 µs. Looking up a preinstalled marker took 0.015 or
0.112 µs before maintenance costs. The single walk took 1.003 or 0.997
times the original list build time, respectively, and 1.016 times with
2,000 URL sites. In a trial including reconciliation, 2,000 sites added
0.333 ms to a plain list build (median of 16 paired samples).

### §4.2 Wait and turn

Compute the minimum deadline and connection eligibility first. Omit
idle endpoints. With 100 children and their parent the fully busy case
has at most 203 endpoints including the browser. Borrow receivers only
for the local wait and drop the wait set before dispatch.
Keep the existing Select. Register the browser input, live registration
replies, image subscriptions and CPU receivers of the page and each
current same-thread child. Include their earliest deadline in the host
minimum with the existing 100 ms cap and deferred work priority.
Use ready_timeout and then try_recv, checking browser input first.
Readiness reserves nothing. Drop wait borrows before dispatch, retry
spurious readiness against the original deadline, and remove drained
disconnections. Only runnable residual work forces an immediate next turn.
Pending replies alone wait. An image-only wake never advances animation
before its scheduled tick or moves the deadline when pixels change. An arrival
between checking and waiting remains in its receiver. Preserve the
existing shutdown scan and message ordering.

Run the same finite step in task_turn.rs run_turn for each current
document, including a page with an empty script queue. For image-only work save just the previous paint revision before consuming
notices. Leave idle documents alone. Keep the full comparison when script
also runs, preserving an already dirty image revision. Validate the live owner,
connection and ImageAttempt. Batch matching results in the ECS writer.
Publish one paint revision for changed pixels, compare it in RenderInputs
and request one update for the owner. Ignore stale replies. An img
natural-size change still fails the dimensions check and requires layout.
A CSS completion alone leaves Screen::current true on a retained screen.
No CSS consumer delays window load. Never drain during rendering.

### §4.3 Child lifetime and delivery

Check is_current when gathering wait sources and deadlines, entering
the child turn, considering pending renders, drawing a child and
publishing its list through the registry. Work leaving a queue also
checks iframe_connection_check before starting. An invalid connection
cannot draw or start work while awaiting retire_iframe_connection.
Retire at the exits in §2. A child can change its independent list in
a turn that also paints the parent.

| Intersection | Check |
|---|---|
| Observer × bottom scroll | An observer shrinks a page after clamping. The previous list used old boxes. Use the new bottom offset and new boxes with zero extra passes on valid Open or one otherwise |
| Base × callback | An observer calls pushState after the render decision with no frame changes. Check the next paint and a synchronous read inside that callback |
| Animation × immediate failures | Drain many 64-operation batches. Count ticks, passes and selections against the scheduled times, including pixel updates between ticks |
| Wait × idle | Measure 100 idle children, then one ready child. No form snapshots on image-only wakes |
| Intake × work budget | Browser shutdown and reply together, arrival during wait registration, one event left and an idle sibling. No lost wake or starvation |
| Publication × callbacks | Change an empty cell in a load handler, force a layout read, change the URL in the same slot and trigger the first scroll wrapper. Check the first returned list |
| Connection × render | Remove and reconnect a child with pending paint before rescan. No old request, paint or delivery |
| Forced close × CPU | Hold a thread before loop entry or in script. End its family with unread pixels and queued work. Check reclaimed charges and rejection of later starts and results |
| Dimensions × revision | Same-size replacement repaints. A natural-size change reruns layout. A CSS completion keeps current geometry |

### §4.4 Additions to the umbrella acceptance cells

Use pipeline/author_background.rs and real frame loops. Count operations
and publications as well as pixels. Use a controlled clock for deadlines.

| Cells | Additional cases |
|---|---|
| B1–B4, B8 | A → B → A within one publication adds no request. Remove the last A across publications then return to A with a fresh attempt. Re-select on adoption into another document. Reuse entity numbers and deliver stale notices |
| B2, B6 | Measure equivalent style recomputation with retained layout. The current full style comparison can invalidate layout on URL changes, so inject a changed URL with retained layout separately. Count selections during an unrelated animation and on paint-only completion |
| B6, B7 | Release just img or just CSS while the other reference remains. Check writer revision, request and conversion counts, and load ordering |
| B10 | Regenerate both before and after while pending and again after settlement. Check logical continuity and both physical replacements. Insert a gradient before a settled layer and verify one-to-one continuity, then add another use. Remove the origin during conversion |

## §5. Other hosts

In 3c carry forward each document's request source and lifetime. Require
generation-checked picture delivery from the
[frame display-list program](2026-12-frame-display-lists.md) before
enabling a separate-thread child. Its current parent discards Picture.
Use the child's own wait set and the established parent delivery path.

For inline operation use the host event-loop proxy and pump_inline_tasks.
Include buffered arrivals when attaching the host and the earliest deadline
in the next wait. In finish_static_tasks start one absolute 30 s budget
on first demand. A blocking capture inside the pool can claim work inline
as in §1.1. Wait for the latest generation's terminal revision in the
returned list. Replacement never extends the budget. Keep the existing
32 script-message turns independent of image waits. Report incomplete
capture and return the last painted list at expiry.

In each paged builder skip the blank page before invoking shared
selection. Use the current page generation in the interleaved builder
and the same unfiltered geometry as the precomputed walk otherwise.
Read before geometry is reused. Resolve through a temporary read-only
view of ready entries by full computed key. Never substitute by index.
Leave screen subscriptions intact. Print creates no requests.
