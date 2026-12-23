//! `column-fill` (auto / balance) and overflow-column tests.

use super::*;

#[test]
fn auto_vs_balance_fill() {
    let mut dom = EcsDom::new();
    let container = elem(&mut dom, "div");
    let style = ComputedStyle {
        display: Display::Block,
        column_count: Some(2),
        column_fill: ColumnFill::Auto,
        height: Dimension::Length(200.0),
        ..ComputedStyle::default()
    };
    let _ = dom.world_mut().insert_one(container, style);

    add_block_child(&mut dom, container, 50.0);
    add_block_child(&mut dom, container, 50.0);

    let font_db = make_font_db();
    let input = make_input(&font_db);
    layout_multicol(&mut dom, container, &input, BLOCK_ONLY);

    let lb = dom.world().get::<&LayoutBox>(container).unwrap();
    // With auto fill and definite height=200, container uses 200.
    assert_eq!(lb.content.size.height, 200.0);
}

// --- Overflow columns ---
#[test]
fn overflow_columns_beyond_count() {
    let mut dom = EcsDom::new();
    let container = elem(&mut dom, "div");
    let style = ComputedStyle {
        display: Display::Block,
        column_count: Some(2),
        column_fill: ColumnFill::Auto,
        height: Dimension::Length(50.0),
        ..ComputedStyle::default()
    };
    let _ = dom.world_mut().insert_one(container, style);

    // Three children that won't fit in 2 columns at 50px each
    add_block_child(&mut dom, container, 50.0);
    add_block_child(&mut dom, container, 50.0);
    add_block_child(&mut dom, container, 50.0);

    let font_db = make_font_db();
    let input = make_input(&font_db);
    layout_multicol(&mut dom, container, &input, BLOCK_ONLY);

    let lb = dom.world().get::<&LayoutBox>(container).unwrap();
    // With definite height + auto fill, container height = definite height
    assert_eq!(lb.content.size.height, 50.0);

    let info = dom.world().get::<&MulticolInfo>(container).unwrap();
    // Overflow columns (CSS Multicol L1 §8.2): 3 children at 50px each into
    // 50px-tall columns → 3 realized columns, one beyond the requested count=2.
    // Asserting the total column count (not just non-empty) validates that
    // overflow columns were actually created.
    let total_columns: u32 = info.segments.iter().map(|&(count, _, _)| count).sum();
    assert!(
        total_columns > 2,
        "expected overflow columns beyond count=2, got {total_columns}"
    );
}

fn cursor_font_db() -> FontDatabase {
    FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )))
}

#[test]
fn direct_text_resumes_in_each_column_without_a_spanning_child_snapshot() {
    use crate::fill::{fill_columns_balanced, fill_columns_sequential, ColumnFillEnv};
    use elidex_layout_block::LayoutEnv;
    let font_db = cursor_font_db();
    for balanced in [false, true] {
        let mut dom = EcsDom::new();
        let owner = elem(&mut dom, "div");
        let style = ComputedStyle {
            display: Display::Block,
            orphans: 1,
            widows: 1,
            font_family: vec!["Elidex Test Digits".into()],
            ..Default::default()
        };
        let wm = elidex_plugin::WritingModeContext::new(style.writing_mode, style.direction);
        dom.world_mut().insert_one(owner, style).unwrap();
        let text = dom.create_text_ownerless_fixture("A B C D");
        dom.append_child(owner, text);
        let input = make_input(&font_db);
        let env = ColumnFillEnv {
            input: &input,
            geom: &crate::algo::ColumnGeometry {
                count: 2,
                width: 1.0,
                gap: 0.0,
            },
            env: &LayoutEnv::from_input(&input, BLOCK_ONLY),
            parent_entity: owner,
            col_ctx: &crate::ColumnLayoutCtx {
                content_origin: Point::ZERO,
                block_offset: 0.0,
                wm,
                child_flow: wm,
            },
        };
        let columns = if balanced {
            fill_columns_balanced(&mut dom, &[text], &env, Some(1.0)).0
        } else {
            fill_columns_sequential(&mut dom, &[text], &env, 1.0, 10, false)
        };
        assert_eq!(columns.len(), 4);
        assert!(columns.iter().all(|col| col.box_snapshots.is_empty()));
        let slice = dom
            .world()
            .get::<&elidex_ecs::ColumnFlowSlice>(owner)
            .unwrap();
        let suffix: String = slice
            .flow_groups
            .iter()
            .flat_map(|(_, lines)| lines)
            .flat_map(|line| &line.runs)
            .filter_map(|r| r.text())
            .collect();
        assert_eq!(suffix, "D");
    }
}

