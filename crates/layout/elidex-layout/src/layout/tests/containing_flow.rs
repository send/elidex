//! The writing mode and direction in the percentage basis a box is given: those of its
//! containing block, with the principal direction for the initial containing block and the
//! root element (CSS Writing Modes 4 §§8, 8.1).

use super::*;
use elidex_plugin::{ColumnSpan, Direction, Float, WritingMode};

thread_local! {
    /// The box under observation, and each flow its dispatches gave it.
    static WATCHED: std::cell::Cell<Option<Entity>> = const { std::cell::Cell::new(None) };
    static FLOWS: std::cell::RefCell<Vec<WritingModeContext>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub(in crate::layout) fn record(entity: Entity, input: &LayoutInput<'_>) {
    if WATCHED.get() == Some(entity) {
        FLOWS.with_borrow_mut(|flows| flows.push(input.basis.flow));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Medium {
    Screen,
    Paged,
}

/// The flow of the basis that `entity` gets, the same in every dispatch of it, probes too.
fn given_flow(dom: &mut EcsDom, entity: Entity, medium: Medium) -> WritingModeContext {
    WATCHED.set(Some(entity));
    FLOWS.with_borrow_mut(Vec::clear);
    let fonts = FontDatabase::new();
    match medium {
        Medium::Screen => layout_tree(dom, Size::new(400., 300.), &fonts),
        Medium::Paged => {
            let pages = super::fragmentation::make_page_ctx(400., 300.);
            let _ = layout_paged(dom, &pages, &fonts);
        }
    }
    WATCHED.set(None);
    let flows = FLOWS.take();
    let first = *flows.first().expect("the box was laid out");
    assert!(flows.iter().all(|flow| *flow == first), "{flows:?}");
    first
}

fn block(direction: Direction) -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        direction,
        ..Default::default()
    }
}

fn add(dom: &mut EcsDom, parent: Entity, tag: &str, style: ComputedStyle) -> Entity {
    let entity = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, entity));
    dom.world_mut().insert_one(entity, style).unwrap();
    entity
}

/// A document with `html` and the `bodies`, each with one block child: the root element, the
/// last body and that body's child.
fn document(html: ComputedStyle, bodies: Vec<ComputedStyle>) -> (EcsDom, Entity, Entity, Entity) {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let html = add(&mut dom, document, "html", html);
    let mut last = None;
    for style in bodies {
        let child = block(style.direction);
        let body = add(&mut dom, html, "body", style);
        last = Some((body, add(&mut dom, body, "p", child)));
    }
    let (body, child) = last.expect("a body");
    (dom, html, body, child)
}

const LTR: Direction = Direction::Ltr;
const RTL: Direction = Direction::Rtl;

#[test]
fn the_root_and_the_initial_containing_block_have_the_principal_direction() {
    let hidden = |direction| ComputedStyle {
        display: Display::None,
        ..block(direction)
    };
    let contained = |direction| ComputedStyle {
        contain_stacking: true,
        ..block(direction)
    };
    for (name, html, bodies, principal) in [
        ("body rtl", block(LTR), vec![block(RTL)], RTL),
        ("html rtl", block(RTL), vec![block(LTR)], LTR),
        ("both rtl", block(RTL), vec![block(RTL)], RTL),
        ("body contained", block(LTR), vec![contained(RTL)], LTR),
        ("html contained", contained(LTR), vec![block(RTL)], LTR),
        (
            "first body hidden",
            block(LTR),
            vec![hidden(LTR), block(RTL)],
            RTL,
        ),
        (
            "only the first box counts",
            block(LTR),
            vec![block(RTL), block(LTR)],
            RTL,
        ),
        (
            "containment on the first box ends the search",
            block(LTR),
            vec![hidden(LTR), contained(RTL), block(RTL)],
            LTR,
        ),
    ] {
        let own = bodies.last().unwrap().direction;
        for medium in [Medium::Screen, Medium::Paged] {
            let (mut dom, html, body, child) = document(html.clone(), bodies.clone());
            let mut given = |entity| given_flow(&mut dom, entity, medium).direction;
            assert_eq!(given(html), principal, "{name}: html, {medium:?}");
            assert_eq!(given(body), principal, "{name}: body, {medium:?}");
            assert_eq!(given(child), own, "{name}: child, {medium:?}");
        }
    }
}

