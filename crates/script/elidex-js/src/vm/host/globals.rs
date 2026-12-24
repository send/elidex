//! Registration of host-side JS globals — `document` (PR3 C9) and the
//! full Document / Window / Location / History / Navigator surface that
//! arrives in PR4.
//!
//! At PR3 we expose only `document`, as a `HostObject` wrapper around
//! the `document_entity` that `HostData::bind` was given.  This makes
//! `document.addEventListener('DOMContentLoaded', ...)` and similar
//! patterns reachable through the `EventTarget.prototype` chain,
//! lighting up scripts that wire global handlers without otherwise
//! interacting with the DOM.
//!
//! `window` is **deliberately deferred to PR4**.  In a real browser
//! the Window has its own ECS entity (separate from the Document),
//! and `window.addEventListener('load', ...)` targets that entity —
//! aliasing it to `document` here would silently misroute future
//! load / hashchange / popstate / unload / message listeners.  Until
//! the Window entity exists, we simply do not expose `window` (any
//! script that touches it currently bails with `ReferenceError`,
//! which is at least an honest failure mode).

#![cfg(feature = "engine")]

use super::super::shape::PropertyAttrs;
use super::super::value::{JsValue, PropertyKey, PropertyValue};
use super::super::Vm;

impl Vm {
    /// Install the `document` global, wrapping the bound document
    /// entity as a `HostObject` whose prototype chain reaches
    /// `EventTarget.prototype`.
    ///
    /// Idempotent: every call resolves to the same wrapper ObjectId
    /// (via `wrapper_cache` identity), so repeated invocations across
    /// bind/unbind cycles do not allocate fresh wrappers.
    ///
    /// # Panics
    ///
    /// Panics if `HostData` is not bound — call after
    /// `Vm::bind(...)`.
    pub fn install_document_global(&mut self) {
        let entity = self
            .host_data()
            .expect("install_document_global requires bound HostData")
            .document();
        let wrapper = self.inner.create_element_wrapper(entity);
        let key = self.inner.well_known.document;
        // Page script can redefine `document`; a data property keeps the
        // attributes it was given. A read-only, non-configurable one is
        // written too, which the invariants of ECMA-262 §6.1.7.3 forbid:
        // `#11-vm-script-global-declaration-instantiation` makes `document` an
        // accessor and removes this write.
        let global = self.inner.global_object;
        let shapes = &self.inner.shapes;
        let object = self.inner.objects[global.0 as usize]
            .as_mut()
            .expect("the global object is a root");
        let own = object.storage.get_mut(PropertyKey::String(key), shapes);
        if let Some((PropertyValue::Data(value), _)) = own {
            *value = JsValue::Object(wrapper);
            return;
        }
        // `[LegacyUnforgeable]` in HTML §7.2.2, so an accessor that cannot be
        // redefined; a writable data property until then.
        self.inner.define_global_property(
            key,
            PropertyValue::Data(JsValue::Object(wrapper)),
            PropertyAttrs::DATA,
        );
    }
}
