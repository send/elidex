//! A layout pass leaves only the output it made (docs/plans/2026-12-screen-layout-publication.md §4).

use elidex_ecs::{ColumnFlowSlice, EcsDom, Entity, InColumn, InlineFlow};
use elidex_plugin::{
    BoxModel, EdgeSizes, InlineClientRects, LayoutBox, MulticolInfo, PageGeometry, Point, Rect,
    Size,
};
use elidex_render::DisplayItem;
use elidex_script_session::{DomApiHandler, SessionCore};

use super::test_support::{
    base, build_test_content_state, build_test_content_state_with_url, by_id, eval, serve_page,
};
use super::ContentState;
use crate::pipeline::build_paged_pipeline;
use crate::render_constructs_effects::{fixture_css, read};
use crate::{build_pipeline_interactive, re_render, PipelineResult};

const CSS: &str = "body{margin:0} div,p{display:block;margin:0}";

/// The page after its first frame, which the builder makes.
fn page(html: &str) -> PipelineResult {
    build_pipeline_interactive(html, &fixture_css(CSS))
}

fn restyle(p: &mut PipelineResult, id: &str, style: &str) {
    eval(
        p,
        &format!("document.getElementById('{id}').setAttribute('style','{style}')"),
    );
}

/// What a frame shows: the content extent, the boxes of the geometry seam and the display list.
struct Seen {
    extent: Size,
    boxes: Vec<String>,
    painted: String,
}

fn subtree(dom: &EcsDom, root: Entity) -> Vec<Entity> {
    let mut pending = vec![root];
    let mut out = Vec::new();
    while let Some(entity) = pending.pop() {
        out.push(entity);
        pending.extend(dom.composed_children(entity).into_iter().rev());
    }
    out
}

fn seen(p: &PipelineResult) -> Seen {
    let geometry = p.dom.screen_geometry().expect("a completed screen pass");
    let mut boxes = Vec::new();
    for entity in subtree(&p.dom, p.document) {
        let tag = p
            .dom
            .world()
            .get::<&elidex_ecs::TagType>(entity)
            .map_or_else(|_| "#node".to_owned(), |tag| tag.0.clone());
        for f in geometry.box_fragments(entity) {
            let r = f.box_model.border_box();
            boxes.push(format!(
                "{tag}:{:?}:{},{},{}x{}",
                f.fragmentainer, r.origin.x, r.origin.y, r.size.width, r.size.height
            ));
        }
    }
    Seen {
        extent: elidex_layout::screen_content_extent(&p.dom),
        boxes,
        painted: format!("{:?}", p.display_list),
    }
}

fn differences(got: &Seen, want: &Seen) -> Vec<String> {
    let mut out = Vec::new();
    if got.extent != want.extent {
        out.push(format!("extent {:?} != {:?}", got.extent, want.extent));
    }
    if got.boxes != want.boxes {
        out.push(format!("boxes {:?} != {:?}", got.boxes, want.boxes));
    }
    if got.painted != want.painted {
        out.push("display list differs".to_owned());
    }
    out
}

/// `p` shows what `want` shows, and a further frame without a change shows the same.
fn wrong_against(p: &mut PipelineResult, want: &PipelineResult) -> Vec<String> {
    let first = seen(p);
    let mut wrong: Vec<String> = differences(&first, &seen(want))
        .into_iter()
        .map(|d| format!("new page: {d}"))
        .collect();
    re_render(p);
    wrong.extend(
        differences(&seen(p), &first)
            .into_iter()
            .map(|d| format!("again: {d}")),
    );
    wrong
}

/// Restyling `#id` of the page `before` gives the page `after`.
fn restyled_is_a_new_page(before: &str, id: &str, style: &str, after: &str) {
    let mut p = page(before);
    restyle(&mut p, id, style);
    re_render(&mut p);
    assert_eq!(wrong_against(&mut p, &page(after)), Vec::<String>::new());
}

/// The names of the layout output components on `entity`.
fn outputs(dom: &EcsDom, entity: Entity) -> Vec<&'static str> {
    let world = dom.world();
    [
        ("LayoutBox", world.get::<&LayoutBox>(entity).is_ok()),
        (
            "InlineClientRects",
            world.get::<&InlineClientRects>(entity).is_ok(),
        ),
        (
            "InlineBoxPieces",
            world.get::<&elidex_ecs::InlineBoxPieces>(entity).is_ok(),
        ),
        ("InlineFlow", world.get::<&InlineFlow>(entity).is_ok()),
        (
            "ColumnFlowSlice",
            world.get::<&ColumnFlowSlice>(entity).is_ok(),
        ),
        ("InColumn", world.get::<&InColumn>(entity).is_ok()),
        ("MulticolInfo", world.get::<&MulticolInfo>(entity).is_ok()),
    ]
    .into_iter()
    .filter_map(|(name, held)| held.then_some(name))
    .collect()
}

