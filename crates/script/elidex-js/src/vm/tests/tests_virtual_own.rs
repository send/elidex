//! Own properties that are not in an object's storage: the legacy platform
//! objects (Web IDL §3.9) and the restricted window (HTML §7.2.1.3), asked by
//! each path of the VM.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::{NavigableId, SessionCore, WindowRoutes};

use super::super::module::{ModuleId, ModuleNamespace};
use super::super::object_kind::DomTokenListSource;
use super::super::test_helpers::bind_vm;
use super::super::value::{ElementKind, JsValue, ObjectId, ObjectKind};
use super::super::Vm;

/// Answers of a probe, separated by spaces. An abrupt completion gives the
/// name of the error.
const PROBES: &str = r"
globalThis.t = f => { try { return String(f()) } catch (e) { return e.name } };
globalThis.kind = v => v === undefined ? 'u' : typeof v;
// writable, enumerable, configurable
globalThis.d = (o, k) => {
  const p = Object.getOwnPropertyDescriptor(o, k);
  return p === undefined ? '-' : '' + +p.writable + +p.enumerable + +p.configurable;
};
// An indexed property at 0, none at 50. `v` is what is written.
globalThis.index = (o, v) => {
  const c = Object.create(o);
  const r = [kind(o[0]), o[0] === o['0'], '0' in o, 50 in o, Object.keys(o).join(), d(o, '0'), d(o, '50')];
  // A setter that Object.prototype has for the same key.
  let n = 0;
  for (const k of [0, 50]) {
    Object.defineProperty(Object.prototype, k, { set() { n++ }, configurable: true });
    r.push(t(() => { o[k] = v; return 'ok' }), n);
    delete Object.prototype[k];
  }
  r.push(t(() => { Object.defineProperty(o, '0', { value: v }); return 'ok' }));
  r.push(t(() => delete o[0]), t(() => delete o[50]));
  r.push(t(() => { o[0] = v; return 'ok' }), t(() => { o[50] = v; return 'ok' }));
  r.push('/', kind(c[0]), '0' in c, Object.keys(c).length, d(c, '0'), delete c[0]);
  r.push(t(() => { const w = Object.create(o); w[0] = v; return d(w, '0') }));
  r.push(t(() => { const e = Object.create(o); Object.defineProperty(e, '0', { value: 1 }); return d(e, '0') }));
  return r.join(' ');
};
// A named property at `k`.
globalThis.named = (o, k) => {
  const c = Object.create(o);
  const r = [kind(o[k]), o[k] === o['' + k], k in o, Object.getOwnPropertyNames(o).join(), d(o, k)];
  r.push('/', kind(c[k]), k in c, d(c, k), t(() => { const w = Object.create(o); w[k] = 'v'; return d(w, k) }));
  r.push('/', t(() => { o[k] = 'v'; return 'ok' }));
  r.push(t(() => { Object.defineProperty(o, k, { value: 'w' }); return 'ok' }), kind(o[k]));
  r.push(t(() => delete o[k]), kind(o[k]));
  return r.join(' ');
};
// An element with one `i` child, in the document.
globalThis.parentOf = (...ids) => {
  const p = document.body.appendChild(document.createElement('div'));
  for (const id of ids) p.appendChild(document.createElement('i')).id = id;
  return p;
};
globalThis.sheet = (css = 'i { color: red }') => {
  const st = document.head.appendChild(document.createElement('style'));
  st.textContent = css;
  return document.styleSheets[0];
};
";

/// A `DOMStringList` with one string, as `strings`.
const STRING_LIST: &str = "var strings; const open = indexedDB.open('list'); \
     open.onupgradeneeded = () => { \
       open.result.createObjectStore('a'); strings = open.result.objectStoreNames };";

fn with_page(f: impl FnOnce(&mut Vm)) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let head = dom.create_element_ownerless_fixture("head", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, head));
    assert!(dom.append_child(html, body));
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(PROBES).unwrap();
    f(&mut vm);
    vm.unbind();
}

