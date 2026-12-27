//! Render fragment-walk of the multicol box store (terminal-Z C-1).
//!
//! These exercise the unified chrome+clip+content loop in [`super::super::walk`]:
//! a **consumable** mid-break IFC entity (store-flagged, the direct-child IFC
//! category) paints per-column chrome + per-column overflow clip + per-column
//! clipped content, while every other entity keeps the single-`LayoutBox` path
//! byte-for-byte. The store-recorded `consumable` flag — NOT box-fragment presence —
//! is the router signal (the scope guard, test
//! `nonconsumable_midbreak_uses_single_clip`).

use elidex_ecs::{BoxFragment, InlineFlow, InlineFlowLine, InlineFlowRun, InlineFragment};
use elidex_plugin::{
    BorderSide, BorderStyle, BoxDecorationBreak, ComputedStyle, CssColor, Display, EdgeSizes,
    LayoutBox, Overflow, Rect,
};

use super::*;
use crate::display_list::DisplayItem;

/// A zero-edges box fragment at column inline-offset `x` (so padding-box == content).
fn col_fragment(x: f32) -> BoxFragment {
    BoxFragment {
        content: Rect::new(x, 0.0, 100.0, 40.0),
        padding: EdgeSizes::default(),
        border: EdgeSizes::default(),
        margin: EdgeSizes::default(),
        first_baseline: None,
    }
}

