//! CSSOM §6.4. Wrappers in a removed subtree keep one another alive.
//! Activate each component once during tracing, including wrappers reached
//! through an expando or an ephemeron. The session owns no JS references.

use std::collections::{HashMap, HashSet};

use super::super::host_data::HostData;
use super::super::value::ObjectId;
use super::super::wrapper_intern::{WrapperOwner, WrapperSubkey};

#[derive(Default)]
pub(super) struct DetachedEdges {
    roots: HashMap<ObjectId, u64>,
    wrappers: HashMap<u64, Vec<ObjectId>>,
    pub(super) live: HashSet<u64>,
}

impl DetachedEdges {
    pub(super) fn snapshot(host: Option<&mut HostData>) -> Self {
        let mut edges = Self::default();
        let Some(hd) = host.filter(|hd| hd.is_bound()) else {
            return edges;
        };
        let members = hd.session().detached_rules.roots().clone();
        if !members.is_empty() {
            for (key, &id) in &hd.wrapper_store {
                if let (WrapperOwner::Entity(owner), WrapperSubkey::RuleId(rule)) =
                    (key.owner, key.subkey)
                {
                    if let Some(&root) = members.get(&(owner, rule)) {
                        edges.roots.insert(id, root);
                        edges.wrappers.entry(root).or_default().push(id);
                    }
                }
            }
        }
        edges
    }

    pub(super) fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }

    pub(super) fn trace(&mut self, id: ObjectId, marks: &mut [u64], work: &mut Vec<u32>) {
        if let Some(&root) = self.roots.get(&id) {
            if self.live.insert(root) {
                for &member in &self.wrappers[&root] {
                    super::mark_object(member, marks, work);
                }
            }
        }
    }
}
