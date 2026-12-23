//! CSS Conditional 3 §2. Keep the author tree while sharing leaves with
//! the source-ordered cascade, animation and page collections.
use crate::{
    media::{evaluate, MediaEnvironment, MediaQueryList},
    CssRule, Stylesheet,
};

#[derive(Clone, Debug)]
pub(crate) enum Condition {
    Media(MediaQueryList),
    Supports(bool),
}

/// Stable within one parsed stylesheet. Group slots are never reordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupId(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Child {
    Style(u64),
    Group(GroupId),
    Keyframes(usize),
    Page(usize),
}

#[derive(Clone, Debug)]
pub(crate) struct Group {
    pub parent: Option<GroupId>,
    pub condition: Condition,
    pub header: String,
    pub children: Vec<Child>,
}

/// Ordered rule identities. Style rule IDs survive top-level insertions and deletions.
#[derive(Clone, Debug, Default)]
pub struct RuleTree {
    pub(crate) roots: Vec<Child>,
    groups: Vec<Group>,
}

impl RuleTree {
    pub(crate) fn append(&mut self, parent: Option<GroupId>, child: Child) {
        match parent {
            Some(id) => self.groups[id.0].children.push(child),
            None => self.roots.push(child),
        }
    }

    pub(crate) fn create(
        &mut self,
        parent: Option<GroupId>,
        condition: Condition,
        header: String,
    ) -> GroupId {
        let id = GroupId(self.groups.len());
        self.groups.push(Group {
            parent,
            condition,
            header,
            children: Vec::new(),
        });
        self.append(parent, Child::Group(id));
        id
    }

    pub(crate) fn group(&self, id: GroupId) -> &Group {
        &self.groups[id.0]
    }

    /// A leaf applies only when every enclosing condition matches.
    #[must_use]
    pub fn active(&self, mut parent: Option<GroupId>, env: &MediaEnvironment) -> bool {
        while let Some(id) = parent {
            let group = self.group(id);
            let matches = match &group.condition {
                Condition::Media(query) => evaluate(query, env),
                Condition::Supports(value) => *value,
            };
            if !matches {
                return false;
            }
            parent = group.parent;
        }
        true
    }

    #[cfg(test)]
    pub(crate) fn depth(&self, mut parent: Option<GroupId>) -> usize {
        let mut n = 0;
        while let Some(id) = parent {
            n += 1;
            parent = self.group(id).parent;
        }
        n
    }
}

/// An at-rule leaf, including its original text for CSSOM edits.
#[derive(Clone, Debug)]
pub struct AtRule<T> {
    pub parent: Option<GroupId>,
    pub value: T,
    pub(crate) source: String,
}

impl Stylesheet {
    /// Insert before the named top-level style rule, or append after all groups.
    pub fn insert_style(&mut self, index: usize, mut rule: CssRule) {
        rule.rule_id = self.next_rule_id;
        self.next_rule_id = self.next_rule_id.saturating_add(1);
        let roots = &mut self.tree.roots;
        let pos = self
            .rules
            .get(index)
            .and_then(|next| roots.iter().position(|r| *r == Child::Style(next.rule_id)))
            .unwrap_or(roots.len());
        roots.insert(pos, Child::Style(rule.rule_id));
        self.rules.insert(index, rule);
    }

    /// Remove a top-level style rule by its index in the flattened list.
    pub fn remove_style(&mut self, index: usize) {
        let id = self.rules.remove(index).rule_id;
        self.tree.roots.retain(|item| *item != Child::Style(id));
    }
}
