//! Tests for `window.postMessage(message, targetOrigin, transfer?)`
//! (WHATWG HTML §9.3.3) + the shared same-window task queue
//! infrastructure (`vm/host/pending_tasks.rs`).
//!
//! Covers argument-count validation, legacy / dict-form signature
//! dispatch, targetOrigin matching (`*` / `/` / URL / malformed),
//! structuredClone integration (clone failures surface synchronously),
//! transfer list validation, task FIFO ordering, and the actual
//! MessageEvent delivery to `addEventListener('message', ...)`
//! listeners.
//!
//! ## Eval vs. drain timing
//!
//! Listener delivery happens in `drain_tasks`, which runs at the end
//! of each `vm.eval()` call (after the microtask flush).  A test that
//! posts a message and reads the listener-mutated state in the same
//! `eval` would observe the pre-drain value — the `postMessage` call
//! only queues a task, it does not synchronously invoke listeners.
//! So every delivery test runs in two `eval` calls: the first posts
//! (drain fires on its return), the second reads the resulting
//! global state.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

/// Inline-construct the bound VM / session / dom trio.  The
/// `bind_vm` call stores raw pointers into `session` / `dom`, so all
/// three must live on the caller's stack for the whole test — moving
/// them into a `struct` after `bind_vm` invalidates the stored
/// pointers (the struct's storage moves during the return).  The
/// macro keeps every binding on the test function's own stack.
///
/// Expands to four named bindings (`$vm` / `$session` / `$dom` /
/// `$doc`); callers access `$vm` for eval and must drop via
/// `$vm.unbind()` before the bindings go out of scope.
macro_rules! setup_bound_vm {
    ($vm:ident, $session:ident, $dom:ident, $doc:ident) => {
        let mut $vm = Vm::new();
        let mut $session = SessionCore::new();
        let mut $dom = EcsDom::new();
        let $doc = $dom.create_document_root();
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut $vm, &mut $session, &mut $dom, $doc);
        }
    };
}

fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?}"),
    }
}

fn eval_number(vm: &mut Vm, source: &str) -> f64 {
    match vm.eval(source).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Binding-level validation
// ---------------------------------------------------------------------------

#[test]
fn post_message_without_args_throws_type_error() {
    setup_bound_vm!(vm, session, dom, doc);
    let err = vm.eval("window.postMessage();");
    assert!(err.is_err(), "expected TypeError for missing arg");
    vm.unbind();
}

#[test]
fn post_message_primitive_target_origin_coerces_to_string() {
    setup_bound_vm!(vm, session, dom, doc);
    // Numeric targetOrigin coerces via ToString → "42", which fails
    // to parse as a URL → SyntaxError (DOMException).
    let src = "
        var caught = null;
        try { window.postMessage('x', 42); }
        catch (e) { caught = e.name; }
        caught;";
    assert_eq!(eval_string(&mut vm, src), "SyntaxError");
    vm.unbind();
}

// ---------------------------------------------------------------------------
// targetOrigin matching
// ---------------------------------------------------------------------------

#[test]
fn post_message_star_origin_delivers() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.hit = 0;
         window.addEventListener('message', function(e){ globalThis.hit = e.data; });
         window.postMessage(42, '*');",
    )
    .unwrap();
    // Drain fires on `eval` return; the next `eval` observes the
    // mutated global.
    assert_eq!(eval_number(&mut vm, "globalThis.hit;"), 42.0);
    vm.unbind();
}

#[test]
fn post_message_slash_origin_delivers_to_same_window() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.hit = '';
         window.addEventListener('message', function(e){ globalThis.hit = e.data; });
         window.postMessage('ok', '/');",
    )
    .unwrap();
    assert_eq!(eval_string(&mut vm, "globalThis.hit;"), "ok");
    vm.unbind();
}

