//! A clip does not cut a box whose containing block is further out (§4.6 of the plan). The pages
//! are derived. `painted` checks in each that all is closed at the end.

use super::*;

const SMALL: &str = "width:20px;height:20px";
/// A stacking context that clips but contains no absolute box.
const INNER: &str = "width:40px;height:40px;overflow:hidden;opacity:0.5";
/// The same for the container `M`.
const OUTER: &str = "width:100px;height:100px;overflow:hidden;opacity:0.5";

/// `X` with this position, 20px wide and high, then `N`, which stays under all clips.
fn box_and_next(css: &str) -> Tree {
    let next = div("N", "position:relative;height:10px", Tree::new());
    [div("X", &format!("{SMALL};{css}"), Tree::new()), next].concat()
}

#[test]
fn an_absolute_box_leaves_the_clips_inside_its_containing_block() {
    let mut pages = Differences::default();
    let absolute = || box_and_next("position:absolute;left:60px;top:5px");
    let inner = || div("I", INNER, absolute());
    let want = ["no clip: X 60,5 20x20;", "in 0,0 40x40: N 0,0 40x10;"];
    pages.page("no containing box", INNER, absolute(), &want);

    let content = div("R", "position:relative;height:80px", inner());
    let want = [
        "in 0,0 100x100: R 0,0 100x80; I 0,0 40x40; X 60,5 20x20;",
        "in 0,0 40x40: N 0,0 40x10;",
    ];
    pages.page("between two clips", OUTER, content, &want);

    let css = "width:80px;height:80px;overflow:hidden;transform:translateX(30px)";
    let want = [
        "in 0,0 100x100: T 30,0 80x80;",
        "in 30,0 70x80: I 30,0 40x40; X 90,5 20x20;",
        "in 30,0 40x40: N 30,0 40x10;",
    ];
    pages.page("in a transformed box", OUTER, div("T", css, inner()), &want);

    let css = format!("{OUTER};position:relative");
    let want = [
        "in 0,0 100x100: I 0,0 40x40; X 60,5 20x20;",
        "in 0,0 40x40: N 0,0 40x10;",
    ];
    pages.page("the outer clip contains it", &css, inner(), &want);
    pages.done();
}

/// `X` is slotted into the box that clips. If that box is positioned, it contains `X`; if not,
/// `H` does.
#[test]
fn a_slotted_box_leaves_the_shadow_clip_unless_it_contains_the_box() {
    let mut pages = Differences::default();
    for more in ["", ";position:relative"] {
        let css = format!("{INNER}{more}");
        let shadow = div("I", &css, node("slot", "slot", "", Tree::new()));
        let content = [
            node("#shadow", "", "", shadow),
            box_and_next("position:absolute;left:60px;top:5px"),
        ];
        let css = "position:relative;z-index:0;height:80px";
        let host = div("H", css, content.concat());
        let want = if more.is_empty() {
            [
                "in 0,0 100x100: H 0,0 100x80; I 0,0 40x40; X 60,5 20x20;",
                "in 0,0 40x40: N 0,0 40x10;",
            ]
        } else {
            [
                "in 0,0 100x100: H 0,0 100x80; I 0,0 40x40;",
                "in 0,0 40x40: X 60,5 20x20; N 0,0 40x10;",
            ]
        };
        pages.page(&format!("slotted{more}"), OUTER, host, &want);
    }
    pages.done();
}

#[test]
fn a_clip_cuts_the_boxes_that_it_contains() {
    let mut pages = Differences::default();
    let far = "position:absolute;left:200px;top:5px";
    let css = format!("{OUTER};position:relative");
    let want = "in 0,0 100x100: X 200,5 20x20; N 0,0 100x10;";
    pages.page("positioned", &css, box_and_next(far), &[want]);
    let css = "width:80px;height:80px;overflow:hidden;transform:translateX(10px)";
    let want = [
        "in 0,0 100x100: T 10,0 80x80;",
        "in 10,0 80x80: X 210,5 20x20; N 10,0 80x10;",
    ];
    for position in ["absolute", "fixed"] {
        let far = format!("position:{position};left:200px;top:5px");
        let content = div("T", css, box_and_next(&far));
        let page = format!("transformed, {position}");
        pages.page(&page, OUTER, content, &want);
    }
    pages.done();
}

