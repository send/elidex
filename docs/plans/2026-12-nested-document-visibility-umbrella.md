# Nested document visibility propagation

PM 1625(c), L1, `#11-nested-document-visibility-propagation`. Baseline `72694a72`. The ADR 30 migration suppresses animation sampling in an ineligible embedded document. The earlier gate observed a separate bug: after hiding the tab, an in-process child still read `visible` and received zero events; a newly constructed OOP child's first script also read `visible`.

## Contract and split

HTML §6.2 takes the inclusive descendant navigables of the active document when system visibility changes and queues one user interaction task per active document on its relevant global. The specification leaves cross-document order open. Each update checks for equality, writes the document state, and eventually fires a bubbling event. Initialization has its own algorithm without that event. The slot covers the existing hidden/visibilityState getters and event surface. Performance timeline entries and other specifications' visibility hooks are outside PM 1625(c). [HTML §6.2](https://html.spec.whatwg.org/multipage/interaction.html#page-visibility)

Four invariants intersect: first-script initialization, active-document identity across replacement, task delivery across VM/thread ownership, and eligibility for rendering during hide/show. Under the CLAUDE.md Edge-dense rule this is a two-implementation-PR program. Each linked plan needs independent approval before its implementation, then its own regression and implementation gate.

| Slice | Ownership and landing condition |
| --- | --- |
| [1. Initial state](2026-12-nested-document-visibility-initial.md) | Supply the traversable's latest system state to each new document before evaluating scripts. Land independently with construction/navigation tests. |
| [2. Changes](2026-12-nested-document-visibility-changes.md) | Build on slice 1. Deliver document-targeted tasks for subsequent changes across the supported in-process and OOP paths. Close the slot after the combined matrix passes. |

## Parallel work

WebCrypto umbrella #937 PR-2 owns event-loop wake, document task delivery/drain and teardown, including in-process child queues; PR-5 owns removing fetch polling. Use their shared queue/wake contracts wherever available. Reconcile the actual heads with their owners before slice 2 changes a drain. If the required per-document machinery is absent, land PR-2 first. Hidden documents must be able to receive visibility tasks independently of frame ticks and completion polling. Changing the poll interval would couple PR-5 to this feature. [WebCrypto umbrella §5](2026-12-webcrypto-in-parallel-umbrella.md)

VM P4 owns rAF delivery (M4-13:#raf-tick) at the rendering opportunity. ADR 30 snapshots animation-frame participants in `content/event_loop.rs` and `content/iframe/render.rs`. Keep that snapshot for frame work only. Visibility changes use their own HTML selection instant. Test a hidden child's visibility event while sampling is suppressed, then show it and check deferred animation delivery. Recheck the same control after either overlapping change lands.

## Joint acceptance

Cross visible/hidden × creation/change × in-process/OOP. Include navigation while hidden, rapid hide/show, duplicate inputs, sibling removal/replacement from a listener, and a CSS-hidden iframe in a visible tab. Check each document's event log and getters; compare ordering only within a document. Exercise descendant depth through the supported shell construction paths and document any embedding limit at review. Use production shell turns and channel barriers for OOP acknowledgements, with no sleeps. Record base-red and fixed-green results at each slice. Cargo validation awaits the PM slot.
