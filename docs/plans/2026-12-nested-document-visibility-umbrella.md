# Nested document visibility propagation

L1 owns PM 1625(c), `#11-nested-document-visibility-propagation`. At base `72694a72`, child getters can report visible while the tab is hidden and children miss visibility events. Deliver the supported HTML §6.2 getters and event through two separately reviewed PRs.

## §1. State, identity and readers

Apply [CLAUDE.md, Side-store→component](../../CLAUDE.md) as revised at `6c095221`. Delivered visibility belongs to one Document, is Send + Sync, and contains no VM identity handle. Store it on the document entity; neither side-store exception applies. Keeping HostData.tab_hidden would associate state with a VM and make render selection depend on the script engine. Remove the VM scalar and setter, using the same document component behind both engine-independent ScriptSession getters and shell rendering reads. Initialize even a document without a navigable to hidden. Binding a wrapper/realm reads the bound document and never reinitializes it. The latest system input belongs to the traversable owner (ContentState), spans multiple document entities and survives replacement. Transport its value to the owning thread. SW coordinator ClientState.visibility, where maintained for a registered client, projects that client's delivered document value. It is never the initialization source. Update design chapter 9 §9.8.1 in both languages with these owners in slice 1.

| Baseline shell reader | Source after migration |
| --- | --- |
| animation/frame.rs:241, :258 | Document component for frame demand and advancement respectively; callers first check system opportunity. |
| content/iframe/render.rs:67 | Traversable opportunity for the child deadline scan, then each candidate's document component. |
| content/iframe/render.rs:95 | Traversable opportunity gates the whole opportunity; top's delivered state gates top participation separately. |
| content/iframe/render.rs:106 | Each live child's own delivered state in the frozen selection. |
| content/iframe/lifecycle.rs:390 | Traversable system input for construction. |
| content/navigation.rs:293 | Replace late copying with activation-time system input. |

At event_loop.rs:54 and :266 apply the system gate to top and child frame deadlines and selection. At iframe/thread.rs:111 require both current opportunity and the OOP document's delivered state. Hide acceptance revokes opportunities before JS tasks. Across threads serialize opportunity acceptance/frame admission against the traversable's latest input (owner-issued frame grant, admitted only when the traversable owner validates the child request against current opportunity and document generation; its reply authorizes that one already-admitted frame); delayed FIFO updates alone cannot suppress a racing tick. An already admitted frame keeps its snapshot. On show, a document still delivered-hidden must wait for its own update.

Address a live Document by (owning navigable incarnation, live document generation). Use the navigation controller’s document_sequence for entries sharing a live Document; mint a fresh live generation whenever a pipeline actually creates a new Document, including initial blank replacement or reconstruction from a historical entry. Never resurrect the retired generation merely because a history entry was reused. For child owners without a controller, allocate the same kind of monotonic generation at activation; a new owner endpoint has a fresh incarnation. Preserve the generation while the same Document survives. HTML §7.5.1 permits same-origin initial blank replacement to reuse the Window and settings object. Keep environment/client ID allocation with that environment. This program requires no nested SW registration; escalate to PM before implementation if registration becomes necessary.

The parent document owns each iframe container's current navigable incarnation. Ordinary DOM removal synchronously revokes it, including when the iframe is in a removed subtree. Post-connection creates a fresh incarnation even for the same element and unchanged attributes. A state-preserving move keeps it. Slice 1 establishes these transitions; slice 2 uses them for admission. The shell registry is a projection of these transitions and may temporarily lag them. [HTML iframe lifecycle](https://html.spec.whatwg.org/multipage/iframe-embed-object.html#the-iframe-element)

Acceptance criteria below specify observable failures. The implementation supplies red/green evidence identifying production paths and isolated owner controls; the implementation gate verifies which distinction each test actually exercises.

## §2. Four intersecting axes and delivery order

