//! A page script's top-level `this` is the global object (ECMA-262 §16.1.6).
use super::*;

#[test]
fn inline_script_wrapper_over_top_level_this_defines_a_global() {
    let result = build_pipeline_interactive(
        "<div id=out></div><script>\
         (function (root, factory) { root.Lib = factory(); })(this, function () { return 'ok'; });\
         document.getElementById('out').setAttribute('data-lib', Lib);\
         </script>",
        "",
    );
    let out = find_by_id(&result, "div", "out").expect("should find div#out");
    let attributes = result
        .dom
        .world()
        .get::<&elidex_ecs::Attributes>(out)
        .unwrap();
    assert_eq!(
        attributes.get("data-lib").and_then(|v| v.as_scalar()),
        Some("ok")
    );
}

// HTML §4.12.1.1, execute the script element, step 6 (classic).
#[test]
fn parser_script_current_element_is_scoped_to_execution() {
    let mut result = build_pipeline_interactive(
        r"<!doctype html><body><div id=out></div>
        <script id=first>
            const out = document.getElementById('out');
            const first = document.getElementById('first');
            first.addEventListener('test', () => out.setAttribute('sync', String(document.currentScript === first)));
            first.dispatchEvent(new Event('test'));
            Promise.resolve().then(() => out.setAttribute('job', String(document.currentScript === first)));
            first.remove();
            out.setAttribute('self', String(document.currentScript === first));
            setTimeout(() => out.setAttribute('timer', String(document.currentScript)), 0);
            throw 1;
        </script>
        <div><template shadowrootmode=open><script>
            out.setAttribute('shadow', String(document.currentScript));
        </script></template></div>
        <script id=last>
            out.setAttribute('next', String(document.currentScript === document.getElementById('last')));
        </script>",
        "",
    );
    let _ = result.pump_host_turn();
    let out = find_by_id(&result, "div", "out").unwrap();
    for (name, expected) in [
        ("self", "true"),
        ("sync", "true"),
        ("job", "true"),
        ("shadow", "null"),
        ("next", "true"),
        ("timer", "null"),
    ] {
        assert_eq!(
            result.dom.get_attribute(out, name).unwrap(),
            expected,
            "{name}"
        );
    }
}
