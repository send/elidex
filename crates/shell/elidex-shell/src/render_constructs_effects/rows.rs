use super::*;
use elidex_ecs::SummarySlots;
use elidex_form::FormControlState;

const BOTH: [&str; 2] = ["T", "G"];
const MOVE:&str="globalThis.tr=document.createElement('tr'); document.body.appendChild(tr); tr.appendChild(byId('cell'))";
const INSERT: &str = "byId('p').insertBefore(document.createTextNode('z'),byId('p').firstChild)";

#[test]
fn m0_dispatch() {
    for r in REGIMES {
        for f in ["T", "G", "G-empty"] {
            let mut p = case(f);
            let entries = pass(&mut p, r);
            check(&p, f);
            let counts = entries.snapshot();
            let op = if f == "T" { MOVE } else { INSERT };
            assert!(control(&mut p, op).snapshot()[0] > 0);
            r.report(
                "M0",
                f,
                format_args!(
                    "insert/remove/text/replace/split/merge/attr/clone/adopt/finished={counts:?}"
                ),
            );
        }
    }
}

pub(crate) fn boundaries(
    p: &mut PipelineResult,
    setup: &str,
    expr: &str,
    control: &str,
    expected: &str,
) -> (String, String) {
    let init = format!("{setup};globalThis.before=({expr})");
    let finish = format!("globalThis.after=({expr});{control};globalThis.checked=({expr})");
    bracket(p, true, true, &init, &finish);
    assert_eq!(read(p, "checked"), expected);
    (read(p, "before"), read(p, "after"))
}

pub(crate) fn range(f: &str, measure: bool) -> (String, String) {
    let mut p = case(f);
    let parent = if f == "T" { "table" } else { "p" };
    let result=boundaries(&mut p,
        &format!("globalThis.a=byId('{parent}');globalThis.range=document.createRange();range.setStart(a,1);range.collapse(true)"),
        "[range.startContainer===a,range.startOffset,range.endContainer===a,range.endOffset].join('/')",
        "range.setStart(a,1);range.collapse(true);a.insertBefore(document.createTextNode('z'),a.firstChild)",
        "true/2/true/2");
    if measure {
        check(&p, f);
    }
    assert_eq!(result.0, "true/1/true/1");
    result
}

// PM 1930, generic branch t2. A getter works inside the creating bracket,
// then fails even with no render between the two eval_script calls.
#[test]
fn frame_detaches_live_objects() {
    for (row, f, kind, setup, get) in [
        (
            "M1",
            "T",
            "Range",
            "globalThis.r=document.createRange();r.setStart(byId('table'),1)",
            "r.startContainer",
        ),
        (
            "M1",
            "G",
            "Range",
            "globalThis.r=document.createRange();r.setStart(byId('p'),1)",
            "r.startContainer",
        ),
        (
            "M2",
            "T",
            "NodeIterator",
            "globalThis.r=document.createNodeIterator(byId('cell'));r.nextNode()",
            "r.referenceNode",
        ),
    ] {
        let mut p = case(f);
        eval(
            &mut p,
            &format!("{setup};if(!{get})throw Error('missing node')"),
        );
        let detached = |p: &mut PipelineResult| {
            let err = p
                .eval_script(get)
                .error
                .expect("object survived unbind: remeasure under C4");
            assert!(
                err.contains(kind) && err.contains("has been detached"),
                "{err}"
            );
        };
        detached(&mut p);
        re_render(&mut p);
        check(&p, f);
        detached(&mut p);
        Frame.report(row,f,format_args!("no-control: {kind} detached at unbind before and after render; receiver: unbind umbrella C4"));
    }
}

#[test]
fn m1_range() {
    for f in BOTH {
        let (a, b) = range(f, true);
        Bound.report("M1", f, format_args!("{a}->{b}"));
    }
}