/// All `PushClip` rects in display-list order.
fn push_clip_rects(dl: &crate::display_list::DisplayList) -> Vec<Rect> {
    dl.ungrouped_items()
        .filter_map(|i| match i {
            DisplayItem::PushClip { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

fn count<F: Fn(&DisplayItem) -> bool>(dl: &crate::display_list::DisplayList, pred: F) -> usize {
    dl.ungrouped_items().filter(|i| pred(i)).count()
}

/// Build a `clip`ped (or not) mid-break IFC `div` spanning two columns, with the
/// two box-store fragments flagged `consumable`, plus the converged two-column
/// `InlineFlow` on its text run-start. Returns `(dom, div)`.
fn make_consumable_midbreak(
    clip: bool,
    consumable: bool,
) -> (elidex_ecs::EcsDom, elidex_ecs::Entity) {
    let mut style = ComputedStyle {
        display: Display::Block,
        font_family: test_font_family_strings(),
        ..Default::default()
    };
    if clip {
        style.overflow_x = Overflow::Hidden;
    }
    // The entity's single (G11, last-column) LayoutBox — drives per-entity concerns;
    // the per-column store fragments drive the chrome+clip+content loop.
    let (mut dom, div) = setup_block_element(
        style,
        LayoutBox {
            content: Rect::new(150.0, 0.0, 100.0, 40.0),
            ..Default::default()
        },
    );

    // The two per-column box fragments (column 0 at x=0, column 1 at x=150).
    dom.fragment_tree_mut()
        .push_box(div, div, 0, col_fragment(0.0), consumable);
    dom.fragment_tree_mut()
        .push_box(div, div, 1, col_fragment(150.0), consumable);

    // The InlineFlow on the run-start text child: one line in each column, at the inline-start
    // of that column.
    let node = dom.create_text_ownerless_fixture("ab cd");
    let _ = dom.append_child(div, node);
    let line = |column, text: &str, inline_start| InlineFragment {
        generation: 0,
        column: Some(column),
        lines: vec![InlineFlowLine {
            block_start: 0.0,
            block_size: 20.0,
            justify_word_spacing: 0.0,
            runs: vec![InlineFlowRun::Text {
                entity: div,
                text: text.to_string(),
                inline_start,
            }],
        }],
    };
    let flow = InlineFlow {
        fragments: vec![line(0, "ab", 0.0), line(1, "cd", 150.0)],
    };
    let _ = dom.world_mut().insert_one(node, flow);
    (dom, div)
}

#[test]
fn consumable_midbreak_clipping_emits_a_clip_per_column() {
    // The #316 regression fixture: an `overflow:hidden` mid-break IFC must clip
    // PER COLUMN (css-multicol-1 §8.1), not once from the last-column box — else the
    // col-0 lines fall left of the last-column clip and vanish. C-1 pushes one clip
    // per store fragment, at that column's padding box.
    let (dom, _div) = make_consumable_midbreak(true, true);
    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);

    let clips = push_clip_rects(&dl);
    assert_eq!(
        clips.len(),
        2,
        "a clipping consumable mid-break entity pushes one clip per column, not one \
         last-column clip (got {clips:?})"
    );
    let xs: Vec<f32> = clips.iter().map(|r| r.origin.x).collect();
    assert!(
        xs.contains(&0.0) && xs.contains(&150.0),
        "the two clips are the two columns' padding boxes (x=0 and x=150), got {xs:?}"
    );
    // Clips are balanced.
    assert_eq!(
        count(&dl, |i| matches!(i, DisplayItem::PushClip { .. })),
        count(&dl, |i| matches!(i, DisplayItem::PopClip)),
        "every per-column PushClip is matched by a PopClip"
    );
    // Each line is emitted once, under the clip of its own column.
    assert_eq!(count(&dl, |i| matches!(i, DisplayItem::Text { .. })), 2);
}

#[test]
fn consumable_midbreak_nonclipping_emits_content_once_no_clip() {
    // Without `overflow:hidden` the per-column chrome still loops, but the content is
    // emitted ONCE (no clip), at the lines' baked absolute offsets — re-emitting it
    // per fragment with no clip would over-paint. (css-break-3 §5.4 row 3.)
    let (dom, _div) = make_consumable_midbreak(false, true);
    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);

    assert_eq!(
        push_clip_rects(&dl).len(),
        0,
        "a non-clipping mid-break entity pushes no clip"
    );
    // Two lines, emitted once total (not once-per-fragment).
    assert_eq!(
        count(&dl, |i| matches!(i, DisplayItem::Text { .. })),
        2,
        "the InlineFlow's two lines are emitted exactly once (no per-fragment re-emit \
         without a clip to disjoin them)"
    );
}

#[test]
fn nonconsumable_midbreak_uses_single_clip() {
    // The scope guard (§2.2): box-store fragments that are NOT flagged consumable
    // (a nested-block / deeper-IFC mid-break — box geometry, no per-column carrier)
    // must ride the single-`LayoutBox` arm, exactly as today — NOT the per-fragment
    // path. Box-fragment presence alone is not the router signal.
    let (dom, _div) = make_consumable_midbreak(true, false);
    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);

    let clips = push_clip_rects(&dl);
    assert_eq!(
        clips.len(),
        1,
        "a non-consumable entity clips once from its single LayoutBox (got {clips:?})"
    );
    assert_eq!(
        clips[0].origin.x, 150.0,
        "the single clip is the entity's LayoutBox padding box (last-column G11 box)"
    );
}

#[test]
fn single_box_overflow_hidden_unchanged_one_clip() {
    // N=1 byte-identity: a plain `overflow:hidden` block with NO store fragments uses
    // the single-iteration loop — exactly one clip at its LayoutBox padding box, as
    // before C-1.
    let (mut dom, div) = setup_block_element(
        ComputedStyle {
            display: Display::Block,
            overflow_x: Overflow::Hidden,
            font_family: test_font_family_strings(),
            ..Default::default()
        },
        LayoutBox {
            content: Rect::new(0.0, 0.0, 100.0, 40.0),
            ..Default::default()
        },
    );
    let node = dom.create_text_ownerless_fixture("hi");
    let _ = dom.append_child(div, node);
    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);

    assert_eq!(
        push_clip_rects(&dl).len(),
        1,
        "a non-fragmented overflow:hidden block pushes exactly one clip (N=1 path)"
    );
}

/// A 2px-border box fragment at column inline-offset `x`.
fn bordered_col_fragment(x: f32) -> BoxFragment {
    BoxFragment {
        content: Rect::new(x, 0.0, 100.0, 40.0),
        padding: EdgeSizes::default(),
        border: EdgeSizes::uniform(2.0),
        margin: EdgeSizes::default(),
        first_baseline: None,
    }
}

