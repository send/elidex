//! Form validation (HTML §4.10.21, Constraints).

use std::sync::OnceLock;

use elidex_ecs::{EcsDom, ElementNameQuery, Entity};
use elidex_plugin::DomString;

use crate::input::{
    allowed_value_step, convert_value_to_number, is_step_aligned, maximum, minimum, step_base,
};
use crate::radio_group::{group_is_checked, is_radio_missing};
use crate::{FormControlKind, FormControlState};

mod custom_message;

pub use custom_message::set_custom_validity;
use custom_message::{custom_message, CustomValidityMessage};

/// HTML §4.10.21.1 makes submittable elements candidates unless barred.
/// This predicate drives willValidate and the checks in §§4.10.21.2–3.
/// A disabled control can still have a custom error. ValidityState getters
/// therefore read the constraints independently of this predicate.
#[must_use]
pub fn is_constraint_validation_candidate(
    state: &FormControlState,
    entity: Entity,
    dom: &EcsDom,
) -> bool {
    if !state.kind.is_submittable() {
        return false;
    }
    // HTML §§4.10.5.1.20, 4.10.5.1.21 and 4.10.6 bar a button that does not submit.
    // The kind alone does not tell: a `button` with `command`, or a child of a
    // `select`, has the submit button kind and does not submit.
    if matches!(
        state.kind,
        FormControlKind::SubmitButton | FormControlKind::ResetButton | FormControlKind::Button
    ) && !crate::is_submit_button(dom, entity)
    {
        return false;
    }
    if matches!(state.kind, FormControlKind::Hidden) {
        return false;
    }
    // HTML §4.10.5.3.3 bars every input with `readonly`, also of a type to
    // which the attribute does not apply; §4.10.11 bars such a textarea.
    let is_input = || dom.matches_element_name(entity, ElementNameQuery::Html("input"));
    if state.readonly && (state.kind.readonly_applies() || is_input()) {
        return false;
    }
    !crate::is_effectively_disabled(dom, entity) && !crate::has_datalist_ancestor(dom, entity)
}

/// Single-address validation regex from HTML §4.10.5.1.5, Email state.
fn email_regex() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(
            r"^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$",
        )
        .expect("email regex is valid")
    })
}

/// Validity state for a form control (HTML §4.10.21.3, The constraint validation API).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // HTML spec defines validity as individual boolean constraints.
pub struct ValidityState {
    /// The value is missing but the control is required.
    pub value_missing: bool,
    /// The value doesn't match the `type` (e.g., email/url format).
    pub type_mismatch: bool,
    /// The value doesn't match the `pattern` attribute.
    pub pattern_mismatch: bool,
    /// The value is shorter than `minlength`.
    pub too_short: bool,
    /// The value is longer than `maxlength`.
    pub too_long: bool,
    /// The value is less than `min`.
    pub range_underflow: bool,
    /// The value is greater than `max`.
    pub range_overflow: bool,
    /// The value does not match the `step` constraint.
    pub step_mismatch: bool,
    /// The value is not in a format the user agent can parse (e.g., bad number).
    pub bad_input: bool,
    /// A custom validity message has been set via `setCustomValidity()`.
    pub custom_error: bool,
}

impl ValidityState {
    /// Returns `true` if the control is valid.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self.value_missing
            && !self.type_mismatch
            && !self.pattern_mismatch
            && !self.too_short
            && !self.too_long
            && !self.range_underflow
            && !self.range_overflow
            && !self.step_mismatch
            && !self.bad_input
            && !self.custom_error
    }

    /// The message for a constraint other than the custom error, empty if the
    /// control satisfies them all. VM-defined priority for simultaneous failures.
    fn message(&self, kind: FormControlKind) -> &'static str {
        if self.bad_input {
            "Enter a value in the requested format."
        } else if self.value_missing {
            "Fill in this field or make a selection."
        } else if self.type_mismatch {
            match kind {
                FormControlKind::Email => "Enter a valid email address.",
                FormControlKind::Url => "Enter a valid URL.",
                _ => "Enter a value of the requested type.",
            }
        } else if self.pattern_mismatch {
            "Match the requested pattern."
        } else if self.too_short {
            "Lengthen this value to meet the minimum length."
        } else if self.too_long {
            "Shorten this value to meet the maximum length."
        } else if self.range_underflow {
            "Enter a value at or above the minimum."
        } else if self.range_overflow {
            "Enter a value at or below the maximum."
        } else if self.step_mismatch {
            "Choose a value that matches the allowed step."
        } else {
            ""
        }
    }
}

