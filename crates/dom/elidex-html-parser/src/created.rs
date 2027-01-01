//! The tree html5ever builds, with the order in which its elements were created.
//!
//! The finished tree does not give that order: html5ever moves nodes.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};

use html5ever::interface::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::tendril::StrTendril;
use html5ever::{expanded_name, local_name, ns, Attribute, ExpandedName, QualName};
use markup5ever_rcdom::{Handle, RcDom};

/// An [`RcDom`] that keeps each element it creates.
#[derive(Default)]
pub(crate) struct CreationOrder {
    pub(crate) rc_dom: RcDom,
    pub(crate) created: RefCell<Vec<Handle>>,
    /// Whether an HTML `base` element is among them.
    pub(crate) has_base: Cell<bool>,
}

impl CreationOrder {
    pub(crate) fn new(rc_dom: RcDom) -> Self {
        Self {
            rc_dom,
            ..Self::default()
        }
    }
}

/// [`RcDom`]'s, but for `create_element`.
impl TreeSink for CreationOrder {
    type Handle = Handle;
    type Output = Self;
    type ElemName<'a> = ExpandedName<'a>;

    fn finish(self) -> Self {
        self
    }

    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, flags: ElementFlags) -> Handle {
        if name.expanded() == expanded_name!(html "base") {
            self.has_base.set(true);
        }
        let element = self.rc_dom.create_element(name, attrs, flags);
        self.created.borrow_mut().push(element.clone());
        element
    }

    fn parse_error(&self, msg: Cow<'static, str>) {
        self.rc_dom.parse_error(msg);
    }

    fn get_document(&self) -> Handle {
        self.rc_dom.get_document()
    }

    fn elem_name<'a>(&'a self, target: &'a Handle) -> ExpandedName<'a> {
        self.rc_dom.elem_name(target)
    }

    fn create_comment(&self, text: StrTendril) -> Handle {
        self.rc_dom.create_comment(text)
    }

    fn create_pi(&self, target: StrTendril, data: StrTendril) -> Handle {
        self.rc_dom.create_pi(target, data)
    }

    fn append(&self, parent: &Handle, child: NodeOrText<Handle>) {
        self.rc_dom.append(parent, child);
    }

    fn append_based_on_parent_node(
        &self,
        element: &Handle,
        prev_element: &Handle,
        child: NodeOrText<Handle>,
    ) {
        self.rc_dom
            .append_based_on_parent_node(element, prev_element, child);
    }

    fn append_doctype_to_document(
        &self,
        name: StrTendril,
        public_id: StrTendril,
        system_id: StrTendril,
    ) {
        self.rc_dom
            .append_doctype_to_document(name, public_id, system_id);
    }

    fn get_template_contents(&self, target: &Handle) -> Handle {
        self.rc_dom.get_template_contents(target)
    }

    fn same_node(&self, x: &Handle, y: &Handle) -> bool {
        self.rc_dom.same_node(x, y)
    }

    fn set_quirks_mode(&self, mode: QuirksMode) {
        self.rc_dom.set_quirks_mode(mode);
    }

    fn append_before_sibling(&self, sibling: &Handle, new_node: NodeOrText<Handle>) {
        self.rc_dom.append_before_sibling(sibling, new_node);
    }

    fn add_attrs_if_missing(&self, target: &Handle, attrs: Vec<Attribute>) {
        self.rc_dom.add_attrs_if_missing(target, attrs);
    }

    fn remove_from_parent(&self, target: &Handle) {
        self.rc_dom.remove_from_parent(target);
    }

    fn reparent_children(&self, node: &Handle, new_parent: &Handle) {
        self.rc_dom.reparent_children(node, new_parent);
    }

    fn is_mathml_annotation_xml_integration_point(&self, handle: &Handle) -> bool {
        self.rc_dom
            .is_mathml_annotation_xml_integration_point(handle)
    }

    fn maybe_clone_an_option_into_selectedcontent(&self, option: &Handle) {
        self.rc_dom
            .maybe_clone_an_option_into_selectedcontent(option);
    }
}
