//! The global object's own properties are the only place for global values:
//! where each name is, its attributes, and what identifiers do with them.

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use elidex_ecs::EcsDom;
use elidex_net::CredentialsMode;
use elidex_plugin::WebApiSpecLevel;
use elidex_script_session::{
    event_handler_attr_spec_level, HandlerScope, SessionCore, EVENT_HANDLER_ATTRS,
};
use url::Url;

use super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, VmError};
use super::super::Vm;
use super::tests_worker::{bind_worker_vm, with_worker_vm, WORKER_URL};
use super::{assert_eval_string, eval_string};

/// Script helpers. `attrs` is the attributes of an own property (`WEC`, `-` for
/// a false one, `aEC` for an accessor); `thrown` is what a call throws.
const HELPERS: &str = "'use strict';
    globalThis.attrs = (object, name) => {
        const d = Object.getOwnPropertyDescriptor(object, name);
        if (d === undefined) return 'absent';
        return ('value' in d ? (d.writable ? 'W' : '-') : 'a')
            + (d.enumerable ? 'E' : '-') + (d.configurable ? 'C' : '-');
    };
    globalThis.thrown = (f) => {
        try { f(); return 'nothing'; } catch (e) { return e.name; }
    };
";

const OPERATIONS: &str = "['queueMicrotask', 'setTimeout', 'setInterval', 'clearTimeout',
    'clearInterval', 'structuredClone', 'fetch']";

/// [`HELPERS`] without the directive, so that the source after them is not
/// strict either.
#[cfg(feature = "compat-webapi")]
fn helpers_not_strict() -> &'static str {
    HELPERS.strip_prefix("'use strict';").expect("a directive")
}

fn check(source: &str, expected: &str) {
    assert_eq!(eval_string(&format!("{HELPERS}{source}")), expected);
}

pub(super) fn with_service_worker_vm<R>(f: impl FnOnce(&mut Vm) -> R) -> R {
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new_service_worker(
        Url::parse("https://example.com/").unwrap(),
        Url::parse("https://example.com/sw.js").unwrap(),
        true,
        CredentialsMode::SameOrigin,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    // SAFETY: `session` and `dom` outlive `vm`, which is dropped first.
    unsafe { bind_worker_vm(&mut vm, &mut session, &mut dom, doc) };
    let result = f(&mut vm);
    drop(vm);
    result
}

/// Check `source` in a dedicated worker and in a service worker.
fn check_workers(source: &str, dedicated: &str, service: &str) {
    let source = format!("{HELPERS}{source}");
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert_eval_string(vm, &source, dedicated);
    });
    with_service_worker_vm(|vm| assert_eval_string(vm, &source, service));
}

// ── Places and attributes ─────────────────────────────────

/// ECMA-262 §19.1: `undefined`, `NaN` and `Infinity` are { ¬W, ¬E, ¬C },
/// `globalThis` is { W, ¬E, C }.
#[test]
fn value_properties_have_their_attributes() {
    check(
        "['undefined', 'NaN', 'Infinity', 'globalThis'].map((n) => attrs(globalThis, n)).join()",
        "---,---,---,W-C",
    );
}

/// ECMA-262 §18 (functions, constructors, namespaces) and Web IDL §3.8, define
/// the global property references (interface objects 3.1.3, callback interface
/// objects 4.3, namespace objects 5).
#[test]
fn constructors_and_namespaces_are_not_enumerable() {
    check(
        "['Array', 'Math', 'parseInt', 'Event', 'NodeFilter', 'console']
            .map((n) => attrs(globalThis, n)).join()",
        "W-C,W-C,W-C,W-C,W-C,W-C",
    );
}

/// Operations are enumerable (Web IDL §3.7.7, 1.4), builtins are not
/// (ECMA-262 §18).
#[test]
fn enumeration_lists_operations_and_no_builtin() {
    check(
        &format!(
            "const operations = {OPERATIONS};
             const hidden = ['Array', 'Math', 'parseInt', 'Event', 'NodeFilter', 'console',
                 'undefined'];
             const walked = [];
             for (const name in globalThis) walked.push(name);
             [Object.keys(globalThis), walked].map((names) =>
                 operations.filter((n) => !names.includes(n)).join()
                 + '/' + hidden.filter((n) => names.includes(n)).join()).join(' ')"
        ),
        "/ /",
    );
}

