//! Form submission and reset.

use elidex_ecs::{
    EcsDom, Entity, OutputDefaultValue, OutputValueOverride, TagType, MAX_ANCESTOR_DEPTH,
};

use crate::{FormControlKind, FormControlState};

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
        /// The collected form data entries.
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

/// Run the method-dispatch portion of the form submission algorithm
/// (WHATWG HTML §4.10.22.3 steps 10-11) for `form_entity` submitted by
/// the optional `submitter`.
///
/// Resolves the submitter's **effective method** (§attr-fs-method: the
/// submit button's `formmethod` if present — invalid → GET — otherwise
/// the form's `method`) and branches:
/// - `method=dialog` (step 11): returns [`FormSubmission::Dialog`] with
///   the nearest ancestor `<dialog>` and the submit button's optional
///   value as the result. **Returns `None`** when the form has no
///   ancestor `<dialog>` (step 11.1 silent return — the sole `None`).
/// - otherwise (steps 12+): returns [`FormSubmission::Navigate`] with the
///   collected entry list, the submitter's `formaction` override (if a
///   non-empty submit-button `formaction`), and the normalized method.
///
/// HTML §4.10.22.3 step 7 passes the submitter to entry-list construction.
/// Section 4.10.22.4 step 5.1 skips buttons other than the submitter.
/// Even the submitter must pass the disabledness and datalist ancestor
/// checks. This navigation path appends the named submit button separately.
#[must_use]
pub fn build_form_submission(
    dom: &EcsDom,
    form_entity: Entity,
    submitter: Option<Entity>,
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

    let mut data = collect_form_data(dom, form_entity);
    // Checking only kind and name can include a disabled submitter
    // (#11-form-disabled-submitter-entry) or one under a datalist
    // (#11-form-entry-datalist-ancestor).
    if let Some(submitter_entity) = submitter {
        if let Ok(fcs) = dom.world().get::<&FormControlState>(submitter_entity) {
            if fcs.kind == FormControlKind::SubmitButton && !fcs.name.is_empty() {
                // A submit button submits its OPTIONAL VALUE — the `value`
                // content attribute's value, or empty when absent (HTML
                // §4.10.5.1.18: "The element's optional value is the value of
                // the element's value attribute, if there is one; otherwise
                // null"). The implementation-defined display label is independent
                // of the submitted value.
                let value = dom
                    .get_attribute(submitter_entity, "value")
                    .unwrap_or_default();
                data.push(FormDataEntry {
                    name: fcs.name.clone(),
                    value,
                });
                // For an input submitter with a nonempty dirname, this
                // separate append also misses the direction entry (HTML
                // §4.10.22.4 step 5.11, #11-form-entry-dirname).
            }
        }
    }

    // §4.10.22.3 step 12 (action) with the submit button's `formaction`
    // override (a non-empty `formaction` on a submit-button submitter
    // wins over the form's `action`).
    let action = submit_button_attr(dom, submitter, "formaction")
        .filter(|fa| !fa.is_empty())
        .map_or(attrs.action, |v| v.to_scalar().into_owned());

    Some(FormSubmission::Navigate {
        action,
        method: method.to_string(),
        enctype: attrs.enctype,
        data,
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
/// §4.10.22.3 step 11.2 "nearest ancestor dialog element"). Mirrors
/// [`find_form_ancestor`]'s bounded `TagType` walk, but seeds from the
/// parent (step 11.2 is a *strict* ancestor), whereas `find_form_ancestor`
/// includes the element itself.
#[must_use]
pub fn find_dialog_ancestor(dom: &EcsDom, entity: Entity) -> Option<Entity> {
    let mut current = dom.get_parent(entity);
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let e = current?;
        let is_dialog = dom
            .world()
            .get::<&TagType>(e)
            .is_ok_and(|t| t.0 == "dialog");
        if is_dialog {
            return Some(e);
        }
        current = dom.get_parent(e);
    }
    None
}

/// Collected form data entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FormDataEntry {
    /// The `name` attribute of the control.
    pub name: elidex_plugin::DomString,
    /// The value of the control.
    pub value: elidex_plugin::DomString,
}

/// Find the nearest `<form>` ancestor of an entity.
#[must_use]
pub fn find_form_ancestor(dom: &EcsDom, entity: Entity) -> Option<Entity> {
    let mut current = Some(entity);
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let e = current?;
        let is_form = dom.world().get::<&TagType>(e).is_ok_and(|t| t.0 == "form");
        if is_form {
            return Some(e);
        }
        current = dom.get_parent(e);
    }
    None
}

