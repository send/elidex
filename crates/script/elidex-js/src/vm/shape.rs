//! Hidden Classes (Shape/Transition) for O(1) property lookup.
//!
//! A [`Shape`] describes the "type" of an object: which property names exist,
//! in what order, with what attributes, and at which slot index each value is
//! stored.  Objects that were created by the same constructor and had the same
//! sequence of property additions share the same Shape, enabling inline caches
//! to skip property lookup entirely.
//!
//! ## Design
//!
//! - **`ordered_entries`** is the single source of truth for property names,
//!   insertion order, and attributes.  `ordered_entries[i]` corresponds to
//!   `Object.slots[i]`.
//! - **`property_map`** provides O(1) key→slot-index lookup for random access.
//! - **`transitions`** caches child Shapes so that the same property addition
//!   or attribute reconfiguration reuses an existing Shape.
//!
//! Two kinds of transitions exist:
//! - [`TransitionKey::Add`]: a new property is added (slot count grows by 1).
//! - [`TransitionKey::Reconfigure`]: an existing property's attributes change
//!   (slot count stays the same).  This covers `Object.defineProperty` attribute
//!   changes and data↔accessor conversions. Both transitions count towards
//!   the receiver’s limit before conversion to dictionary storage.

use std::collections::HashMap;

use super::value::PropertyKey;

/// Index into `VmInner.shapes`.
pub type ShapeId = u32;

/// The root (empty) shape.  Always `shapes[0]`.
pub const ROOT_SHAPE: ShapeId = 0;

// The shapes of a function object made from script source and of its
// prototype object.  `VmInner::install_function_shapes` makes them first, in
// this order, so their ids are fixed; 1 is `length` alone.
/// `length`, `name`: an arrow function.
pub const CLOSURE_SHAPE: ShapeId = 2;
/// `length`, `name`, writable `prototype`.
pub const CLOSURE_WITH_PROTOTYPE_SHAPE: ShapeId = 3;
/// `length`, `name`, non-writable `prototype`: a class constructor.
pub const CLASS_SHAPE: ShapeId = 4;
/// `constructor`: a prototype object with a backlink.
pub const PROTOTYPE_OBJECT_SHAPE: ShapeId = 5;

impl super::VmInner {
    /// Make the function shapes.  Call before any other shape is made.
    pub(super) fn install_function_shapes(&mut self) {
        let length = PropertyKey::String(self.well_known.length);
        let name = PropertyKey::String(self.well_known.name);
        let prototype = PropertyKey::String(self.well_known.prototype);
        let constructor = PropertyKey::String(self.well_known.constructor);
        // ECMA-262 §10.2.9 step 7, §10.2.10 step 2.
        let read_only = PropertyAttrs::READONLY_CONFIGURABLE;

        let length_only = self.shape_add_transition(ROOT_SHAPE, length, read_only);
        let closure = self.shape_add_transition(length_only, name, read_only);
        // §10.2.5 MakeConstructor; §15.7.14 passes `writablePrototype` false.
        let with_prototype =
            self.shape_add_transition(closure, prototype, PropertyAttrs::WRITABLE_HIDDEN);
        let class = self.shape_add_transition(closure, prototype, PropertyAttrs::BUILTIN);
        let prototype_object =
            self.shape_add_transition(ROOT_SHAPE, constructor, PropertyAttrs::METHOD);
        // A wrong id would corrupt every function silently.
        assert_eq!(
            (closure, with_prototype, class, prototype_object),
            (
                CLOSURE_SHAPE,
                CLOSURE_WITH_PROTOTYPE_SHAPE,
                CLASS_SHAPE,
                PROTOTYPE_OBJECT_SHAPE
            )
        );
    }
}

/// Bound the number of full property maps retained per distinct chain.
pub(super) const TRANSITION_LIMIT: u16 = 128;

/// Property attributes tracked per slot in the Shape.
///
/// These mirror the ES2020 property descriptor flags plus `is_accessor` to
/// distinguish data properties from accessor properties at the shape level
/// (needed for correct transition keying).
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct PropertyAttrs {
    pub writable: bool,
    pub enumerable: bool,
    pub configurable: bool,
    pub is_accessor: bool,
}

impl PropertyAttrs {
    /// Default attributes for a user-created data property (`{W, E, C}`).
    pub const DATA: Self = Self {
        writable: true,
        enumerable: true,
        configurable: true,
        is_accessor: false,
    };

    /// Attributes of a global `var` or function binding (`{W, E, ¬C}`,
    /// ECMA-262 §9.1.1.4.16 and §9.1.1.4.17).
    pub const GLOBAL_BINDING: Self = Self {
        writable: true,
        enumerable: true,
        configurable: false,
        is_accessor: false,
    };

    /// Attributes for a built-in property (`{¬W, ¬E, ¬C}`).
    pub const BUILTIN: Self = Self {
        writable: false,
        enumerable: false,
        configurable: false,
        is_accessor: false,
    };

    /// Attributes of a function's `length` and `name` (`{¬W, ¬E, C}`).
    pub const READONLY_CONFIGURABLE: Self = Self {
        writable: false,
        enumerable: false,
        configurable: true,
        is_accessor: false,
    };

    /// Attributes for a built-in method (`{W, ¬E, C}`).
    pub const METHOD: Self = Self {
        writable: true,
        enumerable: false,
        configurable: true,
        is_accessor: false,
    };

