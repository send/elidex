//! The list of options and the display size of a select (HTML §4.10.7).

use elidex_ecs::{Attributes, EcsDom, ElementNameQuery, Entity};

/// The display size of `select`: its `size` attribute, if that parses, else 4 with
/// the `multiple` attribute and 1 without it.
#[must_use]
pub fn display_size(dom: &EcsDom, select: Entity) -> u32 {
    let attributes = dom.world().get::<&Attributes>(select).ok();
    let size = attributes
        .as_ref()
        .and_then(|a| a.get("size"))
        .and_then(|size| elidex_plugin::html_integer::parse_html_u32(&size.to_scalar()));
    let multiple = attributes.is_some_and(|a| a.contains("multiple"));
    size.unwrap_or(if multiple { 4 } else { 1 })
}

/// The list of options of `select`, in tree order.
#[must_use]
pub fn list_of_options(dom: &EcsDom, select: Entity) -> Vec<Entity> {
    options_of(dom, select).map(|step| step.node).collect()
}

/// The steps of an [`OptionWalk`] that came to an option.
pub fn options_of(dom: &EcsDom, root: Entity) -> impl Iterator<Item = OptionStep> + '_ {
    let mut walk = OptionWalk::new(dom, root);
    let options = std::iter::from_fn(move || walk.step(dom)).filter(|step| step.is_option);
    #[cfg(test)]
    let options = options.inspect(|_| VISITS.with(|count| count.set(count.get() + 1)));
    options
}

#[cfg(test)]
thread_local! {
    /// The options that [`options_of`] has given in this thread.
    pub(crate) static VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The nearest ancestor select of an option (HTML §4.10.10). A `datalist`, `hr`,
/// `option` or `selectedcontent`, or a second `optgroup`, between the two means
/// that the option belongs to no select.
#[must_use]
pub fn find_option_select(dom: &EcsDom, option: Entity) -> Option<Entity> {
    select_around(dom, dom.get_parent(option)?)
}

/// The nearest ancestor select of an option that is a child of `parent`. An option
/// deeper below `parent` has this one or none.
///
/// A valid chain of parents has each entity at most once, so the size of the
/// world ends a corrupt one.
pub(crate) fn select_around(dom: &EcsDom, parent: Entity) -> Option<Entity> {
    let mut optgroup = false;
    for node in std::iter::successors(Some(parent), |&node| dom.get_parent(node))
        .take(dom.world().len() as usize)
    {
        let role = Role::of(dom, node);
        if role == Role::Other {
            if dom.is_shadow_root(node) {
                return None;
            }
            continue;
        }
        if !dom.is_html_namespace(node) {
            continue;
        }
        match role {
            Role::Select => return Some(node),
            Role::Optgroup if !optgroup => optgroup = true,
            _ => return None,
        }
    }
    None
}

/// What a name means between a select and its options (HTML §4.10.7, §4.10.10), if it is
/// that of an HTML element. A walk reads the name first: most nodes need no more.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Select,
    Option,
    Optgroup,
    /// Its descendants are no options of a select around it.
    Hidden,
    Other,
}

impl Role {
    fn of(dom: &EcsDom, node: Entity) -> Self {
        dom.with_tag_name(node, |tag| match tag {
            Some("select") => Self::Select,
            Some("option") => Self::Option,
            Some("optgroup") => Self::Optgroup,
            Some("datalist" | "hr" | "selectedcontent") => Self::Hidden,
            _ => Self::Other,
        })
    }
}

/// One node that an [`OptionWalk`] came to.
#[derive(Clone, Copy, Debug)]
pub struct OptionStep {
    pub node: Entity,
    pub is_option: bool,
    /// The `optgroup` of the select's list that holds the node.
    pub group: Option<Entity>,
}

impl OptionStep {
    /// Whether the option is disabled (HTML §4.10.10): by its own attribute or by the
    /// one of its group, the only ancestor in the list that can disable it.
    #[must_use]
    pub fn is_disabled(&self, dom: &EcsDom) -> bool {
        dom.has_attribute(self.node, "disabled")
            || self
                .group
                .is_some_and(|group| dom.has_attribute(group, "disabled"))
    }
}

/// The walk that gives a select's list of options, one node at a time. It can be
/// kept between steps as long as the tree does not change.
///
/// Below another root than an HTML select it comes to every option element.
#[derive(Debug)]
pub struct OptionWalk {
    root: Entity,
    next: Option<Entity>,
    remaining: u64,
    in_select: bool,
    group: Option<Entity>,
}

impl OptionWalk {
    #[must_use]
    pub fn new(dom: &EcsDom, root: Entity) -> Self {
        Self {
            root,
            next: dom.get_first_child(root),
            // A walk goes down and up each edge once at most. This ends one over
            // corrupt links.
            remaining: u64::from(dom.world().len()) * 2,
            in_select: dom.matches_element_name(root, ElementNameQuery::Html("select")),
            group: None,
        }
    }

