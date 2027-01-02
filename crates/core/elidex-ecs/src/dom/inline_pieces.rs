//! Addresses into retained flows, in CSSOM View §6 content order.
use super::{EcsDom, Placement};
use crate::{column::ColumnPart, Entity, InlineFlow};
use elidex_plugin::Rect;
use std::collections::HashMap;

/// A hint for the current placement. The run owns all addresses.
#[derive(Debug)]
pub struct InlineBoxPieces(Entity);

/// Collect contributions before registering any box. A box shared with
/// another run cannot use a partial list, even if only one run was split.
#[derive(Default)]
pub struct ColumnBoxOwners(HashMap<Entity, Option<Entity>>);

impl ColumnBoxOwners {
    /// Record a whole run without creating an index on it.
    pub fn whole(&mut self, flow: &InlineFlow) {
        for fragment in &flow.fragments {
            for line in &fragment.lines {
                for start in &line.boxes {
                    self.0.insert(start.element, None);
                }
            }
        }
    }

    /// Link starts backwards, independently of their paint ordinals.
    pub fn split(&mut self, run: Entity, flow: &mut InlineFlow, vertical: bool) {
        flow.column_vertical = Some(vertical);
        for part in &mut flow.fragments {
            part.heads.clear();
            for (i, line) in part.lines.iter_mut().enumerate().rev() {
                for (j, start) in line.boxes.iter_mut().enumerate().rev() {
                    start.next = part.heads.insert(start.element, (i, j));
                }
            }
            for &owner in part.heads.keys() {
                let key = self.0.entry(owner).or_insert(Some(run));
                if *key != Some(run) {
                    *key = None;
                }
            }
        }
    }

    /// Register only complete contributions, after definitive box writes.
    /// An unrelated placement may already own the key. Only a new
    /// definitive box write can invalidate it.
    pub fn register(self, dom: &mut EcsDom) {
        for (owner, key) in self.0 {
            if let Some(run) = key {
                dom.put_output(owner, InlineBoxPieces(run), Placement::Definitive);
            }
        }
    }
}

/// A checked view of the selected generation. Retaining the flow borrow
/// keeps the validated addresses stable through the last callback.
pub struct InlinePieces<'a> {
    flow: hecs::Ref<'a, InlineFlow>,
    run: Entity,
    owner: Entity,
    vertical: bool,
    generation: u32,
}

impl EcsDom {
    /// Collect untransformed line rectangles for diagnostics, including
    /// legacy producers that cannot persist a flow.
    #[must_use]
    pub fn inline_rects(&self, owner: Entity, page: Option<u32>) -> Option<Vec<Rect>> {
        let mut lines = Vec::new();
        if self.visit_inline_pieces(owner, page, |rect, _| lines.push(rect)) {
            return Some(lines);
        }
        if page.is_none() {
            self.screen_geometry()?;
        }
        let layout = self.output::<elidex_plugin::LayoutBox>(owner)?;
        if layout.layout_generation != page.unwrap_or(0) {
            return None;
        }
        self.output::<elidex_plugin::InlineClientRects>(owner)
            .map(|legacy| legacy.0.clone())
    }

    /// Visit the complete set or leave the original reader in charge.
    #[must_use]
    pub fn visit_inline_pieces(
        &self,
        owner: Entity,
        page: Option<u32>,
        mut visit: impl FnMut(Rect, ColumnPart),
    ) -> bool {
        let Some(index) = self.selected_pieces(owner, page) else {
            return false;
        };
        index.visit_until(|rect, part| {
            visit(rect, part);
            false
        });
        true
    }

    /// Resolve the screen placement once for picking or offset queries.
    #[must_use]
    pub fn inline_pieces(&self, owner: Entity) -> Option<InlinePieces<'_>> {
        self.selected_pieces(owner, None)
    }

    fn selected_pieces(&self, owner: Entity, page: Option<u32>) -> Option<InlinePieces<'_>> {
        let run = self.output::<InlineBoxPieces>(owner)?.0;
        if page.is_none() {
            self.screen_geometry()?;
        }
        let generation = page.unwrap_or(0);
        let flow = self.output::<InlineFlow>(run)?;
        let vertical = flow.column_vertical?;
        let mut found = false;
        for part in flow.fragments.iter().filter(|f| f.generation == generation) {
            let Some(&head) = part.heads.get(&owner) else {
                continue;
            };
            let mut slot = head;
            loop {
                let start = part.lines.get(slot.0)?.boxes.get(slot.1)?;
                if start.element != owner {
                    return None;
                }
                found = true;
                let Some(next) = start.next else { break };
                if next <= slot {
                    return None;
                }
                slot = next;
            }
        }
        found.then_some(InlinePieces {
            flow,
            run,
            owner,
            vertical,
            generation,
        })
    }
}