fn line_rects(p: &PipelineResult, id: &str) -> usize {
    p.dom
        .inline_rects(by_id(p, id), None)
        .map_or(0, |rects| rects.len())
}

/// A1: the extent does not keep the box of an element that now has `display: contents`.
#[test]
fn a1_contents_leaves_no_extent() {
    restyled_is_a_new_page(
        "<div id='d' style='height:5000px'></div>",
        "d",
        "height:5000px;display:contents",
        "<div id='d' style='height:5000px;display:contents'></div>",
    );
}

/// A2: a relative parent does not move the old box of a child without a box.
#[test]
fn a2_contents_in_a_relative_parent_does_not_grow() {
    let after = "<div style='position:relative;top:10px'>\
                 <div id='d' style='height:5000px;display:contents'></div></div>";
    restyled_is_a_new_page(
        &after.replace(";display:contents", ""),
        "d",
        "height:5000px;display:contents",
        after,
    );
}

/// D1: an emptied monolithic child does not bound the balanced column height.
#[test]
fn d1_an_emptied_monolithic_child_does_not_bound_the_columns() {
    let columns = |child: &str| {
        format!(
            "<div id='c' style='width:100px;columns:2;column-gap:0;line-height:20px'>{child}\
             <p>b</p></div><div style='height:10px;background:red'></div>"
        )
    };
    let kept =
        columns("<span id='s' style='overflow:hidden'>aaaaa aaaaa aaaaa aaaaa aaaaa aaaaa</span>");
    let empty = columns("<span id='s' style='overflow:hidden'></span>");
    let height = |p: &PipelineResult| {
        p.dom
            .screen_geometry()
            .unwrap()
            .union_border_boxes(by_id(p, "c"))
            .unwrap()
            .size
            .height
    };
    let fixed = columns("<div style='overflow:hidden;height:200px'>x</div>");
    assert_eq!(height(&page(&fixed)), 200., "control");
    let mut p = page(&kept);
    eval(&mut p, "document.getElementById('s').textContent=''");
    re_render(&mut p);
    assert_eq!(wrong_against(&mut p, &page(&empty)), Vec::<String>::new());
}

/// E1: the text of a block that became a flex container is not painted from its old lines.
#[test]
fn e1_a_block_that_becomes_flex_keeps_no_text_flow() {
    let after = "<div style='position:relative;top:10px'>\
                 <div id='d' style='display:flex'>text</div></div>";
    restyled_is_a_new_page(
        &after.replace("display:flex", ""),
        "d",
        "display:flex",
        after,
    );
}

/// F1: a multicol container that is one no longer paints no column rule.
#[test]
fn f1_columns_auto_paints_no_rule() {
    let before = "<div id='c' style='width:200px;columns:2;column-rule:4px solid red'><p>a</p><p>b</p></div>";
    let ruleless = before.replace(";column-rule:4px solid red", "");
    assert!(page(before).display_list.iter().count() > page(&ruleless).display_list.iter().count());
    let style = "width:200px;columns:auto;column-rule:4px solid red";
    restyled_is_a_new_page(
        before,
        "c",
        style,
        &format!("<div id='c' style='{style}'><p>a</p><p>b</p></div>"),
    );
}

const LINES: &str = "<div style='width:50px;line-height:20px'>\
                     <span id='s' style=''>aaaaa aaaaa aaaaa</span></div>";

/// N1: an inline with `display: none` keeps no box and no line rectangles.
#[test]
fn n1_a_hidden_inline_keeps_no_line_rectangles() {
    let mut p = page(LINES);
    assert_eq!(line_rects(&p, "s"), 3, "control");
    restyle(&mut p, "s", "display:none");
    re_render(&mut p);
    assert_eq!(outputs(&p.dom, by_id(&p, "s")), Vec::<&str>::new());
    restyle(&mut p, "s", "");
    re_render(&mut p);
    assert_eq!(wrong_against(&mut p, &page(LINES)), Vec::<String>::new());
}

/// The box and the line rectangles that `#id` holds.
fn box_and_rects(p: &PipelineResult, id: &str) -> (Option<String>, Option<Vec<Rect>>) {
    let entity = by_id(p, id);
    let world = p.dom.world();
    (
        world
            .get::<&LayoutBox>(entity)
            .ok()
            .map(|b| format!("{:?}", *b)),
        p.dom.inline_rects(entity, None),
    )
}

