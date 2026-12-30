//! The style rules of a sheet, with an index of the rules that an element can match.

use std::collections::HashMap;
use std::ops::{Deref, Range};
use std::sync::OnceLock;

use elidex_ecs::{EcsDom, Entity};

use crate::selector::{visit_keys, Key};
use crate::{CssRule, GroupId, Stylesheet};

/// The rules of a sheet in source order. [`Self::edit`] is the only way to write them, and
/// drops the index, which the next question builds. A sheet that only script edits is never
/// asked: the cascade parses its text again.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rules {
    list: Vec<CssRule>,
    index: OnceLock<Index>,
}

/// Positions of rules, ascending in each list.
#[derive(Clone, Debug, Default)]
struct Index {
    ids: HashMap<Box<str>, Vec<usize>>,
    classes: HashMap<Box<str>, Vec<usize>>,
    types: HashMap<Box<str>, Vec<usize>>,
    /// Rules with a selector that has no key.
    always: Vec<usize>,
}

impl Index {
    fn of(list: &[CssRule]) -> Self {
        let mut index = Self::default();
        for (position, rule) in list.iter().enumerate() {
            for selector in &rule.selectors {
                let positions = match selector.key() {
                    Some(Key::Id(name)) => index.ids.entry(name.into()).or_default(),
                    Some(Key::Class(name)) => index.classes.entry(name.into()).or_default(),
                    Some(Key::Type(name)) => index.types.entry(name.into()).or_default(),
                    None => &mut index.always,
                };
                if positions.last() != Some(&position) {
                    positions.push(position);
                }
            }
        }
        index
    }

    fn candidates(&self, entity: Entity, dom: &EcsDom) -> Vec<usize> {
        let mut lists: Vec<&[usize]> = Vec::new();
        visit_keys(entity, dom, |key| {
            lists.extend(
                match key {
                    Key::Id(name) => self.ids.get(name),
                    Key::Class(name) => self.classes.get(name),
                    Key::Type(name) => self.types.get(name),
                }
                .map(Vec::as_slice),
            );
        });
        // A word that `class` repeats finds the same list, and no list is empty.
        lists.sort_unstable_by_key(|list| list.as_ptr());
        lists.dedup_by_key(|list| list.as_ptr());
        lists.push(&self.always);
        let mut found = lists.concat();
        found.sort_unstable();
        found.dedup();
        found
    }
}

impl Rules {
    fn edit(&mut self) -> &mut Vec<CssRule> {
        self.index.take();
        &mut self.list
    }

    pub(crate) fn push(&mut self, rule: CssRule) {
        self.edit().push(rule);
    }

    pub(crate) fn insert(&mut self, at: usize, rules: Self) {
        self.edit().splice(at..at, rules.list);
    }

    pub(crate) fn take(&mut self, range: Range<usize>) -> Self {
        self.edit().drain(range).collect()
    }

    pub(crate) fn place(&mut self, position: usize, parent: Option<GroupId>) {
        let rule = &mut self.edit()[position];
        rule.parent = parent;
        rule.source_order = u32::try_from(position).unwrap_or(u32::MAX);
    }

    pub(crate) fn into_first(self) -> Option<CssRule> {
        self.list.into_iter().next()
    }
}

impl FromIterator<CssRule> for Rules {
    fn from_iter<I: IntoIterator<Item = CssRule>>(rules: I) -> Self {
        Self {
            list: rules.into_iter().collect(),
            index: OnceLock::new(),
        }
    }
}

impl Deref for Rules {
    type Target = [CssRule];

    fn deref(&self) -> &[CssRule] {
        &self.list
    }
}

impl Stylesheet {
    #[must_use]
    pub fn empty(origin: crate::Origin) -> Self {
        Self {
            origin,
            ..Self::default()
        }
    }

    /// Rules in source order.
    #[must_use]
    pub fn rules(&self) -> &[CssRule] {
        &self.rules
    }

    /// The positions in [`Self::rules`], ascending, of every rule with a selector whose
    /// subject can be `entity`. A rule that is not among them does not match it. A selector
    /// for a shadow host or a slotted element has another subject: its rule is always among
    /// them.
    #[must_use]
    pub fn candidates(&self, entity: Entity, dom: &EcsDom) -> Vec<usize> {
        self.rules
            .index
            .get_or_init(|| Index::of(&self.rules))
            .candidates(entity, dom)
    }

    /// CSSOM §6.4.3 selectorText setter. Returns whether the rule is here and changed.
    pub fn set_selector_text(&mut self, rule_id: u64, text: &str) -> bool {
        self.rules
            .edit()
            .iter_mut()
            .find(|rule| rule.rule_id == rule_id)
            .is_some_and(|rule| rule.set_selector_text(text))
    }
}

#[cfg(test)]
mod tests;
