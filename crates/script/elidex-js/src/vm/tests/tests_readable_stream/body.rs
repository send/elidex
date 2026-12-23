//! Body integration: `Response.body`, body-input rejection on
//! `new Request`, `Blob.prototype.stream()`, and stream-level
//! invariants for the body adapter (post-close enqueue, double
//! close, reader.closed resolve/reject).

use crate::vm::value::JsValue;
use crate::vm::Vm;

use super::{eval_global_bool, eval_global_string};

// ---------------------------------------------------------------------------
// Body integration: Response.body
// ---------------------------------------------------------------------------

#[test]
fn response_body_returns_readable_stream() {
    let source = r#"
        const r = new Response("hello");
        globalThis.result = r.body instanceof ReadableStream;
    "#;
    assert!(eval_global_bool(source, "result"));
}

#[test]
fn response_body_identity_preserved_across_reads() {
    let source = r#"
        const r = new Response("hello");
        globalThis.result = r.body === r.body;
    "#;
    assert!(eval_global_bool(source, "result"));
}

#[test]
fn response_body_chunks_uint8array() {
    let source = r#"
        const r = new Response("hi");
        const reader = r.body.getReader();
        reader.read().then(v => {
            globalThis.result = v.value instanceof Uint8Array && v.value.length === 2;
        });
    "#;
    assert!(eval_global_bool(source, "result"));
}

#[test]
fn body_getter_preserves_json_and_independent_clones() {
    for ctor in [
        "new Response('42')",
        "new Request('https://example.com/', {method:'POST',body:'42'})",
    ] {
        let source = format!(
            r"
            const r={ctor}, first=r.body;
            const fresh=!r.bodyUsed && first===r.body;
            const copy=r.clone(), second=r.body;
            const branched=first.locked && second!==first && !second.locked && !copy.bodyUsed;
            if(r.body)r.json().then(x=>copy.text().then(y=>{{
                globalThis.result=fresh && branched && x===42 && y==='42' &&
                    r.bodyUsed && second===r.body && second.locked && copy.bodyUsed;
            }}));
        "
        );
        assert!(eval_global_bool(&source, "result"), "{ctor}");
    }
}

#[test]
fn getter_then_mixin_drains_the_same_stream() {
    assert!(eval_global_bool(
        r"
        let r=new Response('hi'),s=r.body;
        r.text().then(x=>r.text().then(()=>{},e=>{
            globalThis.result=x==='hi' && e instanceof TypeError && r.body===s && s.locked;
        }));
    ",
        "result"
    ));
}

#[test]
fn lock_release_read_and_cancel_have_separate_effects() {
    for ctor in [
        "new Response('')",
        "new Request('https://example.com/',{method:'POST',body:'x'})",
    ] {
        let source = format!(
            r"
            const r={ctor}, s=r.body, reader=s.getReader();
            let locked=false;try{{r.clone()}}catch(e){{locked=e instanceof TypeError}}
            const fresh=!r.bodyUsed;reader.releaseLock();
            const copy=r.clone();
            r.body.getReader().read();
            copy.body.cancel();
            globalThis.result=fresh && locked && r.bodyUsed && copy.bodyUsed;
        "
        );
        assert!(eval_global_bool(&source, "result"), "{ctor}");
    }
}

#[test]
fn null_body_can_be_read_twice() {
    assert!(eval_global_bool(
        r"
        const r=new Response();
        r.text().then(()=>r.text()).then(t=>{globalThis.result=t==='' && !r.bodyUsed && r.body===null});
    ",
        "result"
    ));
}

#[test]
fn stream_alone_keeps_queued_bytes_alive() {
    let mut vm = Vm::new();
    vm.eval("globalThis.s=new Response('hi').body;").unwrap();
    vm.inner.collect_garbage();
    vm.eval("s.getReader().read().then(r=>{globalThis.result=r.value[0]===104});")
        .unwrap();
    assert!(matches!(
        vm.get_global("result"),
        Some(JsValue::Boolean(true))
    ));
}

#[test]
fn request_constructor_reads_published_bytes() {
    assert_eq!(
        eval_global_string(
            r"
        const r=new Request('https://example.com/',{method:'POST',body:'hello'});
        r.body;new Request(r).text().then(t=>{globalThis.result=t});
    ",
            "result"
        ),
        "hello"
    );
}

