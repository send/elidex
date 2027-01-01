//! Form submission and reset.

use elidex_ecs::{
    EcsDom, ElementNameQuery, Entity, OutputDefaultValue, OutputValueOverride, MAX_ANCESTOR_DEPTH,
};

use elidex_script_session::{apply_replace_all_checked, MutationRecord};

use crate::entry_list::FormDataEntry;
use crate::{
    form_owned_controls, is_resettable, is_submit_button, resolve_form_owner, FormControlState,
};
use elidex_form_core::reset_checkedness;

/// The outcome of running the form submission algorithm
/// (WHATWG HTML §4.10.22.3) for a given submitter.
///
/// The submitter's **method** (§attr-fs-method: the submit button's
/// `formmethod` if present, otherwise the form's `method`) selects the
/// terminal branch — the `dialog` keyword (step 11) closes a `<dialog>`
/// and never navigates, so it carries no action/method/enctype.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FormSubmission {
    /// Steps 12+ — navigate the form's target (GET/POST).
    Navigate {
        /// The form action URL (empty → caller substitutes the document URL).
        action: String,
        /// The HTTP method, normalized to `"get"` or `"post"`.
        method: String,
        /// The encoding type (e.g. "application/x-www-form-urlencoded").
        enctype: String,
        /// The entry list.
        data: Vec<FormDataEntry>,
    },
    /// Step 11 — `method=dialog`: close the form's nearest ancestor
    /// `<dialog>` with `result`, firing no navigation.
    Dialog {
        /// The nearest ancestor `<dialog>` (step 11.2 "subject").
        subject: Entity,
        /// The result (steps 11.3-11.5): a submit button's optional value,
        /// or `None` when the submitter is not a submit button / has no
        /// `value` attribute. `None` leaves the dialog's `returnValue`
        /// unchanged; `Some` (incl. `Some("")`) sets it.
        result: Option<elidex_plugin::DomString>,
    },
}