#[test]
fn a_root_without_a_displayed_body_has_its_own_direction() {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let html = add(&mut dom, document, "html", block(RTL));
    let hidden = ComputedStyle {
        display: Display::None,
        ..block(LTR)
    };
    add(&mut dom, html, "body", hidden);
    let other = add(&mut dom, html, "div", block(LTR));
    for medium in [Medium::Screen, Medium::Paged] {
        assert_eq!(given_flow(&mut dom, html, medium).direction, RTL);
        assert_eq!(given_flow(&mut dom, other, medium).direction, RTL);
    }
}

/// `#11-root-used-writing-mode`: the mode the root element hands down is its computed one.
#[test]
fn the_root_hands_down_its_own_mode_with_the_principal_direction() {
    let html = ComputedStyle {
        writing_mode: WritingMode::VerticalLr,
        ..block(LTR)
    };
    let (mut dom, html, body, _) = document(html, vec![block(RTL)]);
    assert_eq!(
        given_flow(&mut dom, html, Medium::Screen),
        WritingModeContext::new(WritingMode::HorizontalTb, RTL)
    );
    assert_eq!(
        given_flow(&mut dom, body, Medium::Screen),
        WritingModeContext::new(WritingMode::VerticalLr, RTL)
    );
}

/// The styles of a container and of the box in it, as `(container, between, child)`: `between`
/// are the boxes from the one to the other.
type Case = (
    &'static str,
    ComputedStyle,
    Vec<ComputedStyle>,
    ComputedStyle,
);

/// The direction of a case's boxes other than the container.
fn opposite(direction: Direction) -> Direction {
    if direction == LTR {
        RTL
    } else {
        LTR
    }
}

fn styled(display: Display, direction: Direction) -> ComputedStyle {
    ComputedStyle {
        display,
        ..block(direction)
    }
}

/// Every way a box gets its basis: one case for each.
fn formatter_cases(direction: Direction) -> Vec<Case> {
    let mut cases = in_flow_cases(direction);
    cases.extend(positioned_cases(direction));
    cases.extend(measured_cases(direction));
    cases
}

/// Formatters, floats and atomic inlines.
fn in_flow_cases(direction: Direction) -> Vec<Case> {
    let own = |display| styled(display, direction);
    let inner = |display| styled(display, opposite(direction));
    let columns = ComputedStyle {
        column_count: Some(2),
        ..own(Display::Block)
    };
    vec![
        ("block", own(Display::Block), vec![], inner(Display::Block)),
        (
            "flex item",
            own(Display::Flex),
            vec![],
            inner(Display::Block),
        ),
        (
            "grid item",
            own(Display::Grid),
            vec![],
            inner(Display::Block),
        ),
        (
            "cell",
            own(Display::Table),
            vec![inner(Display::TableRow)],
            inner(Display::TableCell),
        ),
        (
            "caption",
            own(Display::Table),
            vec![],
            inner(Display::TableCaption),
        ),
        (
            "column content",
            columns.clone(),
            vec![],
            inner(Display::Block),
        ),
        (
            "spanner",
            columns,
            vec![],
            ComputedStyle {
                column_span: ColumnSpan::All,
                ..inner(Display::Block)
            },
        ),
        (
            "float",
            own(Display::Block),
            vec![],
            ComputedStyle {
                float: Float::Left,
                ..inner(Display::Block)
            },
        ),
        (
            "atomic inline",
            own(Display::Block),
            vec![inner(Display::Inline)],
            inner(Display::InlineBlock),
        ),
    ]
}

/// Positioned boxes, whose containing block is not their parent.
fn positioned_cases(direction: Direction) -> Vec<Case> {
    let own = |display| styled(display, direction);
    let inner = |display| styled(display, opposite(direction));
    vec![
        (
            "absolute",
            ComputedStyle {
                position: Position::Relative,
                ..own(Display::Block)
            },
            vec![inner(Display::Block)],
            ComputedStyle {
                position: Position::Absolute,
                ..inner(Display::Block)
            },
        ),
        (
            "absolute in a grid",
            ComputedStyle {
                position: Position::Relative,
                ..own(Display::Grid)
            },
            vec![],
            ComputedStyle {
                position: Position::Absolute,
                ..inner(Display::Block)
            },
        ),
        (
            "fixed under a transform",
            ComputedStyle {
                has_transform: true,
                ..own(Display::Block)
            },
            vec![inner(Display::Block)],
            ComputedStyle {
                position: Position::Fixed,
                ..inner(Display::Block)
            },
        ),
    ]
}

