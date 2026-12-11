//! Engine-independent leaf crate for form control state and pure derivations.
//!
//! Holds the [`FormControlState`] ECS component and its entire inherent
//! `impl` (the value model — Rust coherence E0116 binds it to the type's
//! crate), plus the pure derivation closure that reads that state:
//! constraint validation ([`validate_control`] / [`ValidityState`]), the
//! fieldset disabled-ancestry predicate ([`is_fieldset_disabled`]), value
//! sanitization, the step-grid + datetime primitives, the `value` IDL
//! value-mode cluster ([`ValueMode`] / [`ValueSetAction`]), and the
//! selection / clipboard value-model helpers ([`select_all`] /
//! [`delete_selection`] / [`clipboard_paste`] — pure `&mut FormControlState`
//! edits, not `&mut EcsDom` systems).
//!
//! Deps are `elidex-ecs` + `elidex-plugin` + `regex` + `url` + `tracing`
//! only — a true leaf with no path to `elidex-dom-api` / `elidex-css` /
//! `elidex-script-session`. The higher *systems* (reconciler / init /
//! radio / submit / select / fieldset push-propagation / value-mode
//! migration) live in `elidex-form`, which re-exports this crate's surface
//! so `elidex_form::X` keeps resolving for downstream crates.

mod clipboard;
mod datetime;
mod fieldset;
mod input;
mod reflect;
mod sanitize;
mod selection;
pub mod util;
mod validation;
mod value_mode;

pub use clipboard::{clipboard_copy, clipboard_cut, clipboard_paste};
pub use fieldset::{first_legend_child, is_fieldset_disabled, is_in_first_legend};
pub use input::{
    apply_step, form_control_key_input, form_control_key_input_action, resolve_input_list,
    sanitize_for_type_change, KeyAction, StepError,
};
pub use reflect::{
    input_visible_size, parse_nonnegative_integer, parse_positive_with_fallback,
    reflected_nonnegative, MAX_PATTERN_LENGTH,
};
pub use selection::{collapse_selection, delete_selection, extend_selection, select_all};
pub use validation::{is_constraint_validation_candidate, validate_control, ValidityState};
pub use value_mode::{ValueMode, ValueSetAction};

// `compile_pattern_regex` is crate-internal (callers: `update_pattern` /
// `from_input_element` below and `validation::tests`); re-export at the crate
// root so unqualified and `crate::compile_pattern_regex` paths keep resolving
// after the `reflect` split.
pub(crate) use reflect::compile_pattern_regex;

use elidex_ecs::Attributes;
use std::sync::Arc;

/// The kind of form control represented by an element.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FormControlKind {
    TextInput,
    Password,
    Checkbox,
    Radio,
    SubmitButton,
    ResetButton,
    Button,
    TextArea,
    Select,
    /// `<input type="email">`
    Email,
    /// `<input type="url">`
    Url,
    /// `<input type="tel">`
    Tel,
    /// `<input type="search">`
    Search,
    /// `<input type="number">`
    Number,
    /// `<input type="range">`
    Range,
    /// `<input type="color">`
    Color,
    /// `<input type="date">`
    Date,
    /// `<input type="datetime-local">`
    DatetimeLocal,
    /// `<input type="time">`
    Time,
    /// `<input type="week">`
    Week,
    /// `<input type="month">`
    Month,
    /// `<input type="file">`
    File,
    /// `<input type="hidden">` — not rendered, but participates in form data.
    Hidden,
    /// `<output>` element — displays calculation results.
    Output,
    /// `<meter>` element — scalar measurement within a known range.
    Meter,
    /// `<progress>` element — completion progress indicator.
    Progress,
}

impl FormControlKind {
    /// Returns `true` for text-editable control kinds (`TextInput`, `Password`, `TextArea`, and
    /// text-like input types: `Email`, `Url`, `Tel`, `Search`).
    #[must_use]
    pub fn is_text_control(self) -> bool {
        matches!(
            self,
            Self::TextInput
                | Self::Password
                | Self::TextArea
                | Self::Email
                | Self::Url
                | Self::Tel
                | Self::Search
        )
    }

    /// Returns `true` for single-line text input kinds (all text controls except `TextArea`).
    #[must_use]
    pub fn is_single_line_text(self) -> bool {
        self.is_text_control() && self != Self::TextArea
    }

