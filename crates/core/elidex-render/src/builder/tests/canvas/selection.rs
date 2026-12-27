use super::*;
use crate::{background_uses, BackgroundOutput, BackgroundSite, BackgroundUse};

fn selected(dom: &mut EcsDom) -> Vec<BackgroundUse> {
    let viewport = Size::new(300., 200.);
    let fonts = FontDatabase::new();
    elidex_style::resolve_styles(dom, &[], viewport);
    elidex_layout::layout_tree(dom, viewport, &fonts);
    let generation = dom.published_screen_generation().unwrap();
    let output = BackgroundOutput::Screen(generation);
    let sites = background_uses(dom, &fonts, output).unwrap();
    assert_eq!(dom.published_screen_generation(), Some(generation));
    assert!(background_uses(
        dom,
        &fonts,
        BackgroundOutput::Screen(generation.wrapping_add(1))
    )
    .is_none());
    sites
}

#[test]
fn canvas_and_contents_keep_original_slots_without_pixels() {
    let (mut dom, root, body) = document(
        "display:block",
        "display:contents;background-image:url(a),none,linear-gradient(red,blue),url(b)",
    );
    let ordinary = child(
        &mut dom,
        body,
        "div",
        "display:block;height:10px;background-image:url(c)",
    );
    let hidden = child(
        &mut dom,
        body,
        "div",
        "display:none;background-image:url(d)",
    );
    child(
        &mut dom,
        hidden,
        "div",
        "display:block;height:10px;background-image:url(e)",
    );
    let visible = BackgroundUse {
        source: ordinary,
        index: 0,
        site: BackgroundSite::Fragment(0),
    };
    assert_eq!(
        selected(&mut dom),
        [
            BackgroundUse {
                source: body,
                index: 3,
                site: BackgroundSite::Canvas
            },
            BackgroundUse {
                source: body,
                index: 0,
                site: BackgroundSite::Canvas
            },
            visible,
        ]
    );
    dom.set_attribute(root, "style", "display:block;background-color:red");
    assert_eq!(selected(&mut dom), [visible]);
}

#[test]
fn track_uses_follow_surviving_cells_across_opacity_and_collapse() {
    for opacity in ["1", ".5"] {
        let (mut dom, _, body) = document("", "");
        let table = child(
            &mut dom,
            body,
            "div",
            "display:table;width:100px;border-collapse:separate",
        );
        let group = child(
            &mut dom,
            table,
            "div",
            "display:table-row-group;background-image:url(g)",
        );
        let row = child(
            &mut dom,
            group,
            "div",
            &format!("display:table-row;background-image:url(r);opacity:{opacity}"),
        );
        let style =
            "display:table-cell;height:20px;background-image:url(c);empty-cells:show;opacity:.75";
        let first = child(&mut dom, row, "div", style);
        let second = child(&mut dom, row, "div", style);
        let check = |dom: &mut EcsDom, cells: &[Entity]| {
            let sites = selected(dom);
            assert_eq!(sites.len(), cells.len() * 3, "{sites:?}");
            for &cell in cells {
                for source in [group, row] {
                    assert!(sites.contains(&BackgroundUse {
                        site: BackgroundSite::Cell(cell),
                        source,
                        index: 0
                    }));
                }
                assert!(sites.contains(&BackgroundUse {
                    site: BackgroundSite::Fragment(0),
                    source: cell,
                    index: 0
                }));
            }
        };
        check(&mut dom, &[first, second]);
        assert!(dom.remove_child(row, first));
        check(&mut dom, &[second]);
        dom.set_attribute(
            second,
            "style",
            "display:table-cell;empty-cells:hide;background-image:url(c)",
        );
        check(&mut dom, &[]);
        dom.set_attribute(second, "style", style);
        dom.set_attribute(
            row,
            "style",
            "display:table-row;visibility:collapse;background-image:url(r)",
        );
        check(&mut dom, &[]);
        dom.set_attribute(row, "style", "display:table-row;background-image:url(r)");
        check(&mut dom, &[second]);
        assert!(dom.remove_child(row, second));
        check(&mut dom, &[]);
    }
}
