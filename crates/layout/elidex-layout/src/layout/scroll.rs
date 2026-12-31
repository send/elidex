//! CSS Overflow 3 §3.3. Accumulate far edges in screen layout coordinates.
//! Pass the receiving scrollport down for each kind of containing block.
use super::{
    ComputedStyle, Display, EcsDom, Entity, LayoutBox, Position, ScreenContentExtent, Size,
};
use elidex_ecs::{reconcile_scroll, InlineFlow, ScrollRange};
use elidex_layout_block::helpers::BoxTree;
use elidex_plugin::{Overflow, Rect, Visibility};

struct Area {
    node: Entity,
    port: Rect,
    padding: Size,
    end: Size,
    user: [bool; 2],
}

#[derive(Clone, Copy, Default)]
struct Path {
    area: usize,
    clip: [bool; 2],
    indirect: bool,
    transformed: bool,
}

impl Path {
    fn add(self, areas: &mut [Area], x: f32, y: f32) {
        let area = &mut areas[self.area];
        // CSS Overflow 3 §3.3: exclude unreachable lines and boxes before
        // adding end padding. A transform can bring either back into view,
        // so retain unprojected far edges until projection is available.
        if !(self.transformed || (x > area.port.origin.x && y > area.port.origin.y)) {
            return;
        }
        let pad = if self.indirect {
            Size::ZERO
        } else {
            area.padding
        };
        if !self.clip[0] {
            area.end.width = area.end.width.max(x + pad.width);
        }
        if !self.clip[1] {
            area.end.height = area.end.height.max(y + pad.height);
        }
    }

    fn include(self, areas: &mut [Area], rect: Rect) {
        if rect.size.width > 0. && rect.size.height > 0. {
            self.add(areas, rect.right(), rect.bottom());
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Parents {
    flow: Path,
    absolute: Path,
    fixed: Path,
    items: bool,
    vertical: bool,
}

impl Parents {
    fn visit(mut self, dom: &EcsDom, node: Entity, areas: &mut Vec<Area>) -> Option<Self> {
        let style = dom.world().get::<&ComputedStyle>(node).ok();
        if style.as_ref().is_some_and(|s| s.display == Display::None) {
            return None;
        }
        // The line belongs to the surrounding flow even when its first
        // member, which carries InlineFlow, is itself an atomic scroller.
        if let Some(flow) = dom.output::<InlineFlow>(node) {
            for line in flow.fragments.iter().flat_map(|f| &f.lines) {
                let block = line.block_start + line.block_size;
                if self.vertical {
                    self.flow.add(areas, block, line.inline_end);
                } else {
                    self.flow.add(areas, line.inline_end, block);
                }
            }
        }
        let (Some(s), Some(lb)) = (style, dom.output::<LayoutBox>(node)) else {
            return Some(self);
        };
        let mut path = match s.position {
            Position::Absolute => self.absolute,
            Position::Fixed => self.fixed,
            _ => self.flow,
        };
        path.transformed |= s.has_transform || s.has_perspective;
        // CSS Overflow 3 §3.3 only requires margins on flex/grid items.
        // Negative margins must not subtract from the border box.
        if self.items && !matches!(s.position, Position::Absolute | Position::Fixed) {
            path.include(areas, lb.margin_box());
        }
        let split = dom.fragment_tree().fragments_for(node).nth(1).is_some();
        if split {
            for fragment in dom.fragment_tree().fragments_for(node) {
                path.include(areas, fragment.border_box());
            }
        } else {
            path.include(areas, lb.border_box());
        }
        self.items = matches!(
            s.display,
            Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
        );
        self.vertical = !s.writing_mode.is_horizontal();
        let axes = [s.overflow_x, s.overflow_y].map(|axis| match s.display {
            Display::Table | Display::InlineTable if axis.allows_user_scroll() => Overflow::Visible,
            display if display == Display::Inline || display.is_table_internal() => {
                Overflow::Visible
            }
            _ => axis,
        });
        // A clipped axis cannot extend the border already included above.
        if axes.iter().any(|o| o.is_scroll_container()) && !split {
            path = Path {
                area: areas.len(),
                clip: axes.map(|axis| !axis.is_scroll_container()),
                indirect: false,
                transformed: false,
            };
            areas.push(Area {
                node,
                port: lb.padding_box(),
                padding: Size::new(lb.padding.right, lb.padding.bottom),
                end: Size::new(f32::NEG_INFINITY, f32::NEG_INFINITY),
                user: axes.map(|o| o.allows_user_scroll() && s.visibility == Visibility::Visible),
            });
        } else {
            path.clip[0] |= axes[0].clips();
            path.clip[1] |= axes[1].clips();
            path.indirect |= s.display != Display::Inline;
        }
        self.flow = path;
        if BoxTree::owns_positioned_descendants(dom, node, &s) {
            self.absolute = Path {
                indirect: true,
                ..path
            };
            if BoxTree::contains_position(dom, node, &s, Position::Fixed) {
                self.fixed = self.absolute;
            }
        }
        Some(self)
    }
}

pub(super) fn measure(dom: &mut EcsDom, doc: Entity) -> ScreenContentExtent {
    let mut areas = vec![Area {
        node: doc,
        port: Rect::new(0., 0., 0., 0.),
        padding: Size::ZERO,
        end: Size::ZERO,
        user: [false; 2],
    }];
    let mut pending = vec![(
        doc,
        Parents {
            absolute: Path {
                indirect: true,
                ..Path::default()
            },
            fixed: Path {
                clip: [true; 2],
                ..Path::default()
            },
            ..Parents::default()
        },
    )];
    while let Some((node, parents)) = pending.pop() {
        if let Some(next) = parents.visit(dom, node, &mut areas) {
            pending.extend(dom.composed_children(node).into_iter().map(|e| (e, next)));
        }
    }
    let mut result = ScreenContentExtent(areas[0].end, [false; 2]);
    reconcile_scroll(
        dom,
        areas.into_iter().skip(1).map(|area| {
            let client = area.port.size;
            let width = (area.end.width - area.port.origin.x).max(client.width);
            let height = (area.end.height - area.port.origin.y).max(client.height);
            let range = ScrollRange::from_sizes(Size::new(width, height), client);
            result.1[0] |= area.user[0] && range.min().x < range.max().x;
            result.1[1] |= area.user[1] && range.min().y < range.max().y;
            (area.node, range, client)
        }),
    );
    result
}
