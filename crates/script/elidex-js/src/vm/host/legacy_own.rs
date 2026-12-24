//! Web IDL §3.9.1, §3.9.6 and §3.9.7. Snapshot keys, never live values.
use super::super::array_index::OwnKey;
use super::super::coerce_format::parse_array_index_u32;
use super::super::exotic_define::Definition;
use super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, Property, PropertyKey, StringId, VmError,
};
use super::super::VmInner;
use super::named_property_exotic::visible_for_get;

pub(in crate::vm) fn supports(kind: &ObjectKind) -> bool {
    match kind {
        ObjectKind::HtmlCollection
        | ObjectKind::NodeList
        | ObjectKind::NamedNodeMap
        | ObjectKind::DOMTokenList { .. }
        | ObjectKind::DOMStringMap { .. }
        | ObjectKind::CSSStyleDeclaration { .. }
        | ObjectKind::CSSRuleStyleDeclaration { .. }
        | ObjectKind::CSSRuleList { .. }
        | ObjectKind::MediaList { .. }
        | ObjectKind::StyleSheetList { .. } => true,
        #[cfg(feature = "compat-webapi")]
        ObjectKind::Storage { .. } => true,
        _ => false,
    }
}

fn named_only(kind: &ObjectKind) -> bool {
    #[cfg(feature = "compat-webapi")]
    if matches!(kind, ObjectKind::Storage { .. }) {
        return true;
    }
    matches!(kind, ObjectKind::DOMStringMap { .. })
}

