# Parsed image requests and decode accounting (B3 PR 2a)

Draft, 2026-12-27. Baseline `6ae374d89`. Implements the parsed publication
part of [Document images §§5–7](2026-12-document-images.md). PR 2b follows
immediately and replaces the load-scoped map with the document table.

## §0. Publication and ownership

Keep `elidex-navigation/src/loader.rs::publish_document` as the barrier.
Have `load_images` collect `resource.rs::extract_image_sources` once in
document order, skipping absent and empty src values. Resolve each src
against the accepted document URL. The request is built by
`make_get_request` unchanged. An invalid join settles just that use.
Do not reinterpret a failed relative join against a non-hierarchical sheet
URL as an unresolved reference awaiting the document base in PR 3.

In navigation module `image_requests.rs` (NEW), keep the base URL once
and resolve one original source at a time as a window position opens.
Keep ordered rows with a representative source index, dependent entities
and one result. Index rows by a process-randomized hash of the resolved
URL including fragment and effective conditions. On a hash hit resolve
the representative again against the shared base and compare the full key.
Keep distinct rows on collision. This shares the base without relying on
hash uniqueness. Retain no expanded URLs in the index. Persistent key
storage is linear in total nonempty source bytes plus one base. Only
bounded in-flight work and temporary comparisons need expanded URLs.
Preserve first occurrence order and document isolation.

Only the owner thread mutates the DOM. After every row settles, insert a
clone of the shared ImageData on each matching successful element, leave
failures empty and drop the index and rows. Keep canvas, layout and paint
readers unchanged. PR 2b moves the sole binding and result writer into ECS.
No background request starts in 2a. Delete `resolve_and_fetch_binary`,
`decode_image`, `fetch_and_cache` and `fetch_background_images` from loader.rs.
Move the four direct decoder tests (PNG, JPEG, corrupt and empty) from
loader.rs to the new decoder module with their assertions. Keep the text path. Replace the helper call in shell's
`pipeline/author_background.rs` with publication tests. PR 3 restores
background coverage through the public pipeline.

## §1. Using the broker after T1, T2 and A3

