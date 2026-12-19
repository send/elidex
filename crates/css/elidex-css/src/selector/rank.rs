//! One immutable sibling population per filtered child lookup. Each pass
//! streams in the root direction. Positions skipped by short-circuiting
//! catch up only when demanded, using their own population predicate.

mod sibling;
use super::matching::{member, Host};
use super::{AnPlusB, NthDirection, PseudoClass, Selector, SelectorComponent as C};
use elidex_ecs::{EcsDom, Entity, Namespace};
use std::collections::HashMap;

pub(super) enum Mode<'a, 's> {
    Direct,
    Ancestor,
    Probe,
    // The owner identifies the stream, including during gap replay.
    Stream(&'a mut Pass<'s>, &'s C, usize),
}

pub(super) fn shifts_subject(c: &C) -> bool {
    matches!(
        c,
        C::Child | C::Descendant | C::AdjacentSibling | C::GeneralSibling
    )
}

pub(super) fn typed_endpoint(p: PseudoClass) -> bool {
    matches!(
        p,
        PseudoClass::FirstOfType | PseudoClass::LastOfType | PseudoClass::OnlyOfType
    )
}

pub(super) fn nested(list: &[Selector]) -> bool {
    #[cfg(test)]
    if stats::oracle() {
        return false;
    }
    list.iter().any(|branch| depends(&branch.components))
}

fn depends(components: &[C]) -> bool {
    components
        .iter()
        .take_while(|c| !matches!(c, C::Child | C::Descendant))
        .any(|c| match c {
            C::AdjacentSibling | C::GeneralSibling => true,
            C::NthChild {
                formula, filter, ..
            } => *formula != AnPlusB::IDENTITY || filter.as_deref().is_some_and(nested),
            C::NthOfType { formula, .. } => *formula != AnPlusB::IDENTITY,
            C::PseudoClass(p) => typed_endpoint(*p),
            C::MatchesAny(_, list) => nested(list),
            C::Not(inner) | C::HostFunction(inner) => depends(inner),
            _ => false,
        })
}

#[derive(Clone, Copy, Default)]
struct Cursor {
    index: usize,
    last: Option<Entity>,
    count: usize,
    matched: bool,
}

#[derive(Default)]
struct Names(HashMap<Namespace, HashMap<String, usize>>);

impl Names {
    fn advance(&mut self, dom: &EcsDom, node: Entity) -> Option<usize> {
        dom.with_tag_name(node, |name| {
            let name = name?;
            let names = self.0.entry(dom.namespace_of(node)).or_default();
            if let Some(n) = names.get_mut(name) {
                *n += 1;
                Some(*n)
            } else {
                names.insert(name.to_owned(), 1);
                Some(1)
            }
        })
    }

    fn count(&self, dom: &EcsDom, node: Entity) -> Option<usize> {
        dom.with_tag_name(node, |name| {
            self.0.get(&dom.namespace_of(node))?.get(name?).copied()
        })
    }
}

#[derive(Default)]
struct Totals<'s> {
    populations: Vec<(&'s C, usize)>,
    names: Option<Names>,
    parents: Vec<sibling::ParentResult<'s>>,
}

pub(super) struct Pass<'s> {
    direction: NthDirection,
    first: Entity,
    populations: Vec<(&'s C, Cursor)>,
    // Several type tests on one stream share a cursor. A different
    // enclosing filter may still have to replay an earlier interval.
    types: Vec<(&'s C, Cursor, Names)>,
    totals: Totals<'s>,
    siblings: Vec<sibling::Sibling<'s>>,
}

pub(super) fn root<'s>(
    owner: &'s C,
    list: Option<&'s [Selector]>,
    subject: Entity,
    dom: &EcsDom,
    host: Option<Host>,
) -> bool {
    let C::NthChild {
        direction, formula, ..
    } = owner
    else {
        unreachable!()
    };
    let guard = member(list, subject, dom, host, &mut Mode::Probe);
    if guard == Some(false) {
        return false;
    }
    let first = dom
        .get_parent(subject)
        .and_then(|p| match direction {
            NthDirection::FromStart => dom.first_element_child(p),
            NthDirection::FromEnd => dom.last_element_child(p),
        })
        .unwrap_or(subject);
    let mut pass = Pass::new(*direction, first, Totals::default());
    let mut count = 0;
    for (i, node) in stream(dom, first, *direction).enumerate() {
        #[cfg(test)]
        stats::record(|s| s.root += 1);
        let hit = (node == subject && guard == Some(true))
            || pass.accepts(owner, list, node, i + 1, dom, host);
        count += usize::from(hit);
        if node == subject {
            return hit && formula.matches(count);
        }
    }
    false
}

fn next(dom: &EcsDom, node: Entity, direction: NthDirection) -> Option<Entity> {
    match direction {
        NthDirection::FromStart => dom.next_element_sibling(node),
        NthDirection::FromEnd => dom.prev_element_sibling(node),
    }
}

fn stream(
    dom: &EcsDom,
    first: Entity,
    direction: NthDirection,
) -> impl Iterator<Item = Entity> + '_ {
    let mut last = None;
    std::iter::from_fn(move || {
        let node = match last {
            None => first,
            Some(n) => next(dom, n, direction)?,
        };
        last = Some(node);
        Some(node)
    })
}