/// Encode form data entries as `application/x-www-form-urlencoded`.
///
/// Before URL serialization, HTML §4.10.22.6 steps 2.1 and 2.3 replace
/// lone CR and lone LF in both names and values with CRLF, preserving
/// existing CRLF pairs. This conversion is missing (#11-form-urlencoded-crlf).
/// For example, a lone LF in a name becomes `%0A` here instead of `%0D%0A`.
#[must_use]
pub fn encode_form_urlencoded(data: &[FormDataEntry]) -> String {
    data.iter()
        .map(|entry| {
            format!(
                "{}={}",
                percent_encode(&entry.name.to_scalar()),
                percent_encode(&entry.value.to_scalar())
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// URL §5.2 steps 3.2 and 3.3 encode each name and value separately.
/// The form percent-encode set (URL §1.3) leaves ASCII alphanumerics
/// and `*`, `-`, `.`, `_` intact. Spaces become `+`.
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.bytes() {
        match ch {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                out.push(ch as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push(char::from(HEX[(ch >> 4) as usize]));
                out.push(char::from(HEX[(ch & 0x0f) as usize]));
            }
        }
    }
    out
}

const HEX: [u8; 16] = *b"0123456789ABCDEF";

/// Form submission attributes extracted from a `<form>` element.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FormAttrs {
    /// The form action URL.
    pub action: String,
    /// The HTTP method (lowercase: "get" or "post").
    pub method: String,
    /// The encoding type.
    pub enctype: String,
}

/// Read form submission attributes from a `<form>` element.
#[must_use]
pub fn read_form_attrs(dom: &EcsDom, form_entity: Entity) -> FormAttrs {
    dom.world()
        .get::<&elidex_ecs::Attributes>(form_entity)
        .ok()
        .map_or_else(
            || FormAttrs {
                action: String::new(),
                method: "get".to_string(),
                enctype: "application/x-www-form-urlencoded".to_string(),
            },
            |attrs| FormAttrs {
                action: attrs
                    .get("action")
                    .map(|v| v.to_scalar().into_owned())
                    .unwrap_or_default(),
                method: attrs
                    .get("method")
                    .and_then(elidex_plugin::DomString::as_scalar)
                    .unwrap_or("get")
                    .to_ascii_lowercase(),
                enctype: attrs
                    .get("enctype")
                    .and_then(elidex_plugin::DomString::as_scalar)
                    .unwrap_or("application/x-www-form-urlencoded")
                    .to_string(),
            },
        )
}

/// Run steps 10 onwards of the form submission algorithm (WHATWG HTML §4.10.22.3)
/// for `form_entity` submitted by the optional `submitter`, with the entry list of
/// step 7 ([`crate::collect_entry_list`]).
///
/// Resolves the submitter's **effective method** (§attr-fs-method: the
/// submit button's `formmethod` if present — invalid → GET — otherwise
/// the form's `method`) and branches:
/// - `method=dialog` (step 11): returns [`FormSubmission::Dialog`] with
///   the nearest ancestor `<dialog>` and the submit button's optional
///   value as the result; the entries are not used. **Returns `None`** when
///   the form has no ancestor `<dialog>` (step 11.1 silent return — the sole
///   `None`).
/// - otherwise (steps 12+): returns [`FormSubmission::Navigate`] with the
///   entry list, the action (§attr-fs-action: a submit button's
///   `formaction` if it has one, even an empty one, else the form's `action`)
///   and the normalized method. An empty action names the document's URL
///   (step 13), which the caller supplies.
#[must_use]
pub fn build_form_submission(
    dom: &EcsDom,
    form_entity: Entity,
    submitter: Option<Entity>,
    entries: Vec<FormDataEntry>,
) -> Option<FormSubmission> {
    let attrs = read_form_attrs(dom, form_entity);
    let method = resolve_effective_method(dom, &attrs.method, submitter);

    if method == "dialog" {
        // Step 11.1: no ancestor <dialog> → silent return (no submission).
        let subject = find_dialog_ancestor(dom, form_entity)?;
        // Steps 11.3-11.5: result = the submit button's optional value
        // (None when the submitter is not a submit button or has no
        // `value` attribute). Image-button (step 11.4 `"x,y"`) coords are
        // not tracked yet (slot `#11-input-image-state`); an image button
        // is a submit button here and falls through to its optional value.
        let result = submit_button_attr(dom, submitter, "value");
        return Some(FormSubmission::Dialog { subject, result });
    }

    // §4.10.22.3 step 12.
    let action = submit_button_attr(dom, submitter, "formaction")
        .map_or(attrs.action, |v| v.to_scalar().into_owned());

    Some(FormSubmission::Navigate {
        action,
        method: method.to_string(),
        enctype: attrs.enctype,
        data: entries,
    })
}

/// Read content attribute `name` off `submitter` iff it is a submit
/// button. Centralizes the `is_submit_button` gate shared by the
/// §attr-fs-method `formmethod`, §4.10.22.3 `formaction`, and step-11.5
/// optional-`value` reads.
fn submit_button_attr(
    dom: &EcsDom,
    submitter: Option<Entity>,
    name: &str,
) -> Option<elidex_plugin::DomString> {
    submitter
        .filter(|&s| is_submit_button(dom, s))
        .and_then(|s| dom.get_attribute(s, name))
}

/// Resolve a submitter's **method** per WHATWG HTML §attr-fs-method:
/// if the submitter is a submit button with a `formmethod` attribute,
/// that attribute's state; otherwise the form owner's `method`.
///
/// Both `method` and `formmethod` are enumerated (`get`/`post`/`dialog`)
/// with an invalid-value default of GET; `formmethod` has no missing
/// default (absent → fall through to the form's `method`). Returns the
/// normalized keyword.
fn resolve_effective_method(
    dom: &EcsDom,
    form_method: &str,
    submitter: Option<Entity>,
) -> &'static str {
    let raw = submit_button_attr(dom, submitter, "formmethod");
    let raw = raw
        .as_ref()
        .map_or(form_method, |v| v.as_scalar().unwrap_or("get"));
    match raw.to_ascii_lowercase().as_str() {
        "post" => "post",
        "dialog" => "dialog",
        // Missing/invalid value default = GET (§attr-fs-method).
        _ => "get",
    }
}

/// Find the nearest `<dialog>` ancestor of `entity` (WHATWG HTML
/// §4.10.22.3 step 11.2 "nearest ancestor dialog element"). It starts at the
/// parent, because step 11.2 is a *strict* ancestor.
#[must_use]
pub fn find_dialog_ancestor(dom: &EcsDom, entity: Entity) -> Option<Entity> {
    let mut current = dom.get_parent(entity);
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let e = current?;
        if dom.matches_element_name(e, ElementNameQuery::Html("dialog")) {
            return Some(e);
        }
        current = dom.get_parent(e);
    }
    None
}