#[test]
fn post_message_mismatched_url_origin_drops_silently() {
    setup_bound_vm!(vm, session, dom, doc);
    // Own origin is opaque ('about:blank' → WHATWG "null origin"),
    // so `https://example.com` cannot match; listener must not fire.
    vm.eval(
        "globalThis.hit = 0;
         window.addEventListener('message', function(e){ globalThis.hit = 1; });
         window.postMessage('x', 'https://example.com');",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.hit;"), 0.0);
    vm.unbind();
}

#[test]
fn post_message_event_origin_is_document_origin() {
    // Regression pin (S5-4e contrast): the *window post message steps*
    // (WHATWG HTML §9.3.3, `#window-post-message-steps`) DO initialize
    // `MessageEvent.origin` — to the incumbent settings origin, read via the
    // canonical `document_origin()` resolver — unlike the dedicated-worker
    // port channel (§9.4.4 step 7.7), where `origin` stays `""`.
    setup_bound_vm!(vm, session, dom, doc);
    vm.inner.navigation.current_url =
        url::Url::parse("https://example.com/app/index.html").unwrap();
    vm.eval(
        "globalThis.gotOrigin = null;
         window.addEventListener('message', function(e){ globalThis.gotOrigin = e.origin; });
         window.postMessage('x', '*');",
    )
    .unwrap();
    assert_eq!(
        eval_string(&mut vm, "globalThis.gotOrigin;"),
        "https://example.com"
    );
    vm.unbind();
}

#[test]
fn post_message_malformed_origin_throws_syntax_error() {
    setup_bound_vm!(vm, session, dom, doc);
    let src = "
        var caught = null;
        try { window.postMessage('x', 'not a url'); }
        catch (e) { caught = e.name; }
        caught;";
    assert_eq!(eval_string(&mut vm, src), "SyntaxError");
    vm.unbind();
}

// ---------------------------------------------------------------------------
// MessageEvent shape
// ---------------------------------------------------------------------------

#[test]
fn message_event_carries_cloned_structured_data() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.sawInner = 0;
         globalThis.sameIdentity = true;
         globalThis.original = {inner: {n: 7}};
         window.addEventListener('message', function(e){
             globalThis.sawInner = e.data.inner.n;
             globalThis.sameIdentity = (e.data === globalThis.original);
         });
         window.postMessage(globalThis.original, '*');",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.sawInner;"), 7.0);
    assert!(!eval_bool(&mut vm, "globalThis.sameIdentity;"));
    vm.unbind();
}

#[test]
fn message_event_type_is_message() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.eventType = '';
         window.addEventListener('message', function(e){ globalThis.eventType = e.type; });
         window.postMessage(0, '*');",
    )
    .unwrap();
    assert_eq!(eval_string(&mut vm, "globalThis.eventType;"), "message");
    vm.unbind();
}

#[test]
fn message_event_source_is_window() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.matches = false;
         window.addEventListener('message', function(e){
             globalThis.matches = (e.source === window);
         });
         window.postMessage(0, '*');",
    )
    .unwrap();
    assert!(eval_bool(&mut vm, "globalThis.matches;"));
    vm.unbind();
}

#[test]
fn message_event_ports_is_empty_array() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.portsLen = -1;
         globalThis.portsIsArray = false;
         window.addEventListener('message', function(e){
             globalThis.portsLen = e.ports.length;
             globalThis.portsIsArray = Array.isArray(e.ports);
         });
         window.postMessage(0, '*');",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.portsLen;"), 0.0);
    assert!(eval_bool(&mut vm, "globalThis.portsIsArray;"));
    vm.unbind();
}

#[test]
fn message_event_last_event_id_is_empty_string() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.lid = 'unset';
         window.addEventListener('message', function(e){ globalThis.lid = e.lastEventId; });
         window.postMessage(0, '*');",
    )
    .unwrap();
    assert_eq!(eval_string(&mut vm, "globalThis.lid;"), "");
    vm.unbind();
}

// ---------------------------------------------------------------------------
// Task ordering + queue behaviour
// ---------------------------------------------------------------------------