fn eval(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source) {
        Ok(JsValue::String(id)) => vm.get_string(id),
        other => format!("{other:?}"),
    }
}

/// Each row in its own realm; all differences are reported together.
fn check(rows: &[(&str, &str)]) {
    let mut wrong = Vec::new();
    for (source, expected) in rows {
        with_page(|vm| {
            vm.eval(STRING_LIST).unwrap();
            let actual = eval(vm, source);
            if actual != *expected {
                wrong.push(format!(
                    "{source}\n  expected: {expected}\n  actual:   {actual}"
                ));
            }
        });
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Web IDL §3.9.1 to §3.9.4: an index of an interface without an indexed setter.
const READ_ONLY_INDEX: &str = "true true false 0 011 - TypeError 0 ok 1 TypeError TypeError true \
                               TypeError TypeError / OBJ true 0 - true TypeError 000";

#[test]
fn indexed_properties() {
    let object = format!("object {}", READ_ONLY_INDEX.replace("OBJ", "object"));
    let string = format!("string {}", READ_ONLY_INDEX.replace("OBJ", "string"));
    check(&[
        (
            "index(parentOf('a').getElementsByTagName('i'), 'v')",
            &object,
        ),
        ("index(parentOf('a').childNodes, 'v')", &object),
        (
            "const e = document.createElement('i'); e.setAttribute('a', 'x'); \
             index(e.attributes, 'v')",
            &object,
        ),
        (
            "const dt = new DataTransfer(); dt.items.add(new File(['x'], 'f')); \
             index(dt.files, 'v')",
            &object,
        ),
        ("index(strings, 'v')", &string),
        (
            "const touch = new Touch({ identifier: 1, target: document.body }); \
             index(new TouchEvent('t', { touches: [touch] }).touches, 'v')",
            &object,
        ),
        (
            "const dt = new DataTransfer(); dt.items.add('x', 'text/plain'); index(dt.items, 'v')",
            &object,
        ),
        (
            "const e = document.createElement('i'); e.className = 'k'; index(e.classList, 'v')",
            &string,
        ),
        (
            "const e = document.createElement('i'); e.setAttribute('style', 'color: red'); \
             index(e.style, 'v')",
            &string,
        ),
        ("index(sheet().cssRules[0].style, 'v')", &string),
        ("index(sheet().cssRules, 'v')", &object),
        (
            "index(sheet('@media screen {}').cssRules[0].media, 'v')",
            &string,
        ),
        ("sheet(); index(document.styleSheets, 'v')", &object),
        // An array below a collection with and without an indexed setter.
        (
            "const below = (o, v) => t(() => { \
               const a = Object.setPrototypeOf([], o); a[0] = v; return a[0] === v }); \
             const s = document.createElement('select'); \
             s.appendChild(document.createElement('option')); \
             [below(parentOf('a').childNodes, 'v'), below(s.options, 'v')].join(' ')",
            "TypeError true",
        ),
        // Web IDL §3.9.2: the indexed setter of HTMLOptionsCollection.
        (
            "const s = document.createElement('select'); \
             s.appendChild(document.createElement('option')); \
             index(s.options, document.createElement('option'))",
            "object true true false 0 111 - ok 0 ok 0 ok TypeError true ok ok \
             / object true 0 - true 111 000",
        ),
    ]);
}

/// Web IDL §3.9.1 to §3.9.4 and §3.9.7: a named property without a setter
/// (HTMLCollection, NamedNodeMap).
const UNFORGEABLE_NAME: &str =
    "object true true 0,a 001 / object true - 111 / TypeError TypeError object TypeError object";

#[test]
fn named_properties() {
    check(&[
        (
            "named(parentOf('a').getElementsByTagName('i'), 'a')",
            UNFORGEABLE_NAME,
        ),
        (
            "const e = document.createElement('i'); e.setAttribute('a', 'x'); \
             named(e.attributes, 'a')",
            UNFORGEABLE_NAME,
        ),
        // Web IDL §3.9.3 and §3.9.4: a named setter and deleter.
        (
            "const e = document.createElement('i'); e.setAttribute('data-a', 'x'); \
             named(e.dataset, 'a')",
            "string true true a 111 / string true - 111 / ok ok string true u",
        ),
        (
            "const e = document.createElement('i'); e.setAttribute('data-1', 'x'); \
             named(e.dataset, 1)",
            "string true true 1 111 / string true - 111 / ok ok string true u",
        ),
        #[cfg(feature = "compat-webapi")]
        (
            "localStorage.clear(); localStorage.setItem('a', 'x'); named(localStorage, 'a')",
            "string true true a 111 / string true - 111 / ok ok string true u",
        ),
        #[cfg(feature = "compat-webapi")]
        (
            "localStorage.clear(); localStorage.setItem('1', 'x'); named(localStorage, 1)",
            "string true true 1 111 / string true - 111 / ok ok string true u",
        ),
        // Web IDL §3.9.7 step 5: a collection below one with the same name.
        (
            "const lower = parentOf('a').getElementsByTagName('i'); \
             const upper = parentOf('a').getElementsByTagName('i'); \
             Object.setPrototypeOf(lower, upper); \
             [lower.a === upper[0], Object.getOwnPropertyNames(lower).join(), d(lower, 'a')].join(' ')",
            "true 0 -",
        ),
    ]);
}

#[test]
fn a_cross_origin_window() {
    with_page(|vm| {
        let parent = NavigableId::fresh();
        vm.host_data().unwrap().window_routes = Some(WindowRoutes {
            parent: parent.clone(),
            top: parent,
            send: std::sync::Arc::new(|_| panic!("unexpected send")),
        });
        // HTML §7.2.3.5 and §7.2.1.3.2. `then` is a name that may be read;
        // `document` is one that the window has and `zzz` one that it has not.
        let asks = "const ask = n => [\
             t(() => d(parent, n)), \
             t(() => Object.hasOwn(parent, n)), \
             t(() => Object.prototype.hasOwnProperty.call(parent, n)), \
             t(() => Object.prototype.propertyIsEnumerable.call(parent, n)), \
             t(() => parent[n])].join(' '); ";
        let denied = "SecurityError SecurityError SecurityError SecurityError SecurityError";
        assert_eq!(
            eval(vm, &format!("{asks} ask('then')")),
            "001 true true false undefined"
        );
        assert_eq!(eval(vm, "ask('document')"), denied);
        assert_eq!(eval(vm, "ask('zzz')"), denied);
        assert_eq!(eval(vm, "ask(0)"), denied);
        // No string of this number exists yet, so the read has no name to look up.
        assert_eq!(eval(vm, "t(() => parent[1.5])"), "SecurityError");
        assert_eq!(
            eval(
                vm,
                "[t(() => typeof parent.postMessage), t(() => parent.document), \
                 t(() => parent.zzz)].join(' ')"
            ),
            "function SecurityError SecurityError"
        );
        // HTML §7.2.1.3.7: an enumeration has the allowed names only.
        assert_eq!(
            eval(
                vm,
                "let visits = 0; for (const k in parent) visits++; \
                 const copy = { ...parent }; \
                 [Object.getOwnPropertyNames(parent).join(), \
                  Object.getOwnPropertySymbols(parent).length, \
                  Object.keys(parent).length, visits, \
                  Object.getOwnPropertyNames(copy).length, \
                  Object.getOwnPropertySymbols(copy).length].join(' ')"
            ),
            "postMessage,then 3 0 0 0 0"
        );
        // Web IDL §3.9.7 step 5.1 has no step for the SecurityError of the
        // window below a collection: VM-defined that the window has no own
        // property of a name that is not allowed.
        assert_eq!(
            eval(
                vm,
                "const coll = parentOf('document', 'zzz', 'then').getElementsByTagName('i'); \
                 Object.setPrototypeOf(coll, parent); \
                 [kind(coll.document), coll['document'] === coll[0], coll.zzz === coll[1], \
                  kind(coll.then), 'document' in coll, \
                  Object.getOwnPropertyNames(coll).join(), \
                  d(coll, 'document'), d(coll, 'then')].join(' ')"
            ),
            "object true true u true 0,1,2,document,zzz 001 -"
        );
    });
}

/// Web IDL §3.9.3 through the two other callers of `[[DefineOwnProperty]]`: a
/// class field (ECMA-262 §7.3.32) and the reviver of `JSON.parse`
/// (ECMA-262 §25.5.1.1).
#[test]
fn definitions_on_a_collection() {
    with_page(|vm| {
        assert_eq!(
            eval(
                vm,
                "const coll = parentOf('a').getElementsByTagName('i'); \
                 const item = coll[0]; \
                 class Base { constructor() { return coll } } \
                 const field = key => t(() => { \
                   new (class extends Base { [key] = 1 })(); return 'ok' }); \
                 [field('0'), field('a'), field('zz'), coll.zz].join(' ')"
            ),
            "TypeError TypeError ok 1"
        );
        // The reviver defines a result on each enumerable own key, which the
        // collection refuses without an error. The named key is an expando
        // that turns into a supported name during the walk.
        assert_eq!(
            eval(
                vm,
                "coll.b = 1; item.id = ''; \
                 JSON.parse('[0, 1]', function (k, v) { \
                   if (k === '0' && this !== coll) { this[1] = coll } \
                   if (this === coll && k === '0') { delete coll.b; item.id = 'b' } \
                   return this === coll ? 'r' : v; \
                 }); \
                 [coll[0] === item, coll.b === item, Object.getOwnPropertyNames(coll).join()].join(' ')"
            ),
            "true true 0,b,zz"
        );
        // Without its item, the collection shows what a definition stored.
        assert_eq!(
            eval(
                vm,
                "item.remove(); [Object.hasOwn(coll, '0'), Object.hasOwn(coll, 'b')].join(' ')"
            ),
            "false false"
        );
    });
}

/// The names of the variants that a piece of source mentions.
fn variants<'a>(source: &'a str, prefix: &str) -> Vec<&'a str> {
    let mut names: Vec<_> = source
        .split(prefix)
        .skip(1)
        .map(|rest| rest.split(|c: char| !c.is_alphanumeric()).next().unwrap())
        .collect();
    names.sort_unstable();
    names
}