/// The probe layout of an orthogonal child, which the measure of its container runs.
fn measured_cases(direction: Direction) -> Vec<Case> {
    let own = |display| styled(display, direction);
    let inner = |display| styled(display, opposite(direction));
    let vertical = ComputedStyle {
        writing_mode: WritingMode::VerticalLr,
        ..inner(Display::Block)
    };
    vec![
        // The width of an auto float is a measure, which lays out an orthogonal child.
        (
            "orthogonal child of a measured block",
            ComputedStyle {
                float: Float::Left,
                ..own(Display::Block)
            },
            vec![],
            vertical.clone(),
        ),
        (
            "orthogonal child of a measured flex container",
            own(Display::InlineFlex),
            vec![],
            vertical.clone(),
        ),
        (
            "orthogonal child of a measured grid",
            own(Display::InlineGrid),
            vec![],
            vertical,
        ),
    ]
}

fn nest(dom: &mut EcsDom, mut parent: Entity, between: Vec<ComputedStyle>) -> Entity {
    for style in between {
        parent = add(dom, parent, "div", style);
    }
    parent
}

#[test]
fn every_formatter_hands_its_children_its_own_direction() {
    for direction in [LTR, RTL] {
        for (name, container, between, child) in formatter_cases(direction) {
            // The principal direction is the opposite one, so it cannot stand in either.
            let body = block(child.direction);
            let (mut dom, _, body, _) = document(body.clone(), vec![body]);
            let container = add(&mut dom, body, "div", container);
            let parent = nest(&mut dom, container, between);
            let child = add(&mut dom, parent, "div", child);
            assert_eq!(
                given_flow(&mut dom, child, Medium::Screen),
                WritingModeContext::new(WritingMode::HorizontalTb, direction),
                "{name}"
            );
        }
    }
}

/// The same with the root element as the container: its children get the body's direction,
/// which is also the principal one, not the computed one of the root element.
#[test]
fn every_formatter_hands_down_the_principal_direction_for_the_root_element() {
    for direction in [LTR, RTL] {
        for (name, container, between, child) in formatter_cases(direction) {
            let principal = child.direction;
            let table = container.display == Display::Table;
            let mut dom = EcsDom::new();
            let document = dom.create_document_root();
            let html = add(&mut dom, document, "html", container);
            // The body takes no part in the case. In a table it is a caption: fixup wraps any
            // other box, in the DOM tree, and the principal mode and direction no longer find
            // it there (`#11-render-constructs-in-dom-tree`).
            let body = if table {
                ComputedStyle {
                    display: Display::TableCaption,
                    ..block(principal)
                }
            } else {
                ComputedStyle {
                    position: Position::Absolute,
                    ..block(principal)
                }
            };
            add(&mut dom, html, "body", body);
            let parent = nest(&mut dom, html, between);
            let child = add(&mut dom, parent, "div", child);
            assert_eq!(
                given_flow(&mut dom, child, Medium::Screen),
                WritingModeContext::new(WritingMode::HorizontalTb, principal),
                "{name}"
            );
        }
    }
}

#[test]
fn a_fixed_box_gets_the_principal_direction() {
    for principal in [LTR, RTL] {
        let other = opposite(principal);
        for display in [Display::Block, Display::Grid] {
            let (mut dom, _, body, _) = document(block(other), vec![block(principal)]);
            let container = ComputedStyle {
                position: Position::Relative,
                display,
                ..block(other)
            };
            let container = add(&mut dom, body, "div", container);
            let fixed = ComputedStyle {
                position: Position::Fixed,
                ..block(other)
            };
            let fixed = add(&mut dom, container, "div", fixed);
            for medium in [Medium::Screen, Medium::Paged] {
                assert_eq!(
                    given_flow(&mut dom, fixed, medium).direction,
                    principal,
                    "{display:?}, {medium:?}"
                );
            }
        }
    }
}
