//! HTML §15.3.1. Check both the cascade and the resulting boxes.
use super::*;
use elidex_plugin::{BoxModel, ComputedStyle, Display};

#[test]
fn hidden_inputs_do_not_participate_in_form_layout() {
    for display in ["block", "flex", "grid"] {
        let layout = |input: &str| {
            let p = build_pipeline_interactive(
                &format!("<form id=f><div id=a></div>{input}<div id=b></div></form>"),
                &format!("form{{display:{display};width:300px;gap:7px;grid-template-columns:40px 40px}}div{{width:40px;height:20px}}input{{display:inline}}"),
            );
            let geometry = p.dom.screen_geometry().unwrap();
            for e in p.dom.query_by_tag("input") {
                assert_eq!(
                    p.dom.world().get::<&ComputedStyle>(e).unwrap().display,
                    Display::None
                );
                assert!(geometry.principal_fragment(e).is_none());
            }
            ["f", "a", "b"].map(|id| {
                let e = p.dom.find_by_id(p.document, id).unwrap();
                geometry.principal_fragment(e).unwrap().border_box()
            })
        };
        assert_eq!(
            layout("<input type=hidden><input type=HiDdEn style='display:block!important'>"),
            layout(""),
            "{display}"
        );
    }
}
