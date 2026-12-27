//! M4-12 #11-classlist-dataset — `HTMLElement.dataset` (DOMStringMap) tests.
//!
//! Covers:
//! - Identity: `el.dataset === el.dataset`.
//! - Named-property [[Get]] with camelCase ↔ kebab-case mapping.
//! - Named-property [[Set]] with ToString coercion.
//! - Named-property [[Delete]] (idempotent).
//! - `for-in dataset` enumerates camelCase keys in attribute order.
//! - `Object.keys(dataset)` returns only camelCase data-* keys.
//! - Round-trip with `setAttribute('data-foo-bar', …)` /
//!   `getAttribute('data-foo-bar')`.
//! - Prototype fallthrough — `dataset.toString` resolves to
//!   `Object.prototype.toString` since `data-toString` is absent.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

fn build_doc(dom: &mut EcsDom) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

fn run(script: &str) -> String {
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

// --- identity ----------------------------------------------------

#[test]
fn dataset_identity_preserved() {
    let out = run("var d = document.createElement('div'); \
         (d.dataset === d.dataset) ? 'same' : 'different';");
    assert_eq!(out, "same");
}

// --- read / write / delete --------------------------------------

#[test]
fn dataset_set_creates_data_attr() {
    let out = run("var d = document.createElement('div'); \
         d.dataset.foo = 'bar'; \
         d.getAttribute('data-foo');");
    assert_eq!(out, "bar");
}

#[test]
fn dataset_get_reads_data_attr() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-x', 'y'); \
         d.dataset.x;");
    assert_eq!(out, "y");
}

#[test]
fn dataset_camel_to_kebab_roundtrip() {
    let out = run("var d = document.createElement('div'); \
         d.dataset.fooBar = '1'; \
         d.getAttribute('data-foo-bar') + '/' + d.dataset.fooBar;");
    assert_eq!(out, "1/1");
}

#[test]
fn dataset_kebab_to_camel_roundtrip() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-foo-bar-baz', 'q'); \
         d.dataset.fooBarBaz;");
    assert_eq!(out, "q");
}

#[test]
fn dataset_delete_removes_data_attr() {
    let out = run("var d = document.createElement('div'); \
         d.dataset.foo = 'x'; \
         var r = delete d.dataset.foo; \
         r + '/' + d.hasAttribute('data-foo');");
    assert_eq!(out, "true/false");
}

#[test]
fn dataset_delete_absent_succeeds() {
    let out = run("var d = document.createElement('div'); \
         '' + (delete d.dataset.missing);");
    assert_eq!(out, "true");
}

// --- ToString coercion on values --------------------------------

#[test]
fn dataset_set_coerces_number_to_string() {
    let out = run("var d = document.createElement('div'); \
         d.dataset.foo = 42; \
         d.getAttribute('data-foo');");
    assert_eq!(out, "42");
}

#[test]
fn dataset_set_coerces_null() {
    let out = run("var d = document.createElement('div'); \
         d.dataset.foo = null; \
         d.getAttribute('data-foo');");
    assert_eq!(out, "null");
}

#[test]
fn dataset_set_coerces_undefined() {
    let out = run("var d = document.createElement('div'); \
         d.dataset.foo = undefined; \
         d.getAttribute('data-foo');");
    assert_eq!(out, "undefined");
}

#[test]
fn dataset_set_symbol_throws_type_error() {
    let out = run("var d = document.createElement('div'); \
         try { d.dataset.foo = Symbol(); 'no-throw'; } \
         catch (e) { (e instanceof TypeError) ? 'TypeError' : 'wrong:' + e.name; }");
    assert_eq!(out, "TypeError");
}

#[test]
fn dataset_different_elements_have_different_wrappers() {
    let out = run("var e1 = document.createElement('div'); \
         var e2 = document.createElement('span'); \
         '' + (e1.dataset !== e2.dataset);");
    assert_eq!(out, "true");
}

#[test]
fn dataset_get_own_property_descriptor_returns_data_descriptor() {
    let out = run("var d = document.createElement('div'); \
         d.dataset.fooBar = 'x'; \
         var desc = Object.getOwnPropertyDescriptor(d.dataset, 'fooBar'); \
         desc.value + '/' + desc.writable + '/' + desc.enumerable + '/' + desc.configurable;");
    assert_eq!(out, "x/true/true/true");
}

