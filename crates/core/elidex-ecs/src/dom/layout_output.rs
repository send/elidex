//! The output that layout writes on nodes: which pass wrote it, and whether the pass placed it.
//!
//! A pass begins with [`EcsDom::begin_layout_pass`], which makes all output on nodes old: inside
//! the pass, [`output`](EcsDom::output) and [`output_mut`](EcsDom::output_mut) give only what
//! the pass wrote. [`sweep_output`](EcsDom::sweep_output) then removes from every node what no
//! definitive placement of the pass wrote, for the readers that run after it and read the
//! components themselves.
//!
//! Layout measures with probes, whose output it reads back and never publishes. So a write
//! says which of the two it is ([`Placement`]), and a node's [`LayoutStamp`] holds both facts
//! for each type of output: that a value was written in the pass, and that the value there is
//! a definitive one.

use std::any::TypeId;

use elidex_plugin::{InlineClientRects, LayoutBox, MulticolInfo, Rect};
use hecs::Entity;

use super::tree::CheckedPrefix;
use super::EcsDom;
use crate::components::{ColumnFlowSlice, InColumn, InlineFlow, NonAtomicInlineBox};

/// Border boxes in line order for one non-atomic inline in this layout pass.
/// Coordinates are in the document's physical axes, including zero-area lines.
pub struct InlineBorderBoxes<'a> {
    lines: InlineLines<'a>,
    /// The page that owns the lines.
    pub layout_generation: u32,
}

enum InlineLines<'a> {
    Single(Rect),
    Multiple(hecs::Ref<'a, InlineClientRects>),
}

impl InlineBorderBoxes<'_> {
    /// CSSOM View §6. Keep every fragment so line indices remain stable.
    #[must_use]
    pub fn lines(&self) -> &[Rect] {
        match &self.lines {
            InlineLines::Single(rect) => std::slice::from_ref(rect),
            InlineLines::Multiple(rects) => &rects.0,
        }
    }
}

impl EcsDom {
    /// Read the same inline fragments for painting and point queries.
    #[must_use]
    pub fn inline_border_boxes(&self, entity: Entity) -> Option<InlineBorderBoxes<'_>> {
        let inline = self.output::<NonAtomicInlineBox>(entity)?;
        let lines = if inline.multiple {
            InlineLines::Multiple(self.output::<InlineClientRects>(entity)?)
        } else {
            InlineLines::Single(inline.bounds)
        };
        Some(InlineBorderBoxes {
            lines,
            layout_generation: inline.layout_generation,
        })
    }
}

/// What a write, a move or a removal of layout output is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// A measurement, whose output is not published.
    Probe,
    /// The layout that gives the node its place.
    Definitive,
}

impl Placement {
    /// The placement of a layout that is a probe or not.
    #[must_use]
    pub const fn from_probe(is_probe: bool) -> Self {
        if is_probe {
            Self::Probe
        } else {
            Self::Definitive
        }
    }
}

/// A component that layout writes on a node and that belongs to one layout pass.
pub trait LayoutOutput: hecs::Component {
    /// The bit of the type in the sets of the stamp of a node.
    const BIT: u8;
}

impl LayoutOutput for LayoutBox {
    const BIT: u8 = 1 << 0;
}
impl LayoutOutput for InlineClientRects {
    const BIT: u8 = 1 << 1;
}
impl LayoutOutput for InlineFlow {
    const BIT: u8 = 1 << 2;
}
impl LayoutOutput for ColumnFlowSlice {
    const BIT: u8 = 1 << 3;
}
impl LayoutOutput for InColumn {
    const BIT: u8 = 1 << 4;
}
impl LayoutOutput for MulticolInfo {
    const BIT: u8 = 1 << 5;
}

impl LayoutOutput for NonAtomicInlineBox {
    const BIT: u8 = 1 << 6;
}

/// What the sweep and the list of component types need of one type of output.
struct OutputType {
    id: fn() -> TypeId,
    sweep: fn(&mut EcsDom, &mut SweepCounts),
}