Use the shipped fetch subscription (#1452).
Landing requires CS's bounded WebSocket and SSE forwarding turns so the
broker returns to fetch admission and expiry under continuous traffic.
Navigation uses the existing subscription interface.
Add the workspace crossbeam-channel dependency to navigation for the
receiver and wait set. Keep document, script, WebSocket, SSE and worker
traffic on their existing handles.

The synchronous publication call owns the document incarnation, a borrow
of its main handle and at most one live FetchSubscription. The subscription
itself identifies the sibling. Never use a client id as a document id.
During publication a child document creates only the image subscription
from the handle it is given. It does not read the lender's inbox or need
an extra document registration. Finish the subscription before publication.

Call NetworkHandle::subscribe_fetches only when the first transport row
enters the six-position window. Skip registration for local-only loads.
Use the smaller of 500 ms and the remaining start budget. A registration
Timeout permits another registration within that budget. Recheck the
deadline before submission or retry. On expiry fail that row and let the next row
use its own deadline. Disconnected ends transport work for this document.
Registration creates a distinct same-family client. Dropping the subscription
unregisters only that sibling. Leave family retirement to the tab owner (#1454).

Synchronous publication has no user cancellation input. An ended
family disconnects the receiver. Fail remaining transport work and finish
accepted bodies and local jobs. CPU-only work runs to completion. On
internal driver failure invalidate the incarnation, cancel outstanding
ids, drop the subscription and withdraw unclaimed jobs. Running jobs
release their permits on exit and discard stale results. PR 2b's document
table will receive retirement from the content turn and withdraw work.

Set an absolute start deadline 30 s after each submission attempt begins.
The broker alone arbitrates assignment against expiry. Under T2 (#1475)
each client has up to 64 starts, the broker has 256 by default and the
process admission budget spans brokers. Eligible clients take turns within
a broker, FIFO within each client. Six document positions do not reserve
network capacity. A full queue or process budget can reject before start.

| Observation | Action for a live matching attempt |
|---|---|
| submit returns SendFailed | Apply the pre-start refusal rule. No event follows for this id. |
| submit returns an id | Map it before reading events. No response timer yet. |
| NotStarted | Settle the expired queued attempt once. |
| Response with error | Before Started apply the refusal rule. Otherwise settle failure once. |
| Started(id, at) | Set the response deadline to the reported timestamp plus 30 s, even on delayed delivery. |
| Complete successful response | Clear the timer and hand the body to conversion. |

On a pre-start refusal with other fetches outstanding, retain the row's
position and return it to the front of the queue in source order. Wait
for a peer to settle (including timeout) before resubmitting one deferred
row. Several outcomes in one drain need only wake one row. Once no peer
remains, process the deferred rows one at a time. A refusal with no peer
is terminal. Deferral itself never wakes another row. Keep CPU work moving.

T1 (#1466) runs fetches as tasks on the network runtime. Started records
assignment before task execution or connection acquisition. Under A3
(#1476) the pool orders eligible waiters for reusable connections and dial
capacity inside the transport deadline. An independent key can progress.
The owner's response deadline includes this time. Neither capacity nor
connection waits reset either timer. Never retry a started fetch.
This supersedes the caller capacity protocol and decode timeout in
[the umbrella §5.1](2026-12-document-images.md#51-admission-and-completion).

### §1.1 Progress without a frame

Reserve one of six document body positions before dispatch, including
local data URLs. Keep at most
six fetches in flight. Hold the position through CPU queueing. On actual
worker start, return the position and wake the owner even if no job has
finished. Discard also returns a held position exactly once.

Record (incarnation, generation) before submission. Drain the single
FetchSubscription::events FIFO with try_recv, including synchronous mock
events. No renderer reply buffer is involved. After each submission or
cancel, resume draining. Ignore stale ids. Empty permits waiting.
Disconnected follows queued events. Remove that receiver from the wait
set and fail outstanding and unsent transport work once. Continue local
data URLs and accepted bodies.

Confine receiver access to one navigation function for polling and
waiting. Use crossbeam Select over the FIFO when present and CPU
notifications with the nearest response or broker silence deadline.
Consume the selected event, drain again and refill before sleeping.
Select directly on the shared permit channel when unclaimed jobs remain.
Remove a job from the inline candidates before attempting to claim it.
Retain wakeups for starts, completion and permit release.

For an id with no Started, NotStarted or Response, guard against broker
silence at its start deadline plus 30 s. Drain queued events first. If
any such id is still silent at this guard, treat the document's entire
transport as disconnected and drop the subscription. This is a broker
health check. The broker alone decides whether a start met its deadline.
A delayed assignment at 29 s still carries its original timestamp.

Sample the clock before each poll. For both timers use the sample from
the final empty poll. Expire only started ids still awaiting a response
when applying the response timer. A complete
reply present during that drain wins even at equality or after delayed
observation. Freeze the expired set at Empty before issuing any cancels.
Cancel those ids and drain again. Complete body receipt
removes the deadline before CPU queueing. A silent transport cannot hold
publication beyond the response timeout once the owner runs. Ignore late
and duplicate events after the first terminal transition.

With A3, waiting for a connection consumes response time. For example,
if another client holds one of six HTTP/1.1 connections for 20 s and
seven images each take 16 s, the sixth can finish no earlier than 32 s
and miss its 30 s deadline. Sequential requests could all succeed.
Track this difference under `#11-request-timeout-counts-capacity-wait`
(CS, 2027-01-31). Keep six positions without origin-specific throttling
or retries of started requests. Local data URLs use the same CPU service and existing parser
without a transport timer. CPU queue delay and conversion never expire.

### §1.2 Decode and allocation lifetime

Use lazy process statics for the two CPU permits and shared byte account.
Navigation owns no dedicated threads. Rayon uses the current pool inside
a worker and its global pool otherwise. The two permits limit concurrent
jobs, independently of the configured thread count. Publication waits for
its results. Process exit does not guarantee completion of abandoned work.
Each owner keeps its own unclaimed jobs. A scheduled closure holds a weak
reference. The owner may claim work inline with the same checks. Never wait for work
queued behind that thread. No queued closure owns a permit. When both
permits are busy, a release wakes eligible owners. A job never waits for
another job. Claim or cancel queued work once, including when an inline
claim races a scheduled closure. Workers own inputs and a completion
sender. Use catch_unwind inside both the Rayon closure and the inline
entry, enclosing claim and execution. Never let a job panic reach Rayon's
default panic handler. A single completion guard settles failure on unwind
or submission failure. Return the body position once on start or discard,
the permit once on exit, and untransferred bytes on drop. No worker
borrows a document. Keep all completion and cleanup paths non-panicking.

In navigation's `image_decode.rs` (NEW), select PNG, JPEG, GIF or WebP
statically. Bound preparation before reading headers. Return prepared
input and dimensions. Check both multiplications in width × height × 4,
output limits and decoder working space before allocating. Reject unsupported
headers or exceeded budgets under §4.1. Reserve with a checked atomic addition against
the shared account. Refusal settles only this attempt. Never wait for a
previous scene or another document to free memory. Consume prepared input
once, convert into RGBA8 without another full RGBA copy, verify dimensions
and length, and transfer the non-cloneable reservation into an immutable
owner implementing AsRef<[u8]> for Blob::new. Blob clones share that owner.
Final drop refunds once, including failed sends and stale delivery. Drop
an untransferred guard on any error. Retained scenes remain charged.

## §2. Coupled invariants

The four axes are document identity, terminal state, progress and allocation
lifetime. Check each intersection on both failure and success.

| Pair | Required behavior |
|---|---|
| Identity × state | Accept only the matching incarnation, attempt and fetch id. A second document can reuse entity numbers safely. |
| Identity × progress | Client retirement withdraws only its waiters. Other owners and the script drain keep progressing. |
| Identity × allocation | Document-local joins share one immutable output. Concurrent documents share only the account and CPU service. |
| State × progress | Exactly one terminal transition releases logical capacity. An unanswered transport expires. CPU completion has no timer. |
| State × allocation | A late successful send after internal failure releases the payload on discard. A worker still writing retains the reservation. |
| Progress × allocation | Never wait for live pixels to disappear. On refusal continue to a smaller request. Wake queued work when a real permit returns. |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| HTML §4.8.4.3.5 | Steps 14 and 15 | Parsed source, URL or failure | §0 source collection and joining | Partial, parsed src | yes |
| HTML §4.8.4.3.5 | Step 21 | Construct the request | §0 make_get_request unchanged | Partial | yes |
| HTML §4.8.4.3.5 | Steps 27 and 29 | Eager or disabled scripting | §0 publication and §1.1 settlement | Partial, retain publication barrier | yes |
| CSS Images 4 §2.3 | fetching-images | Byte stream | §1.2 shared decoder | Partial, CSS caller in PR 3 | yes |
| CSS Images 3 §2 | image-values | Loading, decoded or failed | §1.1 terminal result | Partial, supported formats | yes |

[HTML §4.8.4.3.5](https://html.spec.whatwg.org/multipage/images.html#updating-the-image-data)
step 21 is the request construction step.
The request is built by `make_get_request` unchanged.
Steps 27 and 29 govern load delay. Settling all parsed
sources before publication preserves existing behavior. Dynamic selection and event timing remain under
`#11-img-dynamic-image-request`. [CSS Images 4 §2.3](https://drafts.csswg.org/css-images-4/#fetching-images)
and [CSS Images 3 §2](https://drafts.csswg.org/css-images-3/#image-values)
describe the future shared consumer. No CSS load delay is introduced here.

### §3.1 User-input touch audit

Source attributes, accepted document URLs, redirects, data URL payloads and
response bytes are untrusted. Keep existing URL parsing, and
redacted diagnostics. Preserve both checks in elidex-net's data_url.rs.
Before allocating, bound header work, validate dimension products and check
conversion space. Require the format adapter to account for decoder buffers
as well as pixel conversion. A codec hint alone cannot establish a hard cap.
Test each supported decoder with injected low limits before enabling it.
A malformed source or rejected body leaves its dependents without ImageData.

## §4. Memory trial before implementation

On macOS arm64 at `2e8452841`, one fresh release test process per row
loaded a local HTML fixture and requested its images from loopback HTTP.
The JPEGs are 40 distinct synthetic landscapes at 4000 × 3000. The repeat
page uses the first one 40 times. The PNG is a solid 9000 × 8000 RGB image.
All sizes below are bytes. Ready counts elements with ImageData at the
publication boundary, before layout. It does not measure painted pixels.

| Page | Loader | Ready | Peak RSS | Peak reserved | Live RGBA | Body batch | Header/job | Scratch/job |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Distinct | Current | 40/40 | 1,968,226,304 | — | 1,920,000,000 | 709,540 | — | 36,000,000 |
| Distinct | Bounded | 40/40 | 2,004,189,184 | 96,000,000 | 1,920,000,000 | 1,411,977 | 711,028 | 36,000,000 |
| Repeat | Current | 40/40 | 1,475,444,736 | — | 1,920,000,000 | 696,822 | — | 36,000,000 |
| Repeat | Bounded | 40/40 | 92,995,584 | 48,000,000 | 48,000,000 | 696,822 | 698,310 | 36,000,000 |
| Flat PNG | Current | 1/1 | 511,246,336 | — | 288,000,000 | 230,542 | — | 216,000,000 |
| Flat PNG | Bounded | 1/1 | 511,557,632 | 288,000,000 | 288,000,000 | 230,542 | 151,504 | 216,000,000 |

The current loader decodes sequentially with no separate reservation or
header stage. The prototype groups equal sources, fetches serially into
batches of at most two, probes dimensions, checks the batch against live
bytes and decodes in parallel. It opens the header again in the worker.
The reservation column counts only in-flight output. The body column is
the largest sum of compressed payload lengths held for decoding, excluding
broker buffers. The full six-position backlog still needs measurement.

RSS comes from the OS high-water mark. Live bytes count unique blob ids,
including memory the OS can compress. The allocator probe records peak
net Rust requests on the decoding thread from decoder preparation onward.
Header shows the peak through preparation. Scratch estimates peak bytes
above final RGBA size over the full decode and conversion. These overlap.
Neither includes allocator overhead or native allocations outside Rust.

Main has no process-wide decoded image limit. With the new 2 GiB limit,
some images on pages exceeding that budget may no longer appear.
See `#11-decoded-image-memory-pressure` in the [umbrella follow-ups](2026-12-document-images.md#73-follow-up-scope).

Keep 512 MiB per output and 2 GiB across reserved and live output in one
renderer. The distinct page leaves 227,483,648 bytes for other outputs.
Concurrent decoding raised peak RSS by 35,962,880 bytes there. Sharing
removed 39 duplicate allocations on the repeat page. Keep two CPU permits,
16 MiB for header preparation and 512 MiB for conversion per job. Output
limits alone cannot bound RSS. Verify scratch enforcement on other formats,
full queues and concurrent documents before shipping.

### §4.1 Preallocation checks by format

These are proposed conservative byte ceilings for the adapters. Validate
the allocation sites against the pinned codecs before enabling each path.
Recheck on dependency upgrades. The measured peaks above describe a
prototype and cannot establish these bounds.

Use a borrowed, bounded scan of the input before constructing any decoder
that allocates. Use only container, frame and scan headers and a chunk
walk to obtain dimensions, channels, sampling, first scan layout, frame
rectangles and compressed lengths. Never decode entropy in the probe. Check nested dimensions against the
actual payload, including VP8 dimensions inside a larger container. Reject
inconsistent sizes, truncated lengths and overflow before allocation. Use
checked integer arithmetic throughout, including rounding, offsets and
conversion to usize. Reject if preparation H exceeds 16 MiB or work S
exceeds 512 MiB. Charge the final 4P output separately. Count any earlier
RGBA buffer still live as scratch.

- P = canvas width × height. F = first frame width × height, P for still
  images. W = larger canvas or frame width rounded up to 32. L = bounded
  compressed input length after skipping ancillary payloads. K = 1 MiB
  reserved for fixed codec state, palettes, small tables and I/O buffers.
  Enforce K as a ceiling, including transient copies. H is included in S.
- D = bytes per decoded pixel times P for an intermediate that cannot be
  moved directly into the final RGBA8 blob. Use zero for direct RGBA8,
  1–3 for 8-bit gray, gray-alpha or RGB and 2, 4, 6 or 8 for 16-bit data.
  For PNG add D using the decoder's expanded color type after header
  preparation, before allocating pixels. An ignored tRNS must not hide RGB.
- JPEG C is the number of encoded components. For sampling factors hᵢ,vᵢ,
  let X and Y be the counts of padded MCU columns and rows, rounding up
  by 8 max(hᵢ) and 8 max(vᵢ). For non-interleaved scans use the
  conservative grid ceil(width / 8) by ceil(height / 8). B = 64XY Σ(hᵢ vᵢ) samples. J = 1024CW covers MCU rows,
  upsampling and borders for factors 1–4. In zune-jpeg 0.5.15 the padded
  stride is at most W. Allow 64W bytes per component for raw coefficients,
  16W for adjacent rows, 128W for the first upsampled row and 512W for
  upsampling (ratio at most 16, adjustment at most 2). Include another
  128W during horizontal resize and 18W shared for temporary rows.
  This gives 848CW + 18W ≤ 866CW before rounding up. Count the full
  coefficient grid separately for progressive or split scans. Skip unused metadata before the first
  SOS. Count the retained input copy in H. Between scans zune-jpeg
  copies ICC payloads into chunks. The pixel path never calls
  `icc_profile()`, so it never concatenates them. Allow L for their data.
  Count byte pairs FF E2 after the first scan header as an upper bound N
  on APP2 markers, without interpreting entropy. Reserve 96N for the
  chunk vector (32 bytes per descriptor, up to twice the count after
  growth plus the previous capacity during growth, initial slots in K).
- For WebP let Q = frame area padded to 16 on each axis. V = 2Q + 256W
  covers VP8 YUV planes, macroblock row and borders. T = 16 × ceil(frame
  width / 4) × ceil(frame height / 4) + 4W covers VP8L predictor, color
  transform and entropy maps and row expansion.

**VP8L exception.** As on main, the check excludes Huffman table
allocations in lossless frames and compressed alpha. Counting the groups
would require decoding the entropy image. Stop at the container and frame
headers. The 512 MiB check covers the terms below and does not cap total
VP8L memory. Track this under `#11-webp-lossless-tables-not-bounded`.
Owner L1. Re-eval-date 2027-03-31. Close when the codec enforces an
allocation ceiling or the reader can pass one through to the codec.

| Format and first-image branch | H | S including H |
|---|---|---|
| PNG, noninterlaced or Adam7 | K + 16W | H + D + 128W + 2L |
| APNG default image | Same as PNG | Same as PNG, decode only the default image |
| JPEG, all components in one sequential scan | K + L | H + D + J + L + 96N |
| JPEG, progressive or split sequential scans | K + L | H + D + J + L + 96N + 2B for i16 coefficients |
| GIF, direct full-width rows | K + 4W | H + 8W + 2L |
| GIF, offset or partial frame | K + 4W | H + 8W + 2L + 4F |
| WebP, VP8 | K | H + D + 2L + V. Add F for raw alpha or 5F + T for compressed alpha, including ALPH after VP8 in an extended still |
| WebP, VP8L | K | H + D + 2L + T. Add 4F for opaque output. Use the simple VP8L alpha bit or the extended VP8X flag |
| Animated WebP | K | Corresponding frame bound plus 4P for the canvas and 4F for the frame, plus 3F if VP8 also materializes RGB |

Require bounded row and chunk buffers. Skip PNG ICC and text chunks
(including XMP), GIF application and comment metadata and WebP ICC,
EXIF and XMP without expanding or collecting them. Preserve rendering
control records. Count any retained chunk copies in L and enforce the
buffer terms above before decoding. Use a streaming view when skipping
chunks so filtering itself cannot materialize a second uncharged input.
Review the image 0.25.10 JPEG input copy, zune-jpeg 0.5.15 MCU storage,
png 0.18.1 row buffers, gif 0.14.2 frame path and image-webp 0.2.4
frame and canvas lifetimes. Tighten adapters or raise the relevant
formula if an allocation escapes the bound. Decoder limits alone are
insufficient.

A full-frame 9000 × 8000 animated VP8L WebP needs at least 576,000,000
scratch bytes for the frame and canvas alone. Refuse it before decoding
even though its 288,000,000-byte output fits. The flat RGB PNG of that
size in §4 has no animation canvas and remains within budget.

## §5. Acceptance before landing

### R2 publication matrix

| Input | Expected at publication |
|---|---|
| HTTP 200 or 404 with valid PNG | Display at decoded dimensions for both statuses |
| HTTP 200 or 404 with empty or corrupt bytes | No image and one terminal failure per distinct key |
| Redirected document with relative src | Resolve against the final document URL |
| Two distinct initial URLs redirect to the same image | Keep separate attempts keyed before redirects. Display both successful results |
| picture containing img with src and srcset | Use the img src |
| Only srcset, absent src or empty src | No request and no published image |

### Driver and resource tests

- R1 and R2. Check joins and isolation across bases, request conditions,
  documents and failures. Exercise the status/body regression matrix through
  publication. Check data URL raw payloads at 2 MiB and one byte over,
  including base64 input. Preserve both raw and decoded checks. Repeat in 2b.
- R3. Submit over 256 sources. Compare 100 independent images with one and
  six fetches across frames for publication latency and order. Use the
  response-dependent fixtures in the test inventory. Inject a tiny budget and show the next
  smaller request succeeds. Submit more than 65 requests across mixed
  clients with quick responses and enough distinct origins. Require all
  to complete and another client to progress while the backlog exists.
  Cancel and retire clients under saturation in a separate run. Hold one same-origin
  HTTP/1.1 connection and submit six large images. Release the held slot
  before the deadline and require all six to finish with prompt responses.
  Use a connection holder with a longer timeout to keep all slots
  occupied past 30 s. Require one expiry and no remaining waiter.
  Exercise the 20 s hold and seven 16 s images from §1.1 with a controlled
  schedule. Compare against sequential success and assert sixth expiry.
  With one admission left, admit A and delay refusal notices for B–F.
  Require six successes in sequence. Test the zero-peer case separately.
- R5. Repeat all six measurements through the real driver. Measure six
  queued bodies, PNG, JPEG, GIF and WebP scratch and simultaneous documents.
  Require equal initial success counts on the ordinary fixtures. Log explicit
  limit failures separately from malformed inputs. Count permits and
  charges after bad headers, overflow, refusal, submission failure, bad
  output, panic, internal failure during writing, lost receivers, retained
  lists and scenes, concurrent owners and parent/child publication.
  For each §4.1 branch, instrument peak preparation and conversion bytes.
  Report measured Huffman table bytes in a separate column for ordinary
  VP8L images. Compare the remaining allocations with the formula. Require
  measured use within each covered bound, a normal just-inside fixture to
  display and an over-limit fixture to fail before the relevant allocation.
  Include compressed metadata and the animated WebP example. Run publication
  inside a single-thread Rayon pool and from outside a fully occupied pool.
  Queue a local data URL, delay CPU availability beyond 30 s and then free
  it. Require publication in both cases. Withdraw an unclaimed job on internal failure and check body
  and permit recovery. Receive at 29 s and convert for 2 s without loss.
- R6. Use navigation test inputs for controlled time, registration waits
  and event ordering. Production mocks remain synchronous on real time.
  Model one available start in a
  driver fixture. Start A at 0 and B at 16 s and complete at 16 and 32 s. Under permanent saturation
  require one NotStarted at 30 s. Test assignment at 29 s with delayed
  notification past 30 s, and availability at exactly 30 s or later with
  no assignment. For a silent request started at 16 s expire at 46 s.
  A response queued at that drain wins, including after late observation.
  A reply after the empty drain loses. Verify one terminal release each.
  Race script replies, immediate send failure, wake disarm and duplicates.
  Verify these additional cases separately.
  1. Queue B's reply during cancellation of A. Deliver B before sleeping.
  2. Seven synchronous mock replies all settle on the subscription FIFO.
  3. On disconnect remove the receiver, fail remaining transport waits and
     finish data URLs and conversions without spinning.
  4. With all six body positions occupied, starting one worker alone
     dispatches the seventh request before the first completion.
  5. Count zero sibling registrations with no images or only data URLs.
     Simulate a 600 ms broker pause. A 500 ms registration timeout followed
     by successful registration yields exactly one request and image.
     A disconnected broker ends registration attempts immediately.
  6. Inject Response(Err) before Started and SendFailed separately. Check
     that each releases one position without arming a response deadline.
  7. Interleave a non-image fetch on the main handle with a subscribed
     load. Retire the image client and confirm independent progress and
     event routing. Repeat with a child frame and with family retirement.
     Use existing broker capacity tests for actual per-client saturation.
  8. Keep the receiver open without notices through 60 s. End document
     transport once. Deliver Started at 29 s but observe it at 31 s in a
     separate run. Complete before 59 s. Exercise expiry races at Empty.
  9. For four distinct R2 keys, hold the final 404 until the first three
     settle. Require no early publication and exactly one terminal outcome
     per key, including successes.
  10. Resolve 100,000 short sources under a 32 KiB common directory and
      count retained key bytes. Force equal hashes for distinct keys and
      verify exact joins for equivalent relative and absolute spellings.
  11. Panic during one decode in a real Rayon pool, then display the next
      image. Repeat inline. Check the position, permit and byte balances.