    /// The node of the next [`Self::step`].
    #[must_use]
    pub fn next_node(&self) -> Option<Entity> {
        self.next
    }

    /// Go to the next node, `None` after the last one.
    pub fn step(&mut self, dom: &EcsDom) -> Option<OptionStep> {
        let node = self.next?;
        self.remaining = self.remaining.checked_sub(1)?;
        let (is_option, descend) = self.visit(dom, node);
        let step = OptionStep {
            node,
            is_option,
            group: self.group,
        };
        self.next = self.successor(dom, node, descend);
        Some(step)
    }

    /// HTML §4.10.7, *list of options* step 3: whether `node` is one, and whether
    /// its descendants are looked at.
    fn visit(&mut self, dom: &EcsDom, node: Entity) -> (bool, bool) {
        let role = Role::of(dom, node);
        if role == Role::Other || !dom.is_html_namespace(node) {
            return (false, !dom.is_shadow_root(node));
        }
        match role {
            Role::Option => (true, !self.in_select),
            Role::Select | Role::Hidden => (false, !self.in_select),
            // An optgroup inside another one is not entered. The outer one is kept
            // until the walk leaves it.
            Role::Optgroup if self.in_select => {
                let enter = self.group.is_none();
                if enter {
                    self.group = Some(node);
                }
                (false, enter)
            }
            Role::Optgroup | Role::Other => (false, true),
        }
    }

    fn successor(&mut self, dom: &EcsDom, mut node: Entity, descend: bool) -> Option<Entity> {
        if descend {
            if let Some(child) = dom.get_first_child(node) {
                return Some(child);
            }
        }
        while node != self.root {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::ShadowRootMode;

    fn add(dom: &mut EcsDom, parent: Entity, tag: &str) -> Entity {
        let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, node));
        node
    }

    fn select(attributes: &[(&str, &str)]) -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        for &(name, value) in attributes {
            attrs.set(name, value);
        }
        let select = dom.create_element_ownerless_fixture("select", attrs);
        (dom, select)
    }

    #[test]
    fn display_size_is_the_size_attribute_or_its_default() {
        for (attributes, expected) in [
            (&[][..], 1),
            (&[("multiple", "")][..], 4),
            (&[("size", "0")][..], 0),
            (&[("size", "1"), ("multiple", "")][..], 1),
            (&[("size", " 7x")][..], 7),
            (&[("size", "x")][..], 1),
            (&[("size", "-2"), ("multiple", "")][..], 4),
        ] {
            let (dom, select) = select(attributes);
            assert_eq!(display_size(&dom, select), expected, "{attributes:?}");
        }
        let (mut dom, select) = select(&[]);
        let digits = elidex_plugin::DomString::from_units(vec![55, 0xd800, 56]);
        dom.set_attribute(select, "size", digits);
        assert_eq!(display_size(&dom, select), 7);
    }

    #[test]
    fn the_list_leaves_out_what_is_below_another_list() {
        let (mut dom, root) = select(&[]);
        let wrapper = add(&mut dom, root, "div");
        let mut expected = vec![add(&mut dom, wrapper, "option")];
        let group = add(&mut dom, wrapper, "optgroup");
        expected.push(add(&mut dom, group, "option"));
        for tag in ["select", "hr", "datalist", "option", "selectedcontent"] {
            let below = add(&mut dom, root, tag);
            if tag == "option" {
                expected.push(below);
            }
            add(&mut dom, below, "option");
        }
        let nested = add(&mut dom, group, "optgroup");
        add(&mut dom, nested, "option");
        assert_eq!(list_of_options(&dom, root), expected);
    }

    #[test]
    fn the_list_leaves_out_what_is_in_a_shadow_tree() {
        let (mut dom, root) = select(&[]);
        let host = add(&mut dom, root, "div");
        let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        add(&mut dom, shadow, "option");
        let slotted = add(&mut dom, host, "option");
        assert_eq!(list_of_options(&dom, root), [slotted]);
    }

    #[test]
    fn a_step_names_the_group_that_holds_the_node() {
        let (mut dom, root) = select(&[]);
        let group = add(&mut dom, root, "optgroup");
        let inside = add(&mut dom, group, "option");
        let after = add(&mut dom, root, "option");
        let mut walk = OptionWalk::new(&dom, root);
        let groups: Vec<_> = std::iter::from_fn(|| walk.step(&dom))
            .filter(|step| step.is_option)
            .map(|step| (step.node, step.group))
            .collect();
        assert_eq!(groups, [(inside, Some(group)), (after, None)]);
    }
}
