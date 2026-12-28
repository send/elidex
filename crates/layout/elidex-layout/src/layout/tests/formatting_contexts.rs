//! What each `display` value gives, with and without columns, on an ordinary box and on a
//! replaced one: the layout of `dispatch_layout_child` and the size of the measure
//! (`docs/plans/2026-12-intrinsic-entry-pr.md`, §4.2 and §6). The values are a record of what
//! the engine does, taken before layout and the measure shared one classification. The rows
//! where the two sides differ (`contents`, a replaced flex, grid or table) are
//! defects or unreachable, as that section says; a change of one of them is a change of
//! behaviour, not a repair of this file.

use super::*;
use elidex_ecs::{AnonymousTableMarker, ImageData};
use elidex_layout_block::intrinsic::compute_intrinsic_sizes;
use elidex_layout_block::LayoutEnv;
use elidex_plugin::{GridTrackList, MulticolInfo, TrackSize};

/// What one box gave.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Outcome {
    /// The content size that layout returned.
    size: (f32, f32),
    /// Whether the box has a `LayoutBox`.
    boxed: bool,
    /// The second child's offset from the first, where layout placed them.
    step: Option<(f32, f32)>,
    /// Whether the first child got an anonymous table parent.
    wrapped: bool,
    /// Whether the box has `MulticolInfo`.
    columns: bool,
    /// Min-content and max-content, asked before any layout.
    measure: (f32, f32),
}

const BLOCK: Outcome = Outcome {
    size: (200., 30.),
    boxed: true,
    step: Some((0., 10.)),
    wrapped: false,
    columns: false,
    measure: (50., 50.),
};
/// Two balanced columns of 96.5; the height is that of the taller child.
const MULTICOL: Outcome = Outcome {
    size: (200., 20.),
    step: Some((103.5, 0.)),
    columns: true,
    // The two columns of 50 and their gap of 7.
    measure: (107., 107.),
    ..BLOCK
};
const FLEX: Outcome = Outcome {
    size: (200., 20.),
    step: Some((37., 0.)),
    measure: (87., 87.),
    ..BLOCK
};
const GRID: Outcome = Outcome {
    size: (200., 20.),
    step: Some((18., 0.)),
    measure: (31., 31.),
    ..BLOCK
};
/// An auto-width table fills its container (`#11-auto-width-table-fills-container`). The
/// measure runs table fixup, so the children are in a cell when it is asked.
const TABLE: Outcome = Outcome {
    size: (200., 30.),
    wrapped: true,
    measure: (50., 50.),
    ..BLOCK
};
const CONTENTS: Outcome = Outcome {
    size: (0., 0.),
    boxed: false,
    step: None,
    ..BLOCK
};
/// A picture in the block formatter: its natural size, and nothing below it laid out.
const PICTURE: Outcome = Outcome {
    size: (60., 30.),
    step: None,
    measure: (60., 60.),
    ..BLOCK
};

/// `outcome` with the content width that an inline-level box is fitted to.
const fn fitted(outcome: Outcome, width: f32) -> Outcome {
    Outcome {
        size: (width, outcome.size.1),
        ..outcome
    }
}

/// `outcome` with the second child `inline` to the right of the first.
const fn stepped(outcome: Outcome, inline: f32) -> Outcome {
    Outcome {
        step: Some((inline, 0.)),
        ..outcome
    }
}

/// `outcome` on a box with a picture, which the measure answers with the natural size.
const fn picture(outcome: Outcome) -> Outcome {
    Outcome {
        measure: (60., 60.),
        ..outcome
    }
}

