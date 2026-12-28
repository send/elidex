use super::*;
use crate::{build_screen_list, BackgroundSite, BackgroundUse};

fn selected(dom: &mut EcsDom) -> Vec<BackgroundUse> {
    let viewport = Size::new(300., 200.);
    let fonts = FontDatabase::new();
    elidex_style::resolve_styles(dom, &[], viewport);
    elidex_layout::layout_tree(dom, viewport, &fonts);
    let generation = dom.published_screen_generation().unwrap();
    let (list, recorded) = build_screen_list(dom, &fonts, true, Vector::<f32>::ZERO);
    assert_eq!(
        format!("{list:?}"),
        format!("{:?}", crate::build_display_list(dom, &fonts))
    );
    let sites = recorded.sites(generation).unwrap().to_vec();
    assert_eq!(dom.published_screen_generation(), Some(generation));
    assert!(recorded.sites(generation.wrapping_add(1)).is_none());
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

fn generated(dom: &mut EcsDom, body: Entity) {
    let host = child(dom, body, "section", "display:block");
    let shadow = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let sheet = child(dom, shadow, "style", "display:none");
    let css = dom.create_text_ownerless_fixture("div::before{content:'1';display:block;width:20px;height:20px;background-image:url(generated)}");
    assert!(dom.append_child(sheet, css));
    child(dom, shadow, "div", "display:block");
}

fn broken(dom: &mut EcsDom, body: Entity) -> Entity {
    let columns = child(
        dom,
        body,
        "div",
        "display:block;columns:2;column-gap:0;column-fill:auto;height:40px;width:200px",
    );
    let source = child(
        dom,
        columns,
        "div",
        "display:block;background-image:url(broken)",
    );
    for _ in 0..4 {
        child(dom, source, "div", "display:block;height:20px");
    }
    source
}

fn table_sources(dom: &mut EcsDom, body: Entity) -> [Entity; 3] {
    let table = child(dom, body, "div", "display:table;width:100px");
    let group = child(
        dom,
        table,
        "div",
        "display:table-row-group;background-image:url(group)",
    );
    let row = child(
        dom,
        group,
        "div",
        "display:table-row;background-image:url(row);opacity:.5",
    );
    let cell = child(
        dom,
        row,
        "div",
        "display:table-cell;width:100px;height:20px;background-image:url(cell)",
    );
    [group, row, cell]
}

#[test]
fn selected_sources_match_painted_pixels_on_one_screen() {
    let (mut dom, _, body) = document(
        "display:block",
        "display:block;margin:0;background-image:url(canvas)",
    );
    let line = child(&mut dom, body, "div", "display:block");
    let span = child(&mut dom, line, "span", "opacity:.5");
    let atomic = child(
        &mut dom,
        span,
        "span",
        "display:inline-block;width:20px;height:20px;background-image:url(atomic)",
    );
    let split = broken(&mut dom, body);
    let [group, row, cell] = table_sources(&mut dom, body);
    let contents = child(&mut dom, body, "div", "display:contents");
    let block = child(
        &mut dom,
        contents,
        "div",
        "display:block;height:20px;background-image:url(block)",
    );
    let fixed = child(
        &mut dom,
        body,
        "div",
        "position:fixed;top:0;left:0;width:20px;height:20px;background-image:url(fixed)",
    );
    let zero = child(
        &mut dom,
        body,
        "div",
        "display:block;height:20px;background-image:url(zero);background-size:0px 10px",
    );
    generated(&mut dom, body);
    let sites = selected(&mut dom);
    let pseudos: Vec<_> = dom
        .world()
        .query::<(Entity, &elidex_ecs::PseudoElementMarker)>()
        .iter()
        .map(|(e, _)| e)
        .collect();
    let [pseudo] = pseudos[..] else {
        panic!("{pseudos:?}")
    };
    let sources = [
        body, atomic, split, group, row, cell, block, fixed, pseudo, zero,
    ];
    for (i, &source) in sources.iter().enumerate() {
        let red = u8::try_from(i).unwrap();
        dom.set_background_images_fixture(
            source,
            vec![Some(elidex_ecs::ImageData {
                pixels: vec![red, 0, 0, 255].into(),
                width: 1,
                height: 1,
            })],
        );
    }
    let mut expected = Vec::new();
    for site in &sites {
        assert_eq!(site.index, 0);
        let i = sources.iter().position(|&e| e == site.source).unwrap();
        if site.source != zero {
            expected.push(u8::try_from(i).unwrap());
        }
    }
    expected.sort_unstable();
    assert_eq!(expected, [0, 1, 2, 2, 3, 4, 5, 6, 7, 8], "{sites:?}");
    assert_eq!(sites.len(), expected.len() + 1);
    let list =
        build_display_list_with_scroll(&dom, &FontDatabase::new(), true, Vector::new(0., 10.));
    let mut painted: Vec<_> = list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Image { pixels, .. } => Some(pixels.data()[0]),
            _ => None,
        })
        .collect();
    painted.sort_unstable();
    assert_eq!(painted, expected);
}
