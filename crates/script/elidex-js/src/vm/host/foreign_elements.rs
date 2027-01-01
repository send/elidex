//! SVG 2 §5.13 and MathML Core §2.2.3 interface objects.
//! Installation is Window-only. Web IDL §3.7.1 rejects construction.

use super::super::shape::PropertyAttrs;
use super::super::value::{JsValue, NativeContext, ObjectId, VmError};
use super::super::VmInner;
use super::{element_attrs, html_element_proto};

impl VmInner {
    pub(in crate::vm) fn register_foreign_element_prototypes(&mut self) {
        let element = self.element_prototype.expect("Element registered");
        let svg = self.foreign_element_interface("SVGElement", element);
        self.svg_element_prototype = Some(svg);
        self.install_element_mixins(svg);
        let math = self.foreign_element_interface("MathMLElement", element);
        self.mathml_element_prototype = Some(math);
        self.install_element_mixins(math);

        let graphics = self.foreign_element_interface("SVGGraphicsElement", svg);
        self.svg_graphics_prototype = Some(graphics);

        // SVG 2 §5.13.2 includes WindowEventHandlers. HTML §8.1.8.1
        // keeps the target on the svg element itself.
        let root = self.foreign_element_interface("SVGSVGElement", graphics);
        self.svg_svg_prototype = Some(root);
        self.install_event_handler_attrs(root, &[elidex_script_session::HandlerScope::Window]);

        let anchor = self.foreign_element_interface("SVGAElement", graphics);
        self.svg_a_prototype = Some(anchor);
        self.install_anchor_members(anchor);

        let style = self.foreign_element_interface("SVGStyleElement", svg);
        self.svg_style_prototype = Some(style);
        self.install_style_members(style);
        self.install_accessor_pair(
            style,
            self.well_known.title,
            html_element_proto::native_title_get,
            Some(html_element_proto::native_title_set),
            PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        let script = self.foreign_element_interface("SVGScriptElement", svg);
        self.svg_script_prototype = Some(script);
        self.install_script_members::<true>(script);
        self.install_svg_strings(svg, anchor, script);
    }

    fn foreign_element_interface(&mut self, name: &str, parent: ObjectId) -> ObjectId {
        let prototype = self.alloc_html_subclass_prototype(parent);
        let ctor = self.create_illegal_interface(name, parent);
        self.wire_constructor_global(name, ctor, prototype);
        prototype
    }

    // HTML §4.6.5 and SVG 2 SVGAElement: rel reflects the content attribute.
    pub(super) fn install_rel(&mut self, prototype: ObjectId) {
        self.install_accessor_pair(
            prototype,
            self.well_known.rel,
            get_rel,
            Some(set_rel),
            PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
    }
}

fn require_rel(ctx: &mut NativeContext<'_>, this: JsValue) -> Result<(), VmError> {
    let node = super::event_target::require_receiver(ctx, this, "Element", "rel", |kind| {
        kind == elidex_ecs::NodeKind::Element
    })?;
    if node.is_some_and(|entity| {
        let host = ctx.host();
        host.tag_matches_ascii_case(entity, "a")
            || host.tag_matches_ascii_case(entity, "area")
            || host.tag_matches_ascii_case(entity, "link")
    }) {
        Ok(())
    } else {
        Err(VmError::type_error("Illegal invocation"))
    }
}

fn get_rel(ctx: &mut NativeContext<'_>, this: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    require_rel(ctx, this)?;
    element_attrs::reflected_string_get(ctx, this, "rel")
}

fn set_rel(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_rel(ctx, this)?;
    element_attrs::reflected_string_set(ctx, this, args, "rel")
}
