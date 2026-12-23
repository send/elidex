//! Header value pairs for Web IDL §3.7.9.2 and Fetch §2.2.2.

use super::super::super::value::{JsValue, ObjectId, StringId};
use super::super::super::VmInner;
use super::HeadersGuard;

type Entry = (StringId, StringId);

/// Both lists contain pool-permanent StringIds and are swept together
/// with the Headers instance. Only the insertion-order list is mutable.
#[derive(Debug)]
pub(crate) struct HeadersState {
    list: Vec<Entry>,
    combined: Option<Vec<Entry>>,
    pub(crate) guard: HeadersGuard,
}

impl HeadersState {
    pub(in crate::vm::host) fn new(guard: HeadersGuard) -> Self {
        Self {
            list: Vec::new(),
            combined: None,
            guard,
        }
    }

    pub(in crate::vm::host) fn list(&self) -> &[Entry] {
        &self.list
    }

    pub(in crate::vm::host) fn list_mut(&mut self) -> &mut Vec<Entry> {
        self.combined = None;
        &mut self.list
    }
}

/// Join every `StringId` in `values` with `", "` into a single
/// interned `StringId` (WHATWG Fetch §2.2.2 header list get).
/// Used by `Headers.get` for multi-valued headers and by
/// `super::super::body_mixin::content_type_of` so `Blob.type` and
/// `resp.headers.get('content-type')` always agree on the
/// combined form — visibility is `pub(in crate::vm::host)`
/// (re-exported via [`super`] so external callers stay at
/// `super::headers::join_values_comma_space` without reaching
/// into the `iteration` submodule).
///
/// **Caller contract**: `values` must be non-empty.  A zero-length
/// input is a logic error (the caller should short-circuit to
/// the "no matching header" sentinel before calling); the body
/// still returns the empty interned string in that case, which
/// is harmless but not a defined output.
pub(in crate::vm::host) fn join_values_comma_space(
    vm: &mut VmInner,
    values: &[StringId],
) -> StringId {
    if values.len() == 1 {
        return values[0];
    }
    let mut joined = String::new();
    for (i, &sid) in values.iter().enumerate() {
        if i > 0 {
            joined.push_str(", ");
        }
        joined.push_str(&vm.strings.get_utf8(sid));
    }
    vm.strings.intern(&joined)
}

pub(in crate::vm::host) fn pair(
    vm: &mut VmInner,
    id: ObjectId,
    index: usize,
) -> Option<(JsValue, JsValue)> {
    let state = vm.headers_states.get(&id)?;
    if state.combined.is_none() {
        let pairs = sort_and_combine(vm, state.list.clone());
        vm.headers_states.get_mut(&id)?.combined = Some(pairs);
    }
    let &(key, value) = vm.headers_states.get(&id)?.combined.as_ref()?.get(index)?;
    Some((JsValue::String(key), JsValue::String(value)))
}

// Fetch §2.2.2. Stable sorting preserves occurrence order within a name.
// Each set-cookie yields a separate pair.
fn sort_and_combine(vm: &mut VmInner, mut list: Vec<Entry>) -> Vec<Entry> {
    list.sort_by(|a, b| vm.strings.get(a.0).cmp(vm.strings.get(b.0)));
    let mut pairs = Vec::with_capacity(list.len());
    for group in list.chunk_by(|a, b| a.0 == b.0) {
        let name = group[0].0;
        if group.len() == 1 || name == vm.well_known.set_cookie_header {
            pairs.extend_from_slice(group);
        } else {
            let values: Vec<_> = group.iter().map(|(_, value)| *value).collect();
            pairs.push((name, join_values_comma_space(vm, &values)));
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::{pair, HeadersGuard};
    use crate::vm::Vm;

    #[test]
    fn live_pairs_cache_reused_until_mutation() {
        let mut vm = Vm::new();
        let id = vm.inner.create_headers(HeadersGuard::None);
        let key = vm.inner.strings.intern("a");
        let value = vm.inner.strings.intern("1");
        vm.inner
            .headers_states
            .get_mut(&id)
            .unwrap()
            .list_mut()
            .push((key, value));
        assert!(pair(&mut vm.inner, id, 0).is_some());
        let cached = |vm: &Vm| {
            vm.inner.headers_states[&id]
                .combined
                .as_ref()
                .map(Vec::as_ptr)
        };
        let first = cached(&vm);
        assert!(first.is_some());
        assert!(pair(&mut vm.inner, id, 1).is_none());
        assert_eq!(cached(&vm), first);
        vm.inner
            .headers_states
            .get_mut(&id)
            .unwrap()
            .list_mut()
            .clear();
        assert!(cached(&vm).is_none());
        assert!(pair(&mut vm.inner, id, 0).is_none());
    }
}