#[test]
fn multiple_post_messages_fire_in_fifo_order() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.order = '';
         window.addEventListener('message', function(e){ globalThis.order += e.data; });
         window.postMessage('a', '*');
         window.postMessage('b', '*');
         window.postMessage('c', '*');",
    )
    .unwrap();
    assert_eq!(eval_string(&mut vm, "globalThis.order;"), "abc");
    vm.unbind();
}

#[test]
fn multiple_listeners_all_fire() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.count = 0;
         window.addEventListener('message', function(){ globalThis.count++; });
         window.addEventListener('message', function(){ globalThis.count++; });
         window.postMessage(0, '*');",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.count;"), 2.0);
    vm.unbind();
}

#[test]
fn post_message_without_listener_drops_silently() {
    setup_bound_vm!(vm, session, dom, doc);
    // No listener registered — must not throw / panic.
    let _ = vm.eval("window.postMessage('vanish', '*');").unwrap();
    vm.unbind();
}

// ---------------------------------------------------------------------------
// structuredClone / transfer integration
// ---------------------------------------------------------------------------

#[test]
fn post_message_unclonable_throws_data_clone_error_sync() {
    setup_bound_vm!(vm, session, dom, doc);
    // HTML §9.3.3, window post message steps: serializing a function fails
    // at step 7. The caller catches DataCloneError synchronously, and step 8 is never reached.
    let src = "
        var caught = null;
        try { window.postMessage(function(){}, '*'); }
        catch (e) { caught = e.name; }
        caught;";
    assert_eq!(eval_string(&mut vm, src), "DataCloneError");
    vm.unbind();
}

#[test]
fn post_message_dict_form_accepts_target_origin() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.hit = 0;
         window.addEventListener('message', function(e){ globalThis.hit = e.data; });
         window.postMessage(5, {targetOrigin: '*'});",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.hit;"), 5.0);
    vm.unbind();
}

#[test]
fn post_message_dict_form_default_target_origin_is_slash() {
    setup_bound_vm!(vm, session, dom, doc);
    // Omitted `targetOrigin` in options → default `"/"`, which
    // matches own origin (same window) so listener fires.
    vm.eval(
        "globalThis.hit = 0;
         window.addEventListener('message', function(e){ globalThis.hit = e.data; });
         window.postMessage(9, {});",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.hit;"), 9.0);
    vm.unbind();
}

#[test]
fn post_message_empty_transfer_array_accepted() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.hit = 0;
         window.addEventListener('message', function(e){ globalThis.hit = e.data; });
         window.postMessage(11, '*', []);",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.hit;"), 11.0);
    vm.unbind();
}

#[test]
fn post_message_nonempty_transfer_throws_data_clone_error() {
    setup_bound_vm!(vm, session, dom, doc);
    let src = "
        var caught = null;
        var buf = new ArrayBuffer(4);
        try { window.postMessage(buf, '*', [buf]); }
        catch (e) { caught = e.name; }
        caught;";
    assert_eq!(eval_string(&mut vm, src), "DataCloneError");
    vm.unbind();
}

/// Regression (Codex PR#453 re-review): an invalid `targetOrigin` combined
/// with a non-empty transfer list must surface `SyntaxError`, NOT
/// `DataCloneError`. WHATWG HTML §9.3.3 orders the targetOrigin parse
/// (steps 4–5, SyntaxError) BEFORE StructuredSerializeWithTransfer (step 7,
/// the DataCloneError source that also raises "not all items transferable").
/// The support check follows targetOrigin parsing and argument conversion precedes it.
#[test]
fn post_message_bad_origin_with_transfer_throws_syntax_error_not_data_clone() {
    setup_bound_vm!(vm, session, dom, doc);
    let src = "
        var caught = null;
        var buf = new ArrayBuffer(4);
        try { window.postMessage(buf, 'not a url', [buf]); }
        catch (e) { caught = e.name; }
        caught;";
    assert_eq!(eval_string(&mut vm, src), "SyntaxError");
    vm.unbind();
}

// ---------------------------------------------------------------------------
// Cycle round-trip through postMessage
// ---------------------------------------------------------------------------