/// Every own property of `object` as `name attributes`, sorted.
fn own_properties(vm: &Vm, object: ObjectId) -> Vec<String> {
    let mut out: Vec<String> = vm
        .inner
        .get_object(object)
        .storage
        .iter_keys(&vm.inner.shapes)
        .map(|(key, attrs)| {
            let name = match key {
                PropertyKey::String(name) => vm.inner.strings.get_utf8(name),
                PropertyKey::Symbol(symbol) => format!("{symbol:?}"),
            };
            let flag = |on, letter| if on { letter } else { '-' };
            let writable = if attrs.is_accessor {
                'a'
            } else {
                flag(attrs.writable, 'W')
            };
            let enumerable = flag(attrs.enumerable, 'E');
            let configurable = flag(attrs.configurable, 'C');
            format!("{name} {writable}{enumerable}{configurable}")
        })
        .collect();
    out.sort();
    out
}

/// Compare the own properties of `object` with `groups` of names that share
/// attributes. A missing, extra or repeated name and a wrong attribute fail.
fn check_own_properties(vm: &Vm, object: ObjectId, groups: &[(&str, &[&str])]) {
    let mut expected: Vec<String> = groups
        .iter()
        .flat_map(|(attrs, lists)| {
            lists
                .iter()
                .flat_map(|names| names.split_whitespace())
                .map(move |name| format!("{name} {attrs}"))
        })
        .collect();
    expected.sort();
    let actual = own_properties(vm, object);
    let missing: Vec<_> = expected.iter().filter(|e| !actual.contains(e)).collect();
    let extra: Vec<_> = actual.iter().filter(|a| !expected.contains(a)).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "missing {missing:?}\nextra {extra:?}"
    );
    assert_eq!(expected, actual, "a name is listed twice");
}

/// ECMA-262 §19.1.
const VALUES: &str = "undefined NaN Infinity";

/// ECMA-262 §19.2 to §19.4.
const BUILTINS: &str =
    "Array ArrayBuffer BigInt BigInt64Array BigUint64Array Boolean DataView Date Error \
    AggregateError RangeError ReferenceError SyntaxError TypeError URIError Float32Array \
    Float64Array Int8Array Int16Array Int32Array Uint8Array Uint8ClampedArray Uint16Array \
    Uint32Array Map Set WeakMap WeakSet Number Object Function Promise RegExp String Symbol JSON Math \
    parseInt parseFloat isNaN isFinite encodeURI encodeURIComponent decodeURI \
    decodeURIComponent";

/// Operations of WindowOrWorkerGlobalScope (HTML §8.2, Fetch §5.6).
const SCOPE_OPERATIONS: &str = "queueMicrotask setTimeout setInterval clearTimeout clearInterval \
    structuredClone fetch";

/// Interfaces and namespaces every kind of global exposes, and is given.
const EVERY_SCOPE: &str =
    "AbortController AbortSignal CustomEvent Event CloseEvent ErrorEvent EventSource \
    ImageData MessageEvent OffscreenCanvas OffscreenCanvasRenderingContext2D \
    PromiseRejectionEvent Blob File FileList FileReader ByteLengthQueuingStrategy \
    CountQueuingStrategy ReadableStream ReadableStreamDefaultController \
    ReadableStreamDefaultReader CSS Cache CacheStorage Crypto CryptoKey SubtleCrypto \
    DOMException DOMRect DOMRectReadOnly DOMStringList FormData ProgressEvent Headers Request Response \
    IDBCursor IDBCursorWithValue IDBDatabase IDBFactory IDBIndex IDBKeyRange IDBObjectStore \
    IDBOpenDBRequest IDBRecord IDBRequest IDBTransaction IDBVersionChangeEvent TextDecoder TextEncoder \
    URL URLSearchParams WebSocket console WebAssembly";

/// Interfaces only a Window is given. All are `[Exposed=Window]` but `Worker`
/// and the `ServiceWorker` ones, which workers should have too.
const WINDOW_ONLY: &str =
    "CSSConditionRule CSSGroupingRule CSSMediaRule CSSRule CSSRuleList CSSStyleRule CSSSupportsRule MediaList \
    CustomElementRegistry DOMParser HTMLElement MediaQueryList MediaQueryListEvent Screen \
    SVGAnimatedString SVGElement SVGGraphicsElement SVGSVGElement SVGAElement SVGStyleElement SVGScriptElement MathMLElement \
    VisualViewport XMLSerializer Worker ServiceWorker ServiceWorkerContainer \
    ServiceWorkerRegistration";

