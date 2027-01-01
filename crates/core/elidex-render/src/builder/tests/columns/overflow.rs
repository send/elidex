//! `overflow` cuts what a box contains (CSS 2 §11.1.1, CSS Overflow 3 §3.1), and what is cut
//! away is not hit: then the box behind it is. Each page has the points of its rule, and hit
//! testing is compared with the visible part of what is painted.

use super::*;

const WIDE: &str = "width:100px;height:100px";
/// Not positioned.
const CLIP: &str = "width:40px;height:40px;overflow:hidden";
const AWAY: &str = "left:60px;top:5px;width:20px;height:20px";

fn x(css: &str) -> Tree {
    div("X", css, Tree::new())
}

fn relative(more: &str) -> Tree {
    x(&format!("position:relative;{WIDE};{more}"))
}

/// `content` in `U`, which contains absolute boxes and is behind everything.
fn check(what: &str, content: Tree, points: &[(f32, f32, &str)]) -> Page {
    let under = "position:relative;width:200px;height:200px";
    check_in(what, "", div("U", under, content), points)
}

fn check_in(what: &str, css: &str, content: Tree, points: &[(f32, f32, &str)]) -> Page {
    let page = Page::laid_out(css, content);
    let got: Vec<_> = points
        .iter()
        .map(|&(x, y, _)| (x, y, page.hit(x, y)))
        .collect();
    assert_eq!(got, points, "{what}");
    let wrong = page.wrong_hits(&page.paint());
    assert!(wrong.is_empty(), "{what}: {wrong:#?}");
    page
}

fn clip_of(page: &Page, name: &str) -> Option<Rect> {
    let painted = page.paint();
    painted.iter().find(|item| item.what == name).unwrap().clip
}

#[test]
fn a_relative_box_is_cut_by_a_box_that_is_not_positioned() {
    for z in ["", "z-index:0", "z-index:1"] {
        let content = div("C", CLIP, relative(z));
        let points = [(20., 20., "X"), (60., 20., "U"), (20., 60., "U")];
        let page = check(z, content, &points);
        let clip = Some(Rect::new(0., 0., 40., 40.));
        assert_eq!(clip_of(&page, "X"), clip, "{z}");
    }
    let content = div("C", CLIP, relative("z-index:-1"));
    let page = check("negative", content, &[(60., 20., "U")]);
    assert_eq!(clip_of(&page, "X"), Some(Rect::new(0., 0., 40., 40.)));

    let outer = "width:60px;height:30px;overflow:hidden";
    let content = div("D", outer, div("C", CLIP, relative("")));
    let points = [(20., 20., "X"), (20., 35., "U"), (50., 20., "D")];
    check("nested", content, &points);
}

#[test]
fn a_box_is_cut_only_by_boxes_that_contain_it() {
    let far = |position: &str| x(&format!("position:{position};{AWAY}"));
    let content = || div("C", CLIP, far("absolute"));
    check("around the clip", content(), &[(65., 10., "X")]);
    let content = |more: &str, position: &str| div("C", &format!("{CLIP};{more}"), far(position));
    for (more, position, hit) in [
        ("position:relative", "absolute", "U"),
        ("position:relative", "fixed", "X"),
        ("", "fixed", "X"),
        ("transform:translateX(0)", "fixed", "U"),
    ] {
        let what = format!("{more} {position}");
        check(&what, content(more, position), &[(65., 10., hit)]);
    }
    // The inner box does not contain it, the outer one does.
    let outer = "position:relative;width:70px;height:70px;overflow:hidden";
    let content = div("D", outer, div("C", CLIP, far("absolute")));
    check(
        "between two clips",
        content,
        &[(65., 10., "X"), (75., 10., "U")],
    );
}

#[test]
fn an_opacity_group_does_not_change_what_is_cut() {
    let points = [(20., 20., "X"), (60., 20., "U")];
    let content = div("C", CLIP, div("A", "opacity:.5", relative("")));
    check("inside", content, &points);
    let content = div("A", "opacity:.5;width:40px", div("C", CLIP, relative("")));
    check("around", content, &points);
}

#[test]
fn a_slotted_box_is_cut_by_the_box_around_its_slot() {
    let host = |more: &str, child: Tree| {
        let css = format!("{CLIP};{more}");
        let shadow = div("C", &css, node("slot", "slot", "", Tree::new()));
        div(
            "H",
            "width:40px",
            [node("#shadow", "", "", shadow), child].concat(),
        )
    };
    let points = [(20., 20., "X"), (60., 20., "U")];
    check("relative", host("", relative("")), &points);
    let far = || x(&format!("position:absolute;{AWAY}"));
    check("absolute", host("", far()), &[(65., 10., "X")]);
    let content = host("position:relative", far());
    check("absolute in the clip", content, &[(65., 10., "U")]);
}