/// The page is scrolled by 3px. The clips move with it, a fixed box and what is in it do not.
#[test]
fn a_fixed_box_leaves_the_clips_of_a_scrolled_page() {
    let mut pages = Differences::default();
    let mut check = |page: &str, content: Tree, want: &[&str]| {
        let laid_out = Page::laid_out(OUTER, content);
        let scroll = elidex_plugin::Vector::new(0.0, 3.0);
        let list = build_display_list_with_scroll(&laid_out.dom, &laid_out.fonts, true, scroll);
        pages.check(page, &report(&laid_out.painted(&list)), want);
    };
    let fixed = || box_and_next("position:fixed;left:200px;top:5px");
    let want = ["no clip: X 200,5 20x20;", "in 0,-3 100x100: N 0,-3 100x10;"];
    check("scrolled", fixed(), &want);

    let css = "position:fixed;left:0;top:50px;width:100px;height:40px;overflow:hidden";
    let after = div("A", "position:relative;height:10px", Tree::new());
    let content = [div("F", css, fixed()), after].concat();
    let want = [
        "no clip: F 0,50 100x40; X 200,5 20x20;",
        "in 0,50 100x40: N 0,50 100x10;",
        "in 0,-3 100x100: A 0,-3 100x10;",
    ];
    check("a fixed box in a fixed box", content, &want);
    pages.done();
}

#[test]
fn nested_opacity_escapes_only_the_inner_clip() {
    let content = div(
        "A",
        "opacity:.5",
        div(
            "B",
            "opacity:.25",
            box_and_next("position:absolute;left:60px;top:5px"),
        ),
    );
    let page = Page::laid_out(
        "position:relative;width:100px;height:100px;overflow:hidden",
        div("I", "width:40px;height:40px;overflow:hidden", content),
    );
    let list = build_display_list(&page.dom, &page.fonts);
    let painted = page.painted(&list);
    let clip = |name: &str| {
        painted
            .iter()
            .find(|p| p.what == name)
            .unwrap()
            .clip
            .unwrap()
    };
    assert_eq!(clip("X").size.width, 100.);
    assert_eq!(clip("N").size.width, 40.);
    assert_eq!(
        list.iter()
            .filter(
                |item| matches!(item, DisplayItem::PushClip { rect, .. } if rect.size.width == 100.)
            )
            .count(),
        1
    );
    assert!(list.grouped_items().any(
        |(item, groups)| matches!(item, DisplayItem::SolidRect { rect, .. } if rect.origin.x == 60.)
            && groups == [0.5, 0.25]
    ));
}

#[test]
fn clipped_single_opacity_in_a_broken_group() {
    use elidex_layout_block::column_effects::fragments_to_paint;

    // Normal block overflow stays at the bottom of the first column.
    // A horizontal overhang reaches the second column but is still clipped.
    // An absolute child of the broken containing block uses its last fragment.
    for (css, origin, clipped_child) in [
        ("width:20px;height:20px", Point::new(0., 100.), true),
        (
            "width:20px;height:20px;margin-left:200px;margin-top:-20px",
            Point::new(200., 80.),
            true,
        ),
        (
            "position:absolute;left:0;top:0;width:20px;height:20px",
            Point::new(200., 0.),
            false,
        ),
    ] {
        let inner = div(
            "S",
            "height:20px;opacity:.25",
            [
                div("D", "height:20px", Tree::new()),
                div("X", css, Tree::new()),
            ]
            .concat(),
        );
        let clipped = div(
            "I",
            "overflow:hidden",
            [blocks(4), inner, blocks(5)].concat(),
        );
        let page = Page::laid_out(
            &filled(2),
            div("C", "opacity:.5;position:relative", clipped),
        );
        let list = build_display_list(&page.dom, &page.fonts);
        let painted = page.painted(&list);
        let fragments = |name| fragments_to_paint(&page.dom, page.named(name)).len();
        assert_eq!((fragments("C"), fragments("I"), fragments("S")), (2, 2, 0));
        let child = painted.iter().find(|p| p.what == "X").unwrap();
        assert_eq!(child.rect.origin, origin, "{css}");
        assert_eq!(child.clip.is_some(), clipped_child, "{css}");
        let mut names = Vec::new();
        for (item, groups) in list.grouped_items() {
            if let DisplayItem::SolidRect { color, .. } = item {
                let name = page.nodes[usize::from(color.r) * 256 + usize::from(color.g)]
                    .0
                    .as_str();
                names.push(name);
                if matches!(name, "S" | "D" | "X") {
                    assert_eq!(groups, [0.5, 0.25], "{css}: {name}");
                } else {
                    assert_eq!(groups, [0.5], "{css}: {name}");
                }
            }
        }
        assert_eq!(
            names,
            ["C", "I", "b", "b", "b", "b", "S", "D", "X", "C", "I", "b", "b", "b", "b", "b"]
        );
    }
}
