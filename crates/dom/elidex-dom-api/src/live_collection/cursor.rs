//! A resumable walk over the light tree. No DOM borrow survives a read.

use super::{matches_filter, Attributes, CollectionFilter, EcsDom, Entity};

#[derive(Debug, Clone, Copy)]
enum Rows {
    Head,
    Body,
    Foot,
}

#[derive(Debug)]
pub(super) struct Cursor {
    next: Option<Entity>,
    remaining: u64,
    rows: Rows,
    select: bool,
    group: Option<Entity>,
    fallback: Option<Entity>,
    seek_fallback: bool,
    #[cfg(test)]
    pub(super) visits: usize,
}

impl Cursor {
    pub(super) fn new(root: Entity, filter: &CollectionFilter, dom: &EcsDom) -> Self {
        let select = matches!(
            filter,
            CollectionFilter::Options
                | CollectionFilter::SelectedOptions
                | CollectionFilter::DatalistOptions
        ) && dom
            .matches_element_name(root, elidex_ecs::ElementNameQuery::Html("select"));
        // Each edge is traversed at most twice per pass, with three passes
        // for table rows. Bound both forward walks and ascents on corrupt links.
        let passes = if matches!(filter, CollectionFilter::TableRows) {
            3
        } else {
            1
        };
        Self {
            next: dom.get_first_child(root),
            remaining: u64::from(dom.world().len()) * 2 * passes,
            rows: Rows::Head,
            select,
            group: None,
            fallback: None,
            seek_fallback: matches!(filter, CollectionFilter::SelectedOptions)
                && allows_fallback(root, dom),
            #[cfg(test)]
            visits: 0,
        }
    }

    pub(super) fn next_is_detached(&self, dom: &EcsDom) -> bool {
        self.next.is_some_and(|next| dom.get_parent(next).is_none())
    }

    pub(super) fn next_match(
        &mut self,
        root: Entity,
        filter: &CollectionFilter,
        dom: &EcsDom,
    ) -> Option<Entity> {
        use CollectionFilter as F;
        while let Some(node) = self.next {
            self.remaining = self.remaining.checked_sub(1)?;
            #[cfg(test)]
            {
                self.visits += 1;
            }
            let (matched, descend) = if dom.is_shadow_root(node) {
                (false, false)
            } else {
                match filter {
                    F::ChildNodes => (true, false),
                    F::ElementChildren => (dom.is_element(node), false),
                    F::DirectChildrenByTagName(tags) => (
                        tags.iter().any(|tag| {
                            dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Html(tag))
                        }),
                        false,
                    ),
                    F::TableRows => self.row(root, node, dom),
                    F::Options | F::DatalistOptions | F::SelectedOptions => {
                        self.option(node, dom, matches!(filter, F::SelectedOptions))
                    }
                    _ => (matches_filter(node, filter, dom), true),
                }
            };
            self.next = self.successor(root, node, descend, dom);
            if self.next.is_none() && matches!(filter, F::TableRows) {
                self.next = match self.rows {
                    Rows::Head => {
                        self.rows = Rows::Body;
                        dom.get_first_child(root)
                    }
                    Rows::Body => {
                        self.rows = Rows::Foot;
                        dom.get_first_child(root)
                    }
                    Rows::Foot => None,
                };
            }
            if matched {
                return Some(node);
            }
        }
        self.fallback.take()
    }

    fn successor(
        &mut self,
        root: Entity,
        mut node: Entity,
        descend: bool,
        dom: &EcsDom,
    ) -> Option<Entity> {
        if descend {
            if let Some(child) = dom.get_first_child(node) {
                return Some(child);
            }
        }
        while node != root {
            if self.group == Some(node) {
                self.group = None;
            }
            if let Some(sibling) = dom.get_next_sibling(node) {
                return Some(sibling);
            }
            self.remaining = self.remaining.checked_sub(1)?;
            node = dom.get_parent(node)?;
        }
        None
    }

    // HTML §4.9.1: head rows, direct and body rows, then foot rows.
    fn row(&self, root: Entity, node: Entity, dom: &EcsDom) -> (bool, bool) {
        if !dom.is_html_namespace(node) {
            return (false, false);
        }
        let direct = dom.get_parent(node) == Some(root);
        let section = match self.rows {
            Rows::Head => "thead",
            Rows::Body => "tbody",
            Rows::Foot => "tfoot",
        };
        (
            dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Html("tr"))
                && (!direct || matches!(self.rows, Rows::Body)),
            direct && dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Html(section)),
        )
    }

    // HTML §4.10.7 list of options, step 3. Remember the outer optgroup
    // across intervening descendants until the walk leaves that group.
    fn option(&mut self, node: Entity, dom: &EcsDom, selected_only: bool) -> (bool, bool) {
        if !dom.is_html_namespace(node) {
            return (false, true);
        }
        dom.with_element_name(node, |_, tag| match tag {
            "option" => {
                let matched = !selected_only || self.selected(node, dom);
                (matched, !self.select)
            }
            "select" | "hr" | "datalist" | "selectedcontent" => (false, !self.select),
            "optgroup" if self.select => {
                let enter = self.group.is_none();
                if enter {
                    self.group = Some(node);
                }
                (false, enter)
            }
            _ => (false, true),
        })
        .unwrap_or((false, true))
    }

    // Preserve the current attribute-based approximation (#11-select-value-split-sot).
    // Only the end of the walk proves there is no explicit selection.
    fn selected(&mut self, node: Entity, dom: &EcsDom) -> bool {
        if dom
            .world()
            .get::<&Attributes>(node)
            .is_ok_and(|a| a.contains("selected"))
        {
            self.seek_fallback = false;
            self.fallback = None;
            return true;
        }
        // HTML §4.10.10. Nested optgroups are pruned, so the current
        // group is the only ancestor that can disable this option.
        if self.seek_fallback
            && !dom.has_attribute(node, "disabled")
            && !self
                .group
                .is_some_and(|group| dom.has_attribute(group, "disabled"))
        {
            self.seek_fallback = false;
            self.fallback = Some(node);
        }
        false
    }
}

fn allows_fallback(root: Entity, dom: &EcsDom) -> bool {
    // HTML §4.10.7, selectedness setting algorithm: step 1 excludes multiple
    // selects. Step 6 selects the first enabled option when none is selected
    // and display size is 1. HTML parses "0" as 0. It becomes 1
    // here, incorrectly enabling the fallback (#11-form-numeric-attr-html-integer-parsing).
    let multiple = dom
        .world()
        .get::<&Attributes>(root)
        .is_ok_and(|a| a.contains("multiple"));
    if multiple {
        return false;
    }
    let display_size = dom
        .world()
        .get::<&Attributes>(root)
        .ok()
        .and_then(|a| {
            a.get("size")
                .and_then(|s| elidex_plugin::html_integer::parse_html_u32(&s.to_scalar()))
        })
        .filter(|&n| n > 0)
        .unwrap_or(1);
    display_size == 1
}
