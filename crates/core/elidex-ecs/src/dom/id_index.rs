//! DOM §§4.2.4, 4.9. Nonempty IDs in one light tree. Only duplicate
//! lookup needs tree order, so mutations never maintain an ordering.
use super::{Attributes, EcsDom};
use elidex_plugin::DomString;
use hecs::Entity;
use indexmap::IndexSet;
use std::collections::{hash_map::Entry, HashMap};
use std::sync::{atomic::Ordering, OnceLock};

#[cfg(test)]
thread_local! {
    pub(super) static BUILDS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
    pub(super) static VERSION_VISITS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
    pub(super) static VERIFIED_VISITS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
    pub(super) static SUBTREE_VISITS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
    pub(super) static LOOKUP_VISITS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}

#[derive(Default)]
pub(super) struct IdIndex(OnceLock<IdTable>);

impl IdIndex {
    // Only a nonempty root lookup enters here. A shared reader sees
    // the complete table or waits for the first reader to finish.
    pub(super) fn for_lookup(&self, dom: &EcsDom, root: Entity) -> &IdTable {
        self.0.get_or_init(|| {
            let table = IdTable::from_tree(dom, root);
            dom.built_id_roots.fetch_add(1, Ordering::Relaxed);
            #[cfg(test)]
            BUILDS.with(|n| n.set(n.get() + 1));
            table
        })
    }
}

#[derive(Default)]
pub(super) struct IdTable(HashMap<DomString, Candidates>);

pub(super) enum Candidates {
    One(Entity),
    Many(Box<IndexSet<Entity>>),
}

impl IdTable {
    pub(super) fn candidates(&self, id: &DomString) -> Option<&Candidates> {
        self.0.get(id)
    }

    fn add(&mut self, id: &DomString, node: Entity) {
        match self.0.entry(id.clone()) {
            Entry::Vacant(e) => {
                e.insert(Candidates::One(node));
            }
            Entry::Occupied(mut e) => match e.get_mut() {
                Candidates::One(first) if *first != node => {
                    let pair = IndexSet::from([*first, node]);
                    e.insert(Candidates::Many(Box::new(pair)));
                }
                Candidates::One(_) => {}
                Candidates::Many(set) => {
                    set.insert(node);
                }
            },
        }
    }

    fn remove(&mut self, id: &DomString, node: Entity) {
        match self.0.get_mut(id) {
            Some(Candidates::One(first)) if *first == node => {
                self.0.remove(id);
                if self.0.is_empty() {
                    self.0 = HashMap::new();
                }
            }
            Some(Candidates::Many(set)) => {
                set.swap_remove(&node);
                if set.len() == 1 {
                    let remaining = set[0];
                    self.0.insert(id.clone(), Candidates::One(remaining));
                }
            }
            _ => {}
        }
    }
}

impl EcsDom {
    // Mutations hold exclusive access to the DOM. The counter only
    // skips component reads, the OnceLock publishes the table.
    pub(super) fn despawn_indexed_entity(&mut self, entity: Entity) {
        let built = *self.built_id_roots.get_mut() != 0
            && self
                .world
                .get::<&IdIndex>(entity)
                .is_ok_and(|state| state.0.get().is_some());
        if self.world.despawn(entity).is_ok() && built {
            *self.built_id_roots.get_mut() -= 1;
        }
    }

    pub(super) fn update_id(
        &self,
        root: Entity,
        node: Entity,
        old: Option<&DomString>,
        new: Option<&DomString>,
    ) {
        if self.built_id_roots.load(Ordering::Relaxed) == 0 {
            return;
        }
        if let Ok(mut state) = self.world.get::<&mut IdIndex>(root) {
            let Some(table) = state.0.get_mut() else {
                return;
            };
            if let Some(id) = old.filter(|id| !id.is_empty()) {
                table.remove(id, node);
            }
            if let Some(id) = new.filter(|id| !id.is_empty()) {
                table.add(id, node);
            }
        }
    }

    pub(super) fn update_subtree_ids(&self, root: Entity, node: Entity, add: bool) {
        if self.built_id_roots.load(Ordering::Relaxed) == 0 {
            return;
        }
        let Ok(mut state) = self.world.get::<&mut IdIndex>(root) else {
            return;
        };
        let Some(table) = state.0.get_mut() else {
            return;
        };
        // The first node's siblings are outside this edit. Save a resume
        // point only when descending past an outstanding sibling.
        let mut resume = Vec::new();
        let mut current = Some(node);
        let mut remaining = self.world.len();
        while let Some(child) = current {
            if remaining == 0 {
                break;
            }
            remaining -= 1;
            let mut query = self.world.query_one::<(
                &super::TreeRelation,
                Option<&Attributes>,
                Option<&super::ShadowRoot>,
            )>(child);
            let Ok((links, attrs, shadow)) = query.get() else {
                break;
            };
            let sibling = if child == node {
                None
            } else {
                links.prev_sibling()
            };
            if shadow.is_none() {
                #[cfg(test)]
                SUBTREE_VISITS.with(|n| n.set(n.get() + 1));
                if let Some(id) = attrs.and_then(|a| a.get("id")).filter(|id| !id.is_empty()) {
                    if add {
                        table.add(id, child);
                    } else {
                        table.remove(id, child);
                    }
                }
                if let Some(last) = links.last_child() {
                    if let Some(next) = sibling {
                        resume.push(next);
                    }
                    current = Some(last);
                    continue;
                }
            }
            current = sibling.or_else(|| resume.pop());
        }
    }

