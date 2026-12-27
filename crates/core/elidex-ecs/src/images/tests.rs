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

fn base() -> Arc<Url> {
    Arc::new(Url::parse("https://example.test/a/").unwrap())
}

#[test]
fn collision_does_not_alias_distinct_urls() {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let mut table = DocumentImages::default();
    let base = base();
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
        let url = base.join(src).unwrap();
        assert_eq!(table.bind(document, user, &base, src, &url, 0).1, new);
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
        dom.bind_parsed_image(&ParsedImageBatch::new(doc, &base), img, src)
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
        .bind_parsed_image(&ParsedImageBatch::new(doc, &base()), pending, "pending")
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
    for node in [canvas, img] {
        dom.world_mut().insert_one(node, picture(1)).unwrap();
    }
    assert!(dom.image_dimensions(img).is_none());
    assert!(dom.image_for_paint(img).is_none());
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
    let batch = ParsedImageBatch::new(doc, &base());
    let (first, _) = dom
        .bind_parsed_image(&batch, first_img, "tile")
        .unwrap()
        .unwrap();
    assert!(dom
        .bind_parsed_image(&batch, joined, "./tile")
        .unwrap()
        .is_none());
    dom.complete_image(&first, None);
    assert!(dom
        .bind_parsed_image(&batch, late, "tile")
        .unwrap()
        .is_none());
    let retry = ParsedImageBatch::new(doc, &base());
    let (work, _) = dom
        .bind_parsed_image(&retry, retried, "tile")
        .unwrap()
        .unwrap();
    let other = ParsedImageBatch::new(doc, &base().join("../b/").unwrap());
    let (separate, _) = dom
        .bind_parsed_image(&other, distinct, "tile")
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
    let batch = ParsedImageBatch::new(doc, &base());
    let (attempt, _) = dom.bind_parsed_image(&batch, moved, "a").unwrap().unwrap();
    assert!(dom
        .bind_parsed_image(&batch, stayed, "./a")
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
        let batch = ParsedImageBatch::new(doc, &base());
        let (attempt, _) = dom.bind_parsed_image(&batch, img, "a").unwrap().unwrap();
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