#[test]
fn a_clip_turns_and_moves_with_its_box() {
    let css = format!("{CLIP};transform:translateX(10px)");
    let points = [(5., 20., "U"), (45., 20., "X"), (55., 20., "U")];
    check("own", div("C", &css, relative("")), &points);
    let content = div(
        "T",
        "transform:translateX(10px)",
        div("C", CLIP, relative("")),
    );
    let points = [(5., 20., "U"), (45., 20., "X"), (55., 20., "T")];
    check("around", content, &points);
}

/// The axis that is not cut goes on (CSS Overflow 3 §3.1: `clip` leaves the other `visible`).
#[test]
fn each_axis_is_cut_by_itself() {
    let size = "width:40px;height:40px";
    for (css, right, below) in [
        ("overflow-x:clip", "U", "X"),
        ("overflow-y:clip", "X", "U"),
        ("overflow:clip", "U", "U"),
    ] {
        let content = div("C", &format!("{size};{css}"), relative(""));
        let points = [(20., 20., "X"), (60., 20., right), (20., 60., below)];
        check(css, content, &points);
    }
}

/// `overflow` does not apply to rows and row groups.
#[test]
fn a_row_does_not_cut() {
    for css in ["overflow:hidden", ""] {
        let far = x("position:relative;left:60px;width:20px;height:20px");
        let cell = div("K", "display:table-cell;width:40px;height:40px", far);
        let row = div("R", &format!("display:table-row;{css}"), cell);
        let group = div("G", &format!("display:table-row-group;{css}"), row);
        let content = div("T", "display:table;width:40px", group);
        check(css, content, &[(65., 10., "X"), (90., 10., "U")]);
    }
}

/// `P` is 140px high in columns of 100px: each fragment cuts the content in its column.
#[test]
fn a_broken_box_cuts_in_each_fragment() {
    let content = || {
        let positioned = div(
            "Y",
            "position:relative;width:100px;height:20px",
            Tree::new(),
        );
        [repeated(6, "width:100px;height:20px"), positioned].concat()
    };
    let points = [
        (20., 20., "b"),
        (70., 20., "-"),
        (220., 10., "b"),
        (270., 10., "-"),
        (220., 30., "Y"),
        (270., 30., "-"),
    ];
    let css = "width:50px;height:140px;overflow:hidden";
    check_in("broken", &filled(2), div("P", css, content()), &points);
    let edges = "width:50px;overflow:hidden;border:6px solid;padding:4px";
    for more in [
        "",
        "box-decoration-break:clone",
        "transform:translateX(9px)",
    ] {
        let css = format!("{edges};{more}");
        check_in(more, &filled(2), div("P", &css, content()), &[]);
    }
    // An absolute box that the broken box does not contain is not cut.
    let far = x("position:absolute;left:300px;top:5px;width:20px;height:20px");
    let content = div("P", css, [content(), far].concat());
    let css = format!("{};position:relative", filled(2));
    check_in("absolute", &css, content, &[(305., 10., "X")]);
}

/// A block in an inline box can be in another column than the inline box begins in.
#[test]
fn an_open_box_does_not_keep_the_clip_of_its_column() {
    let atomics = |count: usize| {
        let one = [atomic("A", "", Tree::new()), text("\n")].concat();
        vec![one; count].concat()
    };
    let content = div("P", "width:50px;overflow:hidden", span("S", "", atomics(7)));
    let points = [(10., 10., "A"), (210., 10., "A"), (210., 90., "-")];
    check_in("open", &filled(2), content, &points);
}

/// `display: contents` has no box that `position` could take out of the clip.
#[test]
fn a_node_without_a_box_does_not_leave_a_clip() {
    for position in ["fixed", "absolute"] {
        let css = format!("display:contents;position:{position}");
        let content = div("C", CLIP, div("N", &css, relative("")));
        check(position, content, &[(20., 20., "X"), (60., 20., "U")]);
    }
}

/// `overflow` does not apply to inline boxes.
#[test]
fn an_inline_box_does_not_cut() {
    let away = "display:inline-block;width:20px;height:20px;transform:translateX(80px)";
    let content = span("S", "overflow:hidden", x(away));
    let page = check("inline", content, &[(90., 10., "X")]);
    assert_eq!(clip_of(&page, "X"), None);
}

/// The axis that is not cut has no end near the box.
#[test]
fn an_axis_that_is_not_cut_goes_far() {
    let css = "overflow-x:clip;height:10px;transform:translateY(-1100000px)";
    let far = x("position:relative;top:1100000px;width:20px;height:20px");
    check("far", div("C", css, far), &[(10., 15., "X")]);
}

