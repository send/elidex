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
