//! The values of form controls after the writes of the render pass, with the form control
//! consumer and without it.
use elidex_ecs::{
    Attributes, EcsDom, Entity, MutationDispatcher, MutationEvent, PseudoElementMarker,
    RecordedMutation,
};
use elidex_form::FormControlReconciler;

use crate::render_constructs_effects::{eval, fixture, read};
use crate::screen::check::check_off;
use crate::{re_render, PipelineResult};

/// The form control consumer alone.
struct FormOnly;

impl MutationDispatcher for FormOnly {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        FormControlReconciler.handle(event, dom);
    }
}

/// What the render pass writes to a page.
#[derive(Clone, Copy)]
enum Writes {
    /// Every `option` goes under another parent.
    Options,
    /// The text of the `textarea` goes under another parent.
    Text,
    /// The generated text of these elements is removed and made again.
    Generated(&'static [&'static str]),
    Nothing,
}

struct Page {
    html: &'static str,
    script: &'static str,
    css: &'static str,
    value: &'static str,
    writes: Writes,
}

const SELECT: &str = "[s.selectedIndex, JSON.stringify(s.value), [...s.querySelectorAll('option')].map(o => o.selected)].join(' ')";
const TEXTAREA: &str = "[t.value, t.defaultValue].map(v => JSON.stringify(v)).join(' ')";

/// The nodes that are to move, each with its parent before the pass.
fn movers(p: &PipelineResult, writes: Writes) -> Vec<(Entity, Entity)> {
    let nodes = match writes {
        Writes::Options => p.dom.query_by_tag("option"),
        Writes::Text => p
            .dom
            .get_first_child(p.dom.query_by_tag("textarea")[0])
            .into_iter()
            .collect(),
        Writes::Generated(_) | Writes::Nothing => return Vec::new(),
    };
    assert!(!nodes.is_empty());
    nodes
        .into_iter()
        .map(|node| (node, p.dom.get_parent(node).expect("a parent")))
        .collect()
}

fn has(records: &[RecordedMutation], kind: &str, node: Entity, parent: Option<Entity>) -> bool {
    records
        .iter()
        .any(|r| r.kind == kind && r.node == Some(node) && r.parent == parent)
}

fn assert_written(
    p: &PipelineResult,
    writes: Writes,
    movers: &[(Entity, Entity)],
    records: &[RecordedMutation],
) {
    for &(node, old) in movers {
        let new = p.dom.get_parent(node);
        assert_ne!(new, Some(old));
        assert!(has(records, "Remove", node, Some(old)), "{records:?}");
        assert!(has(records, "Insert", node, new), "{records:?}");
    }
    match writes {
        Writes::Generated(tags) => {
            for tag in tags {
                let element = p.dom.query_by_tag(tag)[0];
                let generated = p.dom.get_first_child(element).expect("generated text");
                assert!(p.dom.world().get::<&PseudoElementMarker>(generated).is_ok());
                assert!(has(records, "Insert", generated, Some(element)));
                assert!(records.iter().any(|r| {
                    r.kind == "Remove"
                        && r.parent == Some(element)
                        && r.node.is_some_and(|old| !p.dom.contains(old))
                }));
            }
        }
        Writes::Nothing => assert!(records.is_empty(), "{records:?}"),
        Writes::Options | Writes::Text => {}
    }
}

/// The value after each of two render passes.
fn values(page: &Page, with_consumer: bool) -> Vec<String> {
    let mut p = fixture("<div id=host></div>", page.css);
    let (html, script) = (page.html, page.script);
    eval(
        &mut p,
        &format!("byId('host').innerHTML = {html:?}; var s = byId('s'), t = byId('t'); {script}"),
    );
    let movers = movers(&p, page.writes);
    let mut records = Vec::new();
    let mut values = Vec::new();
    p.dom.record_mutations();
    for _ in 0..2 {
        // The read of a value is a script, and its writes are not the pass's.
        let _ = p.dom.take_recorded_mutations();
        if with_consumer {
            let previous = p.dom.set_mutation_dispatcher(Box::new(FormOnly));
            assert!(previous.is_none());
        }
        re_render(&mut p);
        if with_consumer {
            p.dom.clear_mutation_dispatcher();
        }
        records.extend(p.dom.take_recorded_mutations());
        values.push(read(&mut p, page.value));
    }
    assert_written(&p, page.writes, &movers, &records);
    let first_option = insert_option(&mut p, with_consumer);
    assert_eq!(first_option, if with_consumer { "0" } else { "-1" });
    values
}

