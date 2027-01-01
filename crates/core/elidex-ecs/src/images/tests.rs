use super::*;
use crate::Attributes;

fn picture(value: u8) -> ImageData {
    ImageData {
        width: 1,
        height: 1,
        pixels: vec![value; 4].into(),
    }
}

fn add(dom: &mut EcsDom, parent: Entity, tag: &str) -> Entity {
    let child = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, child));
    child
}

fn environment(base: &str) -> Arc<UrlEnvironment> {
    let base = Url::parse(base).unwrap();
    Arc::new(UrlEnvironment::new(
        base,
        crate::DocumentEncoding::default(),
    ))
}

fn base() -> Arc<UrlEnvironment> {
    environment("https://example.test/a/")
}

#[test]
fn collision_does_not_alias_distinct_urls() {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let mut table = DocumentImages::default();
    let base = base();
    let cohort = Arc::new(());
    for (src, new) in [
        ("a", true),
        ("b", true),
        ("./a", false),
        ("a#fragment", true),
    ] {
        let user = (
            dom.create_element_ownerless_fixture("img", Attributes::default()),
            None,
        );
        let url = base.parse(src).unwrap().into_url();
        let source = NewSource::Parsed(&cohort, &base, src);
        assert_eq!(table.bind(document, user, source, &url, 0).1, new);
    }
    assert_eq!(table.buckets[&0][0].users.len(), 2);
}

#[test]
fn attempts_are_document_local_and_cannot_overwrite_a_new_binding() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let img = add(&mut dom, doc, "img");
    let other = dom.create_document_node();
    let second = add(&mut dom, other, "img");
    let base = base();
    let bind = |dom: &mut EcsDom, doc, img, src: &str| {
        dom.bind_parsed_image(&ParsedImageBatch::new(doc), img, &base, src)
            .unwrap()
            .unwrap()
            .0
    };
    let old = bind(&mut dom, doc, img, "a");
    let middle = bind(&mut dom, doc, img, "b");
    let new = bind(&mut dom, doc, img, "a");
    let parallel = bind(&mut dom, other, second, "a");
    for stale in [old, middle] {
        dom.complete_image(&stale, Some(picture(1)));
    }
    assert!(dom.image_dimensions(img).is_none());
    assert!(dom.image_for_paint(img).is_none());
    dom.complete_image(&new, Some(picture(2)));
    dom.complete_image(&new, None);
    assert_eq!(dom.image_for_paint(img).unwrap().pixels.data(), &[2; 4]);
    assert!(dom.image_for_paint(second).is_none());
    dom.complete_image(&parallel, None);
    dom.complete_image(&parallel, Some(picture(3)));
    assert!(dom.image_dimensions(second).is_none());
    let _ = dom.set_associated_document(img, other);
    assert!(dom.image_dimensions(img).is_none());
    assert!(dom.image_for_paint(img).is_none());
}

#[test]
fn layers_keep_their_indices_and_last_use_owns_the_pixels() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let img = add(&mut dom, doc, "img");
    let image = picture(1);
    let id = image.pixels.id();
    dom.set_image_fixture(img, Some(image.clone()));
    dom.set_background_images_fixture(img, vec![Some(image.clone()), None, Some(image.clone())]);
    let source = dom.background_source(img);
    assert_eq!(source.image(0).unwrap().pixels.id(), id);
    assert!(source.image(1).is_none());
    assert_eq!(source.image(2).unwrap().pixels.id(), id);
    assert!(source.image(3).is_none());
    dom.set_background_images_fixture(img, vec![None, None, Some(image)]);
    dom.set_image_fixture(img, None);
    assert!(dom.image_for_paint(img).is_none());
    assert_eq!(dom.background_source(img).image(2).unwrap().pixels.id(), id);
    assert!(dom.despawn_subtree(img));
    assert!(dom
        .world()
        .get::<&DocumentImages>(doc)
        .unwrap()
        .buckets
        .is_empty());
}