/// The validity state of an element with the constraint validation API, with or
/// without a form state. Without one only the custom error can hold.
#[must_use]
pub fn validity(dom: &EcsDom, element: Entity) -> ValidityState {
    if let Ok(state) = dom.world().get::<&FormControlState>(element) {
        return validate_control(&state, element, dom);
    }
    let mut validity = ValidityState::default();
    check_custom_error(&mut validity, dom, element);
    validity
}

/// The `validationMessage` of an element (HTML §4.10.21.3): empty unless it is a
/// candidate for constraint validation that does not satisfy its constraints. The
/// custom validity error message comes before the built-in messages.
#[must_use]
pub fn validation_message(dom: &EcsDom, element: Entity) -> DomString {
    let Ok(state) = dom.world().get::<&FormControlState>(element) else {
        return DomString::default();
    };
    if !is_constraint_validation_candidate(&state, element, dom) {
        return DomString::default();
    }
    custom_message(dom, element).unwrap_or_else(|| {
        validate_control(&state, element, dom)
            .message(state.kind)
            .into()
    })
}

fn check_custom_error(validity: &mut ValidityState, dom: &EcsDom, element: Entity) {
    validity.custom_error = dom.world().get::<&CustomValidityMessage>(element).is_ok();
}

/// Validate a form control and return its validity state.
#[must_use]
pub fn validate_control(state: &FormControlState, entity: Entity, dom: &EcsDom) -> ValidityState {
    validate_group_member(state, entity, dom, || group_is_checked(dom, entity, state))
}

/// [`validate_control`] for a caller that knows the radio button groups. For a radio
/// button `group_is_checked` tells whether another member of its group is checked.
#[must_use]
pub fn validate_group_member(
    state: &FormControlState,
    entity: Entity,
    dom: &EcsDom,
    group_is_checked: impl FnOnce() -> bool,
) -> ValidityState {
    let mut validity = ValidityState::default();

    // Check kind-specific constraints before the shared custom error check.
    match state.kind {
        FormControlKind::TextInput
        | FormControlKind::Password
        | FormControlKind::TextArea
        | FormControlKind::Tel
        | FormControlKind::Search => {
            check_text_constraints(&mut validity, state, entity, dom);
        }
        FormControlKind::Select => {
            // An `input` has this kind through `type=select-one`, and has no options.
            validity.value_missing = state.required
                && if dom.matches_element_name(entity, ElementNameQuery::Html("select")) {
                    crate::select_is_missing(dom, entity)
                } else {
                    state.value.is_empty()
                };
        }
        FormControlKind::Email => {
            check_text_constraints(&mut validity, state, entity, dom);
            check_email_type(&mut validity, state);
        }
        FormControlKind::Url => {
            check_text_constraints(&mut validity, state, entity, dom);
            check_url_type(&mut validity, state);
        }
        // Number and the five date/time states use the same checks with
        // type-specific numeric conversions. Validation tests the stored
        // value. It shares the step base and alignment predicate with
        // apply_step, including the precision defect described in check_step
        // (#11-input-number-decimal-precision).
        FormControlKind::Number
        | FormControlKind::Date
        | FormControlKind::DatetimeLocal
        | FormControlKind::Time
        | FormControlKind::Week
        | FormControlKind::Month => {
            check_required(&mut validity, state, entity, dom);
            check_bad_input(&mut validity, state);
            check_range(&mut validity, state);
            check_step(&mut validity, state);
        }
        // HTML §4.10.5.1.15.
        FormControlKind::Checkbox => validity.value_missing = state.required && !state.checked,
        FormControlKind::Radio => {
            validity.value_missing = is_radio_missing(state, group_is_checked);
        }
        FormControlKind::Range => {
            // Range writes attempt to correct underflow, overflow and step
            // mismatch (HTML §4.10.5.1.13). Check the stored value against
            // the bounds and step grid without repeating those corrections.
            check_range(&mut validity, state);
            check_step(&mut validity, state);
        }
        // No value checks here. File's required check depends on selected
        // files and is deferred. The custom message check below still runs.
        FormControlKind::SubmitButton
        | FormControlKind::ResetButton
        | FormControlKind::Button
        | FormControlKind::Color
        | FormControlKind::File
        | FormControlKind::Hidden
        | FormControlKind::Output
        | FormControlKind::Meter
        | FormControlKind::Progress => {}
    }

    // HTML §§4.10.21.1 and 4.10.21.3: a nonempty message sets customError.
    // valid is true only when all ten error flags are false. Clearing the
    // message therefore leaves the control invalid if another flag is set.
    check_custom_error(&mut validity, dom, entity);

    validity
}

