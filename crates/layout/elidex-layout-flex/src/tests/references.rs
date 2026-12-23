use super::*;
use std::cell::{Cell, RefCell};

thread_local! {
    static ITEM: Cell<(f32,f32,f32,f32)>=const{Cell::new((0.,0.,0.,0.))};
    static PROBES: RefCell<Vec<f32>>=const{RefCell::new(Vec::new())};
}

pub(crate) fn observe(item: &FlexItem) {
    ITEM.set((
        item.flex_base_size,
        item.max_main,
        item.pb_main,
        item.margin_main,
    ));
}

fn run(owner: ComputedStyle, item: &ComputedStyle) -> LayoutBox {
    let (mut dom, container, children) = make_flex_dom(owner, std::slice::from_ref(item));
    PROBES.with_borrow_mut(Vec::clear);
    do_layout_flex(
        &mut dom,
        container,
        300.,
        Some(200.),
        Point::ZERO,
        &FontDatabase::new(),
        0,
        FormattingDispatch::new(
            |dom, e, input| {
                let style = elidex_layout_block::get_style(dom, e);
                let out = layout_block_only(dom, e, input);
                assert_eq!(elidex_layout_block::get_style(dom, e), style);
                if input.is_probe {
                    PROBES.with_borrow_mut(|p| p.push(input.containing.width));
                    if input.containing.width == 1. || input.containing.width == 1e6 {
                        assert_eq!(input.basis.size.width, Some(100.));
                        assert_eq!(
                            (
                                input.assigned.axis(true).used,
                                input.assigned.axis(false).used
                            ),
                            (None, None)
                        );
                        assert_eq!(out.layout_box.padding.left, 10.);
                    }
                } else {
                    assert_eq!(
                        input.assigned.content.width,
                        Some(out.layout_box.content.size.width)
                    );
                    assert_eq!(
                        input.assigned.content.height,
                        Some(out.layout_box.content.size.height)
                    );
                }
                out
            },
            elidex_layout_block::intrinsic::compute_block_intrinsic,
        ),
    );
    assert_eq!(elidex_layout_block::get_style(&dom, children[0]), *item);
    get_lb(&dom, children[0])
}

#[test]
fn mixed_basis_and_auto_fallback_use_the_same_main_reference() {
    use elidex_plugin::{
        css_resolve::resolve_non_negative_dimension, CalcExpr, CssValue, LengthUnit,
    };
    let mixed = resolve_non_negative_dimension(
        &CssValue::Calc(Box::new(CalcExpr::Add(
            Box::new(CalcExpr::Percentage(10.)),
            Box::new(CalcExpr::Length(2., LengthUnit::Px)),
        ))),
        &elidex_plugin::ResolveContext::default(),
    );
    for horizontal in [true, false] {
        for explicit in [true, false] {
            let mut item = ComputedStyle::default();
            if explicit {
                item.flex_basis = mixed.clone().into();
            } else if horizontal {
                item.width = mixed.clone();
            } else {
                item.height = mixed.clone();
            }
            for (basis, expected) in [(Some(100.), Some(12.)), (Some(0.), Some(2.)), (None, None)] {
                assert_eq!(resolve_flex_basis(&item, horizontal, basis, 0.), expected);
            }
            item.box_sizing = elidex_plugin::BoxSizing::BorderBox;
            assert_eq!(
                resolve_flex_basis(&item, horizontal, Some(100.), 4.),
                Some(8.)
            );
            item.flex_basis = elidex_plugin::FlexBasis::Content;
            assert_eq!(resolve_flex_basis(&item, horizontal, Some(100.), 4.), None);
        }
    }
}

fn column(height: Dimension) -> ComputedStyle {
    ComputedStyle {
        flex_direction: FlexDirection::Column,
        width: Dimension::Length(100.),
        height,
        align_items: AlignItems::FlexStart,
        ..flex_container()
    }
}

fn half() -> ComputedStyle {
    ComputedStyle {
        flex_basis: FlexBasis::Percentage(50.),
        flex_shrink: 0.,
        min_height: Dimension::Length(0.),
        max_height: Dimension::Percentage(100.),
        min_width: Dimension::Length(0.),
        ..flex_item(10., 12.)
    }
}

