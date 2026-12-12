//! Sibling combinators in one rank pass. The suffix has its own physical
//! subject, so its ranks advance independently of the requesting stream.

use super::super::matching::{local, shift};
use super::{Mode, NthDirection, Pass, Totals, C};
use elidex_ecs::{EcsDom, Entity};

pub(super) struct ParentResult<'s> {
    occurrence: &'s C,
    parent: Entity,
    host: Option<Entity>,
    matched: bool,
}

pub(super) struct Sibling<'s> {
    occurrence: &'s C,
    left: Pass<'s>,
    demand: usize,
    matched: bool,
    // In document order examine only the newly eligible prefix.
    examined: Option<(Entity, usize)>,
    // In reverse order a witness is valid until the right side reaches it.
    witness: Option<usize>,
}

impl<'s> Mode<'_, 's> {
    pub(in crate::selector) fn shift(
        &mut self,
        components: &'s [C],
        node: Entity,
        dom: &EcsDom,
        host: Option<Entity>,
    ) -> Option<bool> {
        Some(match self {
            Self::Probe => return None,
            Self::Direct => shift(components, node, dom, host, false),
            Self::Ancestor if matches!(components[0], C::GeneralSibling) => {
                // One right demand, with no index in the ancestor's own
                // population. Stop at the ancestor itself by identity.
                let Some(first) = dom
                    .get_parent(node)
                    .and_then(|p| dom.first_element_child(p))
                else {
                    return Some(false);
                };
                if first == node {
                    return Some(false);
                }
                Sibling::new(&components[0], NthDirection::FromStart, first).forward(
                    &components[1..],
                    node,
                    dom,
                    host,
                )
            }
            Self::Ancestor => shift(components, node, dom, host, true),
            Self::Stream(pass, _, index) => pass.shift(components, node, *index, dom, host),
        })
    }
}

impl<'s> Pass<'s> {
    fn shift(
        &mut self,
        components: &'s [C],
        node: Entity,
        index: usize,
        dom: &EcsDom,
        host: Option<Entity>,
    ) -> bool {
        let occurrence = &components[0];
        if matches!(occurrence, C::Child | C::Descendant) {
            let Some(parent) = dom.get_parent(node) else {
                return false;
            };
            // The right compound has already matched. During this immutable
            // read all siblings see the same parent and ancestor chain.
            let answers = &mut self.totals.parents;
            if let Some(answer) = answers.iter().find(|a| {
                std::ptr::eq(a.occurrence, occurrence) && a.parent == parent && a.host == host
            }) {
                return answer.matched;
            }
            #[cfg(test)]
            super::stats::record(|s| s.parents += 1);
            let matched = shift(components, node, dom, host, true);
            answers.push(ParentResult {
                occurrence,
                parent,
                host,
                matched,
            });
            return matched;
        }
        if self.direction == NthDirection::FromStart && index == 1 {
            return false;
        }
        let slot = self
            .siblings
            .iter()
            .position(|s| std::ptr::eq(s.occurrence, occurrence))
            .unwrap_or_else(|| {
                self.siblings
                    .push(Sibling::new(occurrence, self.direction, self.first));
                self.siblings.len() - 1
            });
        let sibling = &mut self.siblings[slot];
        debug_assert!(index >= sibling.demand);
        if index == sibling.demand {
            return sibling.matched;
        }
        sibling.demand = index;
        // Only completed parent searches travel with this read. Population
        // totals, type counts and sibling witnesses belong to the left pass.
        sibling.left.totals.parents = std::mem::take(&mut self.totals.parents);
        let suffix = &components[1..];
        sibling.matched = match (occurrence, self.direction) {
            (C::AdjacentSibling, dir) => dom.prev_element_sibling(node).is_some_and(|prev| {
                let i = if dir == NthDirection::FromStart {
                    index - 1
                } else {
                    index + 1
                };
                sibling.test(suffix, prev, i, dom, host)
            }),
            (C::GeneralSibling, NthDirection::FromStart) => {
                sibling.forward(suffix, node, dom, host)
            }
            (C::GeneralSibling, NthDirection::FromEnd) => sibling.reverse(suffix, node, dom, host),
            _ => unreachable!("sibling shift"),
        };
        self.totals.parents = std::mem::take(&mut sibling.left.totals.parents);
        sibling.matched
    }
}

impl<'s> Sibling<'s> {
    fn new(occurrence: &'s C, direction: NthDirection, first: Entity) -> Self {
        Self {
            occurrence,
            left: Pass::new(direction, first, Totals::default()),
            demand: 0,
            matched: false,
            examined: None,
            witness: None,
        }
    }

    fn test(
        &mut self,
        suffix: &'s [C],
        node: Entity,
        i: usize,
        dom: &EcsDom,
        host: Option<Entity>,
    ) -> bool {
        #[cfg(test)]
        {
            super::stats::entry(i);
            super::stats::record(|s| {
                if matches!(self.occurrence, C::AdjacentSibling) {
                    s.adjacent += 1;
                } else {
                    s.general += 1;
                }
            });
        }
        local(
            suffix,
            node,
            dom,
            host,
            &mut Mode::Stream(&mut self.left, self.occurrence, i),
        )
        .expect("left stream")
    }

    fn forward(
        &mut self,
        suffix: &'s [C],
        right: Entity,
        dom: &EcsDom,
        host: Option<Entity>,
    ) -> bool {
        if self.matched {
            return true;
        }
        let (mut node, mut i) = self.examined.unwrap_or((self.left.first, 1));
        while node != right {
            if self.test(suffix, node, i, dom, host) {
                return true;
            }
            let Some(next) = dom.next_element_sibling(node) else {
                return false;
            };
            node = next;
            i += 1;
        }
        // This right element becomes eligible at the next demand.
        self.examined = Some((node, i));
        false
    }

    fn reverse(
        &mut self,
        suffix: &'s [C],
        right: Entity,
        dom: &EcsDom,
        host: Option<Entity>,
    ) -> bool {
        if let Some(index) = self.witness {
            if index == 0 {
                return false;
            }
            if self.demand < index {
                return true;
            }
        }
        let mut node = right;
        let mut i = self.demand;
        while let Some(prev) = dom.prev_element_sibling(node) {
            i += 1;
            if self.test(suffix, prev, i, dom, host) {
                self.witness = Some(i);
                return true;
            }
            node = prev;
        }
        // Every later demand has a subset of this exhausted prefix.
        self.witness = Some(0);
        false
    }
}
