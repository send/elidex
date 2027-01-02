//! SVG 2 §4.6.7. Cache the reflection, never the current attribute or value.

use elidex_dom_api::element::svg_string::SvgString;
use elidex_ecs::{Entity, Namespace, NodeKind};

use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    native_illegal_constructor_unreachable, JsValue, NativeContext, Object, ObjectId, ObjectKind,
    PropertyStorage, VmError,
};
use super::super::wrapper_intern::{WrapperKey, WrapperKind};
use super::super::VmInner;

impl VmInner {
    pub(super) fn install_svg_strings(
        &mut self,
        svg: ObjectId,
        anchor: ObjectId,
        script: ObjectId,
    ) {
        let parent = self.object_prototype.expect("Object registered");
        let proto = self.alloc_html_subclass_prototype(parent);
        let ctor = self.create_illegal_constructor_function(
            "SVGAnimatedString",
            native_illegal_constructor_unreachable,
        );
        self.wire_constructor_global("SVGAnimatedString", ctor, proto);
        self.svg_animated_string_prototype = Some(proto);
        let base = self.strings.intern("baseVal");
        let anim = self.strings.intern("animVal");
        let attrs = PropertyAttrs::WEBIDL_RO_ACCESSOR;
        self.install_accessor_pair(proto, base, get_value, Some(set_base), attrs);
        self.install_accessor_pair(proto, anim, get_value, None, attrs);
        self.install_accessor_pair(svg, self.well_known.class_name, get_class, None, attrs);
        self.install_accessor_pair(anchor, self.well_known.target, get_target, None, attrs);
        self.install_accessor_pair(anchor, self.well_known.href, get_href::<false>, None, attrs);
        self.install_accessor_pair(script, self.well_known.href, get_href::<true>, None, attrs);
    }
}

fn get_class(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    reflection(ctx, this, SvgString::Class, None)
}

fn get_target(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    reflection(ctx, this, SvgString::Target, Some("a"))
}

fn get_href<const SCRIPT: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    reflection(
        ctx,
        this,
        SvgString::Href,
        Some(if SCRIPT { "script" } else { "a" }),
    )
}

fn illegal() -> VmError {
    VmError::type_error("Illegal invocation")
}

fn reflection(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    source: SvgString,
    local: Option<&str>,
) -> Result<JsValue, VmError> {
    let owner =
        super::event_target::require_receiver(ctx, this, "SVGElement", source.name(), |kind| {
            kind == NodeKind::Element
        })?
        .ok_or_else(illegal)?;
    let dom = ctx.host().dom_shared();
    let matches = local.map_or_else(
        || dom.namespace_of(owner) == Namespace::Svg,
        |tag| dom.matches_element_name(owner, elidex_ecs::ElementNameQuery::Svg(tag)),
    );
    if !matches {
        return Err(illegal());
    }
    let name = ctx.vm.strings.intern(source.name());
    let key = WrapperKey::entity_named(owner, WrapperKind::SvgAnimatedString, name);
    Ok(JsValue::Object(ctx.vm.intern_wrapper(key, |vm| {
        vm.alloc_object(Object {
            kind: ObjectKind::SvgAnimatedString { owner, source },
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: vm.svg_animated_string_prototype,
            extensible: true,
        })
    })))
}

fn receiver(ctx: &NativeContext<'_>, this: JsValue) -> Result<(Entity, SvgString), VmError> {
    let JsValue::Object(id) = this else {
        return Err(illegal());
    };
    match ctx.vm.get_object(id).kind {
        ObjectKind::SvgAnimatedString { owner, source } => Ok((owner, source)),
        _ => Err(illegal()),
    }
}

fn get_value(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, source) = receiver(ctx, this)?;
    let value = source.value(ctx.host_if_bound().ok_or_else(illegal)?.dom_shared(), owner);
    Ok(JsValue::String(ctx.vm.strings.intern_dom(&value)))
}

fn set_base(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, source) = receiver(ctx, this)?;
    let sid = super::dom_bridge::coerce_first_arg_to_string_id(ctx, args)?;
    // Conversion can run script that adds or removes href.
    let name = source.attribute(ctx.host_if_bound().ok_or_else(illegal)?.dom_shared(), owner);
    let value = ctx.vm.strings.dom_string(sid);
    super::element_attrs::attr_set(ctx, owner, name, value);
    Ok(JsValue::Undefined)
}