/// A checkout may end the lines of a source with CR LF.
fn with_lf(source: &str) -> String {
    source.replace("\r\n", "\n")
}

fn body<'a>(source: &'a str, start: &str, end: &str) -> &'a str {
    let rest = source.split_once(start).unwrap().1;
    rest.split_once(end).unwrap().0
}

/// One value of each kind for which `has_virtual_names` holds, with its name.
/// `object` stands for the objects that some of them refer to.
fn virtual_kinds(object: ObjectId) -> Vec<(&'static str, ObjectKind)> {
    let entity_bits = 1;
    let sheet_entity_bits = 1;
    Vec::from([
        (
            "ModuleNamespace",
            ObjectKind::ModuleNamespace(Box::new(ModuleNamespace::without_exports(ModuleId(0)))),
        ),
        (
            "RestrictedWindow",
            ObjectKind::RestrictedWindow {
                target: NavigableId::fresh(),
                method: object,
            },
        ),
        ("HtmlCollection", ObjectKind::HtmlCollection),
        ("FileList", ObjectKind::FileList),
        ("DOMStringList", ObjectKind::DOMStringList(Box::new([]))),
        ("TouchList", ObjectKind::TouchList),
        (
            "DataTransferItemList",
            ObjectKind::DataTransferItemList {
                parent_dt_id: object,
            },
        ),
        ("NodeList", ObjectKind::NodeList),
        ("NamedNodeMap", ObjectKind::NamedNodeMap),
        (
            "DOMTokenList",
            ObjectKind::DOMTokenList {
                entity_bits,
                source: DomTokenListSource::Class,
            },
        ),
        ("DOMStringMap", ObjectKind::DOMStringMap { entity_bits }),
        (
            "CSSStyleDeclaration",
            ObjectKind::CSSStyleDeclaration {
                source: 0,
                key_bits: 1,
            },
        ),
        (
            "CSSRuleStyleDeclaration",
            ObjectKind::CSSRuleStyleDeclaration {
                sheet_entity_bits,
                rule_id: 0,
            },
        ),
        (
            "CSSRuleList",
            ObjectKind::CSSRuleList {
                sheet_entity_bits,
                parent: None,
            },
        ),
        (
            "MediaList",
            ObjectKind::MediaList {
                sheet_entity_bits,
                rule_id: 0,
            },
        ),
        (
            "StyleSheetList",
            ObjectKind::StyleSheetList {
                document_entity_bits: 1,
            },
        ),
        #[cfg(feature = "compat-webapi")]
        ("Storage", ObjectKind::Storage { is_local: true }),
    ])
}