impl OutputType {
    const fn of<T: LayoutOutput>() -> Self {
        Self {
            id: TypeId::of::<T>,
            sweep: EcsDom::sweep_type::<T>,
        }
    }
}

/// Every type with an `impl LayoutOutput`. One that is missing here is not in
/// [`layout_output_types`], where the test `layout_output_census` of `elidex-layout` looks for
/// what layout leaves on nodes.
const OUTPUT_TYPES: [OutputType; 7] = [
    OutputType::of::<LayoutBox>(),
    OutputType::of::<InlineClientRects>(),
    OutputType::of::<InlineFlow>(),
    OutputType::of::<ColumnFlowSlice>(),
    OutputType::of::<InColumn>(),
    OutputType::of::<MulticolInfo>(),
    OutputType::of::<NonAtomicInlineBox>(),
];

/// The component types that a layout pass may leave on a node: its output, the stamp, and the
/// tree's record of checked children, which layout asks for.
#[must_use]
pub fn layout_output_types() -> Vec<TypeId> {
    OUTPUT_TYPES
        .iter()
        .map(|output| (output.id)())
        .chain([TypeId::of::<LayoutStamp>(), TypeId::of::<CheckedPrefix>()])
        .collect()
}

/// What pass `pass` did with the output of the node, as sets of [`LayoutOutput::BIT`]. In a
/// later pass the stamp counts as three empty sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LayoutStamp {
    pass: u64,
    /// The node has a value that the pass wrote.
    written: u8,
    /// That value is from a definitive placement. A subset of `written`.
    placed: u8,
    /// A probe wrote over or removed a placed value, and no definitive placement followed.
    demoted: u8,
}

impl LayoutStamp {
    fn record(&mut self, bit: u8, is_there: bool, placement: Placement) {
        let was_placed = self.placed & bit;
        self.written &= !bit;
        self.placed &= !bit;
        if is_there {
            self.written |= bit;
        }
        match placement {
            Placement::Probe => self.demoted |= was_placed,
            Placement::Definitive => {
                self.demoted &= !bit;
                self.placed |= self.written & bit;
            }
        }
    }
}

/// What one [`EcsDom::sweep_output`] found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SweepCounts {
    /// Values that nodes had, over all types.
    pub visited: usize,
    /// Values removed that the pass did not write.
    pub stale: usize,
    /// Values removed that only probes of the pass wrote.
    pub scratch: usize,
    /// Placed values that a probe wrote over or removed last.
    pub demoted: usize,
}

impl EcsDom {
    /// Begin a layout pass: all output on nodes is old from here, and there are no fragments.
    pub fn begin_layout_pass(&mut self) {
        self.layout_pass += 1;
        self.fragment_tree.clear();
    }

    /// The stamp of `entity` in this pass.
    fn layout_stamp(&self, entity: Entity) -> LayoutStamp {
        self.world
            .get::<&LayoutStamp>(entity)
            .ok()
            .filter(|stamp| stamp.pass == self.layout_pass)
            .map_or(
                LayoutStamp {
                    pass: self.layout_pass,
                    ..LayoutStamp::default()
                },
                |stamp| *stamp,
            )
    }

    /// Write layout output on `entity`. Every write of a [`LayoutOutput`] goes through here,
    /// and invalidates the published screen pass, so
    /// [`screen_geometry`](Self::screen_geometry) is there only if nothing was written after
    /// the pass was published.
    ///
    /// Returns whether the value was written: not if `entity` is despawned, and then the
    /// published pass stands.
    pub fn put_output<T: LayoutOutput>(
        &mut self,
        entity: Entity,
        value: T,
        placement: Placement,
    ) -> bool {
        let mut stamp = self.layout_stamp(entity);
        stamp.record(T::BIT, true, placement);
        let written = self.world.insert(entity, (value, stamp)).is_ok();
        if written {
            self.fragment_tree.invalidate();
        }
        written
    }