    /// Returns `true` if the control supports the text-selection APIs
    /// (`selectionStart`/`selectionEnd`/`selectionDirection`,
    /// `setRangeText()`, `setSelectionRange()`).  Per the input-state
    /// apply-lists these apply only to Text (§4.10.5.1.2), Search,
    /// Telephone (§4.10.5.1.3), URL (§4.10.5.1.4), and Password
    /// (§4.10.5.1.6), plus `<textarea>` — they do **not** apply to the
    /// **Email** state (§4.10.5.1.5 lists `selectionStart`/`End`/
    /// `Direction`/`setRangeText`/`setSelectionRange` under "do not
    /// apply"; only `select()` applies), nor to number or the date/time
    /// states.  This is the canonical "setRangeText() applies" predicate —
    /// it also gates the §4.10.5.4 step-5 "has a text entry cursor
    /// position" move and the §4.10.5 type-change step-9 selectability
    /// transition.  (`Email` is therefore EXCLUDED here even though
    /// [`Self::is_text_control`] includes it for editing purposes.)
    #[must_use]
    pub fn supports_selection(self) -> bool {
        matches!(
            self,
            Self::TextInput
                | Self::Search
                | Self::Tel
                | Self::Url
                | Self::Password
                | Self::TextArea
        )
    }

    /// Returns `true` if the control has **selectable text** for the
    /// `select()` method to act on — the text-like states plus the number
    /// state, which elidex renders as editable text fields.
    ///
    /// `select()` applies to a broader set per the input-state apply-lists
    /// (it also lists the date/time states), but HTML "select() method"
    /// step 1 makes it a **no-op** for a control "that has no selectable
    /// text".  elidex renders the date/time states as pickers
    /// (`emit_button`), so they have no selectable text and `select()`
    /// must not record a selection for them — otherwise a stale range is
    /// observable via `selectionEnd` after a type change.  `select()`
    /// itself never throws (the no-op branch covers every other kind).
    #[must_use]
    pub fn has_selectable_text(self) -> bool {
        self.is_text_control() || matches!(self, Self::Number)
    }

    /// Returns `true` if the `readonly` attribute applies to this kind
    /// (HTML §4.10.5.3.3 for input and §4.10.11 for textarea).  `readonly` is
    /// meaningful for text-editable controls (`text`, `password`,
    /// `textarea`, `email`, `url`, `tel`, `search`) and the
    /// type-specific input subtypes that accept user editing (`number`,
    /// `date`, `datetime-local`, `time`, `week`, `month`).  For
    /// non-applicable kinds (`checkbox`, `radio`, `range`, `color`,
    /// `file`, `hidden`, button-typed) the attribute exists but has
    /// no effect — including for the constraint-validation barring
    /// rule.
    #[must_use]
    pub fn readonly_applies(self) -> bool {
        matches!(
            self,
            Self::TextInput
                | Self::Password
                | Self::TextArea
                | Self::Email
                | Self::Url
                | Self::Tel
                | Self::Search
                | Self::Number
                | Self::Date
                | Self::DatetimeLocal
                | Self::Time
                | Self::Week
                | Self::Month
        )
    }

    /// Returns `true` if this kind participates in form submission
    /// (submittable element — HTML §4.10.2 Categories).
    #[must_use]
    pub fn is_submittable(self) -> bool {
        matches!(
            self,
            Self::TextInput
                | Self::Password
                | Self::Checkbox
                | Self::Radio
                | Self::TextArea
                | Self::Select
                | Self::Email
                | Self::Url
                | Self::Tel
                | Self::Search
                | Self::Number
                | Self::Range
                | Self::Color
                | Self::Date
                | Self::DatetimeLocal
                | Self::Time
                | Self::Week
                | Self::Month
                | Self::File
                | Self::Hidden
        )
    }

    /// HTML §4.10.5.1.18 and §4.10.5.1.20 derive an input button's label
    /// from its current value attribute, including an explicitly empty value.
    #[must_use]
    pub fn input_button_label(self, value_attribute: Option<&str>) -> Option<&str> {
        match self {
            Self::SubmitButton => Some(value_attribute.unwrap_or("Submit")),
            Self::ResetButton => Some(value_attribute.unwrap_or("Reset")),
            _ => None,
        }
    }

    /// Map a `type` content-attribute value to a [`FormControlKind`]
    /// for the given tag.  Returns `None` for tags whose `type`
    /// attribute does not select a kind (e.g. `textarea` / `select`).
    /// Spec defaults: HTML §4.10.5.1 (input → "text"), §4.10.6 (button
    /// → "submit").
    #[must_use]
    pub fn from_tag_and_type_attr(tag: &str, raw_value: Option<&str>) -> Option<Self> {
        match tag {
            "input" => {
                let v = raw_value.unwrap_or("text").to_ascii_lowercase();
                Some(Self::from_type_str(&v))
            }
            "button" => Some(
                match raw_value.unwrap_or("submit").to_ascii_lowercase().as_str() {
                    "reset" => Self::ResetButton,
                    "button" => Self::Button,
                    _ => Self::SubmitButton,
                },
            ),
            _ => None,
        }
    }

