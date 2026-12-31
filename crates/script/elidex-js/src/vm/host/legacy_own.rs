//! Web IDL §3.9.1, §3.9.4, §3.9.6 and §3.9.7. Snapshot keys, never live values.
use super::super::array_index::OwnKey;
use super::super::coerce_format::parse_array_index_u32;
use super::super::exotic_define::Definition;
use super::super::shape::PropertyAttrs;
use super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, Property, PropertyKey, PropertyValue, StringId,
    VmError,
};
use super::super::VmInner;
use super::dom_collection::released_error;
use super::events_modern::{data_transfer::item_list, touch};
use super::html_options_collection::{options_list, OptionsList};
use super::named_property_exotic::visible_for_get;
use elidex_ecs::Entity;

impl VmInner {
    /// Web IDL §3.7.9 step 1.1. Install %Array.prototype.values%
    /// during realm setup, before script can replace the Array iterator.
    pub(super) fn install_indexed_list_iterator(&mut self, proto: ObjectId) {
        let key = PropertyKey::Symbol(self.well_known_symbols.iterator);
        let values = self
            .get_property_value(self.array_prototype.expect("Array.prototype"), key)
            .expect("pristine Array iterator");
        self.define_shaped_property(
            proto,
            key,
            PropertyValue::Data(values),
            PropertyAttrs::METHOD,
        );
    }
}

