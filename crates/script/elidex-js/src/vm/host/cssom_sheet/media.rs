//! CSSOM §4.4. MediaList is a live view of the owning rule.
use super::{
    coerce_first_arg_to_string_id, grouping, invoke_dom_api, item_index, list_length, read,
    require_branded, rule_id_to_js, shape, Entity, JsValue, NativeContext, Object, ObjectKind,
    PropertyStorage, RuleKind, VmError, VmInner, WrapperKey, WrapperKind,
};

impl VmInner {
    pub(super) fn install_media_list(&mut self) {
        let text = self.strings.intern("mediaText");
        let append = self.strings.intern("appendMedium");
        let delete = self.strings.intern("deleteMedium");
        let string = self.strings.intern("toString");
        let proto = self.alloc_simple_prototype(
            &[
                (self.well_known.length, media_length, None),
                (text, media_text, Some(set_text)),
            ],
            &[
                (self.well_known.item, item, 1),
                (append, append_medium, 1),
                (delete, delete_medium, 1),
                (string, media_text, 0),
            ],
        );
        self.css_list_interface("MediaList", proto);
        self.css_media_list_prototype = Some(proto);
    }
}

pub(super) fn require_media_rule(
    ctx: &NativeContext<'_>,
    this: JsValue,
) -> Result<(Entity, u64), VmError> {
    let (owner, id, kind) = grouping::rule(ctx, this, "media")?;
    if kind != RuleKind::Media {
        return Err(VmError::type_error("Expected CSSMediaRule"));
    }
    Ok((owner, id))
}
fn list(ctx: &NativeContext<'_>, this: JsValue) -> Result<(Entity, u64), VmError> {
    require_branded(ctx, this, "MediaList", "mediaText", |kind| {
        if let ObjectKind::MediaList {
            sheet_entity_bits,
            rule_id,
        } = kind
        {
            Some((Entity::from_bits(*sheet_entity_bits)?, *rule_id))
        } else {
            None
        }
    })
}

pub(super) fn get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, id) = require_media_rule(ctx, this)?;
    super::check_access(ctx, owner, Some(id))?;
    let obj = ctx.vm.intern_wrapper(
        WrapperKey::entity_rule(owner, WrapperKind::MediaList, id),
        |vm| {
            vm.alloc_object(Object {
                kind: ObjectKind::MediaList {
                    sheet_entity_bits: owner.to_bits().get(),
                    rule_id: id,
                },
                prototype: vm.css_media_list_prototype,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                extensible: true,
            })
        },
    );
    Ok(JsValue::Object(obj))
}

pub(in crate::vm::host) fn media_length(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, id) = list(ctx, this)?;
    let len = read(ctx, owner, Some(id), |s| {
        s.media_list(id).map_or(0, |q| q.0.len())
    })?
    .unwrap_or(0);
    Ok(list_length(len))
}
fn media_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, id) = list(ctx, this)?;
    let text = read(ctx, owner, Some(id), |s| s.condition_text(id))?
        .flatten()
        .unwrap_or_default();
    Ok(JsValue::String(ctx.vm.strings.intern(&text)))
}
pub(super) fn indexed(
    ctx: &mut NativeContext<'_>,
    owner: Entity,
    id: u64,
    index: u32,
) -> Result<Option<JsValue>, VmError> {
    let Some(text) = read(ctx, owner, Some(id), |s| {
        s.media_list(id)?
            .0
            .get(index as usize)
            .map(ToString::to_string)
    })?
    .flatten() else {
        return Ok(None);
    };
    Ok(Some(JsValue::String(ctx.vm.strings.intern(&text))))
}
fn item(ctx: &mut NativeContext<'_>, this: JsValue, args: &[JsValue]) -> Result<JsValue, VmError> {
    let (owner, id) = list(ctx, this)?;
    let index = item_index(ctx, args)?;
    Ok(indexed(ctx, owner, id, index)?.unwrap_or(JsValue::Null))
}

fn change(
    ctx: &mut NativeContext<'_>,
    (owner, id): (Entity, u64),
    args: &[JsValue],
    method: &'static str,
) -> Result<JsValue, VmError> {
    let Some(value) = args.first() else {
        return Err(VmError::type_error("Expected a medium"));
    };
    let text = if method == "media.set" && matches!(value, JsValue::Null) {
        ctx.vm.well_known.empty
    } else {
        coerce_first_arg_to_string_id(ctx, args)?
    };
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::Undefined);
    }
    invoke_dom_api(
        ctx,
        method,
        owner,
        &[rule_id_to_js(id), JsValue::String(text)],
    )
}
pub(super) fn forward(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_media_rule(ctx, this)?;
    super::super::dom_bridge::put_forwards(ctx, this, args, "media", "mediaText")
}
fn set_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    change(ctx, list(ctx, this)?, args, "media.set")
}
fn append_medium(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    change(ctx, list(ctx, this)?, args, "media.append")
}
fn delete_medium(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    change(ctx, list(ctx, this)?, args, "media.delete")
}