/// `[Exposed=Window]` interfaces that a worker is given too, which is wrong:
/// `#11-worker-scope-exposes-window-only-interfaces`.
const WINDOW_ONLY_ALSO_IN_WORKERS: &str =
    "AnimationEvent BeforeUnloadEvent CanvasRenderingContext2D ClipboardEvent \
    CompositionEvent DataTransfer DataTransferItem DataTransferItemList DragEvent FocusEvent \
    FormDataEvent HashChangeEvent InputEvent IntersectionObserver KeyboardEvent MouseEvent \
    MutationObserver NodeFilter NodeIterator PageTransitionEvent PointerEvent PopStateEvent \
    Range ResizeObserver Selection StaticRange SubmitEvent ToggleEvent Touch TouchEvent \
    TouchList TransitionEvent TreeWalker UIEvent WheelEvent";

/// Interfaces of Service Workers §4 with `[Exposed=ServiceWorker]`.
const SERVICE_WORKER_ONLY: &str = "ExtendableEvent FetchEvent Clients Client";

/// Web Storage is there with its compat feature only.
const STORAGE: &str = if cfg!(feature = "compat-webapi") {
    "Storage StorageEvent"
} else {
    ""
};

/// Test-only probes of the install gate (`register_globals`).
const PROBE: &str = if cfg!(feature = "compat-webapi") {
    "__a1LegacyProbe"
} else {
    ""
};
const ACCESSOR_PROBE: &str = if cfg!(feature = "compat-webapi") {
    "__a1LegacyAccessorProbe"
} else {
    ""
};

/// `WorkerGlobalScope`'s event handler attributes, on the scope prototype.
const WORKER_SCOPE_HANDLERS: &str =
    "onerror onlanguagechange onoffline ononline onrejectionhandled onunhandledrejection";
/// The `[Global]` interfaces' own, on the global object.
const DEDICATED_HANDLERS: &str = "onmessage onmessageerror";
const SERVICE_HANDLERS: &str = "oninstall onactivate onfetch onmessage";

/// The Window's event handler attributes; the legacy ones and the test probe
/// only with `compat-webapi`.
fn window_handlers() -> String {
    let mut names: Vec<&str> = EVENT_HANDLER_ATTRS
        .iter()
        .filter(|(_, scope)| matches!(scope, HandlerScope::Global | HandlerScope::Window))
        .map(|(name, _)| *name)
        .filter(|name| {
            cfg!(feature = "compat-webapi")
                || event_handler_attr_spec_level(name) != WebApiSpecLevel::Legacy
        })
        .collect();
    if cfg!(feature = "compat-webapi") {
        names.push("__a1LegacyHandlerProbe");
    }
    names.join(" ")
}

#[test]
fn window_global_object_has_exactly_the_listed_properties() {
    let vm = Vm::new();
    check_own_properties(
        &vm,
        vm.inner.global_object,
        &[
            ("---", &[VALUES]),
            (
                "W-C",
                &[
                    "globalThis",
                    BUILTINS,
                    EVERY_SCOPE,
                    WINDOW_ONLY,
                    WINDOW_ONLY_ALSO_IN_WORKERS,
                    STORAGE,
                ],
            ),
            (
                "WEC",
                &[
                    SCOPE_OPERATIONS,
                    "performance indexedDB caches",
                    "history navigator",
                    PROBE,
                ],
            ),
            ("-EC", &["crypto customElements"]),
            ("aE-", &["window document location top"]),
            ("aEC", &[ACCESSOR_PROBE, "name", &window_handlers()]),
        ],
    );
}

fn worker_interfaces() -> [&'static str; 4] {
    [
        "globalThis",
        BUILTINS,
        EVERY_SCOPE,
        WINDOW_ONLY_ALSO_IN_WORKERS,
    ]
}

/// The members a worker shares through `WorkerGlobalScope`, on its prototype.
const WORKER_SHARED: &str = "performance indexedDB caches self location navigator isSecureContext";

