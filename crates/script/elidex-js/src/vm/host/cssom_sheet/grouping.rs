//! CSSOM §6.4.2, §6.4.5 and CSS Conditional 3 §7. Window interfaces.
use super::{
    coerce_first_arg_to_string_id, delete_rule, insert_rule, media, native_style_rule_css_text_get,
    native_style_rule_parent_style_sheet_get, native_style_rule_selector_text_get,
    native_style_rule_style_get, read, require_branded, shape, Entity, JsValue, NativeContext,
    ObjectId, ObjectKind, RuleKind, VmError, VmInner,
};
use crate::vm::value::{PropertyKey, PropertyValue};
use shape::PropertyAttrs as Attrs;

impl VmInner {
    fn css_interface(
        &mut self,
        name: &str,
        proto: ObjectId,
        parent: Option<(ObjectId, ObjectId)>,
    ) -> (ObjectId, ObjectId) {
        let ctor = self.create_illegal_constructor_function(
            name,
            crate::vm::value::native_illegal_constructor_unreachable,
        );
        if let Some((parent_proto, parent_ctor)) = parent {
            self.get_object_mut(proto).prototype = Some(parent_proto);
            self.get_object_mut(ctor).prototype = Some(parent_ctor);
        }
        let sid = self.strings.intern(name);
        self.define_shaped_property(
            ctor,
            PropertyKey::String(self.well_known.prototype),
            PropertyValue::Data(JsValue::Object(proto)),
            Attrs::BUILTIN,
        );
        self.define_shaped_property(
            proto,
            PropertyKey::String(self.well_known.constructor),
            PropertyValue::Data(JsValue::Object(ctor)),
            Attrs::METHOD,
        );
        self.define_shaped_property(
            proto,
            PropertyKey::Symbol(self.well_known_symbols.to_string_tag),
            PropertyValue::Data(JsValue::String(sid)),
            Attrs {
                configurable: true,
                ..Attrs::BUILTIN
            },
        );
        self.define_global_property(
            sid,
            PropertyValue::Data(JsValue::Object(ctor)),
            Attrs::METHOD,
        );
        (proto, ctor)
    }

    pub(super) fn css_list_interface(&mut self, name: &str, proto: ObjectId) {
        self.css_interface(name, proto, None);
        self.install_indexed_list_iterator(proto);
    }

