//! Form control state and input handling for elidex.
//!
//! Provides `FormControlState` ECS component for tracking the runtime state
//! of HTML form controls (`<input>`, `<button>`, `<textarea>`, `<label>`).
//! The `.value` property is distinct from the `value` HTML attribute per spec.
//!
//! The `FormControlState` component, its value model, and the pure
//! derivations (constraint validation / fieldset disabled-ancestry /
//! sanitization / step + datetime primitives / the `value` IDL value-mode
//! cluster / the selection + clipboard value-model helpers) live in the
//! engine-independent leaf crate `elidex-form-core` and are re-exported here
//! (see below) so `elidex_form::X` keeps resolving unchanged.
//! This crate keeps the higher *systems* (reconciler / init /
//! radio / submit / select / fieldset push-propagation / value-mode
//! migration) that need `&mut EcsDom` / `elidex-dom-api` / `elidex-script-session`.

mod checkedness;
mod clone;
mod fieldset;
pub mod focus_snapshot;
mod inert_document;
mod init;
mod key_click;
mod key_scroll;
pub mod radio;
mod reconciler;
mod select;
mod sizing;
mod submit;
#[cfg(test)]
pub(crate) mod test_support;
mod user_edit;
mod value_mode;

// --- Re-export the elidex-form-core leaf crate (Slice 0a carve) ---
// Every form-core public item is re-exported so `elidex_form::X` keeps
// resolving unchanged for downstream crates; the crate split is
// source-transparent to consumers.
pub use elidex_form_core::util;
pub use elidex_form_core::{
    apply_step, button_type_keyword, checked_radio_group_members, clipboard_copy, clipboard_cut,
    clipboard_paste, delete_selection, extend_selection, find_radio_group_scoped,
    first_legend_child, form_control_key_input_action, has_datalist_ancestor, is_checked,
    is_constraint_validation_candidate, is_effectively_disabled, is_fieldset_disabled,
    is_in_first_legend, is_indeterminate, is_submit_button, parse_nonnegative_integer,
    parse_positive_with_fallback, reflected_nonnegative, resolve_form_owner, resolve_input_list,
    sanitize_for_type_change, select_all, validate_control, BoxTree, FormControlKind,
    FormControlState, KeyAction, SelectOption, SelectionDirection, SetRangeTextError, StepError,
    ValidityState, ValueMode, ValueSetAction, MAX_PATTERN_LENGTH,
};

pub use checkedness::{
    click_dirties_checkedness, set_dirty_checkedness, set_indeterminateness, toggle_checkbox,
    undo_checkbox_toggle, ReplacedCheckState,
};
pub use elidex_form_core::{
    ensure_label_index, find_label_target, is_label, is_labelable_element, label_form_owner,
    legend_form_owner, resolve_label_for,
};
pub use fieldset::propagate_fieldset_disabled;
pub use focus_snapshot::{record_focus_snapshot, take_change_on_blur, FocusValueSnapshot};
pub use inert_document::parse_into_inert_document;
pub use init::{create_form_control_state, find_autofocus_target, init_form_controls};
pub use key_click::key_fires_click;
pub use key_scroll::control_uses_scroll_key;
pub use radio::{radio_arrow_navigate, toggle_radio};
pub use reconciler::FormControlReconciler;
pub use select::{
    find_option_index_in_tree, find_option_select, init_select_options, is_drop_down_select,
    is_option_disabled, navigate_select, option_text, option_value_string, select_get_value,
    select_option, select_selected_index, select_set_selected_index, select_set_value,
    select_uses_implicit_default,
};
pub use sizing::form_intrinsic_size;
pub use submit::{
    build_form_submission, collect_form_data, encode_form_urlencoded, find_dialog_ancestor,
    is_form_owner, read_form_attrs, reset_form, FormAttrs, FormDataEntry, FormSubmission,
};
pub use user_edit::{apply_user_edit, UserEdit};