#[test]
fn column_content_height_drives_basis_and_limit() {
    let mut owner = column(Dimension::Length(40.));
    owner.box_sizing = BoxSizing::BorderBox;
    owner.padding.top = Dimension::Length(10.);
    let lb = run(owner, &half());
    assert_eq!(
        (ITEM.get(), lb.content.size.height),
        ((15., 30., 0., 0.), 15.)
    );
}

#[test]
fn zero_and_absent_column_height() {
    for (height, base, limit, probes) in [
        (Dimension::Length(0.), 0., 0., 0),
        (Dimension::Auto, 12., f32::INFINITY, 1),
    ] {
        let lb = run(column(height), &half());
        assert_eq!(
            (ITEM.get(), lb.content.size.height),
            ((base, limit, 0., 0.), base)
        );
        assert_eq!(PROBES.with_borrow(Vec::len), probes);
    }
}

#[test]
fn definite_column_cross_uses_inner_width_without_probe() {
    let item = ComputedStyle {
        width: Dimension::Percentage(50.),
        ..half()
    };
    let lb = run(column(Dimension::Length(40.)), &item);
    assert_eq!(PROBES.with_borrow(Vec::len), 0);
    assert_eq!(lb.content.size.width, 50.);
}

#[test]
fn vertical_column_uses_physical_width() {
    let owner = ComputedStyle {
        writing_mode: WritingMode::VerticalRl,
        width: Dimension::Length(120.),
        ..column(Dimension::Length(80.))
    };
    let item = ComputedStyle {
        max_width: Dimension::Percentage(100.),
        ..half()
    };
    let lb = run(owner, &item);
    assert_eq!(
        (ITEM.get(), lb.content.size.width),
        ((60., 120., 0., 0.), 60.)
    );
}

#[test]
fn probes_keep_content_reference_for_edges() {
    let owner = ComputedStyle {
        width: Dimension::Length(100.),
        ..flex_container()
    };
    let mut item = ComputedStyle {
        flex_basis: FlexBasis::Content,
        min_width: Dimension::Auto,
        margin_left: Dimension::Percentage(5.),
        ..flex_item(40., 10.)
    };
    item.padding.left = Dimension::Percentage(10.);
    let lb = run(owner, &item);
    PROBES.with_borrow(|p| assert_eq!(p, &[1e6, 1.]));
    assert_eq!(
        (ITEM.get().2, ITEM.get().3, lb.padding.left, lb.margin.left),
        (10., 5., 10., 5.)
    );
}

#[test]
fn cross_border_box_deducts_content_relative_padding_once() {
    let mut item = ComputedStyle {
        width: Dimension::Percentage(50.),
        box_sizing: BoxSizing::BorderBox,
        ..half()
    };
    item.padding.left = Dimension::Percentage(10.);
    let lb = run(column(Dimension::Length(40.)), &item);
    assert_eq!(PROBES.with_borrow(Vec::len), 0);
    assert_eq!((lb.content.size.width, lb.padding.left), (40., 10.));
}

#[test]
fn complementary_percentages_fit_one_line() {
    let owner = ComputedStyle {
        flex_wrap: elidex_plugin::FlexWrap::Wrap,
        width: Dimension::Length(101.),
        ..flex_container()
    };
    let items = [15., 85.].map(|pct| ComputedStyle {
        flex_basis: FlexBasis::Percentage(pct),
        flex_shrink: 0.,
        min_width: Dimension::ZERO,
        width: Dimension::Auto,
        ..flex_item(0., 10.)
    });
    let (mut dom, root, _) = make_flex_dom(owner, &items);
    let lb = do_layout_flex(
        &mut dom,
        root,
        101.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        BLOCK_ONLY,
    );
    assert_eq!(lb.content.size.height, 10.);
}

#[test]
fn empty_border_box_with_auto_minimum_shrinks_to_fit() {
    let owner = ComputedStyle {
        width: Dimension::Length(80.),
        ..flex_container()
    };
    let mut item = ComputedStyle {
        box_sizing: BoxSizing::BorderBox,
        min_width: Dimension::Auto,
        flex_shrink: 1.,
        flex_basis: FlexBasis::Auto,
        ..flex_item(100., 10.)
    };
    item.padding.left = Dimension::Length(20.);
    let (mut dom, root, items) = make_flex_dom(owner, &[item]);
    do_layout_flex(
        &mut dom,
        root,
        80.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        BLOCK_ONLY,
    );
    let lb = get_lb(&dom, items[0]);
    assert_eq!(
        (lb.content.size.width, lb.border_box().size.width),
        (60., 80.)
    );
}