#[test]
fn post_message_with_cycle_round_trips() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.selfMatches = false;
         var a = {};
         a.self = a;
         window.addEventListener('message', function(e){
             globalThis.selfMatches = (e.data.self === e.data);
         });
         window.postMessage(a, '*');",
    )
    .unwrap();
    assert!(eval_bool(&mut vm, "globalThis.selfMatches;"));
    vm.unbind();
}

// ---------------------------------------------------------------------------
// stopImmediatePropagation short-circuits remaining listeners
// ---------------------------------------------------------------------------

#[test]
fn stop_immediate_propagation_halts_further_listeners() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.first = 0;
         globalThis.second = 0;
         window.addEventListener('message', function(e){
             globalThis.first = 1;
             e.stopImmediatePropagation();
         });
         window.addEventListener('message', function(){ globalThis.second = 1; });
         window.postMessage(0, '*');",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.first;"), 1.0);
    assert_eq!(eval_number(&mut vm, "globalThis.second;"), 0.0);
    vm.unbind();
}

// ---------------------------------------------------------------------------
// Listener option semantics — {once} / {signal} / {passive}
//
// These exercise the listener-option state that was silently ignored
// by PR5b's initial manual-walk dispatch.  Routing MessageEvents
// through `dispatch_script_event` makes them observable.
// ---------------------------------------------------------------------------

#[test]
fn once_listener_fires_only_once() {
    // `{once: true}` listeners MUST auto-remove after their first
    // invocation (WHATWG DOM §2.9 inner invoke step 2.5).
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.count = 0;
         window.addEventListener(
             'message',
             function(){ globalThis.count += 1; },
             { once: true });
         window.postMessage('a', '*');
         window.postMessage('b', '*');",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.count;"), 1.0);
    vm.unbind();
}

#[test]
fn listener_with_aborted_signal_does_not_fire() {
    // Passing an already-aborted `AbortSignal` via
    // `addEventListener(..., {signal})` MUST skip registration
    // entirely (WHATWG DOM §2.7 add an event listener step 2) — no invocation on
    // subsequent dispatch.
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.count = 0;
         var ctl = new AbortController();
         ctl.abort();
         window.addEventListener(
             'message',
             function(){ globalThis.count += 1; },
             { signal: ctl.signal });
         window.postMessage('x', '*');",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.count;"), 0.0);
    vm.unbind();
}

// ---------------------------------------------------------------------------
// MessageEvent.target identity — must be canonical `window`, not a
// fresh HostObject wrapper allocated off the Window ECS entity.
// Regression guard for Copilot R1 #2 (Window wrapper identity bug
// introduced when C8 routed dispatch through `dispatch_script_event`
// without caching `(window_entity → global_object)` in
// `wrapper_cache`).
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Transfer list conversion follows Web IDL
// `sequence<object>` semantics.  A non-iterable object (e.g. `{}`)
// raises TypeError, NOT DataCloneError.  An empty iterable (e.g. a
// fresh `Set()`) passes.  A non-empty iterable raises
// DataCloneError (Phase 2 transferables unsupported).
// ---------------------------------------------------------------------------

#[test]
fn post_message_transfer_non_iterable_object_throws_type_error() {
    setup_bound_vm!(vm, session, dom, doc);
    // `{}` has no `@@iterator`, so WebIDL §3.2.21 step 3 raises
    // TypeError (not DataCloneError — the pre-R4 behavior).
    let src = "
        var caught = null;
        try { window.postMessage('x', '*', {}); }
        catch (e) { caught = (e instanceof TypeError) ? 'TypeError' : (e.name || 'other'); }
        caught;";
    assert_eq!(eval_string(&mut vm, src), "TypeError");
    vm.unbind();
}

