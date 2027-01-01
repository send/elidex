//! Module namespaces and the objects of the host.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::tests_namespace::check;
use super::tests_support::Graph;

/// A document with one `i` element, whose id is `x`.
fn document_with_item(dom: &mut EcsDom) -> Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let mut attributes = Attributes::default();
    attributes.set("id", "x");
    let item = dom.create_element_ownerless_fixture("i", attributes);
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, item));
    doc
}

/// N40.
#[test]
fn a_namespace_cannot_be_cloned() {
    check(
        "import * as ns from 'd';",
        "",
        &[("d", "export var x = 1")],
        &[
            ("structuredClone(ns)", "DataCloneError"),
            ("structuredClone({ ns })", "DataCloneError"),
        ],
    );
}

/// N27, a Web IDL record.
#[test]
fn a_record_of_a_namespace_has_its_names() {
    check(
        "import * as ns from 'd';",
        "",
        &[("d", "export var a = '1', b = '2'")],
        &[("new URLSearchParams(ns).toString()", "a=1&b=2")],
    );
}

/// A TypedArray ends the search for a numeric name (§10.4.5.3, §10.4.5.5)
/// before the exports of a namespace that is its prototype.
#[test]
fn a_typed_array_hides_the_numeric_names_of_a_namespace() {
    check(
        "import * as ns from 'd'; \
         const ta = Object.setPrototypeOf(new Uint8Array([3]), ns); \
         const empty = Object.create(Object.setPrototypeOf(new Uint8Array(0), ns)); \
         const all = [ta, Object.create(ta)]; \
         const names = ['0', '5', '1.5', '-0', 'NaN', 'Infinity', 'x'];",
        "",
        &[(
            "d",
            "const v = 7; export { v as '0', v as '5', v as '1.5', v as '-0', \
             v as 'NaN', v as 'Infinity', v as x }",
        )],
        &[
            ("names.map(n => ns[n]).join()", "7,7,7,7,7,7,7"),
            (
                "all.map(o => names.map(n => n in o).join()).join(';')",
                "true,false,false,false,false,false,true;\
                 true,false,false,false,false,false,true",
            ),
            (
                "all.map(o => names.map(n => o[n]).join()).join(';')",
                "3,,,,,,7;3,,,,,,7",
            ),
            (
                "[0 in empty, '1.5' in empty, empty['1.5'], empty[0]].map(String).join()",
                "false,false,undefined,undefined",
            ),
        ],
    );
}

/// N37. A named property of a collection is not visible where its prototype
/// is a namespace with that name (Web IDL §3.9.7).
#[test]
fn an_export_hides_a_named_property_of_a_collection() {
    let d = "export function x() {}";
    let main = "import * as ns from 'd'; import * as me from 'main'; \
                function coll(proto) { const c = document.getElementsByTagName('i'); \
                  Object.setPrototypeOf(c, proto); return c } \
                export function exported() { const c = coll(ns); \
                  return [c.x === ns.x, 'x' in c].join() } \
                export function without() { const c = coll(me); \
                  let v; try { v = c.x } catch (e) { v = e.name } \
                  return [v, 'x' in c].join() } \
                export let x = 1";
    let mut graph = Graph::new(&[("d", d), ("main", main)]);
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = document_with_item(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut graph.vm, &mut session, &mut dom, doc);
    }
    graph.load("main");
    graph.link("main").unwrap();
    for (function, expected) in [
        ("exported", "true,true"),
        ("without", "ReferenceError,true"),
    ] {
        let JsValue::String(text) = graph.call("main", function, &[]) else {
            panic!("not a string")
        };
        assert_eq!(graph.vm.get_string(text), expected, "{function}");
    }
    graph.vm.unbind();
}

/// N46. The global object has the named properties of a collection that is its
/// prototype (Web IDL §3.9.1). A write makes an own property (§3.9.2 step 2).
#[test]
fn the_global_object_inherits_the_names_of_a_collection() {
    let main = "export function run() { \
                  const c = document.getElementsByTagName('i'), item = c.x, out = []; \
                  const read = () => { try { return x === item || x } \
                    catch (e) { return e.name } }; \
                  Object.setPrototypeOf(globalThis, c); \
                  out.push(read(), typeof x); \
                  item.remove(); out.push(read()); \
                  document.documentElement.appendChild(item); out.push(read()); \
                  x = 1; \
                  out.push(read(), Object.hasOwn(globalThis, 'x'), c.x === item); \
                  return out.join() }";
    let mut graph = Graph::new(&[("main", main)]);
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = document_with_item(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut graph.vm, &mut session, &mut dom, doc);
    }
    graph.load("main");
    graph.link("main").unwrap();
    let JsValue::String(text) = graph.call("main", "run", &[]) else {
        panic!("not a string")
    };
    assert_eq!(
        graph.vm.get_string(text),
        "true,object,ReferenceError,true,1,true,true"
    );
    graph.vm.unbind();
}
