use super::*;
use elidex_plugin::{
    transform_math::{compute_element_transform, Perspective},
    BoxModel, ComputedStyle,
};

fn eval(p: &mut PipelineResult, source: &str) {
    let setup = "var box=document.getElementById('parentBox'), child=document.getElementById('childBox'), cs=child && getComputedStyle(child); function check(a,b){if(a!==b) throw Error(a+' != '+b)}";
    let result = p.eval_script(&format!("{setup}\n{source}"));
    assert!(result.error.is_none(), "{source}: {:?}", result.error);
}

#[test]
fn flow_root_contains_floats_and_keeps_child_margins_inside() {
    for (display, float_height, child_offset) in [("block", 0., 0.), ("flow-root", 30., 10.)] {
        let p = build_pipeline_interactive(
            "<div id='floatBox'><div style='float:left;width:20px;height:30px'></div></div>\
             <div id='parentBox'><div id='childBox'></div></div>",
            &format!("#floatBox,#parentBox{{display:{display}}}#parentBox{{margin-top:40px}}#childBox{{margin-top:10px;height:30px}}"),
        );
        let geometry = p.dom.screen_geometry().unwrap();
        let rect = |id| {
            geometry
                .union_border_boxes(p.dom.find_by_id(p.document, id).unwrap())
                .unwrap()
        };
        assert_eq!(rect("floatBox").size.height, float_height, "{display}");
        assert_eq!(
            rect("childBox").origin.y - rect("parentBox").origin.y,
            child_offset,
            "{display}"
        );
    }
}

#[test]
fn flow_root_computed_display_survives_blockification() {
    let mut p = build_pipeline_interactive(
        "<div id='parentBox'><div id='childBox'></div></div>",
        "div{display:flow-root}#childBox{float:left}",
    );
    eval(
        &mut p,
        "check(getComputedStyle(box).display,'flow-root');check(cs.display,'flow-root')",
    );
}

fn page() -> PipelineResult {
    build_pipeline_interactive(
        "<div id='parentBox'><p id='childBox'></p></div>",
        "div{width:200px} p{margin:0;width:50%;height:40px;transform-origin:25% 50%;flex-basis:25%}"
    )
}

#[test]
fn comparison_tracks_the_current_box() {
    let mut p = build_pipeline_interactive(
        "<div id='parentBox'><p id='childBox'></p></div>",
        "div{width:200px}p{margin:0;width:5px;width:calc(min(50%, 40px) + 2px)}",
    );
    eval(
        &mut p,
        "check(cs.width,'42px');box.style.width='40px';check(cs.width,'22px')",
    );
    eval(
        &mut p,
        "child.style.width='var(--missing,max(10%,15px))';check(cs.width,'15px')",
    );
    eval(&mut p,"box.style.width='calc(min(50%,40px) + 2px)';child.style.width='inherit';check(cs.width,'23px')");
    eval(&mut p,"child.style.display='none';child.style.width='max(1px,2px)';check(child.style.width,'calc(2px)');check(cs.width,'2px')");
    eval(&mut p,"child.style.width='calc(min(50%,40px))';check(child.style.width,'min(50%, 40px)');check(cs.width,'min(50%, 40px)')");
}

fn gap_geometry(p: &PipelineResult) -> (f32, f32) {
    let geometry = p.dom.screen_geometry().unwrap();
    let parent = geometry
        .principal_fragment(p.dom.query_by_tag("div")[0])
        .unwrap()
        .content;
    let second = geometry
        .principal_fragment(p.dom.query_by_tag("i")[1])
        .unwrap()
        .content;
    (parent.size.height, second.origin.y - parent.origin.y)
}

#[test]
fn cyclic_grid_gap_uses_the_fixed_term_before_percentage_placement() {
    let p = build_pipeline_interactive(
        "<div id='parentBox'><i></i><i id='childBox'></i></div>",
        "div{display:grid;grid-template-rows:50px 50px;row-gap:calc(10% + 10px)}",
    );
    assert_eq!(gap_geometry(&p), (110., 71.));
}

#[test]
fn column_flex_gap_uses_height_even_when_indefinite() {
    for (height, gap, offset) in [
        ("auto", "calc(10% + 10px)", 30_u16),
        ("100px", "calc(10% + 10px)", 40),
        ("auto", "max(10%,5px)", 25),
        ("100px", "max(10%,5px)", 30),
        ("auto", "10%", 20),
        ("100px", "10%", 30),
    ] {
        let p = build_pipeline_interactive(
            "<div id='parentBox'><i></i><i id='childBox'></i></div>",
            &format!("div{{display:flex;flex-direction:column;width:400px;height:{height};row-gap:{gap}}}i{{height:20px}}"),
        );
        assert_eq!(gap_geometry(&p).1, f32::from(offset), "{height} {gap}");
    }
}