#[test]
fn cloning_and_moving_a_parent_never_transfers_its_descendant_requests() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let group = add(&mut dom, doc, "div");
    let img = add(&mut dom, group, "img");
    let pending = add(&mut dom, group, "img");
    let (work, _) = dom
        .bind_parsed_image(&ParsedImageBatch::new(doc), pending, &base(), "pending")
        .unwrap()
        .unwrap();
    dom.set_image_fixture(img, Some(picture(1)));
    dom.set_background_images_fixture(img, vec![Some(picture(2))]);
    let owner = dom.node_document_for_new_nodes(img);
    let shallow = dom.clone_node_shallow(img, owner).unwrap();
    let mut pairs = vec![];
    let cloned = dom.clone_subtree(doc, &mut pairs, owner).unwrap();
    assert!(dom.world().get::<&DocumentImages>(cloned).is_err());
    let deep = pairs.iter().find(|(src, _)| *src == img).unwrap().1;
    for node in [shallow, deep] {
        assert!(dom.world().get::<&ImageRef>(node).is_err());
        assert!(dom.world().get::<&BackgroundImages>(node).is_err());
    }
    assert!(dom.remove_child(doc, group));
    assert_eq!(dom.image_dimensions(img), Some((1, 1)));
    let next = dom.create_document_node();
    assert!(dom.append_child(next, group));
    dom.complete_image(&work, Some(picture(3)));
    for node in [pending, img] {
        assert_eq!(dom.node_document(node), Some(next));
        assert!(dom.image_dimensions(node).is_none());
        assert!(dom.image_for_paint(node).is_none());
        assert!(dom.background_source(node).image(0).is_none());
    }
    assert!(dom
        .world()
        .get::<&DocumentImages>(doc)
        .unwrap()
        .buckets
        .is_empty());
}

#[test]
fn only_canvas_uses_direct_bitmaps() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let img = add(&mut dom, doc, "img");
    let canvas = add(&mut dom, img, "canvas");
    let foreign = dom.create_element_ns(
        "canvas",
        crate::Namespace::Svg,
        Attributes::default(),
        crate::NewNodeOwner::NONE,
    );
    assert!(dom.append_child(doc, foreign));
    assert_eq!(dom.namespace_of(foreign).uri(), crate::Namespace::Svg.uri());
    for node in [canvas, img, foreign] {
        dom.world_mut().insert_one(node, picture(1)).unwrap();
    }
    assert!(dom.image_dimensions(img).is_none());
    assert!(dom.image_for_paint(img).is_none());
    assert!(dom.image_dimensions(foreign).is_none());
    assert!(dom.image_for_paint(foreign).is_none());
    assert_eq!(dom.image_dimensions(canvas), Some((1, 1)));
    assert!(dom.image_for_paint(canvas).is_some());
}

#[test]
fn a_new_batch_may_retry_without_reviving_failed_uses() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let root = add(&mut dom, doc, "div");
    let [first_img, joined, late, retried, distinct] =
        std::array::from_fn(|_| add(&mut dom, root, "img"));
    let batch = ParsedImageBatch::new(doc);
    let (first, _) = dom
        .bind_parsed_image(&batch, first_img, &base(), "tile")
        .unwrap()
        .unwrap();
    assert!(dom
        .bind_parsed_image(&batch, joined, &base(), "./tile")
        .unwrap()
        .is_none());
    dom.complete_image(&first, None);
    assert!(dom
        .bind_parsed_image(&batch, late, &base(), "tile")
        .unwrap()
        .is_none());
    let retry = ParsedImageBatch::new(doc);
    let (work, _) = dom
        .bind_parsed_image(&retry, retried, &base(), "tile")
        .unwrap()
        .unwrap();
    let other = ParsedImageBatch::new(doc);
    let other_base = environment("https://example.test/b/");
    let (separate, _) = dom
        .bind_parsed_image(&other, distinct, &other_base, "tile")
        .unwrap()
        .unwrap();
    dom.complete_image(&work, Some(picture(4)));
    dom.complete_image(&separate, Some(picture(5)));
    for node in [first_img, joined, late] {
        assert!(dom.image_dimensions(node).is_none());
    }
    assert_eq!(dom.image_for_paint(retried).unwrap().pixels.data(), &[4; 4]);
    assert_eq!(
        dom.image_for_paint(distinct).unwrap().pixels.data(),
        &[5; 4]
    );
    assert!(dom.despawn_subtree(root));
    assert!(dom
        .world()
        .get::<&DocumentImages>(doc)
        .unwrap()
        .buckets
        .is_empty());
}