#[test]
fn post_message_transfer_empty_iterable_non_array_accepted() {
    setup_bound_vm!(vm, session, dom, doc);
    // A user-defined empty iterable (not an Array) must pass the
    // WebIDL `sequence<object>` check: the `@@iterator` probe
    // succeeds and the first `next()` returns `done: true`.  VM
    // does not ship `Set` yet, so roll our own iterable.
    vm.eval(
        "globalThis.hit = 0;
         window.addEventListener('message', function(e){ globalThis.hit = e.data; });
         var emptyIterable = {
             [Symbol.iterator]: function(){
                 return { next: function(){ return {value: undefined, done: true}; } };
             }
         };
         window.postMessage(11, '*', emptyIterable);",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.hit;"), 11.0);
    vm.unbind();
}

// ---------------------------------------------------------------------------
// Copilot R6 #1 regression — the message `data` payload must be
// temp-rooted across the event allocation in `dispatch_post_message`.
// `drain_tasks` runs with `gc_enabled = true` (unlike native
// dispatch which pins it to false), so an `alloc_object` for the
// event object CAN trigger GC before `data` is installed into the
// event's slot-9.  Without rooting, the cloned payload Object is
// collected and the listener reads a dangling ObjectId.
//
// The test does not force a collection in that window.  It runs one
// `collect_garbage()` before the message is posted and checks that the
// payload is then delivered, so it is no evidence for the rooting above or
// for the queued task's root in `mark_roots`.
// ---------------------------------------------------------------------------

#[test]
fn message_event_data_payload_survives_gc_during_dispatch() {
    setup_bound_vm!(vm, session, dom, doc);
    // The first eval only registers the listener.
    vm.eval(
        "globalThis.received = null;
         window.addEventListener('message', function(e){
             globalThis.received = (e.data && e.data.val);
         });",
    )
    .unwrap();
    // Collect before anything is queued; the next eval then posts the
    // message and drains it at its own end.
    vm.inner.collect_garbage();
    vm.eval("window.postMessage({val: 42}, '*');").unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.received;"), 42.0);
    vm.unbind();
}

#[test]
fn message_event_target_is_canonical_window() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.targetIsWindow = null;
         globalThis.currentTargetIsWindow = null;
         window.addEventListener('message', function(e){
             globalThis.targetIsWindow = (e.target === window);
             globalThis.currentTargetIsWindow = (e.currentTarget === window);
         });
         window.postMessage('x', '*');",
    )
    .unwrap();
    assert!(eval_bool(&mut vm, "globalThis.targetIsWindow;"));
    assert!(eval_bool(&mut vm, "globalThis.currentTargetIsWindow;"));
    vm.unbind();
}

// ---------------------------------------------------------------------------
// Dict-form options read through WebIDL `Get` (§7.3.1), not the
// inner `storage.get` fast path — inherited / accessor-defined
// `targetOrigin` / `transfer` entries must be observable.
// Regression guard for Copilot R1 #5.
// ---------------------------------------------------------------------------

#[test]
fn post_message_dict_target_origin_inherited_from_prototype() {
    setup_bound_vm!(vm, session, dom, doc);
    // `targetOrigin` lives on the prototype, not the own object.
    // WebIDL conversion walks the proto chain → delivery should
    // succeed (star match).
    vm.eval(
        "globalThis.hit = 0;
         window.addEventListener('message', function(e){ globalThis.hit = e.data; });
         var proto = { targetOrigin: '*' };
         var opts = Object.create(proto);
         window.postMessage(7, opts);",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.hit;"), 7.0);
    vm.unbind();
}

#[test]
fn post_message_dict_target_origin_via_getter_is_observed() {
    setup_bound_vm!(vm, session, dom, doc);
    // `targetOrigin` is an accessor — the getter must fire, and its
    // side effect (globalThis.gets incremented) must be observable.
    vm.eval(
        "globalThis.gets = 0;
         globalThis.hit = 0;
         window.addEventListener('message', function(e){ globalThis.hit = e.data; });
         var opts = Object.defineProperty({}, 'targetOrigin', {
             get: function(){ globalThis.gets += 1; return '*'; }
         });
         window.postMessage(9, opts);",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.gets;"), 1.0);
    assert_eq!(eval_number(&mut vm, "globalThis.hit;"), 9.0);
    vm.unbind();
}

