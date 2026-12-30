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

// DOM §2.2 composedPath steps 7–16.
#[test]
fn outside_listener_sees_only_open_internals() {
    for (mode, expected) in [
        ("open", "true,true,true,true"),
        ("closed", "true,false,false,true"),
    ] {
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
            expected,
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

#[test]
fn internal_mouse_transition_cannot_be_stopped_by_window() {
    assert_eq!(
        eval_tree_string(
            r"
const h = document.createElement('div');
document.body.appendChild(h);
const root = h.attachShadow({mode:'open'});
const a = document.createElement('i'), b = document.createElement('i');
root.appendChild(a); root.appendChild(b);
let hits = 0;
window.addEventListener('mouseover', e => e.stopPropagation(), true);
a.addEventListener('mouseover', () => hits++);
a.dispatchEvent(new MouseEvent('mouseover', {composed:true, bubbles:true, relatedTarget:b}));
String(hits);
"
        ),
        "1"
    );
}

#[test]
fn window_capture_cannot_change_document_target() {
    assert_eq!(
        eval_tree_string(
            r"
const h = document.createElement('div'), a = document.createElement('i');
document.body.appendChild(h); document.body.appendChild(a);
const root = h.attachShadow({mode:'open'});
let seen;
window.addEventListener('x', () => root.appendChild(a), true);
document.addEventListener('x', e => { seen = e.target; }, true);
a.dispatchEvent(new Event('x'));
String(seen===a);
"
        ),
        "true"
    );
}

#[test]
fn focus_related_target_is_adjusted_even_when_the_path_is_empty() {
    assert_eq!(
        eval_tree_string(
            r"
        const h=document.createElement('div'); body.appendChild(h);
        const sr=h.attachShadow({mode:'closed'}), b=document.createElement('i');
        sr.appendChild(b);
        const log=[];
        window.addEventListener('focusin',e=>log.push(e.relatedTarget===h),true);
        h.addEventListener('focusin',()=>log.push('host'));
        const suppressed=new FocusEvent('focusin',{relatedTarget:b,bubbles:true,composed:true});
        h.dispatchEvent(suppressed);
        if(suppressed.target!==null)log.push('target changed');
        el.dispatchEvent(new FocusEvent('focusin',{relatedTarget:b,bubbles:true,composed:true}));
        log.join(',');
    "
        ),
        "true"
    );
}

#[test]
fn related_target_in_the_same_tree_does_not_cut_the_path() {
    assert_eq!(
        eval_tree_string(
            r"
        const log=[];
        window.addEventListener('mouseover',e=>log.push(e.relatedTarget===body));
        el.dispatchEvent(new MouseEvent('mouseover',{relatedTarget:body,bubbles:true}));
        body.dispatchEvent(new MouseEvent('mouseover',{relatedTarget:body,bubbles:true}));
        log.join(',');
    "
        ),
        "true,true"
    );
}

// DOM §2.9 invoke step 4 leaves relatedTarget set to h. On redispatch
// a should still see h (or null after dispatch step 11 clearTargets).
#[test]
fn retained_event_redispatch_uses_final_related_target() {
    assert_eq!(
        eval_tree_string(
            r"
        const h=document.createElement('div'); body.appendChild(h);
        const root=h.attachShadow({mode:'closed'});
        const a=document.createElement('i'), b=document.createElement('i');
        root.appendChild(a); root.appendChild(b);
        const log=[];
        const e=new MouseEvent('mouseover',{relatedTarget:b,bubbles:true,composed:true});
        window.addEventListener('mouseover',event=>log.push(event.relatedTarget===h));
        a.addEventListener('mouseover',event=>log.push(event.relatedTarget===h));
        el.dispatchEvent(e);
        a.dispatchEvent(e);
        log.join(',');
    "
        ),
        "true,true"
    );
}

fn check_related_property(change: &str, expected: &str) {
    assert_eq!(
        eval_tree_string(&format!(
            r"
        const host=document.createElement('div'); body.appendChild(host);
        const root=host.attachShadow({{mode:'closed'}});
        const b=document.createElement('i'); root.appendChild(b);
        const e=new MouseEvent('mouseover',{{relatedTarget:b,bubbles:true,composed:true}});
        {change}
        const seen=[];
        function record(event) {{ seen.push(event.relatedTarget==={expected}); }}
        window.addEventListener('mouseover',record,true);
        el.addEventListener('mouseover',record);
        document.addEventListener('mouseover',record);
        el.dispatchEvent(e);
        seen.push(e.relatedTarget==={expected});
        seen.join(',');
    "
        )),
        "true,true,true,true",
        "{change}"
    );
}

#[test]
fn dispatch_preserves_redefined_related_target() {
    check_related_property(
        "Object.defineProperty(e,'relatedTarget',{value:body});",
        "body",
    );
}

#[test]
fn dispatch_preserves_deleted_related_target() {
    check_related_property("delete e.relatedTarget;", "host");
}

#[test]
fn dispatch_preserves_frozen_related_target() {
    check_related_property("Object.freeze(e);", "host");
}

#[test]
fn invocation_snapshot_is_per_pass_and_removal_is_immediate() {
    assert_eq!(
        eval_tree_string(
            r"
        const log=[];
        function removed(){log.push('removed')}
        body.addEventListener('test',e=>log.push('B'+e.eventPhase));
        body.addEventListener('test',()=>{
            log.push('C');
            body.removeEventListener('test',removed,true);
            body.addEventListener('test',()=>log.push('late capture'),true);
            body.addEventListener('test',()=>log.push('new bubble'));
            window.addEventListener('test',()=>log.push('window'));
        },true);
        body.addEventListener('test',removed,true);
        body.dispatchEvent(new Event('test',{bubbles:true}));
        log.join(',');
    "
        ),
        "C,B2,new bubble,window"
    );
}

#[test]
fn invocation_snapshot_stop_between_target_passes() {
    assert_eq!(
        eval_tree_string(
            r"
        const log=[];
        body.addEventListener('test',()=>log.push('bubble'));
        body.addEventListener('test',e=>{log.push('C');e.stopPropagation()},true);
        body.addEventListener('test',()=>log.push('D'),true);
        body.dispatchEvent(new Event('test'));
        log.join(',');
    "
        ),
        "C,D"
    );
}

#[test]
fn invocation_snapshot_non_bubbling_composed_host_is_at_target_twice() {
    assert_eq!(
        eval_tree_string(
            r"
        const host=document.createElement('div'); body.appendChild(host);
        const root=host.attachShadow({mode:'open'});
        const inner=document.createElement('span'); root.appendChild(inner);
        const log=[];
        body.addEventListener('test',()=>log.push('body'));
        host.addEventListener('test',e=>log.push('B'+e.eventPhase));
        host.addEventListener('test',e=>log.push('C'+e.eventPhase),true);
        inner.addEventListener('test',e=>log.push('T'+e.eventPhase));
        inner.dispatchEvent(new Event('test',{composed:true}));
        log.join(',');
    "
        ),
        "C2,T2,B2"
    );
}

#[test]
fn invocation_snapshot_vm_object_addition_reaches_second_pass() {
    assert_eq!(
        eval_tree_string(
            r"
        const signal=new AbortController().signal;
        const log=[];
        signal.addEventListener('test',()=>log.push('B'));
        signal.addEventListener('test',()=>{
            log.push('C');
            signal.addEventListener('test',()=>log.push('new'));
        },true);
        signal.dispatchEvent(new Event('test'));
        log.join(',');
    "
        ),
        "C,B,new"
    );
}

#[test]
fn composed_path_mutations_do_not_reach_later_reads_or_listeners() {
    assert_eq!(
        eval_tree_string(
            r"
        const e=new Event('test',{bubbles:true}), log=[];
        body.addEventListener('test',e=>{
            const first=e.composedPath();
            first[0]=null;
            first.length=1;
            Object.freeze(first);
            const second=e.composedPath();
            log.push(first!==second,second.length,second[0]===body);
            second.pop();
        });
        window.addEventListener('test',e=>log.push(e.composedPath()[3]===window));
        body.dispatchEvent(e);
        log.push(e.composedPath().length,e.composedPath()!==e.composedPath());
        log.join(',');
    "
        ),
        "true,4,true,true,0,true"
    );
}

#[test]
fn retained_event_final_target_is_frozen_even_if_stopped() {
    assert_eq!(
        eval_tree_string(
            r"
        const h=document.createElement('div'); body.appendChild(h);
        const root=h.attachShadow({mode:'closed'});
        const a=document.createElement('i'); root.appendChild(a);
        const plain=new Event('plain');
        a.dispatchEvent(plain);
        const bubble=new Event('bubble',{bubbles:true,composed:true});
        a.addEventListener('bubble',e=>{ e.stopPropagation(); body.appendChild(a); });
        a.dispatchEvent(bubble);
        root.appendChild(a);
        const quiet=new Event('quiet',{composed:true});
        a.dispatchEvent(quiet);
        [plain.target===null,bubble.target===h,quiet.target===h].join(',');
    "
        ),
        "true,true,true"
    );
}

#[test]
fn retained_event_clears_both_focus_endpoints_before_redispatch() {
    assert_eq!(
        eval_tree_string(
            r"
        const h=document.createElement('div'); body.appendChild(h);
        const root=h.attachShadow({mode:'closed'});
        const a=document.createElement('i'), b=document.createElement('b');
        root.appendChild(a); root.appendChild(b);
        const e=new FocusEvent('focusout',{relatedTarget:b,bubbles:true,composed:true});
        const seen=[];
        a.addEventListener('focusout',ev=>{seen.push(ev.relatedTarget===b);body.appendChild(a);body.appendChild(b);});
        a.dispatchEvent(e);
        seen.push(e.target===null,e.relatedTarget===null);
        el.addEventListener('focusout',ev=>seen.push(ev.relatedTarget===null));
        el.dispatchEvent(e);
        seen.join(',');
    "
        ),
        "true,true,true,true"
    );
}

#[test]
fn retained_event_script_dispatch_does_not_invoke_or_replace_accessors() {
    assert_eq!(
        eval_tree_string(
            r"
        const e=new MouseEvent('over',{relatedTarget:body,bubbles:true});
        delete e.type;
        let calls=0;
        for (const k of ['target','currentTarget','relatedTarget']) {
            Object.defineProperty(e,k,{get(){calls++;return 27;},configurable:true});
        }
        const log=[];
        body.addEventListener('over',ev=>log.push(ev.currentTarget,ev.target,ev.relatedTarget,ev.composedPath()[0]===el));
        el.dispatchEvent(e);
        log.push(e.currentTarget,e.target,e.relatedTarget,calls,e.composedPath().length);
        log.join(',');
    "
        ),
        "27,27,27,true,27,27,27,6,0"
    );
}

#[test]
fn script_load_at_the_window_targets_the_window() {
    assert_eq!(
        eval_tree_string(
            r"
        let result='';
        window.addEventListener('load',e=>{
            result=[e.target===window,e.currentTarget===window].join(',');
        });
        window.dispatchEvent(new Event('load'));
        result;
    "
        ),
        "true,true"
    );
}

#[test]
fn related_target_on_signal_retargets_a_node_once_before_dispatch() {
    assert_eq!(
        eval_tree_string(
            r"
        const host=document.createElement('div'); body.appendChild(host);
        const root=host.attachShadow({mode:'closed'});
        const node=document.createElement('i'); root.appendChild(node);
        const signal=new AbortController().signal;
        const e=new FocusEvent('focus',{relatedTarget:node});
        const seen=[];
        signal.addEventListener('focus',ev=>{
            seen.push(ev.relatedTarget===host);
            body.appendChild(node);
        });
        signal.dispatchEvent(e);
        seen.push(e.relatedTarget===host);
        signal.dispatchEvent(e);
        seen.join(',');
    "
        ),
        "true,true,true"
    );
}

#[test]
fn related_target_signal_survives_a_node_dispatch_unless_both_endpoints_clear() {
    assert_eq!(
        eval_tree_string(
            r"
        const signal=new AbortController().signal;
        const host=document.createElement('div'); body.appendChild(host);
        const root=host.attachShadow({mode:'closed'});
        const node=document.createElement('i'); root.appendChild(node);
        const e=new FocusEvent('focus',{relatedTarget:signal});
        const seen=[];
        el.addEventListener('focus',ev=>seen.push(ev.relatedTarget===signal));
        el.dispatchEvent(e);
        seen.push(e.relatedTarget===signal);
        node.addEventListener('focus',ev=>seen.push(ev.relatedTarget===signal));
        node.dispatchEvent(e);
        seen.push(e.target===null,e.relatedTarget===null);
        el.dispatchEvent(e);
        seen.join(',');
    "
        ),
        "true,true,true,true,true,false"
    );
}

#[test]
fn ui_and_custom_detail_have_independent_brands_and_values() {
    assert_eq!(
        eval_tree_string(
            r"
        const obj={};
        const custom=new CustomEvent('x',{detail:obj});
        const mouse=new MouseEvent('x',{detail:7,clientX:8});
        const c=Object.getOwnPropertyDescriptor(CustomEvent.prototype,'detail').get;
        const u=Object.getOwnPropertyDescriptor(UIEvent.prototype,'detail').get;
        const seen=[c.call(custom)===obj,u.call(mouse)===7];
        for (const [get, value] of [[c,mouse],[u,custom]]) {
            try { get.call(value); seen.push(false); }
            catch(e) { seen.push(e instanceof TypeError); }
        }
        Object.defineProperty(mouse,'detail',{get(){throw 1;}});
        seen.push(u.call(mouse)===7,!Object.getOwnPropertyDescriptor(mouse,'clientX'),
            !Object.getOwnPropertyDescriptor(custom,'detail'));
        seen.join(',');
    "
        ),
        "true,true,true,true,true,true,true"
    );
}

#[test]
fn slotted_path_is_frozen_before_capture() {
    assert_eq!(
        eval_tree_string(
            r"
        const h=document.createElement('div'); body.appendChild(h);
        const r=h.attachShadow({mode:'closed'}), b=document.createElement('button');
        const s=document.createElement('slot'), x=document.createElement('i');
        r.appendChild(b); b.appendChild(s); h.appendChild(x);
        const names=[x,s,b,r,h,body,html,document,window], log=[];
        const e=new Event('check',{bubbles:true});
        function read(ev) {
            const p=ev.composedPath();
            log.push(names.indexOf(ev.currentTarget)+':'+ev.eventPhase+':'+names.indexOf(ev.target)+':'+p.map(n=>names.indexOf(n)).join(''));
            p.length=0;
        }
        h.addEventListener('check',()=>{s.remove();},true);
        for (const n of [x,s,b,r,h,window]) n.addEventListener('check',read);
        x.dispatchEvent(e);
        log.push(e.composedPath().length);
        log.join(' ');
    "
        ),
        "0:2:0:045678 1:3:0:012345678 2:3:0:012345678 3:3:0:012345678 4:3:0:045678 8:3:0:045678 0"
    );
}

#[test]
fn historical_slot_cycles_visit_each_invocation_once() {
    for (edit, start, order, outside) in [
        ("x.appendChild(s)", "x", "xsh", "xsh"),
        ("x.appendChild(s)", "s", "sxh", "sxh"),
        ("r.appendChild(x)", "x", "xsrh", "xh"),
        ("x.appendChild(s);r.appendChild(x)", "x", "xsrh", "xh"),
        (
            "h.appendChild(y);y.appendChild(s);x.appendChild(t)",
            "x",
            "xsyth",
            "xsyth",
        ),
    ] {
        let got = eval_tree_string(&format!(
            r"
            const nodes={{h:document.createElement('div'), x:el, y:document.createElement('i'),
                s:document.createElement('slot'), t:document.createElement('slot'),
                b:body,a:html,d:document,w:window}};
            const {{h,x,y,s,t}}=nodes;
            const r=nodes.r=h.attachShadow({{mode:'closed'}});
            t.setAttribute('name','second'); y.setAttribute('slot','second');
            body.appendChild(h); r.appendChild(s); r.appendChild(t); h.appendChild(x);
            {edit};
            let visits='', path='';
            for(const name of Object.keys(nodes)) nodes[name].addEventListener('check',e=>{{
                visits+=name;
                if(name==='w') path=e.composedPath().map(n=>Object.keys(nodes).find(k=>nodes[k]===n)).join('');
            }});
            {start}.dispatchEvent(new Event('check',{{bubbles:true,composed:true}}));
            visits+' '+path;
        "
        ));
        assert_eq!(
            got,
            format!("{order}badw {outside}badw"),
            "{edit} from {start}"
        );
    }
}

#[test]
fn two_closed_slots_hide_only_the_crossed_interiors() {
    assert_eq!(eval_tree_string(r"
        const h=document.createElement('div'); body.appendChild(h);
        const a=h.attachShadow({mode:'closed'}), g=document.createElement('div');
        a.appendChild(g);
        const b=g.attachShadow({mode:'closed'}), t=document.createElement('slot');
        const s=document.createElement('slot');
        b.appendChild(t); g.appendChild(s); h.appendChild(el);
        const nodes=[el,s,t,b,g,a,h,body,html,document,window], log=[];
        for(const n of nodes) n.addEventListener('check',e=>{
            log.push(e.composedPath().map(x=>nodes.indexOf(x)).join(''));
        });
        el.dispatchEvent(new Event('check',{bubbles:true}));
        log.join(' ');
    "), "0678910 0145678910 012345678910 012345678910 0145678910 0145678910 0678910 0678910 0678910 0678910 0678910");
}