    /// Parse an input type string to a `FormControlKind`.
    ///
    /// Unrecognized types fall back to `TextInput` per HTML spec §4.10.5.1.
    #[must_use]
    pub fn from_type_str(s: &str) -> Self {
        match s {
            "checkbox" => Self::Checkbox,
            "radio" => Self::Radio,
            "password" => Self::Password,
            "submit" => Self::SubmitButton,
            "reset" => Self::ResetButton,
            "button" => Self::Button,
            "email" => Self::Email,
            "url" => Self::Url,
            "tel" => Self::Tel,
            "search" => Self::Search,
            "number" => Self::Number,
            "range" => Self::Range,
            "color" => Self::Color,
            "date" => Self::Date,
            "datetime-local" => Self::DatetimeLocal,
            "time" => Self::Time,
            "week" => Self::Week,
            "month" => Self::Month,
            "file" => Self::File,
            "hidden" => Self::Hidden,
            "select-one" => Self::Select,
            "textarea" => Self::TextArea,
            _ => Self::TextInput,
        }
    }

    /// Returns the HTML type attribute string for this form control kind.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TextInput => "text",
            Self::Password => "password",
            Self::Checkbox => "checkbox",
            Self::Radio => "radio",
            Self::SubmitButton => "submit",
            Self::ResetButton => "reset",
            Self::Button => "button",
            Self::TextArea => "textarea",
            Self::Select => "select-one",
            Self::Email => "email",
            Self::Url => "url",
            Self::Tel => "tel",
            Self::Search => "search",
            Self::Number => "number",
            Self::Range => "range",
            Self::Color => "color",
            Self::Date => "date",
            Self::DatetimeLocal => "datetime-local",
            Self::Time => "time",
            Self::Week => "week",
            Self::Month => "month",
            Self::File => "file",
            Self::Hidden => "hidden",
            Self::Output => "output",
            Self::Meter => "meter",
            Self::Progress => "progress",
        }
    }
}

/// An option within a `<select>` element.
#[derive(Clone, Debug)]
pub struct SelectOption {
    /// The display text for this option.
    pub text: String,
    /// The value attribute (defaults to text if not set).
    pub value: elidex_plugin::DomString,
    /// Whether the option is disabled.
    pub disabled: bool,
    /// The optgroup label, if this option belongs to an optgroup.
    pub group: Option<String>,
    /// Whether this option is currently selected (for `<select multiple>`).
    pub selected: bool,
}

/// Selection direction for text selection (HTML spec §4.10.20).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SelectionDirection {
    /// Selection direction is not specified.
    #[default]
    None,
    /// Selection extends forward (left to right).
    Forward,
    /// Selection extends backward (right to left).
    Backward,
}

/// Runtime state for a form control element.
///
/// Separate from `Attributes` — the `.value` IDL property and the `value`
/// content attribute are distinct per HTML spec (§4.10.5.4).
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)] // HTML form controls inherently have many boolean states.
pub struct FormControlState {
    /// The kind of form control.
    pub kind: FormControlKind,
    /// The control's live value. For submit and reset input labels, use
    /// [`FormControlKind::input_button_label`] with the current value attribute.
    pub value: elidex_plugin::DomString,
    /// Whether the control is checked (only meaningful for checkboxes/radios).
    pub checked: bool,
    /// Whether the control is disabled.
    pub disabled: bool,
    /// Placeholder text (displayed when value is empty).
    pub placeholder: String,
    /// Cursor position within the value string (byte offset).
    pub(crate) cursor_pos: usize,
    /// Whether the control is read-only (text controls only).
    pub readonly: bool,
    /// Number of visible rows (textarea only, default 2 per HTML spec §4.10.11).
    pub rows: u32,
    /// Number of visible columns (textarea only, default 20 per HTML spec §4.10.11).
    pub cols: u32,
    /// The `name` attribute value (used for radio group association and form data).
    pub name: String,
    /// Default value (for form reset).
    pub default_value: elidex_plugin::DomString,
    /// Whether the user has modified the value (dirty flag).
    pub dirty_value: bool,
    /// Default checked state (for form reset).
    pub default_checked: bool,
    /// Whether the control is required.
    pub required: bool,
    /// Minimum length constraint (`minlength` attribute).
    pub minlength: Option<usize>,
    /// Maximum length constraint (`maxlength` attribute).
    pub maxlength: Option<usize>,
    /// Pattern constraint (`pattern` attribute, regex string).
    pub pattern: Option<String>,
    /// The `form` attribute value (associates control with a form by ID).
    pub form_owner: Option<String>,
    /// Whether the control has the `autofocus` attribute.
    pub autofocus: bool,
    /// Horizontal scroll offset for text controls (pixels).
    pub scroll_offset_x: f32,
    /// Whether multiple selection is allowed (`<select multiple>`).
    pub multiple: bool,
    /// Visible size (`<select size>` or `<input size>`).
    pub size: u32,
    /// Autocomplete hint (`autocomplete` attribute).
    pub autocomplete: String,
    /// Selection start (byte offset, for text controls).
    pub(crate) selection_start: usize,
    /// Selection end (byte offset, for text controls).
    pub(crate) selection_end: usize,
    /// Selection direction.
    pub selection_direction: SelectionDirection,
    /// Composition text from IME (if active).
    pub composition_text: Option<String>,
    /// Selected index for `<select>` controls (-1 = no selection).
    pub selected_index: i32,
    /// Options list for `<select>` controls.
    pub options: Vec<SelectOption>,
    /// Whether the dropdown is open (for `<select>` controls).
    pub dropdown_open: bool,
    /// Cached character count (O(1)).  Kept in sync with `value` by editing methods.
    pub(crate) char_count: usize,
    /// Minimum value constraint (`min` attribute, for number/range/date types).
    pub min: Option<String>,
    /// Maximum value constraint (`max` attribute, for number/range/date types).
    pub max: Option<String>,
    /// Step constraint (`step` attribute, for number/range/date types).
    pub step: Option<String>,
    /// Cached compiled regex for the `pattern` attribute (avoids recompilation on each validation).
    ///
    /// - `None` — no `pattern` attribute set.
    /// - `Some(None)` — pattern set but regex compilation failed (invalid or too long).
    /// - `Some(Some(re))` — valid compiled regex.
    pub cached_pattern_regex: Option<Option<Arc<regex::Regex>>>,
    /// Custom validity message set via `setCustomValidity(message)`
    /// (HTML §4.10.21.3).  `None` means no custom error;
    /// `Some(empty)` is also "no custom error" per spec — both
    /// trigger `customError = false`.
    pub custom_validity_message: Option<String>,
    /// IDL-only `indeterminate` bit for `<input type=checkbox>`
    /// (HTML §4.10.5.1.16).  Independent of `checked`; observable
    /// via the `:indeterminate` CSS pseudo-class once styling lands.
    pub indeterminate: bool,
}

