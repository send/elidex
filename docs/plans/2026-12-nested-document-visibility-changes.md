# Propagate visibility changes to active documents

Slice 2 of the [visibility umbrella](2026-12-nested-document-visibility-umbrella.md), after initial visibility lands. At baseline `content/message_dispatch.rs` writes and dispatches on the top pipeline inline. It forwards only ancestor rendering eligibility to OOP handles. The iframe thread checks that flag before animation work. [HTML §6.2](https://html.spec.whatwg.org/multipage/interaction.html#update-the-visibility-state)

## Implementation

1. On a system change, snapshot identities of active documents in the traversable's supported inclusive descendant navigables before running listeners. Include the top document. Use the shell's live hierarchy and each document's lifetime identity. A frame handle reused after navigation cannot identify the original target.
2. Enqueue one user interaction task on each selected document's global. Route OOP delivery through its owner, with document identity and the captured state. At execution, use existing document-lifetime/teardown machinery to discard obsolete work. Deliver successive hide/show transitions in order on the same global. Do not coalesce opposite values or require synchronous cross-thread acknowledgement. Use one per-document update operation for both owners: equal state returns; otherwise set the runtime state and dispatch a bubbling, non-cancelable event on that Document. A child's event does not bubble into the embedding document.
3. Retain the existing prompt rendering-eligibility update and redraw behavior in the browser message path. Visibility task execution must proceed on hidden globals without rendering. Verify the scheduler/drain in `content/event_loop.rs`, in-process iframe handling and `content/iframe/thread.rs` against #937 PR-2/PR-5 before editing. Route through the shared document task mechanism; a polling loop or second completion queue is outside the design.

## Gate matrix

| Stimulus | Script-visible oracle |
| --- | --- |
| Hide, duplicate hide, show across top, same-origin and OOP children | Per live document: hidden/true, then visible/false in the listeners, exactly two bubbling, non-cancelable events with the document as target. |
| Two transitions before tasks drain | Both events reach each surviving original document in order. |
| Parent or sibling listener removes/navigates a target or inserts a child | Obsolete work never fires on a replacement. New children get initial state from slice 1 and no retroactive event. Surviving siblings receive their own tasks. |
| Nested and mixed supported placements | Each reachable active descendant receives one update per transition, independent of owner thread. |
| Hidden child with pending animation, then show | Visibility task runs while hidden; hidden frame samples stay suppressed. Existing deferred animation control passes on show. |

Drive top-level input through `pump_turn` and inspect child logs through the normal VM/IPC paths. Use an explicit delivery barrier for the OOP fixture. Assert listener reads, identity and multiplicity without prescribing sibling order. Run targeted shell tests, existing animation eligibility controls and Stage 2 under PM scheduling.
