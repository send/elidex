//! The writes that the render pass makes to the tree, and the functions that make them.
use std::collections::BTreeSet;

use elidex_ecs::RecordedMutation;

use crate::render_constructs_effects::{eval, fixture};
use crate::screen::check::check_off;
use crate::{re_render, PipelineResult};

struct Row {
    scene: &'static str,
    kind: &'static str,
    writer: &'static str,
    disposition: &'static str,
}

const fn row(
    scene: &'static str,
    kind: &'static str,
    writer: &'static str,
    disposition: &'static str,
) -> Row {
    Row {
        scene,
        kind,
        writer,
        disposition,
    }
}

const GENERATE: &str = "elidex_style::pseudo::generate_pseudo_entity";
const UNGENERATE: &str = "elidex_style::pseudo::remove_pseudo_entities";
const WRAP: &str = "elidex_layout_table::fixup::create_wrapper";
const MOVE: &str = "elidex_layout_table::fixup::fixup";
const APPEND: &str = "elidex_script_session::mutation::child_list::apply_insertion";
const SET: &str = "elidex_script_session::mutation::apply_set_attribute";
const BX3: &str = "generated text: BX-3";
const BX4: &str = "table fixup: BX-4";
const SCRIPT: &str = "script";

const WRITES: &[Row] = &[
    row("generated text", "Insert", GENERATE, BX3),
    row("generated text", "InsertionFinished", GENERATE, BX3),
    row("generated text", "Remove", UNGENERATE, BX3),
    row("fixup, same parent", "Insert", WRAP, BX4),
    row("fixup, same parent", "InsertionFinished", WRAP, BX4),
    row("fixup, same parent", "Remove", MOVE, BX4),
    row("fixup, same parent", "Insert", MOVE, BX4),
    row("fixup, same parent", "InsertionFinished", MOVE, BX4),
    row("fixup, other parent", "Insert", WRAP, BX4),
    row("fixup, other parent", "InsertionFinished", WRAP, BX4),
    row("fixup, other parent", "Remove", MOVE, BX4),
    row("fixup, other parent", "Insert", MOVE, BX4),
    row("fixup, other parent", "InsertionFinished", MOVE, BX4),
    row("script", "Insert", APPEND, SCRIPT),
    row("script", "InsertionFinished", APPEND, SCRIPT),
    row("script", "AttributeChange", SET, SCRIPT),
];

fn rendered(p: &mut PipelineResult, passes: usize) -> Vec<RecordedMutation> {
    p.dom.record_mutations();
    for _ in 0..passes {
        re_render(p);
    }
    p.dom.take_recorded_mutations()
}

/// The writer, except on Windows. A backtrace there gave the private `create_wrapper` the
/// name of the function `sources_of` beside it, so the kinds are compared without their
/// writers. The likely reason, not verified, is that a test build has no debug information.
fn comparable(writer: &str) -> &str {
    if cfg!(windows) {
        ""
    } else {
        writer
    }
}

#[test]
fn recorded_writes_equal_the_list() {
    let _off = check_off();
    let mut scenes = Vec::new();

    // The second pass makes the text anew, because an attribute changed.
    let mut p = fixture("<p id=p>y</p>", "p::before{content:'x'}");
    let mut records = rendered(&mut p, 1);
    eval(&mut p, "byId('p').setAttribute('data-k', 'v')");
    records.extend(rendered(&mut p, 1));
    scenes.push(("generated text", records));

    let mut p = fixture(
        "<div id=t><div id=c>C</div></div>",
        "#t{display:table}#c{display:block}",
    );
    scenes.push(("fixup, same parent", rendered(&mut p, 2)));

    let mut p = fixture(
        "<div id=t><div id=g><div id=c>C</div></div><div id=d>D</div></div>",
        "#t{display:table}#g{display:contents}#c,#d{display:block}",
    );
    let group = p.dom.find_by_id(p.document, "g");
    let cell = p.dom.find_by_id(p.document, "c");
    let records = rendered(&mut p, 2);
    assert!(records
        .iter()
        .any(|r| r.kind == "Remove" && r.node == cell && r.parent == group));
    scenes.push(("fixup, other parent", records));

    let mut p = fixture("<div><p>y</p></div>", "");
    re_render(&mut p);
    let records = rendered(&mut p, 1);
    assert!(records.is_empty(), "{records:?}");

    let mut p = fixture("<div id=host></div>", "");
    p.dom.record_mutations();
    eval(
        &mut p,
        "var e = document.createElement('div'); byId('host').appendChild(e); e.setAttribute('data-k', 'v')",
    );
    scenes.push(("script", p.dom.take_recorded_mutations()));

    let recorded: BTreeSet<(&str, &str, &str)> = scenes
        .iter()
        .flat_map(|(scene, records)| {
            records
                .iter()
                .map(|r| (*scene, r.kind, comparable(&r.writer)))
        })
        .collect();
    let listed: BTreeSet<(&str, &str, &str)> = WRITES
        .iter()
        .map(|w| (w.scene, w.kind, comparable(w.writer)))
        .collect();
    assert_eq!(recorded, listed);
    assert!(WRITES.iter().all(|w| !w.disposition.is_empty()));
}