    /// Attributes for a writable, non-enumerable, non-configurable data property
    /// (e.g., RegExp `lastIndex`, Function `.prototype`).
    pub const WRITABLE_HIDDEN: Self = Self {
        writable: true,
        enumerable: false,
        configurable: false,
        is_accessor: false,
    };

    /// WebIDL `[Reflect]` default attribute triple for read-only DOM
    /// properties: `{¬W, E, C}`.  Used by event-object property
    /// installation (`type`, `bubbles`, payload-specific keys, etc.)
    /// where the WebIDL spec requires non-writable, enumerable, and
    /// configurable.  Matches boa's `Attribute::READONLY` with the
    /// CONFIGURABLE flag set.
    pub const WEBIDL_RO: Self = Self {
        writable: false,
        enumerable: true,
        configurable: true,
        is_accessor: false,
    };

    /// Read-only, enumerable, **non-configurable** data property (`{¬W, E, ¬C}`).
    /// For value-object attributes stored as own data props rather than
    /// prototype accessors because the value is a child JS object whose
    /// reachability + identity must be carried by the property itself
    /// (`ImageData` `data`/`width`/`height`): non-configurable so `delete` /
    /// redefine cannot corrupt the instance's invariant the way `WEBIDL_RO`
    /// (configurable) would.  Also the attributes of a `[LegacyUnforgeable]`
    /// operation (Web IDL §3.7.7).
    pub const WEBIDL_RO_PERMANENT: Self = Self {
        writable: false,
        enumerable: true,
        configurable: false,
        is_accessor: false,
    };

    /// `WEBIDL_RO` for accessor (getter/setter) properties.
    ///
    /// `writable` is meaningless on accessor properties (§6.1.7.1
    /// Attributes of an Accessor Property) — the RW-ness of an
    /// accessor is determined by whether a setter is present — so
    /// the same constant is reused for WebIDL read/write accessors.
    /// Only the `is_accessor` / `enumerable` / `configurable` bits
    /// are load-bearing here.
    pub const WEBIDL_RO_ACCESSOR: Self = Self {
        writable: false,
        enumerable: true,
        configurable: true,
        is_accessor: true,
    };

    /// Accessor of a `[LegacyUnforgeable]` attribute (Web IDL §3.7.6): enumerable
    /// and **non-configurable**. The operations use [`Self::WEBIDL_RO_PERMANENT`].
    pub const WEBIDL_UNFORGEABLE_ACCESSOR: Self = Self {
        writable: false,
        enumerable: true,
        configurable: false,
        is_accessor: true,
    };

    /// ES-spec built-in accessor (non-WebIDL) — matches
    /// `%TypedArray%.prototype.buffer` / `.byteOffset` / `.byteLength`
    /// / `.length`, `DataView.prototype` accessors, `@@toStringTag`,
    /// and `@@species`.  All specify `{ Enumerable: false,
    /// Configurable: true }` (e.g. §23.2.3.1 / §23.2.3.32 /
    /// §23.2.2.4 / §25.3.4.1-3) — distinct from the enumerable
    /// WebIDL interface-member accessor default.
    pub const ES_BUILTIN_ACCESSOR: Self = Self {
        writable: false,
        enumerable: false,
        configurable: true,
        is_accessor: true,
    };
}

/// Key for the transition table.
///
/// - `Add`: the property does not yet exist on the current Shape.
/// - `Reconfigure`: the property already exists but its attributes are changing.
#[derive(Hash, Eq, PartialEq, Debug)]
pub enum TransitionKey {
    Add(PropertyKey, PropertyAttrs),
    Reconfigure(PropertyKey, PropertyAttrs),
}

/// A Shape (hidden class) describes the property layout of a set of objects.
///
/// All fields are `pub(crate)` — only VM internals access them directly.
pub struct Shape {
    pub(crate) has_index: bool,
    /// Cached child-shape transitions.
    pub(crate) transitions: HashMap<TransitionKey, ShapeId>,
    /// O(1) key → slot index lookup.
    pub(crate) property_map: HashMap<PropertyKey, u16>,
    /// Insertion-ordered (key, attrs) pairs.  `ordered_entries[i]` corresponds
    /// to `Object.slots[i]`.  Attrs here are the single source of truth.
    pub(crate) ordered_entries: Vec<(PropertyKey, PropertyAttrs)>,
}

impl Shape {
    /// Create the root (empty) shape.
    pub fn root() -> Self {
        Self {
            has_index: false,
            transitions: HashMap::new(),
            property_map: HashMap::new(),
            ordered_entries: Vec::new(),
        }
    }

    /// Number of properties described by this shape.
    #[inline]
    pub fn property_count(&self) -> usize {
        self.ordered_entries.len()
    }

    /// Look up a property's slot index and attributes.
    #[inline]
    pub fn lookup(&self, key: PropertyKey) -> Option<(u16, PropertyAttrs)> {
        self.property_map.get(&key).map(|&idx| {
            let (_, attrs) = self.ordered_entries[idx as usize];
            (idx, attrs)
        })
    }

    /// Check whether a property exists in this shape.
    #[inline]
    pub fn has(&self, key: PropertyKey) -> bool {
        self.property_map.contains_key(&key)
    }
}