impl Default for FormControlState {
    fn default() -> Self {
        Self {
            kind: FormControlKind::TextInput,
            value: elidex_plugin::DomString::default(),
            checked: false,
            disabled: false,
            placeholder: String::new(),
            cursor_pos: 0,
            readonly: false,
            rows: 0,
            cols: 0,
            name: String::new(),
            default_value: elidex_plugin::DomString::default(),
            dirty_value: false,
            default_checked: false,
            required: false,
            minlength: None,
            maxlength: None,
            pattern: None,
            form_owner: None,
            autofocus: false,
            scroll_offset_x: 0.0,
            multiple: false,
            size: 0,
            autocomplete: String::new(),
            selection_start: 0,
            selection_end: 0,
            selection_direction: SelectionDirection::None,
            composition_text: None,
            selected_index: -1,
            options: Vec::new(),
            dropdown_open: false,
            char_count: 0,
            min: None,
            max: None,
            step: None,
            cached_pattern_regex: None,
            custom_validity_message: None,
            indeterminate: false,
        }
    }
}

impl FormControlState {
    /// Update the cached `char_count` from the current value.
    pub fn update_char_count(&mut self) {
        self.char_count = self.value().chars().count();
    }

    /// Update the `pattern` attribute and rebuild the cached regex.
    ///
    /// Pass `None` to remove the pattern constraint.
    pub fn update_pattern(&mut self, pattern: Option<&str>) {
        self.pattern = pattern.map(String::from);
        self.cached_pattern_regex = pattern.map(compile_pattern_regex);
    }

    /// Return `cursor_pos` clamped to `value.len()` and aligned to a char boundary.
    #[must_use]
    pub fn safe_cursor_pos(&self) -> usize {
        util::snap_to_char_boundary(&self.value(), self.cursor_pos)
    }

    /// Return ordered `(start, end)` from selection, clamped and char-boundary-aligned.
    #[must_use]
    pub fn safe_selection_range(&self) -> (usize, usize) {
        let start = self.selection_start.min(self.selection_end);
        let end = self.selection_start.max(self.selection_end);
        let start = util::snap_to_char_boundary(&self.value(), start);
        let end = util::snap_to_char_boundary(&self.value(), end);
        (start, end)
    }

    // ---- Read accessors (public API for external crates) ----

