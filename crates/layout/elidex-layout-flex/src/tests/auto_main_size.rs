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

/// An item is measured for the size of the container only where its size depends on the
/// content and the flex base size did not measure it, and then once.
#[test]
fn an_item_is_measured_once_for_the_main_size() {
    let dispatch = elidex_layout_block::FormattingDispatch::new(
        |dom, entity, input| {
            let assigned = input.assigned.content;
            if input.is_probe && assigned.width.is_none() && assigned.height.is_none() {
                MEASURED.set(MEASURED.get() + 1);
            }
            layout_block_only(dom, entity, input)
        },
        elidex_layout_block::intrinsic::compute_block_intrinsic,
    );
    let auto = Dimension::Auto;
    let fixed = Dimension::Length(50.);
    let zero = FlexBasis::Length(0.);
    for (container, basis, height, grow, shrink, want) in [
        // The flex base size is measured.
        (&auto, &FlexBasis::Auto, &auto, 0., 1., 1),
        (&auto, &FlexBasis::Auto, &auto, 1., 1., 1),
        // `height` is the base size and the contribution.
        (&auto, &FlexBasis::Auto, &fixed, 0., 1., 0),
        (&auto, &zero, &auto, 0., 0., 0),
        (&auto, &zero, &auto, 1., 1., 1),
        // The container's height does not depend on the content.
        (&fixed, &zero, &auto, 1., 1., 0),
    ] {
        let item = ComputedStyle {
            height: height.clone(),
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
        assert_eq!(
            MEASURED.get(),
            want,
            "{container:?} {basis:?} {height:?} {grow} {shrink}"
        );
    }
}