/// Why an element cannot be the submitter of a form.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubmitterError {
    /// The element is not a submit button.
    NotSubmitButton,
    /// The form owner of the element is not the form.
    NotOwnedByForm,
}

/// The checks of a submitter that a script names (XHR §4 `FormData` constructor step
/// 1.1.1 and HTML §4.10.3 `requestSubmit` step 1), in their order. A disabled submit
/// button passes them.
///
/// # Errors
///
/// The first check that `submitter` fails.
pub fn check_submitter(
    dom: &EcsDom,
    form: Entity,
    submitter: Entity,
) -> Result<(), SubmitterError> {
    if !is_submit_button(dom, submitter) {
        Err(SubmitterError::NotSubmitButton)
    } else if resolve_form_owner(dom, submitter) != Some(form) {
        Err(SubmitterError::NotOwnedByForm)
    } else {
        Ok(())
    }
}

/// HTML §4.10.23 step 2: invoke the reset algorithm of each resettable element
/// whose form owner is `form_entity`. Callers handle the event first.
///
/// HTML §§4.10.5, 4.10.7 and 4.10.11 also require input, select and
/// textarea to clear user validity, which is missing here
/// (`#11-focus-change-user-validity`).
///
/// Returns the child-list records for the caller's mutation checkpoint.
#[must_use]
pub fn reset_form(dom: &mut EcsDom, form_entity: Entity) -> Vec<MutationRecord> {
    let mut records = Vec::new();
    // The reset of an output changes the tree, so the list is complete before it.
    for entity in resettable_controls(dom, form_entity) {
        if is_select(dom, entity) {
            elidex_form_core::reset_select(dom, entity);
            continue;
        }
        if let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(entity) {
            fcs.reset_value();
        }
        reset_checkedness(dom, entity);
        // By the name, because an output in template contents has no FormControlState.
        if dom.matches_element_name(entity, ElementNameQuery::Html("output")) {
            records.extend(reset_output_value_mode(dom, entity));
        }
    }
    records
}

/// The elements that a reset of `form` goes through, in tree order.
fn resettable_controls(dom: &EcsDom, form: Entity) -> Vec<Entity> {
    let mut controls = form_owned_controls(dom, form);
    controls.retain(|&control| is_resettable(dom, control));
    controls
}

/// HTML §4.10.12: string replace all with the default value even in
/// default mode, then clear the override. Only value mode uses the saved
/// default; in default mode the live descendants supply it.
fn reset_output_value_mode(dom: &mut EcsDom, entity: Entity) -> Vec<MutationRecord> {
    let in_value_mode = dom
        .world()
        .get::<&OutputValueOverride>(entity)
        .is_ok_and(|value| value.0.is_some());
    let default_text = if in_value_mode {
        dom.world()
            .get::<&OutputDefaultValue>(entity)
            .map(|d| d.0.clone())
            .unwrap_or_default()
    } else {
        elidex_dom_api::collect_text_content(entity, dom)
    };
    // DOM §4.2.3 replace all, step 7: one combined childList record
    // unless both the removed and added lists are empty.
    let node = if default_text.is_empty() {
        None
    } else {
        let owner = dom.node_document_for_new_nodes(entity);
        Some(dom.create_text_with_owner(default_text, owner))
    };
    let (complete, records) = apply_replace_all_checked(dom, entity, node);
    if complete {
        let _ = dom.world_mut().remove_one::<OutputValueOverride>(entity);
        let _ = dom.world_mut().remove_one::<OutputDefaultValue>(entity);
    }
    records
}

pub(crate) fn is_select(dom: &EcsDom, node: Entity) -> bool {
    dom.matches_element_name(node, ElementNameQuery::Html("select"))
}

#[cfg(test)]
#[path = "submit_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "submit_owner_tests.rs"]
mod owner_tests;
