//! `column-fill` (auto / balance) and overflow-column tests.

use super::support::{add, block, columns, container, lay_out};
use super::*;
use elidex_plugin::{BoxDecorationBreak, BreakValue};

const HORIZONTAL: WritingMode = WritingMode::HorizontalTb;
const MODES: [WritingMode; 3] = [HORIZONTAL, WritingMode::VerticalRl, WritingMode::VerticalLr];

fn length(value: f32) -> Dimension {
    Dimension::Length(f64::from(value))
}

/// Where the content of each column ends, for the children of `owner` in columns of `height`.
fn extents(dom: &mut EcsDom, owner: Entity, height: f32) -> Vec<Option<f32>> {
    use crate::fill::{fill_columns_sequential, ColumnFillEnv};
    let font_db = make_font_db();
    let input = make_input(&font_db);
    let wm = elidex_plugin::WritingModeContext::default();
    let env = ColumnFillEnv {
        input: &input,
        geom: &crate::algo::ColumnGeometry {
            count: 2,
            width: 100.0,
            gap: 0.0,
        },
        env: &elidex_layout_block::LayoutEnv::from_input(&input, BLOCK_ONLY),
        parent_entity: owner,
        col_ctx: &crate::ColumnLayoutCtx {
            content_origin: Point::ZERO,
            block_offset: 0.0,
            wm,
            child_flow: wm,
        },
    };
    let children = elidex_layout_block::composed_children_flat(dom, owner);
    fill_columns_sequential(dom, &children, &env, height, 10, false)
        .iter()
        .map(|column| column.extent)
        .collect()
}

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

/// The margin counts as it does when the block is fitted, also where the next margin, which
/// is larger, begins above its end.
#[test]
fn extent_of_a_column_has_the_margin_before_the_break() {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, HORIZONTAL);
    let mut first = block(HORIZONTAL, Some(20.0));
    first.margin_bottom = length(5.0);
    add(&mut dom, Some(owner), first);
    let mut second = block(HORIZONTAL, Some(50.0));
    second.margin_top = length(10.0);
    add(&mut dom, Some(owner), second);
    assert_eq!(extents(&mut dom, owner, 60.0), [Some(25.0), Some(60.0)]);
}

#[test]
fn extent_of_a_column_has_the_float_beside_the_break() {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, HORIZONTAL);
    let float = ComputedStyle {
        float: Float::Left,
        width: length(30.0),
        ..block(HORIZONTAL, Some(50.0))
    };
    add(&mut dom, Some(owner), float);
    for _ in 0..3 {
        add(&mut dom, Some(owner), block(HORIZONTAL, Some(20.0)));
    }
    assert_eq!(extents(&mut dom, owner, 55.0), [Some(50.0), Some(20.0)]);
}

/// The margins of the two blocks around the break collapse at the start: 10 counts, and not
/// 16. In the second column they do not collapse.
#[test]
fn extent_of_a_column_has_the_part_of_a_block_in_a_broken_block() {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, HORIZONTAL);
    let mut parent = owner;
    for margin in [10.0, 6.0] {
        let mut style = block(HORIZONTAL, None);
        style.margin_top = length(margin);
        parent = add(&mut dom, Some(parent), style);
    }
    add(&mut dom, Some(parent), block(HORIZONTAL, Some(90.0)));
    add(&mut dom, Some(parent), block(HORIZONTAL, Some(10.0)));
    assert_eq!(extents(&mut dom, owner, 98.0), [Some(100.0), Some(26.0)]);
}

/// A cloned padding is repeated at the break, and the content was fitted without its space.
#[test]
fn extent_of_a_column_has_a_cloned_padding_before_the_break() {
    for (decoration, end) in [
        (BoxDecorationBreak::Slice, 50.0),
        (BoxDecorationBreak::Cloned, 57.0),
    ] {
        let mut dom = EcsDom::new();
        let owner = container(&mut dom, HORIZONTAL);
        let mut style = block(HORIZONTAL, None);
        style.box_decoration_break = decoration;
        style.padding.top = length(10.0);
        style.padding.bottom = length(7.0);
        let broken = add(&mut dom, Some(owner), style);
        for _ in 0..2 {
            add(&mut dom, Some(broken), block(HORIZONTAL, Some(40.0)));
        }
        assert_eq!(
            extents(&mut dom, owner, 70.0),
            [Some(end), Some(57.0)],
            "{decoration:?}"
        );
    }
}

