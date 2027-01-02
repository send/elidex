//! The main size of a column whose height is `auto` (CSS Flexbox 1 §9.2 step 3), in this
//! crate alone. The cases through CSS are in elidex-layout, `column_flex_main.rs`.

use super::fragmentation::do_layout_flex_fragmented;
use super::*;
use elidex_layout_block::{FragmentainerContext, FragmentationType};

fn column() -> ComputedStyle {
    ComputedStyle {
        flex_direction: FlexDirection::Column,
        ..flex_container()
    }
}

/// Two items, 60 and 40 high: the height of the container, then `[y, height]` of each.
fn two(container: ComputedStyle, grow: f32) -> [f32; 5] {
    let items = [60., 40.].map(|height| ComputedStyle {
        flex_grow: grow,
        ..flex_item(10., height)
    });
    let (mut dom, root, nodes) = make_flex_dom(container, &items);
    let lb = do_layout_flex(
        &mut dom,
        root,
        100.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        BLOCK_ONLY,
    );
    let [a, b] = [nodes[0], nodes[1]].map(|node| get_lb(&dom, node).content);
    [
        lb.content.size.height,
        a.origin.y,
        a.size.height,
        b.origin.y,
        b.size.height,
    ]
}

#[test]
fn the_items_share_the_size_of_the_content() {
    let packed = [100., 0., 60., 60., 40.];
    let centred = ComputedStyle {
        justify_content: JustifyContent::Center,
        ..column()
    };
    let reversed = ComputedStyle {
        flex_direction: FlexDirection::ColumnReverse,
        ..column()
    };
    let grown = ComputedStyle {
        min_height: Dimension::Length(300.),
        ..column()
    };
    let got = [
        two(column(), 0.),
        two(column(), 1.),
        two(centred, 0.),
        two(reversed, 0.),
        two(grown, 1.),
    ];
    let want = [
        packed,
        packed,
        packed,
        [100., 40., 60., 0., 40.],
        // 300 - 100 = 200 free, 100 each.
        [300., 0., 160., 160., 140.],
    ];
    assert_eq!(got, want);
}

/// Two of the three 60px items fit into 130.
#[test]
fn growing_items_break_at_the_size_of_their_content() {
    let item = ComputedStyle {
        flex_grow: 1.,
        ..flex_item(10., 60.)
    };
    let (mut dom, root, _) = make_flex_dom(column(), &[item.clone(), item.clone(), item]);
    let outcome = do_layout_flex_fragmented(
        &mut dom,
        root,
        100.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        BLOCK_ONLY,
        Some(FragmentainerContext {
            available_block_size: 130.,
            fragmentation_type: FragmentationType::Column,
        }),
        None,
    );
    let token = outcome.break_token.expect("a break after the second item");
    assert_eq!(token.consumed_block_size, 120.);
    assert_eq!(outcome.layout_box.content.size.height, 120.);
}

