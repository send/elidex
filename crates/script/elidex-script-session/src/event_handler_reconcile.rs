//! The read side of an event handler's value: the arm order of HTML
//! §8.1.8.1 *get the current value of the event handler*, decided
//! engine-independently (IBP-sandbox N1, D-N3).
//!
//! The engine marshals the bound DOM and a scripting-disabled closure into
//! [`reconcile_event_handler`] and executes the returned [`HandlerReconcile`]
//! on its own listener store (the engine-bound part; Layering mandate). The
//! write side — the attribute change steps, creation-time processing — lives
//! in `event_handler_processing`; nothing here writes a content attribute's
//! value.
//!
//! Spec text (`webref body html getting-the-current-value-of-the-event-handler`):
//! step 3 applies when the value is an *internal raw uncompiled handler*;
//! 3.1 resolves the document (the element's node document, or the Window's
//! associated Document); 3.2 "If document's browsing context is null, or
//! document's active sandboxing flag set has its sandboxed scripts browsing
//! context flag set, then return null." leaves the value as it is; 3.3–3.12
//! compile it. A callback-object value skips step 3 and is returned
//! unchanged (step 4). *Deactivate an event handler* (run from the attribute
//! change steps when the content attribute is removed) sets the value to
//! null whatever the scripting state is.
//!
//! On the reading of step 3.2: the current text, and the node memo's
//! "scripting is disabled for *el's node document*", give the same outcome
//! for every document the engine can hold (single realm, no WebDriver BiDi,
//! no user scripting switch). Which one the gate implements is N4's choice
//! (N4 of the IBP-sandbox node memo `docs/plans/2026-09-ibp-sandbox.md`).

use elidex_ecs::{EcsDom, Entity, NodeKind};

use crate::event_listener::{EventListeners, ListenerId};
use crate::outcome::ScriptFailure;

/// What [`reconcile_event_handler`] decided for one handler entry; the engine
/// applies the matching action to its listener store.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub enum HandlerReconcile {
    /// The snapshot names an entry since removed (*deactivate an event handler*):
    /// the value is null. Drop any stored callable. The gate was not called.
    Deactivated,
    /// The value is not a raw uncompiled handler (a callback object, or
    /// null): step 3 does not apply, the stored
    /// value stands. The gate was not called.
    Unchanged,
    /// Raw value under a firing gate (step 3.2): the getter reads null. The
    /// source is **kept** so a later read where the gate does not fire
    /// compiles it; drop any stored callable, which is stale (not the value).
    Suppressed,
    /// Raw value, gate not firing (step 3.3 onward): compile this source and
    /// pass the outcome to [`complete_event_handler_compile`]. The source is
    /// still in the entry: the spec writes the value only once the compile has
    /// an outcome (steps 3.7.1 and 3.12).
    Compile {
        /// The uncompiled script body (step 3.3).
        source: elidex_plugin::DomString,
        /// The function's parameter list (step 3.9).
        parameters: HandlerParameters,
    },
}

/// The parameter list of the function a raw handler compiles to: the two
/// branches of step 3.9's *sourceText* and *ParameterList*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerParameters {
    /// `(event)`.
    Event,
    /// `(event, source, lineno, colno, error)`: "If name is onerror and
    /// eventTarget is a Window object".
    WindowError,
}

/// What compiling a raw handler's source found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerCompiled {
    /// The source is a function now (step 3.12); the engine stores it.
    Compiled,
    /// The source is not parsable as FunctionBody, or has an early error
    /// (step 3.7). The engine reports the SyntaxError (step 3.7.3).
    NotParsable,
}

