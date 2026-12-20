use super::*;
use elidex_plugin::{
    transform_math::{compute_element_transform, Perspective},
    ComputedStyle, Rect,
};

fn eval(p: &mut PipelineResult, source: &str) {
    let setup = "var box=document.getElementById('parentBox'), child=document.getElementById('childBox'), cs=child && getComputedStyle(child); function check(a,b){if(a!==b) throw Error(a+' != '+b)}";
    let result = p.eval_script(&format!("{setup}\n{source}"));
    assert!(result.error.is_none(), "{source}: {:?}", result.error);
}

fn page() -> PipelineResult {
    build_pipeline_interactive(
        "<div id='parentBox'><p id='childBox'></p></div>",
        "div{width:200px} p{margin:0;width:50%;height:40px;transform-origin:25% 50%;flex-basis:25%}"
    )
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
        assert!(p
            .dom
            .screen_geometry()
            .unwrap()
            .principal_fragment(target)
            .is_some());
        eval(&mut p,&format!("if(getComputedStyle(document.querySelector('{tag}')).width!=='50%')throw Error('{tag}')"));
    }
}

#[test]
fn buffered_write_is_visible_before_delivery_exactly_once() {
    let mut p = page();
    eval(&mut p, "var count=0; new MutationObserver(function(records){count+=records.length}).observe(box,{attributes:true});check(cs.width,'100px')");
    let parent = p.dom.query_by_tag("div")[0];
    p.session
        .record_mutation(elidex_script_session::Mutation::SetAttribute {
            entity: parent,
            name: "style".into(),
            value: "width:300px".into(),
        });
    // Control: layout alone cannot see a session-buffered attribute.
    let reader = ScreenRead {
        document: p.document,
        registry: Arc::clone(&p.registry),
        viewport: p.viewport,
        mode: p.engine_mode,
        fonts: Arc::clone(&p.font_db),
        animations: p.animation_engine.clone(),
    };
    elidex_script_session::LayoutReader::refresh(&reader, &mut p.dom, parent);
    let child = p.dom.query_by_tag("p")[0];
    assert_eq!(
        p.dom
            .screen_geometry()
            .unwrap()
            .principal_fragment(child)
            .unwrap()
            .content
            .size
            .width,
        100.
    );
    eval(
        &mut p,
        "check(cs.width,'150px');check(cs.width,'150px');check(count,0)",
    );
    eval(&mut p, "check(count,0)");
    re_render(&mut p);
    eval(&mut p, "check(count,1)");
    re_render(&mut p);
    eval(&mut p, "check(count,1)");
}

#[test]
fn screen_read_after_print_and_box_removal() {
    let mut p = page();
    eval(
        &mut p,
        "check(cs.width,'100px'); check(cs.getPropertyValue('transform-origin'),'25px, 20px')",
    );
    let _ = crate::pipeline::build_paged_pipeline(
        &mut p.dom,
        &p.stylesheets,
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
fn origin_is_local_to_the_box_while_the_matrix_uses_its_position() {
    let mut p = page();
    eval(&mut p,"child.setAttribute('style','transform:scale(2)'); check(cs.getPropertyValue('transform-origin'),'25px, 20px')");
    let child = p.dom.query_by_tag("p")[0];
    for (x, y) in [(0., 0.), (11., 13.), (31., 7.)] {
        let style = p.dom.world().get::<&ComputedStyle>(child).unwrap();
        let matrix =
            compute_element_transform(&style, &Rect::new(x, y, 100., 40.), &Perspective::default())
                .unwrap();
        assert_eq!(&matrix[4..], &[-f64::from(x + 25.), -f64::from(y + 20.)]);
    }
    eval(&mut p,"box.setAttribute('style','width:400px');child.setAttribute('style','height:80px');check(cs.getPropertyValue('transform-origin'),'50px, 40px')");
}