| Intersection | Owner and acceptance |
| --- | --- |
| Initialization × lifetime | Slice 1: hidden reload preserves origin and observes hidden before first eval. |
| Initialization × delivery | Slices 1/2: activation before/after hide and creation during pending parent task. |
| Initialization × rendering | Both landing heads: hidden-born child resumes a pending animation once on show. |
| Lifetime × delivery | Slice 2: release old IPC/task after replacement and detach; fragment navigation survives. |
| Lifetime × rendering | Slice 2: replace child after selecting frame participants; replacement misses that frame. |
| Delivery × rendering | Slice 2: frame between input and task, and task with no frame or timer. |

[Slice 1](2026-12-nested-document-visibility-initial.md) ships correct initialization **and live state maintenance** before [slice 2](2026-12-nested-document-visibility-changes.md) changes delivery to per-document tasks. X35 / WebCrypto #937 PR-2 must land before slice 2: it supplies loop wake, in-process drain independent of timers, and document-scoped task discard at teardown. Add one visibility variant to existing pending_tasks. PR-5 changes fetch polling; no dependency, poll change, or extra queue. Coordinate overlaps at event_loop.rs and iframe/render.rs and thread.rs. VM P4 M4-13:#raf-tick owns callbacks at rendering step 14 and shares frame selection; CSS animation events provide today's control, repeat with public rAF when P4 lands.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
| --- | --- | --- | --- | --- | --- |
| WHATWG HTML §7.3.1 | create a new child navigable 3, 8; initialize the navigable 4–6 | initial blank and parent association | iframe/load, document activation | blank, fallback, srcdoc, URL | iframe insertion |
| WHATWG HTML §7.4.6.1 | apply the history step, afterPotentialUnloads 2–5; activate history entry 3, 5–6 | replacement becomes active; same-document retains identity | navigation, iframe lifecycle/thread | top, in-process, OOP | reload, navigation |
| WHATWG HTML §7.4.6.2 / §7.5.2 | update document for history step application 9.4; navigate HTML parser step 3 | scripts permitted after activation | pipeline pre-eval | top and child parser | first script |
| WHATWG HTML §6.2 | set initial visibility 1–2; getters | hidden until initialized; entry receiver below | ECS document and ScriptSession | visible, hidden | hidden / visibilityState |
| WHATWG HTML §6.2 | system change 1, 2.1–2.2; update 1–7 | select active document; equality or change | message_dispatch, iframe IPC, document queue | top and direct active children | tab hide/show |
| WHATWG HTML §7.3.1 | descendant navigables 2, 3.1–2; inclusive 1–3 | skip null content navigable | attached iframe registry plus live DOM | in-process, OOP, connected lazy blank, null | attach/remove |
| WHATWG HTML §7.5.10 | destroy a document 5 | discard pending tasks | PR-2 teardown and IPC target validation | replacement, destruction | navigate/remove |
| WHATWG HTML §8.1.7 | update the rendering 3, 11, 14 | skip ineligible opportunity or hidden document | frame deadline and participant snapshot | top and both child placements | hide/show during animation |

## §4. Scope and receiving work

Production covers the top and direct in-process/OOP children; a truly null content navigable is skipped. A connected lazy iframe creates its initial blank before URL or srcdoc navigation is deferred (HTML §4.8.5). Child owners do not yet scan their own child registry. `#11-nested-iframe-loading` (2026-09-ibp-sandbox.md:703) owns grandchild construction and must rerun the mixed-depth matrix when available. Under PM 1722 L1 closes `#11-visibilitychange-fires-without-state-change` in slice 1 with a single engine-independent compare/write operation and the duplicate-top-event test. Slice 2 reuses it.

**Receiving memo for visibility integrations.** L1 tracks initial step 2 and update step 3 for the Performance Timeline VisibilityStateEntry producer (timestamp zero at initialization, relevant-global clock on change). Update steps 4, 5 and 6 belong respectively to the screen-orientation change algorithm, view-transition page visibility algorithm and each enabled specification's page-visibility hook. Their implementing lanes must attach those calls at the common post-write/pre-event seam and test order when enabling those surfaces. This paragraph is the receiving memo for those four integration points; PM 1625(c) closes on getters and event only.