/// Decide the arm for handler entry `id` on `entity`, in step order:
///
/// 1. entry removed since the snapshot → [`HandlerReconcile::Deactivated`] (gate not
///    called);
/// 2. no pending source → [`HandlerReconcile::Unchanged`] (gate not called; a
///    callback value persists through every gate);
/// 3. pending source and `scripting_disabled(dom)` →
///    [`HandlerReconcile::Suppressed`] (the source is not taken);
/// 4. pending source, gate false → [`HandlerReconcile::Compile`] (the source
///    is read, not taken), with step 3.9's branch: the entry is for `error` and
///    `entity` is a Window, or not.
///
/// `scripting_disabled` is called at most once, only in arm 3's position. An
/// entity without an [`EventListeners`] component yields `Unchanged`.
pub fn reconcile_event_handler(
    dom: &EcsDom,
    entity: Entity,
    id: ListenerId,
    scripting_disabled: impl FnOnce(&EcsDom) -> bool,
) -> HandlerReconcile {
    let (source, is_error) = {
        let Ok(listeners) = dom.world().get::<&EventListeners>(entity) else {
            return HandlerReconcile::Deactivated;
        };
        let Some(entry) = listeners.find_entry(id) else {
            return HandlerReconcile::Deactivated;
        };
        let crate::ListenerKind::EventHandler {
            uncompiled: Some(raw),
        } = &entry.kind
        else {
            return HandlerReconcile::Unchanged;
        };
        (raw.source.clone(), entry.event_type == "error")
    };
    if scripting_disabled(dom) {
        return HandlerReconcile::Suppressed;
    }
    let parameters = if is_error && dom.node_kind(entity) == Some(NodeKind::Window) {
        HandlerParameters::WindowError
    } else {
        HandlerParameters::Event
    };
    HandlerReconcile::Compile { source, parameters }
}

