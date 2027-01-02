//! A 4px container with two columns, and what its layout made.

use super::*;
use elidex_plugin::LineHeight;

pub(super) const LINE: f32 = 16.0;

fn font_db() -> FontDatabase {
    FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )))
}

pub(super) fn block(writing_mode: WritingMode, block_size: Option<f32>) -> ComputedStyle {
    let size = block_size.map_or(Dimension::Auto, |v| Dimension::Length(f64::from(v)));
    let mut style = ComputedStyle {
        display: Display::Block,
        writing_mode,
        font_family: vec!["Elidex Test Digits".into()],
        line_height: LineHeight::Px(LINE),
        ..ComputedStyle::default()
    };
    if writing_mode.is_horizontal() {
        style.height = size;
    } else {
        style.width = size;
    }
    style
}

pub(super) fn add(dom: &mut EcsDom, parent: Option<Entity>, style: ComputedStyle) -> Entity {
    let entity = elem(dom, "div");
    if let Some(parent) = parent {
        dom.append_child(parent, entity);
    }
    dom.world_mut().insert_one(entity, style).unwrap();
    entity
}

pub(super) fn container(dom: &mut EcsDom, writing_mode: WritingMode) -> Entity {
    let style = ComputedStyle {
        column_count: Some(2),
        ..block(writing_mode, None)
    };
    add(dom, None, style)
}

pub(super) fn text(dom: &mut EcsDom, parent: Entity, content: &str) -> Entity {
    let node = dom.create_text_ownerless_fixture(content);
    dom.append_child(parent, node);
    node
}

/// Lay out in a 4px inline size: with zero gap, each column fits one 2px letter.
pub(super) fn lay_out(dom: &mut EcsDom, owner: Entity) {
    lay_out_as(dom, owner, elidex_layout_block::Probe::No);
}

pub(super) fn lay_out_as(dom: &mut EcsDom, owner: Entity, probe: elidex_layout_block::Probe) {
    let fonts = font_db();
    let flow = {
        let style = dom.world().get::<&ComputedStyle>(owner).unwrap();
        elidex_plugin::WritingModeContext::new(style.writing_mode, style.direction)
    };
    let size = if flow.is_horizontal() {
        CssSize::definite(4.0, 800.0)
    } else {
        CssSize::definite(800.0, 4.0)
    };
    let input = LayoutInput {
        containing: size,
        basis: elidex_layout_block::PercentageBasis::new(size.width.into(), size.height, flow),
        probe,
        ..make_input(&fonts)
    };
    layout_multicol(dom, owner, &input, BLOCK_ONLY);
}

/// `(text, inline start, block start)` of each line; empty without an `InlineFlow`.
pub(super) fn lines(dom: &EcsDom, run_start: Entity) -> Vec<(String, f32, f32)> {
    let Ok(flow) = dom.world().get::<&InlineFlow>(run_start) else {
        return Vec::new();
    };
    flow.fragments
        .iter()
        .flat_map(|fragment| &fragment.lines)
        .map(|line| {
            let content: String = line.runs.iter().filter_map(|run| run.text()).collect();
            let start = line
                .runs
                .first()
                .map_or(f32::NAN, elidex_ecs::InlineFlowRun::inline_start);
            (content.trim().to_string(), start, line.block_start)
        })
        .collect()
}

pub(super) fn origin(dom: &EcsDom, entity: Entity) -> Option<Point> {
    let layout = dom.world().get::<&LayoutBox>(entity).ok()?;
    Some(layout.content.origin)
}

pub(super) fn columns(dom: &EcsDom, owner: Entity) -> Vec<(u32, f32, f32)> {
    let info = dom.world().get::<&MulticolInfo>(owner).unwrap();
    info.segments.clone()
}