#[test]
fn hidden_box_serializes_mixed_coefficients_to_six_decimal_places() {
    let mut p = build_pipeline_interactive(
        "<div id='childBox'></div>",
        "div{display:none;width:calc(10% + 0.1px);height:calc(15% - 0.1234567px)}",
    );
    eval(
        &mut p,
        "check(cs.width,'calc(10% + 0.1px)');check(cs.height,'calc(15% - 0.123457px)')",
    );
}

#[test]
fn mixed_dimensions_follow_the_current_box_without_rewriting_computed_values() {
    let mut p = build_pipeline_interactive(
        "<div id='parentBox'><p id='childBox'></p></div>",
        "div{width:100px} p{margin:0;width:calc(10% + 2px);height:40px;flex-basis:calc(10% + 2px);transform-origin:calc(10% + 2px) calc(50% - 3px)}",
    );
    eval(&mut p, "check(cs.width,'12px');check(cs.flexBasis,'calc(10% + 2px)');box.style.width='200px';check(cs.width,'22px');check(cs.flexBasis,'calc(10% + 2px)')");
    let child = p.dom.query_by_tag("p")[0];
    let style = p.dom.world().get::<&ComputedStyle>(child).unwrap();
    assert_eq!(style.width.used_value(Some(100.)), Some(12.));
    assert_eq!(style.width.used_value(Some(200.)), Some(22.));
    assert_eq!(style.width.used_value(None), None);
}

#[test]
fn retained_declaration_reads_current_width_for_both_box_models() {
    for sizing in ["border-box", "content-box"] {
        for getter in ["cs.width", "cs.getPropertyValue('width')"] {
            let mut p = page();
            eval(&mut p, &format!("child.setAttribute('style', 'padding:0 5px;border:2px solid;box-sizing:{sizing}');check({getter}, '100px'); box.setAttribute('style','width:300px'); check({getter},'150px')"));
            let entity = p.dom.query_by_tag("p")[0];
            let style = p.dom.world().get::<&ComputedStyle>(entity).unwrap();
            assert_eq!(
                elidex_style::get_computed("width", &style).to_css_string(),
                "50%"
            );
            let fragment = p
                .dom
                .screen_geometry()
                .unwrap()
                .principal_fragment(entity)
                .unwrap();
            assert_eq!(
                fragment.content.size.width,
                if sizing == "border-box" { 136. } else { 150. }
            );
        }
    }
}

#[test]
fn read_barrier_hidden_ancestor_invalidates_previous_box() {
    let mut p = page();
    eval(&mut p, "check(cs.width,'100px');box.style.display='none';check(cs.width,'50%');check(cs.getPropertyValue('transform-origin'),'25%, 50%')");
}

#[test]
fn read_barrier_named_multiword_properties() {
    let mut p = page();
    eval(&mut p, "check(cs.transformOrigin,'25px, 20px');check(cs.transformOrigin,cs.getPropertyValue('transform-origin'));check(cs.flexBasis,'25%')");
}

#[test]
fn read_barrier_does_not_apply_buffered_writes_out_of_order() {
    let mut p = page();
    eval(&mut p, "document.body.setAttribute('names','');new MutationObserver(rs=>rs.forEach(r=>document.body.setAttribute('names',document.body.getAttribute('names')+r.attributeName+','))).observe(box,{attributes:true});check(cs.width,'100px')");
    p.session
        .record_mutation(elidex_script_session::Mutation::SetAttribute {
            entity: p.dom.query_by_tag("div")[0],
            name: "style".into(),
            value: "width:300px".into(),
        });
    eval(
        &mut p,
        "var seen=cs.width; box.setAttribute('class','changed');check(seen,'100px')",
    );
    eval(
        &mut p,
        "check(document.body.getAttribute('names'),'class,')",
    );
    re_render(&mut p);
    eval(
        &mut p,
        "check(document.body.getAttribute('names'),'class,style,');check(cs.width,'150px')",
    );
}

#[test]
fn read_barrier_table_row_and_group_keep_computed_width() {
    let mut p = build_pipeline_interactive(
        "<table><tbody><tr><td>text</td></tr></tbody></table>",
        "table{width:200px} tr,tbody{width:50%} td{height:20px}",
    );
    for tag in ["tr", "tbody"] {
        let target = p.dom.query_by_tag(tag)[0];
        let row = p
            .dom
            .screen_geometry()
            .unwrap()
            .principal_fragment(target)
            .unwrap();
        assert!(row.border_box().size.width > 0.);
        eval(&mut p,&format!("var rowStyle=getComputedStyle(document.querySelector('{tag}'));check(rowStyle.width,'50%');check(rowStyle.getPropertyValue('width'),'50%')"));
    }
}

