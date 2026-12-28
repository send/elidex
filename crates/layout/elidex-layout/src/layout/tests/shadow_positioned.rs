//! CSS Shadow 1 §4.1 and CSS 2 §9.4.3: layout follows the flat tree.
use super::*;
use elidex_ecs::{PseudoElementMarker, ShadowRootMode};
use elidex_plugin::Position;
use positioned::collect_positioned_descendants;

fn style(position: Position) -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        position,
        width: Dimension::Length(40.),
        height: Dimension::Length(20.),
        left: Dimension::Length(0.),
        top: Dimension::Length(0.),
        ..Default::default()
    }
}

fn add(dom: &mut EcsDom, parent: Entity, tag: &str, style: ComputedStyle) -> Entity {
    let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, node));
    dom.world_mut().insert_one(node, style).unwrap();
    node
}

fn host() -> (EcsDom, Entity) {
    let (mut dom, _, _, body) = build_styled_dom();
    let mut relative = style(Position::Relative);
    relative.left = Dimension::Length(17.);
    relative.top = Dimension::Length(11.);
    let host = add(&mut dom, body, "div", relative);
    (dom, host)
}

fn layout(dom: &mut EcsDom) {
    dom.prepare_slot_projections();
    layout_tree(dom, Size::new(400., 400.), &FontDatabase::new());
}

fn origin(dom: &EcsDom, node: Entity) -> Option<Point> {
    dom.world()
        .get::<&LayoutBox>(node)
        .ok()
        .map(|b| b.content.origin)
}

#[test]
fn relative_host_moves_shadow_flow() {
    let (mut dom, host) = host();
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let block = add(&mut dom, root, "div", style(Position::Static));
    layout(&mut dom);
    assert_eq!(origin(&dom, host), Some(Point::new(25., 19.)));
    assert_eq!(origin(&dom, block), origin(&dom, host));
}

#[test]
fn shadow_absolute_and_fixed_are_collected() {
    let (mut dom, host) = host();
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let abs = add(&mut dom, root, "div", style(Position::Absolute));
    let fixed = add(&mut dom, root, "div", style(Position::Fixed));
    layout(&mut dom);
    assert_eq!(origin(&dom, abs), origin(&dom, host));
    assert_eq!(
        collect_positioned_descendants(&dom, host),
        (vec![abs], vec![fixed])
    );
}

#[test]
fn unassigned_light_box_disappears() {
    let (mut dom, host) = host();
    let light = add(&mut dom, host, "div", style(Position::Absolute));
    layout(&mut dom);
    assert!(origin(&dom, light).is_some());
    dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    layout(&mut dom);
    assert_eq!(origin(&dom, light), None);
}

#[test]
fn suppressing_and_restoring_a_slot_removes_and_replaces_its_absolute_box() {
    let (mut dom, host) = host();
    let light = add(&mut dom, host, "div", style(Position::Absolute));
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = add(&mut dom, root, "slot", style(Position::Static));
    let mut placed = Vec::new();
    for display in [Display::Contents, Display::None, Display::Contents] {
        dom.world_mut()
            .get::<&mut ComputedStyle>(slot)
            .unwrap()
            .display = display;
        layout(&mut dom);
        placed.push(origin(&dom, light).is_some());
    }
    assert_eq!(placed, [true, false, true]);
}

fn generated(dom: &mut EcsDom, owner: Entity, before: bool) -> Entity {
    let node = dom.create_text_ownerless_fixture("");
    let marker = if before {
        PseudoElementMarker::Before
    } else {
        PseudoElementMarker::After
    };
    dom.world_mut()
        .insert(node, (marker, style(Position::Absolute)))
        .unwrap();
    if let Some(first) = dom.get_first_child(owner).filter(|_| before) {
        assert!(dom.insert_before(owner, node, first));
    } else {
        assert!(dom.append_child(owner, node));
    }
    node
}

#[test]
fn positioned_host_before_keeps_its_box() {
    let (mut dom, host) = host();
    dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let before = generated(&mut dom, host, true);
    layout(&mut dom);
    assert!(origin(&dom, before).is_some());
    assert_eq!(origin(&dom, before), origin(&dom, host));
}

