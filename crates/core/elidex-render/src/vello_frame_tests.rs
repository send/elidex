//! A page's list refers to the lists of its frames: what the builder emits for an
//! `<iframe>`, and what is drawn for it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use elidex_ecs::{Attributes, EcsDom, Entity, IframeData};
use elidex_plugin::NavigableId;
use elidex_text::FontDatabase;

use super::*;
use crate::picture::{FrameChange, PictureUpdate};

const VIEWPORT: Size = Size {
    width: 300.,
    height: 200.,
};

/// A laid-out page: a red block, an `<iframe>` of 100 x 50 with a child element, a blue
/// block.
fn page(frame_style: &str) -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    dom.activate_iframe_containers(doc);
    let mut add = |parent, tag: &str, style: &str| {
        let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, node));
        dom.set_attribute(node, "style", style);
        node
    };
    let html = add(doc, "html", "");
    let body = add(html, "body", "margin:0");
    add(body, "div", "height:10px;background:red");
    let frame = add(
        body,
        "iframe",
        &format!("display:block;border:0;width:100px;height:50px;margin-left:20px;{frame_style}"),
    );
    add(frame, "div", "height:10px;background:lime");
    add(body, "div", "height:10px;background:blue");
    let data = IframeData::default();
    dom.world_mut().insert_one(frame, data).unwrap();
    elidex_style::resolve_styles(&mut dom, &[], VIEWPORT);
    elidex_layout::layout_tree(&mut dom, VIEWPORT, &FontDatabase::new());
    (dom, frame)
}

fn list_of(dom: &EcsDom) -> DisplayList {
    crate::build_display_list(dom, &FontDatabase::new())
}

fn fill(rect: Rect, color: CssColor) -> DisplayItem {
    DisplayItem::SolidRect { rect, color }
}

fn frame_item(navigable: &NavigableId, origin: Point) -> DisplayItem {
    DisplayItem::Frame {
        navigable: navigable.clone(),
        offset: origin,
        clip: Rect::from_origin_size(origin, Size::new(100., 50.)),
    }
}

fn picture(page: DisplayList, frames: &[(&NavigableId, &DisplayList)]) -> Picture {
    let mut picture = Picture::new(Arc::new(page));
    picture.apply(PictureUpdate {
        page: None,
        frames: frames
            .iter()
            .map(|&(id, list)| (id.clone(), FrameChange::Shows(Arc::new(list.clone()))))
            .collect(),
    });
    picture
}

/// All that a scene encodes.
fn encoded(scene: &Scene) -> String {
    let e = scene.encoding();
    assert_eq!(e.n_open_clips, 0, "every layer is closed");
    format!(
        "{:?}",
        (
            e.path_tags.iter().map(|tag| tag.0).collect::<Vec<_>>(),
            &e.path_data,
            e.draw_tags.iter().map(|tag| tag.0).collect::<Vec<_>>(),
            &e.draw_data,
            &e.transforms,
            &e.styles,
            (e.n_paths, e.n_clips),
        )
    )
}

/// Drawn at twice the size, so that an offset outside the scale shows.
fn drawn(picture: &Picture) -> String {
    let mut scene = Scene::new();
    build_picture(
        &mut scene,
        picture,
        Affine::scale(2.),
        VelloRect::new(0., 0., 600., 400.),
    );
    encoded(&scene)
}

fn paint(scene: &mut Scene, transform: Affine, rect: Rect, color: CssColor) {
    scene.fill(
        Fill::NonZero,
        transform,
        convert_color(color),
        None,
        &to_vello_rect(&rect),
    );
}

/// R1: the page's list names the frame and holds nothing of it. What is drawn is the
/// page's items with the frame's items in a layer at the frame's box.
#[test]
fn a_frame_is_drawn_from_the_table_in_the_place_of_its_reference() {
    let (dom, frame) = page("");
    let id = dom.iframe_navigable(frame).unwrap();
    let list = list_of(&dom);
    let before = Rect::new(0., 0., 300., 10.);
    let after = Rect::new(0., 60., 300., 10.);
    assert_eq!(
        format!("{:?}", crate::display_list::viewport_items(&list)),
        format!(
            "{:?}",
            [
                fill(before, CssColor::RED),
                frame_item(&id, Point::new(20., 10.)),
                fill(after, CssColor::BLUE),
            ]
        )
    );
    assert!(
        matches!(&crate::display_list::viewport_items(&list)[1], DisplayItem::Frame { navigable, .. } if *navigable == id)
    );

    let inner = Rect::new(5., 6., 30., 20.);
    let inside = DisplayList(vec![fill(inner, CssColor::BLACK)]);
    let mut expected = Scene::new();
    let base = Affine::scale(2.);
    let at_box = base * Affine::translate((20., 10.));
    paint(&mut expected, base, before, CssColor::RED);
    expected.push_layer(
        Fill::NonZero,
        Mix::Normal,
        1.,
        at_box,
        &VelloRect::new(0., 0., 100., 50.),
    );
    paint(&mut expected, at_box, inner, CssColor::BLACK);
    expected.pop_layer();
    paint(&mut expected, base, after, CssColor::BLUE);
    assert_eq!(drawn(&picture(list, &[(&id, &inside)])), encoded(&expected));
}

