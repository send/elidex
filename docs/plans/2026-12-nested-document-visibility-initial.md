# Initial visibility of embedded documents

Slice 1 of the [visibility umbrella](2026-12-nested-document-visibility-umbrella.md). Deliver correct `document.hidden` and `visibilityState` in a child's very first script, including a replacement document. HTML §6.2 separates setting initial state from firing a change event. [Initial visibility state](https://html.spec.whatwg.org/multipage/interaction.html#set-the-initial-visibility-state)

## Implementation

1. Trace the browser's `VisibilityChanged` input to the owner of the traversable and retain its current system state there for document creation. Seed from the same initial input/default as the top-level document. Once slice 2 makes delivery asynchronous, a parent's last *delivered* document state can lag this input. Initialization must still see the latest system value.
2. Pass that value through the existing frame construction context and pre-eval inputs/state. In `content/iframe/load.rs` cover srcdoc, blank/fallback, loaded same-origin, and the OOP pipeline build. Install via the existing runtime visibility setter before the pipeline executes document scripts. Installing it at iframe registration or when the child thread starts misses first-script reads.
3. Audit replacement paths in `content/iframe/lifecycle.rs`, top-level `content/navigation.rs`, and OOP `thread.rs::handle_navigate`. The OOP owner must receive current traversable visibility across changes before it builds a replacement. Preserve FIFO with navigation on its existing channel. Keep visibility distinct from the rendering eligibility bit. Review all constructors of `PreEvalFrameInputs` and `PreEvalFrameState`; preserve inherited origin, referrer and sandbox fields.

## Gate

Start with a hidden tab, attach a child whose first script records both getters and installs a listener. Expect hidden/true and zero initialization events. Repeat visible, include CSS-hidden embedding while the tab remains visible, and cover both process placements. Repeat after same-frame replacement while hidden; exercise the OOP Navigate handler directly if it still lacks a production sender and label that control. Test blank and fallback state via the first reachable document read. Show that normal visible creation still reports visible/false. Record which tests fail at baseline and which are controls. Run targeted all-feature shell tests with the PM Cargo slot.
