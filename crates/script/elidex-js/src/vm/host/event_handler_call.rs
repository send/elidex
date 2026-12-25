//! HTML §8.1.8.1, the event handler processing algorithm, steps 5–7.
use super::super::event_state::EventInterface;
use super::super::value::{JsValue, ObjectId, ObjectKind, PropertyKey, PropertyValue, VmError};
use super::super::{coerce, VmInner};

impl VmInner {
    /// Both dispatch drivers keep the event rooted and handle exceptions
    /// and the listener checkpoint. Normal listeners discard their result.
    pub(crate) fn call_event_listener(
        &mut self,
        callback: ObjectId,
        current: ObjectId,
        event: ObjectId,
        is_handler: bool,
        invoke: impl FnOnce(&mut Self, ObjectId, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
    ) -> Result<(), VmError> {
        let this = JsValue::Object(current);
        if !is_handler {
            return invoke(self, callback, this, &[JsValue::Object(event)]).map(|_| ());
        }
        // Web IDL §3.12 Invoke step 3: a non-callable handler returns
        // undefined (null for nullable DOMString). Neither cancels the event.
        // It is a callback function value, not a handleEvent interface.
        if !self.get_object(callback).kind.is_callable() {
            return Ok(());
        }
        let object = self.get_object(event);
        let ObjectKind::Event {
            type_sid, state, ..
        } = &object.kind
        else {
            unreachable!("validated Event")
        };
        let global = current == self.global_object;
        let special = global
            && *type_sid == self.well_known.error
            && state.interface == EventInterface::ErrorEvent;
        let before = global
            && self
                .strings
                .get(*type_sid)
                .iter()
                .copied()
                .eq("beforeunload".encode_utf16());
        let result = if special {
            // Read the five ErrorEvent data properties by key, without invoking
            // page accessors. Row 8 of the Event attributes plan moves the payload.
            let k = &self.well_known;
            let args = [k.message, k.filename, k.lineno, k.colno, k.error].map(|key| match object
                .storage
                .get(PropertyKey::String(key), &self.shapes)
            {
                Some((PropertyValue::Data(value), _)) => *value,
                _ => JsValue::Undefined,
            });
            invoke(self, callback, this, &args)?
        } else {
            invoke(self, callback, this, &[JsValue::Object(event)])?
        };
        if before {
            // Web IDL nullable DOMString conversion can run script and throw.
            // Even a plain Event goes through conversion, but only the
            // BeforeUnloadEvent interface has the string-valued returnValue.
            if !matches!(result, JsValue::Null | JsValue::Undefined) {
                let value = coerce::to_string(&mut self.push_temp_root(result), result)?;
                if let EventInterface::BeforeUnload(old) = self.event_state_mut(event).interface {
                    self.cancel_from_handler(event);
                    if old == self.well_known.empty {
                        self.event_state_mut(event).interface = EventInterface::BeforeUnload(value);
                    }
                }
            }
        } else if result == JsValue::Boolean(special) {
            self.cancel_from_handler(event);
        }
        Ok(())
    }

    /// HTML §8.1.8.1 step 7 links directly to DOM #canceled-flag.
    /// The cancelable and passive checks belong to DOM #set-the-canceled-flag.
    fn cancel_from_handler(&mut self, event: ObjectId) {
        let ObjectKind::Event {
            default_prevented, ..
        } = &mut self.get_object_mut(event).kind
        else {
            unreachable!("validated Event")
        };
        *default_prevented = true;
    }
}
