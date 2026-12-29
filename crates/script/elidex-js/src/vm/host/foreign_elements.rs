//! SVG 2 §5.13 and MathML Core §2.2.3 interface objects.
//! Installation is Window-only. Web IDL §3.7.1 rejects construction.

use super::super::shape::PropertyAttrs;
use super::super::value::{
    native_illegal_constructor_unreachable, CallShape, JsValue, NativeContext, ObjectId, VmError,
};
use super::super::VmInner;
use super::{element_attrs, events, html_element_proto};

impl VmInner {
    pub(in crate::vm) fn register_foreign_element_prototypes(&mut self, element_ctor: ObjectId) {
        let element = self.element_prototype.expect("Element registered");
        let (svg, svg_ctor) = self.foreign_interface("SVGElement", element, Some(element_ctor));
        self.svg_element_prototype = Some(svg);
        self.install_element_mixins(svg);
        let (math, _) = self.foreign_interface("MathMLElement", element, Some(element_ctor));
        self.mathml_element_prototype = Some(math);
        self.install_element_mixins(math);

        let (graphics, graphics_ctor) =
            self.foreign_interface("SVGGraphicsElement", svg, Some(svg_ctor));
        self.svg_graphics_prototype = Some(graphics);

        // SVG 2 §5.13.2 includes WindowEventHandlers. HTML §8.1.8.1
        // keeps the target on the svg element itself.
        let (root, _) = self.foreign_interface("SVGSVGElement", graphics, Some(graphics_ctor));
        self.svg_svg_prototype = Some(root);
        self.install_event_handler_attrs(root, &[elidex_script_session::HandlerScope::Window]);

        let (anchor, _) = self.foreign_interface("SVGAElement", graphics, Some(graphics_ctor));
        self.svg_a_prototype = Some(anchor);
        self.install_anchor_members(anchor);

        let (style, _) = self.foreign_interface("SVGStyleElement", svg, Some(svg_ctor));
        self.svg_style_prototype = Some(style);
        self.install_style_members(style);
        self.install_accessor_pair(
            style,
            self.well_known.title,
            html_element_proto::native_title_get,
            Some(html_element_proto::native_title_set),
            PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        let (script, _) = self.foreign_interface("SVGScriptElement", svg, Some(svg_ctor));
        self.svg_script_prototype = Some(script);
        self.install_script_members(script);
        self.install_svg_strings(svg, anchor, script);
    }

    pub(super) fn foreign_interface(
        &mut self,
        name: &str,
        parent: ObjectId,
        parent_ctor: Option<ObjectId>,
    ) -> (ObjectId, ObjectId) {
        let prototype = self.alloc_html_subclass_prototype(parent);
        let key = self.strings.intern(name);
        let ctor = events::install_ctor(
            self,
            prototype,
            name,
            native_illegal_constructor_unreachable,
            key,
            CallShape::IllegalConstructor,
        );
        if let Some(base) = parent_ctor {
            self.get_object_mut(ctor).prototype = Some(base);
        }
        (prototype, ctor)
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
