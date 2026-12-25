//! Script-visible Range boundary positions (WHATWG DOM §5.2 and §5.6).

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use super::super::test_helpers::{eval_num, eval_str};
use super::tests_range::{bind, setup};

#[test]
fn tidx_f1_e9_live_range_string() {
    let (mut vm, mut session, mut dom, doc) = setup();
    // SAFETY: one world remains alive and stationary until unbind.
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    vm.eval(
        r"
        var p = document.createElement('p');
        p.appendChild(document.createTextNode('Z'));
        for (var i = 0; i < 9999; i++) p.prepend(document.createTextNode('a'));
        var x = document.createTextNode('x'), y = document.createTextNode('y');
        var r = new Range();
        r.setStart(p, 9999); r.setEnd(p, 10000); p.prepend(x); p.prepend(y);
    ",
    )
    .unwrap();
    assert_eq!(eval_num(&mut vm, "r.startOffset"), 10001.0);
    assert_eq!(eval_num(&mut vm, "r.endOffset"), 10002.0);
    assert_eq!(eval_str(&mut vm, "r.toString()"), "Z");
    vm.unbind();
}

fn run(script: &str) -> String {
    let (mut vm, mut session, mut dom, doc) = setup();
    // SAFETY: the bound world lives through evaluation and is unbound here.
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    vm.eval(
        r"
        var body = document.createElement('body');
        document.appendChild(body);
        var h = document.createElement('div'), sr = h.attachShadow({mode:'open'});
        var a = document.createElement('a'), b = document.createElement('b');
        var ta = document.createTextNode('A'), tb = document.createTextNode('B');
        a.appendChild(ta); b.appendChild(tb); h.append(a,b);
        body.append(document.createTextNode('pre'),h,document.createTextNode('post'));
        var r = new Range();
    ",
    )
    .unwrap();
    let result = eval_str(&mut vm, script);
    vm.unbind();
    result
}

#[test]
fn e1_collapse() {
    assert_eq!(
        run("r.setStart(h, 1); r.collapse(true); r.setEnd(a, 0);
        [r.collapsed,r.startContainer === a,r.startOffset].join(',')"),
        "true,true,0"
    );
}

#[test]
fn e2_compare_boundaries() {
    assert_eq!(
        run("var q = new Range(); q.setStart(a,0); q.collapse(true);
        r.setStart(h,1); r.collapse(true);
        [r.compareBoundaryPoints(0,q),q.compareBoundaryPoints(0,r)].join(',')"),
        "1,-1"
    );
}

#[test]
fn e3_points() {
    assert_eq!(
        run("r.setStart(h,1); r.setEnd(h,2);
        [r.comparePoint(a,0),r.comparePoint(b,0),r.comparePoint(tb,0),
        r.isPointInRange(a,0),r.isPointInRange(b,0)].join(',')"),
        "-1,0,0,false,true"
    );
}

#[test]
fn e4_intersections() {
    assert_eq!(
        run(
            "r.setStart(ta,0); r.setEnd(ta,1); var first = r.intersectsNode(a);
        r.setStart(tb,0); r.setEnd(tb,1); [first,r.intersectsNode(b)].join(',')"
        ),
        "true,true"
    );
}

#[test]
fn e5_observed_delete() {
    assert_eq!(
        run(
            "var mo = new MutationObserver(function(){});
        mo.observe(h,{childList:true}); r.setStart(h,1); r.setEnd(body,2); r.deleteContents();
        var records = mo.takeRecords();
        [records.length,records[0].removedNodes.length,records[0].removedNodes[0] === b].join(',')"
        ),
        "1,1,true"
    );
}

#[test]
fn e6_direction() {
    assert_eq!(run("var s = window.getSelection(); s.setBaseAndExtent(h,1,a,0);
        var q = s.getRangeAt(0);
        [s.direction,q.startContainer === a,q.startOffset,q.endContainer === h,q.endOffset].join(',')"),
        "backward,true,0,true,1");
}

#[test]
fn e7_contains() {
    assert_eq!(
        run(
            "var s = window.getSelection(); s.setBaseAndExtent(ta,0,h,2);
        String(s.containsNode(b))"
        ),
        "true"
    );
}

#[test]
fn e8_wide_positions() {
    assert_eq!(
        run("var p = document.createElement('p'); body.appendChild(p);
        var z = document.createTextNode('Z'); p.appendChild(z);
        for (var i=0;i<10001;i++) p.prepend(document.createTextNode('a'));
        r.setStart(p,10002); r.selectNodeContents(p); var end = r.endOffset;
        r.selectNode(z); var text = r.toString();
        var s = window.getSelection(); s.selectAllChildren(p); var contains = s.containsNode(z);
        var x = document.createTextNode('x'), y = z.previousSibling;
        r.setStart(p,10000); r.collapse(true); r.insertNode(x);
        [end,text,contains,x.nextSibling === y].join(',')"),
        "10002,Z,true,true"
    );
}

#[test]
fn e10_cross_tree_count() {
    assert_eq!(
        run(
            "var other = document.createElement('div'); body.appendChild(other);
        other.append(document.createElement('a'),document.createElement('b'));
        var last = other.attachShadow({mode:'open'});
        function count(host,shadow){
            var t = document.createTextNode('T'); shadow.appendChild(t);
            var s = window.getSelection(); s.setBaseAndExtent(host,1,t,0); return s.rangeCount;
        }
        String(count(h,sr) === count(other,last))"
        ),
        "true"
    );
}
