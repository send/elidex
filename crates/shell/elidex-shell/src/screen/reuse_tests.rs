//! What a reuse of the published pass refuses, and what the comparison check sees.
use super::check::{check_off, compare, observe, Seen, SCREEN_PASSES};
use super::*;
use crate::pipeline::build_paged_pipeline;
use crate::{build_pipeline_interactive, re_render};
use elidex_ecs::PseudoElementMarker;
use elidex_plugin::{EdgeSizes, PageGeometry, Size};

pub(super) fn eval(p: &mut PipelineResult, source: &str) {
    let result = p.eval_script(source);
    assert!(result.error.is_none(), "{source}: {:?}", result.error);
}

pub(super) const READ: &str = "void getComputedStyle(document.getElementById('x')).width";

fn read(p: &mut PipelineResult) {
    eval(p, READ);
}

pub(super) fn x(p: &PipelineResult) -> Entity {
    p.dom.find_by_id(p.document, "x").unwrap()
}

fn generated_page(html: &str) -> PipelineResult {
    build_pipeline_interactive(html, "#x::before{content:'a'}")
}

/// The generated nodes in the world, and whether each has a parent.
pub(super) fn generated(dom: &EcsDom) -> Vec<bool> {
    let mut query = dom.world().query::<(Entity, &PseudoElementMarker)>();
    let mut nodes: Vec<_> = query
        .iter()
        .map(|(e, _)| dom.get_parent(e).is_some())
        .collect();
    nodes.sort_unstable();
    nodes
}

/// G1, the read: script removes a generated node, which no authored revision counts.
#[test]
fn a_read_makes_a_removed_generated_node_again() {
    let _off = check_off();
    let mut p = generated_page("<div id=x></div>");
    re_render(&mut p);
    let screen = Screen::from(&p);
    assert!(screen.current(&p.dom, FrameDuties::Done));
    assert_eq!(generated(&p.dom), [true], "control");
    let authored = p.dom.authored_revision();
    eval(&mut p, "document.getElementById('x').replaceChildren()");
    assert_eq!(generated(&p.dom), [false], "control: removed");
    assert_eq!(p.dom.authored_revision(), authored);
    let reusable = screen.current(&p.dom, FrameDuties::Open);
    let passes = SCREEN_PASSES.get();
    read(&mut p);
    assert!(
        p.dom.get_first_child(x(&p)).is_some_and(|c| p
            .dom
            .world()
            .get::<&PseudoElementMarker>(c)
            .is_ok()),
        "the element has its generated node again"
    );
    assert_eq!(SCREEN_PASSES.get(), passes + 1);
    assert!(!reusable);
}

/// G1c, the read: a generated node that script has detached stays in the world, and
/// the check does not observe it.
#[test]
fn the_check_leaves_detached_generated_nodes_out() {
    let mut p = generated_page("<div id=x></div>");
    read(&mut p);
    eval(&mut p, "document.getElementById('x').replaceChildren()");
    re_render(&mut p);
    assert_eq!(
        generated(&p.dom),
        [false, true],
        "control: one detached, one new"
    );
    let passes = SCREEN_PASSES.get();
    read(&mut p);
    assert_eq!(SCREEN_PASSES.get(), passes);
}

/// K1: a difference in any one part of an observation is a difference.
#[test]
fn compare_sees_each_part_of_an_observation() {
    let mut p = build_pipeline_interactive("<div id=x>ok</div>", "");
    re_render(&mut p);
    let target = x(&p);
    let seen = Seen {
        observation: observe(&mut p.dom, p.document, Some(target)).unwrap(),
        list: None,
    };
    assert_eq!(compare(&seen, &seen.clone()), None, "control");
    let differs = |part: &str, edit: &dyn Fn(&mut check::Observation)| {
        let mut other = seen.clone();
        edit(&mut other.observation);
        let difference = compare(&seen, &other);
        assert!(
            difference.as_ref().is_some_and(|d| d.contains(part)),
            "{part}: {difference:?}"
        );
    };
    let index = seen
        .observation
        .nodes
        .iter()
        .position(|n| !n.fragments.is_empty())
        .expect("control: a node with a box");
    differs("style", &|o| o.nodes[index].style.font_size += 1.);
    differs("fragments", &|o| o.nodes[index].fragments.clear());
    differs("rectangles", &|o| o.nodes[index].rects = Some(Vec::new()));
    differs("text", &|o| o.nodes[index].text = Some("other".into()));
    differs("rendered text", &|o| o.text = None);
    differs("viewport overflow", &|o| {
        o.overflow.overflow_x = elidex_plugin::Overflow::Hidden;
    });
    differs("content extent", &|o| o.extent.width += 1.);
    differs("screen viewport", &|o| o.viewport = None);
    differs("node count", &|o| {
        o.nodes.pop();
    });
}

