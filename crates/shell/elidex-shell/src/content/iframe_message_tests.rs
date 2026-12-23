//! HTML §9.3.3. Observe both recipients through the shell's normal message pump.
use super::test_support::{
    base, build_test_content_state_with_url, iframe_entity, probe_attr, serve_page,
};
use super::{event_loop, iframe};
use elidex_script_session::HostDriver;
use std::time::{Duration, Instant};

const OBSERVER: &str = r#"<div id="log" data-seen=""></div><script>
window.addEventListener("message", function(e) {
    var log = document.getElementById("log");
    var item = e.data;
    if (item === "bound-origin") item += ":" + e.origin + ":" + (e.source === null);
    log.setAttribute("data-seen", log.getAttribute("data-seen") + item + ";");
});
</script>"#;

// The child is always https://example.com. Only the embedding page varies.
// Report the child's own log via an explicit parent call on a subsequent turn.
const CHILD: &str = r#"<script>
globalThis.seen = "";
window.addEventListener("message", function(e) { globalThis.seen += e.data + ","; });
window.postMessage("star", "*");
window.postMessage("slash", "/");
window.postMessage("url", "https://example.com");
self.postMessage("self", "*");
frames.postMessage("frames", "*");
parent.postMessage("parent", "*");
top.postMessage("top", "*");
setTimeout(function() {
    parent.postMessage("child=" + globalThis.seen + ":" + (window === self && self === frames) +
        ":" + (parent !== window) + ":" + (parent === top) + ":end", "*");
}, 0);
</script>"#;

#[test]
fn window_receiver_top_level_aliases() {
    let (mut state, _browser) = build_test_content_state_with_url(OBSERVER, base());
    let result = state.pipeline.eval_script(
        r#"
        if (window !== parent || parent !== top || self !== window || frames !== self)
            throw new Error("top level identity");
        window.postMessage("star", "*");
        window.postMessage("slash", "/");
        window.postMessage("url", "https://example.com");
        self.postMessage("self", "*");
        frames.postMessage("frames", "*");
        parent.postMessage("parent", "*");
        top.postMessage("top", "*");
    "#,
    );
    assert!(result.outcome.is_ok(), "{:?}", result.error);
    assert_eq!(
        probe_attr(&state.pipeline, "log", "data-seen").as_deref(),
        Some("star;slash;url;self;frames;parent;top;")
    );
}

fn child_report(threaded: bool, nested: bool, html: &'static str) -> String {
    let parent = if threaded {
        url::Url::parse("https://outer.example/").unwrap()
    } else {
        base()
    };
    let (mut state, _browser) = build_test_content_state_with_url(OBSERVER, parent);
    // For depth two, model the intermediate document with no reachable
    // grandparent. A top-directed message must never be retargeted here.
    if nested {
        state.pipeline.runtime.set_iframe_depth(1);
    }
    let url = base().join("child").unwrap();
    serve_page(&mut state, &url, html);
    let result = state.pipeline.eval_script(
        "var f=document.createElement('iframe'); f.src='https://example.com/child'; document.body.appendChild(f);"
    );
    assert!(result.outcome.is_ok(), "{:?}", result.error);
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let entry = state.iframes.get(iframe_entity(&state)).unwrap();
    assert_eq!(
        matches!(&entry.handle, iframe::IframeHandle::OutOfProcess(_)),
        threaded
    );

    let mut last_frame = Instant::now();
    let deadline = last_frame + Duration::from_secs(5);
    let mut log = String::new();
    while !log.contains(":end;") && Instant::now() < deadline {
        assert!(event_loop::pump_turn(&mut state, &mut last_frame).is_continue());
        log = probe_attr(&state.pipeline, "log", "data-seen").unwrap();
    }
    state.iframes.shutdown_all();
    assert!(log.contains(":end;"), "missing child report: {log}");
    log
}