impl Cursor {
    // The requesting stream already supplied its current element. Only
    // missing earlier elements cost additional physical visits.
    fn advance(
        &mut self,
        first: Entity,
        direction: NthDirection,
        dom: &EcsDom,
        node: Entity,
        index: usize,
    ) -> Entity {
        debug_assert!(self.index < index);
        self.index += 1;
        let current = if self.index == index {
            node
        } else {
            #[cfg(test)]
            stats::record(|s| s.replay += 1);
            self.last.map_or(first, |last| {
                next(dom, last, direction).expect("gap before candidate")
            })
        };
        self.last = Some(current);
        current
    }
}

impl<'s> Pass<'s> {
    fn new(direction: NthDirection, first: Entity, totals: Totals<'s>) -> Self {
        Self {
            direction,
            first,
            populations: Vec::new(),
            types: Vec::new(),
            totals,
            siblings: Vec::new(),
        }
    }

    fn accepts(
        &mut self,
        owner: &'s C,
        list: Option<&'s [Selector]>,
        node: Entity,
        index: usize,
        dom: &EcsDom,
        host: Option<Host>,
    ) -> bool {
        member(list, node, dom, host, &mut Mode::Stream(self, owner, index))
            .expect("stream membership")
    }

    fn total(
        &mut self,
        owner: &'s C,
        list: Option<&'s [Selector]>,
        dom: &EcsDom,
        host: Option<Host>,
    ) -> usize {
        if let Some((_, n)) = self
            .totals
            .populations
            .iter()
            .find(|(c, _)| std::ptr::eq(*c, owner))
        {
            return *n;
        }
        // Nested total passes may finish more totals. Only completed values
        // move between passes, never their cursors or partial counts.
        let mut pass = Self::new(self.direction, self.first, std::mem::take(&mut self.totals));
        let mut count = 0;
        for (i, node) in stream(dom, self.first, self.direction).enumerate() {
            #[cfg(test)]
            stats::record(|s| s.total += 1);
            count += usize::from(pass.accepts(owner, list, node, i + 1, dom, host));
        }
        self.totals = pass.totals;
        self.totals.populations.push((owner, count));
        count
    }

    pub(super) fn child(
        &mut self,
        owner: &'s C,
        list: Option<&'s [Selector]>,
        node: Entity,
        index: usize,
        dom: &EcsDom,
        host: Option<Host>,
    ) -> bool {
        let C::NthChild {
            direction, formula, ..
        } = owner
        else {
            unreachable!()
        };
        let guard = member(list, node, dom, host, &mut Mode::Probe);
        if guard == Some(false) {
            return false;
        }
        let slot = self
            .populations
            .iter()
            .position(|(c, _)| std::ptr::eq(*c, owner))
            .unwrap_or_else(|| {
                self.populations.push((owner, Cursor::default()));
                self.populations.len() - 1
            });
        // Copy out before recursing, since a dependency can grow the vector.
        let mut cursor = self.populations[slot].1;
        while cursor.index < index {
            let current = cursor.advance(self.first, self.direction, dom, node, index);
            cursor.matched = (cursor.index == index && guard == Some(true))
                || self.accepts(owner, list, current, cursor.index, dom, host);
            cursor.count += usize::from(cursor.matched);
        }
        self.populations[slot].1 = cursor;
        if !cursor.matched {
            return false;
        }
        let rank = if self.direction == *direction {
            cursor.count
        } else {
            self.total(owner, list, dom, host) - cursor.count + 1
        };
        formula.matches(rank)
    }

