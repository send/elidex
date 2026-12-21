//! HTML §7.2.1.3 and §7.2.3. A document keeps one wrapper per remote
//! navigable. Full same-agent access belongs to #11-windowproxy-browsing-context.
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, VmError,
};
use super::super::{shape, VmInner};
use elidex_script_session::NavigableId;

impl VmInner {
    pub(crate) fn remote_window(&self, id: ObjectId) -> Option<&NavigableId> {
        match &self.get_object(id).kind {
            ObjectKind::RestrictedWindow { target, .. } => Some(target),
            _ => None,
        }
    }

    pub(crate) fn window_keys(&self) -> [PropertyKey; 5] {
        [
            PropertyKey::String(self.well_known.window_post_message),
            PropertyKey::String(self.well_known.window_then),
            PropertyKey::Symbol(self.well_known_symbols.to_string_tag),
            PropertyKey::Symbol(self.well_known_symbols.has_instance),
            PropertyKey::Symbol(self.well_known_symbols.is_concat_spreadable),
        ]
    }

    pub(crate) fn deny_window_access(&self) -> VmError {
        VmError::dom_exception(
            self.well_known.dom_exc_security_error,
            "Restricted Window property",
        )
    }

    // HTML §7.2.1.3.2, §7.2.3.5. None delegates to ordinary lookup.
    // All supported descriptors are read-only, non-enumerable and configurable.
    pub(crate) fn window_property(
        &self,
        id: ObjectId,
        key: PropertyKey,
    ) -> Result<Option<JsValue>, VmError> {
        let ObjectKind::RestrictedWindow { method, .. } = &self.get_object(id).kind else {
            return Ok(None);
        };
        match self.window_keys().iter().position(|k| *k == key) {
            Some(0) => Ok(Some(JsValue::Object(*method))),
            Some(_) => Ok(Some(JsValue::Undefined)),
            None => Err(self.deny_window_access()),
        }
    }

    pub(crate) fn check_window_write(&self, id: ObjectId) -> Result<(), VmError> {
        if self.remote_window(id).is_some() {
            return Err(self.deny_window_access());
        }
        Ok(())
    }

    pub(super) fn ancestor_window(&mut self, top: bool) -> JsValue {
        let Some(host) = self.host_data.as_deref() else {
            return JsValue::Object(self.global_object);
        };
        let Some(routes) = &host.window_routes else {
            return JsValue::Object(self.global_object);
        };
        let target = if top { &routes.top } else { &routes.parent };
        if let Some(id) = host
            .remote_windows
            .iter()
            .find(|&&id| self.remote_window(id) == Some(target))
        {
            return JsValue::Object(*id);
        }
        let target = target.clone();
        let method = self.create_native_function_with_sid(
            self.well_known.window_post_message,
            if top { post_top } else { post_parent },
        );
        let wrapper = self.alloc_object(Object {
            kind: ObjectKind::RestrictedWindow { target, method },
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None,
            // Keep ordinary storage sealed. §7.2.3.3 supplies [[IsExtensible]].
            extensible: false,
        });
        self.host_data
            .as_deref_mut()
            .unwrap()
            .remote_windows
            .push(wrapper);
        JsValue::Object(wrapper)
    }
}

// HTML §7.2.1.3.4 step 2.1.4. A method obtained through the restricted
// descriptor retains the original Window even when called with another this.
fn post_parent(
    ctx: &mut NativeContext<'_>,
    _: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let target = ctx.vm.ancestor_window(false);
    super::pending_tasks::native_window_post_message(ctx, target, args)
}
fn post_top(ctx: &mut NativeContext<'_>, _: JsValue, args: &[JsValue]) -> Result<JsValue, VmError> {
    let target = ctx.vm.ancestor_window(true);
    super::pending_tasks::native_window_post_message(ctx, target, args)
}