#[test]
fn dataset_get_own_property_descriptor_absent_falls_through() {
    let out = run("var d = document.createElement('div'); \
         var desc = Object.getOwnPropertyDescriptor(d.dataset, 'missing'); \
         '' + (desc === undefined);");
    assert_eq!(out, "true");
}

#[test]
fn dataset_not_iterable() {
    let out = run("var d = document.createElement('div'); \
         d.dataset.foo = 'bar'; \
         try { for (var x of d.dataset) {} 'iterable'; } \
         catch (e) { (e instanceof TypeError) ? 'TypeError' : 'wrong:' + e.name; }");
    assert_eq!(out, "TypeError");
}

// --- enumeration -------------------------------------------------

#[test]
fn dataset_for_in_yields_camel_case_keys() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-foo', '1'); \
         d.setAttribute('data-bar-baz', '2'); \
         d.setAttribute('class', 'ignored'); \
         var keys = []; for (var k in d.dataset) keys.push(k); \
         keys.join(',');");
    assert_eq!(out, "foo,barBaz");
}

#[test]
fn dataset_object_keys_yields_camel_case() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-a-b', 'x'); \
         d.setAttribute('data-c', 'y'); \
         Object.keys(d.dataset).join(',');");
    assert_eq!(out, "aB,c");
}

// --- spec edge cases --------------------------------------------

#[test]
fn dataset_get_absent_returns_undefined() {
    let out = run("var d = document.createElement('div'); \
         '' + (d.dataset.missing === undefined);");
    assert_eq!(out, "true");
}

#[test]
fn dataset_prototype_fallthrough_for_unset_keys() {
    // `dataset.toString` should resolve to `Object.prototype.toString`,
    // not return undefined — DOMStringMap is *not* `[OverrideBuiltIns]`.
    let out = run("var d = document.createElement('div'); \
         (typeof d.dataset.toString === 'function') ? 'function' : 'wrong';");
    assert_eq!(out, "function");
}

#[test]
fn dataset_in_operator_reflects_attr_presence() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-foo', '1'); \
         ('foo' in d.dataset) + '/' + ('missing' in d.dataset);");
    assert_eq!(out, "true/false");
}

#[test]
fn dataset_in_operator_falls_through_to_prototype() {
    // `'toString' in dataset` must walk the prototype chain and find
    // `Object.prototype.toString`.  The named-property exotic
    // [[HasProperty]] trap returns `Some(true)` only for present
    // data-* keys; absent keys return `None` to enable fall-through.
    let out = run("var d = document.createElement('div'); \
         '' + ('toString' in d.dataset);");
    assert_eq!(out, "true");
}

#[test]
fn dataset_in_operator_inherited_methods_visible() {
    // Confirms the prototype-chain fall-through across multiple
    // canonical Object.prototype names.
    let out = run("var d = document.createElement('div'); \
         ('hasOwnProperty' in d.dataset) + '/' \
         + ('isPrototypeOf' in d.dataset) + '/' \
         + ('valueOf' in d.dataset);");
    assert_eq!(out, "true/true/true");
}

// --- setter name validation (§3.2.6.6 setter steps 1 & 4) --------

#[test]
fn dataset_set_dash_lower_throws_syntax_error() {
    // HTML §3.2.6.6 DOMStringMap setter step 1: a property name with a `-`
    // followed by an ASCII lower alpha has no round-tripping `data-*` form and
    // throws a "SyntaxError" DOMException.
    let out = run("var d = document.createElement('div'); \
         try { d.dataset['foo-bar'] = 'x'; 'no-throw'; } \
         catch (e) { e.name; }");
    assert_eq!(out, "SyntaxError");
}

#[test]
fn dataset_set_space_throws_invalid_character_error() {
    // HTML §3.2.6.6 setter step 4: the derived `data-*` name must be a valid
    // attribute local name (DOM §1.4); an embedded space is invalid →
    // "InvalidCharacterError".
    let out = run("var d = document.createElement('div'); \
         try { d.dataset['a b'] = 'x'; 'no-throw'; } \
         catch (e) { e.name; }");
    assert_eq!(out, "InvalidCharacterError");
}