#[test]
fn adopting_one_pending_consumer_keeps_the_other_subscribed() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let group = add(&mut dom, doc, "div");
    let moved = add(&mut dom, group, "img");
    let stayed = add(&mut dom, group, "img");
    let batch = ParsedImageBatch::new(doc);
    let (attempt, _) = dom
        .bind_parsed_image(&batch, moved, &base(), "a")
        .unwrap()
        .unwrap();
    assert!(dom
        .bind_parsed_image(&batch, stayed, &base(), "./a")
        .unwrap()
        .is_none());
    let next = dom.create_document_node();
    assert!(dom.adopt(moved, next));
    dom.complete_image(&attempt, Some(picture(6)));
    assert_eq!(dom.node_document(moved), Some(next));
    assert!(dom.image_dimensions(moved).is_none());
    assert!(dom.image_for_paint(moved).is_none());
    assert_eq!(dom.image_dimensions(stayed), Some((1, 1)));
    assert_eq!(dom.image_for_paint(stayed).unwrap().pixels.data(), &[6; 4]);
    assert!(dom.despawn_subtree(group));
    assert!(dom
        .world()
        .get::<&DocumentImages>(doc)
        .unwrap()
        .buckets
        .is_empty());
}

#[test]
fn an_attempt_cannot_publish_into_the_same_entity_numbers_in_another_world() {
    let pending = || {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let img = add(&mut dom, doc, "img");
        let batch = ParsedImageBatch::new(doc);
        let (attempt, _) = dom
            .bind_parsed_image(&batch, img, &base(), "a")
            .unwrap()
            .unwrap();
        (dom, img, attempt)
    };
    let (old, previous, mut stale) = pending();
    drop(old);
    let (mut dom, img, current) = pending();
    assert_eq!(previous, img);
    assert_eq!(stale.document, current.document);
    dom.complete_image(&stale, Some(picture(1)));
    // Force the same bucket too, to isolate the generation check.
    stale.hash = current.hash;
    dom.complete_image(&stale, Some(picture(2)));
    assert!(dom.image_dimensions(img).is_none());
    assert!(dom.image_for_paint(img).is_none());
    dom.complete_image(&current, Some(picture(3)));
    assert_eq!(dom.image_for_paint(img).unwrap().pixels.data(), &[3; 4]);
}

fn background(dom: &mut EcsDom, entity: Entity, urls: &[&str]) {
    use elidex_plugin::{
        background::{BackgroundImage, BackgroundList, BackgroundLists},
        ComputedStyle,
    };
    let mut lists = BackgroundLists::initial().clone();
    lists.images = BackgroundList::from_values(urls.iter().map(|&url| {
        if url == "none" {
            BackgroundImage::None
        } else {
            BackgroundImage::Url(url.to_owned())
        }
    }))
    .unwrap();
    let style = ComputedStyle {
        background_lists: Some(Arc::new(lists)),
        ..ComputedStyle::default()
    };
    dom.world_mut().insert_one(entity, style).unwrap();
}

#[test]
fn background_reorder_keeps_failed_attempts_and_retries_only_new_uses() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let row = add(&mut dom, doc, "div");
    let url = "https://example.test/tile";
    background(
        &mut dom,
        row,
        &[url, "none", url, "", "#local", "http://[", "unresolved"],
    );
    let mut first = dom.reconcile_backgrounds(doc, [0, 0, 2, 3, 4, 5, 6].map(|i| (row, i)));
    assert_eq!(first.pending.len(), 1);
    let (old, _) = first.pending.pop().unwrap();
    dom.complete_image(&old, None);
    background(&mut dom, row, &[url, url, url]);
    let mut second = dom.reconcile_backgrounds(doc, [(row, 0), (row, 1), (row, 2)]);
    assert_eq!(second.pending.len(), 1);
    let (new, _) = second.pending.pop().unwrap();
    let before = dom.image_paint_revision(doc);
    dom.complete_image(&new, Some(picture(9)));
    assert_eq!(dom.image_paint_revision(doc), before + 1);
    background(&mut dom, row, &["none", url, "none", url]);
    let changes = dom.reconcile_backgrounds(doc, [(row, 3), (row, 1), (row, 1)]);
    assert!(changes.pending.is_empty());
    assert!(dom.background_source(row).image(3).is_none());
    assert!(dom.background_source(row).image(1).is_some());
}