/// Use the IDL getter directly. An expando named length must not run script.
fn prefix(vm: &mut VmInner, id: ObjectId) -> Result<(usize, Vec<StringId>), VmError> {
    let mut ctx = NativeContext::new_call(vm);
    let this = JsValue::Object(id);
    let length = match ctx.get_object(id).kind {
        ObjectKind::DOMStringMap { .. } => {
            return Ok((
                0,
                super::dataset::collect_keys(ctx.vm, id)
                    .transpose()?
                    .unwrap_or_default(),
            ))
        }
        #[cfg(feature = "compat-webapi")]
        ObjectKind::Storage { .. } => {
            return Ok((
                0,
                super::storage::collect_keys(ctx.vm, id)
                    .transpose()?
                    .unwrap_or_default(),
            ))
        }
        ObjectKind::HtmlCollection | ObjectKind::NodeList => {
            let is_html_collection = matches!(ctx.get_object(id).kind, ObjectKind::HtmlCollection);
            let (len, names) = super::dom_collection::with_collection(
                &mut ctx,
                id,
                (0, Vec::new()),
                |dom, coll| {
                    let len = coll.length(dom);
                    let names = if is_html_collection {
                        coll.supported_names(dom)
                    } else {
                        Vec::new()
                    };
                    (len, names)
                },
            );
            return Ok((
                len,
                names
                    .iter()
                    .map(|name| ctx.vm.strings.intern_dom(name))
                    .collect(),
            ));
        }
        ObjectKind::NamedNodeMap => {
            let Some(&owner) = ctx.vm.named_node_map_states.get(&id) else {
                return Ok((0, Vec::new()));
            };
            let mut names =
                super::named_node_map::attribute_names_snapshot_if_bound(&mut ctx, owner);
            let len = names.len();
            if let Some(host) = ctx.host_if_bound() {
                names.retain(|name| {
                    elidex_dom_api::live_collection::supports_attribute_name(
                        host.dom(),
                        owner,
                        name,
                    )
                });
            }
            return Ok((
                len,
                names
                    .iter()
                    .map(|name| ctx.vm.strings.intern_dom(name))
                    .collect(),
            ));
        }
        ObjectKind::DOMTokenList { .. } => super::class_list::native_class_list_length_get,
        ObjectKind::CSSStyleDeclaration { .. } | ObjectKind::CSSRuleStyleDeclaration { .. } => {
            super::css_style_declaration::native_style_length_get
        }
        ObjectKind::CSSRuleList { .. } => super::cssom_sheet::native_rule_list_length_get,
        ObjectKind::MediaList { .. } => super::cssom_sheet::media_length,
        ObjectKind::StyleSheetList { .. } => super::cssom_sheet::native_style_sheet_list_length_get,
        _ => unreachable!(),
    };
    let JsValue::Number(n) = length(&mut ctx, this, &[])? else {
        return Err(VmError::type_error("Invalid indexed collection length"));
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok((n as usize, Vec::new()))
}

pub(super) fn supports_key(vm: &mut VmInner, id: ObjectId, sid: StringId) -> Result<bool, VmError> {
    let index = parse_array_index_u32(vm.strings.get(sid));
    let kind = &vm.get_object(id).kind;
    let names_only = named_only(kind);
    if !names_only
        && index.is_none()
        && !matches!(kind, ObjectKind::HtmlCollection | ObjectKind::NamedNodeMap)
    {
        return Ok(false);
    }
    let (len, names) = prefix(vm, id)?;
    if !names_only {
        if let Some(i) = index {
            return Ok((i as usize) < len);
        }
    }
    Ok(names.contains(&sid))
}

pub(in crate::vm) fn keys(vm: &mut VmInner, id: ObjectId) -> Result<Vec<OwnKey>, VmError> {
    let (len, names) = prefix(vm, id)?;
    let mut keys = Vec::with_capacity(len + names.len());
    keys.extend((0..len).map(OwnKey::Dense));
    for sid in names {
        // §3.9.6 step 3 includes out-of-range numeric names even though
        // §3.9.1 does not give them a named descriptor. Avoid duplicates.
        if parse_array_index_u32(vm.strings.get(sid)).is_none_or(|i| i as usize >= len)
            && visible_for_get(vm, id, sid)?
        {
            keys.push(OwnKey::Named(PropertyKey::String(sid)));
        }
    }
    let mut symbols = Vec::new();
    for (k, _) in vm.get_object(id).storage.iter_keys(&vm.shapes) {
        match k {
            PropertyKey::Symbol(_) => symbols.push(OwnKey::Named(k)),
            PropertyKey::String(s)
                if parse_array_index_u32(vm.strings.get(s)).is_some_and(|i| (i as usize) < len) => {
            }
            PropertyKey::String(_) => keys.push(OwnKey::Named(k)),
        }
    }
    keys.extend(symbols);
    Ok(keys)
}

#[cold]
pub(in crate::vm) fn descriptor(
    vm: &mut VmInner,
    id: ObjectId,
    key: OwnKey,
) -> Result<Option<Property>, VmError> {
    let (raw, index) = match key {
        OwnKey::Dense(i) => (super::super::natives_array::index_to_number(i), true),
        OwnKey::Named(PropertyKey::String(s)) => (
            JsValue::String(s),
            parse_array_index_u32(vm.strings.get(s)).is_some(),
        ),
        OwnKey::Named(PropertyKey::Symbol(_)) => return Ok(None),
    };
    let Some(value) = vm.try_host_property(id, raw).transpose()? else {
        return Ok(None);
    };
    let mut prop = Property::data(value);
    if !named_only(&vm.get_object(id).kind) {
        // Web IDL §3.9.1. HTMLOptionsCollection has an indexed setter
        // but inherits the read-only HTMLCollection named getter.
        prop.writable = index && has_indexed_setter(vm, id);
        prop.enumerable = index;
    }
    Ok(Some(prop))
}

fn has_indexed_setter(vm: &VmInner, id: ObjectId) -> bool {
    vm.live_collection_states
        .get(&id)
        .is_some_and(|coll| matches!(coll.filter(), elidex_dom_api::CollectionFilter::Options))
}

fn set_option(vm: &mut VmInner, id: ObjectId, index: u32, value: JsValue) -> Result<bool, VmError> {
    let select = vm
        .live_collection_states
        .get(&id)
        .and_then(elidex_dom_api::LiveCollection::root)
        .ok_or_else(|| VmError::type_error("Detached options collection"))?;
    let option = match value {
        JsValue::Null | JsValue::Undefined => JsValue::Null,
        JsValue::Object(o) if matches!(vm.get_object(o).kind, ObjectKind::HostObject { .. }) => {
            value
        }
        _ => return Err(VmError::type_error("Expected an HTMLOptionElement")),
    };
    let mark = vm.element_queue_length();
    let result = super::dom_bridge::invoke_dom_api(
        &mut NativeContext::new_call(vm),
        "options.index.set",
        select,
        &[JsValue::Number(f64::from(index)), option],
    );
    let thrown = result
        .as_ref()
        .map_or_else(VmError::thrown_value, |_| JsValue::Undefined);
    vm.leave_element_queue(mark, &[JsValue::Object(id), value, thrown]);
    result.map(|_| true)
}

/// Web IDL §3.9.2. Unsupported indices can reach inherited setters.
/// Supported indices without setters are read-only even with another receiver.
pub(in crate::vm) fn try_set_index(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
    value: JsValue,
    same_receiver: bool,
) -> Result<bool, VmError> {
    let PropertyKey::String(sid) = key else {
        return Ok(false);
    };
    if named_only(&vm.get_object(id).kind) {
        return Ok(false);
    }
    let Some(index) = parse_array_index_u32(vm.strings.get(sid)) else {
        return Ok(false);
    };
    if has_indexed_setter(vm, id) {
        if same_receiver {
            return set_option(vm, id, index, value);
        }
    } else if supports_key(vm, id, sid)? {
        return Err(VmError::type_error("Cannot assign to read only property"));
    }
    Ok(false)
}

/// Web IDL §3.9.3. None denotes an accessor or generic descriptor.
/// Check supported names independently of prototype visibility.
pub(in crate::vm) fn try_define(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
    value: Option<JsValue>,
) -> Result<Definition, VmError> {
    let PropertyKey::String(sid) = key else {
        return Ok(Definition::Ordinary);
    };
    let data = || value.ok_or_else(|| VmError::type_error("Expected a data descriptor"));
    let obj = vm.get_object(id);
    if !named_only(&obj.kind) {
        if let Some(index) = parse_array_index_u32(vm.strings.get(sid)) {
            if !has_indexed_setter(vm, id) {
                return Ok(Definition::Refused("Cannot define read-only index"));
            }
            set_option(vm, id, index, data()?)?;
            return Ok(Definition::Accepted);
        }
    }
    let raw = JsValue::String(sid);
    let result = match obj.kind {
        ObjectKind::DOMStringMap { .. } => super::dataset::try_set(vm, id, raw, data()?),
        _ if obj.storage.get(key, &vm.shapes).is_some() => return Ok(Definition::Ordinary),
        #[cfg(feature = "compat-webapi")]
        ObjectKind::Storage { .. } => super::storage::try_set(vm, id, raw, data()?),
        ObjectKind::HtmlCollection | ObjectKind::NamedNodeMap => {
            if supports_key(vm, id, sid)? {
                return Ok(Definition::Refused(
                    "Cannot define read-only named property",
                ));
            }
            return Ok(Definition::Ordinary);
        }
        _ => return Ok(Definition::Ordinary),
    };
    Ok(if result.transpose()?.is_some() {
        Definition::Accepted
    } else {
        Definition::Ordinary
    })
}
