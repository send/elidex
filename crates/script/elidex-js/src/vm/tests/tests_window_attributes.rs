//! `origin`, `isSecureContext`, `crossOriginIsolated`, `originAgentCluster`,
//! `status`, `clientInformation` and the client window's geometry attributes of a
//! Window, and the `origin` and `crossOriginIsolated` of a worker.

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use elidex_ecs::EcsDom;
use elidex_plugin::SecurityOrigin;
use elidex_script_session::SessionCore;
use url::Url;

use super::super::test_helpers::bind_vm;
use super::super::Vm;
use super::assert_eval_string;
use super::tests_worker::{with_service_worker_vm, with_worker_vm, WORKER_URL};
use elidex_script_session::WindowGeometry;

/// Run `f` against a VM bound to one document whose URL is `url`.
fn with_window_at(url: &str, f: impl FnOnce(&mut Vm)) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    // SAFETY: `session` / `dom` outlive the binding, which ends below.
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.inner
        .navigation
        .set_current_url(Some(Url::parse(url).unwrap()));
    f(&mut vm);
    vm.unbind();
}

fn with_window(f: impl FnOnce(&mut Vm)) {
    with_window_at("https://example.com/", f);
}

/// Script helpers: `thrown` is what a call throws, `own(name)` the descriptor on
/// the global object, `descriptor(name)` that or the one on its prototype.
const HELPERS: &str = "'use strict';
    globalThis.thrown = (f) => {
        try { f(); return 'nothing'; } catch (e) { return e.name; }
    };
    globalThis.own = (name) => Object.getOwnPropertyDescriptor(globalThis, name);
    globalThis.descriptor = (name) =>
        own(name) || Object.getOwnPropertyDescriptor(Object.getPrototypeOf(globalThis), name);
";

/// `source` runs in a block, so that one page can run several.
fn check(vm: &mut Vm, source: &str, expected: &str) {
    assert_eval_string(vm, &format!("{HELPERS}{{ {source} }}"), expected);
}

const GEOMETRY_NAMES: [&str; 6] = [
    "screenX",
    "screenLeft",
    "screenY",
    "screenTop",
    "outerWidth",
    "outerHeight",
];

const GEOMETRY: &str = "[screenX, screenLeft, screenY, screenTop, outerWidth, outerHeight].join()";

/// CSSOM View: the client window's place and size in CSS px, zero without a
/// client window; `long`, and zero is positive zero. An unknown monitor
/// leaves the screen's size as it was.
#[test]
fn geometry_attributes_follow_the_host() {
    with_window(|vm| {
        check(vm, GEOMETRY, "0,0,0,0,0,0");
        vm.set_window_geometry(WindowGeometry {
            x: 10.7,
            y: -20.7,
            outer_width: 900.5,
            outer_height: 700.0,
            screen: Some((2560.0, 1440.0)),
        });
        check(vm, GEOMETRY, "10,10,-20,-20,900,700");
        check(vm, "[screen.width, screen.availHeight].join()", "2560,1440");
        vm.set_window_geometry(WindowGeometry {
            x: -0.4,
            y: -0.4,
            ..Default::default()
        });
        check(
            vm,
            "[screenX, screenY].map((v) => Object.is(v, 0)).join()",
            "true,true",
        );
        check(vm, "[screen.width, screen.height].join()", "2560,1440");
    });
}

/// `screenLeft` and `screenTop` share a value with `screenX` and `screenY`; each
/// getter names its own attribute for a wrong receiver.
#[test]
fn a_wrong_receiver_error_names_the_attribute_read() {
    with_window(|vm| {
        check(
            vm,
            "['screenX', 'screenLeft', 'screenY', 'screenTop', 'outerWidth', 'outerHeight']
                .filter((name) => {
                    const { get } = Object.getOwnPropertyDescriptor(window, name);
                    try { get.call({}); } catch (e) {
                        return !(e instanceof TypeError && e.message.includes(`'${name}'`));
                    }
                    return true;
                }).join()",
            "",
        );
    });
}

const VALUES: &str = "[origin, isSecureContext, crossOriginIsolated, originAgentCluster].join()";

