//! DOM §5.6, contained and partially contained nodes. Resolve both
//! boundary paths in the exposed child lists before any mutation.
use super::Range;
use elidex_ecs::{CommentData, EcsDom, Entity, NodeKind, TextContent};

type Point = (Entity, usize);

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub start: Point,
    pub end: Point,
}
impl From<&Range> for Bounds {
    fn from(r: &Range) -> Self {
        Self {
            start: (r.start_container, r.start_offset),
            end: (r.end_container, r.end_offset),
        }
    }
}

#[derive(Default)]
pub(super) struct ChildPartition {
    pub first_partial: Option<Entity>,
    pub contained: Vec<Entity>,
    pub last_partial: Option<Entity>,
}

pub(super) struct Span {
    pub source: Entity,
    pub children: std::ops::Range<usize>,
}

#[cfg(test)]
thread_local! {
    pub(super) static RESOLVES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) struct Resolved {
    pub first: Vec<Span>,
    pub last: Vec<Span>,
    pub bounds: Bounds,
    pub partition: ChildPartition,
    roots: Vec<Entity>,
    collapse: Point,
}

pub(super) fn is_text_node(node: Entity, dom: &EcsDom) -> bool {
    matches!(
        dom.node_kind(node),
        Some(NodeKind::Text | NodeKind::CdataSection)
    )
}

fn data_len(node: Entity, dom: &EcsDom) -> Option<usize> {
    if let Ok(text) = dom.world().get::<&TextContent>(node) {
        return Some(text.0.len());
    }
    dom.world()
        .get::<&CommentData>(node)
        .ok()
        .map(|comment| comment.0.len())
}

fn ancestors(node: Entity, dom: &EcsDom) -> impl Iterator<Item = Entity> + '_ {
    std::iter::successors(Some(node), move |&child| dom.get_parent(child))
        .take(dom.world().len() as usize)
}

/// DOM §5.6, get the common ancestor, steps 1–3.
pub(super) fn common_ancestor(bounds: &Bounds, dom: &EcsDom) -> Option<Entity> {
    if bounds.start.0 == bounds.end.0 {
        return Some(bounds.start.0);
    }
    let start: Vec<_> = ancestors(bounds.start.0, dom).collect();
    let end: Vec<_> = ancestors(bounds.end.0, dom).collect();
    start
        .into_iter()
        .rev()
        .zip(end.into_iter().rev())
        .take_while(|(a, b)| a == b)
        .last()
        .map(|(node, _)| node)
}

pub(super) fn end_root(bounds: &Bounds, dom: &EcsDom) -> Entity {
    ancestors(bounds.end.0, dom).last().unwrap_or(bounds.end.0)
}

fn index(list: &[Entity], child: Entity) -> Option<usize> {
    list.iter().position(|&node| node == child)
}

/// DOM §5.6, extract steps 7–10 and deleteContents steps 5–7.
/// Compare the original positions before clamping stale offsets.
fn partition_children(
    bounds: &mut Bounds,
    common: Entity,
    first: Option<Entity>,
    last_partial: Option<Entity>,
    dom: &EcsDom,
) -> Option<(ChildPartition, Point)> {
    let list = dom.child_list_uncapped(common);
    let lo = match first {
        Some(child) => index(&list, child)? + 1,
        None => bounds.start.1,
    };
    let hi = match last_partial {
        Some(child) => index(&list, child)?,
        None => bounds.end.1,
    };
    if lo > hi {
        return None;
    }
    let lo = lo.min(list.len());
    let hi = hi.min(list.len());
    if first.is_none() {
        bounds.start.1 = lo;
    }
    if last_partial.is_none() {
        bounds.end.1 = hi;
    }
    Some((
        ChildPartition {
            first_partial: first,
            contained: list[lo..hi].to_vec(),
            last_partial,
        },
        (common, lo),
    ))
}