pub(crate) fn iterator(measure: bool) -> (String, String) {
    let mut p = table();
    let init="globalThis.it=document.createNodeIterator(document.body);globalThis.cell=byId('cell');for(var i=0;i<20&&it.nextNode()!==cell;i++){}";
    let expr="[it.referenceNode===cell,it.referenceNode.nodeName,it.pointerBeforeReferenceNode].join('/')";
    bracket(&mut p,true,true,&format!("{init} globalThis.before={expr}"),
        &format!("globalThis.after={expr};{init} if(it.referenceNode!==cell)throw Error('iterator setup');cell.parentNode.remove();globalThis.moved=it.referenceNode!==cell"));
    assert_eq!(read(&mut p, "moved"), "true");
    if measure {
        produced(&p, "table");
    }
    assert_eq!(read(&mut p, "before"), "true/DIV/false");
    (read(&mut p, "before"), read(&mut p, "after"))
}

#[test]
fn m2_iterator() {
    let (a, b) = iterator(true);
    Bound.report("M2", "T", format_args!("{a}->{b}"));
}

pub(crate) fn reactions(r: Regime, measure: bool) -> String {
    let mut p = table();
    eval(&mut p,"globalThis.events='';customElements.define('x-probe',class extends HTMLElement{connectedCallback(){events+='C'} disconnectedCallback(){events+='D'}})");
    assert_eq!(read(&mut p, "events"), "C");
    eval(&mut p, "events=''");
    pass(&mut p, r);
    if measure {
        check(&p, "T");
    }
    let observed = read(&mut p, "events");
    eval(&mut p, "events=''");
    eval(&mut p, MOVE);
    assert_eq!(read(&mut p, "events"), "DC");
    observed
}

#[test]
fn m3_reactions() {
    for r in REGIMES {
        let events = reactions(r, true);
        r.report("M3", "T", format_args!("{} {events:?}", events.len()));
    }
}

#[test]
fn m4_option_label() {
    for r in REGIMES {
        let mut p = fixture(
            "<select id='select'><option id='option'>label</option></select>",
            "option::before{content:'x'}",
        );
        let select = id(&p, "select");
        let seed = |p: &PipelineResult| {
            p.dom
                .world()
                .get::<&mut FormControlState>(select)
                .unwrap()
                .options[0]
                .text = "sentinel".into();
        };
        let survived = |p: &PipelineResult| {
            p.dom
                .world()
                .get::<&FormControlState>(select)
                .unwrap()
                .options[0]
                .text
                == "sentinel"
        };
        seed(&p);
        pass(&mut p, r);
        produced(&p, "option");
        let result = survived(&p);
        seed(&p);
        eval(
            &mut p,
            "byId('option').appendChild(document.createTextNode('z'))",
        );
        assert!(!survived(&p));
        r.report("M4", "G", format_args!("sentinel_survived={result}"));
    }
}

#[test]
fn m5_focus() {
    for r in REGIMES {
        let mut p = table();
        let active = "document.activeElement===byId('input')";
        eval(&mut p, "globalThis.target=byId('input');target.focus()");
        assert_eq!(read(&mut p, active), "true");
        pass(&mut p, r);
        check(&p, "T");
        let result = read(&mut p, active);
        eval(&mut p, "target.focus()");
        assert_eq!(read(&mut p, active), "true");
        eval(&mut p, "target.remove()");
        assert_eq!(read(&mut p, "document.activeElement===target"), "false");
        r.report("M5", "T", format_args!("focused=true->{result}"));
    }
}

#[test]
fn m6_versions() {
    for r in REGIMES {
        for f in BOTH {
            let mut p = case(f);
            let name = if f == "T" { "table" } else { "p" };
            let parent = id(&p, name);
            let before = p.dom.inclusive_descendants_version(parent);
            pass(&mut p, r);
            let child = produced(&p, name);
            let after = p.dom.inclusive_descendants_version(parent);
            let created = p.dom.inclusive_descendants_version(child);
            eval(
                &mut p,
                &format!("byId('{name}').appendChild(document.createTextNode('z'))"),
            );
            assert!(p.dom.inclusive_descendants_version(parent) > after);
            r.report(
                "M6",
                f,
                format_args!("author={before}->{after} new_child=absent->{created}"),
            );
        }
    }
}

