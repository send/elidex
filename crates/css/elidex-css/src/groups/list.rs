//! CSSOM §6.4.1 and CSS Conditional 3 §7. Project direct children only.
use super::{Child, Condition, Group, GroupId};
use crate::media::MediaQueryList;
use crate::Stylesheet;

/// CSSOM §6.4.2 and CSS Conditional 3 §7.1 type constants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum RuleKind {
    Style = 1,
    Media = 4,
    Supports = 12,
}

impl Stylesheet {
    /// Return direct children in CSSOM order. A stale parent has no children.
    pub fn visible_rules(&self, parent: Option<u64>) -> impl Iterator<Item = (u64, RuleKind)> + '_ {
        let children = match parent {
            None => self.tree.roots.as_slice(),
            Some(id) => self
                .group_rule(id)
                .map_or(&[][..], |g| g.children.as_slice()),
        };
        children.iter().filter_map(|child| match *child {
            Child::Style(i) => Some((self.rules[i].rule_id, RuleKind::Style)),
            Child::Group(i) => {
                let group = self.tree.group(i);
                Some((group.rule_id, group.kind()))
            }
            Child::Page(_) | Child::Keyframes(_) => None,
        })
    }

    fn group_rule(&self, id: u64) -> Option<&Group> {
        self.tree.group_id(id).map(|i| self.tree.group(i))
    }

    #[must_use]
    pub fn parent_rule(&self, id: u64) -> Option<(u64, RuleKind)> {
        let parent: GroupId = if let Some(group) = self.group_rule(id) {
            group.parent?
        } else {
            self.rules.iter().find(|rule| rule.rule_id == id)?.parent?
        };
        let group = self.tree.group(parent);
        Some((group.rule_id, group.kind()))
    }

    #[must_use]
    pub fn media_list(&self, id: u64) -> Option<&MediaQueryList> {
        match &self.group_rule(id)?.condition {
            Condition::Media(list) => Some(list),
            Condition::Supports { .. } => None,
        }
    }

    #[must_use]
    pub fn condition_text(&self, id: u64) -> Option<String> {
        Some(match &self.group_rule(id)?.condition {
            Condition::Media(list) => list.to_string(),
            Condition::Supports { text, .. } => text.clone(),
        })
    }

    /// CSS Conditional 3 §7.3–4. Ancestor conditions affect application only.
    #[must_use]
    pub fn condition_matches(
        &self,
        id: u64,
        environment: Option<&crate::media::MediaEnvironment>,
    ) -> bool {
        self.group_rule(id)
            .is_some_and(|group| match &group.condition {
                Condition::Media(list) => {
                    environment.is_some_and(|env| crate::media::evaluate(list, env))
                }
                Condition::Supports { matches, .. } => *matches,
            })
    }

    #[must_use]
    pub fn single_rule_id(&self) -> Option<u64> {
        match self.tree.roots.as_slice() {
            [Child::Style(i)] => Some(self.rules[*i].rule_id),
            [Child::Group(i)] => Some(self.tree.group(*i).rule_id),
            _ => None,
        }
    }
}

impl Group {
    fn kind(&self) -> RuleKind {
        match self.condition {
            Condition::Media(_) => RuleKind::Media,
            Condition::Supports { .. } => RuleKind::Supports,
        }
    }
}
