//! D-15 `#11-shadow-dom-surface` — JS-facing tests for
//! `Element.attachShadow({init})` + `Element.shadowRoot` getter +
//! `ShadowRoot.prototype` accessors + `HTMLSlotElement.prototype`
//! methods + `slotchange` event microtask delivery.
//!
//! Split into focused sibling modules to stay under the ~1000-line
//! convention (R10 finding #2):
//!
//! - [`attach`] — attachShadow / shadowRoot getter / mode dict /
//!   error paths / DocumentFragment.prototype mixin / HTMLSlotElement
//!   accessors + manual / named-mode `slot.assign()` distribution.
//! - [`events`] — slotchange microtask ordering / re-entrancy / cross-slot
//!   dedup / WebIDL brand checks introduced via Copilot R-loop /
//!   lifecycle (unbind clear of wrappers + signals + microtask).
//! - [`child_mutations`] — insertion and removal of a shadow root's own
//!   children: custom element reactions, live ranges, node iterators,
//!   event handler attributes, form controls.

#![cfg(feature = "engine")]

mod assigned_slot;
mod attach;
mod child_mutations;
mod events;

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

pub(super) fn build_doc(dom: &mut EcsDom) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

pub(super) fn run(script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(script).unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

/// JS prelude that builds a manual-mode shadow root with one slot
/// child and one Element light-DOM child (`globalThis.host`,
/// `globalThis.slot`, `globalThis.child`).  Caller appends script
/// that exercises slot behaviour.
///
/// Used by tests that need to observe state across the eval
/// boundary; the Rust-side bind ceremony is inlined in each such
/// test because `bind_vm` takes `&mut SessionCore` / `&mut EcsDom`
/// pointers and a returns-by-value helper would invalidate them.
pub(super) const MANUAL_SLOT_PRELUDE: &str = "globalThis.host = document.createElement('div'); \
     document.body.appendChild(globalThis.host); \
     globalThis.child = document.createElement('span'); \
     globalThis.host.appendChild(globalThis.child); \
     var sr = globalThis.host.attachShadow({mode: 'open', slotAssignment: 'manual'}); \
     globalThis.slot = document.createElement('slot'); \
     sr.append(globalThis.slot); ";

/// JS helper that walks the prototype chain to find a named
/// accessor's getter descriptor.  Used by brand-check tests that
/// need to invoke a getter with a non-standard receiver
/// (`getter.call({})`) to exercise the WebIDL "Illegal invocation"
/// path; the getter doesn't appear as an own property of element
/// instances since accessors live on the prototype.
pub(super) const FIND_GETTER_PRELUDE: &str = "function findGetter(obj, prop) { \
         while (obj) { \
             var d = Object.getOwnPropertyDescriptor(obj, prop); \
             if (d && d.get) return d.get; \
             obj = Object.getPrototypeOf(obj); \
         } \
         return null; \
     } ";

#[test]
fn registry_dispatched_live_slot_reader_prepares_at_the_midpoint() {
    use elidex_plugin::JsValue as ApiValue;
    use elidex_script_session::{DomApiError, DomApiHandler};

    struct ReadMembership;
    impl DomApiHandler for ReadMembership {
        fn method_name(&self) -> &'static str {
            "getAttribute"
        }

        fn invoke(
            &self,
            slot: elidex_ecs::Entity,
            _: &[ApiValue],
            _: &mut SessionCore,
            dom: &mut EcsDom,
        ) -> Result<ApiValue, DomApiError> {
            let before = dom.slot_projection_work_fixture()[0];
            let [installs, temporary] = dom.slot_reader_work_fixture();
            let members = dom.assigned_nodes_exclusive(slot, true);
            let root = dom.get_parent(slot).unwrap();
            let host = dom.shadow_host(root).unwrap();
            assert_eq!(members, dom.checked_physical_children(host).0);
            let after = dom.slot_projection_work_fixture()[0];
            let [published, shared] = dom.slot_reader_work_fixture();
            assert_eq!(after - before, published - installs);
            assert_eq!(shared, temporary);
            Ok(ApiValue::String(
                format!("{}:{before}:{after}:{shared}", members.len()).into(),
            ))
        }
    }

    for n in [16, 32] {
        let mut vm = Vm::new();
        // Reuse a JS method already dispatched through invoke_dom_api. Only this VM's
        // registry maps that method to the fixture reader.
        std::rc::Rc::get_mut(&mut vm.inner.dom_registry)
            .unwrap()
            .register_static("getAttribute", Box::new(ReadMembership));
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let doc = build_doc(&mut dom);
        // SAFETY: all three bound values outlive eval and are accessed through the VM.
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, doc);
        }
        let arguments = (0..n)
            .map(|i| format!("members[{i}]"))
            .collect::<Vec<_>>()
            .join(",");
        let result = vm
            .eval(&format!(
                r"
            var host = document.createElement('div'); document.body.appendChild(host);
            var root = host.attachShadow({{mode:'open',slotAssignment:'manual'}});
            var slot = document.createElement('slot'); root.appendChild(slot);
            var members = [];
            for (var i=0; i<{n}; i++) members.push(document.createElement('i'));
            slot.assign({arguments});
            function read() {{ return slot.getAttribute('fixture').split(':').map(Number); }}
            var warm = read();
            for (var i=0; i<{n}/2; i++) host.appendChild(members[i]);
            var mid = read(), again = read();
            for (var i={n}/2; i<{n}; i++) host.appendChild(members[i]);
            var end = read();
            warm[0]===0 && mid[0]==={n}/2 && mid[1]===warm[2] && mid[2]===mid[1]+1 &&
            again.join(':')===[mid[0],mid[2],mid[2],mid[3]].join(':') &&
            end[0]==={n} && end[1]===mid[2] && end[2]===end[1]+1 && end[3]===warm[3]
        "
            ))
            .unwrap();
        assert!(matches!(result, JsValue::Boolean(true)), "{result:?}");
        vm.unbind();
    }
}
