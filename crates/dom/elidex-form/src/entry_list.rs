//! The entry list of a form (HTML §4.10.22.4 *Constructing the entry list*).

use std::borrow::Cow;
use std::sync::Arc;

use elidex_ecs::{DocumentEncoding, EcsDom, ElementNameQuery, Entity};
use elidex_plugin::DomString;

use crate::submit::is_select;
use crate::{form_owned_controls, FormControlKind, FormControlState};

/// An entry of an entry list (HTML §4.10.22.4).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FormDataEntry {
    /// The name of the entry.
    pub name: DomString,
    /// The value of the entry.
    pub value: EntryValue,
}

/// The value of an entry: a string or a file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EntryValue {
    /// A string value.
    String(DomString),
    /// A file.
    File {
        /// The name of the file.
        name: String,
        /// The MIME type of the file.
        mime_type: String,
        /// The body of the file.
        bytes: Arc<[u8]>,
    },
}

impl EntryValue {
    /// The string that stands for the value: the string itself, or the name of a file
    /// (HTML §4.10.22.6 step 2.2).
    #[must_use]
    pub fn to_scalar(&self) -> Cow<'_, str> {
        match self {
            Self::String(value) => value.to_scalar(),
            Self::File { name, .. } => Cow::Borrowed(name),
        }
    }
}

/// `text` with each lone CR and each lone LF replaced by CRLF, as a form submission
/// sends the name and the string value of an entry (HTML §4.10.22.6 steps 2.1 and 2.3,
/// §4.10.22.8 step 1).
#[must_use]
pub fn with_crlf_newlines(text: &str) -> Cow<'_, str> {
    if !text.contains(['\r', '\n']) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 1);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                let _ = chars.next_if_eq(&'\n');
                out.push_str("\r\n");
            }
            '\n' => out.push_str("\r\n"),
            _ => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// Steps 3 to 5 of *constructing the entry list* (HTML §4.10.22.4): the entries of the
/// submittable elements whose form owner is `form`, in tree order.
///
/// `submitter` is the only button that can have an entry. `encoding` is the one whose
/// name a hidden `_charset_` field gets, so it is the encoding of the bytes that are
/// sent.
#[must_use]
pub fn collect_entry_list(
    dom: &EcsDom,
    form: Entity,
    submitter: Option<Entity>,
    encoding: DocumentEncoding,
) -> Vec<FormDataEntry> {
    let mut entries = Vec::new();
    for field in form_owned_controls(dom, form) {
        append_field(dom, field, submitter, encoding, &mut entries);
    }
    entries
}

/// HTML §4.10.22.4 step 5.1: a field with a datalist ancestor and a disabled
/// field have no entry, not even as the submitter. An input's `list` attribute
/// alone does not imply ancestry (§4.10.8).
fn is_barred_from_entry_list(dom: &EcsDom, field: Entity) -> bool {
    crate::has_datalist_ancestor(dom, field) || crate::is_effectively_disabled(dom, field)
}

/// HTML §4.10.22.4 step 5 for one field.
fn append_field(
    dom: &EcsDom,
    field: Entity,
    submitter: Option<Entity>,
    encoding: DocumentEncoding,
    entries: &mut Vec<FormDataEntry>,
) {
    let Ok(state) = dom.world().get::<&FormControlState>(field) else {
        return;
    };
    // Step 3 takes the submittable elements only.
    let is_button = matches!(
        state.kind,
        FormControlKind::SubmitButton | FormControlKind::ResetButton | FormControlKind::Button
    );
    let is_checkable = matches!(
        state.kind,
        FormControlKind::Checkbox | FormControlKind::Radio
    );
    // Steps 5.1, 5.4 and 5.5: a button that is not the submitter, an unchecked checkbox
    // or radio button, a field without a name, a barred field. The conditions read
    // only, and the last one walks the tree.
    //
    // Step 5.2, the selected coordinate of an image button, is missing
    // (`#11-input-image-state`). Step 5.3 is for form-associated custom elements,
    // which the engine does not have. Neither asks for a name.
    if !state.kind.is_submittable()
        || (is_button && submitter != Some(field))
        || (is_checkable && !state.checked)
        || state.name.is_empty()
        || is_barred_from_entry_list(dom, field)
    {
        return;
    }
    let mut append = |value| {
        entries.push(FormDataEntry {
            name: state.name.clone(),
            value,
        });
    };
    match state.kind {
        // Step 5.6. An `input` has this kind through `type=select-one`, and has no
        // options.
        FormControlKind::Select if is_select(dom, field) => {
            for option in elidex_form_core::select_entries(dom, field) {
                append(EntryValue::String(crate::option_value_string(dom, option)));
            }
        }
        // Step 5.7: the `value` content attribute, also an empty one, or "on".
        FormControlKind::Checkbox | FormControlKind::Radio => {
            let value = dom
                .get_attribute(field, "value")
                .unwrap_or_else(|| "on".into());
            append(EntryValue::String(value));
        }
        // Step 5.8.1: an empty file. There is no list of selected files, which step
        // 5.8.2 goes through (`#11-input-file-shell-staging`).
        FormControlKind::File => append(EntryValue::File {
            name: String::new(),
            mime_type: "application/octet-stream".to_string(),
            bytes: Arc::from([]),
        }),
        // Step 5.9.
        FormControlKind::Hidden
            if state
                .name
                .as_scalar()
                .is_some_and(|name| name.eq_ignore_ascii_case("_charset_")) =>
        {
            append(EntryValue::String(encoding.name().into()));
        }
        // Step 5.10: the value of the element. That of a `button` is its `value`
        // attribute, and not its label.
        _ => {
            let value = if dom.matches_element_name(field, ElementNameQuery::Html("button")) {
                dom.get_attribute(field, "value").unwrap_or_default()
            } else {
                state.api_value()
            };
            append(EntryValue::String(value));
        }
    }
    // Step 5.11, the entry for `dirname`, is missing (`#11-form-entry-dirname`).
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