/// R2
#[test]
fn a_reference_without_a_list_draws_nothing() {
    let below = fill(Rect::new(0., 0., 30., 30.), CssColor::RED);
    let id = NavigableId::fresh();
    let item = frame_item(&id, Point::new(20., 10.));
    let alone = picture(DisplayList(vec![below.clone()]), &[]);
    let with = DisplayList(vec![below, item]);
    // Another frame's list is not this one's.
    let other = DisplayList(vec![fill(Rect::new(0., 0., 9., 9.), CssColor::BLUE)]);
    let with = picture(with, &[(&NavigableId::fresh(), &other)]);
    assert_eq!(drawn(&with), drawn(&alone));
}

/// R11
#[test]
fn a_printed_page_refers_to_the_frame_and_is_drawn_against_a_table() {
    let (mut dom, frame) = page("");
    let id = dom.iframe_navigable(frame).unwrap();
    let sheet = elidex_style::page::fixture(400., 300., 50., "");
    let printed =
        crate::build_paged_display_lists_interleaved(&mut dom, &FontDatabase::new(), &sheet);
    let [sheet] = printed.pages.as_slice() else {
        panic!("one page: {printed:?}");
    };
    let named: Vec<_> = sheet
        .iter()
        .filter_map(|item| match item {
            DisplayItem::Frame { navigable, .. } => Some(navigable.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(named, std::slice::from_ref(&id));

    let inside = DisplayList(vec![fill(Rect::new(5., 6., 30., 20.), CssColor::BLACK)]);
    let count = |picture: &Picture| {
        let mut scene = Scene::new();
        build_picture(
            &mut scene,
            picture,
            Affine::IDENTITY,
            VelloRect::new(0., 0., 400., 300.),
        );
        scene.encoding().n_paths
    };
    let bare = count(&picture(sheet.clone(), &[]));
    // The clip, the fill and the end of the layer.
    assert_eq!(count(&picture(sheet.clone(), &[(&id, &inside)])), bare + 3);
}

/// R12: a list that refers to its own navigable.
#[test]
fn a_table_that_refers_to_itself_is_drawn_to_the_depth_limit() {
    let id = NavigableId::fresh();
    let item = frame_item(&id, Point::ZERO);
    let own = DisplayList(vec![item.clone()]);
    let mut scene = Scene::new();
    build_picture(
        &mut scene,
        &picture(DisplayList(vec![item]), &[(&id, &own)]),
        Affine::IDENTITY,
        VelloRect::new(0., 0., 300., 200.),
    );
    let layers = u32::try_from(MAX_IFRAME_DEPTH).unwrap();
    // A layer has a begin and an end.
    assert_eq!(scene.encoding().n_clips, 2 * layers);
    assert_eq!(scene.encoding().n_open_clips, 0);
}

/// R13
#[test]
fn the_opacity_of_an_iframe_is_around_its_reference() {
    let (dom, frame) = page("opacity:.5");
    let id = dom.iframe_navigable(frame).unwrap();
    let list = list_of(&dom);
    let [_, DisplayItem::PushOpacity { alpha: 0.5 }, DisplayItem::Frame { navigable, .. }, DisplayItem::PopOpacity, _] =
        crate::display_list::viewport_items(&list)
    else {
        panic!("{list:?}");
    };
    assert_eq!(*navigable, id);
}

const BLOCKS: usize = 2_000;
const BUILDS: usize = 60;

/// The list of a laid-out document of [`BLOCKS`] blocks.
fn blocks() -> DisplayList {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut add = |parent, tag: &str, style: &str| {
        let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, node));
        dom.set_attribute(node, "style", style);
        node
    };
    let html = add(doc, "html", "");
    let body = add(html, "body", "margin:0");
    let style = "margin:1px;padding:2px;border:1px solid black;background:silver";
    let blocks: Vec<_> = (0..BLOCKS).map(|_| add(body, "div", style)).collect();
    for block in blocks {
        let text = dom.create_text_ownerless_fixture("x");
        assert!(dom.append_child(block, text));
    }
    elidex_style::resolve_styles(&mut dom, &[], VIEWPORT);
    elidex_layout::layout_tree(&mut dom, VIEWPORT, &FontDatabase::new());
    list_of(&dom)
}

fn median(mut times: Vec<Duration>) -> f64 {
    times.sort_unstable();
    times[times.len() / 2].as_secs_f64() * 1e3
}

#[test]
#[ignore = "a measurement"]
fn build_picture_timing() {
    let block_list = blocks();
    let window = Size::new(1024., 768.);
    for frames in [0, 1, 5] {
        let ids: Vec<_> = (0..frames).map(|_| NavigableId::fresh()).collect();
        let mut page = block_list.clone();
        page.0.extend(ids.iter().map(|id| DisplayItem::Frame {
            navigable: id.clone(),
            offset: Point::ZERO,
            clip: Rect::from_origin_size(Point::ZERO, window),
        }));
        let lists: Vec<_> = ids.iter().map(|id| (id, &block_list)).collect();
        let shown = picture(page, &lists);
        let times = (0..BUILDS)
            .map(|_| {
                let mut scene = Scene::new();
                let start = Instant::now();
                build_picture(
                    &mut scene,
                    &shown,
                    Affine::IDENTITY,
                    VelloRect::new(0., 0., 1024., 768.),
                );
                start.elapsed()
            })
            .collect();
        eprintln!("build_picture, {frames} frames: {:.3} ms", median(times));
    }
}