/// N2: an emptied inline has the box and line rectangles of a new page.
#[test]
fn n2_an_emptied_inline_has_the_output_of_a_new_page() {
    let mut p = page(LINES);
    assert_eq!(line_rects(&p, "s"), 3, "control");
    eval(&mut p, "document.getElementById('s').textContent=''");
    re_render(&mut p);
    let empty = page(&LINES.replace("aaaaa aaaaa aaaaa", ""));
    assert_eq!(box_and_rects(&p, "s"), box_and_rects(&empty, "s"));
}

/// N3 (control): an inline that still has content keeps the output of this pass.
#[test]
fn n3_an_inline_with_content_has_the_output_of_a_new_page() {
    let moved = "<div id='x' style='height:20px'></div>\
                 <div style='width:50px;line-height:20px'><span id='s'>aaaaa aaaaa aaaaa</span></div>";
    let lines = "<div id='x' style='width:50px;line-height:20px'>\
                 <span id='s' style=''>aaaaa aaaaa aaaaa</span></div>";
    let columns = "<div id='x' style='width:100px;columns:2;column-gap:0;line-height:20px'>\
                   <span id='s'>aaaaa aaaaa aaaaa aaaaa</span></div>";
    // (name, page, restyled id, its old style, its new style)
    for (name, before, id, old, new) in [
        ("moved", moved, "x", "height:20px", "height:40px"),
        ("one line", lines, "x", "width:50px", "width:400px"),
        ("columns", columns, "x", "width:100px", "width:120px"),
        ("atomic", lines, "s", "", "display:inline-block"),
    ] {
        let start = before.find(&format!("id='{id}' style='")).unwrap();
        let start = start + before[start..].find("style='").unwrap() + "style='".len();
        let end = start + before[start..].find('\'').unwrap();
        let style = if old.is_empty() {
            new.to_owned()
        } else {
            before[start..end].replace(old, new)
        };
        let after = format!("{}{style}{}", &before[..start], &before[end..]);
        let mut p = page(before);
        restyle(&mut p, id, &style);
        re_render(&mut p);
        let new_page = page(&after);
        assert!(
            outputs(&p.dom, by_id(&p, "s")).contains(&"LayoutBox"),
            "{name}"
        );
        assert_eq!(line_rects(&p, "s"), line_rects(&new_page, "s"), "{name}");
        assert_eq!(
            wrong_against(&mut p, &new_page),
            Vec::<String>::new(),
            "{name}"
        );
    }
}

const CENSUS: &str = "<div style='display:flex'><div>f</div></div>\
    <div style='display:grid'><div>g</div></div><table><tr><td>t</td></tr></table>\
    <div style='width:200px;columns:2;column-rule:2px solid red;line-height:20px'>\
    <span>aaaaa aaaaa aaaaa aaaaa aaaaa aaaaa aaaaa aaaaa</span></div>\
    <div>x <span style='display:inline-block'>atomic</span></div>\
    <div style='position:relative;top:5px'><div style='position:absolute;left:3px'>abs</div>rel</div>";

/// S1: a further frame over unchanged inputs shows the same.
#[test]
fn s1_a_further_frame_shows_the_same() {
    for html in [CENSUS, LINES] {
        let mut p = page(html);
        assert_eq!(
            wrong_against(&mut p, &page(html)),
            Vec::<String>::new(),
            "{html}"
        );
    }
}

fn glyphs(p: &PipelineResult) -> Vec<(u32, Point)> {
    p.display_list
        .ungrouped_items()
        .filter_map(|item| match item {
            DisplayItem::Text { glyphs, .. } => Some(glyphs),
            _ => None,
        })
        .flatten()
        .map(|g| (g.glyph_id, g.position))
        .collect()
}

