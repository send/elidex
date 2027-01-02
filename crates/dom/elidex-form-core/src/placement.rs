//! The part of a form control's state that depends on where the control is.

use elidex_ecs::Attributes;

/// Marks a control of template contents that the parser of a fragment created, until an
/// insertion places it, and a clone of such a control. Its [`FormControlState`] holds its
/// value, its checkedness and its own attributes. What its place decides is written at the
/// insertion: the disabled state by a `fieldset`, and the `ElementState`.
///
/// Once an insertion is delivered, no control under the inserted node is marked, so none is
/// in the tree of a document.
///
/// [`FormControlState`]: crate::FormControlState
#[derive(Debug, Clone, Copy)]
pub struct AwaitsPlacement;

/// The `disabled`, `readonly` and `required` attributes of a form control, each of them for
/// the elements that have it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreationFlags {
    pub disabled: bool,
    pub readonly: bool,
    pub required: bool,
}

impl CreationFlags {
    #[must_use]
    pub fn of_element(tag: &str, attrs: &Attributes) -> Self {
        let has = |name, tags: &[&str]| tags.contains(&tag) && attrs.contains(name);
        Self {
            disabled: has("disabled", &["input", "button", "textarea", "select"]),
            readonly: has("readonly", &["input", "textarea"]),
            required: has("required", &["input", "textarea", "select"]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_needs_an_element_that_has_the_attribute() {
        let mut attrs = Attributes::default();
        for name in ["disabled", "readonly", "required"] {
            attrs.set(name, "");
        }
        for (tag, expected) in [
            ("input", [true, true, true]),
            ("textarea", [true, true, true]),
            ("select", [true, false, true]),
            ("button", [true, false, false]),
            ("output", [false, false, false]),
        ] {
            let flags = CreationFlags::of_element(tag, &attrs);
            let flags = [flags.disabled, flags.readonly, flags.required];
            assert_eq!(flags, expected, "{tag}");
        }
    }
}