    pub(super) fn install_rule_interfaces(&mut self) {
        let parent = self.strings.intern("parentRule");
        let rule = self.alloc_simple_prototype(
            &[
                (self.well_known.r#type, rule_type, None),
                (
                    self.well_known.css_text,
                    native_style_rule_css_text_get,
                    Some(ignore_css_text),
                ),
                (parent, parent_rule, None),
                (
                    self.well_known.parent_style_sheet,
                    native_style_rule_parent_style_sheet_get,
                    None,
                ),
            ],
            &[],
        );
        let base = self.css_interface("CSSRule", rule, None);
        for (name, kind) in [
            ("STYLE_RULE", RuleKind::Style),
            ("MEDIA_RULE", RuleKind::Media),
            ("SUPPORTS_RULE", RuleKind::Supports),
        ] {
            let key = PropertyKey::String(self.strings.intern(name));
            for target in [rule, base.1] {
                self.define_shaped_property(
                    target,
                    key,
                    PropertyValue::Data(JsValue::Number(f64::from(kind as u16))),
                    Attrs::WEBIDL_RO_PERMANENT,
                );
            }
        }
        let style = self.alloc_simple_prototype(
            &[
                (
                    self.well_known.selector_text,
                    native_style_rule_selector_text_get,
                    Some(super::native_style_rule_selector_text_set),
                ),
                (
                    self.well_known.style,
                    native_style_rule_style_get,
                    Some(|ctx, this, args| {
                        super::require_style_rule_receiver(ctx, this, "style")?;
                        super::super::dom_bridge::put_forwards(ctx, this, args, "style", "cssText")
                    }),
                ),
            ],
            &[],
        );
        self.css_interface("CSSStyleRule", style, Some(base));
        self.css_style_rule_prototype = Some(style);
        let group = self.alloc_simple_prototype(
            &[(self.well_known.css_rules, children, None)],
            &[
                (self.well_known.insert_rule, group_insert, 1),
                (self.well_known.delete_rule, group_delete, 1),
            ],
        );
        let grouping = self.css_interface("CSSGroupingRule", group, Some(base));
        let condition_text = self.strings.intern("conditionText");
        let cond = self.alloc_simple_prototype(&[(condition_text, condition, None)], &[]);
        let conditional = self.css_interface("CSSConditionRule", cond, Some(grouping));
        let matches = self.strings.intern("matches");
        let media = self.strings.intern("media");
        let m = self.alloc_simple_prototype(
            &[
                (matches, media_matches, None),
                (media, media::get, Some(media::forward)),
            ],
            &[],
        );
        self.css_interface("CSSMediaRule", m, Some(conditional));
        self.css_media_rule_prototype = Some(m);
        let s = self.alloc_simple_prototype(&[(matches, supports_matches, None)], &[]);
        self.css_interface("CSSSupportsRule", s, Some(conditional));
        self.css_supports_rule_prototype = Some(s);
        self.install_media_list();
    }
}

pub(super) fn rule(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<(Entity, u64, RuleKind), VmError> {
    require_branded(ctx, this, "CSSRule", method, |kind| {
        if let ObjectKind::CSSRule {
            sheet_entity_bits,
            rule_id,
            kind,
        } = kind
        {
            Some((Entity::from_bits(*sheet_entity_bits)?, *rule_id, *kind))
        } else {
            None
        }
    })
}

pub(super) fn group(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<(Entity, u64), VmError> {
    let (owner, id, kind) = rule(ctx, this, method)?;
    if kind == RuleKind::Style {
        return Err(VmError::type_error("Expected a grouping rule"));
    }
    Ok((owner, id))
}

fn rule_type(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(f64::from(
        rule(ctx, this, "type")?.2 as u16,
    )))
}

fn ignore_css_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    rule(ctx, this, "cssText")?;
    coerce_first_arg_to_string_id(ctx, args)?;
    Ok(JsValue::Undefined)
}

fn parent_rule(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, id, _) = rule(ctx, this, "parentRule")?;
    let parent = read(ctx, owner, Some(id), |sheet| sheet.parent_rule(id))?.flatten();
    Ok(parent.map_or(JsValue::Null, |(parent, kind)| {
        JsValue::Object(ctx.vm.alloc_rule(owner, parent, kind))
    }))
}

fn children(ctx: &mut NativeContext<'_>, this: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    let (owner, id) = group(ctx, this, "cssRules")?;
    super::check_access(ctx, owner, Some(id))?;
    Ok(JsValue::Object(ctx.vm.alloc_css_rule_list(owner, Some(id))))
}
fn group_insert(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, id) = group(ctx, this, "insertRule")?;
    insert_rule(ctx, owner, Some(id), args)
}
fn group_delete(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, id) = group(ctx, this, "deleteRule")?;
    delete_rule(ctx, owner, Some(id), args)
}
fn condition(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, id) = group(ctx, this, "conditionText")?;
    let text = read(ctx, owner, Some(id), |sheet| sheet.condition_text(id))?
        .flatten()
        .unwrap_or_default();
    Ok(JsValue::String(ctx.vm.strings.intern(&text)))
}

fn media_matches(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, id) = media::require_media_rule(ctx, this)?;
    let env = ctx.vm.media_environment();
    let matched = ctx
        .host_if_bound()
        .map(|hd| {
            let doc = hd.document();
            hd.with_session_and_dom(|session, dom| {
                elidex_dom_api::cssom_sheet::media_rule_matches(doc, owner, id, &env, session, dom)
            })
        })
        .transpose()
        .map_err(|err| super::super::dom_bridge::dom_api_error_to_vm_error(ctx.vm, err))?
        .unwrap_or(false);
    Ok(JsValue::Boolean(matched))
}

fn supports_matches(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, id, kind) = rule(ctx, this, "matches")?;
    if kind != RuleKind::Supports {
        return Err(VmError::type_error("Expected CSSSupportsRule"));
    }
    Ok(JsValue::Boolean(
        read(ctx, owner, Some(id), |sheet| {
            sheet.condition_matches(id, None)
        })?
        .unwrap_or(false),
    ))
}
