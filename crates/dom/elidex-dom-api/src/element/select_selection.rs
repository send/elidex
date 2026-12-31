//! The setters that change which options of a select are selected (HTML §4.10.7,
//! §4.10.10). They write no attribute, so they give no mutation record.

use elidex_ecs::{EcsDom, Entity};
use elidex_form_core::{set_option_selected, set_select_value, set_selected_index};
use elidex_plugin::JsValue;
use elidex_script_session::{DomApiError, DomApiHandler, SessionCore};

use crate::util::require_dom_string_arg;

/// The setter of `select.value`; `this` is the select.
pub struct SelectSetValue;

impl DomApiHandler for SelectSetValue {
    fn method_name(&self) -> &str {
        "select.value.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        set_select_value(dom, this, &require_dom_string_arg(args, 0)?);
        Ok(JsValue::Undefined)
    }
}

/// The setter of `select.selectedIndex` and `select.options.selectedIndex`; `this` is
/// the select. The caller converts the value to a `long`.
pub struct SelectSetSelectedIndex;

impl DomApiHandler for SelectSetSelectedIndex {
    fn method_name(&self) -> &str {
        "select.selectedIndex.set"
    }

    #[allow(clippy::cast_possible_truncation)] // a `long`
    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(JsValue::Number(index)) = args.first() else {
            return Err(DomApiError::type_error("selectedIndex: not a number"));
        };
        set_selected_index(dom, this, *index as i32);
        Ok(JsValue::Undefined)
    }
}

/// The setter of `option.selected`; `this` is the option.
pub struct OptionSetSelected;

impl DomApiHandler for OptionSetSelected {
    fn method_name(&self) -> &str {
        "option.selected.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(JsValue::Bool(selected)) = args.first() else {
            return Err(DomApiError::type_error("selected: not a boolean"));
        };
        set_option_selected(dom, this, *selected);
        Ok(JsValue::Undefined)
    }
}
