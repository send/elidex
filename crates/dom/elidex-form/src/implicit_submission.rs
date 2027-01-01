//! Implicit submission (HTML §4.10.22.2).

use elidex_ecs::{EcsDom, ElementNameQuery, Entity};
use elidex_plugin::DomString;

use crate::{
    form_owned_controls, is_effectively_disabled, is_submit_button, resolve_form_owner,
    FormControlKind,
};

/// What an implicit submission does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImplicitSubmission {
    /// Fire a `click` at the default button of the form.
    ClickDefaultButton(Entity),
    /// Submit the form from itself, without a submitter.
    SubmitFromForm,
}

/// The steps to *implicitly submit* the form owner of `control` from `control`. `None`
/// means that nothing happens.
#[must_use]
pub fn implicit_submission(dom: &EcsDom, control: Entity) -> Option<ImplicitSubmission> {
    let form = resolve_form_owner(dom, control)?;
    // An image button is a submit button too. Until a click on it submits
    // (`#11-input-image-state`), the form is submitted from itself in its place, also for
    // a key on the image button, which takes keys as a text control.
    if is_image(dom, control) {
        return Some(ImplicitSubmission::SubmitFromForm);
    }
    let controls = form_owned_controls(dom, form);
    let is_default = |&&c: &&Entity| is_submit_button(dom, c) || is_image(dom, c);
    if let Some(&button) = controls.iter().find(is_default) {
        return if is_effectively_disabled(dom, button) {
            None
        } else if is_image(dom, button) {
            Some(ImplicitSubmission::SubmitFromForm)
        } else {
            Some(ImplicitSubmission::ClickDefaultButton(button))
        };
    }
    let mut fields = controls.iter().filter(|&&c| counts_as_field(dom, c));
    let only_field = fields.next().filter(|_| fields.next().is_none());
    (only_field == Some(&control)).then_some(ImplicitSubmission::SubmitFromForm)
}

/// Whether `control` is an `input` in one of the states that an *implicit submission form*
/// has exactly one of.
fn counts_as_field(dom: &EcsDom, control: Entity) -> bool {
    if !dom.matches_element_name(control, ElementNameQuery::Html("input")) {
        return false;
    }
    let kind = dom.with_attribute(control, "type", |value| {
        FormControlKind::of_input(value.and_then(DomString::as_scalar))
    });
    matches!(
        kind,
        FormControlKind::TextInput
            | FormControlKind::Search
            | FormControlKind::Tel
            | FormControlKind::Url
            | FormControlKind::Email
            | FormControlKind::Password
            | FormControlKind::Number
            // No keyword gives an `input` these kinds: the `type` is invalid, which is Text
            // (`#11-input-type-keyword-state-mapping`).
            | FormControlKind::Select
            | FormControlKind::TextArea
    )
}

