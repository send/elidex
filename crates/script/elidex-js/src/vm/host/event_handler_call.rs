//! HTML §8.1.8.1, the event handler processing algorithm, steps 5–7.
use super::super::event_state::EventInterface;
use super::super::value::{JsValue, ObjectId, ObjectKind, PropertyKey, VmError};
use super::super::{coerce, VmInner};
use crate::vm::event_state::EventData;

impl VmInner {
    /// Call a listener or an event handler with Web IDL callback cleanup.
    /// Both dispatch drivers keep the event rooted and report an exception
    /// after this returns. Normal listeners discard their result.
    pub(crate) fn call_event_listener(
        &mut self,
        callback: ObjectId,
        current: ObjectId,
        event: ObjectId,
        is_handler: bool,
    ) -> Result<(), VmError> {
        let this = JsValue::Object(current);
        if !is_handler {
            // DOM §2.9 inner invoke 2.13, Web IDL §3.11 call a user
            // object's operation steps 8–12. A callable wins even if it
            // also defines handleEvent. Otherwise Get runs on every delivery.
            return self
                .with_callback_cleanup(|vm| {
                    let args = &[JsValue::Object(event)];
                    if vm.get_object(callback).kind.is_callable() {
                        return vm.call(callback, this, args);
                    }
                    let receiver = JsValue::Object(callback);
                    // The getter can unregister itself and trigger collection.
                    let mut vm = vm.push_temp_root(receiver);
                    let key = PropertyKey::String(vm.strings.intern("handleEvent"));
                    match vm.get_property_value(callback, key)? {
                        JsValue::Object(method) if vm.get_object(method).kind.is_callable() => {
                            vm.call(method, receiver, args)
                        }
                        _ => Err(VmError::type_error(
                            "EventListener.handleEvent is not callable",
                        )),
                    }
                })
                .map(|_| ());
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
        // Web IDL nullable DOMString: the conversion can run script and throw.
        // Even a plain Event goes through it.
        let convert = |vm: &mut Self, value| match value {
            JsValue::Null | JsValue::Undefined => Ok(value),
            _ if before => coerce::to_string(vm, value).map(JsValue::String),
            _ => Ok(value),
        };
        let result = if special {
            // HTML §8.1.8.1 reads the event even under page shadows.
            let EventData::Error { fields, error } = &state.data else {
                unreachable!("validated ErrorEvent")
            };
            let args = [
                JsValue::String(fields.message),
                JsValue::String(fields.filename),
                JsValue::Number(fields.lineno),
                JsValue::Number(fields.colno),
                *error,
            ];
            self.invoke_callback(callback, this, &args, convert)?
        } else {
            self.invoke_callback(callback, this, &[JsValue::Object(event)], convert)?
        };
        if before {
            // Only the BeforeUnloadEvent interface has the string-valued
            // returnValue.
            if let JsValue::String(value) = result {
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