/// Common validation for text-like controls: required + length + pattern.
fn check_text_constraints(
    validity: &mut ValidityState,
    state: &FormControlState,
    entity: Entity,
    dom: &EcsDom,
) {
    check_required(validity, state, entity, dom);
    check_length(validity, state);
    // HTML §4.10.11: `pattern` is absent from the textarea content attributes.
    if state.kind != FormControlKind::TextArea {
        check_pattern(validity, state);
    }
}

fn check_required(
    validity: &mut ValidityState,
    state: &FormControlState,
    entity: Entity,
    dom: &EcsDom,
) {
    // HTML §§4.10.5.3.4 and 4.10.11 require mutability for value-mode
    // inputs and textarea. Other control kinds have their own missing rules.
    if state.required
        && state.value.is_empty()
        && !(state.readonly && state.kind.readonly_applies())
        && !crate::is_effectively_disabled(dom, entity)
    {
        tracing::debug!(kind = ?state.kind, name = ?state.name, "validation: value_missing (required)");
        validity.value_missing = true;
    }
}

fn check_length(validity: &mut ValidityState, state: &FormControlState) {
    // Both apply to a dirty value that a user edit was the last to change.
    if !state.user_edited {
        return;
    }
    if state.minlength.is_none() && state.maxlength.is_none() {
        return;
    }
    let length = state.api_value_length();
    if let Some(min) = state.minlength {
        if length != 0 && length < min {
            tracing::debug!(kind = ?state.kind, name = ?state.name, minlength = min, length, "validation: too_short");
            validity.too_short = true;
        }
    }
    if let Some(max) = state.maxlength {
        if length > max {
            validity.too_long = true;
        }
    }
}

fn check_pattern(validity: &mut ValidityState, state: &FormControlState) {
    // HTML §4.10.5.3.6 checks nonempty values against the compiled pattern.
    // When multiple is specified and applies, each value must match. This path
    // tests the whole string once (#11-input-pattern-multiple-values).
    if state.value.is_empty() {
        return;
    }

    match &state.cached_pattern_regex {
        // No compiled regex: this also covers engine-specific rejection in compile_pattern_regex.
        None | Some(None) => {}
        // Valid cached regex.
        Some(Some(re)) => {
            if !re.is_match(&state.value()) {
                tracing::debug!(kind = ?state.kind, name = ?state.name, pattern = ?state.pattern, value_len = state.value().len(), "validation: pattern_mismatch");
                validity.pattern_mismatch = true;
            }
        }
    }
}

/// Suffering from bad input (HTML §4.10.21.1): the value is non-empty
/// but the user agent cannot convert it to a number.  Kind-agnostic —
/// it reuses the canonical `convert_value_to_number`, which is the
/// strict valid-floating-point parse for the numeric states (rejecting
/// `"inf"`/`"NaN"`/trailing junk, which Rust's `f64::parse` would
/// otherwise accept) and the strict valid-`<type>`-string parse for the
/// date/time states (an out-of-grammar / over-precision stored value is
/// the error case).  An empty value is never bad input.
fn check_bad_input(validity: &mut ValidityState, state: &FormControlState) {
    if !state.value.is_empty() && convert_value_to_number(state).is_none() {
        tracing::debug!(kind = ?state.kind, name = ?state.name, "validation: bad_input");
        validity.bad_input = true;
    }
}

