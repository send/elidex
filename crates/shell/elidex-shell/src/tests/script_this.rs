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
