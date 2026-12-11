# Slice 2 — document-targeted visibility tasks

Prerequisites are [slice 1](2026-12-nested-document-visibility-initial.md) and WebCrypto #937 PR-2. See the [umbrella](2026-12-nested-document-visibility-umbrella.md) for rendering readers, excluded hooks and ledger ownership.

## §2. Selection and delivery

On a changed system input, update opportunity immediately. Before listeners, select the active top and each attached direct child whose content navigable exists. Check live DOM attachment as well as the registry, which may still contain removed frames. Capture the active environment/client ID and owner channel at that instant. A fragment move preserves document identity; new navigation activates a new ID. Activation and snapshot share slice 1's serialization. The specification leaves cross-document execution order open.

Replace slice 1's inline change writes and top inline dispatch with a visibility variant (document ID, captured value) on PR-2's existing pending_tasks. Preserve source FIFO per global. The OOP envelope includes the captured ID: after Navigate on the same channel or a replacement activation, reject an envelope for the former ID **before** enqueue. Check the still-active attachment/ID again when dequeuing; detach revokes the old registration, owner teardown discards queued work, and a delayed old envelope cannot attach to a reused host element. Serialize invalidation with admission on the owner, including OOP teardown acknowledgement before treating destruction as complete. Check for removal from the live DOM before running in-process work even if registry scanning is deferred. An event delivered before destruction is valid.

Use the shared document operation to compare delivered state, return on equality, write the component and project registered client state. Fire one bubbling, non-cancelable event at that Document through the existing session dispatch (shell lib.rs:303–311); listeners read the new value through the same component. No cross-document bubbling or sibling order assertion. The DOM-Codex duplicate-top slot and L1 share this operation and top duplicate-input control; confirm disposition with its owner before implementation. Wake through PR-2 even with no timers or frames. No changes to fetch polling or rAF callback collection.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum | User-input flow |
| --- | --- | --- | --- | --- | --- |
| WHATWG HTML §6.2 | system change 1, 2.1–2.2; update 1–7 | select active document; equality or change | message_dispatch, iframe IPC, document queue | top and direct active children | tab hide/show |
| WHATWG HTML §7.3.1 | descendant navigables 2, 3.1–2; inclusive 1–3 | skip null content navigable | attached iframe registry plus live DOM | in-process, OOP, lazy/uncreated | attach/remove |
| WHATWG HTML §7.5.10 | destroy a document 5 | discard pending tasks | PR-2 teardown and IPC target validation | replacement, destruction | navigate/remove |
| WHATWG HTML §8.1.7 | update the rendering 3, 11, 14 | skip ineligible opportunity or hidden document | frame deadline and participant snapshot | top and both child placements | hide/show during animation |

## §4. Acceptance

Use production pump turns, same-origin script logs and OOP activation/delivery barriers. Check top and direct children for hide, duplicate hide and show: two events with the correct target, flags and getters. Hold both transitions before draining and verify per-document order. Construct a child with parent delivery held; compare initial reads and event sequences on either side of activation. Hold delivery until detach or replacement is complete, then release both an in-flight OOP envelope and an already-queued task; neither reaches the successor. Release an analogous task after a same-document fragment traversal and expect delivery. New children get no historical event. Leave grandchild/mixed-depth revalidation to the named nested-loading receiver.

Hold top and child tasks after hide acceptance, inject a frame, and assert zero new frame samples in both placements. With no timer or frame deadline, wake and deliver the hidden-global tasks. After show, keep child delivered-hidden while top is visible; only the child's first eligible frame after its update may deliver its pending event, exactly once across two ticks. Repeat the slice 1 hidden-born case. Replace a child after the ADR 30 participant snapshot and prove its successor first participates at the following opportunity. Use public rAF as an additional control when VM P4 lands. Run the target regressions and Stage 2 with a PM Cargo allocation.