thread_local! {
    /// Measuring calls without an assigned size.
    static MEASURED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// An item is measured only where its base size, its automatic minimum or its contribution
/// depends on the content, and then once for all of them. In a vertical writing mode the
/// automatic minimum is a min-content size, which needs no layout: `[horizontal, vertical]`.
#[test]
fn an_item_is_measured_once_for_the_main_size() {
    let dispatch = elidex_layout_block::FormattingDispatch::new(
        |dom, entity, input| {
            let assigned = input.assigned.content;
            if input.probe.is_probe() && assigned.width.is_none() && assigned.height.is_none() {
                MEASURED.set(MEASURED.get() + 1);
            }
            layout_block_only(dom, entity, input)
        },
        elidex_layout_block::intrinsic::compute_block_intrinsic,
    );
    let auto = Dimension::Auto;
    let fixed = Dimension::Length(50.);
    let zero = FlexBasis::Length(0.);
    let none = Dimension::ZERO;
    for (container, basis, height, min, grow, shrink, want) in [
        // The flex base size is measured.
        (&auto, &FlexBasis::Auto, &auto, &none, 0., 1., [1, 1]),
        (&auto, &FlexBasis::Auto, &auto, &none, 1., 1., [1, 1]),
        // `height` is the base size and the contribution.
        (&auto, &FlexBasis::Auto, &fixed, &none, 0., 1., [0, 0]),
        (&auto, &zero, &auto, &none, 0., 0., [0, 0]),
        (&auto, &zero, &auto, &none, 1., 1., [1, 1]),
        // The container's height does not depend on the content.
        (&fixed, &zero, &auto, &none, 1., 1., [0, 0]),
        // The automatic minimum.
        (&fixed, &zero, &auto, &auto, 1., 1., [1, 0]),
        (&fixed, &FlexBasis::Auto, &auto, &auto, 1., 1., [1, 1]),
        (&fixed, &FlexBasis::Auto, &fixed, &auto, 0., 1., [1, 0]),
        (&auto, &zero, &auto, &auto, 1., 1., [1, 1]),
        (&auto, &FlexBasis::Auto, &auto, &auto, 1., 1., [1, 1]),
    ] {
        let got = [WritingMode::HorizontalTb, WritingMode::VerticalLr].map(|writing_mode| {
            let item = ComputedStyle {
                writing_mode,
                height: height.clone(),
                min_height: min.clone(),
                flex_basis: basis.clone(),
                flex_grow: grow,
                flex_shrink: shrink,
                ..flex_item(10., 0.)
            };
            let owner = ComputedStyle {
                height: container.clone(),
                ..column()
            };
            let (mut dom, root, _) = make_flex_dom(owner, &[item]);
            MEASURED.set(0);
            do_layout_flex(
                &mut dom,
                root,
                100.,
                None,
                Point::ZERO,
                &FontDatabase::new(),
                0,
                dispatch,
            );
            MEASURED.get()
        });
        assert_eq!(
            got, want,
            "{container:?} {basis:?} {height:?} {min:?} {grow} {shrink}"
        );
    }
}

thread_local! {
    static INNERMOST: std::cell::Cell<Option<Entity>> = const { std::cell::Cell::new(None) };
    static INNERMOST_LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How often the innermost of `depth` nested items is laid out. All but the innermost are
/// column containers; with `blocks` each of them has a block of a fixed width around it.
fn innermost_layouts(
    depth: usize,
    container: &ComputedStyle,
    item: &ComputedStyle,
    blocks: bool,
) -> usize {
    fn dispatch(
        dom: &mut EcsDom,
        entity: Entity,
        input: &LayoutInput<'_>,
    ) -> elidex_layout_block::LayoutOutcome {
        if INNERMOST.get() == Some(entity) {
            INNERMOST_LAYOUTS.set(INNERMOST_LAYOUTS.get() + 1);
        }
        if elidex_layout_block::get_style(dom, entity).display == Display::Flex {
            layout_flex(dom, entity, input, NESTED)
        } else {
            elidex_layout_block::block::layout_block_inner(dom, entity, input, NESTED)
        }
    }
    const NESTED: elidex_layout_block::FormattingDispatch =
        elidex_layout_block::FormattingDispatch::new(
            dispatch,
            elidex_layout_block::intrinsic::compute_block_intrinsic,
        );

    fn add(dom: &mut EcsDom, parent: Entity, style: &ComputedStyle) -> Entity {
        let node = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(parent, node));
        dom.world_mut().insert_one(node, style.clone()).unwrap();
        node
    }

    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(root, container.clone()).unwrap();
    let mut parent = root;
    for level in 1..=depth {
        let mut style = ComputedStyle {
            flex_direction: container.flex_direction,
            align_items: container.align_items,
            ..item.clone()
        };
        if blocks {
            style.display = Display::Block;
            style.width = Dimension::Length(50.);
        } else if level < depth {
            style.display = Display::Flex;
        }
        parent = add(&mut dom, parent, &style);
        if blocks && level < depth {
            parent = add(&mut dom, parent, container);
        }
    }
    INNERMOST.set(Some(parent));
    INNERMOST_LAYOUTS.set(0);
    do_layout_flex(
        &mut dom,
        root,
        100.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        NESTED,
    );
    INNERMOST_LAYOUTS.get()
}

/// The number of layouts in nested columns (`#11-nested-flex-grid-items-laid-out-twice`).
#[test]
fn nested_columns_are_laid_out_this_often() {
    let powers = |base: usize| (1..=8).map(|n| base.pow(n)).collect::<Vec<_>>();
    let zero = FlexBasis::Length(0.);
    for (basis, grow, min, nested, blocks) in [
        (&zero, 1., Dimension::ZERO, (2..=9).collect(), powers(2)),
        (&zero, 1., Dimension::Auto, powers(2), powers(2)),
        (&FlexBasis::Auto, 0., Dimension::ZERO, powers(2), powers(2)),
    ] {
        let item = ComputedStyle {
            display: Display::Block,
            flex_basis: basis.clone(),
            flex_grow: grow,
            flex_shrink: 1.,
            min_height: min.clone(),
            ..Default::default()
        };
        for (between, want) in [(false, nested), (true, blocks)] {
            let got: Vec<_> = (1..=8)
                .map(|depth| innermost_layouts(depth, &column(), &item, between))
                .collect();
            assert_eq!(got, want, "{basis:?} {grow} {min:?} {between}");
        }
    }
}

/// Each shared row needs just its measurements in a probe. Stretch still
/// needs the first candidate at its final size to answer the baseline.
#[test]
fn nested_rows_count_measurements_and_baseline_sources() {
    let fixed = FlexBasis::Length(50.);
    for (basis, align_items, expected) in [
        (&fixed, AlignItems::Baseline, [2, 3, 5, 9]),
        (&FlexBasis::Content, AlignItems::Baseline, [3, 7, 31, 511]),
        (&fixed, AlignItems::Stretch, [2, 4, 16, 256]),
    ] {
        let container = ComputedStyle {
            align_items,
            ..flex_container()
        };
        let item = ComputedStyle {
            display: Display::Block,
            min_width: Dimension::ZERO,
            flex_basis: basis.clone(),
            ..Default::default()
        };
        let got = [1, 2, 4, 8].map(|depth| innermost_layouts(depth, &container, &item, false));
        assert_eq!(got, expected, "{basis:?} {align_items:?}");
    }
}