/// Write the outcome of compiling entry `id`'s raw value
/// ([`HandlerReconcile::Compile`]), per HTML §8.1.8.1 *get the current value
/// of the event handler*:
///
/// - `Ok(Compiled)` — step 3.12: the value is the function the engine stored,
///   so the raw source goes.
/// - `Ok(NotParsable)` — step 3.7.1: the value is null, so the raw source
///   goes. The entry stays: the step does not deactivate the handler.
/// - `Err(ScriptFailure)` — the compile stopped for a reason the spec has no
///   step for (the engine ran out of stack). No step writes the value, so
///   nothing is written and the next read compiles the source again.
pub fn complete_event_handler_compile(
    dom: &mut EcsDom,
    entity: Entity,
    id: ListenerId,
    outcome: Result<HandlerCompiled, ScriptFailure>,
) {
    if outcome.is_err() {
        return;
    }
    if let Ok(mut listeners) = dom.world_mut().get::<&mut EventListeners>(entity) {
        listeners.take_uncompiled(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::Attributes;
    use std::cell::Cell;

    /// An element carrying an `EventListeners` component with one
    /// `click` event-handler entry.
    fn handler_fixture() -> (EcsDom, Entity, ListenerId) {
        let mut dom = EcsDom::new();
        let el = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut listeners = EventListeners::new();
        let id = listeners.add_event_handler("click");
        dom.world_mut().insert_one(el, listeners).unwrap();
        (dom, el, id)
    }

    fn source_of(dom: &EcsDom, el: Entity, id: ListenerId) -> Option<elidex_plugin::DomString> {
        dom.world()
            .get::<&EventListeners>(el)
            .unwrap()
            .uncompiled_source(id)
            .cloned()
    }

    /// Run the decision with a gate spy returning `verdict`; returns the
    /// decision and how many times the gate was called.
    fn run(
        dom: &mut EcsDom,
        el: Entity,
        id: ListenerId,
        verdict: bool,
    ) -> (HandlerReconcile, usize) {
        let calls = Cell::new(0);
        let r = reconcile_event_handler(dom, el, id, |_| {
            calls.set(calls.get() + 1);
            verdict
        });
        (r, calls.get())
    }

    /// The compile decision for an element's handler.
    fn compile(source: elidex_plugin::DomString) -> HandlerReconcile {
        HandlerReconcile::Compile {
            source,
            parameters: HandlerParameters::Event,
        }
    }

    fn with_listeners(dom: &mut EcsDom, el: Entity, f: impl FnOnce(&mut EventListeners)) {
        f(&mut dom.world_mut().get::<&mut EventListeners>(el).unwrap());
    }

    /// C8f (i): cleared wins over the gate; the gate is not consulted.
    #[test]
    fn cleared_is_deactivated_without_consulting_the_gate() {
        let (mut dom, el, id) = handler_fixture();
        with_listeners(&mut dom, el, |l| {
            l.set_uncompiled(id, "A");
            assert_eq!(l.deactivate_handler("click"), Some(id));
        });
        assert_eq!(
            run(&mut dom, el, id, true),
            (HandlerReconcile::Deactivated, 0)
        );
    }

    /// C8f (ii): a value with no pending source (callback / null) is
    /// untouched, whatever the gate would say.
    #[test]
    fn no_pending_source_is_unchanged_without_consulting_the_gate() {
        let (mut dom, el, id) = handler_fixture();
        assert_eq!(
            run(&mut dom, el, id, true),
            (HandlerReconcile::Unchanged, 0)
        );
    }

    /// C8f (iii): raw value under a firing gate is suppressed, the source
    /// kept, and the verdict is stable on a second call.
    #[test]
    fn raw_under_firing_gate_is_suppressed_and_keeps_the_source() {
        let (mut dom, el, id) = handler_fixture();
        with_listeners(&mut dom, el, |l| l.set_uncompiled(id, "A"));
        assert_eq!(
            run(&mut dom, el, id, true),
            (HandlerReconcile::Suppressed, 1)
        );
        assert_eq!(source_of(&dom, el, id), Some("A".into()));
        assert_eq!(
            run(&mut dom, el, id, true),
            (HandlerReconcile::Suppressed, 1)
        );
        assert_eq!(source_of(&dom, el, id), Some("A".into()));
    }

    /// C8f (iv): raw value, gate not firing → compile; the source stays until
    /// the compile has an outcome, and a failed compile leaves it.
    #[test]
    fn raw_with_open_gate_compiles_and_the_outcome_takes_the_source() {
        let (mut dom, el, id) = handler_fixture();
        with_listeners(&mut dom, el, |l| l.set_uncompiled(id, "A"));
        assert_eq!(run(&mut dom, el, id, false), (compile("A".into()), 1));
        assert_eq!(source_of(&dom, el, id), Some("A".into()));

        complete_event_handler_compile(&mut dom, el, id, Err(ScriptFailure));
        assert_eq!(run(&mut dom, el, id, false), (compile("A".into()), 1));

        for outcome in [HandlerCompiled::Compiled, HandlerCompiled::NotParsable] {
            with_listeners(&mut dom, el, |l| l.set_uncompiled(id, "A"));
            complete_event_handler_compile(&mut dom, el, id, Ok(outcome));
            assert_eq!(source_of(&dom, el, id), None);
            assert_eq!(
                run(&mut dom, el, id, false),
                (HandlerReconcile::Unchanged, 0)
            );
            let listeners = dom.world().get::<&EventListeners>(el).unwrap();
            assert_eq!(listeners.find_event_handler("click"), Some(id));
        }
    }

    /// Step 3.9: five parameters iff the name is `onerror` and the target is a
    /// Window.
    #[test]
    fn only_the_windows_error_handler_has_five_parameters() {
        let mut dom = EcsDom::new();
        let window = dom.create_window_root();
        let el = dom.create_element_ownerless_fixture("div", Attributes::default());
        for (target, event_type, parameters) in [
            (window, "error", HandlerParameters::WindowError),
            (window, "load", HandlerParameters::Event),
            (el, "error", HandlerParameters::Event),
        ] {
            let mut listeners = EventListeners::new();
            let id = listeners.add_event_handler(event_type);
            listeners.set_uncompiled(id, "A");
            dom.world_mut().insert_one(target, listeners).unwrap();
            let (decision, _) = run(&mut dom, target, id, false);
            assert_eq!(
                decision,
                HandlerReconcile::Compile {
                    source: "A".into(),
                    parameters
                },
                "{event_type} on {target:?}"
            );
        }
    }

    #[test]
    fn suppression_preserves_code_units_until_compilation() {
        let (mut dom, el, id) = handler_fixture();
        let source =
            elidex_plugin::DomString::from_units(vec![39, 0xd800, 0xd83d, 0xde00, 0xdc00, 39]);
        with_listeners(&mut dom, el, |l| l.set_uncompiled(id, source.clone()));
        assert_eq!(
            run(&mut dom, el, id, true),
            (HandlerReconcile::Suppressed, 1)
        );
        assert_eq!(source_of(&dom, el, id), Some(source.clone()));
        assert_eq!(run(&mut dom, el, id, false), (compile(source), 1));
    }

    /// C8f (v): an entity with no `EventListeners` component.
    #[test]
    fn entity_without_listeners_drops_snapshot_value() {
        let (mut dom, _el, id) = handler_fixture();
        let bare = dom.create_element_ownerless_fixture("span", Attributes::default());
        assert_eq!(
            run(&mut dom, bare, id, true),
            (HandlerReconcile::Deactivated, 0)
        );
    }
}
