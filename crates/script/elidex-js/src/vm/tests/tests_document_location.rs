//! `document.location` (HTML §7.2.4 "The Location interface"), Document's one
//! `[LegacyUnforgeable]` member.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::{NavigationType, SessionCore};

use super::super::test_helpers::{bind_vm, eval_str, with_bound_vm};
use super::super::value::JsValue;
use super::super::Vm;

/// Run `f` in a VM whose document is at `https://x.test/a` and completely loaded.
#[allow(unsafe_code)]
fn with_page(f: impl FnOnce(&mut Vm)) {
    with_bound_vm(
        |vm, session, dom, doc| {
            dom.mark_completely_loaded(doc);
            // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its guard
            // unbinds, and nothing touches them through a Rust reference meanwhile.
            unsafe { bind_vm(vm, session, dom, doc) };
        },
        |vm| {
            vm.inner
                .navigation
                .set_current_url(Some(url::Url::parse("https://x.test/a").unwrap()));
            f(vm);
        },
    );
}

fn check(vm: &mut Vm, source: &str) {
    assert_eq!(vm.eval(source).unwrap(), JsValue::Boolean(true), "{source}");
}

/// A clone and a `DOMParser` document: Documents without a browsing context.
const OTHER_DOCUMENTS: &str = "[document.cloneNode(true), \
     new DOMParser().parseFromString('<p></p>', 'text/html')]";

#[test]
fn getter_answers_the_window_location_only_for_the_bound_document() {
    with_page(|vm| {
        check(vm, "document.location === location");
        check(
            vm,
            &format!("{OTHER_DOCUMENTS}.every(d => d.location === null)"),
        );
    });
}

#[test]
fn a_document_that_is_no_longer_bound_has_no_location() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let first = dom.create_document_root();
    let second = dom.create_document_root();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, first);
    }
    vm.eval("globalThis.first = document;").unwrap();
    vm.unbind();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, second);
    }
    check(
        &mut vm,
        "first !== document && first.location === null && document.location === location",
    );
    vm.unbind();
}

#[test]
fn setter_forwards_to_href() {
    with_page(|vm| {
        vm.eval("document.location = 'b?q'").unwrap();
        let request = vm.inner.navigation.pending_navigation.take().unwrap();
        assert_eq!(request.url, "https://x.test/b?q");
        assert_eq!(request.nav_type, NavigationType::Push);
        // The property is still the accessor.
        check(vm, "document.location === location");
    });
}

#[test]
fn setter_throws_without_a_location() {
    with_page(|vm| {
        let caught = eval_str(
            vm,
            &format!(
                "{OTHER_DOCUMENTS}.map(d => {{
                     try {{ d.location = 'b'; return 'returned'; }} catch (e) {{ return e.name; }}
                 }}).join()"
            ),
        );
        assert_eq!(caught, "TypeError,TypeError");
        assert!(vm.inner.navigation.pending_navigation.is_none());
    });
}

/// The receiver is checked before the argument is converted.
#[test]
fn accessors_check_their_receiver() {
    with_page(|vm| {
        let caught = eval_str(
            vm,
            "var d = Object.getOwnPropertyDescriptor(document, 'location');
             var converted = 0;
             var url = { toString() { converted++; return 'b'; } };
             [undefined, null, {}, globalThis, location, document.createElement('p')]
                 .flatMap(r => [() => d.get.call(r), () => d.set.call(r, url)])
                 .map(f => { try { f(); return 'returned'; } catch (e) { return e.name; } })
                 .filter(name => name !== 'TypeError').length + '|' + converted",
        );
        assert_eq!(caught, "0|0");
        assert!(vm.inner.navigation.pending_navigation.is_none());
    });
}

#[test]
fn location_is_own_and_unforgeable_with_the_same_functions_on_each_document() {
    with_page(|vm| {
        check(
            vm,
            &format!(
                "var bound = Object.getOwnPropertyDescriptor(document, 'location');
                 bound.enumerable && !bound.configurable && !('location' in Object.getPrototypeOf(document))
                     && {OTHER_DOCUMENTS}.every(d => {{
                         var other = Object.getOwnPropertyDescriptor(d, 'location');
                         return other.get === bound.get && other.set === bound.set
                             && other.enumerable && !other.configurable;
                     }})"
            ),
        );
        let caught = eval_str(
            vm,
            "[() => { delete document.location; },
              () => { Object.defineProperty(document, 'location', { value: 1 }); }]
                 .map(f => { try { f(); return 'returned'; } catch (e) { return e.name; } }).join()",
        );
        assert_eq!(caught, "TypeError,TypeError");
        check(vm, "document.location === location");
    });
}

/// A wrapper made after a collection gets the functions the first one has.
#[test]
fn the_functions_survive_a_collection() {
    with_page(|vm| {
        vm.eval("globalThis.get = Object.getOwnPropertyDescriptor(document, 'location').get;")
            .unwrap();
        vm.inner.gc_enabled = true;
        vm.inner.collect_garbage();
        check(
            vm,
            "var clone = document.cloneNode();
             Object.getOwnPropertyDescriptor(clone, 'location').get === get
                 && clone.location === null",
        );
    });
}
