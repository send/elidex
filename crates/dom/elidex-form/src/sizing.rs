//! Intrinsic sizing for form controls.

use elidex_ecs::{EcsDom, Entity};
use elidex_form_core::{options_of, with_option_label};
use elidex_plugin::Size;

use crate::{FormControlKind, FormControlState};

/// Default intrinsic width for text inputs (CSS pixels).
const TEXT_INPUT_WIDTH: f32 = 173.0;
/// Default intrinsic height for text inputs (CSS pixels).
const TEXT_INPUT_HEIGHT: f32 = 21.0;

/// Default intrinsic width for checkboxes (CSS pixels).
const CHECKBOX_SIZE: f32 = 13.0;

/// Default intrinsic width for submit/button inputs (CSS pixels).
const BUTTON_MIN_WIDTH: f32 = 54.0;
/// Default intrinsic height for buttons (CSS pixels).
const BUTTON_HEIGHT: f32 = 21.0;

/// Line height used for textarea row calculation (CSS pixels).
const TEXTAREA_LINE_HEIGHT: f32 = 18.0;
/// Average character width used for textarea column calculation (CSS pixels).
/// Approximation of 8px average char width at 13px font-size (monospace ~0.6em).
const TEXTAREA_CHAR_WIDTH: f32 = 8.0;

/// Default intrinsic width for select elements (CSS pixels).
const SELECT_WIDTH: f32 = 173.0;
/// Default intrinsic height for select elements (CSS pixels).
const SELECT_HEIGHT: f32 = 21.0;

/// Approximate character width for select option text measurement.
const SELECT_CHAR_WIDTH: f32 = 7.0;
/// Padding for select dropdown arrow.
const SELECT_ARROW_WIDTH: f32 = 20.0;

/// Returns the intrinsic size for a form control.
///
/// Used by the layout engine as a replaced-element fallback when no
/// explicit CSS width/height is set.
#[must_use]
pub fn form_intrinsic_size(dom: &EcsDom, control: Entity, state: &FormControlState) -> Size {
    intrinsic_size_of_state(state).unwrap_or_else(|| {
        // Based on the longest shown label.
        let max_len = options_of(dom, control)
            .map(|step| with_option_label(dom, step.node, |label| label.chars().count()))
            .max()
            .unwrap_or(0);
        #[allow(clippy::cast_precision_loss)]
        let w = ((max_len as f32) * SELECT_CHAR_WIDTH + SELECT_ARROW_WIDTH).max(SELECT_WIDTH);
        Size::new(w, SELECT_HEIGHT)
    })
}

/// The intrinsic size of a control that `state` alone decides. That of a select comes
/// from its options in the tree, so it has none here.
#[must_use]
pub fn intrinsic_size_of_state(state: &FormControlState) -> Option<Size> {
    Some(match state.kind {
        FormControlKind::Checkbox | FormControlKind::Radio => {
            Size::new(CHECKBOX_SIZE, CHECKBOX_SIZE)
        }
        FormControlKind::SubmitButton | FormControlKind::ResetButton | FormControlKind::Button => {
            Size::new(BUTTON_MIN_WIDTH, BUTTON_HEIGHT)
        }
        FormControlKind::TextArea => {
            let rows = state.rows.max(1);
            let cols = state.cols.max(1);
            #[allow(clippy::cast_precision_loss)]
            let w = (cols as f32) * TEXTAREA_CHAR_WIDTH;
            #[allow(clippy::cast_precision_loss)]
            let h = (rows as f32) * TEXTAREA_LINE_HEIGHT;
            Size::new(w, h)
        }
        FormControlKind::Select => return None,
        // Hidden inputs have no visual footprint.
        FormControlKind::Hidden => Size::ZERO,
        // Text-like inputs, specialised types, and output elements use text input size.
        FormControlKind::TextInput
        | FormControlKind::Password
        | FormControlKind::Email
        | FormControlKind::Url
        | FormControlKind::Tel
        | FormControlKind::Search
        | FormControlKind::Number
        | FormControlKind::Range
        | FormControlKind::Color
        | FormControlKind::Date
        | FormControlKind::DatetimeLocal
        | FormControlKind::Time
        | FormControlKind::Week
        | FormControlKind::Month
        | FormControlKind::File
        | FormControlKind::Output
        | FormControlKind::Meter
        | FormControlKind::Progress => Size::new(TEXT_INPUT_WIDTH, TEXT_INPUT_HEIGHT),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::Attributes;

    fn make_state(kind: FormControlKind, rows: u32, cols: u32) -> FormControlState {
        let mut state = FormControlState::default();
        state.kind = kind;
        state.rows = rows;
        state.cols = cols;
        state
    }

    fn size_of(state: &FormControlState) -> Size {
        let mut dom = EcsDom::new();
        let control = dom.create_element_ownerless_fixture("input", Attributes::default());
        form_intrinsic_size(&dom, control, state)
    }

    #[test]
    fn text_input_size() {
        let state = make_state(FormControlKind::TextInput, 0, 0);
        let size = size_of(&state);
        assert!(size.width > 0.0);
        assert!(size.height > 0.0);
    }

    #[test]
    fn textarea_size_from_rows_cols() {
        let state = make_state(FormControlKind::TextArea, 5, 40);
        let size = size_of(&state);
        assert_eq!(size.width, 40.0 * 8.0);
        assert_eq!(size.height, 5.0 * 18.0);
    }

    #[test]
    fn textarea_default_rows_cols() {
        let state = make_state(FormControlKind::TextArea, 2, 20);
        let size = size_of(&state);
        assert_eq!(size.width, 20.0 * 8.0);
        assert_eq!(size.height, 2.0 * 18.0);
    }

    #[test]
    fn checkbox_is_square() {
        let state = make_state(FormControlKind::Checkbox, 0, 0);
        let size = size_of(&state);
        assert_eq!(size.width, size.height);
    }
}