#[test]
fn dedicated_worker_has_exactly_the_listed_properties() {
    let vm = Vm::new_worker(
        String::new(),
        Url::parse(WORKER_URL).unwrap(),
        true,
        CredentialsMode::SameOrigin,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    check_own_properties(
        &vm,
        vm.inner.global_object,
        &[
            ("---", &[VALUES]),
            ("W-C", &worker_interfaces()),
            ("WEC", &["name", PROBE]),
            ("aEC", &[ACCESSOR_PROBE, DEDICATED_HANDLERS]),
        ],
    );
    check_own_properties(
        &vm,
        vm.inner.worker_scope_prototype.unwrap(),
        &[
            ("WEC", &[SCOPE_OPERATIONS, WORKER_SHARED]),
            ("-EC", &["crypto"]),
            // Not changed here: `importScripts` should be enumerable, and
            // `postMessage` and `close` enumerable and on the global object
            // (`#11-webidl-global-interface-members-own`).
            ("W-C", &["importScripts postMessage close"]),
            ("aEC", &[WORKER_SCOPE_HANDLERS]),
        ],
    );
}

#[test]
fn service_worker_has_exactly_the_listed_properties() {
    let vm = Vm::new_service_worker(
        Url::parse("https://example.com/").unwrap(),
        Url::parse("https://example.com/sw.js").unwrap(),
        true,
        CredentialsMode::SameOrigin,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    let mut interfaces = worker_interfaces().to_vec();
    interfaces.push(SERVICE_WORKER_ONLY);
    check_own_properties(
        &vm,
        vm.inner.global_object,
        &[
            ("---", &[VALUES]),
            ("W-C", &interfaces),
            ("WEC", &["clients", PROBE]),
            ("aEC", &[ACCESSOR_PROBE, SERVICE_HANDLERS]),
        ],
    );
    check_own_properties(
        &vm,
        vm.inner.service_worker_scope_prototype.unwrap(),
        &[
            ("WEC", &[SCOPE_OPERATIONS, WORKER_SHARED]),
            ("-EC", &["crypto"]),
            // Not changed here, as for the dedicated worker; `skipWaiting`
            // belongs on the global object.
            ("W-C", &["importScripts skipWaiting"]),
        ],
    );
}

// ── Writing and deleting ──────────────────────────────────

/// SetMutableBinding (ECMA-262 §9.1.1.2.5) step 4 and PutValue (§6.2.5.6)
/// step 3.e: in strict code a write to a non-writable property throws.
#[test]
fn read_only_globals_refuse_writes() {
    check(
        "const original = fetch;
         const frozen = [
             thrown(() => { undefined = 1; }),
             thrown(() => { NaN = 1; }),
             thrown(() => { globalThis.Infinity = 1; }),
             undefined === void 0, NaN !== NaN, Infinity === 1 / 0,
         ];
         Object.defineProperty(globalThis, 'fetch', {writable: false});
         frozen.push(fetch === original, thrown(() => { fetch = 1; }), fetch === original);
         frozen.join()",
        "TypeError,TypeError,TypeError,true,true,true,true,TypeError,true",
    );
}

/// The twin without the directive: the plain `=` is silent; a property write
/// keeps the error.
#[cfg(feature = "compat-webapi")]
#[test]
fn read_only_globals_take_a_plain_write_in_silence_without_the_directive() {
    let source = "const original = fetch;
         const frozen = [
             thrown(() => { undefined = 1; }),
             thrown(() => { NaN = 1; }),
             thrown(() => { globalThis.Infinity = 1; }),
             undefined === void 0, NaN !== NaN, Infinity === 1 / 0,
         ];
         Object.defineProperty(globalThis, 'fetch', {writable: false});
         frozen.push(fetch === original, thrown(() => { fetch = 1; }), fetch === original);
         frozen.join()";
    assert_eq!(
        eval_string(&format!("{}{source}", helpers_not_strict())),
        "nothing,nothing,TypeError,true,true,true,true,nothing,true"
    );
}

/// OrdinaryDelete (ECMA-262 §10.1.10.1): step 4 removes a configurable
/// property, step 5 refuses another, which `delete` turns into a TypeError in
/// strict code (§13.5.1.2 step 4.f). A removed name no longer resolves:
/// GetValue (§6.2.5.5) step 2 throws and `typeof` (§13.5.3.1) step 2.a does not.
#[test]
fn a_deleted_global_no_longer_resolves() {
    check(
        "[
             delete globalThis.fetch,
             thrown(() => fetch),
             typeof fetch,
             'fetch' in globalThis,
             thrown(() => { delete globalThis.undefined; }),
         ].join()",
        "true,ReferenceError,undefined,false,TypeError",
    );
}

#[test]
fn identifiers_and_members_share_one_property() {
    check(
        "const f = () => 'f';
         const g = () => 'g';
         globalThis.fetch = f;
         const called = fetch();
         fetch = g;
         [called, globalThis.fetch === g].join()",
        "f,true",
    );
}

fn native_collect(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    ctx.vm.collect_garbage();
    Ok(JsValue::Undefined)
}

/// GetBindingValue (ECMA-262 §9.1.1.2.6) step 4 and `typeof` (§13.5.3.1)
/// step 3: Get runs a getter on every read, with the global object as `this`,
/// and passes on what it throws. The getter may collect or delete itself.
#[test]
fn an_identifier_runs_the_getter_of_an_own_accessor() {
    let mut vm = Vm::new();
    let collect = vm.inner.create_native_function("collect", native_collect);
    vm.set_global("collect", JsValue::Object(collect));
    assert_eval_string(
        &mut vm,
        &format!(
            "{HELPERS}
             globalThis.calls = 0;
             Object.defineProperty(globalThis, 'fetch', {{configurable: true, get() {{
                 calls += 1;
                 collect();
                 return {{n: calls, own: this === globalThis}};
             }}}});
             const reads = [fetch.n, fetch.n, fetch.own, typeof fetch, calls];
             Object.defineProperty(globalThis, 'once', {{configurable: true, get() {{
                 delete globalThis.once;
                 collect();
                 return [5].concat(6).join('');
             }}}});
             reads.push(once, typeof once);
             Object.defineProperty(globalThis, 'bad', {{get() {{ throw new RangeError('x'); }}}});
             reads.push(thrown(() => bad), thrown(() => typeof bad));
             reads.join()"
        ),
        "1,2,true,object,4,56,undefined,RangeError,RangeError",
    );
}

/// HasBinding (ECMA-262 §9.1.1.2.1) step 2 is HasProperty, which asks the
/// prototype chain. `closed` is `readonly` without `[Replaceable]` (HTML
/// §7.2.2), so writing it fails.
#[test]
fn absent_and_inherited_names() {
    check(
        "[
             thrown(() => missing),
             thrown(() => { missing = 1; }),
             typeof missing,
             toString === Object.prototype.toString,
             typeof innerWidth,
             thrown(() => { closed = true; }),
             'missing' in globalThis,
         ].join()",
        "ReferenceError,ReferenceError,undefined,true,number,TypeError,false",
    );
}

