//! HTML §4.10.5 "update an input element's type"
//! **steps 1–3** — the value-mode value migration driven from the
//! reconciler `type`-arm.
//!
//! The value-mode predicate ([`FormControlKind::value_idl_mode`]) and the
//! pure IDL getter/setter dispatch enums ([`ValueMode`] / `ValueSetAction`)
//! live in `elidex-form-core`; this module is the `&mut EcsDom` system that
//! applies steps 1–3 at the `set_attribute("type")` chokepoint.

use elidex_ecs::{EcsDom, Entity};

use crate::{FormControlKind, FormControlState, ValueMode};

/// HTML §4.10.5 "update an input element's type"
/// **steps 1–3** migrate the value between modes. Step 6 invokes the new
/// state's value sanitization algorithm if it defines one. Steps 7–9 handle
/// the cursor and selection direction when `setRangeText()` becomes applicable
/// (see [`sanitize_for_type_change`](crate::sanitize_for_type_change)).
/// A mutually-exclusive if / else-if / else-if chain on the previous vs
/// new [`ValueMode`] (the spec's "Otherwise, if …" structure).
///
/// Runs at the `set_attribute("type")` chokepoint (the canonical
/// type-change site) while `FormControlState.kind` is still `old_kind`;
/// the caller updates the kind and runs `sanitize_for_type_change`
/// (which settles the value under `new_kind`) immediately after, so this
/// sets **raw fields only** — no value sanitization here.
///
/// - **Step 1** (prev value mode, value ≠ "", new default | default/on):
///   set the `value` content attribute to the live value, via
///   [`EcsDom::set_attribute_without_dispatch`] — the reconciler runs
///   inside `MutationDispatcher::dispatch` and must not re-enter
///   `set_attribute` (re-entry contract). This bypasses all `AttributeChange`
///   consumers, so we update `default_value` here. Defect: this write omits
///   the separate mutation record for `value` required by DOM §4.9
///   "handle attribute changes" step 1 (#11-input-type-change-value-attribute-record).
/// - **Step 2** (prev mode ≠ value, new value mode): set the live value from
///   the `value` content attribute (empty string if absent) and clear the
///   dirty value flag. We also refresh `default_value` from the same read.
/// - **Step 3** (prev mode ≠ filename, new filename mode): empty the
///   live value.
pub(crate) fn apply_type_change_value_migration(
    old_kind: FormControlKind,
    new_kind: FormControlKind,
    dom: &mut EcsDom,
    node: Entity,
) {
    let old_mode = old_kind.value_idl_mode();
    let new_mode = new_kind.value_idl_mode();
    if old_mode == new_mode {
        return; // no value-mode transition — steps 1–3 are all no-ops
    }

    // Step 1: previous value mode → default | default/on (value ≠ "").
    if old_mode == ValueMode::Value && matches!(new_mode, ValueMode::Default | ValueMode::DefaultOn)
    {
        let Ok(live) = dom
            .world()
            .get::<&FormControlState>(node)
            .map(|s| s.value().into_owned())
        else {
            return;
        };
        if live.is_empty() {
            return; // step 1 requires a non-empty value
        }
        dom.set_attribute_without_dispatch(node, "value", &live);
        // Reproduce the suppressed value-arm `default_value` mirror.
        if let Ok(mut state) = dom.world_mut().get::<&mut FormControlState>(node) {
            state.default_value = live.into();
        }
        return;
    }

    // Step 2: previous mode ≠ value → value mode.  (`old_mode != new_mode`
    // + the step-1 branch above exclude `old_mode == Value` here, so the
    // spec's "previous … in any mode other than the value mode" holds.)
    if new_mode == ValueMode::Value {
        // HTML §4.10.5 step 2 reads the content attribute directly.
        // Even buffered SetAttribute writes go through EcsDom::set_attribute
        // and dispatch to the installed reconciler.
        let content = dom
            .with_attribute(node, "value", |v| v.map(str::to_owned))
            .unwrap_or_default();
        if let Ok(mut state) = dom.world_mut().get::<&mut FormControlState>(node) {
            state.set_value_from_content_attr(content);
        }
        return;
    }

    // Step 3: previous mode ≠ filename → filename mode.  (`old_mode !=
    // new_mode` + `new_mode == Filename` imply `old_mode != Filename`.)
    if new_mode == ValueMode::Filename {
        if let Ok(mut state) = dom.world_mut().get::<&mut FormControlState>(node) {
            state.clear_value_for_type_change();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{create_form_control_state, FormControlReconciler};
    use elidex_ecs::{Attributes, EcsDom, Entity, MutationDispatcher, MutationEvent};

    // -- type-change migration tests (steps 1–3), exercised end-to-end
    //    through the `set_attribute("type")` reconciler chokepoint --

    /// Minimal dispatcher wiring ONLY [`FormControlReconciler`] (the
    /// production composer lives in `elidex-js`; referencing it here would
    /// create a circular cargo dep).
    struct FormControlOnlyTestDispatcher(FormControlReconciler);
    impl MutationDispatcher for FormControlOnlyTestDispatcher {
        fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
            self.0.handle(event, dom);
        }
    }

    fn setup(attrs: &[(&str, &str)]) -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let mut attr_map = Attributes::default();
        for (k, v) in attrs {
            attr_map.set(k.to_string(), v.to_string());
        }
        let entity = dom.create_element_ownerless_fixture("input", attr_map);
        assert!(create_form_control_state(&mut dom, entity));
        let displaced = dom.set_mutation_dispatcher(Box::new(FormControlOnlyTestDispatcher(
            FormControlReconciler,
        )));
        assert!(displaced.is_none());
        (dom, entity)
    }

    fn with_fcs<R>(dom: &EcsDom, entity: Entity, f: impl FnOnce(&FormControlState) -> R) -> R {
        let state = dom.world().get::<&FormControlState>(entity).unwrap();
        f(&state)
    }

    /// Step 1: a value-mode control with a non-empty (dirty) live value
    /// becoming default/default-on writes the live value into the `value`
    /// content attribute (+ mirrors `default_value`); the live value is
    /// preserved (step 1 sets only the content attribute).
    #[test]
    fn tc1_value_to_default_writes_live_value_into_content_attr() {
        let (mut dom, e) = setup(&[]); // text (value mode)
        {
            let mut state = dom.world_mut().get::<&mut FormControlState>(e).unwrap();
            state.set_value("abc".to_string()); // dirty live value, no `value` attr
        }
        assert!(dom.set_attribute(e, "type", "hidden").did_set); // → default mode
        assert_eq!(
            dom.with_attribute(e, "value", |v| v.map(str::to_owned)),
            Some("abc".to_string())
        );
        with_fcs(&dom, e, |s| {
            assert_eq!(s.kind, FormControlKind::Hidden);
            assert_eq!(s.default_value, "abc");
            assert_eq!(s.value, "abc");
        });
    }

    /// Step 1 no-op when the live value is empty (spec gates step 1 on a
    /// non-empty value): no `value` content attribute is created.
    #[test]
    fn tc1_value_to_default_empty_value_is_noop() {
        let (mut dom, e) = setup(&[]); // text, empty value
        assert!(dom.set_attribute(e, "type", "hidden").did_set);
        assert_eq!(
            dom.with_attribute(e, "value", |v| v.map(str::to_owned)),
            None
        );
    }

    /// Step 2 (default → value): adopt the `value` content attribute as the
    /// live value and clear the dirty value flag.
    #[test]
    fn tc2_default_to_value_adopts_content_attr_and_clears_dirty() {
        let (mut dom, e) = setup(&[("type", "hidden"), ("value", "x")]);
        with_fcs(&dom, e, |s| {
            assert_eq!(s.kind, FormControlKind::Hidden);
            assert_eq!(s.default_value, "x");
        });
        assert!(dom.set_attribute(e, "type", "text").did_set); // → value mode
        with_fcs(&dom, e, |s| {
            assert_eq!(s.kind, FormControlKind::TextInput);
            assert_eq!(s.value, "x");
            assert!(!s.dirty_value, "step 2 clears the dirty value flag");
        });
    }

    /// Step 2 via the filename → value entry path (distinct from default →
    /// value): `file` → `text` adopts the `value` content attribute.
    #[test]
    fn tc2_filename_to_value_adopts_content_attr() {
        let (mut dom, e) = setup(&[("type", "file"), ("value", "x")]);
        with_fcs(&dom, e, |s| {
            assert_eq!(s.kind, FormControlKind::File);
            assert_eq!(s.default_value, "x");
        });
        assert!(dom.set_attribute(e, "type", "text").did_set); // filename → value mode
        with_fcs(&dom, e, |s| {
            assert_eq!(s.kind, FormControlKind::TextInput);
            assert_eq!(s.value, "x");
            assert!(!s.dirty_value, "step 2 clears the dirty value flag");
        });
    }

    /// HTML §4.10.5 step 2 takes the live value from the content attribute.
    /// Verify that the same read repairs a stale mirror for later resets.
    #[test]
    fn tc2_reads_content_attribute_not_stale_default_value_mirror() {
        let (mut dom, e) = setup(&[("type", "hidden"), ("value", "real")]);
        // Inject a stale mirror while leaving the content attribute at "real".
        {
            let mut state = dom.world_mut().get::<&mut FormControlState>(e).unwrap();
            state.default_value = "stale".into();
        }
        assert!(dom.set_attribute(e, "type", "text").did_set); // → value mode
        with_fcs(&dom, e, |s| {
            assert_eq!(
                s.value, "real",
                "step 2 adopts the content attribute, not the stale default_value mirror"
            );
            assert_eq!(
                s.default_value, "real",
                "step 2 re-syncs default_value from the content attribute"
            );
            assert!(!s.dirty_value, "step 2 clears the dirty value flag");
        });
        // The repaired mirror means a subsequent form reset restores the real
        // content value, not the previously-stale mirror.
        {
            let mut state = dom.world_mut().get::<&mut FormControlState>(e).unwrap();
            state.set_value("typed".to_string()); // dirty the live value
            state.reset_value();
        }
        with_fcs(&dom, e, |s| {
            assert_eq!(
                s.value, "real",
                "reset_value restores the repaired mirror, not the stale value"
            );
        });
    }

    /// Step 3: any non-filename control becoming filename mode empties the
    /// live value.
    #[test]
    fn tc3_to_filename_empties_value() {
        let (mut dom, e) = setup(&[]); // text
        {
            let mut state = dom.world_mut().get::<&mut FormControlState>(e).unwrap();
            state.set_value("abc".to_string());
        }
        assert!(dom.set_attribute(e, "type", "file").did_set); // → filename mode
        with_fcs(&dom, e, |s| {
            assert_eq!(s.kind, FormControlKind::File);
            assert_eq!(
                s.value, "",
                "step 3 empties the value on entry to filename mode"
            );
        });
    }

    /// A value-mode → value-mode type change runs no migration (the live
    /// value is preserved, modulo the new kind's sanitization).
    #[test]
    fn tc_value_to_value_preserves_live_value() {
        let (mut dom, e) = setup(&[]); // text
        {
            let mut state = dom.world_mut().get::<&mut FormControlState>(e).unwrap();
            state.set_value("hello".to_string());
        }
        assert!(dom.set_attribute(e, "type", "search").did_set); // value → value
        with_fcs(&dom, e, |s| {
            assert_eq!(s.kind, FormControlKind::Search);
            assert_eq!(s.value, "hello");
            assert!(
                s.dirty_value,
                "value→value migration must not touch dirty flag"
            );
        });
    }

    /// A same-value-mode type change (default → default, e.g. hidden →
    /// submit) hits the `old_mode == new_mode` early return: no migration.
    #[test]
    fn tc_same_mode_default_to_default_is_noop() {
        let (mut dom, e) = setup(&[("type", "hidden")]);
        {
            let mut state = dom.world_mut().get::<&mut FormControlState>(e).unwrap();
            state.set_value("keep".to_string()); // dirty live value
        }
        assert!(dom.set_attribute(e, "type", "submit").did_set); // default → default
        with_fcs(&dom, e, |s| {
            assert_eq!(s.kind, FormControlKind::SubmitButton);
            assert_eq!(s.value, "keep", "same-mode transition runs no migration");
            assert!(
                s.dirty_value,
                "same-mode transition must not touch dirty flag"
            );
        });
    }
}
