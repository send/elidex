//! CSSOM §6.4. Each subtree occupies a contiguous range in every preorder
//! collection. Splice those ranges together and rebuild positional links.
//! Rule identities are independent of the positions.
use super::{Child, GroupId, RuleTree};
use crate::{CssRule, Stylesheet};

#[derive(Debug, PartialEq, Eq)]
pub enum RuleEditError {
    MissingParent,
    IndexSize,
    Syntax,
}

#[derive(Default, Clone, Copy)]
struct Cursor {
    groups: usize,
    styles: usize,
    pages: usize,
    frames: usize,
}

impl RuleTree {
    fn children(&self, parent: Option<GroupId>) -> &[Child] {
        parent.map_or(&self.roots, |id| &self.group(id).children)
    }

    fn children_mut(&mut self, parent: Option<GroupId>) -> &mut Vec<Child> {
        match parent {
            Some(id) => &mut self.groups[id.0].children,
            None => &mut self.roots,
        }
    }

    fn count(&self, children: &[Child], cursor: &mut Cursor) {
        for child in children {
            match *child {
                Child::Group(id) => {
                    cursor.groups += 1;
                    self.count(&self.group(id).children, cursor);
                }
                Child::Style(_) => cursor.styles += 1,
                Child::Page(_) => cursor.pages += 1,
                Child::Keyframes(_) => cursor.frames += 1,
            }
        }
    }

    fn before(&self, parent: Option<GroupId>, pos: usize) -> Cursor {
        let mut cursor = Cursor::default();
        self.count(&self.children(parent)[..pos], &mut cursor);
        let mut node = parent;
        while let Some(id) = node {
            node = self.group(id).parent;
            let siblings = self.children(node);
            let at = siblings
                .iter()
                .position(|c| *c == Child::Group(id))
                .expect("attached group");
            self.count(&siblings[..at], &mut cursor);
            cursor.groups += 1;
        }
        cursor
    }

    /// Hidden leaves before the next visible rule stay before the insertion.
    /// At the end of a list, append after all trailing hidden leaves too.
    fn position(
        &self,
        owner: Option<u64>,
        mut index: usize,
        insert: bool,
    ) -> Result<(Option<GroupId>, usize), RuleEditError> {
        let parent = owner
            .map(|id| self.group_id(id).ok_or(RuleEditError::MissingParent))
            .transpose()?;
        let children = self.children(parent);
        for (pos, child) in children.iter().enumerate() {
            if matches!(child, Child::Style(_) | Child::Group(_)) {
                if index == 0 {
                    return Ok((parent, pos));
                }
                index -= 1;
            }
        }
        if insert && index == 0 {
            Ok((parent, children.len()))
        } else {
            Err(RuleEditError::IndexSize)
        }
    }
}