#[test]
fn regenerated_boxes_share_work_until_the_origin_moves() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let origin = add(&mut dom, doc, "div");
    dom.attach_shadow(origin, crate::ShadowRootMode::Open)
        .unwrap();
    let generated = |dom: &mut EcsDom| {
        [
            crate::BackgroundOwner::before(origin),
            crate::BackgroundOwner::after(origin),
        ]
        .map(|kind| {
            let node = add(dom, origin, "span");
            dom.world_mut().insert_one(node, kind).unwrap();
            background(dom, node, &["https://example.test/tile"]);
            (node, 0)
        })
    };
    let old = generated(&mut dom);
    let mut changes = dom.reconcile_backgrounds(doc, old);
    let (work, _) = changes.pending.pop().unwrap();
    // Keep both sets alive so an origin-only lookup would paint the old boxes.
    let current = generated(&mut dom);
    let changes = dom.reconcile_backgrounds(doc, current);
    assert!(changes.pending.is_empty() && changes.released.is_empty());
    assert_eq!(dom.image_paint_revision(doc), 0);
    dom.complete_image(&work, Some(picture(2)));
    dom.complete_image(&work, Some(picture(3)));
    assert_eq!(dom.image_paint_revision(doc), 1);
    for (node, _) in old {
        assert!(dom.background_source(node).image(0).is_none());
    }
    for (node, _) in current {
        assert!(dom.background_source(node).image(0).is_some());
    }
    let current = generated(&mut dom);
    let changes = dom.reconcile_backgrounds(doc, current);
    assert!(changes.pending.is_empty() && changes.released.is_empty());
    for (node, _) in current {
        assert_eq!(
            dom.background_source(node).image(0).unwrap().pixels.data(),
            &[2; 4]
        );
    }
    let next = dom.create_document_node();
    assert!(dom.append_child(next, origin));
    let changes = dom.reconcile_backgrounds(next, current);
    assert_eq!(changes.pending.len(), 1);
    assert!(dom.despawn_subtree(origin));
    let released = dom.reconcile_backgrounds(next, []).released;
    assert_eq!(released.len(), 1);
    assert!(released[0].matches(&changes.pending[0].0));
}

#[test]
fn opaque_and_fragment_urls_keep_their_full_request_identity() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let node = add(&mut dom, doc, "div");
    background(
        &mut dom,
        node,
        &[
            "data:,a",
            "https://example.test/a#1",
            "https://example.test/a#2",
        ],
    );
    let sites = [(node, 0), (node, 1), (node, 2)];
    let first = dom.reconcile_backgrounds(doc, sites);
    assert_eq!(first.pending.len(), 3);
    let revision = dom.image_paint_revision(doc);
    let next = dom.reconcile_backgrounds(doc, sites);
    assert!(next.pending.is_empty() && next.released.is_empty());
    assert_eq!(dom.image_paint_revision(doc), revision);
}

#[test]
fn replacing_a_fixture_only_updates_its_own_kind() {
    use crate::BackgroundOwner;
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let origin = add(&mut dom, doc, "p");
    let before = add(&mut dom, origin, "span");
    let after = add(&mut dom, origin, "span");
    dom.world_mut()
        .insert_one(before, BackgroundOwner::before(origin))
        .unwrap();
    dom.world_mut()
        .insert_one(after, BackgroundOwner::after(origin))
        .unwrap();
    for (node, pixel) in [(origin, 1), (before, 2), (after, 3), (before, 4)] {
        dom.set_background_images_fixture(node, vec![Some(picture(pixel))]);
    }
    for (node, pixel) in [(origin, 1), (before, 4), (after, 3)] {
        assert_eq!(
            dom.background_source(node).image(0).unwrap().pixels.data(),
            &[pixel; 4]
        );
    }
    assert_eq!(dom.image_paint_revision(doc), 4);
}