    /// Returns the current value.
    #[must_use]
    pub fn value(&self) -> std::borrow::Cow<'_, str> {
        let text = self.value.to_scalar();
        if self.kind == FormControlKind::TextArea && text.contains('\r') {
            return sanitize::normalize_newlines(&text).into();
        }
        text
    }

    /// HTML textarea API value with exact UTF-16 units and normalized newlines.
    pub fn api_value(&self) -> elidex_plugin::DomString {
        if self.kind != FormControlKind::TextArea || !self.value.units().any(|u| u == 13) {
            return self.value.clone();
        }
        let mut units = self.value.units().peekable();
        let mut normalized = Vec::new();
        while let Some(unit) = units.next() {
            if unit == 13 {
                units.next_if_eq(&10);
                normalized.push(10);
            } else {
                normalized.push(unit);
            }
        }
        elidex_plugin::DomString::from_units(normalized)
    }

    fn edit_value(
        &mut self,
        bytes: std::ops::Range<usize>,
        replacement: &elidex_plugin::DomString,
    ) {
        let range = if self.kind == FormControlKind::TextArea {
            util::textarea_raw_range(&self.value, bytes)
        } else {
            let scalar = self.value.to_scalar();
            util::byte_offset_to_utf16(&scalar, bytes.start)
                ..util::byte_offset_to_utf16(&scalar, bytes.end)
        };
        self.value
            .replace(range.start, range.len(), replacement)
            .expect("mapped edit lies within raw value");
    }

    /// Returns the cached character count.
    #[must_use]
    pub fn char_count(&self) -> usize {
        self.char_count
    }

    /// Returns whether the value has been modified by the user.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.dirty_value
    }

    /// Returns the cursor position (byte offset).
    #[must_use]
    pub fn cursor_pos(&self) -> usize {
        self.cursor_pos
    }

    /// Returns the selection start (byte offset).
    #[must_use]
    pub fn selection_start(&self) -> usize {
        self.selection_start
    }

    /// Returns the selection end (byte offset).
    #[must_use]
    pub fn selection_end(&self) -> usize {
        self.selection_end
    }

    // ---- High-level editing methods ----

    /// Settle a freshly-established `self.value`: run the §4.10.5.1.x
    /// per-type value sanitization, re-sync the cached `char_count`, and
    /// CLAMP the text-entry cursor / selection into the (possibly
    /// shorter) value so the "selection is within the value" invariant
    /// holds by construction.
    ///
    /// **Policy-free** — it never moves the cursor to a spec-defined
    /// position; that is the caller's job at the two normative sites
    /// (HTML §4.10.5.4 `value`-setter step 5 → end, §4.10.5 type-change
    /// step 9 → beginning) via `move_text_cursor_to`.  The clamp
    /// runs UNCONDITIONALLY (not only when sanitization changes the
    /// value), because a value-establishment that shortens `value`
    /// without sanitization further changing it would otherwise leave a
    /// stale out-of-bounds selection.  Every value-establishment site
    /// (`set_value`, `set_value_initial`, `reset_value`,
    /// `from_input_element`, the reconciler `value`-arm,
    /// `sanitize_for_type_change`) sets `self.value` then calls this —
    /// no site is exempt.
    ///
    /// The clamp operates on the crate's **byte** offsets, whereas HTML
    /// §4.10.20 preserves/clamps the relevant-value-change selection in
    /// **UTF-16 code-unit** offsets.  For ASCII values the two coincide; for
    /// a multibyte value change an in-range byte offset can correspond to a
    /// different code-unit offset than the spec preserves.  The whole
    /// selection subsystem is byte-internal (converting to UTF-16 only at
    /// the IDL boundary), so code-unit-correct clamping is the deferred
    /// `#11-selection-offset-utf16-units` migration, not a per-call-site fix.
    pub fn settle_value(&mut self) {
        sanitize::sanitize_value(self);
        self.update_char_count();
        self.cursor_pos = util::snap_to_char_boundary(&self.value(), self.cursor_pos);
        self.selection_start = util::snap_to_char_boundary(&self.value(), self.selection_start);
        self.selection_end = util::snap_to_char_boundary(&self.value(), self.selection_end);
    }

    /// Move the text entry cursor to `pos`, unselect any selection, and
    /// reset the selection direction to "none".
    ///
    /// Implements the cursor move shared by HTML §4.10.5.4 `value`-setter
    /// step 5 (`pos = value.len()`, the end) and the §4.10.5 type-change
    /// step 9 (`pos = 0`, the beginning).  `pos` is assumed in-bounds and
    /// char-aligned (callers pass `value.len()` or `0`).
    pub(crate) fn move_text_cursor_to(&mut self, pos: usize) {
        self.cursor_pos = pos;
        self.selection_start = pos;
        self.selection_end = pos;
        self.selection_direction = SelectionDirection::None;
    }

    /// Set the value via the IDL `value` setter (marks the control dirty).
    ///
    /// Implements HTML §4.10.5.4 (`value` IDL attribute, mode "value"):
    /// step 1 capture `oldValue`; step 2 set the value; step 3 set the
    /// dirty value flag; step 4 invoke value sanitization; step 5 if the
    /// value (after sanitization) differs from `oldValue` AND the control
    /// has a text entry cursor position, move the cursor to the end,
    /// unselect, and reset the selection direction to "none".  A set that
    /// sanitizes back to (or equals) the old value leaves the cursor /
    /// selection unchanged.
    pub fn set_value(&mut self, text: String) {
        self.set_dom_value(text.into());
    }

    pub fn set_dom_value(&mut self, text: elidex_plugin::DomString) {
        // HTML §4.10.11 compares textarea API values after newline normalization.
        let old_api_value = self.api_value();
        self.value = text; // step 2
        self.dirty_value = true; // step 3
        self.settle_value(); // step 4 (sanitize) + bounds clamp
                             // step 5: the move fires only when the post-sanitization value
                             // changed AND the control "has a text entry cursor position".  That
                             // is the editable-text set (`has_selectable_text` = the kinds whose
                             // key input maintains `cursor_pos` via the text handler: text /
                             // search / tel / url / password / textarea / email / number) — it is
                             // BROADER than `supports_selection` (the "setRangeText() applies"
                             // set, which excludes email/number): those controls have an editing
                             // cursor even though their `selectionStart` getter does not apply, so
                             // a stale `cursor_pos` would mis-place the next typed character.
        if self.kind.has_selectable_text() && self.api_value() != old_api_value {
            self.move_text_cursor_to(self.value().len());
        }
    }

    /// Set the value during initialization (`dirty_value` stays false).
    ///
    /// Also sets `default_value` for form reset.  This is a "relevant value
    /// change" with **no** explicit cursor-move policy (unlike the IDL
    /// `value` setter step 5), so per HTML §4.10.20 the cursor / selection
    /// are only CLAMPED into the new value — not collapsed to the end and
    /// not direction-reset.  `settle_value` performs exactly that clamp.
    pub fn set_value_initial(&mut self, text: String) {
        self.set_dom_value_initial(text.into());
    }

    pub fn set_dom_value_initial(&mut self, text: elidex_plugin::DomString) {
        self.default_value.clone_from(&text);
        self.value = text;
        self.settle_value();
    }

    /// Reset to default value (form reset behavior).
    ///
    /// Restores `default_value`, clears the dirty flag, and restores
    /// checked / indeterminate.
    ///
    /// Per HTML §4.10.5 reset algorithm for `<input>`: set the dirty value
    /// flag back to false, set the value to the `value` content attribute
    /// (or empty), restore checkedness from the `checked` content
    /// attribute, **empty the list of selected files**, set indeterminate
    /// back to false, and invoke value sanitization.  The reset algorithm
    /// carries **no** cursor-move policy, so the relevant-value-change rule
    /// (HTML §4.10.20) applies: the cursor / selection are only CLAMPED into
    /// the restored value (positions and selection direction otherwise
    /// preserved), via `settle_value`.
    ///
    /// The reset algorithm has **two distinct value steps**: restore the
    /// value content attribute (value mode) AND empty the selected-files list
    /// (filename mode).  For a file control the content attribute does not
    /// apply, so reset empties the backing rather than restoring
    /// `default_value` — otherwise a `default_value` left over from a value
    /// content attribute present at creation, or from a non-dispatched write,
    /// would resurrect a stale string the file setter / type change had
    /// cleared.  The selected-files list is not yet modeled
    /// (`#11-input-file-shell-staging`); its observable backing lives in
    /// `value`, so "empty the list" maps to an empty `value`.
    pub fn reset_value(&mut self) {
        if self.kind == FormControlKind::File {
            self.value = elidex_plugin::DomString::default();
        } else {
            self.value.clone_from(&self.default_value);
        }
        self.dirty_value = false;
        self.checked = self.default_checked;
        self.indeterminate = false;
        self.settle_value();
    }

    /// HTML §4.10.5 type-change **step 2** (previous mode ≠ value, new
    /// value mode): set the live value to the `value` content attribute
    /// (or `""`), then clear the dirty value flag.  The caller passes the
    /// CURRENT `value` content attribute (`content`) read straight from
    /// `Attributes`.
    ///
    /// Both the live `value` and the `default_value` mirror are set from the
    /// single `content` read, so `value == default_value == the value content
    /// attribute` holds **by construction** after this call.  Setting only
    /// `value` (reading the mirror would have been the alternative) would let
    /// the two diverge whenever the mirror is stale — a non-dispatching
    /// buffered `SetAttribute` flush (`SessionCore::flush` →
    /// `apply_set_attribute`) writes `Attributes` without running the
    /// `FormControlReconciler` `value`-arm that maintains the mirror — and a
    /// later [`reset_value`](Self::reset_value) or step-base calculation
    /// (which read `default_value`) would then resurrect the stale value.
    /// Re-deriving the mirror here is convergent (in the common, dispatched
    /// case it already equals `content`, so this is a no-op), not a competing
    /// maintainer: the reconciler maintains the mirror on `value`-attribute
    /// changes, while this re-establishes it on the value-MODE change.
    ///
    /// **No sanitize / cursor move here** — the type-change algorithm
    /// sanitizes at step 6
    /// ([`sanitize_for_type_change`], which
    /// settles under the new kind), so this sets the raw value only.
    pub fn set_value_from_content_attr(&mut self, content: String) {
        let content = content.into();
        self.default_value.clone_from(&content);
        self.value = content;
        self.dirty_value = false;
        self.update_char_count();
    }

    /// HTML §4.10.5 type-change **step 3** (previous mode ≠ filename, new
    /// filename mode): set the live value to the empty string.  **No
    /// sanitize here** — step 6 settles under the new kind.
    pub fn clear_value_for_type_change(&mut self) {
        self.value = elidex_plugin::DomString::default();
        self.update_char_count();
    }

    /// HTML §4.10.5.4 filename-mode `value` setter, empty-string branch
    /// ("empty the list of selected files").  The selected-files list is not
    /// yet modeled (`#11-input-file-shell-staging`), but a file input can
    /// still carry a stale live backing value (e.g. a `value` content
    /// attribute present at creation); clear it so `file.value = ""` does not
    /// leave that value observable to form submission (§4.10.22.4).
    pub fn clear_file_value(&mut self) {
        self.value = elidex_plugin::DomString::default();
        self.update_char_count();
    }

    /// Insert text at the current cursor position (marks as dirty).
    pub fn insert_at_cursor(&mut self, text: &str) {
        let pos = self.safe_cursor_pos();
        self.edit_value(pos..pos, &text.into());
        self.cursor_pos = pos + text.len();
        self.dirty_value = true;
        self.update_char_count();
    }

    /// Delete the character before the cursor (Backspace). Returns `true` if deleted.
    pub fn delete_backward(&mut self) -> bool {
        let pos = self.safe_cursor_pos();
        if pos > 0 {
            let prev = util::prev_char_boundary(&self.value(), pos);
            self.edit_value(prev..pos, &elidex_plugin::DomString::default());
            self.cursor_pos = prev;
            self.dirty_value = true;
            self.update_char_count();
            true
        } else {
            false
        }
    }

    /// Delete the character after the cursor (Delete key). Returns `true` if deleted.
    pub fn delete_forward(&mut self) -> bool {
        let pos = self.safe_cursor_pos();
        if pos < self.value().len() {
            let next = util::next_char_boundary(&self.value(), pos);
            self.edit_value(pos..next, &elidex_plugin::DomString::default());
            self.dirty_value = true;
            self.update_char_count();
            true
        } else {
            false
        }
    }

    /// Replace the current selection with the given text (marks as dirty).
    ///
    /// If there is no selection, inserts at the cursor position.
    ///
    /// This backs `setRangeText` (`elidex-js` `selection_api`), which bypasses
    /// the `settle_value` chokepoint — so for a `<textarea>` the inserted
    /// CR/CRLF is folded to LF here too, keeping the stored value the element's
    /// API value (HTML §4.10.11).  `setRangeText` enforces no maxlength and
    /// fires no `input` event, so unlike the paste / IME edit paths this needs
    /// no coupled handling.  (Other kinds insert verbatim — their value
    /// sanitization runs at the establishment chokepoint, not per edit.)
    pub fn replace_selection(&mut self, text: &str) {
        self.replace_selection_units(&text.into());
    }

    pub fn replace_selection_units(&mut self, text: &elidex_plugin::DomString) {
        let (start, end) = self.safe_selection_range();
        let scalar = text.to_scalar();
        let insert: std::borrow::Cow<'_, str> = if self.kind == FormControlKind::TextArea {
            std::borrow::Cow::Owned(sanitize::normalize_newlines(&scalar))
        } else {
            scalar
        };
        self.edit_value(start..end, text);
        self.cursor_pos = start + insert.len();
        self.selection_start = self.cursor_pos;
        self.selection_end = self.cursor_pos;
        self.dirty_value = true;
        self.update_char_count();
    }

    /// Set the cursor position (snapped to char boundary).
    pub fn set_cursor(&mut self, pos: usize) {
        self.cursor_pos = util::snap_to_char_boundary(&self.value(), pos);
    }

    /// Set the selection range (snapped to char boundaries).
    pub fn set_selection(&mut self, start: usize, end: usize) {
        self.selection_start = util::snap_to_char_boundary(&self.value(), start);
        self.selection_end = util::snap_to_char_boundary(&self.value(), end);
    }

    /// Set the selection start (snapped to char boundary).
    pub fn set_selection_start(&mut self, pos: usize) {
        self.selection_start = util::snap_to_char_boundary(&self.value(), pos);
    }

    /// Set the selection end (snapped to char boundary).
    pub fn set_selection_end(&mut self, pos: usize) {
        self.selection_end = util::snap_to_char_boundary(&self.value(), pos);
    }

    /// Create a `FormControlState` from an element's tag name and attributes.
    ///
    /// Returns `None` if the element is not a recognized form control.
    #[must_use]
    pub fn from_element(tag: &str, attrs: &Attributes) -> Option<Self> {
        match tag {
            "input" => Some(Self::from_input_element(attrs)),
            "button" => Some(Self::from_button_element(attrs)),
            "textarea" => Some(Self::from_textarea_element(attrs)),
            "select" => Some(Self::from_select_element(attrs)),
            "output" => Some(Self {
                kind: FormControlKind::Output,
                name: attrs.get("name").unwrap_or("").to_string(),
                ..Self::default()
            }),
            "meter" => Some(Self {
                kind: FormControlKind::Meter,
                ..Self::default()
            }),
            "progress" => Some(Self {
                kind: FormControlKind::Progress,
                ..Self::default()
            }),
            _ => None,
        }
    }

    /// Parse `<input>` element attributes into form control state.
    fn from_input_element(attrs: &Attributes) -> Self {
        // HTML §2.3.3 matches enumerated attribute keywords ASCII case-insensitively.
        let kind = FormControlKind::from_tag_and_type_attr("input", attrs.get("type"))
            .unwrap_or(FormControlKind::TextInput);
        let value = attrs.get("value").unwrap_or_default().to_owned();
        let checked = attrs.contains("checked");
        let char_count = value.chars().count();
        let mut state = Self {
            kind,
            // HTML §4.10.20: "The initial state must consist of a text entry
            // cursor at the beginning of the control." `cursor_pos` therefore
            // defaults to 0 (not the value length) at element creation;
            // `settle_value` below clamps it (a no-op at 0).
            default_value: value.clone().into(),
            char_count,
            value: value.into(),
            checked,
            default_checked: checked,
            size: input_visible_size(attrs.get("size")),
            disabled: attrs.contains("disabled"),
            readonly: attrs.contains("readonly"),
            placeholder: attrs.get("placeholder").unwrap_or("").to_string(),
            name: attrs.get("name").unwrap_or("").to_string(),
            required: attrs.contains("required"),
            minlength: parse_nonnegative_integer(attrs.get("minlength")),
            maxlength: parse_nonnegative_integer(attrs.get("maxlength")),
            pattern: attrs.get("pattern").map(String::from),
            cached_pattern_regex: attrs.get("pattern").map(compile_pattern_regex),
            form_owner: attrs.get("form").map(String::from),
            autofocus: attrs.contains("autofocus"),
            autocomplete: attrs.get("autocomplete").unwrap_or("").to_string(),
            // `multiple` drives the Email-state value sanitization mode
            // (§4.10.5.1.5) as well as `<select multiple>`, so it must be
            // read at parse time for the sanitize call below to pick the
            // comma-list algorithm for `<input type=email multiple>`.
            multiple: attrs.contains("multiple"),
            min: attrs.get("min").map(String::from),
            max: attrs.get("max").map(String::from),
            step: attrs.get("step").map(String::from),
            ..Self::default()
        };
        // HTML value sanitization (§4.10.5.1.x) at element creation: the
        // struct-literal parse is a value-establishment site, so it is
        // settled through the same canonical primitive as every other site
        // (a raw `<input type=range value=150>` becomes the clamped value,
        // etc.).  Element creation carries no cursor-move policy, so this is
        // the clamp-only path: per HTML §4.10.20 the initial text entry cursor
        // is at the beginning (`cursor_pos` defaults to 0 above), and
        // `settle_value` only clamps it into bounds (a no-op at 0).
        state.settle_value();
        state
    }

    /// Parse `<button>` element attributes.
    ///
    /// Per HTML §4.10.6: `<button>` reflects `name` and `value` content attributes.
    /// The submit button's name/value pair is appended to form data on submission.
    fn from_button_element(attrs: &Attributes) -> Self {
        let disabled = attrs.contains("disabled");
        let kind = FormControlKind::from_tag_and_type_attr("button", attrs.get("type"))
            .unwrap_or(FormControlKind::SubmitButton);
        Self {
            kind,
            value: attrs.get("value").unwrap_or("").into(),
            disabled,
            name: attrs.get("name").unwrap_or("").to_string(),
            form_owner: attrs.get("form").map(String::from),
            autofocus: attrs.contains("autofocus"),
            ..Self::default()
        }
    }

    /// Parse `<textarea>` element attributes.
    fn from_textarea_element(attrs: &Attributes) -> Self {
        Self {
            kind: FormControlKind::TextArea,
            disabled: attrs.contains("disabled"),
            readonly: attrs.contains("readonly"),
            placeholder: attrs.get("placeholder").unwrap_or("").to_string(),
            rows: parse_positive_with_fallback(attrs.get("rows"), 2),
            cols: parse_positive_with_fallback(attrs.get("cols"), 20),
            name: attrs.get("name").unwrap_or("").to_string(),
            required: attrs.contains("required"),
            minlength: parse_nonnegative_integer(attrs.get("minlength")),
            maxlength: parse_nonnegative_integer(attrs.get("maxlength")),
            ..Self::default()
        }
    }

    /// Parse `<select>` element attributes.
    fn from_select_element(attrs: &Attributes) -> Self {
        let multiple = attrs.contains("multiple");
        // HTML spec §4.10.5: default size is 4 for multiple, 1 for single.
        let default_size = if multiple { 4 } else { 1 };
        Self {
            kind: FormControlKind::Select,
            disabled: attrs.contains("disabled"),
            name: attrs.get("name").unwrap_or("").to_string(),
            required: attrs.contains("required"),
            multiple,
            size: attrs
                .get("size")
                .and_then(|v| v.parse().ok())
                .unwrap_or(default_size),
            ..Self::default()
        }
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
