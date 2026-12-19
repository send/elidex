//! `Element.prototype.querySelector` / `querySelectorAll` tests —
//! subtree-scoped (WHATWG §4.2.6).  `this` is not a match candidate,
//! only its descendants.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::{bind_vm, eval_num, eval_str};
use super::super::value::JsValue;
use super::super::Vm;

fn setup() -> (Vm, SessionCore, EcsDom, elidex_ecs::Entity) {
    let vm = Vm::new();
    let session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    (vm, session, dom, doc)
}

/// Build: `<section><div class="target"><span/></div><p class="target"/></section>`
fn build_fixture(vm: &mut Vm) {
    vm.eval(
        "globalThis.section = document.createElement('section');\n\
         globalThis.div = document.createElement('div');\n\
         div.setAttribute('class', 'target');\n\
         globalThis.span = document.createElement('span');\n\
         div.appendChild(span);\n\
         section.appendChild(div);\n\
         globalThis.p = document.createElement('p');\n\
         p.setAttribute('class', 'target');\n\
         section.appendChild(p);",
    )
    .unwrap();
}

#[test]
fn element_query_selector_matches_descendant() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    build_fixture(&mut vm);
    assert_eq!(
        eval_str(&mut vm, "section.querySelector('span').tagName;"),
        "SPAN"
    );
    vm.unbind();
}

#[test]
fn element_query_selector_excludes_self_even_if_it_matches() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // The receiver itself has class 'target'; querySelector must still
    // skip it and look only at descendants.  Shallow subtree has no
    // match → returns null.
    vm.eval(
        "globalThis.div = document.createElement('div');\n\
         div.setAttribute('class', 'target');",
    )
    .unwrap();
    let v = vm.eval("div.querySelector('.target');").unwrap();
    assert!(matches!(v, JsValue::Null), "expected null, got {v:?}");
    vm.unbind();
}

#[test]
fn element_query_selector_null_when_no_match() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    build_fixture(&mut vm);
    let v = vm.eval("section.querySelector('article');").unwrap();
    assert!(matches!(v, JsValue::Null), "expected null, got {v:?}");
    vm.unbind();
}

#[test]
fn element_query_selector_all_empty_returns_zero_array() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    build_fixture(&mut vm);
    assert_eq!(
        eval_num(&mut vm, "section.querySelectorAll('article').length;"),
        0.0
    );
    vm.unbind();
}

#[test]
fn element_query_selector_all_collects_all() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    build_fixture(&mut vm);
    // .target matches div + p → 2 descendants of section.
    assert_eq!(
        eval_num(&mut vm, "section.querySelectorAll('.target').length;"),
        2.0
    );
    vm.unbind();
}

#[test]
fn element_query_selector_all_invalid_throws_dom_exception_syntax_error() {
    // Like `document.querySelectorAll`, the element-scoped variant
    // bypasses `invoke_dom_api` and uses
    // `dom_bridge::query_selector_all_snapshot` which maps
    // `DomApiError -> VmError` directly.  Pin the SyntaxError /
    // DOMException mapping at the JS layer for both invalid syntax
    // and shadow-pseudo rejection.
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.d = document.createElement('div');")
        .unwrap();

    let result = vm.eval(
        "try { d.querySelectorAll('>>>'); 'no-throw'; } \
         catch (e) { (e instanceof DOMException) + ':' + e.name; }",
    );
    let JsValue::String(sid) = result.unwrap() else {
        panic!()
    };
    assert_eq!(vm.get_string(sid), "true:SyntaxError");

    let result = vm.eval(
        "try { d.querySelectorAll(':host'); 'no-throw'; } \
         catch (e) { (e instanceof DOMException) + ':' + e.name; }",
    );
    let JsValue::String(sid) = result.unwrap() else {
        panic!()
    };
    assert_eq!(vm.get_string(sid), "true:SyntaxError");
    vm.unbind();
}