#[test]
fn dataset_set_equals_throws_invalid_character_error() {
    let out = run("var d = document.createElement('div'); \
         try { d.dataset['a=b'] = 'x'; 'no-throw'; } \
         catch (e) { e.name; }");
    assert_eq!(out, "InvalidCharacterError");
}

// HTML DOMStringMap [LegacyOverrideBuiltIns] and Web IDL
// #dfn-named-property-visibility: supported names win over prototype keys.
#[test]
fn dataset_data_attributes_shadow_inherited_methods() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-to-string', 'a'); \
         d.setAttribute('data-has-own-property', 'b'); \
         d.dataset.toString + d.dataset.hasOwnProperty;");
    assert_eq!(out, "ab");
}

#[test]
fn dataset_get_rechecks_visibility_after_attribute_changes() {
    let out = run(r"
        var d=document.createElement('div'), data=d.dataset;
        Object.getPrototypeOf(data).x='prototype';
        function read(){return data.x;}
        var before=read();
        d.setAttribute('data-x','own');
        var during=read();
        d.removeAttribute('data-x');
        [before,during,read()].join(':');
    ");
    assert_eq!(out, "prototype:own:prototype");
}

#[test]
fn dataset_in_operator_with_shadowed_key_returns_true() {
    // `'toString' in dataset` must be true (Object.prototype has it),
    // even when `data-to-string` exists.
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-to-string', 'shadow'); \
         '' + ('toString' in d.dataset);");
    assert_eq!(out, "true");
}

#[test]
fn dataset_override_keys_and_set() {
    let out = run("
        const e=document.createElement('div'), d=e.dataset;
        d.toString='x';d.hasOwnProperty='y';d.__proto__='z';
        const keys=[];for(const k in d)keys.push(k);
        [Object.keys(d).join(),keys.join(),e.getAttribute('data-to-string'),
         d.hasOwnProperty,d.__proto__].join('|');");
    assert_eq!(
        out,
        "toString,hasOwnProperty,__proto__|toString,hasOwnProperty,__proto__|x|y|z"
    );
}

#[test]
fn dataset_override_delete_only_supported() {
    let out = run("
        const e=document.createElement('div'), d=e.dataset;
        e.setAttribute('data-to-string','x');d.fooBar='ok';
        let alias=d['foo-bar']; delete d['foo-bar']; delete d.toString;
        [alias===undefined,d.fooBar,typeof d.toString,e.hasAttribute('data-to-string')].join();");
    assert_eq!(out, "true,ok,function,false");
}

#[test]
fn dataset_override_prototype_receiver() {
    let out = run("
        const d=document.createElement('div').dataset;
        const c=Object.create(d), b=Object.create(c);
        d.x=1;
        const before=[b.x,b['x'],'x' in b];
        c.x=2;
        before.concat([d.x,c.x,b.x]).join();");
    assert_eq!(out, "1,1,true,1,2,2");
}

#[test]
fn dataset_override_define_and_descriptor_source() {
    let out = run("
        const d=document.createElement('div').dataset;
        d.value='v';
        let o=Object.defineProperty({},'x',Object.create(d));
        Object.defineProperty(d,'toString',{value:3});
        Object.defineProperty(d,'x',{writable:true});
        let errors=0;
        try{Object.defineProperty(d,'z',{});}catch(e){if(e instanceof TypeError)errors++;}
        try{Object.defineProperty(d,'y',{get(){}});}catch(e){if(e instanceof TypeError)errors++;}
        [o.x,d.toString,typeof d.x,d.x,errors].join();");
    assert_eq!(out, "v,3,string,undefined,2");
}

#[test]
fn dataset_override_coercion() {
    let out = run("
        const e=document.createElement('div'),d=e.dataset;
        e.setAttribute('data-to-string','x');let threw=false;
        try {d.y=d;} catch(e){threw=e instanceof TypeError;}
        [threw,'y' in d].join();");
    assert_eq!(out, "true,false");
}

#[test]
fn dataset_shadowed_key_still_reachable_via_get_attribute() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-to-string', 'attr-value'); \
         d.getAttribute('data-to-string');");
    assert_eq!(out, "attr-value");
}

#[test]
fn dataset_has_own_property_reflects_attr() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-foo', '1'); \
         d.dataset.hasOwnProperty('foo') + '/' + d.dataset.hasOwnProperty('missing');");
    assert_eq!(out, "true/false");
}

// --- liveness across attribute mutations ------------------------

#[test]
fn dataset_reflects_set_attribute() {
    let out = run("var d = document.createElement('div'); \
         var ds = d.dataset; \
         d.setAttribute('data-late', 'arrived'); \
         ds.late;");
    assert_eq!(out, "arrived");
}

#[test]
fn dataset_set_visible_through_get_attribute() {
    let out = run("var d = document.createElement('div'); \
         d.dataset.aAa = 'v'; \
         d.getAttribute('data-a-aa');");
    assert_eq!(out, "v");
}

// --- ToPropertyKey coercion (R1 #1) ------------------------------
//
// ECMA-262 §7.1.21 ToPropertyKey preserves Symbol primitives and
// stringifies the rest before named-property dispatch.  Boolean / null /
// undefined / numeric keys must reflect the corresponding `data-*`
// attribute (or fall through to ordinary [[Get]] when absent).

#[test]
fn dataset_bracket_access_with_boolean_key() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-true', 'yes'); \
         d.dataset[true];");
    assert_eq!(out, "yes");
}

#[test]
fn dataset_bracket_access_with_null_key() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-null', 'nil'); \
         d.dataset[null];");
    assert_eq!(out, "nil");
}

#[test]
fn dataset_bracket_access_with_undefined_key() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-undefined', 'u'); \
         d.dataset[undefined];");
    assert_eq!(out, "u");
}

#[test]
fn dataset_in_operator_with_boolean_key() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('data-false', '1'); \
         (false in d.dataset) + '/' + (true in d.dataset);");
    assert_eq!(out, "true/false");
}