/// The twin without the directive.
#[cfg(feature = "compat-webapi")]
#[test]
fn absent_and_inherited_names_without_the_directive() {
    let source = "[
             thrown(() => missing),
             thrown(() => { missing = 1; }),
             typeof missing,
             toString === Object.prototype.toString,
             typeof innerWidth,
             thrown(() => { closed = true; }),
             'missing' in globalThis,
         ].join()";
    assert_eq!(
        eval_string(&format!("{}{source}", helpers_not_strict())),
        "ReferenceError,nothing,number,true,number,nothing,true"
    );
}

/// Set (ECMA-262 §7.3.4) through an own accessor calls its setter once and
/// leaves the property an accessor.
#[test]
fn an_identifier_write_calls_the_setter_once() {
    check(
        "globalThis.log = [];
         Object.defineProperty(globalThis, 'z', {
             configurable: true,
             get() { return 'read'; },
             set(value) { log.push(value, this === globalThis); },
         });
         z = 3;
         [log.join(), attrs(globalThis, 'z'), z].join(' ')",
        "3,true a-C read",
    );
}

/// ECMA-262 §9.1.1.4.2 and §9.1.1.4.3: lexical declarations go to the
/// declarative record, not to the global object.
#[test]
fn lexical_declarations_are_not_properties() {
    check(
        "let q1 = 1; const q2 = 2;
         [q1 + q2, 'q1' in globalThis, 'q2' in globalThis].join()",
        "3,false,false",
    );
}

// ── Workers ───────────────────────────────────────────────

/// Web IDL §3.8: interface objects and the members of the `[Global]` interface
/// itself are own properties of a worker's global object.
#[test]
fn worker_global_objects_own_interfaces_and_their_own_members() {
    check_workers(
        "['Event', 'parseInt', 'name', 'clients', 'window', 'document']
            .map((n) => attrs(self, n)).join()",
        "W-C,W-C,WEC,absent,absent,absent",
        "W-C,W-C,absent,WEC,absent,absent",
    );
}