/// Per value: plain, with columns, with a picture, with both.
const EXPECTED: [(Display, [Outcome; 4]); 20] = [
    (Display::Inline, [BLOCK, BLOCK, PICTURE, PICTURE]),
    (
        Display::Block,
        [BLOCK, MULTICOL, PICTURE, picture(MULTICOL)],
    ),
    (
        Display::InlineBlock,
        [
            fitted(BLOCK, 50.),
            stepped(fitted(MULTICOL, 107.), 57.),
            PICTURE,
            stepped(fitted(picture(MULTICOL), 60.), 33.5),
        ],
    ),
    (Display::None, [BLOCK, BLOCK, PICTURE, PICTURE]),
    (Display::Flex, [FLEX, FLEX, picture(FLEX), picture(FLEX)]),
    (
        Display::InlineFlex,
        [
            fitted(FLEX, 87.),
            fitted(FLEX, 87.),
            // The items shrink to 60.
            stepped(fitted(picture(FLEX), 60.), 26.875),
            // The items shrink to 60.
            stepped(fitted(picture(FLEX), 60.), 26.875),
        ],
    ),
    (
        Display::ListItem,
        [BLOCK, MULTICOL, PICTURE, picture(MULTICOL)],
    ),
    (Display::Grid, [GRID, GRID, picture(GRID), picture(GRID)]),
    (
        Display::InlineGrid,
        [
            fitted(GRID, 31.),
            fitted(GRID, 31.),
            fitted(picture(GRID), 60.),
            fitted(picture(GRID), 60.),
        ],
    ),
    (
        Display::Table,
        [TABLE, TABLE, picture(TABLE), picture(TABLE)],
    ),
    (
        Display::InlineTable,
        [
            fitted(TABLE, 50.),
            fitted(TABLE, 50.),
            fitted(picture(TABLE), 60.),
            fitted(picture(TABLE), 60.),
        ],
    ),
    (
        Display::TableCaption,
        [BLOCK, MULTICOL, PICTURE, picture(MULTICOL)],
    ),
    (Display::TableRow, [BLOCK, BLOCK, PICTURE, PICTURE]),
    (
        Display::TableCell,
        [BLOCK, MULTICOL, PICTURE, picture(MULTICOL)],
    ),
    (Display::TableRowGroup, [BLOCK, BLOCK, PICTURE, PICTURE]),
    (Display::TableHeaderGroup, [BLOCK, BLOCK, PICTURE, PICTURE]),
    (Display::TableFooterGroup, [BLOCK, BLOCK, PICTURE, PICTURE]),
    (Display::TableColumn, [BLOCK, BLOCK, PICTURE, PICTURE]),
    (Display::TableColumnGroup, [BLOCK, BLOCK, PICTURE, PICTURE]),
    (
        Display::Contents,
        [CONTENTS, CONTENTS, picture(CONTENTS), picture(CONTENTS)],
    ),
];

/// The box, holding a 30×10 and a 50×20 block.
fn build(display: Display, columns: bool, replaced: bool) -> (EcsDom, Entity, [Entity; 2]) {
    let mut dom = EcsDom::new();
    let mut add = |style: ComputedStyle| {
        let node = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.world_mut().insert_one(node, style).unwrap();
        node
    };
    let owner = add(ComputedStyle {
        display,
        column_count: columns.then_some(2),
        column_gap: elidex_plugin::Gap::Value(Dimension::Length(7.)),
        grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
            TrackSize::Length(11.),
            TrackSize::Length(13.),
        ])),
        ..Default::default()
    });
    let children = [(30., 10.), (50., 20.)].map(|(width, height)| {
        add(ComputedStyle {
            display: Display::Block,
            width: Dimension::Length(width),
            height: Dimension::Length(height),
            ..Default::default()
        })
    });
    for child in children {
        assert!(dom.append_child(owner, child));
    }
    if replaced {
        let image = ImageData {
            width: 60,
            height: 30,
            pixels: vec![0; 60 * 30 * 4].into(),
        };
        dom.set_image_fixture(owner, Some(image));
    }
    (dom, owner, children)
}

fn outcome(display: Display, columns: bool, replaced: bool) -> Outcome {
    let fonts = FontDatabase::new();
    let containing = CssSize::width_only(200.);
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::horizontal(containing),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing,
        offset: Point::ZERO,
        font_db: &fonts,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        is_probe: false,
    };
    // Layout runs table fixup, which changes the answer for a table: measure another DOM.
    let (mut dom, owner, _) = build(display, columns, replaced);
    let env = LayoutEnv::from_input(&input, DISPATCH);
    let sizes = compute_intrinsic_sizes(&mut dom, owner, &env);

    let (mut dom, owner, children) = build(display, columns, replaced);
    let size = dispatch_layout_child(&mut dom, owner, &input)
        .layout_box
        .content
        .size;
    let origin = |node| {
        let lb = dom.world().get::<&LayoutBox>(node).ok()?;
        Some(lb.content.origin)
    };
    let step = origin(children[0]).zip(origin(children[1]));
    let parent = dom.get_parent(children[0]).unwrap();
    let boxed = dom.world().get::<&LayoutBox>(owner).is_ok();
    let wrapped = dom.world().get::<&AnonymousTableMarker>(parent).is_ok();
    let columns = dom.world().get::<&MulticolInfo>(owner).is_ok();
    Outcome {
        size: (size.width, size.height),
        boxed,
        step: step.map(|(first, second)| (second.x - first.x, second.y - first.y)),
        wrapped,
        columns,
        measure: (sizes.min_content, sizes.max_content),
    }
}

#[test]
fn every_display_value_keeps_its_layout_and_its_measure() {
    let mut wrong = Vec::new();
    for (display, expected) in EXPECTED {
        let cases = [(false, false), (true, false), (false, true), (true, true)];
        for ((columns, replaced), want) in cases.into_iter().zip(expected) {
            let got = outcome(display, columns, replaced);
            if got != want {
                wrong.push(format!(
                    "{display:?}, columns {columns}, picture {replaced}:\n   got {got:?}\n  want {want:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
