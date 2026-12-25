//! `StaticRange.prototype.isValid()` (a VM-defined exposure of DOM §5.5
//! *valid*) across the brackets the shell drives the engine in.
use super::*;

#[test]
fn static_range_validity_outlives_the_bracket_that_made_it() {
    let mut result = build_pipeline_interactive("<p id=t>ab</p>", "");
    let made = result.eval_script(
        "var t = document.getElementById('t'); \
         globalThis.sr = new StaticRange({startContainer: t, startOffset: 0, \
                                          endContainer: t, endOffset: 1}); \
         t.setAttribute('data-made', sr.isValid()); \
         t.addEventListener('click', () => t.setAttribute('data-handler', sr.isValid()));",
    );
    assert!(made.outcome.is_ok(), "{:?}", made.outcome);
    let later = result
        .eval_script("document.getElementById('t').setAttribute('data-later', sr.isValid());");
    assert!(later.outcome.is_ok(), "{:?}", later.outcome);
    let target = find_by_id(&result, "p", "t").expect("p#t");
    simulate_click(&mut result, target);

    let attributes = result
        .dom
        .world()
        .get::<&elidex_ecs::Attributes>(target)
        .unwrap();
    let read = ["data-made", "data-later", "data-handler"]
        .map(|name| attributes.get(name).and_then(|v| v.as_scalar()));
    assert_eq!(read, [Some("true"); 3]);
}