    /// The output that this pass, by a probe or not, wrote on `entity`. Layout reads its output
    /// here; between passes it is what the pass before wrote.
    #[must_use]
    pub fn output<T: LayoutOutput>(&self, entity: Entity) -> Option<hecs::Ref<'_, T>> {
        if self.layout_stamp(entity).written & T::BIT == 0 {
            return None;
        }
        self.world.get::<&T>(entity).ok()
    }

    /// Output of this pass to change in place, as a move does. A probe gets no placed value: a
    /// node that probes do not lay out again keeps its place while the box around it is
    /// measured. A definitive move does not place what a probe wrote.
    ///
    /// Invalidates the published screen pass if there is a value.
    pub fn output_mut<T: LayoutOutput>(
        &mut self,
        entity: Entity,
        placement: Placement,
    ) -> Option<hecs::RefMut<'_, T>> {
        let stamp = self.layout_stamp(entity);
        let given = match placement {
            Placement::Probe => stamp.written & !stamp.placed,
            Placement::Definitive => stamp.written,
        };
        if given & T::BIT == 0 {
            return None;
        }
        let value = self.world.get::<&mut T>(entity).ok()?;
        self.fragment_tree.invalidate();
        Some(value)
    }

    /// Remove output from `entity`, of this pass or an earlier one, and return it if this pass
    /// wrote it. Invalidates the published screen pass if there was a value.
    pub fn take_output<T: LayoutOutput>(
        &mut self,
        entity: Entity,
        placement: Placement,
    ) -> Option<T> {
        let value = self.world.remove_one::<T>(entity).ok();
        if value.is_some() {
            self.fragment_tree.invalidate();
        }
        // A stamp of an earlier pass, or none, has nothing to clear.
        let mut stamp = self
            .world
            .get::<&mut LayoutStamp>(entity)
            .ok()
            .filter(|stamp| stamp.pass == self.layout_pass)?;
        let written = stamp.written & T::BIT != 0;
        stamp.record(T::BIT, false, placement);
        value.filter(|_| written)
    }

    /// Remove from every node the output that no definitive placement of this pass wrote. At
    /// the start of a pass that is all output.
    ///
    /// No layout may end on a probe that touched placed output: the node would lose it here.
    pub fn sweep_output(&mut self) {
        self.last_sweep = self.sweep();
        debug_assert_eq!(
            self.last_sweep.demoted, 0,
            "a layout ended on a probe that wrote over or removed placed output"
        );
    }

    fn sweep(&mut self) -> SweepCounts {
        let mut counts = SweepCounts::default();
        for output in &OUTPUT_TYPES {
            (output.sweep)(self, &mut counts);
        }
        let mut old = Vec::new();
        for (entity, stamp) in &mut self.world.query::<(Entity, &LayoutStamp)>() {
            if stamp.pass == self.layout_pass {
                counts.demoted += stamp.demoted.count_ones() as usize;
            } else {
                old.push(entity);
            }
        }
        for entity in old {
            let _ = self.world.remove_one::<LayoutStamp>(entity);
        }
        if counts.stale + counts.scratch > 0 {
            self.fragment_tree.invalidate();
        }
        counts
    }

    fn sweep_type<T: LayoutOutput>(&mut self, counts: &mut SweepCounts) {
        let mut unplaced = Vec::new();
        for (entity, _, stamp) in &mut self.world.query::<(Entity, &T, Option<&LayoutStamp>)>() {
            counts.visited += 1;
            match stamp.filter(|stamp| stamp.pass == self.layout_pass) {
                Some(stamp) if stamp.placed & T::BIT != 0 => continue,
                Some(stamp) if stamp.written & T::BIT != 0 => counts.scratch += 1,
                _ => counts.stale += 1,
            }
            unplaced.push(entity);
        }
        for entity in unplaced {
            let _ = self.world.remove_one::<T>(entity);
        }
    }

    /// What the sweep of the last pass found.
    #[must_use]
    pub fn last_sweep(&self) -> SweepCounts {
        self.last_sweep
    }
}