/// WHATWG HTML §4.10.3 The form element, `requestSubmit(submitter?)` step 1.1:
/// a non-null submitter must be a submit button. Submit and image inputs
/// qualify. Under HTML §4.10.6 a button qualifies in the Submit Button state,
/// or in Auto with neither command attribute (`command`, `commandfor`) and
/// no `select` parent (including no parent at all). The stored kind also accepts Auto buttons
/// outside those conditions (`#11-button-type-auto-state`).
///
/// Caller maps `false` to `TypeError` per spec.
#[must_use]
pub fn is_submit_button(dom: &EcsDom, submitter: Entity) -> bool {
    dom.world()
        .get::<&FormControlState>(submitter)
        .is_ok_and(|fcs| fcs.kind == FormControlKind::SubmitButton)
}

/// WHATWG HTML §4.10.3 The form element, `requestSubmit(submitter?)` step 1.2:
/// the submitter's form owner must be `form`.  Delegates to the
/// canonical §4.10.18.3 form-owner resolution path
/// (`crate::radio::resolve_form_owner`),
/// which combines the `form="..."` IDREF lookup with the tree-ancestor
/// fallback.  The empty-id edge case (`form` has no `id` or `id=""`)
/// is handled by `find_form_by_id`'s WHATWG DOM §4.2.5 / HTML §3.2.5
/// empty-IDREF short-circuit.
///
/// Caller maps `false` to `NotFoundError` `DOMException` per spec.
#[must_use]
pub fn is_form_owner(dom: &EcsDom, submitter: Entity, form: Entity) -> bool {
    crate::radio::resolve_form_owner(dom, submitter) == Some(form)
}

/// Collect form data from all submittable controls in a form.
///
/// HTML §4.10.22.4 step 3 selects submittable elements whose form owner
/// is the form, in tree order. HTML §4.10.18.3 defines form ownership,
/// including associations through the `form` attribute.
#[must_use]
pub fn collect_form_data(dom: &EcsDom, form_entity: Entity) -> Vec<FormDataEntry> {
    let mut entries = Vec::new();
    // Collect descendants.
    walk_form_descendants(
        dom,
        form_entity,
        &mut |c| {
            collect_control_entry(dom, c, &mut entries);
        },
        0,
    );
    // Collect controls associated via `form` attribute (HTML
    // §4.10.18.3).  Empty `id=""` is filtered for symmetry with the
    // submitter-side lookup (WHATWG DOM §4.2.5 / HTML §3.2.5 —
    // empty IDREF is unreachable),
    // so a `<form id="">` does not silently sweep up cross-tree
    // controls that happen to carry `form_owner = Some(String::new())`.
    let form_id = dom
        .world()
        .get::<&elidex_ecs::Attributes>(form_entity)
        .ok()
        .and_then(|a| a.get("id").cloned())
        .filter(|s| !s.is_empty());
    if let Some(ref id) = form_id {
        let associated: Vec<Entity> = dom
            .world()
            .query::<(Entity, &FormControlState)>()
            .iter()
            .filter(|(_, fcs)| fcs.form_owner.as_ref() == Some(id))
            .map(|(e, _)| e)
            .collect();
        for entity in associated {
            collect_control_entry(dom, entity, &mut entries);
        }
    }
    entries
}

