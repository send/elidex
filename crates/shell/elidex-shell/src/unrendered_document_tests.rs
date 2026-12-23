//! Only the page's own Document is laid out, painted and hit. An element that a script removes,
//! or moves into another Document, is not, and neither is a Document that no page shows.

use elidex_ecs::Entity;
use elidex_plugin::{LayoutBox, Point, Vector};

use super::{build_pipeline_interactive, re_render, PipelineResult};

const PAGE: &str = "<template id='t'></template><div id='moved'></div><div id='next'></div>";
const WITHOUT: &str = "<template id='t'></template><div id='next'></div>";
const CSS: &str = "body { margin: 0 } div { display: block; height: 20px; width: 50px } \
                   #moved { background: red } #next { background: blue }";

fn page(html: &str) -> PipelineResult {
    let mut pipeline = build_pipeline_interactive(html, CSS);
    re_render(&mut pipeline);
    pipeline
}

fn eval(pipeline: &mut PipelineResult, script: &str) {
    let result = pipeline.eval_script(script);
    assert!(result.error.is_none(), "{:?}", result.error);
}

fn by_id(pipeline: &PipelineResult, id: &str) -> Entity {
    pipeline
        .dom
        .find_by_id(pipeline.document, id)
        .unwrap_or_else(|| panic!("no #{id}"))
}

fn tree_root(pipeline: &PipelineResult, mut entity: Entity) -> Entity {
    while let Some(parent) = pipeline.dom.get_parent(entity) {
        entity = parent;
    }
    entity
}

fn hit(pipeline: &mut PipelineResult, x: f32, y: f32) -> Option<Entity> {
    let query = elidex_layout::HitTestQuery {
        point: Point::new(x, y),
        scroll: Vector::<f32>::ZERO,
    };
    pipeline.hit_test(&query).map(|hit| hit.entity)
}

fn layout_box(pipeline: &PipelineResult, entity: Entity) -> Option<String> {
    let layout_box = pipeline.dom.world().get::<&LayoutBox>(entity).ok()?;
    Some(format!("{layout_box:?}"))
}

fn painted(pipeline: &PipelineResult) -> String {
    format!("{:?}", pipeline.display_list)
}

/// `script` takes `#moved` out of the page: it is not hit before the next render, and that
/// render is the one of a page that never had it.
fn leaves_the_page(script: &str) -> (PipelineResult, Entity) {
    let mut pipeline = page(PAGE);
    let moved = by_id(&pipeline, "moved");
    let next = by_id(&pipeline, "next");
    assert_eq!(hit(&mut pipeline, 10.0, 10.0), Some(moved), "control");
    eval(&mut pipeline, script);
    assert_ne!(tree_root(&pipeline, moved), pipeline.document);
    assert_ne!(hit(&mut pipeline, 10.0, 10.0), Some(moved));

    let before = layout_box(&pipeline, moved);
    assert!(before.is_some());
    re_render(&mut pipeline);
    assert_eq!(painted(&pipeline), painted(&page(WITHOUT)));
    assert_eq!(hit(&mut pipeline, 10.0, 10.0), Some(next));
    for y in (1_u8..100).step_by(4) {
        assert_ne!(hit(&mut pipeline, 10.0, f32::from(y)), Some(moved));
    }
    // Nothing lays it out. Its old box stays: #11-layout-box-retained-after-display-none.
    if let Some(after) = layout_box(&pipeline, moved) {
        assert_eq!(Some(after), before);
    }
    (pipeline, moved)
}

#[test]
fn a_removed_element_is_not_rendered() {
    leaves_the_page("window.kept = document.getElementById('moved'); kept.remove();");
}

#[test]
fn the_document_element_of_a_parsed_document_is_not_rendered() {
    let (pipeline, moved) = leaves_the_page(
        "window.kept = new DOMParser().parseFromString('', 'text/html'); \
         kept.documentElement.remove(); kept.appendChild(document.getElementById('moved'));",
    );
    let parent = pipeline.dom.get_parent(moved);
    assert_eq!(pipeline.dom.node_document(moved), parent);
}

#[test]
fn an_element_in_the_body_of_a_parsed_document_is_not_rendered() {
    let (pipeline, moved) = leaves_the_page(
        "window.kept = new DOMParser().parseFromString('', 'text/html'); \
         kept.body.appendChild(document.getElementById('moved'));",
    );
    let parent = pipeline.dom.get_parent(moved).unwrap();
    assert!(pipeline.dom.has_tag(parent, "body"));
}

#[test]
fn an_element_in_the_document_of_template_contents_is_not_rendered() {
    leaves_the_page(
        "window.kept = document.getElementById('t').content.ownerDocument; \
         kept.append(document.getElementById('moved'));",
    );
}

/// `script` keeps another Document. The page renders as before.
fn does_not_change_the_page(script: &str) {
    let mut pipeline = page(PAGE);
    let control = painted(&pipeline);
    eval(&mut pipeline, script);
    re_render(&mut pipeline);
    assert_eq!(painted(&pipeline), control);
    let boxed: Vec<Entity> = pipeline
        .dom
        .world()
        .query::<(Entity, &LayoutBox)>()
        .iter()
        .map(|(entity, _)| entity)
        .collect();
    assert!(!boxed.is_empty());
    for entity in boxed {
        assert_eq!(tree_root(&pipeline, entity), pipeline.document);
    }
    let moved = by_id(&pipeline, "moved");
    assert_eq!(hit(&mut pipeline, 10.0, 10.0), Some(moved));
}

#[test]
fn a_parsed_document_is_not_rendered() {
    does_not_change_the_page(
        "window.kept = new DOMParser().parseFromString('<p>x</p>', 'text/html');",
    );
}

#[test]
fn a_cloned_document_is_not_rendered() {
    does_not_change_the_page("window.kept = document.cloneNode(true);");
}