impl InlinePieces<'_> {
    /// Stop at the first accepted piece.
    pub fn visit_until(&self, mut visit: impl FnMut(Rect, ColumnPart) -> bool) {
        for part in self
            .flow
            .fragments
            .iter()
            .filter(|f| f.generation == self.generation)
        {
            let mut slot = part.heads.get(&self.owner).copied();
            while let Some((i, j)) = slot {
                let line = &part.lines[i];
                let start = &line.boxes[j];
                if visit(
                    start.physical_rect(line, self.vertical),
                    ColumnPart::Line(self.run, part.column),
                ) {
                    return;
                }
                slot = start.next;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InlineBoxStart, InlineFlowLine, InlineFlowRun};
    use elidex_plugin::InlineClientRects;

    fn line(owner: Entity, x: f32) -> InlineFlowLine {
        InlineFlowLine {
            inline_end: 0.,
            inline_origin: 0.,
            block_start: 10.,
            block_size: 20.,
            justify_word_spacing: 0.,
            runs: vec![InlineFlowRun::Text {
                entity: owner,
                text: "a".into(),
                inline_start: x,
                baseline: 0.,
            }],
            boxes: vec![InlineBoxStart {
                element: owner,
                rect: Rect::new(1., 2., 30., 20.),
                fragment: 0,
                before_run: 0,
                next: None,
                geometry_only: false,
            }]
            .into(),
        }
    }

    #[test]
    fn legacy_diagnostics_require_the_selected_generation() {
        let mut dom = EcsDom::new();
        let owner = dom.world_mut().spawn(());
        let rect = Rect::new(0., 1., 2., 3.);
        dom.begin_layout_pass();
        dom.put_output(
            owner,
            elidex_plugin::LayoutBox {
                layout_generation: 2,
                ..Default::default()
            },
            Placement::Definitive,
        );
        dom.put_output(owner, InlineClientRects(vec![rect]), Placement::Definitive);
        assert_eq!(dom.inline_rects(owner, None), None);
        assert_eq!(dom.inline_rects(owner, Some(1)), None);
        assert_eq!(dom.inline_rects(owner, Some(2)), Some(vec![rect]));
    }

    use elidex_plugin::LayoutBox;
    use Placement::Definitive;

    fn publish(dom: &mut EcsDom, run: Entity, owner: Entity, x: f32) {
        let mut owners = ColumnBoxOwners::default();
        let mut flow = InlineFlow::single(0, vec![line(owner, x), line(owner, x + 10.)]);
        owners.split(run, &mut flow, false);
        dom.put_output(run, flow, Definitive);
        owners.register(dom);
    }

    #[test]
    fn definitive_placement_severs_the_key_without_touching_the_old_flow() {
        let mut dom = EcsDom::new();
        let owner = dom.world_mut().spawn(());
        let old = dom.world_mut().spawn(());
        let new = dom.world_mut().spawn(());
        dom.begin_layout_pass();
        for replacement in 0..3 {
            publish(&mut dom, old, owner, 1.);
            dom.put_output(owner, LayoutBox::default(), Definitive);
            assert!(dom.output::<InlineBoxPieces>(owner).is_none());
            match replacement {
                0 => {} // Block placement alone.
                1 => {
                    dom.put_output(
                        new,
                        InlineFlow::single(0, vec![line(owner, 50.)]),
                        Definitive,
                    );
                }
                _ => publish(&mut dom, new, owner, 50.),
            }
            assert!(dom.output::<InlineFlow>(old).unwrap().fragments[0]
                .heads
                .contains_key(&owner));
            assert_eq!(
                dom.inline_rects(owner, Some(0)),
                (replacement == 2)
                    .then(|| vec![Rect::new(51., 12., 30., 20.), Rect::new(61., 12., 30., 20.)])
            );
        }
    }

    #[test]
    fn direct_put_only_breaks_addresses_on_definitive_replacement() {
        let mut dom = EcsDom::new();
        let owner = dom.world_mut().spawn(());
        dom.begin_layout_pass();
        dom.put_output(owner, LayoutBox::default(), Definitive);
        publish(&mut dom, owner, owner, 0.);
        dom.output_mut::<LayoutBox>(owner, Definitive)
            .unwrap()
            .content
            .origin
            .x += 1.;
        assert!(dom.output::<InlineBoxPieces>(owner).is_some());
        dom.put_output(owner, LayoutBox::default(), Placement::Probe);
        assert!(dom.output::<InlineBoxPieces>(owner).is_some());
        dom.put_output(owner, LayoutBox::default(), Definitive);
        assert!(dom.output::<InlineBoxPieces>(owner).is_none());
    }

    #[test]
    fn revisiting_an_old_run_keeps_the_replacement_column_key() {
        let mut dom = EcsDom::new();
        let owner = dom.world_mut().spawn(());
        let old = dom.world_mut().spawn(());
        let new = dom.world_mut().spawn(());
        dom.screen_layout_pass(|dom| {
            dom.put_output(owner, LayoutBox::default(), Definitive);
            publish(dom, old, owner, 1.);
            dom.put_output(owner, LayoutBox::default(), Definitive);
            publish(dom, new, owner, 50.);
            let mut owners = ColumnBoxOwners::default();
            owners.whole(&dom.output::<InlineFlow>(old).unwrap());
            owners.register(dom);
        });
        assert_eq!(
            dom.inline_rects(owner, None),
            Some(vec![
                Rect::new(51., 12., 30., 20.),
                Rect::new(61., 12., 30., 20.)
            ])
        );
    }

    #[test]
    fn mixed_runs_never_install_a_partial_answer() {
        let mut dom = EcsDom::new();
        let owner = dom.world_mut().spawn(());
        let other = dom.world_mut().spawn(());
        dom.begin_layout_pass();
        for whole in [false, true] {
            for order in [[owner, other], [other, owner]] {
                let mut owners = ColumnBoxOwners::default();
                for run in order {
                    let mut flow = InlineFlow::single(0, vec![line(owner, 0.)]);
                    if whole && run == other {
                        owners.whole(&flow);
                    } else {
                        owners.split(run, &mut flow, false);
                    }
                    dom.put_output(run, flow, Definitive);
                }
                owners.register(&mut dom);
                assert!(dom.output::<InlineBoxPieces>(owner).is_none());
            }
        }
    }

    #[test]
    fn stale_or_malformed_flow_falls_back_before_any_callback() {
        let mut dom = EcsDom::new();
        let owner = dom.world_mut().spawn(());
        let run = dom.world_mut().spawn(());
        let rect = Rect::new(3., 4., 10., 20.);
        dom.screen_layout_pass(|dom| {
            dom.put_output(owner, LayoutBox::default(), Definitive);
            dom.put_output(owner, InlineClientRects(vec![rect]), Definitive);
            publish(dom, run, owner, 1.);
            dom.output_mut::<InlineFlow>(run, Definitive)
                .unwrap()
                .fragments[0]
                .lines[1]
                .boxes[0]
                .next = Some((0, 0));
        });
        assert_eq!(dom.inline_rects(owner, None), Some(vec![rect]));
        dom.put_output(
            run,
            InlineFlow::single(0, vec![line(owner, 1.)]),
            Definitive,
        );
        assert_eq!(dom.inline_rects(owner, Some(0)), Some(vec![rect]));
        publish(&mut dom, run, run, 2.);
        assert_eq!(dom.inline_rects(owner, Some(0)), Some(vec![rect]));
        dom.take_output::<InlineFlow>(run, Definitive);
        assert_eq!(dom.inline_rects(owner, Some(0)), Some(vec![rect]));
        dom.world_mut().despawn(run).unwrap();
        assert_eq!(dom.inline_rects(owner, Some(0)), Some(vec![rect]));
        dom.screen_layout_pass(|_| {});
        assert!(dom.output::<InlineBoxPieces>(owner).is_none());
    }

    #[test]
    fn page_and_live_vertical_origins_are_resolved_on_the_selected_flow() {
        let mut dom = EcsDom::new();
        let owner = dom.world_mut().spawn(());
        dom.begin_layout_pass();
        let mut blank = line(owner, 0.);
        blank.runs.clear();
        blank.boxes[0].geometry_only = true;
        let mut flow = InlineFlow::single(2, vec![blank, line(owner, 10.)]);
        let mut owners = ColumnBoxOwners::default();
        owners.split(owner, &mut flow, true);
        dom.put_output(owner, flow, Definitive);
        owners.register(&mut dom);
        assert!(dom.inline_rects(owner, None).is_none());
        assert!(dom.inline_rects(owner, Some(1)).is_none());
        {
            let mut flow = dom.output_mut::<InlineFlow>(owner, Definitive).unwrap();
            let lines = &mut flow.fragments[0].lines;
            lines[0].inline_origin += 3.;
            lines[1].block_start += 50.;
            *lines[1].runs[0].inline_start_mut() += 3.;
        }
        assert_eq!(
            dom.inline_rects(owner, Some(2)).unwrap(),
            [Rect::new(12., 4., 20., 30.), Rect::new(62., 14., 20., 30.)]
        );
    }
}