#[test]
fn moving_pending_background_releases_once_even_across_fixture_updates() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let node = add(&mut dom, doc, "div");
    background(&mut dom, node, &["https://example.test/tile"]);
    let work = dom
        .reconcile_backgrounds(doc, [(node, 0)])
        .pending
        .pop()
        .unwrap()
        .0;
    let next = dom.create_document_node();
    assert!(dom.append_child(next, node));
    assert!(dom
        .world()
        .get::<&DocumentImages>(doc)
        .unwrap()
        .buckets
        .is_empty());
    let another = add(&mut dom, doc, "span");
    dom.set_background_images_fixture(another, vec![Some(picture(1))]);
    let released = dom.reconcile_backgrounds(doc, []).released;
    assert_eq!(released.len(), 1);
    assert!(released[0].matches(&work));
    assert!(dom.reconcile_backgrounds(doc, []).released.is_empty());
    let new = dom.reconcile_backgrounds(next, [(node, 0)]);
    assert_eq!(new.pending.len(), 1);
    dom.complete_image(&work, Some(picture(2)));
    assert!(dom.background_source(node).image(0).is_none());
}

#[test]
fn only_requests_started_by_backgrounds_emit_release_notices() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let batch = ParsedImageBatch::new(doc);
    let img = add(&mut dom, doc, "img");
    let tile = add(&mut dom, doc, "div");
    background(&mut dom, tile, &["https://example.test/a/tile"]);
    let _ = dom
        .bind_parsed_image(&batch, img, &base(), "first")
        .unwrap()
        .unwrap();
    let _ = dom
        .bind_parsed_image(&batch, img, &base(), "tile")
        .unwrap()
        .unwrap();
    let shared = dom.reconcile_backgrounds(doc, [(tile, 0)]);
    assert!(shared.pending.is_empty() && shared.released.is_empty());
    dom.release_parsed(img);
    assert!(dom.reconcile_backgrounds(doc, []).released.is_empty());
    let started = dom.reconcile_backgrounds(doc, [(tile, 0)]);
    assert!(dom
        .bind_parsed_image(&batch, img, &base(), "tile")
        .unwrap()
        .is_none());
    assert!(dom.reconcile_backgrounds(doc, []).released.is_empty());
    dom.release_parsed(img);
    let released = dom.reconcile_backgrounds(doc, []).released;
    assert_eq!(released.len(), 1);
    assert!(released[0].matches(&started.pending[0].0));
    assert_eq!(dom.image_paint_revision(doc), 0);
}

#[test]
fn normalized_site_survives_an_interrupted_selection() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let node = add(&mut dom, doc, "div");
    background(&mut dom, node, &["https://EXAMPLE.test:443/a"]);
    let first = dom.reconcile_backgrounds(doc, [(node, 0)]);
    dom.complete_image(&first.pending[0].0, Some(picture(1)));
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let sites = std::iter::once((node, 0)).chain(std::iter::from_fn(|| panic!("interrupted")));
        let _ = dom.reconcile_backgrounds(doc, sites);
    }));
    assert!(interrupted.is_err());
    assert!(dom.background_source(node).image(0).is_some());
    assert!(dom
        .reconcile_backgrounds(doc, [(node, 0)])
        .pending
        .is_empty());
    assert!(dom.background_source(node).image(0).is_some());
    let _ = dom.reconcile_backgrounds(doc, []);
    assert!(dom.background_source(node).image(0).is_none());
}

