//! The activation behavior of buttons, and the submission and the reset of their forms.

use elidex_ecs::{DocumentEncoding, EncodingParsedUrl, Entity};
use elidex_form::{FormControlKind, FormControlState, FormDataEntry, FormSubmission};
use elidex_plugin::sandbox::forms_allowed;
use elidex_script_session::{
    append_request, ActivationHost, DispatchEvent, FormNavigation, NavigationRequest,
    NavigationType, OutboundRequest, PostBody,
};

/// The activation behavior of a submit, image or reset button (HTML §4.10.6, §4.10.5.1.18,
/// §4.10.5.1.19, §4.10.5.1.20). Nothing for another element.
///
/// It reads what the button is now: a listener of the click can have changed it.
pub fn activate_button(host: &mut dyn ActivationHost, button: Entity) {
    let dom = &*host.dom();
    if elidex_form::is_effectively_disabled(dom, button) {
        return;
    }
    let Some(form) = elidex_form::resolve_form_owner(dom, button) else {
        return;
    };
    let is_reset = dom
        .world()
        .get::<&FormControlState>(button)
        .is_ok_and(|control| control.kind == FormControlKind::ResetButton);
    if elidex_form::is_submit_button(dom, button) {
        submit_form(host, form, Some(button));
    } else if elidex_form::is_image_button(dom, button) {
        // §4.10.5.1.19 submits from the button. Its coordinate, `formaction` and
        // `formmethod` are missing here (`#11-input-image-state`).
        submit_form(host, form, None);
    } else if is_reset {
        reset_form(host, form);
    }
}

/// *Reset* a form (HTML §4.10.23).
fn reset_form(host: &mut dyn ActivationHost, form: Entity) {
    if !host.fire(&mut DispatchEvent::new("reset", form)) {
        return;
    }
    let records = elidex_form::reset_form(host.dom(), form);
    if !records.is_empty() {
        host.deliver_records(&records);
    }
}

/// *Submit* `form` from `submitter`, or from itself without one (HTML §4.10.22.3). If it
/// navigates, an [`OutboundRequest::Form`] is on the document afterwards, with all that the
/// navigation needs decided. The caller has it performed.
pub fn submit_form(host: &mut dyn ActivationHost, form: Entity, submitter: Option<Entity>) {
    // Steps 1 and 4.
    if cannot_navigate(host, form) || !forms_allowed(host.sandbox_flags()) {
        return;
    }
    let goes_on = elidex_form::during_submission_events(host, ActivationHost::dom, form, |host| {
        host.fire(&mut DispatchEvent::new("submit", form))
    });
    // `None` is steps 2 and 5.1. Steps 5.8 and 5.9: a listener can have removed the form.
    if goes_on != Some(true) || cannot_navigate(host, form) {
        return;
    }
    // Step 7. The entries are sent as UTF-8, so `_charset_` names it.
    let encoding = DocumentEncoding::default();
    let entries = elidex_form::collect_entry_list(host.dom(), form, submitter, encoding);
    // Steps 10 to 12. `None` is step 11.1: no dialog around the form.
    match elidex_form::build_form_submission(host.dom(), form, submitter, entries) {
        Some(FormSubmission::Navigate {
            action,
            method,
            data,
            enctype: _, // Each one is sent as urlencoded.
        }) => request_navigation(host, &action, &method, &data),
        // Step 11.6. `close` fires if the dialog was open (*close the dialog* step 13).
        Some(FormSubmission::Dialog { subject, result }) => {
            let was_open = elidex_dom_api::close_the_dialog(host.dom(), subject, result.as_ref());
            if was_open {
                let mut close = DispatchEvent::new("close", subject);
                close.bubbles = false;
                close.cancelable = false;
                host.fire(&mut close);
            }
        }
        None => {}
    }
}

/// Whether `form` cannot navigate (HTML §4.6.5): it is not connected, or not in the
/// document that is shown.
fn cannot_navigate(host: &mut dyn ActivationHost, form: Entity) -> bool {
    let document = host.document();
    let dom = host.dom();
    !dom.is_connected(form) || dom.node_document(form) != Some(document)
}

/// Steps 13 to 26, without a target: the navigable is the one of the document.
fn request_navigation(
    host: &mut dyn ActivationHost,
    action: &str,
    method: &str,
    entries: &[FormDataEntry],
) {
    let document = host.document();
    let document_url = host.document_url();
    // Step 13: an empty action is the document's URL. Step 14 parses any other one.
    let action = if action.is_empty() {
        Some(document_url.clone())
    } else {
        let environment = elidex_dom_api::url_environment(host.dom(), document, &document_url);
        environment
            .parse(action)
            .ok()
            .map(EncodingParsedUrl::into_url)
    };
    let Some(mut url) = action.filter(|url| host.allows_navigation(url)) else {
        return;
    };
    // "Mutate action URL" replaces the query, also with an empty one. "Submit as entity
    // body" goes to the action as it is. Both keep the fragment.
    let encoded = encode(entries);
    let post = if method == "post" {
        Some(PostBody {
            content_type: "application/x-www-form-urlencoded",
            bytes: encoded.into_bytes(),
        })
    } else {
        url.set_query(Some(&encoded));
        None
    };
    // Steps 24 and 25.
    let nav_type = if host.dom().is_completely_loaded(document) {
        NavigationType::Push
    } else {
        NavigationType::Replace
    };
    let navigation = NavigationRequest {
        url: url.into(),
        document_url,
        nav_type,
    };
    let request = OutboundRequest::Form(FormNavigation { navigation, post });
    append_request(host.dom(), document, request);
}

fn encode(entries: &[FormDataEntry]) -> String {
    #[cfg(test)]
    tests::ENCODINGS.set(tests::ENCODINGS.get() + 1);
    elidex_form::encode_form_urlencoded(entries)
}

#[cfg(test)]
mod tests;
