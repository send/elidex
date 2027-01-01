//! How to get an instance of each interface that the census meets.

use elidex_api_sw::{ClientSnapshot, ClientType, FrameType, SwState, VisibilityState};
use elidex_plugin::{EventPayload, PlatformInterface, Rect};

use super::super::super::host::service_worker::event::{
    create_extendable_event, create_fetch_event,
};
use super::super::super::test_helpers::{make_event, set_layout_box};
use super::super::super::value::JsValue;
use super::super::super::Vm;
use super::super::tests_service_worker_client::deliver_registered;
use super::{recipe_of, Realm};

#[derive(Clone, Copy)]
pub(super) enum Recipe {
    /// An expression.
    Any(&'static str),
    /// An expression that needs a document. The interface is `[Exposed=Window]`,
    /// so a worker that has its interface object can make no instance.
    Window(&'static str),
    /// Statements that call `done` with the instance, now or in a later task.
    Later(&'static str),
    /// Only the engine makes an instance, in one kind of realm. The function sets
    /// `census.instance`.
    Engine(Realm, fn(&mut Vm)),
    /// Why there is none.
    NoInstance(#[allow(dead_code)] &'static str),
}

use Recipe::{Any, Engine, Later, NoInstance, Window};

/// A namespace object, and `NodeFilter`, a callback interface: ordinary objects
/// that are an instance of nothing.
pub(super) const NAMESPACES: &[&str] = &[
    "Math",
    "JSON",
    "console",
    "CSS",
    "WebAssembly",
    "NodeFilter",
];

/// The constructors of ECMA-262, and the error classes of `WebAssembly`, which have
/// their structure (ECMA-262 §20.5.6).
pub(super) const ECMASCRIPT: &[(&str, Recipe)] = &[
    ("Object", Any("{}")),
    ("Function", Any("() => 1")),
    ("Array", Any("[]")),
    ("String", Any("Object('s')")),
    ("Number", Any("Object(1)")),
    ("Boolean", Any("Object(true)")),
    ("BigInt", Any("Object(1n)")),
    ("Symbol", Any("Object(Symbol())")),
    ("RegExp", Any("/x/")),
    ("Date", Any("new Date(0)")),
    ("Promise", Any("Promise.resolve()")),
    ("Map", Any("new Map()")),
    ("Set", Any("new Set()")),
    ("WeakMap", Any("new WeakMap()")),
    ("WeakSet", Any("new WeakSet()")),
    ("Error", Any("new Error()")),
    ("AggregateError", Any("new AggregateError([])")),
    ("EvalError", Any("new EvalError()")),
    ("RangeError", Any("new RangeError()")),
    ("ReferenceError", Any("new ReferenceError()")),
    ("SyntaxError", Any("new SyntaxError()")),
    ("TypeError", Any("new TypeError()")),
    ("URIError", Any("new URIError()")),
    ("ArrayBuffer", Any("new ArrayBuffer(8)")),
    ("DataView", Any("new DataView(new ArrayBuffer(8))")),
    ("BigInt64Array", Any("new BigInt64Array(1)")),
    ("BigUint64Array", Any("new BigUint64Array(1)")),
    ("Float32Array", Any("new Float32Array(1)")),
    ("Float64Array", Any("new Float64Array(1)")),
    ("Int8Array", Any("new Int8Array(1)")),
    ("Int16Array", Any("new Int16Array(1)")),
    ("Int32Array", Any("new Int32Array(1)")),
    ("Uint8Array", Any("new Uint8Array(1)")),
    ("Uint8ClampedArray", Any("new Uint8ClampedArray(1)")),
    ("Uint16Array", Any("new Uint16Array(1)")),
    ("Uint32Array", Any("new Uint32Array(1)")),
    (
        "WebAssembly.CompileError",
        Any("new WebAssembly.CompileError()"),
    ),
    ("WebAssembly.LinkError", Any("new WebAssembly.LinkError()")),
    (
        "WebAssembly.RuntimeError",
        Any("new WebAssembly.RuntimeError()"),
    ),
];

/// Statements that open a new database and run `$use` in the upgrade, where `open`
/// is the request, `event` its event and `s` a store with a record and an index.
macro_rules! in_upgrade {
    ($use:literal) => {
        Later(concat!(
            "const open = indexedDB.open('census' + census.made, 1);
             open.onupgradeneeded = (event) => {
                 const s = open.result.createObjectStore('s');
                 s.createIndex('i', 'a');
                 s.put({ a: 1 }, 1);
                 ",
            $use,
            "
             };"
        ))
    };
}

/// An expression of the rule list of a style sheet with one rule of three kinds.
macro_rules! of_sheet {
    ($member:literal) => {
        Window(concat!(
            "(() => {
                 const style = document.createElement('style');
                 style.textContent = 'p { color: red } @media print { p { color: red } } '
                     + '@supports (color: red) { p { color: red } }';
                 document.body.appendChild(style);
                 return style.sheet.cssRules",
            $member,
            ";
             })()"
        ))
    };
}

/// An expression of an element that the parser makes in `document.body`.
macro_rules! parsed {
    ($html:literal, $id:literal) => {
        Window(concat!(
            "(document.body.innerHTML = '",
            $html,
            "', document.getElementById('",
            $id,
            "'))"
        ))
    };
}

const ABSTRACT: Recipe = NoInstance("every instance is of an interface that inherits from it");

pub(super) const INTERFACES: &[(&str, Recipe)] = &[
    // DOM, Web IDL, Geometry
    ("EventTarget", Any("new EventTarget()")),
    // The unpublished global scope interfaces inherit this name.
    ("constructor", Any("new globalThis.constructor()")),
    ("AbortController", Any("new AbortController()")),
    ("AbortSignal", Any("new AbortController().signal")),
    ("DOMException", Any("new DOMException('m', 'DataError')")),
    ("DOMRect", Any("new DOMRect(1, 2, 3, 4)")),
    ("DOMRectReadOnly", Any("new DOMRectReadOnly(1, 2, 3, 4)")),
    ("DOMParser", Any("new DOMParser()")),
    ("XMLSerializer", Any("new XMLSerializer()")),
    ("Range", Any("new Range()")),
    (
        "StaticRange",
        Any("(() => {
                 const n = new Range().startContainer;
                 return new StaticRange({ startContainer: n, startOffset: 0, endContainer: n, endOffset: 0 });
             })()"),
    ),
    ("Node", Window("document")),
    ("DocumentFragment", Window("new DocumentFragment()")),
    ("ShadowRoot", Window("document.createElement('div').attachShadow({mode:'open'})")),
    ("NodeIterator", Window("document.createNodeIterator(document)")),
    ("TreeWalker", Window("document.createTreeWalker(document)")),
    ("Selection", Window("getSelection()")),
    ("MutationObserver", Any("new MutationObserver(() => {})")),
    ("ResizeObserver", Any("new ResizeObserver(() => {})")),
    ("IntersectionObserver", Any("new IntersectionObserver(() => {})")),
    // Elements
    ("Element", Window("document.createElement('div')")),
    ("HTMLElement", Window("document.createElement('section')")),
    ("MathMLElement", parsed!("<math id=\"m\"></math>", "m")),
    ("SVGElement", parsed!("<svg><title id=\"t\"></title></svg>", "t")),
    ("SVGGraphicsElement", ABSTRACT),
    ("SVGSVGElement", parsed!("<svg id=\"s\"></svg>", "s")),
    ("SVGAElement", parsed!("<svg><a id=\"a\"></a></svg>", "a")),
    ("SVGStyleElement", parsed!("<svg><style id=\"st\"></style></svg>", "st")),
    ("SVGScriptElement", parsed!("<svg><script id=\"sc\" type=\"x\"></script></svg>", "sc")),
    (
        "SVGAnimatedString",
        Window("(document.body.innerHTML = '<svg id=\"s\"></svg>', document.getElementById('s').className)"),
    ),
    ("CustomElementRegistry", Window("customElements")),
    // CSSOM
    ("CSSRuleList", of_sheet!("")),
    ("CSSStyleRule", of_sheet!("[0]")),
    ("CSSMediaRule", of_sheet!("[1]")),
    ("CSSSupportsRule", of_sheet!("[2]")),
    ("MediaList", of_sheet!("[1].media")),
    ("CSSRule", ABSTRACT),
    ("CSSGroupingRule", ABSTRACT),
    ("CSSConditionRule", ABSTRACT),
    ("MediaQueryList", Window("matchMedia('(min-width: 1px)')")),
    ("Screen", Window("screen")),
    ("VisualViewport", Window("visualViewport")),
    // Canvas
    ("ImageData", Any("new ImageData(1, 1)")),
    ("OffscreenCanvas", Any("new OffscreenCanvas(1, 1)")),
    (
        "OffscreenCanvasRenderingContext2D",
        Any("new OffscreenCanvas(1, 1).getContext('2d')"),
    ),
    (
        "CanvasRenderingContext2D",
        Window("document.createElement('canvas').getContext('2d')"),
    ),
    // Events
    ("Event", Any("new Event('x')")),
    ("CustomEvent", Any("new CustomEvent('x')")),
    ("UIEvent", Any("new UIEvent('x')")),
    ("MouseEvent", Any("new MouseEvent('x')")),
    ("KeyboardEvent", Any("new KeyboardEvent('x')")),
    ("FocusEvent", Any("new FocusEvent('x')")),
    ("InputEvent", Any("new InputEvent('x')")),
    ("WheelEvent", Any("new WheelEvent('x')")),
    ("PointerEvent", Any("new PointerEvent('x')")),
    ("DragEvent", Any("new DragEvent('x')")),
    ("TouchEvent", Any("new TouchEvent('x')")),
    ("ClipboardEvent", Any("new ClipboardEvent('x')")),
    ("CompositionEvent", Any("new CompositionEvent('x')")),
    ("AnimationEvent", Any("new AnimationEvent('x')")),
    ("TransitionEvent", Any("new TransitionEvent('x')")),
    ("CloseEvent", Any("new CloseEvent('x')")),
    ("ErrorEvent", Any("new ErrorEvent('x')")),
    ("MessageEvent", Any("new MessageEvent('x')")),
    ("ProgressEvent", Any("new ProgressEvent('x')")),
    ("SubmitEvent", Any("new SubmitEvent('x')")),
    ("ToggleEvent", Any("new ToggleEvent('x')")),
    ("FormDataEvent", Any("new FormDataEvent('x', { formData: new FormData() })")),
    ("HashChangeEvent", Any("new HashChangeEvent('x')")),
    ("PageTransitionEvent", Any("new PageTransitionEvent('x')")),
    ("PopStateEvent", Any("new PopStateEvent('x')")),
    (
        "PromiseRejectionEvent",
        Any("new PromiseRejectionEvent('x', { promise: Promise.resolve() })"),
    ),
    ("MediaQueryListEvent", Window("new MediaQueryListEvent('x')")),
    ("BeforeUnloadEvent", Engine(Realm::Window, before_unload_event)),
    ("IDBVersionChangeEvent", in_upgrade!("done(event);")),
    ("ExtendableEvent", Engine(Realm::ServiceWorker, extendable_event)),
    ("FetchEvent", Engine(Realm::ServiceWorker, fetch_event)),
    ("DataTransfer", Any("new DataTransfer()")),
    ("DataTransferItemList", Any("new DataTransfer().items")),
    ("DataTransferItem", Any("new DataTransfer().items.add('x', 'text/plain')")),
    (
        "Touch",
        Window("new Touch({ identifier: 1, target: document.body })"),
    ),
    ("TouchList", Any("new TouchEvent('x').touches")),
    // Files, streams, encoding, URL
    ("Blob", Any("new Blob(['x'])")),
    ("File", Any("new File(['x'], 'n')")),
    ("FileList", Any("new DataTransfer().files")),
    ("FileReader", Any("new FileReader()")),
    ("FormData", Any("new FormData()")),
    ("ReadableStream", Any("new ReadableStream()")),
    ("ReadableStreamDefaultReader", Any("new ReadableStream().getReader()")),
    (
        "ReadableStreamDefaultController",
        Later("new ReadableStream({ start(controller) { done(controller); } });"),
    ),
    ("CountQueuingStrategy", Any("new CountQueuingStrategy({ highWaterMark: 1 })")),
    (
        "ByteLengthQueuingStrategy",
        Any("new ByteLengthQueuingStrategy({ highWaterMark: 1 })"),
    ),
    ("TextDecoder", Any("new TextDecoder()")),
    ("TextEncoder", Any("new TextEncoder()")),
    ("URL", Any("new URL('https://example.com/')")),
    ("URLSearchParams", Any("new URLSearchParams()")),
    // Fetch, sockets, workers
    ("Headers", Any("new Headers()")),
    ("Request", Any("new Request('https://example.com/')")),
    ("Response", Any("new Response()")),
    ("Cache", Later("caches.open('census').then(done);")),
    ("CacheStorage", Any("caches")),
    ("WebSocket", Any("new WebSocket('wss://example.com/')")),
    ("EventSource", Any("new EventSource('https://example.com/')")),
    #[cfg(feature = "compat-webapi")]
    ("XMLHttpRequestEventTarget", ABSTRACT),
    #[cfg(feature = "compat-webapi")]
    ("XMLHttpRequest", Any("new XMLHttpRequest()")),
    #[cfg(feature = "compat-webapi")]
    ("XMLHttpRequestUpload", Any("new XMLHttpRequest().upload")),
    (
        "Worker",
        Later("const w = new Worker('data:text/javascript,0'); w.terminate(); done(w);"),
    ),
    ("ServiceWorkerContainer", Window("navigator.serviceWorker")),
    ("ServiceWorkerRegistration", Engine(Realm::Window, registration)),
    ("ServiceWorker", Engine(Realm::Window, service_worker)),
    ("Clients", Any("clients")),
    ("Client", Engine(Realm::ServiceWorker, client)),
    // Crypto
    ("Crypto", Any("crypto")),
    ("SubtleCrypto", Any("crypto.subtle")),
    (
        "CryptoKey",
        Later("crypto.subtle.generateKey({ name: 'HMAC', hash: 'SHA-256' }, true, ['sign']).then(done);"),
    ),
    // IndexedDB
    ("IDBFactory", Any("indexedDB")),
    ("IDBKeyRange", Any("IDBKeyRange.only(1)")),
    ("IDBOpenDBRequest", in_upgrade!("done(open);")),
    ("IDBDatabase", in_upgrade!("done(open.result);")),
    (
        "DOMStringList",
        in_upgrade!("done(open.result.objectStoreNames);"),
    ),
    ("IDBTransaction", in_upgrade!("done(open.transaction);")),
    ("IDBObjectStore", in_upgrade!("done(s);")),
    ("IDBIndex", in_upgrade!("done(s.index('i'));")),
    ("IDBRequest", in_upgrade!("done(s.get(1));")),
    (
        "IDBCursor",
        in_upgrade!("const r = s.openKeyCursor(); r.onsuccess = () => done(r.result);"),
    ),
    (
        "IDBCursorWithValue",
        in_upgrade!("const r = s.openCursor(); r.onsuccess = () => done(r.result);"),
    ),
    (
        "IDBRecord",
        in_upgrade!("const r = s.getAllRecords(); r.onsuccess = () => done(r.result[0]);"),
    ),
    // Web Storage
    #[cfg(feature = "compat-webapi")]
    ("Storage", Window("sessionStorage")),
    #[cfg(feature = "compat-webapi")]
    ("StorageEvent", Window("new StorageEvent('x')")),
    // WebAssembly
    ("WebAssembly.Module", Any(MODULE)),
    (
        "WebAssembly.Instance",
        Any("new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0])))"),
    ),
    ("WebAssembly.Memory", Any("new WebAssembly.Memory({ initial: 1 })")),
    (
        "WebAssembly.Table",
        Any("new WebAssembly.Table({ element: 'anyfunc', initial: 1 })"),
    ),
    ("WebAssembly.Global", Any("new WebAssembly.Global({ value: 'i32' }, 1)")),
];

const MODULE: &str = "new WebAssembly.Module(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]))";

/// The realm and the recipe of an interface. A new variant does not compile before
/// it has one.
pub(super) fn of_interface(interface: PlatformInterface) -> (Realm, Recipe) {
    use PlatformInterface as I;
    let window = |source| (Realm::Window, Any(source));
    let listed = |realm| {
        let recipe = recipe_of(interface.name()).expect("the list has this interface");
        (realm, recipe)
    };
    match interface {
        I::ByteLengthQueuingStrategy
        | I::CountQueuingStrategy
        | I::DOMException
        | I::DOMRect
        | I::DOMRectReadOnly
        | I::EventTarget
        | I::ImageData => listed(Realm::Window),
        I::Clients => listed(Realm::ServiceWorker),
        I::History => window("history"),
        I::IntersectionObserverEntry => (
            Realm::Window,
            Engine(Realm::Window, |vm| {
                observed(vm, "new IntersectionObserver((e) => census.done(e[0]))");
                vm.deliver_intersection_observations();
            }),
        ),
        I::Location => window("location"),
        I::MimeTypeArray => window("navigator.mimeTypes"),
        I::MutationRecord => (
            Realm::Window,
            Later(
                "new MutationObserver((records) => done(records[0]))
                     .observe(document.body, { childList: true });
                 document.body.appendChild(document.createElement('i'));",
            ),
        ),
        I::Navigator => window("navigator"),
        I::Performance => window("performance"),
        I::PluginArray => window("navigator.plugins"),
        I::ResizeObserverEntry => (Realm::Window, Engine(Realm::Window, resize_entry)),
        I::ResizeObserverSize => (
            Realm::Window,
            Engine(Realm::Window, |vm| {
                resize_entry(vm);
                vm.eval("census.instance = census.instance.contentBoxSize[0];")
                    .unwrap();
            }),
        ),
        I::TextMetrics => {
            window("document.createElement('canvas').getContext('2d').measureText('x')")
        }
        I::WorkerLocation => (Realm::DedicatedWorker, Any("location")),
        I::WorkerNavigator => (Realm::DedicatedWorker, Any("navigator")),
        I::XMLHttpRequestEventTarget => (Realm::Window, ABSTRACT),
        #[cfg(feature = "compat-webapi")]
        I::XMLHttpRequestUpload => listed(Realm::Window),
        #[cfg(not(feature = "compat-webapi"))]
        I::XMLHttpRequestUpload => (
            Realm::Window,
            Engine(Realm::Window, |vm| {
                // Exercise the slots even when the constructor is not exposed.
                use crate::vm::host::platform_object::generic_interface;
                let id = vm.inner.alloc_platform_object(
                    generic_interface!(XMLHttpRequestUpload),
                    vm.inner.object_prototype,
                );
                vm.set_global("upload", JsValue::Object(id));
                vm.eval("census.instance = upload").unwrap();
            }),
        ),
    }
}

/// Observe the `body`, which gets a box, with a new `observer`.
fn observed(vm: &mut Vm, observer: &str) {
    vm.eval(&format!("({observer}).observe(document.body);"))
        .unwrap();
    let body = vm.eval("document.body").unwrap();
    let body = super::super::super::test_helpers::entity_of(vm, body);
    set_layout_box(vm, body, Rect::new(0.0, 0.0, 100.0, 50.0));
}

fn resize_entry(vm: &mut Vm) {
    observed(vm, "new ResizeObserver((e) => census.done(e[0]))");
    vm.deliver_resize_observations();
}

/// Set `census.instance` to an object that the engine made.
fn give(vm: &mut Vm, object: JsValue) {
    vm.set_global("censusObject", object);
    vm.eval("census.instance = censusObject; delete globalThis.censusObject;")
        .unwrap();
}

fn before_unload_event(vm: &mut Vm) {
    let JsValue::Object(target) = vm.eval("document.body").unwrap() else {
        panic!("the page has a body")
    };
    let entity = super::super::super::test_helpers::entity_of(vm, JsValue::Object(target));
    let payload = EventPayload::BeforeUnload {
        return_value: String::new(),
    };
    let event = make_event("beforeunload", true, payload, entity);
    let event = vm.inner.create_event_object(&event, target, target, false);
    give(vm, JsValue::Object(event));
}

fn extendable_event(vm: &mut Vm) {
    let event = create_extendable_event(&mut vm.inner, "install");
    give(vm, JsValue::Object(event));
}

fn fetch_event(vm: &mut Vm) {
    let request = vm.eval("new Request('https://example.com/')").unwrap();
    let JsValue::Object(request) = request else {
        panic!("a Request is an object")
    };
    let event = create_fetch_event(&mut vm.inner, request, "", "");
    give(vm, JsValue::Object(event));
}

fn client(vm: &mut Vm) {
    vm.inner.set_sw_clients(vec![ClientSnapshot {
        id: "c".to_owned(),
        url: "https://example.com/".to_owned(),
        client_type: ClientType::Window,
        frame_type: FrameType::TopLevel,
        visibility: VisibilityState::Visible,
        focused: true,
    }]);
    vm.eval("clients.get('c').then(census.done);").unwrap();
}

fn registration(vm: &mut Vm) {
    vm.eval("navigator.serviceWorker.register('sw.js').then(census.done);")
        .unwrap();
    deliver_registered(vm, SwState::Installing);
}

fn service_worker(vm: &mut Vm) {
    vm.eval("navigator.serviceWorker.register('sw.js').then((r) => census.done(r.installing));")
        .unwrap();
    deliver_registered(vm, SwState::Installing);
}
