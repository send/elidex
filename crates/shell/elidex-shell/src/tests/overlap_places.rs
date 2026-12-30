//! Where the boxes and texts of a local page are, printed. For measurement.

use crate::build_pipeline_interactive;
use crate::screen::check::check_off;

#[test]
fn places_of_texts_and_pictures() {
    let Ok(path) = std::env::var("ELIDEX_OWN_PAGE") else {
        return;
    };
    let _off = check_off();
    let mut p = build_pipeline_interactive(&std::fs::read_to_string(path).unwrap(), "");
    for picture in p.dom.query_by_tag("img") {
        let pixel = elidex_ecs::ImageData {
            pixels: vec![255; 4].into(),
            width: 1,
            height: 1,
        };
        p.dom.set_image_fixture(picture, Some(pixel));
    }
    crate::re_render(&mut p);
    let geometry = p.dom.screen_geometry().unwrap();
    for id in [
        "b1", "b2", "b3", "b4", "b5", "t1", "t2", "t3", "i1", "p1", "p2", "p3", "p4", "q1", "q2",
        "q3", "q4",
    ] {
        let node = p.dom.find_by_id(p.document, id).unwrap();
        let at = geometry.union_border_boxes(node);
        let text = p.dom.find_by_id(p.document, format!("{id}-t"));
        let text_at = text.and_then(|text| {
            p.dom
                .output::<elidex_plugin::InlineClientRects>(text)
                .map(|lines| lines.0.clone())
                .or_else(|| geometry.union_border_boxes(text).map(|one| vec![one]))
        });
        eprintln!("PLACE {id}: box {at:?}; text {text_at:?}");
    }
}