/// Every kind of the declaration, not only those of which a test makes an
/// object: the kinds after `TypedArray` are the ones that the predicates name.
#[test]
fn the_kinds_with_names_outside_storage() {
    let object = Vm::new().inner.global_object;
    let virtual_kinds = virtual_kinds(object);
    for (name, kind) in &virtual_kinds {
        assert!(kind.has_virtual_names(), "{name}");
        assert!(kind.answers_names_outside_storage(), "{name}");
    }
    let typed_array = ObjectKind::TypedArray {
        buffer_id: object,
        byte_offset: 0,
        byte_length: 0,
        element_kind: ElementKind::Uint8,
    };
    assert!(!typed_array.has_virtual_names());
    assert!(typed_array.answers_names_outside_storage());

    let mut expected: Vec<_> = virtual_kinds.iter().map(|(name, _)| *name).collect();
    if cfg!(not(feature = "compat-webapi")) {
        expected.push("Storage");
    }
    expected.sort_unstable();

    let kinds = with_lf(include_str!("../object_kind.rs"));
    let legacy = with_lf(include_str!("../host/legacy_own.rs"));
    let properties = with_lf(include_str!("../ops_property.rs"));

    let declared: Vec<_> = body(&kinds, "pub enum ObjectKind {\n", "\n}")
        .lines()
        .filter_map(|line| line.strip_prefix("    "))
        .filter(|line| line.starts_with(|c: char| c.is_ascii_uppercase()))
        .map(|line| line.split(|c: char| !c.is_alphanumeric()).next().unwrap())
        .collect();
    let at = declared
        .iter()
        .position(|name| *name == "TypedArray")
        .unwrap();
    let mut after = declared[at + 1..].to_vec();
    after.sort_unstable();
    assert_eq!(after, expected, "the end of the declaration");

    let mut named = variants(
        body(&legacy, "fn supports(kind: &ObjectKind) -> bool {", "\n}"),
        "ObjectKind::",
    );
    named.extend(variants(
        body(
            &properties,
            "fn has_virtual_names(&self) -> bool {",
            "\n    }",
        ),
        "Self::",
    ));
    named.sort_unstable();
    assert_eq!(named, expected, "has_virtual_names");
    assert_eq!(
        variants(
            body(
                &properties,
                "fn answers_names_outside_storage(&self) -> bool {",
                "\n    }"
            ),
            "Self::",
        ),
        ["TypedArray"],
        "answers_names_outside_storage",
    );
}