#[test]
fn nested_text_between_siblings_survives_auto_and_balanced_fill() {
    let font_db = cursor_font_db();
    let words = "alpha bravo charlie delta echo foxtrot golf hotel india juliet kilo lima";
    for fill in [ColumnFill::Auto, ColumnFill::Balance] {
        let mut dom = EcsDom::new();
        let owner = elem(&mut dom, "div");
        dom.world_mut()
            .insert_one(
                owner,
                ComputedStyle {
                    display: Display::Block,
                    column_count: Some(2),
                    column_fill: fill,
                    height: Dimension::Length(45.0),
                    ..Default::default()
                },
            )
            .unwrap();
        let (first, a) = add_text_block(&mut dom, owner, "before", 16.0);
        let (split, b) = add_text_block(&mut dom, owner, words, 16.0);
        {
            let mut style = dom.world().get::<&mut ComputedStyle>(split).unwrap();
            style.height = Dimension::Auto;
            style.orphans = 1;
            style.widows = 1;
        }
        let (last, c) = add_text_block(&mut dom, owner, "after", 16.0);
        for child in [first, split, last] {
            dom.world()
                .get::<&mut ComputedStyle>(child)
                .unwrap()
                .font_family = vec!["Elidex Test Digits".into()];
        }
        let input = LayoutInput {
            containing: CssSize::definite(160.0, 800.0),
            basis: elidex_layout_block::PercentageBasis::horizontal(CssSize::definite(
                160.0, 800.0,
            )),
            ..make_input(&font_db)
        };
        layout_multicol(&mut dom, owner, &input, BLOCK_ONLY);
        for (key, expected) in [(a, "before"), (b, words), (c, "after")] {
            let flow = dom.world().get::<&InlineFlow>(key).unwrap();
            let actual: Vec<_> = flow
                .fragments
                .iter()
                .flat_map(|f| &f.lines)
                .flat_map(|line| &line.runs)
                .filter_map(|r| r.text())
                .flat_map(str::split_whitespace)
                .collect();
            assert_eq!(actual, expected.split_whitespace().collect::<Vec<_>>());
        }
        assert!(dom.fragment_tree().fragments_for(split).count() > 1);
        assert_eq!(dom.fragment_tree().fragments_for(first).count(), 0);
        assert_eq!(dom.fragment_tree().fragments_for(last).count(), 0);
    }
}

#[test]
fn mixed_child_keeps_both_run_keys_in_the_resumed_column() {
    let font_db = cursor_font_db();
    for fill in [ColumnFill::Auto, ColumnFill::Balance] {
        for tail in ["D", "D E F"] {
            let mut dom = EcsDom::new();
            let owner = elem(&mut dom, "div");
            dom.world_mut()
                .insert_one(
                    owner,
                    ComputedStyle {
                        display: Display::Block,
                        column_count: Some(2),
                        column_fill: fill,
                        height: Dimension::Length(32.0),
                        ..Default::default()
                    },
                )
                .unwrap();
            let child = elem(&mut dom, "div");
            dom.append_child(owner, child);
            dom.world_mut()
                .insert_one(
                    child,
                    ComputedStyle {
                        display: Display::Block,
                        font_family: vec!["Elidex Test Digits".into()],
                        line_height: elidex_plugin::LineHeight::Px(16.0),
                        orphans: 1,
                        widows: 1,
                        ..Default::default()
                    },
                )
                .unwrap();
            let first = dom.create_text_ownerless_fixture("A B C");
            dom.append_child(child, first);
            add_block_child(&mut dom, child, 0.0);
            let last = dom.create_text_ownerless_fixture(tail);
            dom.append_child(child, last);
            let input = LayoutInput {
                containing: CssSize::definite(2.0, 100.0),
                basis: elidex_layout_block::PercentageBasis::horizontal(CssSize::definite(
                    2.0, 100.0,
                )),
                ..make_input(&font_db)
            };
            layout_multicol(&mut dom, owner, &input, BLOCK_ONLY);
            for (key, expected) in [(first, "A B C"), (last, tail)] {
                let flow = dom.world().get::<&InlineFlow>(key).unwrap();
                let words: Vec<_> = flow
                    .fragments
                    .iter()
                    .flat_map(|f| &f.lines)
                    .flat_map(|l| &l.runs)
                    .filter_map(|r| r.text())
                    .flat_map(str::split_whitespace)
                    .collect();
                assert_eq!(words, expected.split_whitespace().collect::<Vec<_>>());
            }
        }
    }
}

/// Two blocks that exactly fill a column stay in it wherever the container is.
#[test]
fn blocks_that_exactly_fill_a_column_stay_in_it_at_every_position() {
    let font_db = make_font_db();
    for start in [0.0, 8.0, 1000.3, 8192.0, 8192.3] {
        let mut dom = EcsDom::new();
        let container = elem(&mut dom, "div");
        let style = ComputedStyle {
            display: Display::Block,
            column_count: Some(2),
            column_fill: ColumnFill::Auto,
            height: Dimension::Length(120.7),
            ..ComputedStyle::default()
        };
        let _ = dom.world_mut().insert_one(container, style);
        add_block_child(&mut dom, container, 60.35);
        add_block_child(&mut dom, container, 60.35);

        let input = LayoutInput {
            offset: Point::new(0.0, start),
            ..make_input(&font_db)
        };
        layout_multicol(&mut dom, container, &input, BLOCK_ONLY);

        let info = dom.world().get::<&MulticolInfo>(container).unwrap();
        let columns: Vec<u32> = info.segments.iter().map(|&(count, _, _)| count).collect();
        assert_eq!(columns, [1], "start {start}");
    }
}