#[cfg(feature = "fixtures")]
thread_local! {
    static ID_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Stylesheet {
    #[cfg(feature = "fixtures")]
    #[must_use]
    pub fn take_rule_id_visits() -> usize {
        ID_VISITS.with(|counter| counter.replace(0))
    }

    /// IDs with CSSOM wrappers, including inactive and empty groups.
    pub fn rule_ids(&self) -> impl Iterator<Item = u64> + '_ {
        let ids = self
            .rules
            .iter()
            .map(|r| r.rule_id)
            .chain(self.tree.groups.iter().map(|g| g.rule_id));
        #[cfg(feature = "fixtures")]
        let ids = ids.inspect(|_| ID_VISITS.with(|counter| counter.set(counter.get() + 1)));
        ids
    }

    pub(crate) fn allocate_rule_id(next_rule_id: &mut u64) -> u64 {
        let id = *next_rule_id;
        *next_rule_id = id
            .checked_add(1)
            .expect("stylesheet identity space exhausted");
        id
    }

    /// CSSOM §6.4. Validate the entire rule before changing the target list.
    pub fn insert_rule_at(
        &mut self,
        owner: Option<u64>,
        index: usize,
        css: &str,
        next_rule_id: &mut u64,
    ) -> Result<(), RuleEditError> {
        let (parent, pos) = self.tree.position(owner, index, true)?;
        let mut next = *next_rule_id;
        let mut part = crate::parser::parse_one(
            css,
            self.grammar_registry.as_deref(),
            &mut next,
            self.tree.depth(parent),
        )
        .ok_or(RuleEditError::Syntax)?;
        let Some(child @ (Child::Group(_) | Child::Style(_))) = part.tree.roots.pop() else {
            return Err(RuleEditError::Syntax);
        };
        *next_rule_id = next;
        self.insert_part(parent, pos, child, part);
        Ok(())
    }

    fn insert_part(&mut self, parent: Option<GroupId>, pos: usize, child: Child, mut part: Self) {
        if parent.is_none() && pos == self.tree.roots.len() && matches!(child, Child::Style(_)) {
            // Appending one root style leaves every existing slot unchanged.
            let mut rule = part.rules.pop().expect("single style");
            let index = self.rules.len();
            rule.source_order = u32::try_from(index).unwrap_or(u32::MAX);
            self.tree.roots.push(Child::Style(index));
            self.rules.push(rule);
        } else {
            let offset = self.tree.before(parent, pos);
            self.tree.children_mut(parent).insert(pos, child);
            self.tree
                .groups
                .splice(offset.groups..offset.groups, part.tree.groups);
            self.rules.splice(offset.styles..offset.styles, part.rules);
            self.page_rules
                .splice(offset.pages..offset.pages, part.page_rules);
            self.keyframes_raw
                .splice(offset.frames..offset.frames, part.keyframes_raw);
            self.reindex();
        }
        self.refresh_location();
    }

    /// Remove one visible child. Keep its contents and internal parent links.
    pub fn remove_rule_at(
        &mut self,
        owner: Option<u64>,
        index: usize,
    ) -> Result<Self, RuleEditError> {
        let (parent, pos) = self.tree.position(owner, index, false)?;
        Ok(self.detach(parent, pos))
    }

    fn detach(&mut self, parent: Option<GroupId>, pos: usize) -> Self {
        let start = self.tree.before(parent, pos);
        let child = self.tree.children_mut(parent).remove(pos);
        let mut end = start;
        self.tree.count(&[child], &mut end);
        let mut part = Self {
            origin: self.origin,
            grammar_registry: self.grammar_registry.clone(),
            location: self.location.clone(),
            tree: RuleTree {
                roots: vec![child],
                groups: self.tree.groups.drain(start.groups..end.groups).collect(),
            },
            rules: self.rules.drain(start.styles..end.styles).collect(),
            page_rules: self.page_rules.drain(start.pages..end.pages).collect(),
            keyframes_raw: self.keyframes_raw.drain(start.frames..end.frames).collect(),
        };
        self.reindex();
        part.reindex();
        self.refresh_location();
        part.refresh_location();
        part
    }

    fn reindex(&mut self) {
        let mut roots = std::mem::take(&mut self.tree.roots);
        self.relink(&mut roots, None, &mut Cursor::default());
        self.tree.roots = roots;
    }

    fn relink(&mut self, children: &mut [Child], parent: Option<GroupId>, c: &mut Cursor) {
        for child in children {
            match child {
                Child::Group(id) => {
                    *id = GroupId(c.groups);
                    c.groups += 1;
                    let group = &mut self.tree.groups[id.0];
                    group.parent = parent;
                    let mut inner = std::mem::take(&mut group.children);
                    self.relink(&mut inner, Some(*id), c);
                    self.tree.groups[id.0].children = inner;
                }
                Child::Style(i) => {
                    *i = c.styles;
                    self.rules[*i].parent = parent;
                    self.rules[*i].source_order = u32::try_from(*i).unwrap_or(u32::MAX);
                    c.styles += 1;
                }
                Child::Page(i) => {
                    *i = c.pages;
                    self.page_rules[*i].parent = parent;
                    c.pages += 1;
                }
                Child::Keyframes(i) => {
                    *i = c.frames;
                    self.keyframes_raw[*i].parent = parent;
                    c.frames += 1;
                }
            }
        }
    }

    /// Legacy callers address a root style by its flattened position.
    pub fn insert_style(&mut self, index: usize, mut rule: CssRule, next_rule_id: &mut u64) {
        let pos = if index == self.rules.len() {
            self.tree.roots.len()
        } else {
            self.tree
                .roots
                .iter()
                .position(|c| *c == Child::Style(index))
                .expect("root style")
        };
        rule.rule_id = Self::allocate_rule_id(next_rule_id);
        rule.parent = None;
        let part = Self {
            rules: vec![rule],
            ..Self::default()
        };
        self.insert_part(None, pos, Child::Style(0), part);
    }

    /// Remove a root style by flattened position.
    #[must_use]
    pub fn remove_style(&mut self, index: usize) -> Self {
        let pos = self
            .tree
            .roots
            .iter()
            .position(|c| *c == Child::Style(index))
            .expect("root style");
        self.detach(None, pos)
    }
}
