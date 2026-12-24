//! The component setters of `Location`, and its members as `[LegacyUnforgeable]`
//! (HTML §7.2.4 "The Location interface").

#![cfg(feature = "engine")]

use elidex_script_session::NavigationType;

use super::super::test_helpers::{bind_vm, with_bound_vm};
use super::super::value::JsValue;
use super::super::Vm;

/// Run `f` in a VM whose document is at `url` and completely loaded.
#[allow(unsafe_code)]
fn with_document_at(url: &str, f: impl FnOnce(&mut Vm)) {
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
                .set_current_url(Some(url::Url::parse(url).unwrap()));
            f(vm);
        },
    );
}

fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?}"),
    }
}

/// The URL that `script` requests to navigate to, always with `Push`.
fn requested(url: &str, script: &str) -> Option<String> {
    let mut requested = None;
    with_document_at(url, |vm| {
        vm.eval(script).unwrap();
        // The request does not change the current URL.
        assert_eq!(eval_string(vm, "location.href"), url, "{script}");
        requested = vm.inner.navigation.pending_navigation.take();
    });
    requested.map(|request| {
        assert_eq!(request.nav_type, NavigationType::Push, "{script}");
        request.url
    })
}

const PAGE: &str = "https://x.test:81/a?q#f";

#[test]
fn setters_request_a_navigation() {
    for (script, expected) in [
        ("location.protocol = 'http'", "http://x.test:81/a?q#f"),
        ("location.host = 'y.test:82'", "https://y.test:82/a?q#f"),
        ("location.hostname = 'y.test'", "https://y.test:81/a?q#f"),
        ("location.port = 82", "https://x.test:82/a?q#f"),
        ("location.port = ''", "https://x.test/a?q#f"),
        ("location.pathname = 'b'", "https://x.test:81/b?q#f"),
        ("location.search = '?r'", "https://x.test:81/a?r#f"),
        ("location.search = ''", "https://x.test:81/a#f"),
        ("location.hash = '#g'", "https://x.test:81/a?q#g"),
        ("location.hash = ''", "https://x.test:81/a?q#"),
        // A value that does not parse navigates to the current URL.
        ("location.protocol = 'foo'", PAGE),
        ("location.host = ''", PAGE),
        ("location.hostname = 'a b'", PAGE),
        ("location.port = 'no'", PAGE),
    ] {
        assert_eq!(
            requested(PAGE, script).as_deref(),
            Some(expected),
            "{script}"
        );
    }
}

#[test]
fn setters_that_do_nothing() {
    for (url, script) in [
        (PAGE, "location.hash = 'f'"),
        (PAGE, "location.hash = '#f'"),
        ("https://x.test/", "location.hash = ''"),
        ("https://x.test/", "location.hash = '#'"),
        (PAGE, "location.protocol = 'ftp'"),
        ("about:blank", "location.protocol = 'https'"),
        ("about:blank", "location.host = 'x.test'"),
        ("about:blank", "location.hostname = 'x.test'"),
        ("about:blank", "location.port = '80'"),
        ("about:blank", "location.pathname = 'a'"),
        ("file://h/a", "location.port = '80'"),
    ] {
        assert_eq!(requested(url, script), None, "{url} {script}");
    }
}

#[test]
fn protocol_setter_throws_for_an_invalid_scheme() {
    with_document_at(PAGE, |vm| {
        for value in ["", "a b", "1a"] {
            let thrown = eval_string(
                vm,
                &format!(
                    "(() => {{ try {{ location.protocol = '{value}'; return 'none'; }} \
                     catch (e) {{ return e.name + ' ' + (e instanceof DOMException); }} }})()"
                ),
            );
            assert_eq!(thrown, "SyntaxError true", "{value}");
        }
        assert!(vm.inner.navigation.pending_navigation.is_none());
    });
}

/// The argument is converted before anything else, also where the setter then does
/// nothing.
#[test]
fn setters_convert_their_argument() {
    with_document_at("about:blank", |vm| {
        for name in [
            "protocol", "host", "hostname", "port", "pathname", "search", "hash",
        ] {
            let thrown = eval_string(
                vm,
                &format!(
                    "(() => {{ try {{ location.{name} = {{ toString() {{ throw 'x'; }} }}; \
                     return 'none'; }} catch (e) {{ return e; }} }})()"
                ),
            );
            assert_eq!(thrown, "x", "{name}");
        }
        assert!(vm.inner.navigation.pending_navigation.is_none());
    });
}

/// HTML §7.2.4 *Location-object navigate* step 3.
#[test]
#[allow(unsafe_code)]
fn setters_replace_while_the_document_loads() {
    let mut request = None;
    with_bound_vm(
        |vm, session, dom, doc| {
            // SAFETY: as in `with_document_at`.
            unsafe { bind_vm(vm, session, dom, doc) };
        },
        |vm| {
            vm.eval("location.hash = 'x'").unwrap();
            request = vm.inner.navigation.pending_navigation.take();
        },
    );
    assert_eq!(request.unwrap().nav_type, NavigationType::Replace);
}