// CSS Pseudo 4 §4.1. A single generated child can be either side.
#[derive(Clone, Copy, Debug)]
enum Owner {
    Host,
    Slot,
    Ordinary,
}

fn check_order(kind: Owner) {
    for (before, after) in [(false, true), (true, false), (true, true)] {
        let (mut dom, host) = host();
        let (owner, content) = match kind {
            Owner::Host => (host, dom.attach_shadow(host, ShadowRootMode::Open).unwrap()),
            Owner::Slot => {
                let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
                (add(&mut dom, root, "slot", style(Position::Static)), host)
            }
            Owner::Ordinary => (host, host),
        };
        let mut expected = Vec::new();
        if before {
            expected.push(generated(&mut dom, owner, true));
        }
        expected.push(add(&mut dom, content, "div", style(Position::Absolute)));
        if after {
            expected.push(generated(&mut dom, owner, false));
        }
        dom.prepare_slot_projections();
        assert_eq!(
            collect_positioned_descendants(&dom, owner).0,
            expected,
            "{kind:?}, before={before}, after={after}"
        );
    }
}

#[test]
fn host_pair_order() {
    check_order(Owner::Host);
}

#[test]
fn assigned_slot_pair_order() {
    check_order(Owner::Slot);
}

#[test]
fn ordinary_pair_appears_once() {
    check_order(Owner::Ordinary);
}

#[test]
fn a_slotted_inner_host_reaches_the_outer_shadow_containing_block() {
    let (mut dom, outer) = host();
    let root = dom.attach_shadow(outer, ShadowRootMode::Open).unwrap();
    let owner = add(&mut dom, root, "div", style(Position::Relative));
    add(&mut dom, owner, "slot", style(Position::Static));
    let inner = add(&mut dom, outer, "div", style(Position::Static));
    let nested = dom.attach_shadow(inner, ShadowRootMode::Open).unwrap();
    let absolute = add(&mut dom, nested, "div", style(Position::Absolute));
    dom.prepare_slot_projections();
    assert_eq!(positioned::containing_box_of(&dom, absolute), Some(owner));
    layout(&mut dom);
    assert!(origin(&dom, owner).is_some());
    assert_eq!(origin(&dom, absolute), origin(&dom, owner));
}

#[test]
fn positioned_edges_round_trip_through_the_containing_box_walk() {
    let (mut dom, outer) = host();
    let root = dom.attach_shadow(outer, ShadowRootMode::Open).unwrap();
    let ordinary = add(&mut dom, root, "div", style(Position::Static));
    let assigned = add(&mut dom, ordinary, "slot", style(Position::Static));
    // The first default slot takes the inner host. The second shows fallback.
    let fallback = add(&mut dom, ordinary, "slot", style(Position::Static));
    let inner = add(&mut dom, outer, "div", style(Position::Static));
    let nested = dom.attach_shadow(inner, ShadowRootMode::Closed).unwrap();
    let leaf = add(&mut dom, nested, "span", style(Position::Static));
    let spare = add(&mut dom, fallback, "span", style(Position::Static));
    let mut cases = [
        (outer, vec![ordinary]),
        (ordinary, vec![assigned, fallback]),
        (assigned, vec![inner]),
        (fallback, vec![spare]),
        (inner, vec![leaf]),
    ];
    for (parent, children) in &mut cases {
        let before = generated(&mut dom, *parent, true);
        let after = generated(&mut dom, *parent, false);
        children.insert(0, before);
        children.push(after);
    }
    dom.prepare_slot_projections();
    for (parent, expected) in cases {
        let children: Vec<_> = positioned::positioned_children(&dom, parent).collect();
        assert_eq!(children, expected);
        for child in children {
            // None of these ancestors is transformed, so the first step is visible.
            let mut ancestors =
                positioned::nodes_inside_containing_box(&dom, child, Position::Fixed);
            assert_eq!(ancestors.next(), Some(parent));
        }
    }
}