pub(in crate::vm) fn supports(kind: &ObjectKind) -> bool {
    match kind {
        ObjectKind::HtmlCollection
        | ObjectKind::FileList
        | ObjectKind::DOMStringList(_)
        | ObjectKind::TouchList
        | ObjectKind::DataTransferItemList { .. }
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
                ctx.vm,
                id,
                (0, Vec::new()),
                |dom, _, coll| {
                    let len = coll.length(dom);
                    let names = if is_html_collection {
                        coll.supported_names(dom)
                    } else {
                        Vec::new()
                    };
                    (len, names)
                },
            )?;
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
        ObjectKind::DOMStringList(ref strings) => return Ok((strings.len(), Vec::new())),
        ObjectKind::FileList => super::file_list::native_file_list_get_length,
        ObjectKind::TouchList => touch::native_touch_list_get_length,
        ObjectKind::DataTransferItemList { .. } => item_list::native_dt_item_list_get_length,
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

/// Web IDL §3.9.1 step 1. A missing index falls through to ordinary lookup.
/// The IDL item methods map the same absence to null.
pub(in crate::vm) fn list_item(vm: &mut VmInner, id: ObjectId, index: u32) -> Option<JsValue> {
    let i = index as usize;
    let item = match vm.get_object(id).kind {
        ObjectKind::DOMStringList(ref strings) => {
            return strings.get(i).map(|&string| JsValue::String(string))
        }
        ObjectKind::FileList => *vm.file_list_data.get(&id)?.file_ids.get(i)?,
        ObjectKind::TouchList => *vm.touch_list_states.get(&id)?.items.get(i)?,
        ObjectKind::DataTransferItemList { parent_dt_id } => {
            vm.data_transfer_states.get(&parent_dt_id)?.items.get(i)?;
            item_list::item_wrapper_for(vm, parent_dt_id, index)
        }
        _ => return None,
    };
    Some(JsValue::Object(item))
}

/// A finite numeric key can name a DOM item even before JS interns
/// its spelling. Probe just that name, without interning any misses.
pub(in crate::vm) fn supports_uninterned_name(
    vm: &mut VmInner,
    id: ObjectId,
    name: &str,
) -> Result<bool, VmError> {
    let mut current = Some(id);
    for _ in 0..super::super::property_lookup::PROTO_CHAIN_LIMIT {
        let Some(holder) = current else { break };
        // A canonical numeric key stops at a typed array (§10.4.5.5).
        if matches!(vm.get_object(holder).kind, ObjectKind::TypedArray { .. }) {
            break;
        }
        if supports_own_name(vm, holder, name)? {
            return Ok(true);
        }
        current = vm.get_object(holder).prototype;
    }
    Ok(false)
}

fn supports_own_name(vm: &mut VmInner, id: ObjectId, name: &str) -> Result<bool, VmError> {
    match vm.get_object(id).kind {
        ObjectKind::HtmlCollection => {
            let units: Vec<_> = name.encode_utf16().collect();
            super::dom_collection::with_collection(vm, id, false, |dom, _, coll| {
                coll.named_item(dom, &units).is_some()
            })
        }
        ObjectKind::NamedNodeMap => {
            let Some(&owner) = vm.named_node_map_states.get(&id) else {
                return Ok(false);
            };
            let Some(host) = vm.host_data.as_deref().filter(|h| h.is_bound()) else {
                return Ok(false);
            };
            let dom = host.dom_shared();
            Ok(dom.has_attribute(owner, name)
                && elidex_dom_api::live_collection::supports_attribute_name(
                    dom,
                    owner,
                    &name.into(),
                ))
        }
        _ => Ok(false),
    }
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

/// Web IDL §3.9.4. None delegates to OrdinaryDelete (step 3).
pub(in crate::vm) fn try_delete(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
) -> Result<Option<bool>, VmError> {
    let PropertyKey::String(sid) = key else {
        return Ok(None);
    };
    let kind = &vm.get_object(id).kind;
    if !supports(kind) {
        return Ok(None);
    }
    // The two named-only interfaces have deleters, including for numeric names.
    match kind {
        ObjectKind::DOMStringMap { .. } => {
            return super::dataset::try_delete(vm, id, sid).transpose()
        }
        #[cfg(feature = "compat-webapi")]
        ObjectKind::Storage { .. } => {
            return super::storage::try_delete(vm, id, JsValue::String(sid)).transpose()
        }
        _ => {}
    }
    if parse_array_index_u32(vm.strings.get(sid)).is_some() {
        return Ok(Some(!supports_key(vm, id, sid)?));
    }
    if matches!(kind, ObjectKind::HtmlCollection | ObjectKind::NamedNodeMap)
        && supports_key(vm, id, sid)?
        && visible_for_get(vm, id, sid)?
    {
        return Ok(Some(false));
    }
    Ok(None)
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
        prop.writable = index && indexed_setter(vm, id)?.is_some();
        prop.enumerable = index;
    }
    Ok(Some(prop))
}

/// Web IDL §3.9.2 and ECMA-262 §10.1.9.2. For an inherited index,
/// Set only needs the descriptor's writability. Never fetch the item.
pub(in crate::vm) fn index_for_set(
    vm: &mut VmInner,
    id: ObjectId,
    index: usize,
) -> Result<Option<Property>, VmError> {
    let kind = &vm.get_object(id).kind;
    // A single index needs neither supported names nor the rest of a live list.
    let present = match kind {
        ObjectKind::HtmlCollection | ObjectKind::NodeList => {
            super::dom_collection::with_collection(vm, id, false, |dom, _, coll| {
                coll.item(index, dom).is_some()
            })?
        }
        ObjectKind::NamedNodeMap => {
            let Some(&owner) = vm.named_node_map_states.get(&id) else {
                return Ok(None);
            };
            index
                < super::named_node_map::attribute_count_if_bound(
                    &mut NativeContext::new_call(vm),
                    owner,
                )
        }
        _ if supports(kind) && !named_only(kind) => index < prefix(vm, id)?.0,
        _ => false,
    };
    if !present {
        return Ok(None);
    }
    let mut prop = Property::data(JsValue::Undefined);
    prop.writable = indexed_setter(vm, id)?.is_some();
    Ok(Some(prop))
}

/// The `<select>` behind the object's indexed setter, if it has one. A released
/// collection throws, and an unbound one has none. VM-defined.
fn indexed_setter(vm: &VmInner, id: ObjectId) -> Result<Option<Entity>, VmError> {
    match options_list(vm, id) {
        OptionsList::Select(select) => Ok(Some(select)),
        OptionsList::Released => Err(released_error()),
        OptionsList::NotCollection
        | OptionsList::Unbound
        | OptionsList::Snapshot
        | OptionsList::Other => Ok(None),
    }
}

fn set_option(
    vm: &mut VmInner,
    id: ObjectId,
    select: Entity,
    index: u32,
    value: JsValue,
) -> Result<bool, VmError> {
    let option = match value {
        JsValue::Null | JsValue::Undefined => JsValue::Null,
        JsValue::Object(o) if matches!(vm.get_object(o).kind, ObjectKind::HostObject { .. }) => {
            value
        }
        _ => return Err(VmError::type_error("Expected an HTMLOptionElement")),
    };
    let mark = vm.enter_element_queue();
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
    if let Some(select) = indexed_setter(vm, id)? {
        if same_receiver {
            return set_option(vm, id, select, index, value);
        }
    } else if supports_key(vm, id, sid)? {
        return Err(vm.read_only_error(key));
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
            let Some(select) = indexed_setter(vm, id)? else {
                return Ok(Definition::Refused("Cannot define read-only index"));
            };
            set_option(vm, id, select, index, data()?)?;
            return Ok(Definition::Accepted);
        }
    }
    let result = match obj.kind {
        ObjectKind::DOMStringMap { .. } => super::dataset::try_set(vm, id, sid, data()?),
        _ if obj.storage.get(key, &vm.shapes).is_some() => return Ok(Definition::Ordinary),
        #[cfg(feature = "compat-webapi")]
        ObjectKind::Storage { .. } => {
            super::storage::try_set(vm, id, JsValue::String(sid), data()?)
        }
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