#[test]
fn dataset_set_with_boolean_key() {
    let out = run("var d = document.createElement('div'); \
         d.dataset[true] = 'present'; \
         d.getAttribute('data-true');");
    assert_eq!(out, "present");
}

#[test]
fn dataset_delete_with_null_key_vacuous_true() {
    // [[Delete]] returns true even for an absent key (WebIDL §3.10
    // deleter).  `null` coerces to "null" via ToPropertyKey.
    let out = run("var d = document.createElement('div'); \
         '' + (delete d.dataset[null]);");
    assert_eq!(out, "true");
}

// --- post-unbind tolerance (R1 #2) -------------------------------
//
// `el.dataset` retained across `Vm::unbind()` must not panic.
// [[Get]] / [[Has]] / [[OwnKeys]] fall through to ordinary semantics
// (no expandos in this fixture); [[Set]] / [[Delete]] still apply
// the usual `ToPropertyKey` / `ToString(value)` coercions (so
// Symbol-keyed access or a Symbol RHS still throws TypeError), but
// the bound-state DOM mutation is skipped — the trap returns
// `Ok(())` for [[Set]] and `Ok(true)` for [[Delete]] only when
// coercion succeeds.

#[test]
fn dataset_traps_after_unbind_do_not_panic() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "var d = document.createElement('div'); \
         d.setAttribute('data-foo', '1'); \
         globalThis.ds = d.dataset;globalThis.sym=Symbol();ds[sym]=7;",
    )
    .unwrap();
    vm.unbind();

    // Unbinding removes virtual keys but keeps ordinary own properties.
    assert_eq!(
        vm.eval("Object.assign({},ds)[sym]").unwrap(),
        JsValue::Number(7.0)
    );
    // [[Get]] falls through → undefined for data-* keys post-unbind.
    let r = vm.eval("globalThis.ds.foo;").unwrap();
    assert!(matches!(r, JsValue::Undefined), "{r:?}");
    // [[Has]] falls through → false (no own or inherited
    // 'foo' on Object.prototype).
    let r = vm.eval("'foo' in globalThis.ds;").unwrap();
    assert!(matches!(r, JsValue::Boolean(false)), "{r:?}");
    // [[Set]] is a silent no-op (does not panic).
    vm.eval("globalThis.ds.bar = 'x';").unwrap();
    // [[Delete]] returns vacuous true.
    let r = vm.eval("delete globalThis.ds.foo;").unwrap();
    assert!(matches!(r, JsValue::Boolean(true)), "{r:?}");
    // for-in yields no keys (collect_keys returns Some(Ok([]))
    // post-unbind; ordinary for-in fallback would also yield 0).
    let r = vm
        .eval("var n = 0; for (var k in globalThis.ds) n++; n;")
        .unwrap();
    assert!(matches!(r, JsValue::Number(n) if n == 0.0), "{r:?}");
}