/// K2: so is one item of the display list.
#[test]
fn compare_sees_the_display_list() {
    let page = |color: &str| {
        build_pipeline_interactive(
            "<div id=x>ok</div>",
            &format!("#x{{height:10px;background:{color}}}"),
        )
    };
    let mut p = page("red");
    re_render(&mut p);
    let target = x(&p);
    let observation = observe(&mut p.dom, p.document, Some(target)).unwrap();
    let seen = |list: &PipelineResult| Seen {
        observation: observation.clone(),
        list: Some(format!("{:?}", list.display_list)),
    };
    assert_eq!(compare(&seen(&p), &seen(&page("red"))), None, "control");
    let difference = compare(&seen(&p), &seen(&page("blue")));
    assert!(
        difference
            .as_ref()
            .is_some_and(|d| d.starts_with("display list")),
        "{difference:?}"
    );
}

/// K3: a checked read hit leaves the duties done, counts no pass and moves no range.
#[test]
fn a_checked_read_hit_disturbs_nothing() {
    let mut p = generated_page("<div id=x>ok</div>");
    re_render(&mut p);
    let screen = Screen::from(&p);
    assert!(screen.current(&p.dom, FrameDuties::Done));
    let generation = p.dom.published_screen_generation();
    let passes = SCREEN_PASSES.get();
    eval(
        &mut p,
        r"
        var x = document.getElementById('x');
        var r = document.createRange();
        r.setStart(x, 1);
        r.setEnd(x, 1);
        void getComputedStyle(x).width;
        if (r.startOffset !== 1 || r.endOffset !== 1) throw Error('range at ' + r.startOffset);
    ",
    );
    assert_ne!(
        p.dom.published_screen_generation(),
        generation,
        "control: the check ran a pass"
    );
    assert_eq!(SCREEN_PASSES.get(), passes);
    assert!(screen.current(&p.dom, FrameDuties::Done));
}

/// P1, up to the frame: print styles are not the screen's, even where the first page
/// has no area and layout writes nothing.
#[test]
fn print_styles_retract_the_published_pass() {
    let mut p = build_pipeline_interactive(
        "<div id=x>ok</div>",
        "@media print{#x{color:red;width:10px}}",
    );
    re_render(&mut p);
    let screen = Screen::from(&p);
    assert!(screen.current(&p.dom, FrameDuties::Done));
    let counters = (p.dom.authored_revision(), p.dom.generated_revision());
    let sheets = p.print_sheets();
    let device = PageGeometry {
        sheet: Size::new(400., 600.),
        margins: EdgeSizes::uniform(400.),
    };
    let _ = build_paged_pipeline(&mut p.dom, &sheets, &p.font_db, device, p.engine_mode);
    assert!(
        p.dom.screen_geometry().is_some(),
        "control: no geometry writer ran"
    );
    assert_eq!(
        (p.dom.authored_revision(), p.dom.generated_revision()),
        counters
    );
    assert!(!screen.current(&p.dom, FrameDuties::Done));
    assert!(!screen.current(&p.dom, FrameDuties::Open));
}

mod background_urls;

#[test]
fn rule_width_tracks_screen_print_and_screen_at_fixed_size() {
    let mut p = build_pipeline_interactive(
        "<div id=x><div></div><div></div></div>",
        "#x{width:80px;height:20px;columns:2;column-fill:auto;column-gap:8px;column-rule:solid .5px red}
         #x div{height:20px}
         @media print and (resolution:2dppx){html{--paper:350px}}
         @page{size:var(--paper, 300px)}",
    );
    let painted = |p: &PipelineResult| {
        p.display_list
            .ungrouped_items()
            .find_map(|item| match item {
                elidex_render::DisplayItem::SolidRect { rect, color }
                    if *color == elidex_plugin::CssColor::RED =>
                {
                    Some(rect.size.width)
                }
                _ => None,
            })
    };
    let id = x(&p);
    let width = |p: &PipelineResult| {
        p.dom
            .world()
            .get::<&elidex_plugin::ComputedStyle>(id)
            .unwrap()
            .column_rule_width
    };
    re_render(&mut p);
    assert_eq!(width(&p), 1.);
    assert_eq!(painted(&p), Some(1.));
    p.device_facts.dppx = 2.;
    assert!(!Screen::from(&p).current(&p.dom, FrameDuties::Done));
    re_render(&mut p);
    assert_eq!(width(&p), 0.5);
    assert_eq!(painted(&p), Some(0.5));
    let sheets = p.print_sheets();
    let device = PageGeometry {
        sheet: Size::new(400., 600.),
        margins: EdgeSizes::uniform(10.),
    };
    for (scale, expected, paper) in [(2., 0.5, 350.), (1.5, 1. / 1.5, 300.)] {
        let (_, pages) = crate::pipeline::build_paged_pipeline_at_scale(
            &mut p.dom,
            &sheets,
            &p.font_db,
            device,
            p.engine_mode,
            scale,
        );
        assert_eq!(width(&p), expected);
        assert_eq!(pages.select(1, false).geometry.sheet.width, paper);
    }
    re_render(&mut p);
    assert_eq!(width(&p), 0.5);
    assert_eq!(painted(&p), Some(0.5));
}