#[test]
fn element_query_selector_invalid_selector_throws() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.d = document.createElement('div');")
        .unwrap();
    let threw = vm
        .eval(
            "var err = null;\n\
             try { d.querySelector('!!!invalid'); } catch (e) { err = e; }\n\
             err !== null;",
        )
        .unwrap();
    assert!(matches!(threw, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn element_query_selector_relative_combinator_syntax() {
    // Regression: the relative `>` combinator at the start of a
    // selector has no `:scope` to attach to (we don't support
    // `:scope` rooting yet, PR5a).  `parse_dom_selector`
    // (engine-independent layer) must reject this at parse time
    // with `DOMException("SyntaxError")` per WHATWG DOM §4.7 — the
    // assertion below pins that exact outcome.  Will need to be
    // revisited alongside `:scope` (PR5a) — at which point the
    // expected outcome may shift to a successful parse with zero
    // matches.
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    build_fixture(&mut vm);
    // The relative `>` combinator is invalid without a `:scope`
    // prefix.  `parse_dom_selector` (engine-independent layer)
    // rejects it at parse time and throws `DOMException("SyntaxError")`
    // per WHATWG DOM §4.7.  Pinning the throw — `Ok(JsValue::Null)`
    // and any other error kind are regressions of either the
    // selector parser (silently parsing what it should reject) or
    // the error taxonomy (R8 of #11-arch-hoist-a migrated this path
    // off `VmError::syntax_error`).
    let result = vm.eval("section.querySelector('> .target');");
    let syntax_err_name = vm.inner.well_known.dom_exc_syntax_error;
    match result {
        Err(e)
            if matches!(
                e.kind,
                super::super::value::VmErrorKind::DomException { name } if name == syntax_err_name
            ) => {}
        Ok(other) => {
            panic!("expected DOMException(\"SyntaxError\"), got Ok({other:?})");
        }
        Err(e) => {
            panic!("expected DOMException(\"SyntaxError\"), got {e:?}");
        }
    }
    vm.unbind();
}

#[test]
fn pseudo_class_admission_through_script() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    build_fixture(&mut vm);
    vm.eval("span.setAttribute('class', 'probe'); document.appendChild(section);")
        .unwrap();
    for selector in [
        "span:first-child, :x-unknown",
        "span:first-child:not(:x-unknown)",
        ":x-unknown, span:first-child",
        "span.probe:x-unknown",
        "span:first-child, span:nth-child(1 of .probe, :x-unknown)",
        "span:nth-last-child(1 of :x-unknown, .probe), span",
        "span.probe:nth-child(2 of .probe,)",
        "span:not(:nth-last-child(1 of ::after))",
        "span, :not(:host)",
        "span:nth-child(1 of .probe, :host)",
        "span:nth-last-child(1 of :not(:host(.x)))",
        "span:nth-child(1 of .probe, :nth-child(2 of :host))",
        "span:only-of-type, :x-unknown",
        "span:only-of-type:not(:x-unknown)",
        "span:first-child, span:nth-of-type(2 of .x)",
        "span:nth-last-of-type(n+), span:first-child",
        "span.probe:nth-of-type(1 extra)",
        "span:not(:nth-last-of-type(2 of span))",
        "span:nth-of-type(1), :x-unknown",
        "span:nth-last-of-type(1):not(:x-unknown)",
    ] {
        for method in [
            "span.matches",
            "span.closest",
            "document.querySelector",
            "document.querySelectorAll",
            "span.querySelector",
            "span.querySelectorAll",
        ] {
            let script = format!(
                "(() => {{
                try {{ return String({method}('{selector}')); }}
                catch (e) {{ return e instanceof DOMException ? e.name : 'wrong exception'; }}
            }})()"
            );
            let actual = eval_str(&mut vm, &script);
            assert_eq!(actual, "SyntaxError", "{method}({selector})");
        }
    }
    for (selector, matches) in [
        ("span:first-child", true),
        ("span:nth-child(1)", true),
        ("span:nth-last-child(odd of .probe)", true),
        ("span:nth-child(2 of .probe)", false),
        ("span:nth-last-child(1 of .other)", false),
        ("span:only-of-type", true),
        ("span:nth-of-type(odd)", true),
        ("span:nth-last-of-type(1)", true),
        ("span:nth-of-type(2)", false),
        ("span:nth-last-of-type(-n)", false),
        ("span:only-of-type:not(.absent)", true),
        ("span:first-child:not(.absent)", true),
        ("span:first-child:not(.probe)", false),
    ] {
        let script = format!(
            "(() => {{
            const s = '{selector}';
            const expected = {matches} ? span : null;
            const list = document.querySelectorAll(s);
            return String(span.matches(s) === {matches} && span.closest(s) === expected &&
                document.querySelector(s) === expected &&
                list.length === ({matches} ? 1 : 0) && (!{matches} || list[0] === span));
        }})()"
        );
        assert_eq!(eval_str(&mut vm, &script), "true", "{selector}");
    }
    vm.unbind();
}

#[test]
fn selector_is_and_selector_where_admission_through_script() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    build_fixture(&mut vm);
    vm.eval("span.setAttribute('class','hit'); document.appendChild(section);")
        .unwrap();
    for selector in [
        ":is(.hit,:host)",
        ":where(.hit,:host)",
        ":where(:host,.hit)",
        ":where(:is(.hit,:host))",
        ":is(:where(:host),.hit)",
        ":not(:where(:host))",
        ":nth-child(1 of :where(.hit,:host))",
        ":where(:nth-child(1 of :host))",
        ":where(.hit),:unknown",
        ":where(.hit,:unknown(]))",
        ":is(:host,.hit)",
        ":not(:is(:host))",
        ":nth-child(1 of :is(.hit,:host))",
        ":is(:nth-child(1 of :host))",
        ":is(.hit),:unknown",
        ":is(.hit,:unknown(]))",
    ] {
        for method in [
            "span.matches",
            "span.closest",
            "document.querySelector",
            "document.querySelectorAll",
            "span.querySelector",
            "span.querySelectorAll",
        ] {
            let script = format!("(() => {{ try {{ {method}('{selector}'); return 'accepted'; }} catch(e) {{ return e instanceof DOMException ? e.name : 'other'; }} }})()");
            assert_eq!(
                eval_str(&mut vm, &script),
                "SyntaxError",
                "{method}({selector})"
            );
        }
    }
    for (selector, hit) in [
        (":is(.hit,:unknown)", true),
        (":is()", false),
        (":is(.hit,::slotted(*))", true),
        (":is(::slotted(*))", false),
        (":is(.hit,:host junk())", true),
        (":is(.other,:where(.hit))", true),
        (":is(.other,:unknown(.hit))", false),
        (":where(.hit,:unknown)", true),
        (":where()", false),
        (":where(.hit,::slotted(*))", true),
        (":where(::slotted(*))", false),
        (":where(.hit,:host junk())", true),
        (":where(.target > .hit)", true),
        (":is(.target > .hit)", true),
    ] {
        let script = format!(
            "(() => {{
            const s = '{selector}';
            const expected = {hit} ? span : null;
            const list = document.querySelectorAll(s);
            return String(span.matches(s) === {hit} && span.closest(s) === expected &&
              document.querySelector(s) === expected && list.length === ({hit} ? 1 : 0)
              && (!{hit} || list[0] === span));
        }})()"
        );
        assert_eq!(eval_str(&mut vm, &script), "true", "{selector}");
    }
    assert_eq!(
        eval_str(&mut vm, "String(span.closest(':is(.target)') === div && span.closest(':where(.target)') === div)"),
        "true"
    );
    vm.unbind();
}