/// Build a non-clipping, fully-bordered consumable mid-break `div` spanning two
/// columns with the given `box-decoration-break`, paint it, and return the
/// border `SolidRect`s (transparent background ⇒ the only SolidRects are borders).
/// `container` puts the `div` in place and says whose columns they are.
fn bordered_midbreak_border_rects(
    decoration: BoxDecorationBreak,
    container: impl FnOnce(&mut elidex_ecs::EcsDom, elidex_ecs::Entity) -> elidex_ecs::Entity,
) -> Vec<Rect> {
    let side = BorderSide {
        width: 2.0,
        style: BorderStyle::Solid,
        color: CssColor::BLACK,
    };
    let (mut dom, div) = setup_block_element(
        ComputedStyle {
            display: Display::Block,
            font_family: test_font_family_strings(),
            border_top: side,
            border_right: side,
            border_bottom: side,
            border_left: side,
            box_decoration_break: decoration,
            ..Default::default()
        },
        LayoutBox {
            content: Rect::new(150.0, 0.0, 100.0, 40.0),
            border: EdgeSizes::uniform(2.0),
            ..Default::default()
        },
    );
    let container = container(&mut dom, div);
    dom.fragment_tree_mut()
        .push_box(div, container, 0, bordered_col_fragment(0.0), true);
    dom.fragment_tree_mut()
        .push_box(div, container, 1, bordered_col_fragment(150.0), true);
    let node = dom.create_text_ownerless_fixture("ab");
    let _ = dom.append_child(div, node);
    let flow = InlineFlow::single(
        0,
        vec![InlineFlowLine {
            block_start: 0.0,
            block_size: 20.0,
            justify_word_spacing: 0.0,
            runs: vec![InlineFlowRun::Text {
                entity: div,
                text: "ab".to_string(),
                inline_start: 0.0,
            }],
        }],
    );
    let _ = dom.world_mut().insert_one(node, flow);
    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);
    dl.ungrouped_items()
        .filter_map(|i| match i {
            DisplayItem::SolidRect { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

/// The fragments name the box whose columns they are in. Another box with a `MulticolInfo`
/// that is nearer going up the node tree does not count: one with `display: contents` that was
/// a multicol before, or the shadow host whose child is slotted into the container.
#[test]
fn slice_cuts_along_the_writing_mode_of_the_container() {
    use elidex_ecs::Attributes;
    use elidex_plugin::{
        MulticolInfo,
        WritingMode::{self, HorizontalTb, VerticalRl},
    };
    let info = |writing_mode: WritingMode| MulticolInfo {
        column_width: 100.0,
        column_gap: 50.0,
        writing_mode,
        segments: Vec::new(),
    };
    // How many borders are left and right ones, and how many are top and bottom ones.
    for (container_mode, nearer_mode, slotted, want) in [
        (HorizontalTb, VerticalRl, false, (4, 2)),
        (VerticalRl, HorizontalTb, false, (2, 4)),
        (HorizontalTb, VerticalRl, true, (4, 2)),
        (VerticalRl, HorizontalTb, true, (2, 4)),
    ] {
        let rects = bordered_midbreak_border_rects(BoxDecorationBreak::Slice, |dom, div| {
            let document = dom.get_parent(div).unwrap();
            let displayed = |display| ComputedStyle {
                display,
                ..Default::default()
            };
            let container = dom.create_element_ownerless_fixture("div", Attributes::default());
            let nearer = dom.create_element_ownerless_fixture("div", Attributes::default());
            if slotted {
                assert!(dom.append_child(document, nearer));
                let shadow = dom.attach_shadow(nearer, elidex_ecs::ShadowRootMode::Open);
                let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
                assert!(dom.append_child(shadow.unwrap(), container));
                assert!(dom.append_child(container, slot));
                let contents = displayed(Display::Contents);
                dom.world_mut().insert_one(slot, contents).unwrap();
            } else {
                assert!(dom.append_child(document, container));
                assert!(dom.append_child(container, nearer));
            }
            assert!(dom.append_child(nearer, div));
            dom.world_mut()
                .insert(container, (displayed(Display::Block), info(container_mode)))
                .unwrap();
            dom.world_mut()
                .insert(nearer, (displayed(Display::Contents), info(nearer_mode)))
                .unwrap();
            container
        });
        let upright = rects.iter().filter(|rect| rect.size.width == 2.0).count();
        assert_eq!(
            (upright, rects.len() - upright),
            want,
            "{container_mode:?} {slotted}"
        );
    }
}

#[test]
fn box_decoration_break_clone_vs_slice_per_column_chrome() {
    // css-break-3 §5.4: `slice` (default) inserts no border AT a break (the block-axis
    // edge of each column fragment is omitted), while `clone` paints the FULL border on
    // every fragment. For a 2-column mid-break box with 4 solid borders:
    //   - clone: 4 sides × 2 columns = 8 border rects
    //   - slice: each column omits one block-axis edge (col 0 the block-end, col 1 the
    //     block-start) ⇒ 3 sides × 2 = 6 border rects
    let clone_rects =
        bordered_midbreak_border_rects(BoxDecorationBreak::Cloned, |_, div| div).len();
    let slice_rects = bordered_midbreak_border_rects(BoxDecorationBreak::Slice, |_, div| div).len();
    assert_eq!(
        clone_rects, 8,
        "box-decoration-break: clone paints the full 4-side border on every column"
    );
    assert_eq!(
        slice_rects, 6,
        "box-decoration-break: slice omits the block-axis edge at each column break"
    );
    assert!(
        clone_rects > slice_rects,
        "clone (full per-fragment chrome) emits more border than slice (break edges omitted)"
    );
}

#[test]
fn a_broken_box_on_paper_has_a_clip_for_each_part() {
    use super::super::walk::{walk, PaintContext};
    let (dom, div) = make_consumable_midbreak(true, true);
    let font_db = elidex_text::FontDatabase::new();
    let mut dl = crate::display_list::DisplayList::default();
    let mut ctx = PaintContext {
        dom: &dom,
        font_db: &font_db,
        dl: &mut dl,
        caret_visible: false,
        scroll_offset: elidex_plugin::Vector::<f32>::ZERO,
        counter_state: elidex_style::counter::CounterState::new(),
        paged: true,
        uses: None,
        canvas_source: None,
        screen_root: None,
        expected_generation: None,
        continuation_entities: None,
        columns: super::super::columns::PaintColumns::default(),
        open: Vec::new(),
        clipped_groups: Vec::new(),
        inline_parents: crate::builder::inline::InlineParents::default(),
    };
    let perspective = elidex_plugin::transform_math::Perspective::default();
    ctx.paint_child(div, &perspective, |ctx, perspective, columns| {
        walk(ctx, div, 0, perspective, false, columns);
    });
    let clips = push_clip_rects(&dl);
    let parts: Vec<_> = clips.iter().map(|r| (r.origin.x, r.right())).collect();
    assert_eq!(parts, [(0.0, 100.0), (150.0, 250.0)]);
    let texts = count(&dl, |item| matches!(item, DisplayItem::Text { .. }));
    assert_eq!(texts, 2, "each line once");
}

#[test]
fn page_selection_visits_each_matching_fragment_of_one_source() {
    use crate::{background_uses, BackgroundOutput, BackgroundSite, BackgroundUse};
    use elidex_plugin::background::{BackgroundImage, BackgroundList, BackgroundLists};
    let (mut dom, div) = make_consumable_midbreak(true, true);
    dom.world_mut()
        .get::<&mut ComputedStyle>(div)
        .unwrap()
        .background_lists = Some(std::sync::Arc::new(BackgroundLists {
        images: BackgroundList::single(BackgroundImage::Url("tile".into())),
        ..BackgroundLists::initial().clone()
    }));
    let fonts = FontDatabase::new();
    let generation = dom
        .world()
        .get::<&LayoutBox>(div)
        .unwrap()
        .layout_generation;
    let selected = |page| background_uses(&dom, &fonts, BackgroundOutput::Page(page)).unwrap();
    assert!(selected(generation.wrapping_add(1)).is_empty());
    assert_eq!(
        selected(generation),
        [0, 1].map(|i| BackgroundUse {
            site: BackgroundSite::Fragment(i),
            source: div,
            index: 0
        })
    );
}
