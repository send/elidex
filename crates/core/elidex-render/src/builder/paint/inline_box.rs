//! CSS 2 Appendix E.2 step 7.2.1 and CSS Break 3 §5.4.1.
use std::collections::HashMap;

use elidex_ecs::{EcsDom, Entity, InlineFragment};
use elidex_layout_block::slice::{inline_break_edges, square_broken_corners};
use elidex_plugin::{
    BoxDecorationBreak, Direction, Display, LayoutBox, Position, Rect, Size, Vector, Visibility,
    WritingMode,
};

use super::super::backgrounds::{BackgroundSite, Layers, Output};
use super::{background_layer, emit_color, DisplayList, LayerPart};

/// Prefixes are in logical line order, independent of which lines paint.
struct Joined {
    offsets: Vec<f32>,
    size: Size,
}

impl Joined {
    fn new(lines: &[Rect], vertical: bool) -> Self {
        let mut offsets = Vec::with_capacity(lines.len());
        let mut size = Size::ZERO;
        for line in lines {
            if vertical {
                offsets.push(size.height);
                size.height += line.size.height;
                size.width = size.width.max(line.size.width);
            } else {
                offsets.push(size.width);
                size.width += line.size.width;
                size.height = size.height.max(line.size.height);
            }
        }
        Self { offsets, size }
    }

    fn part(&self, mut position: Rect, index: usize, vertical: bool, reversed: bool) -> LayerPart {
        let offset = self.offsets[index];
        let start = |total: f32, length: f32| {
            if reversed {
                total - offset - length
            } else {
                offset
            }
        };
        if vertical {
            position.origin.y -= start(self.size.height, position.size.height);
            position.size.height = self.size.height;
        } else {
            position.origin.x -= start(self.size.width, position.size.width);
            position.size.width = self.size.width;
        }
        LayerPart::Inline {
            position,
            size: self.size,
        }
    }
}

/// Scratch space for one flow. No coordinates survive a new display list.
#[derive(Default)]
pub(in crate::builder) struct InlineBackgrounds {
    lines: Option<HashMap<Entity, Vec<Rect>>>,
    joined: HashMap<Entity, Joined>,
    recorded: std::collections::HashSet<Entity>,
}

fn inline_axes(mode: WritingMode, direction: Direction) -> (bool, bool) {
    let axes = elidex_plugin::WritingModeContext::new(mode, direction);
    (
        !axes.is_horizontal(),
        axes.start_is_far(axes.is_horizontal()),
    )
}

/// Compute physical rectangles once, only for a fragment that paints a background.
/// Use the current positions of the text, including shifts after layout.
fn fragment_boxes(fragment: &InlineFragment, vertical: bool) -> HashMap<Entity, Vec<Rect>> {
    let mut boxes = HashMap::<Entity, Vec<Rect>>::new();
    let Some(first) = fragment.lines.iter().find_map(|line| line.runs.first()) else {
        return boxes;
    };
    for line in &fragment.lines {
        for start in &line.boxes {
            let rect = start.rect;
            let inline = first.inline_start() + rect.origin.x;
            let block = line.block_start + rect.origin.y;
            let physical = if vertical {
                Rect::new(block, inline, rect.size.height, rect.size.width)
            } else {
                Rect::new(inline, block, rect.size.width, rect.size.height)
            };
            boxes.entry(start.element).or_default().push(physical);
        }
    }
    boxes
}

impl InlineBackgrounds {
    /// The image sites are recorded once per flow. Each page or column
    /// has its own starts and slice geometry.
    pub(in crate::builder) fn begin_fragment(&mut self) {
        self.lines = None;
        self.joined.clear();
    }

    /// CSS 2 Appendix E.2: a positioned ancestor separates this background
    /// from the enclosing inline run. Its own run can paint the box instead.
    pub(in crate::builder) fn in_run(dom: &EcsDom, parent: Entity, element: Entity) -> bool {
        let mut current = element;
        for _ in 0..elidex_ecs::MAX_ANCESTOR_DEPTH {
            let Some(ancestor) = dom.parent_of_reached_child(current) else {
                return false;
            };
            if ancestor == parent {
                return true;
            }
            if dom
                .world()
                .get::<&elidex_plugin::ComputedStyle>(ancestor)
                .is_ok_and(|style| {
                    // CSS Display 3 §2.5: contents has no box to start a positioned sub-flow.
                    style.display != Display::Contents && style.position != Position::Static
                })
            {
                return false;
            }
            current = ancestor;
        }
        false
    }

