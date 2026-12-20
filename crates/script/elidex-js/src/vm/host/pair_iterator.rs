//! Web IDL §3.7.9 pair iterables. Only the position persists between reads.
use super::super::shape::{PropertyAttrs, ROOT_SHAPE};
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, VmError,
};
use super::super::{NativeFn, VmInner};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Headers,
    Params,
    Form,
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Keys,
    Values,
    Entries,
}

#[derive(Clone, Copy)]
pub struct Cursor {
    pub(in crate::vm) target: ObjectId,
    index: usize,
    source: Source,
    kind: Kind,
}

impl Source {
    fn pair(self, vm: &mut VmInner, id: ObjectId, index: usize) -> Option<(JsValue, JsValue)> {
        match self {
            Self::Headers => super::headers::pair(vm, id, index),
            Self::Params => super::url_search_params::pair(vm, id, index),
            Self::Form => super::form_data::pair(vm, id, index),
        }
    }

    pub(super) fn iterator(
        self,
        ctx: &mut NativeContext<'_>,
        target: ObjectId,
        kind: Kind,
    ) -> JsValue {
        let prototype = match self {
            Self::Headers => ctx.vm.headers_iterator_prototype,
            Self::Params => ctx.vm.params_iterator_prototype,
            Self::Form => ctx.vm.form_iterator_prototype,
        };
        JsValue::Object(ctx.alloc_object(Object {
            kind: ObjectKind::PairIterator(Cursor {
                target,
                index: 0,
                source: self,
                kind,
            }),
            storage: PropertyStorage::shaped(ROOT_SHAPE),
            prototype,
            extensible: true,
        }))
    }

    // §3.7.9 forEach refreshes the list after calling user code.
    pub(super) fn for_each(
        self,
        ctx: &mut NativeContext<'_>,
        id: ObjectId,
        args: &[JsValue],
    ) -> Result<JsValue, VmError> {
        let callback = match args.first().copied() {
            Some(JsValue::Object(id)) if ctx.vm.get_object(id).kind.is_callable() => id,
            _ => return Err(VmError::type_error("forEach callback must be callable")),
        };
        let this_arg = args.get(1).copied().unwrap_or(JsValue::Undefined);
        let mut index = 0;
        while let Some((key, value)) = self.pair(ctx.vm, id, index) {
            ctx.call_function(callback, this_arg, &[value, key, JsValue::Object(id)])?;
            index += 1;
        }
        Ok(JsValue::Undefined)
    }

    // §3.7.9.2 steps 5–13. Done leaves the index intact. Later appends
    // can make that index readable again.
    fn next(self, ctx: &mut NativeContext<'_>, this: JsValue) -> Result<JsValue, VmError> {
        let invalid = || VmError::type_error("Incompatible pair iterator receiver");
        let JsValue::Object(id) = this else {
            return Err(invalid());
        };
        let ObjectKind::PairIterator(cursor) = ctx.get_object(id).kind else {
            return Err(invalid());
        };
        if cursor.source != self {
            return Err(invalid());
        }
        let Some((key, value)) = self.pair(ctx.vm, cursor.target, cursor.index) else {
            return Ok(JsValue::Object(
                ctx.vm.create_iter_result(JsValue::Undefined, true),
            ));
        };
        let ObjectKind::PairIterator(state) = &mut ctx.get_object_mut(id).kind else {
            unreachable!()
        };
        state.index += 1;
        let result = match cursor.kind {
            Kind::Keys => key,
            Kind::Values => value,
            Kind::Entries => JsValue::Object(ctx.vm.create_array_object(vec![key, value])),
        };
        let mut frame = ctx.vm.push_temp_root(result);
        Ok(JsValue::Object(frame.create_iter_result(result, false)))
    }
}

impl VmInner {
    pub(in crate::vm) fn register_pair_iterators(&mut self) {
        self.headers_iterator_prototype =
            Some(self.pair_prototype("Headers Iterator", |ctx, this, _| {
                Source::Headers.next(ctx, this)
            }));
        self.params_iterator_prototype = Some(
            self.pair_prototype("URLSearchParams Iterator", |ctx, this, _| {
                Source::Params.next(ctx, this)
            }),
        );
        self.form_iterator_prototype =
            Some(self.pair_prototype("FormData Iterator", |ctx, this, _| {
                Source::Form.next(ctx, this)
            }));
    }

    fn pair_prototype(&mut self, tag: &str, next: NativeFn) -> ObjectId {
        let proto = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(ROOT_SHAPE),
            prototype: self.iterator_prototype,
            extensible: true,
        });
        let tag = self.strings.intern(tag);
        let attrs = PropertyAttrs {
            writable: false,
            ..PropertyAttrs::METHOD
        };
        self.define_shaped_property(
            proto,
            PropertyKey::Symbol(self.well_known_symbols.to_string_tag),
            PropertyValue::Data(JsValue::String(tag)),
            attrs,
        );
        let method =
            self.install_native_method(proto, self.well_known.next, next, PropertyAttrs::DATA);
        self.define_shaped_property(
            method,
            PropertyKey::String(self.well_known.length),
            PropertyValue::Data(JsValue::Number(0.0)),
            attrs,
        );
        proto
    }
}