#[test]
fn a_shared_list_cannot_keep_a_different_pending_image() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let a = add(&mut dom, doc, "div");
    let b = add(&mut dom, doc, "div");
    background(&mut dom, a, &["data:,a"]);
    background(&mut dom, b, &["data:,b"]);
    let sites = [(a, 0), (b, 0)];
    let first = dom.reconcile_backgrounds(doc, sites);
    let shared = (*dom.world().get::<&elidex_plugin::ComputedStyle>(a).unwrap()).clone();
    dom.world_mut().insert_one(b, shared).unwrap();
    let next = dom.reconcile_backgrounds(doc, sites);
    assert!(next.pending.is_empty());
    assert_eq!(next.released.len(), 1);
    assert!(next.released[0].matches(&first.pending[1].0));
    dom.complete_image(&first.pending[0].0, Some(picture(3)));
    assert!(dom.background_source(b).image(0).is_some());
}

#[test]
fn two_background_completions_in_a_turn_publish_one_revision() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let node = add(&mut dom, doc, "div");
    background(
        &mut dom,
        node,
        &["https://example.test/a", "https://example.test/b"],
    );
    let changes = dom.reconcile_backgrounds(doc, [(node, 0), (node, 1)]);
    assert_eq!(changes.pending.len(), 2);
    let mut batch = crate::ImageCompletions::default();
    for (attempt, _) in changes.pending {
        dom.complete_in_batch(&attempt, Some(picture(3)), &mut batch);
    }
    assert_eq!(dom.image_paint_revision(doc), 1);
    for slot in 0..2 {
        assert!(dom.background_source(node).image(slot).is_some());
    }
}

#[test]
fn only_existing_pixels_need_a_second_list_on_first_selection() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let batch = ParsedImageBatch::new(doc);
    let img = add(&mut dom, doc, "img");
    let tile = add(&mut dom, doc, "div");
    let (attempt, _) = dom
        .bind_parsed_image(&batch, img, &base(), "tile")
        .unwrap()
        .unwrap();
    dom.complete_image(&attempt, Some(picture(2)));
    background(&mut dom, tile, &["https://example.test/a/fresh"]);
    let fresh = dom.reconcile_backgrounds(doc, [(tile, 0)]);
    assert!(!fresh.repaint);
    assert_eq!(fresh.pending.len(), 1);
    assert!(dom.reconcile_backgrounds(doc, []).repaint);
    background(&mut dom, tile, &["https://example.test/a/tile"]);
    let shared = dom.reconcile_backgrounds(doc, [(tile, 0)]);
    assert!(shared.repaint);
    assert!(shared.pending.is_empty());
    assert!(!dom.reconcile_backgrounds(doc, [(tile, 0)]).repaint);
    assert_eq!(
        dom.background_source(tile).image(0).unwrap().pixels.data(),
        &[2; 4]
    );
}

thread_local! {
    pub(super) static CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn live_background_failed_generations_have_linear_paint_cost() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let url = base().base().clone();
    let mut nodes = Vec::new();
    for _ in 0..1000 {
        let node = add(&mut dom, doc, "div");
        let computed = Arc::new(url.clone());
        let source = NewSource::Computed(&computed);
        let (binding, new) = dom.bind_image(doc, (node, None), source, &url);
        assert!(new);
        dom.complete_image(&binding.attempt, None);
        nodes.push((node, binding.attempt));
    }
    CHECKS.set(0);
    for (node, attempt) in &nodes {
        assert!(dom.resolve_image((*node, None), attempt).is_none());
    }
    assert!(CHECKS.get() <= nodes.len(), "{} comparisons", CHECKS.get());
}

/// The batch, and not the base allocation, tells whose failure a source shares.
#[test]
fn a_failure_is_shared_by_the_batch_whatever_the_base() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let [first, other_base, next_batch] = std::array::from_fn(|_| add(&mut dom, doc, "img"));
    let base = base();
    let parent = environment("https://example.test/");
    let failed_rows = |dom: &EcsDom| {
        let table = dom.world().get::<&DocumentImages>(doc).unwrap();
        (table.failed.len(), table.cohorts.len())
    };

    let batch = ParsedImageBatch::new(doc);
    let work = dom.bind_parsed_image(&batch, first, &base, "tile").unwrap();
    dom.complete_image(&work.unwrap().0, None);
    let joined = dom.bind_parsed_image(&batch, other_base, &parent, "a/tile");
    assert!(joined.unwrap().is_none());
    assert_eq!(failed_rows(&dom), (1, 1));

    let batch = ParsedImageBatch::new(doc);
    let again = dom.bind_parsed_image(&batch, next_batch, &base, "tile");
    assert!(again.unwrap().is_some());

    dom.release_parsed(first);
    assert_eq!(failed_rows(&dom), (1, 1));
    dom.release_parsed(other_base);
    assert_eq!(failed_rows(&dom), (0, 0));
}

