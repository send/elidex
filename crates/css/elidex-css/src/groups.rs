//! CSS Conditional 3 §2. Keep the author tree while sharing leaves with
//! the source-ordered cascade, animation and page collections.
mod edit;
mod list;
pub use list::RuleKind;
#[cfg(test)]
mod tests;
pub use edit::RuleEditError;

use crate::media::{evaluate, MediaEnvironment, MediaQueryList, MediaType, Qualifier};

#[derive(Clone, Debug)]
pub(crate) enum Condition {
    Media(MediaQueryList),
    Supports { matches: bool, text: String },
}

/// Preorder slot valid until the next structural edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupId(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Child {
    Style(usize),
    Group(GroupId),
    Keyframes(usize),
    Page(usize),
}

#[derive(Clone, Debug)]
pub(crate) struct Group {
    pub rule_id: u64,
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
        rule_id: u64,
    ) -> GroupId {
        let id = GroupId(self.groups.len());
        self.groups.push(Group {
            rule_id,
            parent,
            condition,
            header,
            children: Vec::new(),
        });
        self.append(parent, Child::Group(id));
        id
    }

    /// Update both the evaluator and the owner source. A query that ends
    /// inside a block must not consume a later query or a sibling on reparse.
    pub fn replace_media(&mut self, rule_id: u64, list: &MediaQueryList) -> bool {
        let Some(id) = self.group_id(rule_id) else {
            return false;
        };
        let group = &mut self.groups[id.0];
        let Condition::Media(current) = &mut group.condition else {
            return false;
        };
        let text = list
            .0
            .iter()
            .map(|query| elidex_plugin::css_serialization::complete_body(&query.to_string()))
            .collect::<Vec<_>>()
            .join(", ");
        *current = crate::media::parse_media_query_list(&text);
        group.header = format!("@media {text} {{");
        true
    }

    pub(crate) fn group_id(&self, rule_id: u64) -> Option<GroupId> {
        self.groups
            .iter()
            .position(|g| g.rule_id == rule_id)
            .map(GroupId)
    }

    pub(crate) fn group(&self, id: GroupId) -> &Group {
        &self.groups[id.0]
    }

    fn ancestors(&self, mut parent: Option<GroupId>) -> impl Iterator<Item = &Group> {
        std::iter::from_fn(move || {
            let group = self.group(parent?);
            parent = group.parent;
            Some(group)
        })
    }

    /// The media types that the enclosing `@media` rules name, for measurement:
    /// `all`, `screen`, `print` or `other` (also any query with `not`).
    #[must_use]
    pub fn media_named(&self, parent: Option<GroupId>) -> Vec<&'static str> {
        let mut named = Vec::new();
        for group in self.ancestors(parent) {
            if let Condition::Media(list) = &group.condition {
                named.extend(list.0.iter().map(|query| {
                    if matches!(query.qualifier, Some(Qualifier::Not)) {
                        return "other";
                    }
                    match query.media_type {
                        None | Some(MediaType::All) => "all",
                        Some(MediaType::Screen) => "screen",
                        Some(MediaType::Print) => "print",
                        Some(MediaType::Other(_)) => "other",
                    }
                }));
            }
        }
        named.sort_unstable();
        named.dedup();
        named
    }

    /// A leaf applies only when every enclosing condition matches.
    #[must_use]
    pub fn active(&self, parent: Option<GroupId>, env: &MediaEnvironment) -> bool {
        self.ancestors(parent).all(|group| match &group.condition {
            Condition::Media(query) => evaluate(query, env),
            Condition::Supports { matches, .. } => *matches,
        })
    }

    /// CSS Conditional 3 §2 and CSS Paged Media 3 §7.1: every enclosing
    /// media condition qualifies a nested page size declaration.
    #[must_use]
    pub fn depends_on_paper_size(&self, parent: Option<GroupId>) -> bool {
        self.ancestors(parent).any(|group| match &group.condition {
            Condition::Media(query) => query.depends_on_paper_size(),
            Condition::Supports { .. } => false,
        })
    }

    pub(crate) fn depth(&self, parent: Option<GroupId>) -> usize {
        self.ancestors(parent).count()
    }
}

/// An at-rule leaf, including its original text for CSSOM edits.
#[derive(Clone, Debug)]
pub struct AtRule<T> {
    pub parent: Option<GroupId>,
    pub value: T,
    pub(crate) source: String,
}