#[test]
fn screen_read_after_print_and_box_removal() {
    let mut p = page();
    eval(
        &mut p,
        "check(cs.width,'100px'); check(cs.getPropertyValue('transform-origin'),'25px, 20px')",
    );
    let sheets = p.print_sheets();
    let _ = crate::pipeline::build_paged_pipeline(
        &mut p.dom,
        &sheets,
        &p.font_db,
        elidex_plugin::PageGeometry {
            sheet: Size::new(600., 800.),
            margins: elidex_plugin::EdgeSizes::default(),
        },
        p.engine_mode,
    );
    eval(
        &mut p,
        "box.setAttribute('style','width:300px');check(cs.width,'150px')",
    );
    for display in ["none", "contents", "inline"] {
        eval(&mut p,&format!("child.setAttribute('style','display:{display}');check(cs.width,'50%');check(cs.getPropertyValue('transform-origin'),'25%, 50%')"));
    }
    eval(&mut p,"child.setAttribute('style','display:block');check(cs.width,'150px');check(cs.getPropertyValue('flex-basis'),'25%')");
}

#[test]
fn mixed_origins_use_the_border_box_for_both_the_getter_and_the_matrix() {
    let mut p = page();
    let child = p.dom.query_by_tag("p")[0];
    for (width, height, x, y) in [
        (100., 40., 12., 17.),
        (500., 100., 42., 47.),
        (200., 80., 22., 37.),
        (0., 40., 2., 17.),
    ] {
        eval(&mut p, &format!(
            "child.setAttribute('style','position:absolute;left:0;top:0;width:{width}px;height:{height}px;transform:scale(2);transform-origin:calc(min(10%,40px) + 2px) calc(50% - 3px);perspective-origin:calc(min(10%,40px) + 2px) calc(50% - 3px)');check(cs.transformOrigin,'{x}px, {y}px')"
        ));
        let rect = p
            .dom
            .screen_geometry()
            .unwrap()
            .principal_fragment(child)
            .unwrap()
            .border_box();
        let style = p.dom.world().get::<&ComputedStyle>(child).unwrap();
        let matrix = compute_element_transform(&style, &rect, &Perspective::default()).unwrap();
        assert_eq!(&matrix[4..], &[-x, -y]);
        assert_eq!(style.perspective_origin.0, style.transform_origin.0);
        assert_eq!(style.perspective_origin.1, style.transform_origin.1);
    }
}

#[test]
fn origin_is_local_to_the_box_while_the_matrix_uses_its_position() {
    let mut p = page();
    let child = p.dom.query_by_tag("p")[0];
    for (x, y) in [(0., 0.), (11., 13.), (31., 7.)] {
        eval(&mut p,&format!("child.setAttribute('style','position:absolute;left:{x}px;top:{y}px;width:100px;transform:scale(2)');check(cs.transformOrigin,'25px, 20px');check(cs.getPropertyValue('transform-origin'),'25px, 20px')"));
        let rect = p
            .dom
            .screen_geometry()
            .unwrap()
            .principal_fragment(child)
            .unwrap()
            .border_box();
        assert_eq!((rect.origin.x, rect.origin.y), (x, y));
        let style = p.dom.world().get::<&ComputedStyle>(child).unwrap();
        let matrix = compute_element_transform(&style, &rect, &Perspective::default()).unwrap();
        assert_eq!(&matrix[4..], &[-f64::from(x + 25.), -f64::from(y + 20.)]);
    }
    eval(&mut p,"box.setAttribute('style','width:400px');child.setAttribute('style','height:80px');check(cs.getPropertyValue('transform-origin'),'50px, 40px')");
}

#[test]
fn svg_class_base_value_updates_style_matching() {
    let mut p = build_pipeline_interactive(
        "<svg id='childBox'></svg>",
        "#childBox{display:block}#childBox.hidden{display:none}",
    );
    eval(&mut p,"check(cs.display,'block');child.className.baseVal='hidden';check(child.classList.contains('hidden'),true)");
    crate::re_render(&mut p);
    eval(&mut p, "check(cs.display,'none')");
}

#[test]
fn missing_style_read_preserves_geometry_refresh_for_detached_targets() {
    let mut p = build_pipeline_interactive("<div id='parentBox'></div>", "div{display:block}");
    eval(
        &mut p,
        "check(getComputedStyle(box).display,'block');
         box.style.display='none';
         check(getComputedStyle(document.createElement('i')).width,'');
         check(getComputedStyle(box).display,'none');",
    );
}

#[test]
fn missing_style_read_resolves_a_color_by_property_name() {
    let mut p = build_pipeline_interactive("<body></body>", "");
    eval(
        &mut p,
        "var fresh=document.createElement('span');
         fresh.setAttribute('style','color:red');
         document.body.appendChild(fresh);
         check(getComputedStyle(fresh).getPropertyValue('color'),'rgb(255, 0, 0)');",
    );
}