fn is_image(dom: &EcsDom, control: Entity) -> bool {
    dom.matches_element_name(control, ElementNameQuery::Html("input"))
        && dom.with_attribute(control, "type", |value| {
            value
                .and_then(DomString::as_scalar)
                .is_some_and(|value| value.eq_ignore_ascii_case("image"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::attached_element;
    use elidex_ecs::Attributes;

    /// A form with a control for each of `controls` (a tag and its attributes), and the
    /// answer for the one with the ID `from`: the ID of the button, or `form`.
    fn answer(controls: &[(&str, &[(&str, &str)])], from: &str) -> Option<String> {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("id", "f");
        let form = dom.create_element_ownerless_fixture("form", attrs);
        assert!(dom.append_child(document, form));
        for (tag, attrs) in controls {
            let control = attached_element(&mut dom, tag, attrs);
            // A control that names its form is outside of it.
            let outside = attrs.iter().any(|(name, _)| *name == "form");
            let parent = if outside { document } else { form };
            assert!(dom.append_child(parent, control));
        }
        let control = dom.find_by_id(document, from.into()).expect("the control");
        Some(match implicit_submission(&dom, control)? {
            ImplicitSubmission::SubmitFromForm => "form".to_owned(),
            ImplicitSubmission::ClickDefaultButton(button) => {
                let id = dom.get_attribute(button, "id").expect("an ID");
                id.to_scalar().into_owned()
            }
        })
    }

    const FIELD: (&str, &[(&str, &str)]) = ("input", &[("id", "t")]);
    const SECOND: (&str, &[(&str, &str)]) = ("input", &[("id", "u")]);
    const BUTTON: (&str, &[(&str, &str)]) = ("button", &[("id", "b")]);

    #[test]
    fn the_first_submit_button_is_clicked() {
        let other = ("button", &[("id", "c")] as &[_]);
        let plain = ("button", &[("type", "button"), ("id", "p")] as &[_]);
        let external = ("button", &[("form", "f"), ("id", "e")] as &[_]);
        for (controls, button) in [
            (vec![FIELD, BUTTON, other], "b"),
            (vec![FIELD, plain, other, BUTTON], "c"),
            (vec![BUTTON, FIELD, SECOND], "b"),
            (vec![FIELD, external], "e"),
        ] {
            assert_eq!(answer(&controls, "t").as_deref(), Some(button));
        }
    }

    #[test]
    fn a_disabled_default_button_stops_it() {
        let off = ("button", &[("disabled", ""), ("id", "b")] as &[_]);
        let other = ("button", &[("id", "c")] as &[_]);
        assert_eq!(answer(&[FIELD, off, other], "t"), None);
    }

    #[test]
    fn an_image_button_is_a_default_button() {
        let image = ("input", &[("type", "IMAGE"), ("id", "i")] as &[_]);
        let off = ("input", &[("type", "image"), ("disabled", "")] as &[_]);
        for (controls, from, expected) in [
            (vec![FIELD, SECOND, image, BUTTON], "t", Some("form")),
            (vec![FIELD, off, BUTTON], "t", None),
            (vec![FIELD, BUTTON, image], "t", Some("b")),
            (vec![FIELD, SECOND, BUTTON, image], "i", Some("form")),
        ] {
            assert_eq!(answer(&controls, from).as_deref(), expected);
        }
    }

    #[test]
    fn without_a_button_the_only_field_submits() {
        assert_eq!(answer(&[FIELD], "t").as_deref(), Some("form"));
        assert_eq!(answer(&[FIELD, SECOND], "t"), None);
        let external = ("input", &[("form", "f"), ("id", "e")] as &[_]);
        assert_eq!(answer(&[FIELD, external], "t"), None);
        assert_eq!(answer(&[external], "e").as_deref(), Some("form"));
        // Another control of the form is not its field.
        let date = ("input", &[("type", "date"), ("id", "d")] as &[_]);
        assert_eq!(answer(&[FIELD, date], "d"), None);
    }

    #[test]
    fn the_types_that_count_as_a_field() {
        for (kind, counts) in [
            ("text", true),
            ("SEARCH", true),
            ("tel", true),
            ("url", true),
            ("email", true),
            ("password", true),
            ("number", true),
            ("unknown", true),
            ("textarea", true),
            ("select-one", true),
            ("date", false),
            ("month", false),
            ("week", false),
            ("time", false),
            ("datetime-local", false),
            ("color", false),
            ("range", false),
            ("checkbox", false),
            ("radio", false),
            ("file", false),
            ("hidden", false),
            ("reset", false),
            ("button", false),
        ] {
            let attrs = [("type", kind), ("id", "u")];
            let answer = answer(&[FIELD, ("input", &attrs)], "t");
            assert_eq!(answer.is_none(), counts, "{kind}");
        }
        for tag in ["textarea", "select", "output"] {
            let answer = answer(&[FIELD, (tag, &[])], "t");
            assert_eq!(answer.as_deref(), Some("form"), "{tag}");
        }
    }

    #[test]
    fn a_control_without_a_form_submits_nothing() {
        let stray = ("input", &[("form", "other"), ("id", "t")] as &[_]);
        assert_eq!(answer(&[stray, BUTTON], "t"), None);
    }
}