#[cfg(test)]
mod tests {
    use super::Placement::{Definitive, Probe};
    use super::*;

    /// What is done to one output of a node.
    #[derive(Clone, Copy, Debug)]
    enum Step {
        Put(Placement),
        Move(Placement),
        Take(Placement),
        NewPass,
    }
    use Step::{Move, NewPass, Put, Take};

    /// A node in a pass after `steps`. Each `Put` writes the next number, from 1.
    fn after(steps: &[Step]) -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let node = dom.world_mut().spawn(());
        dom.begin_layout_pass();
        let mut value = 0;
        for step in steps {
            match *step {
                Put(placement) => {
                    value += 1;
                    assert!(dom.put_output(node, InColumn(value), placement));
                }
                Move(placement) => {
                    if let Some(mut column) = dom.output_mut::<InColumn>(node, placement) {
                        column.0 += 10;
                    }
                }
                Take(placement) => {
                    dom.take_output::<InColumn>(node, placement);
                }
                NewPass => dom.begin_layout_pass(),
            }
        }
        (dom, node)
    }

    /// The component on the node whether this pass wrote it or not, what `output` gives, and
    /// the bits `[written, placed, demoted]`.
    type State = (Option<u32>, Option<u32>, [bool; 3]);

    fn state(dom: &EcsDom, node: Entity) -> State {
        let stamp = dom.layout_stamp(node);
        (
            dom.world().get::<&InColumn>(node).ok().map(|c| c.0),
            dom.output::<InColumn>(node).map(|c| c.0),
            [stamp.written, stamp.placed, stamp.demoted].map(|set| set & InColumn::BIT != 0),
        )
    }

    /// K5: every operation, by a probe and definitive, on every state of the output.
    #[test]
    fn each_operation_does_to_the_stamp_what_the_table_says() {
        const NONE: State = (None, None, [false, false, false]);
        const GONE: State = (None, None, [false, false, true]);
        const fn scratch(value: u32) -> State {
            (Some(value), Some(value), [true, false, false])
        }
        const fn over_placed(value: u32) -> State {
            (Some(value), Some(value), [true, false, true])
        }
        const fn placed(value: u32) -> State {
            (Some(value), Some(value), [true, true, false])
        }
        const fn old(value: u32) -> State {
            (Some(value), None, [false, false, false])
        }
        // The state, then the state after a probe and a definitive put, move and take.
        let cases: [(&[Step], State, [State; 6]); 7] = [
            (&[], NONE, [scratch(1), placed(1), NONE, NONE, NONE, NONE]),
            (
                &[Put(Probe)],
                scratch(1),
                [scratch(2), placed(2), scratch(11), scratch(11), NONE, NONE],
            ),
            (
                &[Put(Definitive)],
                placed(1),
                [over_placed(2), placed(2), placed(1), placed(11), GONE, NONE],
            ),
            (
                &[Put(Definitive), Put(Probe)],
                over_placed(2),
                [
                    over_placed(3),
                    placed(3),
                    over_placed(12),
                    over_placed(12),
                    GONE,
                    NONE,
                ],
            ),
            (
                &[Put(Definitive), Take(Probe)],
                GONE,
                [over_placed(2), placed(2), GONE, GONE, GONE, NONE],
            ),
            (
                &[Put(Definitive), NewPass],
                old(1),
                [scratch(2), placed(2), old(1), old(1), NONE, NONE],
            ),
            (
                &[Put(Definitive), Put(Probe), NewPass],
                old(2),
                [scratch(3), placed(3), old(2), old(2), NONE, NONE],
            ),
        ];
        let operations = [
            Put(Probe),
            Put(Definitive),
            Move(Probe),
            Move(Definitive),
            Take(Probe),
            Take(Definitive),
        ];
        for (steps, before, expected) in cases {
            let (dom, node) = after(steps);
            assert_eq!(state(&dom, node), before, "{steps:?}");
            for (operation, want) in operations.into_iter().zip(expected) {
                let (dom, node) = after(&[steps, &[operation]].concat());
                assert_eq!(state(&dom, node), want, "{steps:?}, then {operation:?}");
            }
        }
    }

    #[test]
    fn a_removal_returns_what_this_pass_wrote() {
        for placement in [Probe, Definitive] {
            let taken = |steps: &[Step]| {
                let (mut dom, node) = after(steps);
                dom.take_output::<InColumn>(node, placement).map(|c| c.0)
            };
            assert_eq!(taken(&[]), None);
            assert_eq!(taken(&[Put(Probe)]), Some(1));
            assert_eq!(taken(&[Put(Definitive)]), Some(1));
            assert_eq!(taken(&[Put(Definitive), NewPass]), None);
        }
    }

    #[test]
    fn the_types_have_different_bits() {
        let bits = [
            LayoutBox::BIT,
            InlineClientRects::BIT,
            InlineFlow::BIT,
            ColumnFlowSlice::BIT,
            InColumn::BIT,
            MulticolInfo::BIT,
            NonAtomicInlineBox::BIT,
        ];
        assert_eq!(bits.iter().fold(0, |all, bit| all | bit).count_ones(), 7);
        assert!(bits.iter().all(|bit| bit.is_power_of_two()));
    }

    #[test]
    fn inline_border_boxes_follow_the_pass_and_preserve_empty_lines() {
        let (mut dom, node) = after(&[]);
        let first = Rect::new(12., 4., 30., 10.);
        let empty = Rect::new(12., 24., 0., 10.);
        let layout = LayoutBox {
            content: first,
            layout_generation: 3,
            ..LayoutBox::default()
        };
        dom.put_output(node, layout, Definitive);
        assert!(dom.inline_border_boxes(node).is_none());
        dom.put_output(
            node,
            NonAtomicInlineBox {
                bounds: first,
                multiple: false,
                in_flow: true,
                layout_generation: 3,
            },
            Definitive,
        );
        assert_eq!(dom.inline_border_boxes(node).unwrap().lines(), &[first]);
        dom.put_output(
            node,
            NonAtomicInlineBox {
                bounds: first.union(&empty),
                multiple: true,
                in_flow: true,
                layout_generation: 3,
            },
            Definitive,
        );
        dom.put_output(node, InlineClientRects(vec![first, empty]), Definitive);
        {
            let boxes = dom.inline_border_boxes(node).unwrap();
            assert_eq!(boxes.layout_generation, 3);
            assert_eq!(boxes.lines(), &[first, empty]);
        }
        dom.begin_layout_pass();
        assert!(dom.inline_border_boxes(node).is_none());
        dom.put_output(
            node,
            NonAtomicInlineBox {
                bounds: first.union(&empty),
                multiple: true,
                in_flow: true,
                layout_generation: 4,
            },
            Definitive,
        );
        assert!(dom.inline_border_boxes(node).is_none());
        dom.put_output(node, LayoutBox::default(), Definitive);
        assert!(dom.inline_border_boxes(node).is_none());
    }

    /// The sets of one stamp do not mix the types.
    #[test]
    fn each_type_has_its_own_bits() {
        let (mut dom, node) = after(&[Put(Definitive)]);
        dom.put_output(node, LayoutBox::default(), Probe);
        dom.take_output::<InlineFlow>(node, Probe);
        assert_eq!(state(&dom, node), (Some(1), Some(1), [true, true, false]));
        assert!(dom.output::<LayoutBox>(node).is_some());
        assert!(dom.output::<InlineFlow>(node).is_none());
        assert_eq!(
            dom.sweep(),
            SweepCounts {
                visited: 2,
                scratch: 1,
                ..SweepCounts::default()
            }
        );
    }

    /// K1: the sweep removes what a probe alone wrote, and what an earlier pass wrote or no
    /// stamp speaks for.
    #[test]
    fn the_sweep_leaves_placed_output_of_this_pass() {
        let counts = |visited, stale, scratch| SweepCounts {
            visited,
            stale,
            scratch,
            demoted: 0,
        };
        for (steps, left, found) in [
            (&[Put(Probe)][..], None, counts(1, 0, 1)),
            (&[Put(Definitive)], Some(1), counts(1, 0, 0)),
            (&[Put(Probe), Move(Definitive)], None, counts(1, 0, 1)),
            (
                &[Put(Definitive), Put(Probe), Put(Definitive)],
                Some(3),
                counts(1, 0, 0),
            ),
            (&[Put(Definitive), NewPass], None, counts(1, 1, 0)),
            (
                &[Put(Definitive), NewPass, Take(Probe)],
                None,
                counts(0, 0, 0),
            ),
        ] {
            let (mut dom, node) = after(steps);
            dom.sweep_output();
            assert_eq!(state(&dom, node).0, left, "{steps:?}");
            assert_eq!(dom.last_sweep(), found, "{steps:?}");
        }

        let mut dom = EcsDom::new();
        let node = dom.world_mut().spawn((InColumn(1),));
        dom.sweep_output();
        assert_eq!(state(&dom, node).0, None);
        assert_eq!(dom.last_sweep(), counts(1, 1, 0));
    }

    #[test]
    fn the_sweep_removes_old_stamps() {
        let (mut dom, node) = after(&[Put(Definitive), NewPass]);
        dom.sweep_output();
        assert!(dom.world().get::<&LayoutStamp>(node).is_err());
    }

    /// K3: a layout that ends on a probe over placed output is counted, whether the probe
    /// wrote or removed; a probe's move changes nothing.
    #[test]
    fn the_sweep_counts_placed_output_that_a_probe_touched_last() {
        for (last, demoted, left) in [
            (Put(Probe), 1, None),
            (Take(Probe), 1, None),
            (Move(Probe), 0, Some(1)),
        ] {
            let (mut dom, node) = after(&[Put(Definitive), last]);
            assert_eq!(dom.sweep().demoted, demoted, "{last:?}");
            assert_eq!(state(&dom, node).0, left, "{last:?}");
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "a layout ended on a probe")]
    fn a_layout_that_ends_on_a_probe_stops_a_debug_build() {
        let (mut dom, _) = after(&[Put(Definitive), Put(Probe)]);
        dom.sweep_output();
    }

    #[test]
    fn only_a_change_of_output_invalidates_the_published_pass() {
        let published = |last: Option<Step>| {
            let mut dom = EcsDom::new();
            let node = dom.world_mut().spawn(());
            dom.screen_layout_pass(|dom| assert!(dom.put_output(node, InColumn(1), Definitive)));
            match last {
                Some(Put(placement)) => _ = dom.put_output(node, InColumn(2), placement),
                Some(Move(placement)) => _ = dom.output_mut::<InColumn>(node, placement),
                Some(Take(placement)) => _ = dom.take_output::<InColumn>(node, placement),
                Some(NewPass) => dom.begin_layout_pass(),
                None => {
                    dom.output_mut::<LayoutBox>(node, Definitive);
                    dom.take_output::<LayoutBox>(node, Definitive);
                    let gone = dom.world_mut().spawn(());
                    dom.world_mut().despawn(gone).unwrap();
                    assert!(!dom.put_output(gone, InColumn(2), Definitive));
                }
            }
            dom.screen_geometry().is_some()
        };
        assert!(published(None), "nothing there to change");
        assert!(published(Some(Move(Probe))), "a probe gets no placed value");
        for last in [
            Put(Probe),
            Put(Definitive),
            Move(Definitive),
            Take(Probe),
            Take(Definitive),
            NewPass,
        ] {
            assert!(!published(Some(last)), "{last:?}");
        }
    }
}
