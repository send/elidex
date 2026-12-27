//! Inline caches for property access and call-site optimization (VM-defined).
//!
//! Each [`PropertyIC`] caches where a property lookup ended, keyed on the
//! layout of the receiver's storage ([`LayoutId`]).  When the layout matches
//! (IC hit), the VM reads or writes that position directly, with no hash
//! lookup.  The value is never cached.
//!
//! [`CallIC`] caches the resolved function metadata for a call site so that
//! repeated calls to the same callee skip the callee-resolution step.
//!
//! All ICs are **self-invalidating**: a layout guard mismatch falls through to
//! the slow path which re-resolves and overwrites the IC slot.

use std::sync::Arc;

use super::frame::ThisEnvId;
use super::shape::ShapeId;
use super::value::{FuncId, ObjectId, ThisMode, UpvalueId};

/// Names the positions of the keys in a property storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutId {
    /// The shape, which objects share.
    Shape(ShapeId),
    /// One dictionary as its keys are placed now. The numbers come from one
    /// counter of the VM, start at 1 and are never used again.
    Dictionary(u64),
    /// The declarative record of the global environment, whose positions never
    /// change. No property storage has this layout.
    Declarative,
}

/// Inline cache for a property access site (GetProp / SetProp) or a place
/// that names a global (GetGlobal / SetGlobal / ResolveGlobal / SetGlobalRef /
/// LegacySetGlobalRef / IncGlobal / DecGlobal).
#[derive(Clone, Debug)]
pub(crate) struct PropertyIC {
    /// Layout of the receiver at the time this IC was populated.
    pub receiver_layout: LayoutId,
    /// Position of the property in the storage of its holder, or of the binding
    /// in the declarative record.
    pub slot: u16,
    /// Whether the property was found on the receiver itself or on a prototype.
    pub holder: ICHolder,
}

/// Where the cached property was found.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ICHolder {
    /// Own property of the receiver.
    Own,
    /// Property found on the immediate prototype.
    ///
    /// Guards: (1) receiver layout hasn't added a shadowing property,
    /// (2) `receiver.prototype == Some(proto_id)` (prototype pointer unchanged),
    /// (3) prototype's layout matches `proto_layout`.
    ///
    /// Covers the 95%+ case of `obj.method()` calls where the method lives on
    /// the immediate prototype.  Deeper chains fall through to the slow path.
    Proto {
        proto_layout: LayoutId,
        proto_id: ObjectId,
    },
}

/// Inline cache for a call site (Call / CallMethod).
///
/// Caches all resolved function metadata so that IC-hit calls skip the
/// object-table lookup entirely.
#[derive(Clone, Debug)]
pub(crate) struct CallIC {
    pub callee: ObjectId,
    pub func_id: FuncId,
    pub this_mode: ThisMode,
    pub upvalue_ids: Arc<[UpvalueId]>,
    pub this_env: Option<ThisEnvId>,
}