#[test]
fn only_html_img_registers_a_parsed_image() {
    use crate::{Namespace, NewNodeOwner};
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let batch = ParsedImageBatch::new(doc);
    let base = base();
    for ns in [Namespace::Svg, Namespace::MathMl] {
        let foreign = dom.create_element_ns("img", ns, Attributes::default(), NewNodeOwner::NONE);
        assert!(dom.append_child(doc, foreign));
        assert_eq!(dom.node_document(foreign), Some(doc));
        assert_eq!(dom.namespace_of(foreign).uri(), ns.uri());
        assert!(dom
            .bind_parsed_image(&batch, foreign, &base, "tile")
            .unwrap()
            .is_none());
        assert!(dom.world().get::<&ImageRef>(foreign).is_err());
    }
    let img = add(&mut dom, doc, "img");
    assert!(dom
        .bind_parsed_image(&batch, img, &base, "tile")
        .unwrap()
        .is_some());
    assert!(dom.world().get::<&ImageRef>(img).is_ok());
}

/// A document with two images, a batch for it, and an environment in Shift_JIS.
fn shift_jis_images() -> (EcsDom, [Entity; 2], ParsedImageBatch, Arc<UrlEnvironment>) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let images = std::array::from_fn(|_| add(&mut dom, doc, "img"));
    let base = Url::parse("https://example.test/").unwrap();
    let encoding = crate::DocumentEncoding::from_label("shift_jis").unwrap();
    let environment = Arc::new(UrlEnvironment::new(base, encoding));
    (dom, images, ParsedImageBatch::new(doc), environment)
}

#[test]
fn one_reference_twice_is_one_request_in_the_encoding_of_the_document() {
    let (mut dom, [first, second], batch, environment) = shift_jis_images();
    let mut bind = |node| {
        dom.bind_parsed_image(&batch, node, &environment, "/p?あ")
            .unwrap()
    };
    let (_, url) = bind(first).unwrap();
    assert_eq!(url.as_str(), "https://example.test/p?%82%A0");
    assert!(bind(second).is_none());
}

#[test]
fn one_reference_again_after_its_failure_is_no_request_in_the_encoding_of_the_document() {
    let (mut dom, [first, second], batch, environment) = shift_jis_images();
    let work = dom.bind_parsed_image(&batch, first, &environment, "/p?あ");
    dom.complete_image(&work.unwrap().unwrap().0, None);
    let again = dom.bind_parsed_image(&batch, second, &environment, "/p?あ");
    assert!(again.unwrap().is_none());
}

#[test]
fn visited_slots_replace_pixels_without_releasing_absent_slots() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let row = add(&mut dom, doc, "div");
    let a = "https://example.test/a";
    let b = "https://example.test/b";
    background(&mut dom, row, &[a, b]);
    let first = dom.reconcile_visited_backgrounds(doc, [(row, 0), (row, 1)], &[row]);
    assert_eq!(first.pending.len(), 2);
    dom.complete_image(&first.pending[0].0, Some(picture(1)));
    assert!(dom.background_source(row).image(0).is_some());
    background(&mut dom, row, &["https://example.test/c", b]);
    let changed = dom.reconcile_visited_backgrounds(doc, [(row, 0)], &[]);
    assert!(changed.repaint && changed.released.is_empty());
    assert_eq!(changed.pending.len(), 1);
    assert!(dom.background_source(row).image(0).is_none());
    let full = dom.reconcile_backgrounds(doc, [(row, 0)]);
    assert!(full.pending.is_empty());
    assert_eq!(full.released.len(), 1);
    assert!(full.released[0].matches(&first.pending[1].0));
}
