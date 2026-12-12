//! `HTMLQuoteElement.prototype` intrinsic — per-tag prototype shared
//! across `<blockquote>` (HTML §4.4.4) and `<q>` (HTML §4.5.7), per
//! WebIDL `HTMLQuoteElement` interface (slot `#11-tags-T2b-passive`).
//!
//! Both elements reflect the cite content attribute as USVString.
//!
//! ## Layering
//!
//! Per CLAUDE.md "Layering mandate", marshalling-only.

#![cfg(feature = "engine")]

use elidex_ecs::{Entity, NodeKind};

use super::super::shape;
use super::super::value::{JsValue, NativeContext, VmError};
use super::super::VmInner;

impl VmInner {
    pub(in crate::vm) fn register_html_quote_prototype(&mut self) {
        let parent = self
            .html_element_prototype
            .expect("register_html_quote_prototype called before register_html_element_prototype");
        let proto_id = self.alloc_html_subclass_prototype(parent);
        self.html_quote_prototype = Some(proto_id);

        let cite_sid = self.strings.intern("cite");
        self.install_accessor_pair(
            proto_id,
            cite_sid,
            quote_get_cite,
            Some(quote_set_cite),
            shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
    }
}

fn require_quote_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<Option<Entity>, VmError> {
    let Some(entity) =
        super::event_target::require_receiver(ctx, this, "HTMLQuoteElement", method, |k| {
            k == NodeKind::Element
        })?
    else {
        return Ok(None);
    };
    if !ctx.host().tag_matches_ascii_case(entity, "blockquote")
        && !ctx.host().tag_matches_ascii_case(entity, "q")
    {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'HTMLQuoteElement': Illegal invocation"
        )));
    }
    Ok(Some(entity))
}

super::element_attrs::usv_string_attr!(
    require_quote_receiver,
    quote_get_cite,
    quote_set_cite,
    "cite",
    "cite"
);
