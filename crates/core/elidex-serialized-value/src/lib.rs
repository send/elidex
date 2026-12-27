//! A record for a structured clone to serialize a value into and deserialize it
//! from (HTML §2.7.4 `StructuredSerializeInternal`, §2.7.7
//! `StructuredDeserialize`). The crate knows no JavaScript engine.
//!
//! A record is a root [`Value`] and a flat table of [`Node`]s that name each other
//! by [`NodeId`], so no operation on a record recurses with its depth.
//!
//! # Two forms
//!
//! [`SerializedValue`] with its default parameter holds its own strings and is
//! self-contained. `SerializedValue<H>`, for a [`StringHandle`] `H`, names strings
//! and BigInts in pools of its owner, so it cannot stand where a self-contained
//! record is asked for:
//!
//! ```
//! use elidex_serialized_value::{SerializedValue, StringHandle};
//! #[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
//! struct Handle(u32);
//! impl StringHandle for Handle {
//!     type BigInt = u32;
//! }
//! fn store(_: SerializedValue) {}
//! fn give(record: SerializedValue) {
//!     store(record);
//! }
//! ```
//!
//! ```compile_fail,E0308
//! use elidex_serialized_value::{SerializedValue, StringHandle};
//! #[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
//! struct Handle(u32);
//! impl StringHandle for Handle {
//!     type BigInt = u32;
//! }
//! fn store(_: SerializedValue) {}
//! fn give(record: SerializedValue<Handle>) {
//!     store(record);
//! }
//! ```
//!
//! Only the self-contained form has bytes:
//!
//! ```
//! use elidex_serialized_value::{SerializedValue, StringHandle};
//! #[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
//! struct Handle(u32);
//! impl StringHandle for Handle {
//!     type BigInt = u32;
//! }
//! fn keep(record: SerializedValue) -> Vec<u8> {
//!     record.encode()
//! }
//! ```
//!
//! ```compile_fail,E0599
//! use elidex_serialized_value::{SerializedValue, StringHandle};
//! #[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
//! struct Handle(u32);
//! impl StringHandle for Handle {
//!     type BigInt = u32;
//! }
//! fn keep(record: SerializedValue<Handle>) -> Vec<u8> {
//!     record.encode()
//! }
//! ```
//!
//! Nor can a single BigInt that is a handle: a self-contained value holds the number.
//!
//! ```
//! use elidex_serialized_value::{BigInt, StrId, Value};
//! fn give(n: BigInt) -> Value<StrId> {
//!     Value::BigInt(Box::new(n))
//! }
//! ```
//!
//! ```compile_fail,E0308
//! use elidex_serialized_value::{StrId, Value};
//! fn give(handle: u32) -> Value<StrId> {
//!     Value::BigInt(handle)
//! }
//! ```
//!
//! A [`Builder`] makes the handle form only:
//!
//! ```
//! use elidex_serialized_value::{Builder, StringHandle};
//! #[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
//! struct Handle(u32);
//! impl StringHandle for Handle {
//!     type BigInt = u32;
//! }
//! let builder = Builder::<Handle>::new();
//! ```
//!
//! ```compile_fail,E0277
//! use elidex_serialized_value::{Builder, StrId};
//! let builder = Builder::<StrId>::new();
//! ```

mod build;
mod bytes;
mod check;
mod convert;
mod inject;
mod value;

pub use build::{BuildError, Builder, OpenRun, Reserved};
pub use bytes::DecodeError;
pub use check::Invalid;
pub use inject::{InjectError, Injected};
pub use value::{
    BigInt, Elem, ElementKind, ErrorName, Field, Node, NodeId, Num, Prop, Run, SerializedValue,
    StrId, StringForm, StringHandle, Value, ViewKind,
};

#[cfg(test)]
mod tests;
