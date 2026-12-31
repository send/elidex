//! A resumable walk over the light tree. No DOM borrow survives a read.

use elidex_form_core::{select_uses_implicit_default, OptionStep, OptionWalk};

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
    /// The walk of the filters for options, which takes the place of `next`.
    options: Option<OptionWalk>,
    fallback: Option<Entity>,
    seek_fallback: bool,
    #[cfg(test)]
    pub(super) visits: usize,
}

impl Cursor {
    pub(super) fn new(root: Entity, filter: &CollectionFilter, dom: &EcsDom) -> Self {
        let options = matches!(
            filter,
            CollectionFilter::Options
                | CollectionFilter::SelectedOptions
                | CollectionFilter::DatalistOptions
        )
        .then(|| OptionWalk::new(dom, root));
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
            options,
            fallback: None,
            seek_fallback: matches!(filter, CollectionFilter::SelectedOptions)
                && select_uses_implicit_default(dom, root),
            #[cfg(test)]
            visits: 0,
        }
    }

    pub(super) fn next_is_detached(&self, dom: &EcsDom) -> bool {
        let next = match &self.options {
            Some(options) => options.next_node(),
            None => self.next,
        };
        next.is_some_and(|next| dom.get_parent(next).is_none())
    }

    pub(super) fn next_match(
        &mut self,
        root: Entity,
        filter: &CollectionFilter,
        dom: &EcsDom,
    ) -> Option<Entity> {
        use CollectionFilter as F;
        if self.options.is_some() {
            return self.next_option(matches!(filter, F::SelectedOptions), dom);
        }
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
        None
    }

    fn next_option(&mut self, selected_only: bool, dom: &EcsDom) -> Option<Entity> {
        while let Some(step) = self.options.as_mut()?.step(dom) {
            #[cfg(test)]
            {
                self.visits += 1;
            }
            if step.is_option && (!selected_only || self.selected(step, dom)) {
                return Some(step.node);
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

    // Preserve the current attribute-based approximation (#11-select-value-split-sot).
    // Only the end of the walk proves there is no explicit selection.
    fn selected(&mut self, step: OptionStep, dom: &EcsDom) -> bool {
        let node = step.node;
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
            && !step
                .group
                .is_some_and(|group| dom.has_attribute(group, "disabled"))
        {
            self.seek_fallback = false;
            self.fallback = Some(node);
        }
        false
    }
}