/// `#s`, which has `display: contents` from the start, holds no box in any frame, and the text,
/// the scroll extent and the box of an outer `#o` are those of the page without the element.
fn contents_span_has_no_box(html: &str) {
    let mut p = page(html);
    let unwrapped = html
        .replace("<span id='s' style='display:contents'>", "")
        .replacen("</span>", "", 1);
    let want = page(&unwrapped);
    assert!(!glyphs(&want).is_empty(), "control");
    let outer = |p: &PipelineResult| {
        p.dom
            .find_by_id(p.document, "o")
            .and_then(|o| p.dom.screen_geometry().unwrap().union_border_boxes(o))
    };
    let mut wrong = Vec::new();
    for frame in 1..=2 {
        let held = outputs(&p.dom, by_id(&p, "s"));
        if !held.is_empty() {
            wrong.push(format!("frame {frame}: held {held:?}"));
        }
        if outer(&p) != outer(&want) {
            wrong.push(format!(
                "frame {frame}: outer box {:?} != {:?}",
                outer(&p),
                outer(&want)
            ));
        }
        let extent = |p: &PipelineResult| elidex_layout::screen_content_extent(&p.dom);
        if extent(&p) != extent(&want) {
            wrong.push(format!(
                "frame {frame}: extent {:?} != {:?}",
                extent(&p),
                extent(&want)
            ));
        }
        if glyphs(&p) != glyphs(&want) {
            wrong.push(format!("frame {frame}: text differs"));
        }
        re_render(&mut p);
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// A3 (control): `display: contents` on a span that is a child of a block.
#[test]
fn a3_a_contents_span_in_a_block_has_no_box() {
    contents_span_has_no_box(
        "<div style='width:30px;white-space:nowrap'>\
         <span id='s' style='display:contents'>bbbbbbbbbbbbbbbb</span></div>",
    );
}

/// A3: `display: contents` on a span inside a span with text around it.
#[test]
fn a3_a_nested_contents_span_has_no_box() {
    contents_span_has_no_box(
        "<div style='width:30px;white-space:nowrap'><span id='o'>aa \
         <span id='s' style='display:contents'>bbbbbbbbbbbbbbbb</span> cc</span></div>",
    );
}

/// A3: the text of a `display: contents` element has that element's color.
#[test]
fn a3_the_text_of_a_contents_element_has_its_color() {
    let red = |p: &PipelineResult| {
        p.display_list
            .ungrouped_items()
            .filter_map(|item| match item {
                DisplayItem::Text { glyphs, color, .. } if (color.r, color.g) == (255, 0) => {
                    Some(glyphs.len())
                }
                _ => None,
            })
            .sum::<usize>()
    };
    let p = page(
        "<div><span>aa <span style='display:contents;color:rgb(255,0,0)'>bb</span> cc</span></div>",
    );
    assert_eq!(red(&p), 2);
}

/// The first child `#a` of a relative box with hidden overflow that breaks in a multicol keeps
/// its box, and its line rectangles if it has them without the hidden overflow, and is moved by
/// each column's definitive layout and by no probe: 10px. 5px is right:
/// `#11-relative-offset-applied-once-per-column`. `#z` is the last child.
fn probe_keeps_the_box_of(children: &str) {
    let html = |wrapper: &str| {
        format!(
            "<div style='columns:2;column-gap:0;column-fill:auto;height:100px;width:200px;line-height:20px'>\
             <div style='{wrapper}'>{children}</div></div>"
        )
    };
    let mut p = page(&html("overflow:hidden;position:relative;top:5px"));
    let visible = page(&html("position:relative;top:5px"));
    let unmoved = page(&html("overflow:hidden"));
    let top = |p: &PipelineResult| {
        p.dom
            .screen_geometry()
            .unwrap()
            .union_border_boxes(by_id(p, "a"))
            .map(|rect| rect.origin.y)
    };
    let last = p
        .dom
        .screen_geometry()
        .unwrap()
        .union_border_boxes(by_id(&p, "z"));
    assert!(
        last.is_some_and(|rect| rect.origin.x >= 100.),
        "control: the box around #a breaks, {last:?}"
    );
    for frame in 1..=2 {
        assert!(
            outputs(&p.dom, by_id(&p, "a")).contains(&"LayoutBox"),
            "frame {frame}"
        );
        assert_eq!(
            line_rects(&p, "a") > 0,
            line_rects(&visible, "a") > 0,
            "frame {frame}"
        );
        assert_eq!(
            top(&p).zip(top(&unmoved)).map(|(y, base)| y - base),
            Some(10.),
            "frame {frame}: offset of #a"
        );
        re_render(&mut p);
    }
}

/// CONT: a block as the first child.
#[test]
fn cont_a_probe_leaves_the_box_of_a_placed_block() {
    probe_keeps_the_box_of(
        "<div id='a' style='height:60px'></div><div id='z' style='height:60px'></div>",
    );
}

/// CONT: a span over several lines as the first child.
#[test]
fn cont_a_probe_leaves_the_box_of_a_placed_span() {
    probe_keeps_the_box_of(
        "<span id='a'>aaaaa aaaaa aaaaa aaaaa aaaaa aaaaa</span>\
         <div style='height:60px'></div><div id='z' style='height:60px'></div>",
    );
}

/// `script` takes `#c` out of the flat tree of `html`: the page is then one where the script
/// ran before the first frame, and nothing under `#c` holds layout output.
fn leaves_the_flat_tree(html: &str, script: &str) {
    let mut p = page(html);
    let child = by_id(&p, "c");
    assert!(outputs(&p.dom, child).contains(&"LayoutBox"), "control");
    eval(&mut p, script);
    re_render(&mut p);
    let want = page(&format!("{html}<script>{script}</script>"));
    let held: Vec<_> = subtree(&p.dom, child)
        .into_iter()
        .flat_map(|entity| outputs(&p.dom, entity))
        .collect();
    let mut wrong = wrong_against(&mut p, &want);
    if !held.is_empty() {
        wrong.push(format!("held under #c: {held:?}"));
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// SL: a child of a shadow host that loses its slot.
#[test]
fn sl_a_child_that_loses_its_slot_keeps_no_output() {
    leaves_the_flat_tree(
        "<div id='h'><div id='c' style='height:50px'>x</div></div><div>z</div>\
         <script>document.getElementById('h').attachShadow({mode:'open'})\
         .appendChild(document.createElement('slot'))</script>",
        "document.getElementById('c').setAttribute('slot','none')",
    );
}

/// SL: a subtree whose parent gets a shadow tree without a slot.
#[test]
fn sl_a_subtree_that_leaves_the_flat_tree_keeps_no_output() {
    leaves_the_flat_tree(
        "<div id='h'><div id='c'><p>x</p></div></div><div>z</div>",
        "document.getElementById('h').attachShadow({mode:'open'})",
    );
}

/// BL: the first frame of a baseline flex line is the second, and its texts are where they are
/// when the first item has no `height`.
#[test]
fn bl_a_sized_flex_item_has_its_baseline_in_the_first_frame() {
    let line = |align: &str, height: &str| {
        page(&format!(
            "<div style='display:flex;align-items:{align}'>\
             <div style='width:100px;min-width:0;{height}'>aaa</div>\
             <div style='font-size:40px'>bbb</div></div>"
        ))
    };
    let reference = glyphs(&line("baseline", ""));
    assert_ne!(reference, glyphs(&line("flex-start", "")), "control");
    let mut p = line("baseline", "height:50px");
    let first = seen(&p);
    let text = glyphs(&p);
    re_render(&mut p);
    let mut wrong: Vec<String> = differences(&seen(&p), &first)
        .into_iter()
        .map(|d| format!("second frame: {d}"))
        .collect();
    if text != reference {
        wrong.push(format!(
            "first frame text heights {:?} != {:?}",
            text.iter().map(|g| g.1.y).collect::<Vec<_>>(),
            reference.iter().map(|g| g.1.y).collect::<Vec<_>>()
        ));
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// The bottom caption of a table that breaks between rows is below the last row, in its column.
fn caption_follows_the_last_row(multicol: &str) {
    let mut p = page(&format!(
        "<div style='width:200px;columns:2;column-gap:0;{multicol}'>\
         <table style='border-spacing:0;width:100px'>\
         <caption id='cap' style='caption-side:bottom;height:10px'>c</caption>\
         <tr><td style='height:40px;padding:0'>a</td></tr>\
         <tr><td style='height:40px;padding:0'>b</td></tr>\
         <tr><td style='height:40px;padding:0'>d</td></tr>\
         <tr id='last'><td style='height:40px;padding:0'>e</td></tr></table></div>"
    ));
    let rect = |p: &PipelineResult, id: &str| {
        p.dom
            .screen_geometry()
            .unwrap()
            .union_border_boxes(by_id(p, id))
            .unwrap_or_else(|| panic!("no box for #{id}"))
    };
    let last = rect(&p, "last");
    assert!(last.origin.x >= 100., "control: the table breaks, {last:?}");
    let caption = rect(&p, "cap");
    let first = seen(&p);
    re_render(&mut p);
    let mut wrong = differences(&seen(&p), &first);
    // Border spacing is 0: the caption starts where the last row ends.
    if (caption.origin.x - last.origin.x).abs() > 0.01
        || (caption.origin.y - last.bottom()).abs() > 0.01
    {
        wrong.push(format!("caption {caption:?}, last row {last:?}"));
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// CAP: `column-fill: auto`.
#[test]
fn cap_caption_of_a_broken_table_in_filled_columns() {
    caption_follows_the_last_row("column-fill:auto;height:100px");
}

/// CAP (control): `column-fill: balance`. It fails if the caption stays skipped in a continued
/// table and only a probe's box of it is left, which the pass then removes.
#[test]
fn cap_caption_of_a_broken_table_in_balanced_columns() {
    caption_follows_the_last_row("column-fill:balance;height:100px");
}

/// CAP: the bottom caption of a table over two printed pages is where it is, from the last row's
/// text, when the table is on one page.
#[test]
fn cap_caption_of_a_table_over_two_pages() {
    // The pages of a sheet of this height, and (page, glyph count, position) of each text run.
    let print = |height: f32| {
        let mut p = page(
            "<table style='border-spacing:0'>\
             <caption style='caption-side:bottom'>ccccccc</caption>\
             <tr><td style='height:40px;padding:0'>a</td></tr>\
             <tr><td style='height:40px;padding:0'>b</td></tr>\
             <tr><td style='height:40px;padding:0'>d</td></tr>\
             <tr><td style='height:40px;padding:0'>eeee</td></tr></table>",
        );
        let device = PageGeometry {
            sheet: Size::new(400., height),
            margins: EdgeSizes::uniform(0.),
        };
        let sheets = p.print_sheets();
        let (printed, _) =
            build_paged_pipeline(&mut p.dom, &sheets, &p.font_db, device, p.engine_mode);
        let runs: Vec<(usize, usize, Point)> = printed
            .pages
            .iter()
            .enumerate()
            .flat_map(|(page, list)| {
                list.ungrouped_items().filter_map(move |item| match item {
                    DisplayItem::Text { glyphs, .. } => {
                        Some((page, glyphs.len(), glyphs[0].position))
                    }
                    _ => None,
                })
            })
            .collect();
        (printed.pages.len(), runs)
    };
    // The caption's place from the last row's text, both on the same page.
    let caption_from_last = |runs: &[(usize, usize, Point)]| {
        let last = runs.iter().rfind(|run| run.1 == 4)?;
        let captions: Vec<_> = runs.iter().filter(|run| run.1 == 7).collect();
        match captions[..] {
            [caption] if caption.0 == last.0 => {
                Some((caption.2.x - last.2.x, caption.2.y - last.2.y))
            }
            _ => None,
        }
    };
    let (count, unbroken) = print(600.);
    assert_eq!(count, 1, "control: one page, {unbroken:?}");
    let want = caption_from_last(&unbroken).expect("control: the caption on one page");
    // Every page repeats the rows: #11-table-fragment-source-cursor.
    let (count, broken) = print(130.);
    assert!(count > 1, "control: the table breaks");
    let got = caption_from_last(&broken);
    assert!(
        got.is_some_and(|got| (got.0 - want.0).abs() < 0.01 && (got.1 - want.1).abs() < 0.01),
        "caption from the last row {got:?}, on one page {want:?}: {broken:?}"
    );
}

/// K6: content past the runaway limit of overflow columns has no box.
#[test]
fn k6_content_past_the_overflow_column_limit_has_no_box() {
    let rows = "<div style='height:10px'></div>".repeat(1001);
    let mut p = page(&format!(
        "<div style='width:200px;columns:2;height:10px'>\
         <div id='first' style='height:10px'></div>{rows}\
         <div id='past' style='height:10px;background:red'></div></div>"
    ));
    for frame in 1..=2 {
        assert!(
            outputs(&p.dom, by_id(&p, "first")).contains(&"LayoutBox"),
            "control"
        );
        assert_eq!(
            outputs(&p.dom, by_id(&p, "past")),
            Vec::<&str>::new(),
            "frame {frame}"
        );
        re_render(&mut p);
    }
}

/// K4: print reads and keeps nothing of the screen, and the screen nothing of print.
#[test]
fn k4_print_and_screen_do_not_share_output() {
    let html = "<style>#p{display:none}\
                #m{columns:2;column-rule:4px solid red;width:200px}\
                #c{height:50px;background:blue}\
                @media print{#p{display:block} #s{display:none} #m{columns:auto}\
                #c{display:contents}}</style>\
                <div id='s' style='height:20px'>screen</div>\
                <div id='p' style='height:20px'>print</div>\
                <div id='m'><p>a</p><p>b</p></div><div id='c'><div>inner</div></div>\
                <div style='display:flex'><div>item</div></div>";
    let device = PageGeometry {
        sheet: Size::new(400., 600.),
        margins: EdgeSizes::uniform(0.),
    };
    let mut p = page(html);
    let ruleless = page(&html.replace("column-rule:4px solid red;", ""));
    assert!(
        p.display_list.iter().count() > ruleless.display_list.iter().count(),
        "control: the screen paints the rule"
    );
    let sheets = p.print_sheets();
    let mut unscreened = elidex_html_parser::parse_progressive_str(
        elidex_html_parser::ParseDocumentOptions::PAGE,
        html,
    )
    .dom;
    let (want, _) =
        build_paged_pipeline(&mut unscreened, &sheets, &p.font_db, device, p.engine_mode);
    let (printed, _) = build_paged_pipeline(&mut p.dom, &sheets, &p.font_db, device, p.engine_mode);
    assert!(p.dom.screen_geometry().is_none());
    let mut wrong = Vec::new();
    let (printed, want) = (format!("{:?}", printed.pages), format!("{:?}", want.pages));
    assert!(want.contains("Text"), "control");
    if printed != want {
        wrong.push(format!(
            "printed pages differ ({} and {} bytes of debug text)",
            printed.len(),
            want.len()
        ));
    }
    re_render(&mut p);
    wrong.extend(wrong_against(&mut p, &page(html)));
    assert_eq!(wrong, Vec::<String>::new());
}

const OBSERVED: &str =
    "<div id='w' style=''><div id='t' style='width:40px;height:30px'></div></div>";

/// Observe `#t` of `html` with `observer` and go through the parent's `styles`, each for a
/// number of frames: what was recorded.
fn records(html: &str, observer: &str, styles: &[(&str, usize)]) -> Vec<String> {
    let mut p = page(html);
    eval(&mut p, observer);
    for &(style, frames) in styles {
        restyle(&mut p, "w", style);
        for _ in 0..frames {
            re_render(&mut p);
            p.deliver_layout_observations();
        }
    }
    read(&mut p, "seen").split(',').map(str::to_owned).collect()
}

const SHOW_HIDE_SHOW: [(&str, usize); 3] = [("", 1), ("display:none", 2), ("", 1)];

/// R1: a resize observer reports size zero while the target has no box.
#[test]
fn r1_resize_observer_reports_zero_while_hidden() {
    let got = records(
        OBSERVED,
        "globalThis.seen=[]; new ResizeObserver(es => es.forEach(e => \
         seen.push(e.contentRect.width+'x'+e.contentRect.height))) \
         .observe(document.getElementById('t'))",
        &SHOW_HIDE_SHOW,
    );
    assert_eq!(got, ["40x30", "0x0", "40x30"]);
}

/// R2: an intersection observer reports a hidden target as on a page that never showed it.
#[test]
fn r2_intersection_observer_reports_a_hidden_target_as_never_shown() {
    let observer = "globalThis.seen=[]; new IntersectionObserver(es => es.forEach(e => { \
                    const r = e.boundingClientRect; \
                    seen.push([e.isIntersecting, e.intersectionRatio, r.left, r.top, \
                    r.width, r.height].join(' ')) }), {threshold: [0, 0.5]}) \
                    .observe(document.getElementById('t'))";
    let got = records(OBSERVED, observer, &SHOW_HIDE_SHOW);
    let hidden = OBSERVED.replace("style=''", "style='display:none'");
    let want = records(&hidden, observer, &[("display:none", 1), ("", 1)]);
    assert_eq!(want.len(), 2, "control: {want:?}");
    assert_eq!(got.len(), 3, "{got:?}");
    assert_eq!(got[1..], want[..]);
}

/// R3: a pending lazy iframe under a hidden parent loads in the frame in which it would load
/// if the parent had been hidden from the start.
#[test]
fn r3_a_hidden_lazy_iframe_loads_when_shown() {
    let loads = |style: &str| {
        let url = base();
        let target = url.join("pending").unwrap();
        let (mut state, _browser) = build_test_content_state_with_url(
            &format!(
                "<div id='w' style='{style}'><div style='height:3000px'></div>\
                 <iframe loading='lazy' src='/pending'></iframe></div>\
                 <div style='height:6000px'></div>"
            ),
            url,
        );
        serve_page(&mut state, &target, "<p>x</p>");
        assert!(state.iframes.has_lazy_pending(), "control");
        let mut frames = Vec::new();
        for (style, scroll) in [("display:none", 0), ("display:none", 3000), ("", 3000)] {
            restyle(&mut state.pipeline, "w", style);
            eval(
                &mut state.pipeline,
                &format!("window.scrollTo(0, {scroll})"),
            );
            state.page_changed();
            let requests = state
                .pipeline
                .network_handle
                .drain_recorded_requests()
                .len();
            frames.push((state.iframes.has_lazy_pending(), requests));
        }
        frames
    };
    let never_shown = loads("display:none");
    assert_eq!(never_shown.last(), Some(&(false, 1)), "control");
    assert_eq!(loads(""), never_shown);
}

/// R4: the bounding rectangle of an element in a hidden subtree. This cell exercises
/// the string-valued handler.
#[test]
fn r4_bounding_rect_in_a_hidden_subtree() {
    let rect = |p: &mut PipelineResult| {
        let target = by_id(p, "t");
        let value = elidex_dom_api::GetBoundingClientRect
            .invoke(target, &[], &mut SessionCore::new(), &mut p.dom)
            .unwrap();
        format!("{value:?}")
    };
    let mut p = page(OBSERVED);
    let shown = rect(&mut p);
    restyle(&mut p, "w", "display:none");
    re_render(&mut p);
    let mut hidden = page(&OBSERVED.replace("style=''", "style='display:none'"));
    let want = rect(&mut hidden);
    assert_ne!(shown, want, "control");
    assert_eq!(rect(&mut p), want);
}

/// B2: the subtree of a hidden parent of a loaded iframe holds no layout output.
#[test]
fn b2_a_hidden_iframe_keeps_no_layout_output() {
    let html = "<div id='w' style=''><span>a</span>\
                <iframe id='f' srcdoc='<p>x</p>'></iframe></div><div>z</div>";
    let (mut state, _browser) = build_test_content_state(html, &fixture_css(CSS));
    let (parent, frame) = (by_id(&state.pipeline, "w"), by_id(&state.pipeline, "f"));
    let has_fragment = |state: &ContentState| {
        state
            .pipeline
            .dom
            .screen_geometry()
            .unwrap()
            .principal_fragment(frame)
            .is_some()
    };
    let mut fragments = vec![has_fragment(&state)];
    let mut held = Vec::new();
    restyle(&mut state.pipeline, "w", "display:none");
    for _ in 0..2 {
        state.page_changed();
        fragments.push(has_fragment(&state));
        let dom = &state.pipeline.dom;
        held.extend(
            subtree(dom, parent)
                .into_iter()
                .flat_map(|entity| outputs(dom, entity)),
        );
    }
    restyle(&mut state.pipeline, "w", "");
    state.page_changed();
    fragments.push(has_fragment(&state));
    assert_eq!(fragments, [true, false, false, true]);
    assert_eq!(held, Vec::<&str>::new(), "while hidden");
    let (new_page, _browser) = build_test_content_state(html, &fixture_css(CSS));
    assert_eq!(
        differences(&seen(&state.pipeline), &seen(&new_page.pipeline)),
        Vec::<String>::new()
    );
}

#[test]
fn declarative_reuse_reassigns_slots_and_replaces_layout_output() {
    let mut p=page("<div id=h><template shadowrootmode=open><slot name=a></slot></template>\
        <div id=a slot=a style='height:20px'>old</div><div id=b slot=b style='height:40px'>new</div></div>");
    let a = by_id(&p, "a");
    let b = by_id(&p, "b");
    assert!(p.dom.current_assigned_slot(a, true).is_some());
    assert!(outputs(&p.dom, a).contains(&"LayoutBox"));
    assert!(p.dom.current_assigned_slot(b, true).is_none());
    assert!(!outputs(&p.dom, b).contains(&"LayoutBox"));
    eval(
        &mut p,
        "document.getElementById('h').attachShadow({mode:'open'}).innerHTML='<slot name=b></slot>'",
    );
    re_render(&mut p);
    assert!(p.dom.current_assigned_slot(a, true).is_none());
    assert!(!outputs(&p.dom, a).contains(&"LayoutBox"));
    assert!(p.dom.current_assigned_slot(b, true).is_some());
    assert!(outputs(&p.dom, b).contains(&"LayoutBox"));
}

/// CSSOM View §6, get the bounding box, step 3. A zero-sized font
/// leaves two flat fragments even though their contents occupy two lines.
#[test]
fn a_zero_font_inline_returns_its_first_flat_fragment() {
    // The contents span supplies the text advances without creating a box.
    // The outer span owns both line fragments and supplies their height.
    let mut p = page(
        "<div style='width:50px;line-height:24px'><span id='s' style='font-size:0'>\
         <span style='display:contents;font-size:16px'>aaaa aaaaa</span></span></div>",
    );
    let lines = box_and_rects(&p, "s").1.unwrap();
    let [first, second] = lines.as_slice() else {
        panic!("expected two fragments, got {lines:?}");
    };
    assert!(first.size.height == 0.0 && second.size.height == 0.0);
    assert!(first.size.width > 0.0 && first.size.width < second.size.width);
    assert!(first.origin.y < second.origin.y);
    assert_eq!(
        read(
            &mut p,
            "(() => { const r = document.getElementById('s').getBoundingClientRect();\
             return [r.x, r.y, r.width, r.height].join(','); })()",
        ),
        format!(
            "{},{},{},0",
            f64::from(first.origin.x),
            f64::from(first.origin.y),
            f64::from(first.size.width)
        )
    );
}
