use super::{after, during};

#[test]
fn inserted_inline_script_sees_append_before_execution_and_replacement_after() {
    assert_eq!(
        during(
            "globalThis.obs = new MutationObserver(() => {});
         obs.observe(x,{childList:true});
         globalThis.a = document.createElement('script');
         a.textContent = 'say(obs.takeRecords().length)';
         globalThis.b = a.cloneNode(true);",
            "x.append(a); x.replaceChildren(b); say(obs.takeRecords().length);"
        ),
        "1,0,1"
    );
}

#[test]
fn only_the_inner_record_is_visible_to_the_reentrant_script() {
    assert_eq!(
        during(
            "globalThis.obs = new MutationObserver(() => {});
             obs.observe(x, {childList:true});
             obs.observe(y, {childList:true});
             globalThis.s = document.createElement('script');
             s.textContent = 'y.replaceChildren(document.createElement(\"b\")); say(obs.takeRecords().map(r => r.target.id).join())';
             hooks['y.in'] = () => say(obs.takeRecords().map(r => r.target.id).join());",
            "x.replaceChildren(s,y);"
        ),
        "y,y.in,x,y.in>"
    );
}

#[test]
fn transient_observation_precedes_scripts_but_replacement_matching_follows_them() {
    for replace in [
        "x.replaceChild(s,old)",
        "old.replaceWith(s)",
        "x.replaceChildren(s)",
    ] {
        for (reset, expected) in [
            ("", "attributes,childList"),
            (
                "obs.disconnect(); obs.observe(x,{subtree:true,attributes:true,childList:true});",
                "childList",
            ),
        ] {
            assert_eq!(
                during(
                    &format!(
                        "globalThis.old = document.createElement('span');
                 x.append(old);
                 globalThis.obs = new MutationObserver(() => {{}});
                 obs.observe(x,{{subtree:true,attributes:true,childList:true}});
                 globalThis.s = document.createElement('script');
                 s.textContent = \"{reset} old.setAttribute('a','1')\";"
                    ),
                    &format!("{replace}; say(obs.takeRecords().map(r => r.type).join())")
                ),
                expected,
                "{replace} {reset}"
            );
        }
    }
}

#[test]
fn transient_cleanup_can_reserve_the_observer_microtask_before_a_promise() {
    for (initial, subtree, expected) in [("", false, "P,M"), ("x.append('old')", true, "M,P")] {
        assert_eq!(
            after(
                &format!(
                    "{initial}; globalThis.obs = new MutationObserver(() => say('M'));
             obs.observe(x,{{childList:true,subtree:{subtree}}});
             globalThis.s = document.createElement('script');
             s.textContent = \"Promise.resolve().then(() => say('P'))\";"
                ),
                "x.replaceChildren(s);"
            ),
            expected
        );
    }
}

fn guest_replacement(body: &str, start: bool) -> String {
    let script = "say(mo.takeRecords().length)";
    let entry = if start { "(start $run)" } else { "" };
    let bytes = wat::parse_str(format!(
        r#"(module
        (import "elidex" "get_document" (func $doc (result i64)))
        (import "elidex" "query_selector" (func $find (param i64 i32 i32) (result i64)))
        (import "elidex" "set_text_content" (func $set (param i64 i32 i32)))
        (import "elidex" "remove_child" (func $remove (param i64 i64)))
        (memory (export "memory") 1)
        (data (i32.const 0) "script{script}")
        (func $run (export "run") (local $s i64)
            (local.set $s (call $find (call $doc) (i32.const 0) (i32.const 6)))
            (call $set (local.get $s) (i32.const 6) (i32.const {}))
            {body})
        {entry})"#,
        script.len()
    ))
    .unwrap();
    format!(
        "const s = document.createElement('script');
        document.body.append(s);
        globalThis.mo = new MutationObserver(() => say('unexpected'));
        mo.observe(s, {{childList:true}});
        globalThis.mod = new WebAssembly.Module(new Uint8Array({bytes:?}));"
    )
}

#[test]
fn guest_replacement_survives_an_unsuccessful_or_empty_write() {
    for action in [
        "(call $remove (local.get $s) (local.get $s))",
        "(call $set (call $doc) (i32.const 0) (i32.const 0))",
    ] {
        for end in ["", "unreachable"] {
            assert_eq!(
                during(
                    &guest_replacement(&format!("{action} {end}"), false),
                    "try { new WebAssembly.Instance(mod).exports.run(); } catch (_) {}
                 say(mo.takeRecords().length);"
                ),
                "0,1",
                "{action} {end}"
            );
        }
    }
}

#[test]
fn guest_replacement_survives_reentry_during_promise_resolution() {
    assert_eq!(
        during(
            &guest_replacement("", true),
            "Object.defineProperty(WebAssembly.Instance.prototype, 'then', {
            get() { y.replaceChildren('x'); say('getter'); }
        });
        WebAssembly.instantiate(mod);
        say(mo.takeRecords().length);"
        ),
        "getter,0,1"
    );
}