/// HTML: `origin` serializes the settings object's origin, `crossOriginIsolated`
/// is false while the group's isolation mode is "none", and a document with a
/// tuple origin is not origin-keyed here.
#[test]
fn values_follow_the_document() {
    for (url, expected) in [
        (
            "https://example.com/a",
            "https://example.com,true,false,false",
        ),
        (
            "http://example.com/a",
            "http://example.com,false,false,false",
        ),
        (
            "https://example.com:8443/a",
            "https://example.com:8443,true,false,false",
        ),
    ] {
        with_window_at(url, |vm| check(vm, VALUES, expected));
    }
}

/// An opaque origin serializes to "null", and its agent cluster is always
/// origin-keyed.
#[test]
fn an_opaque_origin_is_null_and_origin_keyed() {
    with_window(|vm| {
        vm.host_data().unwrap().set_origin(SecurityOrigin::opaque());
        check(vm, "[origin, originAgentCluster].join()", "null,true");
    });
    with_window_at("data:text/html,x", |vm| {
        check(vm, "[origin, originAgentCluster].join()", "null,true");
    });
}

/// Enumerable configurable accessors: with a setter, own ones of the global
/// object (Web IDL §3.8); without one, on `Window.prototype` until
/// `#11-webidl-global-interface-members-own`.
#[test]
fn attributes_are_accessors() {
    with_window(|vm| {
        let mut names = vec![
            ("origin", true),
            ("isSecureContext", false),
            ("crossOriginIsolated", false),
            ("originAgentCluster", false),
        ];
        names.extend(GEOMETRY_NAMES.map(|name| (name, true)));
        if cfg!(feature = "compat-webapi") {
            names.extend([("status", true), ("clientInformation", true)]);
        }
        for (name, settable) in names {
            let source = format!(
                "const d = descriptor('{name}');
                 [own('{name}') !== undefined, d.enumerable, d.configurable, d.get.name,
                  d.set === undefined ? 'none' : d.set.name + ' ' + d.set.length].join()"
            );
            let setter = if settable {
                format!("set {name} 1")
            } else {
                "none".to_string()
            };
            check(
                vm,
                &source,
                &format!("{settable},true,true,get {name},{setter}"),
            );
        }
    });
}

/// The setters of `name` and `location` take one argument too.
#[test]
fn own_setters_have_length_one() {
    with_window(|vm| {
        check(
            vm,
            "[own('name').set.length, own('location').set.length].join()",
            "1,1",
        );
    });
}

/// Web IDL §3.7.6: a null or undefined receiver is the global object, another
/// non-Window is a TypeError.
#[test]
fn accessors_check_the_receiver() {
    with_window(|vm| {
        let mut names = vec![
            "origin",
            "isSecureContext",
            "crossOriginIsolated",
            "originAgentCluster",
        ];
        names.extend(GEOMETRY_NAMES);
        if cfg!(feature = "compat-webapi") {
            names.extend(["status", "clientInformation"]);
        }
        for name in names {
            let source = format!(
                "const d = descriptor('{name}');
                 const out = [thrown(() => d.get.call({{}})), thrown(() => d.get.call(undefined)),
                     thrown(() => d.get.call(null))];
                 if (d.set) {{
                     out.push(thrown(() => d.set.call({{}}, 'x')));
                 }}
                 out.join()"
            );
            let settable = matches!(name, "origin" | "status" | "clientInformation")
                || GEOMETRY_NAMES.contains(&name);
            let expected = if settable {
                "TypeError,nothing,nothing,TypeError"
            } else {
                "TypeError,nothing,nothing"
            };
            check(vm, &source, expected);
        }
    });
}

/// `[Replaceable]`: the assigned value becomes an own data property, without a
/// conversion.
#[test]
fn replaceable_attributes_become_data_properties() {
    with_window(|vm| {
        let mut names = vec!["origin"];
        names.extend(GEOMETRY_NAMES);
        if cfg!(feature = "compat-webapi") {
            names.push("clientInformation");
        }
        for name in names {
            let source = format!(
                "{name} = 42;
                 const d = own('{name}');
                 [d.value === 42, d.writable, d.enumerable, d.configurable].join()"
            );
            check(vm, &source, "true,true,true,true");
        }
    });
}

