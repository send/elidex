//! Window attributes that give way to an assigned value: the `[Replaceable]`
//! attributes (Web IDL §3.7.6, attribute setter) and `opener`
//! (WHATWG HTML `#dom-opener`).

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

/// The attributes declared `[Replaceable]` that this VM installs on
/// `Window.prototype`.
const REPLACEABLE: [&str; 13] = [
    "innerWidth",
    "innerHeight",
    "scrollX",
    "scrollY",
    "pageXOffset",
    "pageYOffset",
    "devicePixelRatio",
    "self",
    "parent",
    "frames",
    "length",
    "screen",
    "visualViewport",
];

/// [`REPLACEABLE`] and `opener`, whose setter stores a non-null value the same
/// way.
fn assignable() -> impl Iterator<Item = &'static str> {
    REPLACEABLE.into_iter().chain(["opener"])
}

/// Both forms of a script whose result could depend on strictness.
const DIRECTIVES: [&str; 2] = ["'use strict';", ""];

fn check_in(vm: &mut Vm, source: &str) {
    match vm.eval(source) {
        Ok(JsValue::String(id)) => {
            let failed = vm.get_string(id);
            assert_eq!(failed, "", "failed checks in: {source}");
        }
        other => panic!("expected a string from {source}, got {other:?}"),
    }
}

/// Run `body`, which reports each failed check with `check(label, ok)`.
fn script(directive: &str, body: &str) -> String {
    format!(
        "{directive}
         var failed = [];
         function check(label, ok) {{ if (!ok) failed.push(label); }}
         function throwsTypeError(f) {{
             try {{ f(); }} catch (e) {{ return e instanceof TypeError; }}
             return false;
         }}
         function own(name) {{ return Object.getOwnPropertyDescriptor(globalThis, name); }}
         function accessor(name) {{
             return Object.getOwnPropertyDescriptor(Object.getPrototypeOf(globalThis), name);
         }}
         {body}
         failed.join(', ');"
    )
}

fn check(directive: &str, body: &str) {
    check_in(&mut Vm::new(), &script(directive, body));
}

/// Run the script of `body` in a VM bound to a document.
fn check_bound(directive: &str, body: &str) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    check_in(&mut vm, &script(directive, body));
    vm.unbind();
}

#[test]
fn assignment_makes_an_own_data_property_until_deleted() {
    for directive in DIRECTIVES {
        for name in assignable() {
            check(
                directive,
                &format!(
                    "var before = globalThis['{name}'];
                     var v = {{}};
                     globalThis['{name}'] = v;
                     var d = own('{name}');
                     check('{name} is data', d !== undefined && d.value === v
                         && d.writable && d.enumerable && d.configurable);
                     check('{name} bare read', {name} === v);
                     check('{name} delete', delete globalThis['{name}']);
                     check('{name} accessor is back',
                         own('{name}') === undefined && {name} === before);"
                ),
            );
        }
    }
}

#[test]
fn one_write_site_reaches_the_setter_then_the_own_property() {
    for directive in DIRECTIVES {
        for name in assignable() {
            check(
                directive,
                &format!(
                    "var before = {name};
                     function write(v) {{ {name} = v; return {name}; }}
                     check('{name} first runs', write(1) === 1 && write(2) === 2 && write(3) === 3);
                     check('{name} own', own('{name}') !== undefined && own('{name}').value === 3);
                     delete globalThis['{name}'];
                     check('{name} back', {name} === before);
                     check('{name} after delete', write(4) === 4 && write(5) === 5);
                     check('{name} own again',
                         own('{name}') !== undefined && own('{name}').value === 5);"
                ),
            );
        }
    }
}

#[test]
fn a_reader_of_the_inherited_accessor_sees_the_replacement() {
    for directive in DIRECTIVES {
        for name in assignable() {
            check(
                directive,
                &format!(
                    "function read() {{ return {name}; }}
                     var before = read();
                     check('{name} cached', read() === before && read() === before);
                     var v = {{}};
                     {name} = v;
                     check('{name} replaced', read() === v && read() === v);
                     delete globalThis['{name}'];
                     check('{name} restored', read() === before);"
                ),
            );
        }
    }
}

#[test]
fn global_declarations_make_their_own_bindings() {
    // ECMA-262 §16.1.7: a declaration makes an own property of the global
    // object and calls no inherited setter.
    for directive in DIRECTIVES {
        check(
            directive,
            "var length = 0;
             var parent = 1;
             var screen;
             function self() {}
             check('length', length === 0 && own('length').value === 0);
             check('parent', parent === 1 && own('parent').value === 1);
             check('screen', screen === undefined && own('screen') !== undefined
                 && own('screen').value === undefined);
             check('self', typeof self === 'function' && own('self').value === self);",
        );
    }
}

#[test]
fn the_value_is_not_converted() {
    for directive in DIRECTIVES {
        check(
            directive,
            "innerWidth = 'x';
             check('string', innerWidth === 'x');
             var o = {};
             scrollX = o;
             check('object', scrollX === o);
             devicePixelRatio = undefined;
             check('undefined', devicePixelRatio === undefined
                 && own('devicePixelRatio') !== undefined);
             length = null;
             check('null', length === null);",
        );
    }
}