    fn typed(
        &mut self,
        owner: &'s C,
        index: usize,
        node: Entity,
        dom: &EcsDom,
        direction: NthDirection,
        formula: AnPlusB,
    ) -> bool {
        let slot = self
            .types
            .iter()
            .position(|(c, _, _)| std::ptr::eq(*c, owner))
            .unwrap_or_else(|| {
                self.types
                    .push((owner, Cursor::default(), Names::default()));
                self.types.len() - 1
            });
        let (_, cursor, names) = &mut self.types[slot];
        while cursor.index < index {
            let current = cursor.advance(self.first, self.direction, dom, node, index);
            // All type tests at this index use the same expanded name.
            // Keep the updated count instead of looking it up a second time.
            cursor.count = names.advance(dom, current).unwrap_or(0);
        }
        let seen = cursor.count;
        if seen == 0 {
            return false;
        }
        if self.direction == direction {
            return formula.matches(seen);
        }
        let totals = self.totals.names.get_or_insert_with(|| {
            let mut result = Names::default();
            for current in stream(dom, self.first, self.direction) {
                #[cfg(test)]
                stats::record(|s| s.total += 1);
                let _ = result.advance(dom, current);
            }
            result
        });
        totals
            .count(dom, node)
            .is_some_and(|n| formula.matches(n - seen + 1))
    }
}

impl Mode<'_, '_> {
    pub(super) fn typed(
        &mut self,
        c: &C,
        node: Entity,
        dom: &EcsDom,
        direct: impl FnOnce() -> bool,
    ) -> Option<bool> {
        use NthDirection::{FromEnd, FromStart};
        if matches!(self, Self::Direct | Self::Ancestor) {
            return Some(direct());
        }
        if !dom.is_element(node) || !dom.with_tag_name(node, |name| name.is_some()) {
            return Some(false);
        }
        if matches!(
            c,
            C::NthOfType {
                formula: AnPlusB::IDENTITY,
                ..
            }
        ) {
            return Some(true);
        }
        let Self::Stream(pass, owner, i) = self else {
            return None;
        };
        let mut test = |dir, f| pass.typed(owner, *i, node, dom, dir, f);

        Some(match c {
            C::NthOfType { direction, formula } => test(*direction, *formula),
            C::PseudoClass(PseudoClass::FirstOfType) => test(FromStart, AnPlusB::FIRST),
            C::PseudoClass(PseudoClass::LastOfType) => test(FromEnd, AnPlusB::FIRST),
            C::PseudoClass(PseudoClass::OnlyOfType) => {
                test(FromStart, AnPlusB::FIRST) && test(FromEnd, AnPlusB::FIRST)
            }
            _ => unreachable!(),
        })
    }
}

#[cfg(test)]
pub(super) mod stats {
    use std::cell::Cell;
    #[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct Counts {
        pub root: usize,
        pub replay: usize,
        pub total: usize,
        pub starts: usize,
        pub independent: usize,
        pub second: usize,
        pub identity: usize,
        pub filtered: usize,
        pub adjacent: usize,
        pub general: usize,
        pub parents: usize,
        pub ancestors: usize,
    }
    thread_local! {
        static TRACE: std::cell::RefCell<Option<Vec<usize>>> = const {std::cell::RefCell::new(None)};
        static COUNTS: Cell<Counts> = Cell::default();
        static ORACLE: Cell<bool> = const {Cell::new(false)};
    }
    pub(crate) fn trace(f: impl FnOnce()) -> Vec<usize> {
        TRACE.set(Some(Vec::new()));
        f();
        TRACE.take().unwrap()
    }
    pub(crate) fn entry(i: usize) {
        TRACE.with_borrow_mut(|trace| {
            if let Some(entries) = trace {
                entries.push(i);
            }
        });
    }
    pub(crate) fn record(f: impl FnOnce(&mut Counts)) {
        COUNTS.with(|cell| {
            let mut n = cell.get();
            f(&mut n);
            cell.set(n);
        });
    }
    pub(crate) fn oracle() -> bool {
        ORACLE.get()
    }
    pub(crate) fn measure<T>(independent: bool, f: impl FnOnce() -> T) -> (T, Counts) {
        COUNTS.set(Counts::default());
        ORACLE.set(independent);
        let result = f();
        ORACLE.set(false);
        (result, COUNTS.take())
    }
}
