//! One dispatch (DOM §2.9) at the VM's targets, and the same one from the shell.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_script_session::{ScriptContext, SessionCore};

use super::*;
use crate::engine::ElidexJsEngine;
use crate::tests_engine_common::with_bound_ctx;

/// A document with `<div><button>`, which script has as `outer` and `inner`.
#[derive(Clone, Copy)]
struct Page {
    outer: Entity,
    inner: Entity,
}

fn page<R>(test: impl FnOnce(&mut ElidexJsEngine, &mut ScriptContext<'_>, Page) -> R) -> R {
    let mut engine = ElidexJsEngine::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
    let inner = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, outer));
    assert!(dom.append_child(outer, inner));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        for (name, entity) in [("outer", outer), ("inner", inner)] {
            let wrapper = engine.vm().inner.create_element_wrapper(entity);
            engine.vm().set_global(name, JsValue::Object(wrapper));
        }
        test(engine, ctx, Page { outer, inner })
    })
}

fn run(engine: &mut ElidexJsEngine, source: &str) {
    engine.vm().eval(source).expect(source);
}

fn global_object(engine: &mut ElidexJsEngine, name: &str) -> ObjectId {
    match engine.vm().get_global(name) {
        Some(JsValue::Object(id)) => id,
        other => panic!("{name} is {other:?}"),
    }
}

#[test]
fn an_entry_is_reported_as_removed_once_for_both_homes() {
    page(|engine, _, page| {
        run(
            engine,
            "globalThis.signal = new AbortController().signal;
             for (const t of [inner, outer, signal]) t.addEventListener('x', () => {});",
        );
        let signal = global_object(engine, "signal");
        let mut ctx = NativeContext::new_call(&mut engine.vm().inner);
        for home in [
            DispatchTarget::Node(page.inner),
            DispatchTarget::Node(page.outer),
            DispatchTarget::VmObject(signal),
        ] {
            let id = home
                .with_listeners(&mut ctx, |listeners| listeners.ids().next())
                .flatten()
                .expect("registered");
            assert!(home.remove_listener_entry(&mut ctx, id), "{home:?}");
            assert!(!home.remove_listener_entry(&mut ctx, id), "{home:?}");
        }
    });
}