fn check_child(threaded: bool, nested: bool) {
    let log = child_report(threaded, nested, CHILD);
    let expected = if nested {
        "parent;child=star,slash,url,self,frames,:true:true:false:end;"
    } else {
        "parent;top;child=star,slash,url,self,frames,:true:true:true:end;"
    };
    assert_eq!(log, expected);
}

#[test]
fn window_receiver_same_origin() {
    check_child(false, false);
}

#[test]
fn window_receiver_cross_origin() {
    check_child(true, false);
}

#[test]
fn window_receiver_nested_same_origin() {
    check_child(false, true);
}

#[test]
fn window_receiver_nested_cross_origin() {
    check_child(true, true);
}

// HTML §7.2.1.3.2. Same-origin access is intentionally restricted until
// #11-windowproxy-browsing-context supplies a full same-agent WindowProxy.
const READ_PARENT: &str = r#"<script>
window.foo = "child";
function read(key) {
    try { return parent[key] === window[key] ? "own" : "other"; }
    catch (e) { return e.name; }
}
parent.postMessage(read("document") + ":" + read("foo") + ":end", "*");
</script>"#;

#[test]
fn window_receiver_cross_origin_parent_rejects_reads() {
    assert_eq!(
        child_report(true, false, READ_PARENT),
        "SecurityError:SecurityError:end;"
    );
}

#[test]
fn window_receiver_same_origin_parent_is_restricted_for_now() {
    assert_eq!(
        child_report(false, false, READ_PARENT),
        "SecurityError:SecurityError:end;"
    );
}

#[test]
fn window_receiver_borrowed_and_bound_methods() {
    let html = r#"<script>
        globalThis.seen = "";
        var reads = 0, errors = 0;
        window.addEventListener("message", e => { globalThis.seen += e.data; });
        var ordinary = window.postMessage;
        var remote = parent.postMessage;
        ordinary("a","*");
        ordinary.call(null,"b",{targetOrigin:"*"});
        ordinary.call(undefined,"c","*");
        ordinary.call(parent,"borrowed",{targetOrigin:"*"});
        remote("detached","*");
        remote.call(window,"bound","*");
        try { ordinary.call({}, "bad", {get targetOrigin(){ reads++; return "*"; }}); }
        catch(e) { if (e.name === "TypeError") errors++; }
        try { ordinary.call({}, "bad","*"); }
        catch(e) { if (e.name === "TypeError") errors++; }
        setTimeout(function() { parent.postMessage(globalThis.seen+":"+reads+":"+errors+":end","*"); },0);
    </script>"#;
    for threaded in [false, true] {
        assert_eq!(
            child_report(threaded, false, html),
            "borrowed;detached;bound;abc:0:2:end;"
        );
    }
}

#[test]
fn window_receiver_bind_and_target_origin_at_parent() {
    let html = r#"<script>
        var original = parent.postMessage;
        try {
            Object.assign(parent, {postMessage: window.postMessage.bind(window), then: 42});
            throw new Error("assign succeeded");
        } catch (e) {
            if (e.name !== "SecurityError") throw e;
        }
        if (original !== parent.postMessage || parent.then !== undefined)
            throw new Error("changed descriptor");
        parent.postMessage("drop", "/");
        parent.postMessage("drop-url", "https://elsewhere.example");
        window.postMessage.bind(parent)("bound-origin", "https://outer.example");
        parent.postMessage.bind(window)("marker:end", "*");
    </script>"#;
    assert_eq!(
        child_report(true, false, html),
        "bound-origin:https://example.com:true;marker:end;"
    );
}

#[test]
fn second_message_reaches_embedded_documents_without_input() {
    for threaded in [false, true] {
        let log = child_report(
            threaded,
            false,
            r#"<script>
            onmessage = e => {
                if (e.data === 0) postMessage(1, '*');
                else parent.postMessage('hop:end', '*');
            };
            postMessage(0, '*');
        </script>"#,
        );
        assert_eq!(log, "hop:end;");
    }
}