// ---------------------------------------------------------------------------
// Body input rejection
// ---------------------------------------------------------------------------

#[test]
fn new_request_with_readable_stream_body_throws() {
    let mut vm = Vm::new();
    let result = vm.eval(
        r#"
        const s = new ReadableStream();
        new Request("https://example.com/", {method: "POST", body: s});
        "#,
    );
    assert!(
        result.is_err(),
        "expected TypeError on ReadableStream body input"
    );
}

// ---------------------------------------------------------------------------
// Blob.prototype.stream()
// ---------------------------------------------------------------------------

#[test]
fn blob_stream_returns_readable_stream() {
    let source = r#"
        const b = new Blob(["chunk"]);
        globalThis.result = b.stream() instanceof ReadableStream;
    "#;
    assert!(eval_global_bool(source, "result"));
}

#[test]
fn blob_stream_emits_uint8array_chunk() {
    let source = r#"
        const b = new Blob(["abc"]);
        const reader = b.stream().getReader();
        reader.read().then(v => {
            globalThis.result = v.value instanceof Uint8Array && v.value.length === 3;
        });
    "#;
    assert!(eval_global_bool(source, "result"));
}

#[test]
fn blob_stream_independent_per_call() {
    // Blob is immutable; stream() returns a fresh stream each
    // call.  Two streams should not collide on locked-state.
    let source = r#"
        const b = new Blob(["x"]);
        const s1 = b.stream();
        const s2 = b.stream();
        globalThis.result = s1 !== s2;
    "#;
    assert!(eval_global_bool(source, "result"));
}

// ---------------------------------------------------------------------------
// Stream-level invariants
// ---------------------------------------------------------------------------

#[test]
fn enqueue_after_close_throws() {
    let mut vm = Vm::new();
    let result = vm.eval(
        r#"
        new ReadableStream({
            start(c) {
                c.close();
                c.enqueue("late");
            }
        });
        "#,
    );
    assert!(result.is_err());
}

#[test]
fn double_close_throws() {
    let mut vm = Vm::new();
    let result = vm.eval(
        r"
        new ReadableStream({
            start(c) {
                c.close();
                c.close();
            }
        });
        ",
    );
    assert!(result.is_err());
}

#[test]
fn release_lock_then_get_reader_again_works() {
    let source = r"
        const s = new ReadableStream();
        s.getReader().releaseLock();
        const r2 = s.getReader();
        globalThis.result = r2 instanceof ReadableStreamDefaultReader;
    ";
    assert!(eval_global_bool(source, "result"));
}

#[test]
fn reader_closed_resolves_on_close() {
    let source = r#"
        let ctrl;
        const s = new ReadableStream({ start(c) { ctrl = c; } });
        const r = s.getReader();
        r.closed.then(_ => { globalThis.result = "ok"; });
        ctrl.close();
    "#;
    assert_eq!(eval_global_string(source, "result"), "ok");
}

#[test]
fn reader_closed_rejects_on_error() {
    let source = r#"
        let ctrl;
        const s = new ReadableStream({ start(c) { ctrl = c; } });
        const r = s.getReader();
        r.closed.then(_ => {}, e => { globalThis.result = e; });
        ctrl.error("boom");
    "#;
    assert_eq!(eval_global_string(source, "result"), "boom");
}

#[test]
fn handover_request_consumes_source_once() {
    for expose in ["", "q.body;"] {
        let source = format!(
            r"
            const q=new Request('https://example.com/',{{method:'POST',body:'x'}});
            {expose}
            const b=new Request(q);
            const moved=q.bodyUsed && q.body.locked;
            b.text().then(x=>q.text().then(()=>{{globalThis.result=false}},
                e=>{{globalThis.result=moved && x==='x' && e instanceof TypeError}}));
        "
        );
        assert!(eval_global_bool(&source, "result"), "{expose}");
    }
}

#[test]
fn handover_request_override_skips_locked_input() {
    assert!(eval_global_bool(
        r"
        const q=new Request('https://example.com/',{method:'POST',body:'x'});
        const reader=q.body.getReader();
        const b=new Request(q,{body:'y'});
        reader.releaseLock();
        q.text().then(x=>b.text().then(y=>{globalThis.result=x==='x' && y==='y'}));
    ",
        "result"
    ));
}