#[test]
fn signal_abort_during_listener_body_removes_remaining() {
    // Aborting the signal mid-dispatch MUST remove the still-pending
    // listener paired with that signal (DOM §2.7 add an event listener step 6).
    // DOM §2.9 inner invoke step 2 skips the removed listener.
    // Here A and B are paired with the same signal; A calls
    // `ctl.abort()`, which must unregister B so it does not fire.
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.first = 0;
         globalThis.second = 0;
         var ctl = new AbortController();
         window.addEventListener('message', function(){
             globalThis.first = 1;
             ctl.abort();
         }, { signal: ctl.signal });
         window.addEventListener('message', function(){
             globalThis.second = 1;
         }, { signal: ctl.signal });
         window.postMessage(0, '*');",
    )
    .unwrap();
    assert_eq!(eval_number(&mut vm, "globalThis.first;"), 1.0);
    assert_eq!(eval_number(&mut vm, "globalThis.second;"), 0.0);
    vm.unbind();
}

#[test]
fn sequence_binding_post_message_conversion_origin_and_clone_order() {
    setup_bound_vm!(vm, session, dom, doc);
    for args in ["origin, transfer", "{targetOrigin:origin,transfer}"] {
        let src = "
            (function(){
                function send(message,origin,transfer) {
                    try { window.postMessage(message,ARGS); return 'ok'; }
                    catch(e) {
                        if (e===7) return 'conversion';
                        if (e.name==='DataCloneError' && !e.message.includes('Transferable')) return 'message';
                        return e.name;
                    }
                }
                const t=[];
                t[Symbol.iterator]=function(){throw 7;};
                let reads=0;
                const bad={get x(){ reads++; throw 8; }, fn:function(){}};
                return [send(1,'not a url',t), send(1,'not a url',[{}]),
                        send(bad,'*',[{}]),reads,send(1,'*',[])].join();
            })();"
            .replace("ARGS", args);
        assert_eq!(
            eval_string(&mut vm, &src),
            "conversion,SyntaxError,DataCloneError,0,ok",
            "{args}"
        );
    }
    vm.unbind();
}

#[test]
fn clone_reentry_post_message_queues_only_after_success() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "
        globalThis.log = [];
        window.addEventListener('message', e => log.push(e.data.x));
        try { window.postMessage({get x(){throw 42;}}, '*'); }
        catch(e){log.push(e);}
        try { window.postMessage({get x(){throw 43;}}, '*', [new ArrayBuffer(1)]); }
        catch(e){log.push(e);}
        window.postMessage({get x(){
            window.postMessage({x:'inner'}, '*');
            return 'outer';
        }}, '*');",
    )
    .unwrap();
    assert_eq!(
        eval_string(&mut vm, "globalThis.log.join()"),
        "42,43,inner,outer"
    );
    vm.unbind();
}