pub(crate) fn slotted() -> PipelineResult {
    let mut p = fixture(
        "<div id='host'><div id='cell'>x</div></div>",
        "#cell{display:table-cell}",
    );
    eval(&mut p,"globalThis.host=byId('host');globalThis.cell=byId('cell');globalThis.root=host.attachShadow({mode:'open'});globalThis.slot=document.createElement('slot');globalThis.signals=0;root.appendChild(slot)");
    p.animation_microtask_checkpoint();
    eval(&mut p, "slot.addEventListener('slotchange',()=>signals++)");
    p
}

pub(crate) const ASSIGNED:&str="[slot.assignedNodes().length,slot.assignedNodes()[0]===cell,cell.parentNode===host,signals].join('/')";

#[test]
fn m7_slot() {
    for r in REGIMES {
        let mut p = slotted();
        let a = read(&mut p, ASSIGNED);
        assert_eq!(a, "1/true/true/0");
        eval(&mut p, "host.style.display='table'");
        pass(&mut p, r);
        // BF-1 skips assigned cells under a block. A table still creates
        // a row, anchored inside the shadow root that contains the slot.
        let root = p.dom.get_shadow_root(id(&p, "host")).unwrap();
        assert!(p.dom.children_iter(root).any(|child| p
            .dom
            .world()
            .get::<&AnonymousTableMarker>(child)
            .is_ok()));
        p.animation_microtask_checkpoint();
        let b = read(&mut p, ASSIGNED);
        eval(&mut p, "host.appendChild(cell)");
        assert_eq!(read(&mut p, "slot.assignedNodes().includes(cell)"), "true");
        eval(&mut p, "document.body.appendChild(cell)");
        assert_eq!(read(&mut p, "slot.assignedNodes().includes(cell)"), "false");
        r.report("M7", "T", format_args!("{a}->{b}"));
    }
}

#[test]
fn m8_no_summary_slots() {
    for r in REGIMES {
        let mut p = fixture(
            "<details open id='details'><div style='display:table-cell'>x</div></details>",
            "",
        );
        let details = id(&p, "details");
        let absent = |p: &PipelineResult| {
            assert!(p.dom.get_shadow_root(details).is_none());
            assert!(p.dom.world().get::<&SummarySlots>(details).is_err());
        };
        absent(&p);
        pass(&mut p, r);
        produced(&p, "details");
        absent(&p);
        r.report("M8","T","no-control: a parsed details has no shadow root and no SummarySlots; receiver: CV-details");
    }
}

pub(crate) fn observer(r: Regime, f: &str, measure: bool) -> (usize, usize) {
    let mut p = case(f);
    let name = if f == "T" { "table" } else { "p" };
    eval(&mut p,&format!("globalThis.records=0;globalThis.watched=byId('{name}');globalThis.mo=new MutationObserver(rs=>records+=rs.length); mo.observe(watched,{{childList:true,subtree:true}})"));
    let entries = pass(&mut p, r).total();
    if measure {
        check(&p, f);
    }
    p.animation_microtask_checkpoint();
    let n = read(&mut p, "records").parse().unwrap();
    eval(&mut p, "records=0");
    assert!(
        control(
            &mut p,
            "watched.insertBefore(document.createTextNode('z'),watched.firstChild)"
        )
        .snapshot()[0]
            > 0
    );
    p.animation_microtask_checkpoint();
    assert!(read(&mut p, "records").parse::<usize>().unwrap() > 0);
    (n, entries)
}

#[test]
fn m9_observer() {
    for r in REGIMES {
        for f in BOTH {
            r.report("M9", f, observer(r, f, true).0);
        }
    }
}