/// The missing `C` is not the value of the specification: `[[GetOwnProperty]]` (HTML
/// §7.2.4.5) step 1.2 answers `configurable: true` for the members that the object is
/// created with. That is `#11-location-exotic-internal-methods`.
#[test]
fn members_are_own_and_unforgeable() {
    let mut vm = Vm::new();
    let members = eval_string(
        &mut vm,
        "Object.getOwnPropertyNames(location).map(name => { \
           const d = Object.getOwnPropertyDescriptor(location, name); \
           return name + ':' + (d.get ? 'g' : '') + (d.set ? 's' : '') + \
             (d.writable ? 'W' : '') + (d.enumerable ? 'E' : '') + \
             (d.configurable ? 'C' : ''); }).sort().join(' ')",
    );
    assert_eq!(
        members,
        "assign:E hash:gsE host:gsE hostname:gsE href:gsE origin:gE pathname:gsE port:gsE \
         protocol:gsE reload:E replace:E search:gsE toString:E valueOf:"
    );
}

/// The current behaviour. The internal methods of HTML §7.2.4 are not implemented
/// (`#11-location-exotic-internal-methods`).
#[test]
fn members_cannot_be_replaced_or_deleted() {
    let mut vm = Vm::new();
    for name in ["href", "origin", "hash", "assign", "reload", "toString"] {
        let results = eval_string(
            &mut vm,
            &format!(
                "(() => {{ \
                   const before = Object.getOwnPropertyDescriptor(location, '{name}'); \
                   const attempt = f => {{ try {{ f(); return 'ok'; }} \
                     catch (e) {{ return e.name; }} }}; \
                   const results = [ \
                     attempt(() => {{ delete location.{name}; }}), \
                     attempt(() => Object.defineProperty(location, '{name}', {{ value: 1 }})), \
                   ]; \
                   const after = Object.getOwnPropertyDescriptor(location, '{name}'); \
                   results.push(before.get === after.get && before.value === after.value); \
                   return results.join(' '); \
                 }})()"
            ),
        );
        assert_eq!(results, "TypeError TypeError true", "{name}");
    }
    assert_eq!(
        eval_string(
            &mut vm,
            "(() => { try { location.assign = 1; return 'ok'; } catch (e) { return e.name; } })()"
        ),
        "TypeError"
    );
}

/// The setters are reachable only from the Location object.
#[test]
fn setters_survive_a_collection() {
    with_document_at(PAGE, |vm| {
        vm.inner.collect_garbage();
        vm.eval("location.hash = 'g'").unwrap();
        let request = vm.inner.navigation.pending_navigation.take().unwrap();
        assert_eq!(request.url, "https://x.test:81/a?q#g");
    });
}

/// The `origin` getter returns the serialization of the URL's origin (HTML §7.1.1),
/// whose host is ASCII. The origin of a `blob:` URL is the one of its inner URL.
#[test]
fn origin_is_the_serialization_of_the_urls_origin() {
    for (url, expected) in [
        (
            "https://xn--mnchen-3ya.test:81/a",
            "https://xn--mnchen-3ya.test:81",
        ),
        ("blob:https://x.test/id", "https://x.test"),
        ("about:blank", "null"),
    ] {
        with_document_at(url, |vm| {
            assert_eq!(eval_string(vm, "location.origin"), expected);
            assert_eq!(eval_string(vm, "new URL(location.href).origin"), expected);
        });
    }
}

/// *Create a `Location` object* steps 2–4: later changes to `Object.prototype` do
/// not change what the object converts to.
#[test]
fn conversion_to_a_primitive_gives_the_url() {
    with_document_at(PAGE, |vm| {
        let results = eval_string(
            vm,
            "(() => { \
               const same = location.valueOf === Object.prototype.valueOf; \
               const d = Object.getOwnPropertyDescriptor(location, Symbol.toPrimitive); \
               const own = d.value === undefined && !d.writable && !d.enumerable && !d.configurable; \
               Object.prototype.valueOf = () => 'other'; \
               Object.prototype[Symbol.toPrimitive] = () => 'other'; \
               return [same, own, location + '', `${location}`].join(' '); \
             })()",
        );
        assert_eq!(results, format!("true true {PAGE} {PAGE}"));
    });
}

/// Web IDL §3.7.6 and §3.7.7: another receiver throws before the argument is
/// converted, and nothing navigates.
#[test]
fn members_check_their_receiver() {
    with_document_at(PAGE, |vm| {
        let results = eval_string(
            vm,
            "(() => { \
               let converted = 0; \
               const arg = { toString() { converted++; return 'http'; } }; \
               const wrong = []; \
               const attempt = (name, f, receiver) => { \
                 try { f.call(receiver, arg); wrong.push(name); } \
                 catch (e) { if (e.name !== 'TypeError') { wrong.push(name + e.name); } } }; \
               let members = 0; \
               for (const name of Object.getOwnPropertyNames(location)) { \
                 if (name === 'valueOf') { continue; } \
                 const d = Object.getOwnPropertyDescriptor(location, name); \
                 for (const f of [d.value, d.get, d.set]) { \
                   if (!f) { continue; } \
                   members++; \
                   for (const receiver of [{}, Object.create(location), undefined, null, 1]) { \
                     attempt(name, f, receiver); } } } \
               attempt('inherited', () => { Object.create(location).hash = 'x'; }); \
               return [members, converted, wrong.join()].join(' '); \
             })()",
        );
        // 9 getters, 8 setters and 4 methods.
        assert_eq!(results, "21 0 ");
        assert!(vm.inner.navigation.pending_navigation.is_none());
    });
}