/// A global `var` of the same name assigns through the setter: the property that
/// `[Replaceable]` makes is configurable, one that `var` makes is not.
#[test]
fn a_var_declaration_reaches_the_setter() {
    with_window(|vm| {
        check(
            vm,
            "var origin = 5; [origin === 5, own('origin').configurable].join()",
            "true,true",
        );
        check(
            vm,
            "var outerWidth = 5; [outerWidth === 5, own('outerWidth').configurable].join()",
            "true,true",
        );
        #[cfg(feature = "compat-webapi")]
        check(vm, "var status = 1; String(status === '1')", "true");
    });
}

/// A script that declares a read-only attribute's name goes on.
#[test]
fn a_var_of_a_read_only_attribute_does_not_throw() {
    with_window(|vm| {
        for name in [
            "isSecureContext",
            "crossOriginIsolated",
            "originAgentCluster",
        ] {
            vm.eval(&format!("var {name} = 1; globalThis.after = '{name}';"))
                .unwrap();
            assert_eval_string(vm, "after", name);
        }
    });
}

/// A read-only attribute refuses a strict write.
#[test]
fn read_only_attributes_refuse_writes() {
    with_window(|vm| {
        check(
            vm,
            "[thrown(() => { isSecureContext = 1; }),
              thrown(() => { crossOriginIsolated = 1; }),
              thrown(() => { originAgentCluster = 1; })].join()",
            "TypeError,TypeError,TypeError",
        );
    });
}

/// The accessors are configurable, so a function or a lexical declaration takes
/// the name.
#[test]
fn other_declarations_take_the_name() {
    let mut names = vec!["origin"];
    if cfg!(feature = "compat-webapi") {
        names.extend(["status", "clientInformation"]);
    }
    for name in names {
        with_window(|vm| {
            vm.eval(&format!("function {name}() {{ return 'declared'; }}"))
                .unwrap();
            assert_eval_string(vm, &format!("{name}()"), "declared");
        });
        with_window(|vm| {
            vm.eval(&format!("let {name} = 'lexical';")).unwrap();
            assert_eval_string(vm, name, "lexical");
        });
    }
}

/// A setter called without a receiver writes to the global object.
#[test]
fn setters_take_the_global_object_for_no_receiver() {
    with_window(|vm| {
        check(vm, "own('origin').set.call(undefined, 'x'); origin", "x");
        #[cfg(feature = "compat-webapi")]
        check(vm, "own('status').set.call(null, 'y'); status", "y");
    });
}

/// `status` keeps the last string set, converted by ToString.
#[cfg(feature = "compat-webapi")]
#[test]
fn status_keeps_the_last_string() {
    with_window(|vm| {
        check(
            vm,
            "const out = [status === ''];
             status = 'a';
             out.push(status, thrown(() => { status = Symbol(); }), status);
             status = null;
             out.push(status, typeof status);
             out.join()",
            "true,a,TypeError,a,null,string",
        );
    });
}

/// `clientInformation` answers the Navigator object, whatever `navigator` is.
#[cfg(feature = "compat-webapi")]
#[test]
fn client_information_is_the_navigator_object() {
    with_window(|vm| {
        check(
            vm,
            "navigator.marker = 7;
             const same = clientInformation === navigator;
             delete globalThis.navigator;
             String(same && typeof navigator === 'undefined')",
            "true",
        );
        vm.inner.collect_garbage();
        check(
            vm,
            "const filler = [];
             for (let i = 0; i < 1000; i++) filler.push({ i });
             String(clientInformation.marker === 7)",
            "true",
        );
    });
}

/// A `data:` worker's origin is opaque; any other has its creator's (HTML, set
/// up a worker environment settings object) or its registering client's (Service
/// Workers, Setup ServiceWorkerGlobalScope), which its script URL shares.
#[test]
fn worker_values() {
    let source = "[self.origin, self.crossOriginIsolated].join()";
    for (url, expected) in [
        (WORKER_URL, "https://example.com,false"),
        (
            "https://example.com:8443/w.js",
            "https://example.com:8443,false",
        ),
        ("data:text/plain,1", "null,false"),
    ] {
        with_worker_vm("", url, true, |vm| assert_eval_string(vm, source, expected));
    }
    with_service_worker_vm(|vm| {
        assert_eval_string(vm, source, "https://example.com,false");
    });
}