/// Nothing is drawn with a matrix that has no inverse, and so nothing is hit.
#[test]
fn a_box_scaled_to_nothing_is_not_hit() {
    for css in ["transform:scale(0)", "transform:scale(0);overflow:hidden"] {
        let content = div("C", css, relative(""));
        let points = [(20., 20., "U"), (50., 50., "U"), (0.5, 0.5, "U")];
        check(css, content, &points);
    }
}

/// A transform that moves nothing contains fixed boxes too (CSS Transforms 1 §2): they scroll.
#[test]
fn a_fixed_box_scrolls_in_a_transform_that_moves_nothing() {
    let fixed = x("position:fixed;top:60px;width:20px;height:20px");
    let content = div("C", "height:200px;transform:translateX(0)", fixed);
    let page = Page::laid_out("", content);
    let list = build_display_list_with_scroll(
        &page.dom,
        &elidex_text::FontDatabase::new(),
        true,
        elidex_plugin::Vector::new(0.0, 30.0),
    );
    let pops = list
        .0
        .iter()
        .filter(|item| matches!(item, DisplayItem::PopScrollOffset));
    assert_eq!(
        pops.count(),
        1,
        "only the end of the page closes the offset"
    );
}

/// The clip of a fixed box stays with it when the page is scrolled.
#[test]
fn a_fixed_clip_does_not_scroll() {
    use elidex_layout::{hit_test_with_scroll, HitTestQuery};
    let fixed = format!("position:fixed;left:0;top:50px;{CLIP}");
    let content = [div("F", &fixed, relative("")), div("C", CLIP, relative(""))];
    let page = Page::laid_out("", content.concat());
    let hit = |y| {
        let (point, scroll) = (Point::new(20.0, y), elidex_plugin::Vector::new(0.0, 10.0));
        hit_test_with_scroll(&page.dom, &HitTestQuery { point, scroll })
            .map(|hit| hit.target.entity())
    };
    let in_fixed = page.nodes.iter().position(|node| node.0 == "X").unwrap();
    let fixed = Some(page.nodes[in_fixed].1);
    assert_eq!([51.0, 89.0].map(hit), [fixed; 2]);
    let last = page.nodes.iter().rfind(|node| node.0 == "X").unwrap().1;
    assert_eq!(hit(29.0), Some(last));
    assert_ne!(hit(31.0), Some(last));
    assert_ne!(hit(91.0), fixed);
}

/// CSS Multi-column Layout 1 §4: the rules travel with the columns.
#[test]
fn column_rules_move_with_the_scrolled_columns() {
    let mut page = Page::laid_out(
        "width:220px;height:50px;column-count:2;column-gap:20px;column-fill:auto;column-rule:2px solid red;overflow:auto",
        repeated(3, "height:50px"),
    );
    let port = page.named("M");
    for (offset, center) in [(0., 110.), (40., 70.)] {
        if offset > 0. {
            assert!(elidex_ecs::scroll_to(
                &mut page.dom,
                port,
                elidex_plugin::Vector::new(offset, 0.)
            ));
        }
        let painted = page.paint();
        let rule = painted.iter().find(|p| p.what == "border").unwrap();
        assert_eq!(rule.rect.origin.x + rule.rect.size.width / 2., center);
        if offset > 0. {
            assert_eq!(rule.clip, Some(Rect::new(0., 0., 220., 50.)));
        }
    }
}

#[test]
fn scaled_content_moves_inside_a_stationary_clip_and_loses_its_offset_on_relayout() {
    let mut page = Page::new(&div(
        "wrap",
        "transform:scale(2);transform-origin:0 0",
        div(
            "port",
            "overflow:auto;width:100px;height:100px",
            div("red", "background:red;height:300px", Tree::new()),
        ),
    ));
    page.lay_out();
    let port = page.named("port");
    let child = |page: &Page| {
        page.paint()
            .into_iter()
            .find(|p| p.what == "border")
            .unwrap()
    };
    assert_eq!(child(&page).rect.origin.y, 0.);
    assert!(elidex_ecs::scroll_to(
        &mut page.dom,
        port,
        elidex_plugin::Vector::new(0., 50.)
    ));
    let moved = child(&page);
    assert_eq!(moved.rect.origin.y, -100.);
    assert_eq!(moved.clip, Some(Rect::new(0., 0., 200., 200.)));
    page.restyle("port", "overflow:visible;width:100px;height:100px");
    page.lay_out();
    let list = build_display_list(&page.dom, &page.fonts);
    assert!(!list.iter().any(
        |item| matches!(item, DisplayItem::PushScrollOffset { owner: Some(id), .. } if *id == port)
    ));
    assert_eq!(child(&page).rect.origin.y, 0.);
    assert!(child(&page).clip.is_none());
}