#[test]
fn the_setter_checks_its_receiver() {
    for directive in DIRECTIVES {
        for name in assignable() {
            check_bound(
                directive,
                &format!(
                    "var set = accessor('{name}').set;
                     var target = {{}};
                     var element = document.createElement('div');
                     check('{name} object', throwsTypeError(function () {{ set.call(target, 1); }}));
                     check('{name} primitive', throwsTypeError(function () {{ set.call(5, 1); }}));
                     check('{name} element', throwsTypeError(function () {{ set.call(element, 1); }}));
                     check('{name} untouched', own('{name}') === undefined
                         && Object.getOwnPropertyDescriptor(target, '{name}') === undefined
                         && Object.getOwnPropertyDescriptor(element, '{name}') === undefined);
                     check('{name} undefined returns', set.call(undefined, 1) === undefined);
                     check('{name} undefined', own('{name}') !== undefined && own('{name}').value === 1);
                     delete globalThis['{name}'];
                     set.call(null, 2);
                     check('{name} null', own('{name}') !== undefined && own('{name}').value === 2);"
                ),
            );
        }
    }
}

#[test]
fn a_non_extensible_global_refuses_the_new_property() {
    for directive in DIRECTIVES {
        for name in assignable() {
            check(
                directive,
                &format!(
                    "var before = {name};
                     Object.preventExtensions(globalThis);
                     check('{name} throws', throwsTypeError(function () {{ {name} = 1; }}));
                     check('{name} unchanged', own('{name}') === undefined && {name} === before);"
                ),
            );
        }
        check(
            directive,
            "Object.preventExtensions(globalThis);
             opener = null;
             check('opener null', own('opener') === undefined && opener === null);",
        );
    }
}

#[test]
fn an_own_non_configurable_property_takes_the_write() {
    for directive in DIRECTIVES {
        for name in assignable() {
            check(
                directive,
                &format!(
                    "var set = accessor('{name}').set;
                     Object.defineProperty(globalThis, '{name}',
                         {{ value: 1, writable: true, configurable: false }});
                     {name} = 2;
                     check('{name} written', own('{name}').value === 2);
                     check('{name} setter throws',
                         throwsTypeError(function () {{ set.call(globalThis, 3); }}));
                     check('{name} kept', own('{name}').value === 2
                         && !own('{name}').configurable);"
                ),
            );
        }
    }
}

#[test]
fn opener_null_makes_no_property_and_other_values_do() {
    for directive in DIRECTIVES {
        check(
            directive,
            "opener = null;
             check('null', own('opener') === undefined && opener === null);
             opener = 5;
             var d = own('opener');
             check('five', d !== undefined && d.value === 5
                 && d.writable && d.enumerable && d.configurable);
             opener = null;
             check('null into own', own('opener') !== undefined && own('opener').value === null);
             delete globalThis.opener;
             opener = undefined;
             check('undefined', own('opener') !== undefined && opener === undefined);",
        );
    }
}

#[test]
fn attributes_without_a_setter_refuse_assignment() {
    check(
        "'use strict';",
        "['closed', 'frameElement'].forEach(function (name) {
             var before = globalThis[name];
             check(name + ' throws', throwsTypeError(function () { globalThis[name] = 1; }));
             check(name + ' unchanged', own(name) === undefined && globalThis[name] === before);
         });",
    );
}

#[cfg(feature = "compat-webapi")]
#[test]
fn storage_attributes_refuse_assignment() {
    check_bound(
        "'use strict';",
        "['localStorage', 'sessionStorage'].forEach(function (name) {
             var set = accessor(name).set;
             check(name + ' no setter', accessor(name).get !== undefined && set === undefined);
             check(name + ' throws', throwsTypeError(function () { globalThis[name] = 1; }));
             check(name + ' unchanged', own(name) === undefined);
         });",
    );
}

#[test]
fn accessor_descriptors() {
    for name in assignable() {
        check(
            "'use strict';",
            &format!(
                "var d = accessor('{name}');
                 check('{name} shape', d.enumerable && d.configurable
                     && typeof d.get === 'function' && typeof d.set === 'function');
                 check('{name} set name', d.set.name === 'set {name}');
                 check('{name} set length', d.set.length === 1);"
            ),
        );
    }
    check(
        "'use strict';",
        "['closed', 'frameElement'].forEach(function (name) {
             var d = accessor(name);
             check(name, typeof d.get === 'function' && d.set === undefined);
         });",
    );
}

#[test]
fn the_engine_reads_its_own_state_not_the_replaced_property() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    check_in(
        &mut vm,
        &script(
            "",
            "globalThis.screenBefore = screen;
             globalThis.viewportBefore = visualViewport;
             innerWidth = 1; scrollX = 9; parent = 1; self = 2; frames = 3; screen = 4;
             visualViewport = 5; devicePixelRatio = 7;
             check('width query', matchMedia('(min-width: 500px)').matches);
             check('resolution query', matchMedia('(resolution: 1dppx)').matches);
             scrollTo(3, 4);
             check('scrollTo', pageXOffset === 3 && pageYOffset === 4 && scrollX === 9);
             scrollTo({ top: 5 });
             check('scrollTo keeps x', pageXOffset === 3 && pageYOffset === 5);
             scrollBy(1, 1);
             check('scrollBy', pageXOffset === 4 && pageYOffset === 6);
             globalThis.sourceIsWindow = false;
             window.addEventListener('message', function (e) {
                 globalThis.sourceIsWindow = e.source === window;
             });
             window.postMessage(0, '*');",
        ),
    );
    check_in(
        &mut vm,
        &script(
            "",
            "check('message source', sourceIsWindow);
             ['innerWidth', 'scrollX', 'parent', 'self', 'frames', 'screen', 'visualViewport',
              'devicePixelRatio'].forEach(function (name) {
                 check(name + ' delete', delete globalThis[name]);
             });
             check('innerWidth', innerWidth === 1024);
             check('scrollX', scrollX === 4);
             check('devicePixelRatio', devicePixelRatio === 1);
             check('windows', parent === window && self === window && frames === window);
             check('screen', screen === screenBefore);
             check('visualViewport', visualViewport === viewportBefore);",
        ),
    );
    vm.unbind();
}
