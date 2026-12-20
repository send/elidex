//! Scripts that markup setters create count as started (HTML §13.2.6.4.4, a
//! start tag "script", step 5), wherever the page puts them or a clone of them.

#![cfg(feature = "engine")]

use elidex_ecs::ScriptState;

use super::super::test_helpers::with_page;

#[test]
fn scripts_from_markup_setters_count_as_started() {
    with_page(|vm| {
        vm.eval(
            "const m = '<p><script>globalThis.ran = true</script></p>';
             const add = () => document.body.appendChild(document.createElement('div'));
             add().innerHTML = m;
             add().outerHTML = m;
             add().setHTMLUnsafe(m);
             document.body.append(...[...document.querySelectorAll('script')]
                 .flatMap(s => [s, s.cloneNode(true)]));",
        )
        .expect("setters");
        let dom = vm.inner.host_data.as_deref().unwrap().dom_shared();
        let scripts = dom.query_by_tag("script");
        assert_eq!(scripts.len(), 6);
        for script in scripts {
            let state = dom.world().get::<&ScriptState>(script).expect("marked");
            assert!(state.already_started);
        }
    });
}