/// Collect entries for a control found by either the descendant walk
/// or the form attribute lookup. HTML §4.10.22.4 step 5.1 excludes a
/// field with a datalist ancestor in either case. This check is missing
/// (#11-form-entry-datalist-ancestor). An input's list attribute alone
/// does not imply ancestry (§4.10.8).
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
    if fcs.disabled || fcs.name.is_empty() || !fcs.kind.is_submittable() {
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
        FormControlKind::Select if fcs.multiple => {
            // HTML §4.10.22.4 step 5.6 applies to every select. Only
            // multiple selects reach this loop. Its cached selectedness
            // and disabledness can lag changes to options or optgroups
            // (#11-select-value-split-sot).
            for opt in &fcs.options {
                if opt.selected && !opt.disabled {
                    entries.push(FormDataEntry {
                        name: fcs.name.clone(),
                        value: opt.value.clone(),
                    });
                }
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
            // Single selects incorrectly reach this branch and always add
            // one entry (#11-select-single-entry-list). HTML §4.10.22.4
            // step 5.6 requires one entry per selected, enabled option.
            // No selection or a sole disabled selection yields no entry.
            // An enabled selection with value="" yields one empty value.
            // Even an up-to-date field value cannot make this distinction.
            //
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

/// Walk form descendants recursively, calling `visitor` on each entity with
/// a `FormControlState`.
fn walk_form_descendants(
    dom: &EcsDom,
    entity: Entity,
    visitor: &mut dyn FnMut(Entity),
    depth: usize,
) {
    if depth >= MAX_ANCESTOR_DEPTH {
        return;
    }
    let mut child = dom.get_first_child(entity);
    while let Some(c) = child {
        if dom.world().get::<&FormControlState>(c).is_ok() {
            visitor(c);
        }
        walk_form_descendants(dom, c, visitor, depth + 1);
        child = dom.get_next_sibling(c);
    }
}

/// HTML §4.10.23 step 2 calls each resettable element's own reset
/// algorithm if this form is its owner. Callers handle the event first.
/// This walk collects descendants with FormControlState, so it can miss
/// external controls and include controls owned elsewhere
/// (`#11-form-owner-ecs-component`). It also visits non-resettable kinds
/// such as buttons (HTML §4.10.2).
///
/// Resetting the shared state leaves out the option selectedness and
/// dirtiness updates for select (HTML §4.10.7, `#11-select-value-split-sot`).
/// HTML §§4.10.5, 4.10.7 and 4.10.11 also require input, select and
/// textarea to clear user validity, which is missing here
/// (`#11-focus-change-user-validity`).
pub fn reset_form(dom: &mut EcsDom, form_entity: Entity) {
    let controls: Vec<Entity> = collect_form_entities(dom, form_entity);
    for entity in controls {
        // Distinguish `<output>` controls before borrowing the
        // FormControlState mutably so the same source-of-truth
        // (`fcs.kind`) drives both the per-kind reset and the
        // dispatch decision.  Re-reading `TagType` would add an
        // independent ECS lookup whose answer can drift from
        // `FormControlState::from_element`'s classification.
        let is_output = matches!(
            dom.world().get::<&FormControlState>(entity).map(|s| s.kind),
            Ok(FormControlKind::Output)
        );
        if let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(entity) {
            fcs.reset_value();
        }
        if is_output {
            reset_output_value_mode(dom, entity);
        }
    }
}

/// HTML §4.10.12 replaces all children with the default value, then
/// clears the default value override. This helper removes the value-mode
/// marker first and restores the saved text only if the marker was present.
/// In default mode it preserves the text but skips the required child
/// replacement (`#11-output-reset-default-mode-skips-replace-all`).
fn reset_output_value_mode(dom: &mut EcsDom, entity: Entity) {
    let was_in_value_mode = dom
        .world_mut()
        .remove_one::<OutputValueOverride>(entity)
        .is_ok();
    if !was_in_value_mode {
        return;
    }
    let default_text = dom
        .world()
        .get::<&OutputDefaultValue>(entity)
        .map(|d| d.0.clone())
        .unwrap_or_default();
    replace_children_with_text(dom, entity, default_text);
}

/// Drop every child of `entity` and append a single fresh text node
/// containing `text` (skipped if `text` is empty — output's reset to
/// an empty default leaves the element child-less, matching the
/// `textContent.set` behaviour for empty strings).
///
/// No `session.release(child)` call accompanies the removal because
/// `reset_form` runs without a session reference; any session-side
/// identity-map entries for the removed text/comment children become
/// stale and are pruned at the next GC sweep.  This matches the
/// session-less mutation precedent (`update_pattern` /
/// `dom.set_attribute` direct calls).
fn replace_children_with_text(dom: &mut EcsDom, entity: Entity, text: elidex_plugin::DomString) {
    let children: Vec<Entity> = dom.children(entity);
    for child in children {
        let _ = dom.remove_child(entity, child);
    }
    if !text.is_empty() {
        // DOM §4.4 *node document*: the text is created in `entity`'s.
        let owner = dom.node_document_for_new_nodes(entity);
        let text_node = dom.create_text_with_owner(text, owner);
        let _ = dom.append_child(entity, text_node);
    }
}

fn collect_form_entities(dom: &EcsDom, entity: Entity) -> Vec<Entity> {
    let mut result = Vec::new();
    walk_form_descendants(
        dom,
        entity,
        &mut |c| {
            result.push(c);
        },
        0,
    );
    result
}

#[cfg(test)]
#[path = "submit_tests.rs"]
mod tests;
