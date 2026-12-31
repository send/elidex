//! The setters of the checkedness and the indeterminateness of an input (HTML
//! §4.10.5). They write no attribute, so they give no mutation record.

use elidex_ecs::{EcsDom, Entity};
use elidex_form_core::{set_dirty_checkedness, set_indeterminateness};
use elidex_plugin::JsValue;
use elidex_script_session::{DomApiError, DomApiHandler, SessionCore};

/// The setter of `input.checked`; `this` is the input.
pub struct InputSetChecked;

impl DomApiHandler for InputSetChecked {
    fn method_name(&self) -> &str {
        "input.checked.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(JsValue::Bool(checked)) = args.first() else {
            return Err(DomApiError::type_error("checked: not a boolean"));
        };
        set_dirty_checkedness(dom, this, *checked);
        Ok(JsValue::Undefined)
    }
}

/// The setter of `input.indeterminate`; `this` is the input.
pub struct InputSetIndeterminate;

impl DomApiHandler for InputSetIndeterminate {
    fn method_name(&self) -> &str {
        "input.indeterminate.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(JsValue::Bool(indeterminate)) = args.first() else {
            return Err(DomApiError::type_error("indeterminate: not a boolean"));
        };
        set_indeterminateness(dom, this, *indeterminate);
        Ok(JsValue::Undefined)
    }
}
