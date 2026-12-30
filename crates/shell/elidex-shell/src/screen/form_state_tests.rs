//! A write of the checkedness or the indeterminateness of a control, which no revision of
//! the tree counts, makes the kept pass stale.
use super::check::{check_off, LAYOUT_RUNS, SCREEN_PASSES};
use super::frame_reuse_tests::{assert_full_pass, ready, reusable};
use super::reuse_tests::eval;
use super::*;
use crate::content::test_support::probe_body_attr;
use crate::{build_pipeline_interactive, re_render};

const PAGE: &str = "<body><form id=f><input type=checkbox id=c><i></i>\
    <input type=radio name=g id=a><b></b><input type=radio name=g id=r></form>\
    <progress id=p></progress><u></u></body>";

/// `c`, `a`, `r` and `p`, and `width`, the width of the element after the one with that id.
fn page(css: &str) -> PipelineResult {
    let css = format!("i,b,u{{display:block;width:10px;height:5px;background:red}} {css}");
    let mut p = build_pipeline_interactive(PAGE, &css);
    eval(
        &mut p,
        "for (const id of ['f', 'c', 'a', 'r', 'p']) globalThis[id] = document.getElementById(id);\
         globalThis.width = (e) => getComputedStyle(e.nextElementSibling).width;\
         globalThis.log = (...all) => document.body.setAttribute('data-log', all.join());",
    );
    p
}

/// What `script` logs on a page with `css`.
fn logged(css: &str, script: &str) -> String {
    let mut p = page(css);
    eval(&mut p, script);
    probe_body_attr(&p, "data-log").expect("a log")
}

#[test]
fn a_style_read_in_the_same_script_sees_the_write() {
    assert_eq!(
        logged(
            "input:checked+*{width:80px}",
            "const out = [width(c)]; c.checked = true; out.push(width(c));\
             c.checked = false; out.push(width(c));\
             a.checked = true; out.push(width(a)); r.checked = true; out.push(width(a));\
             log(...out);",
        ),
        "10px,80px,10px,80px,10px"
    );
    assert_eq!(
        logged(
            ":indeterminate+*{width:80px}",
            "const out = [width(c)]; c.indeterminate = true; out.push(width(c));\
             c.setAttribute('switch', ''); out.push(width(c));\
             c.removeAttribute('switch'); out.push(width(c));\
             c.indeterminate = false; out.push(width(c), width(p));\
             p.setAttribute('value', '0'); out.push(width(p)); log(...out);",
        ),
        "10px,80px,10px,80px,10px,80px,10px"
    );
}

#[test]
fn a_style_in_a_shadow_tree_sees_the_write() {
    assert_eq!(
        logged(
            "",
            "const host = document.createElement('div'); document.body.appendChild(host);\
             const root = host.attachShadow({mode: 'open'});\
             const style = root.appendChild(document.createElement('style'));\
             style.textContent = 'b{display:block;width:10px} :indeterminate+b{width:80px}\
             :checked+b{width:60px}';\
             const box = root.appendChild(document.createElement('input'));\
             box.type = 'checkbox'; root.appendChild(document.createElement('b'));\
             const out = [width(box)]; box.indeterminate = true; out.push(width(box));\
             box.indeterminate = false; box.checked = true; out.push(width(box));\
             log(...out);",
        ),
        "10px,80px,60px"
    );
}

#[test]
fn a_radio_that_is_checked_already_unchecks_a_later_member() {
    assert_eq!(
        logged(
            "input:checked+*{width:80px}",
            "a.name = 'h'; a.checked = r.checked = true; a.name = 'g';\
             const before = width(a); r.checked = true; log(before, width(a), a.checked);",
        ),
        "80px,10px,false"
    );
}

#[test]
fn a_frame_after_a_write_runs_style_and_lays_out_if_a_style_changed() {
    let _off = check_off();
    let set = "c.indeterminate = true";
    for (css, script, passes, layouts) in [
        (":indeterminate+i{width:80px}", set, 1, 1),
        (":indeterminate+i{color:blue}", set, 1, 1),
        ("", set, 1, 0),
        ("", "c.indeterminate = false; c.checked = false", 0, 0),
        (":checked+i{width:80px}", "c.checked = true", 1, 1),
        ("", "a.checked = true", 1, 0),
    ] {
        let mut p = page(css);
        ready(&mut p, script);
        let revision = p.dom.authored_revision();
        eval(&mut p, script);
        assert_eq!(p.dom.authored_revision(), revision, "{script}: control");
        assert_eq!(reusable(&p), passes == 0, "{css} {script}");
        let before = (SCREEN_PASSES.get(), LAYOUT_RUNS.get());
        re_render(&mut p);
        let after = (SCREEN_PASSES.get(), LAYOUT_RUNS.get());
        assert_eq!(
            (after.0 - before.0, after.1 - before.1),
            (passes, layouts),
            "{css} {script}: passes, layouts"
        );
        assert_full_pass(&mut p, script);
    }
}

#[test]
fn a_write_of_the_same_value_runs_no_pass() {
    let _off = check_off();
    let set = "c.checked = c.indeterminate = a.checked = true";
    let mut p = page(":checked+*{width:80px} :indeterminate+*{width:60px}");
    eval(&mut p, set);
    re_render(&mut p);
    let before = SCREEN_PASSES.get();
    for script in [set, "r.checked = false"] {
        eval(&mut p, script);
        re_render(&mut p);
        assert_eq!(SCREEN_PASSES.get(), before, "{script}");
    }
    eval(&mut p, "c.checked = false");
    re_render(&mut p);
    assert_eq!(SCREEN_PASSES.get(), before + 1, "control");
}

#[test]
fn a_write_makes_the_picture_of_the_backgrounds_stale() {
    let _off = check_off();
    for script in ["c.indeterminate = true", "c.checked = true"] {
        let mut p = page("");
        p.backgrounds = Some(Box::default());
        re_render(&mut p);
        assert!(p.background_current(), "control");
        eval(&mut p, script);
        assert!(!p.background_current(), "{script}");
        re_render(&mut p);
        assert!(p.background_current(), "{script}");
    }
}