/// Web IDL §3.8, internally create a new object, step 12 puts the members of
/// the `[Global]` interface on the object; those of `WorkerGlobalScope`, which
/// is not `[Global]`, are on the prototype.
#[test]
fn worker_scope_members_are_on_the_prototype() {
    let expected = "true,false,WEC,,";
    check_workers(
        &format!(
            "const members = {OPERATIONS}.concat('performance', 'indexedDB', 'caches', 'crypto',
                 'self', 'location', 'navigator', 'isSecureContext');
             const walked = [];
             for (const name in self) walked.push(name);
             ['fetch' in self, self.hasOwnProperty('fetch'),
              attrs(Object.getPrototypeOf(self), 'fetch'),
              members.filter((n) => Object.keys(self).includes(n)).join('+'),
              members.filter((n) => !walked.includes(n)).join('+')].join()"
        ),
        expected,
        expected,
    );
}

/// Set on an inherited writable data property creates an own one (ECMA-262
/// §10.1.9.2 step 2.e); deleting it uncovers the inherited one. An inherited
/// read-only one refuses the write.
#[test]
fn worker_writes_shadow_the_prototype() {
    let expected = "true,true,WEC,mine,true,true,absent,TypeError";
    check_workers(
        "const original = fetch;
         const steps = [delete self.fetch, fetch === original];
         fetch = () => 'mine';
         steps.push(attrs(self, 'fetch'), fetch());
         steps.push(delete self.fetch, fetch === original, attrs(self, 'fetch'));
         steps.push(thrown(() => { crypto = 1; }));
         steps.join()",
        expected,
        expected,
    );
}

/// The twin without the directive: the refused write is silent.
#[cfg(feature = "compat-webapi")]
#[test]
fn worker_writes_shadow_the_prototype_without_the_directive() {
    let expected = "true,true,WEC,mine,true,true,absent,nothing";
    let source = "const original = fetch;
         const steps = [delete self.fetch, fetch === original];
         fetch = () => 'mine';
         steps.push(attrs(self, 'fetch'), fetch());
         steps.push(delete self.fetch, fetch === original, attrs(self, 'fetch'));
         steps.push(thrown(() => { crypto = 1; }));
         steps.join()";
    let source = format!("{}{source}", helpers_not_strict());
    with_worker_vm("", WORKER_URL, true, |vm| {
        assert_eval_string(vm, &source, expected);
    });
    with_service_worker_vm(|vm| assert_eval_string(vm, &source, expected));
}

// ── Embedder API ──────────────────────────────────────────

#[test]
fn rust_globals_are_properties_of_the_global_object() {
    let mut vm = Vm::new();
    vm.set_global("h", JsValue::Number(3.0));
    assert_eval_string(
        &mut vm,
        &format!("{HELPERS}[h === 3, attrs(globalThis, 'h')].join()"),
        "true,WEC",
    );
    let previous = vm.set_global_checked("h", JsValue::Number(4.0));
    assert!(
        matches!(previous, Some(JsValue::Number(3.0))),
        "{previous:?}"
    );
    vm.eval(
        "globalThis.k = 2;
         globalThis.runs = 0;
         Object.defineProperty(globalThis, 'accessor', {get() { runs += 1; return 1; }});",
    )
    .unwrap();
    assert!(matches!(vm.get_global("k"), Some(JsValue::Number(2.0))));
    assert!(vm.get_global("accessor").is_none());
    assert!(vm.get_global("toString").is_none(), "inherited");
    assert!(matches!(vm.get_global("runs"), Some(JsValue::Number(0.0))));
}

/// Adding names does not make a shape for each of them.
#[test]
fn global_names_make_no_shapes() {
    let mut vm = Vm::new();
    let before = vm.inner.shapes.len();
    vm.eval(
        "globalThis.n0 = 0; globalThis.n1 = 0; globalThis.n2 = 0; globalThis.n3 = 0;
         globalThis.n4 = 0; globalThis.n5 = 0; globalThis.n6 = 0; globalThis.n7 = 0;
         globalThis.n8 = 0; globalThis.n9 = 0;",
    )
    .unwrap();
    assert_eq!(vm.inner.shapes.len(), before);
}
