//! What a layout of the container records about its columns, and which layouts do.

use super::support::{add, block, lay_out, lay_out_as, lines, LINE};
use super::*;
use crate::fill::{fill_columns_sequential, ColumnFillEnv};
use elidex_ecs::InColumn;

/// A paragraph that breaks at every line, with atomic inlines that take a line each.
fn paragraph(dom: &mut EcsDom, atomics: usize) -> (Entity, Entity, Vec<Entity>) {
    let style = |height| block(WritingMode::HorizontalTb, height);
    let owner = ComputedStyle {
        column_count: Some(2),
        column_fill: ColumnFill::Auto,
        ..style(Some(LINE))
    };
    let owner = add(dom, None, owner);
    let broken = ComputedStyle {
        orphans: 1,
        widows: 1,
        ..style(None)
    };
    let broken = add(dom, Some(owner), broken);
    let atomic = ComputedStyle {
        display: Display::InlineBlock,
        width: Dimension::Length(2.0),
        ..style(Some(LINE))
    };
    let atomics = (0..atomics).map(|_| add(dom, Some(broken), atomic.clone()));
    let atomics = atomics.collect();
    (owner, broken, atomics)
}

fn records(dom: &EcsDom, atomics: &[Entity]) -> Vec<Option<u32>> {
    let record = |&atomic: &Entity| dom.world().get::<&InColumn>(atomic).ok().map(|c| c.0);
    atomics.iter().map(record).collect()
}

#[test]
fn a_probe_writes_and_removes_nothing() {
    let mut dom = EcsDom::new();
    let (owner, broken, atomics) = paragraph(&mut dom, 4);
    support::text(&mut dom, broken, "1 2");
    let recorded = |dom: &EcsDom| {
        let nodes = dom.fragment_tree().fragments_for(broken);
        let columns: Vec<_> = nodes.map(|node| node.fragmentainer).collect();
        // The flow is on the first child.
        (columns, records(dom, &atomics), lines(dom, atomics[0]))
    };
    lay_out_as(&mut dom, owner, elidex_layout_block::Probe::Layout);
    assert_eq!(recorded(&dom), (vec![], vec![None; 4], vec![]));

    lay_out(&mut dom, owner);
    let before = recorded(&dom);
    assert_eq!(before.0, [0, 1, 2, 3, 4, 5]);
    assert_eq!(before.1, [Some(0), Some(1), Some(2), Some(3)]);
    assert_eq!(before.2.len(), 6);

    // With another height, so that a probe that wrote something would show.
    let height = |dom: &mut EcsDom, lines: f64| {
        let mut style = dom.world_mut().get::<&mut ComputedStyle>(owner).unwrap();
        style.height = Dimension::Length(lines * f64::from(LINE));
    };
    height(&mut dom, 2.0);
    lay_out_as(&mut dom, owner, elidex_layout_block::Probe::Layout);
    assert_eq!(recorded(&dom), before);

    lay_out(&mut dom, owner);
    let after = recorded(&dom);
    assert_eq!(after.0, [0, 1, 2]);
    assert_eq!(after.1, [Some(0), Some(0), Some(1), Some(1)]);

    // Whole in the first column.
    height(&mut dom, 6.0);
    lay_out(&mut dom, owner);
    let whole = recorded(&dom);
    assert_eq!((whole.0, whole.1), (vec![], vec![None; 4]));
}

/// The number of columns has a limit. The last column lays out all that is left of the run.
#[test]
fn what_is_past_the_last_column_is_recorded_in_it() {
    let mut dom = EcsDom::new();
    let (owner, broken, atomics) = paragraph(&mut dom, 5);
    let fonts = make_font_db();
    let input = make_input(&fonts);
    let wm = elidex_plugin::WritingModeContext::default();
    let geom = crate::algo::ColumnGeometry {
        count: 2,
        width: 3.0,
        gap: 0.0,
    };
    let env = ColumnFillEnv {
        input: &input,
        geom: &geom,
        env: &elidex_layout_block::LayoutEnv::from_input(&input, BLOCK_ONLY),
        parent_entity: owner,
        col_ctx: &crate::ColumnLayoutCtx {
            content_origin: Point::ZERO,
            block_offset: 0.0,
            wm,
            child_flow: wm,
        },
    };
    let mut lay_out = |limit| {
        let columns = fill_columns_sequential(&mut dom, &[broken], &env, LINE, limit, false);
        crate::commit_columns(&mut dom, owner, &columns, 0);
        records(&dom, &atomics)
    };
    assert_eq!(lay_out(10), [0, 1, 2, 3, 4].map(Some));
    assert_eq!(lay_out(3), [0, 1, 2, 2, 2].map(Some));
}
