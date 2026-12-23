//! DOM §2.9 dispatch and §4.5 Document's get the parent.
#![cfg(feature = "engine")]
use super::tests_dispatch_event::eval_tree_string;

fn order(kind: &str, bubbles: bool) -> String {
    eval_tree_string(&format!(
        r"
        const log=[];
        function pair(node, name) {{
            node.addEventListener('{kind}', () => log.push(name+'-cap'), true);
            node.addEventListener('{kind}', () => log.push(name+'-bub'));
        }}
        pair(window,'w'); pair(document,'d'); pair(body,'b');
        body.dispatchEvent(new Event('{kind}', {{bubbles:{bubbles}}}));
        log.join(' ');
    "
    ))
}

#[test]
fn click_and_keydown_cross_the_document() {
    for kind in ["click", "keydown"] {
        assert_eq!(
            order(kind, true),
            "w-cap d-cap b-cap b-bub d-bub w-bub",
            "{kind}"
        );
    }
}

#[test]
fn composed_path_includes_window() {
    assert_eq!(
        eval_tree_string(
            r"
        let result='';
        body.addEventListener('click',e=>{
            const p=e.composedPath();
            result=[p.length,p[0]===body,p[1]===html,p[2]===document,p[3]===window].join(',');
        });
        body.dispatchEvent(new Event('click',{bubbles:true}));
        result;
    "
        ),
        "4,true,true,true,true"
    );
}

#[test]
fn window_observes_target_and_phase() {
    assert_eq!(
        eval_tree_string(
            r"
        const log=[];
        function record(e){log.push([e.currentTarget===window,e.target===body,e.eventPhase].join(','));}
        window.addEventListener('click',record,true);
        window.addEventListener('click',record);
        body.dispatchEvent(new Event('click',{bubbles:true}));
        log.join('|');
    "
        ),
        "true,true,1|true,true,3"
    );
}

#[test]
fn capture_reaches_window_for_non_bubbling_events() {
    assert_eq!(order("click", false), "w-cap d-cap b-cap b-bub");
}

#[test]
fn load_stops_at_document_and_direct_window_load_runs_once() {
    assert_eq!(
        eval_tree_string(
            r"
        const log=[];
        window.addEventListener('load',e=>log.push('w',e.composedPath().length,e.composedPath()[0]===window),true);
        document.addEventListener('load',()=>log.push('d'),true);
        el.dispatchEvent(new Event('load',{bubbles:true}));
        window.dispatchEvent(new Event('load'));
        log.join(',');
    "
        ),
        "d,w,1,true"
    );
}

#[test]
fn only_composed_click_crosses_shadow_root() {
    assert_eq!(
        eval_tree_string(
            r"
        const host=document.createElement('div'); body.appendChild(host);
        const root=host.attachShadow({mode:'open'});
        const inner=document.createElement('span'); root.appendChild(inner);
        const log=[];
        window.addEventListener('click',e=>{
            const p=e.composedPath();
            log.push([e.composed,e.target===host,p.length,p[0]===inner,p[1]===root,p[2]===host,p[3]===body,p[4]===html,p[5]===document,p[6]===window].join(','));
        });
        inner.dispatchEvent(new Event('click',{bubbles:true}));
        inner.dispatchEvent(new Event('click',{bubbles:true,composed:true}));
        log.join('|');
    "
        ),
        "true,true,7,true,true,true,true,true,true,true"
    );
}

// Characterize the current exposure independently of order. DOM §2.2
// composedPath steps 7–16 still need to hide closed internals from this
// outside listener (#11-shadow-slot-assignment-flat-tree).
#[test]
fn shadow_path_membership_before_closed_tree_filtering() {
    for mode in ["open", "closed"] {
        assert_eq!(
            eval_tree_string(&format!(
                r"
                const host=document.createElement('div'); body.appendChild(host);
                const root=host.attachShadow({{mode:'{mode}'}});
                const inner=document.createElement('span'); root.appendChild(inner);
                let result='';
                document.addEventListener('click', e=>{{
                    const p=e.composedPath();
                    result=[e.target===host,p.includes(inner),p.includes(root),p.includes(host)].join(',');
                }});
                inner.dispatchEvent(new Event('click',{{bubbles:true,composed:true}}));
                result;
            "
            )),
            "true,true,true,true",
            "{mode}"
        );
    }
}

#[test]
fn window_capture_can_stop_the_dispatch() {
    for (method, want) in [
        ("stopPropagation", "w1,w2"),
        ("stopImmediatePropagation", "w1"),
    ] {
        assert_eq!(
            eval_tree_string(&format!(
                r"
            const log=[];
            window.addEventListener('click',e=>{{log.push('w1');e.{method}();}},true);
            window.addEventListener('click',()=>log.push('w2'),true);
            document.addEventListener('click',()=>log.push('d'),true);
            body.addEventListener('click',()=>log.push('b'));
            body.dispatchEvent(new Event('click',{{bubbles:true}}));
            log.join(',');
        "
            )),
            want
        );
    }
}

#[test]
fn direct_window_event_has_one_item() {
    assert_eq!(
        eval_tree_string(
            r"
        const log=[];
        window.addEventListener('resize',e=>log.push(e.eventPhase,e.composedPath().length,e.composedPath()[0]===window));
        window.dispatchEvent(new Event('resize',{bubbles:true}));
        log.join(',');
    "
        ),
        "2,1,true"
    );
}

#[test]
fn detached_tree_and_inert_document_have_no_window() {
    assert_eq!(
        eval_tree_string(
            r"
        const log=[];
        const doc=new DOMParser().parseFromString('<body></body>','text/html');
        const outer=document.createElement('div'), inner=document.createElement('i');
        outer.appendChild(inner);
        window.addEventListener('click',()=>log.push('w'),true);
        doc.addEventListener('click',e=>{const p=e.composedPath();log.push(p[p.length-1]===doc);});
        outer.addEventListener('click',e=>{const p=e.composedPath();log.push(p[p.length-1]===outer);});
        doc.body.dispatchEvent(new Event('click',{bubbles:true}));
        inner.dispatchEvent(new Event('click',{bubbles:true}));
        log.join(',');
    "
        ),
        "true,true"
    );
}

#[test]
fn document_ready_and_form_submit_bubble_to_window() {
    assert_eq!(
        eval_tree_string(
            r"
        const form=document.createElement('form'); body.appendChild(form);
        const log=[];
        window.addEventListener('DOMContentLoaded',e=>log.push(e.target===document,e.eventPhase));
        window.addEventListener('submit',e=>log.push(e.target===form,e.eventPhase));
        document.dispatchEvent(new Event('DOMContentLoaded',{bubbles:true}));
        form.dispatchEvent(new Event('submit',{bubbles:true,cancelable:true}));
        log.join(',');
    "
        ),
        "true,3,true,3"
    );
}