/// HTML §4.10.5.1.5 validates a single address when `multiple` is absent.
/// With `multiple`, it validates an address list. Applying the single-address
/// regex to the entire list rejects valid lists (`#11-input-email-multiple-type-mismatch`).
fn check_email_type(validity: &mut ValidityState, state: &FormControlState) {
    if state.value.is_empty() {
        return;
    }
    if !email_regex().is_match(&state.value()) {
        tracing::debug!(kind = ?state.kind, name = ?state.name, value_len = state.value().len(), "validation: email type_mismatch");
        validity.type_mismatch = true;
    }
}

/// Engine-defined URL validation limit, in UTF-8 bytes. HTML §4.10.5.1.4
/// checks for a valid absolute URL without imposing this length limit.
/// Longer valid URLs incorrectly get typeMismatch (`#11-input-url-validation-length-cap`).
const MAX_URL_INPUT_LENGTH: usize = 2048;

fn check_url_type(validity: &mut ValidityState, state: &FormControlState) {
    if state.value.is_empty() {
        return;
    }
    if state.value().len() > MAX_URL_INPUT_LENGTH {
        tracing::debug!(kind = ?state.kind, name = ?state.name, value_len = state.value().len(), "validation: url type_mismatch (too long)");
        validity.type_mismatch = true;
        return;
    }
    if url::Url::parse(&state.value()).is_err() {
        tracing::debug!(kind = ?state.kind, name = ?state.name, value_len = state.value().len(), "validation: url type_mismatch");
        validity.type_mismatch = true;
    }
}

/// Check the `min`/`max` range constraints (HTML §4.10.5.3.7),
/// kind-agnostic across number/date/time.  The value is read through
/// `convert_value_to_number` (so each date/time type maps into its own
/// number space) and compared against the canonical `minimum` /
/// `maximum`.  An empty or unparseable value yields no range verdict
/// (the error case is handled by `check_bad_input`).
///
/// A type with a **periodic domain** (`time`) where `max < min` has a
/// *reversed range*: a value strictly between `max` and `min` is
/// *simultaneously* suffering an underflow and an overflow, while values
/// outside that band (the wrap-around interval) are in range.  For every
/// other case the determination is the plain `val < min` / `val > max`
/// (which, for a non-periodic type configured with `max < min`, already
/// flags every value as at least one of the two, per the spec note).
fn check_range(validity: &mut ValidityState, state: &FormControlState) {
    let Some(val) = convert_value_to_number(state) else {
        return;
    };
    let min = minimum(state);
    let max = maximum(state);

    if crate::datetime::is_periodic_domain(state.kind) {
        if let (Some(lo), Some(hi)) = (min, max) {
            if hi < lo {
                // Reversed range: only the (max, min) band is invalid.
                if val > hi && val < lo {
                    validity.range_underflow = true;
                    validity.range_overflow = true;
                }
                return;
            }
        }
    }

    if let Some(lo) = min {
        if val < lo {
            validity.range_underflow = true;
        }
    }
    if let Some(hi) = max {
        if val > hi {
            validity.range_overflow = true;
        }
    }
}

/// HTML §4.10.5.3.8: a step mismatch requires an allowed value step
/// and a live value that converts to a number. A mismatch occurs if
/// the offset from the step base is not an integral multiple of that step.
///
/// `step_base` uses the first content attribute that converts to a number,
/// trying `min` before `value`. If neither converts, it uses the input
/// state's default step base if defined, or zero otherwise.
///
/// Validation and `apply_step` share `is_step_aligned`. Its floating-point
/// tolerance can hide a real step mismatch, a conformance defect tracked
/// by #11-input-number-decimal-precision.
fn check_step(validity: &mut ValidityState, state: &FormControlState) {
    // No allowed value step (`step="any"`) → never a step mismatch.
    let Some(step) = allowed_value_step(state) else {
        return;
    };
    // Empty / unparseable value → no step verdict (bad input handled by
    // `check_bad_input`).
    let Some(val) = convert_value_to_number(state) else {
        return;
    };
    if !is_step_aligned(val, step_base(state), step) {
        tracing::debug!(kind = ?state.kind, name = ?state.name, "validation: step_mismatch");
        validity.step_mismatch = true;
    }
}

/// Fixture for validation tests with no ancestor fieldset.
#[cfg(test)]
pub(crate) fn validate_detached(state: &FormControlState) -> ValidityState {
    let mut dom = EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("input", elidex_ecs::Attributes::default());
    validate_control(state, entity, &dom)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod datetime_validation_tests;