/// A terminal inside a partially contained subtree contributes either
/// its suffix or its prefix. CharacterData offsets count UTF-16 units.
fn terminal(point: &mut Point, start: bool, dom: &EcsDom, roots: &mut Vec<Entity>) {
    if let Some(len) = data_len(point.0, dom) {
        point.1 = point.1.min(len);
    } else {
        let list = dom.child_list_uncapped(point.0);
        point.1 = point.1.min(list.len());
        roots.extend_from_slice(if start {
            &list[point.1..]
        } else {
            &list[..point.1]
        });
    }
}

/// Reject missing paths (including a stored host → shadow root edge)
/// and inverted positions without exposing any partial result.
pub(super) fn resolve(mut bounds: Bounds, dom: &EcsDom) -> Option<Resolved> {
    #[cfg(test)]
    RESOLVES.with(|n| n.set(n.get() + 1));
    let common = common_ancestor(&bounds, dom)?;
    let mut first = Vec::new();
    let mut last = Vec::new();
    let mut roots = Vec::new();
    let (partition, collapse) = if let Some(len) = data_len(common, dom) {
        if bounds.start.1 > bounds.end.1 {
            return None;
        }
        bounds.start.1 = bounds.start.1.min(len);
        bounds.end.1 = bounds.end.1.min(len);
        (ChildPartition::default(), bounds.start)
    } else {
        let path = |node| {
            ancestors(node, dom)
                .take_while(|&n| n != common)
                .collect::<Vec<_>>()
        };
        let start = path(bounds.start.0);
        let end = path(bounds.end.0);
        let (partition, collapse) = partition_children(
            &mut bounds,
            common,
            start.last().copied(),
            end.last().copied(),
            dom,
        )?;
        // DOM §5.6 deleteContents step 4. Start at the deepest suffix,
        // then cross the common list and descend through the prefixes.
        if partition.first_partial.is_some() {
            terminal(&mut bounds.start, true, dom, &mut roots);
            if data_len(bounds.start.0, dom).is_none() {
                first.push(Span {
                    source: bounds.start.0,
                    children: 0..roots.len(),
                });
            }
            for pair in start.windows(2) {
                let siblings = dom.child_list_uncapped(pair[1]);
                let lo = roots.len();
                roots.extend_from_slice(&siblings[index(&siblings, pair[0])? + 1..]);
                first.push(Span {
                    source: pair[1],
                    children: lo..roots.len(),
                });
            }
        }
        roots.extend_from_slice(&partition.contained);
        if partition.last_partial.is_some() {
            for pair in end.windows(2).rev() {
                let siblings = dom.child_list_uncapped(pair[1]);
                let lo = roots.len();
                roots.extend_from_slice(&siblings[..index(&siblings, pair[0])?]);
                last.push(Span {
                    source: pair[1],
                    children: lo..roots.len(),
                });
            }
            let lo = roots.len();
            terminal(&mut bounds.end, false, dom, &mut roots);
            if data_len(bounds.end.0, dom).is_none() {
                last.push(Span {
                    source: bounds.end.0,
                    children: lo..roots.len(),
                });
            }
        }
        (partition, collapse)
    };
    first.reverse();
    Some(Resolved {
        first,
        last,
        bounds,
        partition,
        roots,
        collapse,
    })
}

pub(super) fn contained_roots(range: &Resolved) -> &[Entity] {
    &range.roots
}

pub(super) fn boundary_after_removal(range: &Resolved) -> Point {
    range.collapse
}

/// DOM §5.6 stringifier step 4. Descendants of a contained node
/// are contained. Never climb out of a root to find a successor.
pub(super) fn contained_text_nodes(range: &Resolved, dom: &EcsDom) -> Vec<Entity> {
    let mut text = Vec::new();
    let mut stack: Vec<_> = contained_roots(range).iter().rev().copied().collect();
    while let Some(node) = stack.pop() {
        if is_text_node(node, dom) {
            text.push(node);
        } else {
            stack.extend(dom.child_list_uncapped(node).into_iter().rev());
        }
    }
    text
}