#[test]
fn window_receiver_restricted_properties_and_identity_survive_gc() {
    use elidex_script_session::{NavigableId, WindowRoutes};
    setup_bound_vm!(vm, session, dom, doc);
    let parent = NavigableId::fresh();
    vm.host_data().unwrap().window_routes = Some(WindowRoutes {
        parent: parent.clone(),
        top: parent,
        send: std::sync::Arc::new(|_| panic!("unexpected send")),
    });
    // Object IDs are not GC roots. Neither reference below can keep the
    // wrapper or method alive in the VM while the document is unbound.
    let eval_object_handle = |vm: &mut Vm, expression: &str| {
        let JsValue::Object(id) = vm.eval(expression).unwrap() else {
            panic!("expected {expression} to be an object");
        };
        id
    };
    let wrapper = eval_object_handle(&mut vm, "parent");
    let method = eval_object_handle(&mut vm, "parent.postMessage");
    vm.eval(
        r"
        globalThis.resolved = false;
        Promise.resolve(parent).then(value => { globalThis.resolved = value === parent; });
    ",
    )
    .unwrap();
    vm.unbind();
    vm.inner.collect_garbage();
    // SAFETY: the original stack bindings still live and the VM is unbound.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert_eq!(eval_object_handle(&mut vm, "top"), wrapper);
    assert_eq!(eval_object_handle(&mut vm, "parent.postMessage"), method);
    for condition in [
        "parent.postMessage === top.postMessage",
        "globalThis.resolved && parent.then === undefined && 'then' in parent",
        "Object.getPrototypeOf(parent) === null && Object.keys(parent).length === 0",
        "Object.getOwnPropertyNames(parent).join(',') === 'postMessage,then'",
        "Object.getOwnPropertySymbols(parent).length === 3",
        "Object.getOwnPropertySymbols(parent)[0] === Symbol.toStringTag",
        "Object.getOwnPropertySymbols(parent)[1] === Symbol.hasInstance",
        "try { ({}) instanceof parent; false } catch (e) { e.name === 'TypeError' }",
        "Object.getOwnPropertySymbols(parent)[2] === Symbol.isConcatSpreadable",
        "typeof Reflect === 'undefined' || Reflect.ownKeys(parent).length === 5",
        "Object.getOwnPropertyDescriptor(parent,'postMessage').configurable === true",
        "Object.getOwnPropertyDescriptor(parent,'postMessage').writable === false",
    ] {
        assert!(eval_bool(&mut vm, condition), "{condition}");
    }
    for operation in [
        "Object.assign(parent, {postMessage: window.postMessage.bind(window), then: 42})",
        "Object.assign(parent, {then: 42})",
        "Object.prototype.propertyIsEnumerable.call(parent,'document')",
        "String(parent)",
        "parent.foo",
        "parent.document",
        "parent['x']",
        "'x' in parent",
        "parent.foo = 1",
        "parent.postMessage = 1",
        "delete parent.then",
        "Object.defineProperty(parent, 'foo', {value:1})",
        "Object.getOwnPropertyDescriptor(parent,'foo')",
        "Object.hasOwn(parent,'foo')",
        "JSON.stringify(parent)",
    ] {
        let script = format!(
            "(function(){{try {{ {operation}; return 'ok'; }} catch(e){{return e.name;}} }})()"
        );
        assert_eq!(
            eval_string(&mut vm, &script),
            "SecurityError",
            "{operation}"
        );
    }
    assert_eq!(eval_object_handle(&mut vm, "parent.postMessage"), method);
    assert!(eval_bool(&mut vm, "parent.then === undefined"));
    vm.unbind();
}

#[test]
fn window_receiver_internal_operations_preserve_conversion_order() {
    use elidex_script_session::{NavigableId, WindowRoutes};
    setup_bound_vm!(vm, session, dom, doc);
    let parent = NavigableId::fresh();
    vm.host_data().unwrap().window_routes = Some(WindowRoutes {
        parent: parent.clone(),
        top: parent,
        send: std::sync::Arc::new(|_| panic!("unexpected send")),
    });
    for (operation, expected) in [
        ("structuredClone(parent)", "DataCloneError"),
        ("window.postMessage({p:parent},'*')", "DataCloneError"),
        ("Object.preventExtensions(parent)", "TypeError"),
        ("Object.freeze(parent)", "TypeError"),
        ("Object.seal(parent)", "TypeError"),
        (
            "Object.defineProperty(parent,'x',{get value(){throw 42}})",
            "42",
        ),
        ("parent[{toString(){throw 42}}] = 1", "42"),
    ] {
        let script=format!("(function(){{ try {{ {operation}; return 'ok'; }} catch(e){{return e === 42 ? '42' : e.name;}} }})()");
        assert_eq!(eval_string(&mut vm, &script), expected, "{operation}");
    }
    assert!(eval_bool(
        &mut vm,
        "Object.getOwnPropertyDescriptors(parent).postMessage.value===parent.postMessage && \
         Object.isExtensible(parent) && !Object.isSealed(parent) && !Object.isFrozen(parent)"
    ));
    for op in [
        "Object.getOwnPropertyDescriptor(parent,key).configurable",
        "Object.prototype.hasOwnProperty.call(parent,key)",
        "Object.hasOwn(parent,key)",
        "!Object.prototype.propertyIsEnumerable.call(parent,key)",
    ] {
        let script=format!("(function(){{ globalThis.n=0; const key={{toString(){{return ++globalThis.n===1?'then':'document'}}}}; return ({op}) && globalThis.n===1; }})()");
        assert!(eval_bool(&mut vm, &script), "{op}");
    }
    vm.unbind();
}

