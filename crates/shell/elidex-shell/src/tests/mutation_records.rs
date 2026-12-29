//! Mutation records that the shell buffers and delivers.

use super::*;

/// One delivery is one checkpoint: the microtasks of the first observer's
/// callback run after the second observer (DOM §4.3 *notify mutation
/// observers* is one microtask).
#[test]
fn two_observers_of_a_buffered_mutation_share_a_checkpoint() {
    let mut p = build_pipeline_interactive("<div></div>", "");
    let result = p.eval_script(
        "globalThis.log = [];
         const div = document.querySelector('div');
         globalThis.observers = ['a', 'b'].map((name) => {
             const o = new MutationObserver(() => {
                 log.push(name);
                 queueMicrotask(() => log.push('micro ' + name));
             });
             o.observe(div, { attributes: true });
             return o;
         });",
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    let div = p.dom.query_by_tag("div")[0];
    p.session
        .record_mutation(elidex_script_session::Mutation::SetAttribute {
            entity: div,
            name: "title".into(),
            value: "t".into(),
        });
    re_render(&mut p);
    let result =
        p.eval_script("if (log.join() !== 'a,b,micro a,micro b') throw Error(log.join());");
    assert!(result.error.is_none(), "{:?}", result.error);
}

#[test]
fn slotchange_parser_signals_finish_before_initial_scripts() {
    let html = "<div id='host'><template shadowrootmode='open'><slot></slot></template><span></span></div>";
    let empty = build_pipeline_interactive(html, "");
    assert!(!empty.dom.has_signal_slots());
    let mut page = build_pipeline_interactive(
        &format!(
            r"{html}<script>
        var host = document.getElementById('host'), count = 0;
        var slot = host.shadowRoot.firstChild;
        slot.addEventListener('slotchange', () => count++);
    </script>"
        ),
        "",
    );
    let result = page.eval_script("if (count !== 0 || slot.assignedNodes().length !== 1) throw Error('initial'); host.appendChild(document.createElement('i'));");
    assert!(result.error.is_none(), "{:?}", result.error);
    for renders in 0..=2 {
        if renders > 0 {
            re_render(&mut page);
        }
        assert!(!page.dom.has_signal_slots());
        let result = page.eval_script("if (count !== 1) throw Error('append');");
        assert!(result.error.is_none(), "{:?}", result.error);
    }
}