    pub(in crate::builder) fn eligible(style: &elidex_plugin::ComputedStyle) -> bool {
        style.display == Display::Inline
            && style.position == Position::Static
            && style.visibility == Visibility::Visible
            && (style.background_color.a != 0 || style.background_lists.is_some())
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::builder) fn paint(
        &mut self,
        dom: &EcsDom,
        element: Entity,
        index: usize,
        style: &elidex_plugin::ComputedStyle,
        writing_mode: WritingMode,
        fragment: &InlineFragment,
        output: &mut Output<'_>,
        dl: &mut DisplayList,
    ) {
        // CSS Break 3 §5.4.1 orders the joined image by the inline itself.
        let (vertical, image_reversed) = inline_axes(writing_mode, style.direction);
        let boxes = self
            .lines
            .get_or_insert_with(|| fragment_boxes(fragment, vertical));
        let Some(lines) = boxes.get(&element) else {
            return;
        };
        let Some(&content) = lines.get(index) else {
            return;
        };
        let lb = LayoutBox {
            content,
            ..Default::default()
        };
        let slice = lines.len() > 1 && style.box_decoration_break == BoxDecorationBreak::Slice;
        let radii = if slice && style.border_radii.iter().any(|&radius| radius > 0.) {
            // CSS Break 3 §5.4 takes the cut edges from the immediate parent's
            // inline progression, even when the containing block differs.
            let (cut_vertical, cut_reversed) = dom
                .parent_of_reached_child(element)
                .and_then(|parent| {
                    dom.world()
                        .get::<&elidex_plugin::ComputedStyle>(parent)
                        .ok()
                })
                .map_or_else(
                    || inline_axes(writing_mode, Direction::Ltr),
                    |parent| inline_axes(parent.writing_mode, parent.direction),
                );
            square_broken_corners(
                style.border_radii,
                inline_break_edges(index, lines.len(), cut_vertical, cut_reversed),
            )
        } else {
            style.border_radii
        };
        if content.size.width > 0. && content.size.height > 0. {
            emit_color(&lb, style.background_color, radii, style, dl);
        }
        let Some(lists) = &style.background_lists else {
            return;
        };
        let part = slice.then(|| {
            self.joined
                .entry(element)
                .or_insert_with(|| Joined::new(lines, vertical))
                .part(content, index, vertical, image_reversed)
        });
        let mut layers = if self.recorded.insert(element) {
            output.layers(BackgroundSite::Fragment(0), element)
        } else {
            Layers::default()
        };
        let images = dom.background_source(element);
        for (i, layer) in lists.layers().enumerate().rev() {
            layers.record(i, &layer);
            if let Some(item) = background_layer(
                &layer,
                i,
                &lb,
                radii,
                part,
                style.color,
                Some(images),
                Vector::<f32>::ZERO,
            ) {
                dl.push(item);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::background::{
        BackgroundList, BackgroundLists, BgPosition, BgPositionAxis, BgRepeat, BgRepeatAxis, BgSize,
    };

    #[test]
    fn slice_sizes_on_joined_lines_and_positions_at_each_bottom() {
        let lines = [Rect::new(10., 20., 80., 30.), Rect::new(10., 52., 20., 12.)];
        let joined = Joined::new(&lines, false);
        let lists = BackgroundLists {
            sizes: BackgroundList::single(BgSize::Explicit(
                Some(BgPositionAxis::Percentage(50.)),
                Some(BgPositionAxis::Percentage(50.)),
            )),
            positions: BackgroundList::single(BgPosition {
                x: BgPositionAxis::Length(0.),
                y: BgPositionAxis::Percentage(100.),
            }),
            repeats: BackgroundList::single(BgRepeat {
                x: BgRepeatAxis::NoRepeat,
                y: BgRepeatAxis::NoRepeat,
            }),
            ..BackgroundLists::initial().clone()
        };
        let layer = lists.layers().next().unwrap();
        for (index, content) in lines.into_iter().enumerate() {
            let lb = LayoutBox {
                content,
                ..Default::default()
            };
            let resolve = |part| {
                super::super::geometry::resolve(
                    &lb,
                    [0.; 4],
                    part,
                    &layer,
                    None,
                    Vector::<f32>::ZERO,
                )
                .unwrap()
            };
            let (clip, slice) = resolve(Some(joined.part(content, index, false, false)));
            assert_eq!(clip, content);
            assert_eq!(
                slice.tile,
                [
                    Rect::new(10., 35., 50., 15.),
                    Rect::new(-70., 49., 50., 15.)
                ][index]
            );
            let (_, cloned) = resolve(None);
            assert_eq!(
                cloned.tile.size,
                [Size::new(40., 15.), Size::new(10., 6.)][index]
            );
        }
    }

    #[test]
    fn vertical_join_respects_base_direction() {
        let (vertical, reversed) = inline_axes(WritingMode::SidewaysLr, Direction::Ltr);
        assert_eq!(
            inline_break_edges(0, 2, vertical, reversed),
            [true, false, false, false]
        );
        let (v, rev) = inline_axes(WritingMode::SidewaysLr, Direction::Rtl);
        assert_eq!(
            inline_break_edges(0, 2, v, rev),
            [false, false, true, false]
        );
        let lines = [Rect::new(20., 10., 12., 80.), Rect::new(0., 10., 12., 20.)];
        let joined = Joined::new(&lines, true);
        for (index, rect) in lines.into_iter().enumerate() {
            let LayerPart::Inline { position, size } = joined.part(rect, index, vertical, reversed)
            else {
                unreachable!()
            };
            assert_eq!(size, Size::new(12., 100.));
            assert_eq!(
                position,
                Rect::new(rect.origin.x, [-10., 10.][index], 12., 100.)
            );
        }
    }
}