/// With more forced breaks than columns no height passes the search, and the columns are as
/// high as the whole content (`#11-multicol-forced-breaks-make-columns-too-high`).
#[test]
fn forced_breaks_keep_the_height_of_the_content_if_there_are_columns_for_them() {
    for (heights, expected) in [(vec![50.0, 30.0], 50.0), (vec![50.0, 50.0, 50.0], 150.0)] {
        let mut dom = EcsDom::new();
        let owner = container(&mut dom, HORIZONTAL);
        let last = heights.len() - 1;
        for (index, &height) in heights.iter().enumerate() {
            let mut style = block(HORIZONTAL, Some(height));
            if index < last {
                style.break_after = BreakValue::Column;
            }
            add(&mut dom, Some(owner), style);
        }
        lay_out(&mut dom, owner);
        assert_eq!(columns(&dom, owner)[0].2, expected, "{heights:?}");
    }
}

/// The search ends after ten steps, here almost 2px above the content.
#[test]
fn very_high_columns_are_as_high_as_their_content() {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, HORIZONTAL);
    for _ in 0..100 {
        add(&mut dom, Some(owner), block(HORIZONTAL, Some(40.0)));
    }
    lay_out(&mut dom, owner);
    assert_eq!(columns(&dom, owner), [(2, 0.0, 2000.0)]);
}

#[test]
fn maximum_height_limits_the_columns_only_if_the_content_is_higher() {
    for (maximum, expected) in [(150.0, (2, 0.0, 100.0)), (60.0, (4, 0.0, 60.0))] {
        let mut dom = EcsDom::new();
        let style = ComputedStyle {
            column_count: Some(2),
            max_height: length(maximum),
            ..block(HORIZONTAL, None)
        };
        let owner = add(&mut dom, None, style);
        for _ in 0..10 {
            add(&mut dom, Some(owner), block(HORIZONTAL, Some(20.0)));
        }
        lay_out(&mut dom, owner);
        assert_eq!(columns(&dom, owner), [expected]);
    }
}

#[test]
fn balanced_columns_are_as_high_as_their_content_in_every_writing_mode() {
    for mode in MODES {
        let mut dom = EcsDom::new();
        let owner = container(&mut dom, mode);
        let mut style = block(mode, None);
        *match mode {
            WritingMode::VerticalRl => &mut style.padding.right,
            WritingMode::VerticalLr => &mut style.padding.left,
            _ => &mut style.padding.top,
        } = length(10.0);
        let broken = add(&mut dom, Some(owner), style);
        for _ in 0..10 {
            add(&mut dom, Some(broken), block(mode, Some(20.0)));
        }
        lay_out(&mut dom, owner);
        assert_eq!(columns(&dom, owner), [(2, 0.0, 110.0)], "{mode:?}");
        let content = dom.world().get::<&LayoutBox>(owner).unwrap().content.size;
        let size = if mode.is_horizontal() {
            content.height
        } else {
            content.width
        };
        assert_eq!(size, 110.0, "{mode:?}");
    }
}

/// A container of this block size with one column at least, filled as `fill` says.
fn stated(dom: &mut EcsDom, mode: WritingMode, block_size: f32, fill: ColumnFill) -> Entity {
    let style = ComputedStyle {
        column_count: Some(1),
        column_fill: fill,
        ..block(mode, Some(block_size))
    };
    add(dom, None, style)
}

/// A column takes content up to 1/64 px larger than it, whatever gives it its height.
#[test]
fn only_content_more_than_the_slack_too_large_goes_to_the_next_column() {
    let slack = 1.0 / 64.0;
    let cases = [
        (0.0, 1),
        (slack / 2.0, 1),
        (slack, 1),
        (slack * 1.25, 2),
        (slack * 2.0, 2),
    ];
    for fill in [ColumnFill::Auto, ColumnFill::Balance] {
        for (excess, count) in cases {
            let mut dom = EcsDom::new();
            let owner = stated(&mut dom, HORIZONTAL, 100.0, fill);
            for height in [50.0, 50.0 + excess] {
                add(&mut dom, Some(owner), block(HORIZONTAL, Some(height)));
            }
            lay_out(&mut dom, owner);
            assert_eq!(
                columns(&dom, owner),
                [(count, 0.0, 100.0)],
                "{fill:?}, {excess} too large"
            );
        }
    }
}

/// The block and the inline-block get half of the column, without the slack.
#[test]
fn percentages_in_a_column_are_of_its_height_without_the_slack() {
    for mode in MODES {
        for display in [Display::Block, Display::InlineBlock] {
            let mut dom = EcsDom::new();
            let owner = stated(&mut dom, mode, 100.0, ColumnFill::Auto);
            let mut style = ComputedStyle {
                display,
                ..block(mode, None)
            };
            let half = Dimension::Percentage(50.0);
            if mode.is_horizontal() {
                style.height = half;
            } else {
                style.width = half;
            }
            let child = add(&mut dom, Some(owner), style);
            lay_out(&mut dom, owner);
            let content = dom.world().get::<&LayoutBox>(child).unwrap().content.size;
            let size = if mode.is_horizontal() {
                content.height
            } else {
                content.width
            };
            assert_eq!(size, 50.0, "{mode:?} {display:?}");
        }
    }
}