#[test]
fn rule_width_viewport_units_cross_the_column_gap() {
    use elidex_plugin::{ComputedStyle, CssColor, MulticolInfo};
    use elidex_render::DisplayItem;
    for (vw, vh) in [("lvw", "lvh"), ("vw", "vh")] {
        for indirect in [false, true] {
            let mut width = format!("2{vw}");
            let mut rule = format!("solid red 2{vh}");
            let vars = if indirect {
                let vars = format!("--w:{width};--r:{rule};");
                width = "var(--w)".into();
                rule = "var(--r)".into();
                vars
            } else {
                String::new()
            };
            let css = format!("html{{font-size:32px}}body{{margin:0}}#x{{{vars}font-size:20px;width:80px;height:20px;column-width:{width};column-gap:4px;column-fill:auto;column-rule:{rule}}}#x div{{height:20px}}");
            let mut p = build_pipeline_interactive(
                "<div id=x><div></div><div></div><div></div><div></div></div>",
                &css,
            );
            p.viewport = Size::new(800., 400.);
            re_render(&mut p);
            let id = x(&p);
            let style = p.dom.world().get::<&ComputedStyle>(id).unwrap();
            assert_eq!(style.column_width.used_value(None), Some(16.));
            assert_eq!(style.column_rule_width, 8.);
            let info = p.dom.world().get::<&MulticolInfo>(id).unwrap();
            assert_eq!(info.column_width, 17.);
            let rules: Vec<_> = p
                .display_list
                .ungrouped_items()
                .filter_map(|item| match item {
                    DisplayItem::SolidRect { rect, color } if *color == CssColor::RED => {
                        Some((rect.origin.x, rect.size.width))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(rules, [(15., 8.), (36., 8.), (57., 8.)], "{css}");
        }
    }
}

#[test]
fn rule_width_integer_boundary_after_cssom_reload() {
    let mut p = build_pipeline_interactive(
        "<div id=x></div><div id=copy></div><div id=direct></div>",
        "#direct{column-rule:solid min(10px / 3, 4px)}",
    );
    p.device_facts.dppx = 1.5;
    eval(
        &mut p,
        "const source = document.getElementById('x');
        source.style.setProperty('column-rule', 'solid min(10px / 3, 4px)');
        document.getElementById('copy').setAttribute('style', source.getAttribute('style'));",
    );
    re_render(&mut p);
    for id in ["direct", "copy", "x"] {
        let entity = p.dom.find_by_id(p.document, id).unwrap();
        let style = p
            .dom
            .world()
            .get::<&elidex_plugin::ComputedStyle>(entity)
            .unwrap();
        assert_eq!(style.column_rule_width, 5. / 1.5, "{id}");
    }
}

#[test]
fn rebuilding_the_list_preserves_the_pass_and_uses_the_current_view() {
    let mut page =
        build_pipeline_interactive("<div id=x></div>", "#x{height:2000px;background:red}");
    let initial = format!("{:?}", page.display_list);
    let expected = elidex_render::build_display_list(&page.dom, &page.font_db);
    assert_eq!(initial, format!("{expected:?}"));
    let passes = SCREEN_PASSES.get();
    page.commit_page_scroll(Some(elidex_plugin::Vector::new(0., 30.)));
    page.caret_visible = false;
    page.rebuild_screen_list();
    let scrolled = format!("{:?}", page.display_list);
    assert_ne!(initial, scrolled);
    let expected = elidex_render::build_display_list_with_scroll(
        &page.dom,
        &page.font_db,
        false,
        page.scroll_offset(),
    );
    assert_eq!(scrolled, format!("{expected:?}"));
    assert_eq!(SCREEN_PASSES.get(), passes);
}

#[test]
fn normal_gap_survives_cssom_and_the_cascade() {
    let mut p =
        build_pipeline_interactive("<div id=x><span id=y></span></div>", "#x{column-count:2}");
    eval(
        &mut p,
        r"
        var x=document.getElementById('x'), y=document.getElementById('y');
        function check(node,row,column) {
            var style=getComputedStyle(node);
            void style.width;
            for (var pair of [['row-gap',row],['column-gap',column]]) {
                var value=style.getPropertyValue(pair[0]);
                if(value!==pair[1]) throw Error(pair[0]+' '+value+' != '+pair[1]);
            }
        }
        check(x,'normal','normal');
        for (var gap of ['normal','normal 10px']) {
            x.style.setProperty('gap',gap);
            if(x.style.getPropertyValue('gap')!==gap) throw Error(gap);
            check(x,'normal',gap==='normal'?'normal':'10px');
        }
        y.style.setProperty('gap','inherit');
        check(y,'normal','10px');
        for(var keyword of ['initial','unset']) {
            y.style.setProperty('gap','8px');
            y.style.setProperty('gap',keyword);
            check(y,'normal','normal');
        }
    ",
    );
}

#[test]
fn owner_and_nested_queries_see_the_same_print_device() {
    use elidex_plugin::{ComputedStyle, CssColor};

    let mut p = build_pipeline_interactive(
        r#"<style media="screen">#x { background-color: red } @page { size: 111px }</style>
           <style media="print">#x { background-color: green } @page { size: 300px }</style>
           <style media="print and (resolution: 2dppx)">@page { size: 350px }</style>
           <style media="print and (width: 400px)">
             @media (resolution: 2dppx) { #x { background-color: blue } }
           </style>
           <div id=x>printed</div>"#,
        "",
    );
    let id = x(&p);
    let color = |p: &PipelineResult| {
        p.dom
            .world()
            .get::<&ComputedStyle>(id)
            .unwrap()
            .background_color
    };
    re_render(&mut p);
    assert_eq!(color(&p), CssColor::RED);
    let sheets = p.print_sheets();
    let device = PageGeometry {
        sheet: Size::new(400., 600.),
        margins: EdgeSizes::uniform(10.),
    };
    for (scale, expected, width) in [
        (2., CssColor::BLUE, 350.),
        (1., CssColor::GREEN, 300.),
        (2., CssColor::BLUE, 350.),
    ] {
        let (_, pages) = crate::pipeline::build_paged_pipeline_at_scale(
            &mut p.dom,
            &sheets,
            &p.font_db,
            device,
            p.engine_mode,
            scale,
        );
        assert_eq!(color(&p), expected);
        assert_eq!(pages.select(1, false).geometry.sheet.width, width);
    }
    re_render(&mut p);
    assert_eq!(color(&p), CssColor::RED);
}

// Owner filtering currently affects the cascade only. Animation captures
// still use every sheet, including a later definition in a print owner.
#[test]
fn animation_capture_prefers_matching_owners_and_keeps_unique_names() {
    let mut p = build_pipeline_interactive(
        "<style>@keyframes pulse { to { opacity: 0 } } #x { animation: pulse 1s }</style>
         <style id=later media=print>@keyframes pulse { to { opacity: 1 } }
         @keyframes unique { to { opacity: 0.5 } }</style><div id=x></div>",
        "",
    );
    let check = |engine: &AnimationEngine, expected| {
        for (name, value) in [("pulse", expected), ("unique", 0.5)] {
            let frames = engine.get_keyframes(name).unwrap();
            assert_eq!(
                frames.keyframes.last().unwrap().declarations[0].value,
                elidex_plugin::CssValue::Number(value)
            );
        }
    };
    check(&p.animation_engine, 0.);
    re_render(&mut p);
    check(&p.animation_engine, 0.);
    let print = elidex_css::media::MediaEnvironment::for_viewport(
        p.viewport,
        elidex_css::media::Medium::Print,
    );
    let mut engine = AnimationEngine::new();
    crate::animation::sync_animation_sheets(&mut engine, &p.print_sheets(), &print);
    check(&engine, 1.);
    let later = p.dom.find_by_id(p.document, "later").unwrap();
    p.dom.set_attribute(later, "media", "screen");
    re_render(&mut p);
    check(&p.animation_engine, 1.);
    p.dom.set_attribute(later, "media", "print");
    re_render(&mut p);
    check(&p.animation_engine, 0.);
}
