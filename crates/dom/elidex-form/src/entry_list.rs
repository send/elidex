//! The entry list of a form (HTML §4.10.22.4 *Constructing the entry list*).

use elidex_ecs::{EcsDom, Entity};

use crate::submit::is_select;
use crate::{form_owned_controls, FormControlKind, FormControlState};

/// Collected form data entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FormDataEntry {
    /// The `name` attribute of the control.
    pub name: elidex_plugin::DomString,
    /// The value of the control.
    pub value: elidex_plugin::DomString,
}

/// The entries of the submittable elements whose form owner is `form_entity`, in
/// tree order (HTML §4.10.22.4 step 3).
#[must_use]
pub fn collect_form_data(dom: &EcsDom, form_entity: Entity) -> Vec<FormDataEntry> {
    let mut entries = Vec::new();
    for control in form_owned_controls(dom, form_entity) {
        collect_control_entry(dom, control, &mut entries);
    }
    entries
}

/// HTML §4.10.22.4 step 5.1: a field with a datalist ancestor and a disabled
/// field have no entry, not even as the submitter. An input's `list` attribute
/// alone does not imply ancestry (§4.10.8).
pub(crate) fn is_barred_from_entry_list(dom: &EcsDom, field: Entity) -> bool {
    crate::has_datalist_ancestor(dom, field) || crate::is_effectively_disabled(dom, field)
}

/// Collect the entries of one control that the form owns.
///
/// HTML §4.10.22.4 step 5.11 applies after the field's own entry. For an
/// auto-directionality form-associated element (§3.2.6.4) with a nonempty
/// dirname, append an entry named by that attribute with the element's
/// directionality ("ltr" or "rtl"). This collector omits that entry
/// (#11-form-entry-dirname).
fn collect_control_entry(dom: &EcsDom, entity: Entity, entries: &mut Vec<FormDataEntry>) {
    let Ok(fcs) = dom.world().get::<&FormControlState>(entity) else {
        return;
    };
    if fcs.name.is_empty() || !fcs.kind.is_submittable() || is_barred_from_entry_list(dom, entity) {
        return;
    }
    match fcs.kind {
        FormControlKind::Checkbox | FormControlKind::Radio => {
            if fcs.checked {
                // HTML §4.10.22.4 "Constructing the entry list" step 5.7: a
                // checkbox/radio submits the value of its `value` CONTENT
                // ATTRIBUTE **if specified** (including an explicitly empty
                // `value=""`), otherwise the string "on" — NOT the live value
                // (step 5.10's "value of the field element", used for
                // ordinary text inputs). The decision keys on attribute PRESENCE, so
                // it reads the attribute directly rather than the
                // `default_value` mirror (which cannot distinguish an absent
                // attribute from a present-but-empty one).  This also keeps a
                // dirty value-mode → checkbox/default-on type change correct:
                // the value IDL is then in default/on mode, so the content
                // attribute — not the dirty-frozen live value — is the
                // submission source, consistent with the IDL `value` getter.
                let value = dom
                    .get_attribute(entity, "value")
                    .unwrap_or_else(|| "on".into());
                entries.push(FormDataEntry {
                    name: fcs.name.clone(),
                    value,
                });
            }
        }
        // An `input` has this kind through `type=select-one`, and has no options.
        FormControlKind::Select if is_select(dom, entity) => {
            // HTML §4.10.22.4 step 5.6.
            for option in elidex_form_core::select_entries(dom, entity) {
                entries.push(FormDataEntry {
                    name: fcs.name.clone(),
                    value: crate::option_value_string(dom, option),
                });
            }
        }
        FormControlKind::File => {
            // HTML §4.10.22.4 "Constructing the entry list" step 5.8: a file
            // control submits its SELECTED FILES as `File` objects — NOT the
            // live value (step 5.10) and NOT the `value` content attribute,
            // which is inert in filename mode.  Routing file inputs through
            // the general `fcs.value` arm would emit a stale string backing
            // (e.g. `<input type=file value=secret>` seeds `fcs.value` at
            // creation), so submission is carved out here.
            //
            // The selected-files list is not yet modeled
            // (`#11-input-file-shell-staging`); step 5.8.1 ("no selected files")
            // creates an entry with an empty-name `File`, which this
            // string-valued stopgap represents as an empty value.  When real
            // `File` objects land this extends to step 5.8.2 (one entry per
            // selected file).
            entries.push(FormDataEntry {
                name: fcs.name.clone(),
                value: elidex_plugin::DomString::default(),
            });
        }
        _ => {
            // HTML §4.10.22.4 step 5.10 uses the field's value for remaining
            // controls, including text inputs. Spec defect: for a hidden input
            // whose name matches "_charset_" ASCII case-insensitively, step 5.9
            // requires the encoding name. This branch copies fcs.value instead.
            // `#11-form-entry-hidden-charset`
            //
            // This is the LIVE value, NOT the `value` content attribute / the
            // default-mode IDL getter.  For a control dirtied in a value-mode
            // state and then type-changed into a default mode (hidden/submit),
            // §4.10.18.1 says the dirty value flag makes the value IGNORE the
            // default value, so a later default-mode `el.value = x` updates the
            // content attribute (and the IDL getter) while the submitted value
            // stays the dirty live value — getter ≠ submission is intended.
            // (Checkbox/radio are the deliberate exception, handled above per
            // step 5.7 = the content attribute.)
            entries.push(FormDataEntry {
                name: fcs.name.clone(),
                value: fcs.api_value(),
            });
        }
    }
}

#[cfg(test)]
#[path = "entry_list_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "submitter_entry_tests.rs"]
mod submitter_entry_tests;

#[cfg(test)]
#[path = "select_entry_tests.rs"]
mod select_entry_tests;