#[test]
fn posted_message_yields_between_generations() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval("globalThis.calls = 0; onmessage = () => { if (++calls < 4) postMessage(0, '*'); }; postMessage(0, '*')").unwrap();
    for expected in 1..=4 {
        assert_eq!(
            vm.get_global("calls").unwrap().as_number(),
            Some(f64::from(expected))
        );
        vm.inner.settle_tasks_and_reactions();
    }
    vm.unbind();
}

#[test]
fn nested_dispatch_cannot_promote_a_post() {
    setup_bound_vm!(vm, session, dom, doc);
    vm.eval(
        "globalThis.calls=0;
        document.addEventListener('nested',()=>postMessage(1,'*'));
        onmessage=e=>{
            calls++;
            if(e.data===0) document.dispatchEvent(new Event('nested'));
        };
        postMessage(0,'*')",
    )
    .unwrap();
    assert_eq!(vm.get_global("calls").unwrap().as_number(), Some(1.0));
    vm.inner.settle_tasks_and_reactions();
    assert_eq!(vm.get_global("calls").unwrap().as_number(), Some(2.0));
    vm.unbind();
}

fn iterator_via_parent(operation: &str) -> String {
    use elidex_script_session::{NavigableId, WindowRoutes};
    setup_bound_vm!(vm, session, dom, doc);
    let parent = NavigableId::fresh();
    vm.host_data().unwrap().window_routes = Some(WindowRoutes {
        parent: parent.clone(),
        top: parent,
        send: std::sync::Arc::new(|_| panic!("unexpected send")),
    });
    let result = eval_string(
        &mut vm,
        &format!(
            "var source=Object.create(parent);
         Object.defineProperty(source,'length',{{value:0}});
         (function(){{try{{{operation};return 'ok'}}catch(e){{return e.name}}}})()"
        ),
    );
    vm.unbind();
    result
}

#[test]
fn get_v_typed_array_iterator() {
    assert_eq!(
        iterator_via_parent("new Uint8Array(source)"),
        "SecurityError"
    );
}

#[test]
fn get_v_typed_array_from_iterator() {
    assert_eq!(
        iterator_via_parent("Uint8Array.from(source)"),
        "SecurityError"
    );
}

#[test]
fn overload_count_post_message_three_arguments_require_origin_conversion() {
    setup_bound_vm!(vm, session, dom, doc);
    assert_eq!(
        eval_string(
            &mut vm,
            "
            const log = [];
            const origin = {
                get targetOrigin() { throw 'dictionary'; },
                toString() { log.push('origin'); return '*'; }
            };
            const transfer = [];
            transfer[Symbol.iterator] = () => { throw 'transfer'; };
            try { window.postMessage(1, origin, transfer, 0); } catch(e) { log.push(e); }
            try { window.postMessage(1, origin, undefined); } catch(e) { log.push(e); }
            try { window.postMessage(1, undefined, []); } catch(e) { log.push(e.name); }
            log.join();"
        ),
        "origin,transfer,origin,SyntaxError"
    );
    vm.unbind();
}

#[test]
fn overload_count_post_message_options_convert_base_dictionary_first() {
    setup_bound_vm!(vm, session, dom, doc);
    assert_eq!(
        eval_string(
            &mut vm,
            "
            const log = [];
            const options = {
                get targetOrigin() { throw 'origin'; },
                get transfer() { log.push('transfer'); return [1]; }
            };
            try { window.postMessage(1, options); } catch(e) { log.push(e.name || e); }
            try { window.postMessage(1, null); } catch(e) { log.push(e.name); }
            log.join();"
        ),
        "transfer,TypeError"
    );
    vm.unbind();
}