/// The control of the consumer: the `selectedIndex` of an empty `select` that got an
/// option (HTML §4.10.7, the *selectedness setting algorithm* selects the first one).
fn insert_option(p: &mut PipelineResult, with_consumer: bool) -> String {
    let owner = p.dom.node_document_for_new_nodes(p.document);
    let select = p
        .dom
        .create_element_with_owner("select", Attributes::default(), owner);
    let option = p
        .dom
        .create_element_with_owner("option", Attributes::default(), owner);
    assert!(p.dom.set_attribute(select, "id", "control").did_set);
    let host = p.dom.find_by_id(p.document, "host").expect("the host");
    assert!(p.dom.append_child(host, select));
    if with_consumer {
        assert!(p.dom.set_mutation_dispatcher(Box::new(FormOnly)).is_none());
    }
    let _ = p.dom.take_recorded_mutations();
    assert!(p.dom.append_child(select, option));
    let records = p.dom.take_recorded_mutations();
    assert!(has(&records, "Insert", option, Some(select)), "{records:?}");
    p.dom.clear_mutation_dispatcher();
    read(p, "byId('control').selectedIndex")
}

fn cell(page: &Page) {
    let _off = check_off();
    let reference = values(page, false);
    assert_eq!(values(page, true), reference);
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-form: passes once BX-4 lands"]
fn form_select_wrapped_in_place_with_none_chosen() {
    cell(&Page {
        html: "<select id=s style='display:block'><option style='display:table-cell' value=a>A</option></select>",
        script: "s.selectedIndex = -1",
        css: "",
        value: SELECT,
        writes: Writes::Options,
    });
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-form: passes once BX-4 lands"]
fn form_option_leaves_a_disabled_group() {
    cell(&Page {
        html: "<select id=s style='display:table'><optgroup disabled style='display:contents'><option style='display:block' value=a>A</option></optgroup><option disabled style='display:block' value=b>B</option></select>",
        script: "",
        css: "",
        value: SELECT,
        writes: Writes::Options,
    });
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-form: passes once BX-4 lands"]
fn form_clean_textarea_is_wrapped() {
    cell(&Page {
        html: "<textarea id=t style='display:table'>abc</textarea>",
        script: "",
        css: "",
        value: TEXTAREA,
        writes: Writes::Text,
    });
}

#[test]
fn form_dirty_textarea_is_wrapped() {
    cell(&Page {
        html: "<textarea id=t style='display:table'>abc</textarea>",
        script: "t.value = 'typed'",
        css: "",
        value: TEXTAREA,
        writes: Writes::Text,
    });
}

#[test]
fn form_select_wrapped_in_place_with_the_second_chosen() {
    cell(&Page {
        html: "<select id=s style='display:block'><option style='display:table-cell' value=a>A</option><option style='display:table-cell' value=b>B</option></select>",
        script: "s.selectedIndex = 1",
        css: "",
        value: SELECT,
        writes: Writes::Options,
    });
}

#[test]
fn form_select_with_generated_text() {
    cell(&Page {
        html: "<select id=s style='display:block'><option value=a>A</option></select>",
        script: "s.selectedIndex = -1",
        css: "select::before, option::before{content:'x'}",
        value: SELECT,
        writes: Writes::Generated(&["select", "option"]),
    });
}

#[test]
fn form_textarea_with_generated_text() {
    cell(&Page {
        html: "<textarea id=t style='display:block'>abc</textarea>",
        script: "",
        css: "textarea::before{content:'x'}",
        value: TEXTAREA,
        writes: Writes::Generated(&["textarea"]),
    });
}

#[test]
fn form_page_without_render_writes() {
    cell(&Page {
        html: "<select id=s><option value=a>A</option></select>",
        script: "s.selectedIndex = -1",
        css: "",
        value: SELECT,
        writes: Writes::Nothing,
    });
}