#[test]
fn attribute_key_dataset_dash_pairs_and_empty_names() {
    let out = run(r"
        var el = document.createElement('div'), d = el.dataset;
        var checks = [Object.keys(d).length === 0];
        el.setAttribute('data-', 'empty');
        checks.push(Object.keys(d).length === 1 && Object.keys(d)[0] === '' && d[''] === 'empty');
        var keys = ['x-Foo\uD800', 'xFoo\uD800', 'x-Foo\uFFFD', 'xFoo\uFFFD'];
        el.setAttribute('data-x--foo\uD800', '1');
        el.setAttribute('data-x-foo\uD800', '2');
        el.setAttribute('data-x--foo\uFFFD', '3');
        el.setAttribute('data-x-foo\uFFFD', '4');
        checks.push(Object.keys(d).join(',') === [''].concat(keys).join(','));
        delete d[''];
        checks.push(Object.keys(d).join(',') === keys.join(','));
        checks.push(Object.keys(d).map(function(k) { return d[k]; }).join('') === '1234');
        d[''] = 'last';
        checks.push(Object.keys(d).join(',') === keys.concat(['']).join(','));
        d[keys[0]] = 'changed';
        checks.push(el.getAttribute('data-x--foo\uD800') === 'changed' && d[keys[2]] === '3');
        checks.join(',');
    ");
    assert_eq!(out, ["true"; 7].join(","));
}

#[test]
fn for_in_live_dataset_rechecks_presence() {
    assert_eq!(
        run("const d=document.createElement('div');
        d.setAttribute('data-0','zero');d.dataset.a='1';d.dataset.b='2';let out='';
        for(const k in d.dataset){out+=k;delete d.dataset.b;}out;"),
        "0a"
    );
}

#[test]
fn dataset_override_live_conversion_and_own_descriptor() {
    let out = run("
        const d=document.createElement('div').dataset;
        let n=0;
        d.toString={toString(){n++;d.toString='inner';return 'outer';}};
        const desc=Object.getOwnPropertyDescriptor(d,'toString');
        try{d.toString={toString(){throw 42;}};}catch(e){if(e!==42)throw e;}
        [n,desc.value,desc.enumerable,desc.writable,desc.configurable,d.toString].join();");
    assert_eq!(out, "1,outer,true,true,true,outer");
}

#[test]
fn legacy_own_dataset_copy_and_integrity() {
    let out = run(r#"
      const d=document.createElement("div").dataset;
      d.z=1; d[2]=2;
      const s=Symbol();d[s]=3;
      const a=Object.assign({},d), b={...d}, {z,...rest}=d;
      let errors=0;
      for(const f of [Object.preventExtensions,Object.seal,Object.freeze]){
        try{f(d)}catch(e){if(e instanceof TypeError)errors++}
      }
      [Object.getOwnPropertyNames(d).join(),d.propertyIsEnumerable("z"),a.z,b[2],rest[s],
       Object.isExtensible(d),errors,JSON.stringify(d)].join("|")
    "#);
    assert_eq!(out, r#"z,2|true|1|2|3|true|3|{"z":"1","2":"2"}"#);
}

#[test]
fn legacy_own_live_descriptor_after_target_setter() {
    assert_eq!(
        run(r#"
      const d=document.createElement("div").dataset;
      d.a=1;d.b=2;const target={set a(x){delete d.b;d.c=3}};
      Object.assign(target,d);
      ["b" in target,"c" in target,Object.entries(d).join()].join("|")
    "#),
        "false|false|a,1,c,3"
    );
}

#[test]
fn legacy_own_collection_order_and_names() {
    assert_eq!(
        run(r#"
      const el=document.createElement("input");el.id="x";el.setAttribute("name","y");
      document.body.appendChild(el);
      const c=document.body.children;c.extra=4;
      const d=Object.getOwnPropertyDescriptor(c,"x");
      [Object.keys(c).join(),Object.getOwnPropertyNames(c).join(),d.value===el,
       d.enumerable,d.writable,d.configurable,Object.values(c)[0]===el,
       Object.create(c).x===el,({...c})[0]===el].join("|")
    "#),
        "0,extra|0,x,y,extra|true|false|false|true|true|true|true"
    );
}

#[test]
fn legacy_own_attributes_tokens_and_node_list() {
    assert_eq!(
        run(r#"
      const e=document.createElement("div");e.setAttribute("class","a b");e.id="item";
      e.appendChild(document.createElement("span"));
      const m=e.attributes,t=e.classList;
      [Object.getOwnPropertyNames(m).join(),Object.keys(m).join(),
       m.propertyIsEnumerable("id"),m.hasOwnProperty("id"),
       Object.values(t).join(),Object.keys(e.childNodes).join(),JSON.stringify(t)].join("|")
    "#),
        r#"0,1,class,id|0,1|false|true|a,b|0|{"0":"a","1":"b"}"#
    );
}

#[test]
fn legacy_own_dense_hole_and_live_names() {
    assert_eq!(
        run(r#"
      const e=document.createElement("div");e.id="a";e.setAttribute("name","b");
      const f=document.createElement("div");f.id="b";
      document.body.appendChild(e);document.body.appendChild(f);
      const c=document.body.children, a=Array(1);
      Object.setPrototypeOf(a,c);
      const before=Object.getOwnPropertyNames(c).join();
      const copy={set 0(v){document.body.removeChild(f)}};
      Object.assign(copy,c);
      [before,a[0]===e,Object.keys(copy).join(),Object.keys(c).join()].join("|")
    "#),
        "0,1,a,b|true|0|0"
    );
}

#[test]
fn legacy_own_reentrant_prototype_and_symbol() {
    assert_eq!(
        run(r"
      const d=document.createElement('div').dataset;
      d.x={toString(){Object.setPrototypeOf(d,{x:42});return 'new'}};
      const s=Symbol();d[s]=4;
      const a=[];for(const k in d)a.push(k);
      [d.x,a.join(),({...d})[s],Object.getOwnPropertyNames(d).join()].join('|')
    "),
        "new|x|4|x"
    );
}

#[test]
fn define_properties_writes_named_dataset_entries() {
    assert_eq!(run("const e=document.createElement('div'); Object.defineProperties(e.dataset,{testName:{value:42}}); e.getAttribute('data-test-name')"),"42");
}

#[test]
fn property_key_dataset_miss_converts_once() {
    assert_eq!(
        run("var d=document.createElement('div').dataset, n=0;
             var k={toString(){n++;return 'x'}};
             var v=d[k]; n+':'+v"),
        "1:undefined"
    );
}

#[test]
fn property_key_dataset_symbol_membership() {
    assert_eq!(
        run("var d=document.createElement('div').dataset, s=Symbol();
             var k={[Symbol.toPrimitive](){return s}};
             String(k in d)"),
        "false"
    );
}

#[test]
fn get_v_strategy_byte_length() {
    assert_eq!(
        run(
            "var d=document.createElement('div').dataset;d.byteLength='7';
             var size=new ByteLengthQueuingStrategy({highWaterMark:1}).size;
             typeof size(d)+':'+size(d)"
        ),
        "string:7"
    );
}

fn locale_method(operation: &str) -> String {
    run(&format!(
        "var d=document.createElement('div').dataset;
        d.toLocaleString='x'; d.toString='x';
        delete Number.prototype.toLocaleString;
        Object.setPrototypeOf(Number.prototype,d);
        (function(){{try{{{operation}; return 'ok'}}catch(e){{return e.name}}}})()"
    ))
}

#[test]
fn get_v_typed_array_locale_method() {
    assert_eq!(
        locale_method("new Uint8Array([1]).toLocaleString()"),
        "TypeError"
    );
}

#[test]
fn get_v_array_locale_method() {
    assert_eq!(locale_method("[1].toLocaleString()"), "TypeError");
}

#[test]
fn get_v_object_locale_method() {
    assert_eq!(
        locale_method("Object.prototype.toLocaleString.call(d)"),
        "TypeError"
    );
}