    pub(super) fn clear_ids(&mut self, node: Entity) {
        if *self.built_id_roots.get_mut() == 0 {
            return;
        }
        if let Ok(state) = self.world.query_one_mut::<&mut IdIndex>(node) {
            if let Some(table) = state.0.get_mut() {
                *table = IdTable::default();
            }
        }
    }

    pub(super) fn rebuild_ids(&self) {
        for (root, state) in &mut self.world.query::<(Entity, &mut IdIndex)>() {
            if let Some(table) = state.0.get_mut() {
                *table = IdTable::from_tree(self, root);
            }
        }
    }
}

impl IdTable {
    fn from_tree(dom: &EcsDom, root: Entity) -> Self {
        let mut table = Self::default();
        let mut seen = std::collections::HashSet::from([root]);
        let mut stack = vec![root];
        while let Some(parent) = stack.pop() {
            let _ = dom.walk_structural_children(root, parent, |child| {
                if !dom.is_shadow_root(child) && seen.insert(child) {
                    dom.with_attribute(child, "id", |id| {
                        if let Some(id) = id.filter(|v| !v.is_empty()) {
                            table.add(id, child);
                        }
                    });
                    stack.push(child);
                }
            });
        }
        table
    }
}

#[cfg(test)]
impl IdIndex {
    pub(super) fn check_tree(dom: &EcsDom, root: Entity) {
        use std::collections::HashSet;
        let mut expected: HashMap<DomString, HashSet<Entity>> = HashMap::new();
        let mut stack = vec![root];
        while let Some(parent) = stack.pop() {
            let mut next = dom.get_first_child(parent);
            while let Some(node) = next {
                next = dom.get_next_sibling(node);
                if dom.is_shadow_root(node) {
                    continue;
                }
                stack.push(node);
                if let Ok(attrs) = dom.world.get::<&Attributes>(node) {
                    if let Some(id) = attrs.get("id").filter(|id| !id.is_empty()) {
                        expected.entry(id.clone()).or_default().insert(node);
                    }
                }
            }
        }
        let actual = dom
            .world
            .query::<&Self>()
            .iter()
            .filter(|index| index.0.get().is_some())
            .count();
        assert_eq!(dom.built_id_roots.load(Ordering::Relaxed), actual);
        let state = dom.world.get::<&Self>(root).unwrap();
        let Some(table) = state.0.get() else {
            return;
        };
        assert_eq!(table.0.len(), expected.len());
        for (id, nodes) in expected {
            match &table.0[&id] {
                Candidates::One(node) => assert_eq!(nodes, HashSet::from([*node])),
                Candidates::Many(set) => {
                    assert!(set.len() > 1);
                    assert_eq!(nodes, set.iter().copied().collect());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "manual storage measurement with the parser cost inputs"]
    fn retained_id_storage() {
        for count in [1000, 2000] {
            for kind in ["absent", "unique", "duplicate"] {
                let mut dom = EcsDom::new();
                let root = dom.create_document_root();
                let parent = dom.create_element_ownerless_fixture("section", Attributes::default());
                for i in 0..count {
                    let mut attrs = Attributes::default();
                    match kind {
                        "unique" => {
                            attrs.set("id", format!("k{i}"));
                        }
                        "duplicate" => {
                            attrs.set("id", "same");
                        }
                        _ => {}
                    }
                    let child = dom.create_element_ownerless_fixture("div", attrs);
                    assert!(dom.append_child(parent, child));
                }
                assert!(dom.append_child(root, parent));
                assert_eq!(dom.find_by_id(root, "missing"), None);
                IdIndex::check_tree(&dom, root);
                for phase in ["attached", "destroyed"] {
                    if phase == "destroyed" {
                        assert!(dom.despawn_subtree(parent));
                    }
                    let state = dom.world.get::<&IdIndex>(root).unwrap();
                    let table = state.0.get().unwrap();
                    let units: usize = table.0.keys().map(DomString::len).sum();
                    let (mut nodes, mut capacity) = (0, 0);
                    for value in table.0.values() {
                        match value {
                            Candidates::One(_) => nodes += 1,
                            Candidates::Many(set) => {
                                nodes += set.len();
                                capacity += set.capacity();
                            }
                        }
                    }
                    println!("{kind} {count} {phase} keys={} slots={} units={units} candidates={nodes} set_slots={capacity}",table.0.len(),table.0.capacity());
                    if phase == "destroyed" {
                        assert_eq!(table.0.capacity(), 0);
                    }
                }
            }
        }
    }
}
