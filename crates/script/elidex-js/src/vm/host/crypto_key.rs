//! `CryptoKey` interface (WebCrypto §13) — VM thin binding to the
//! per-key state held in `VmInner::crypto_key_states`.
//!
//! ## Layering
//!
//! Per CLAUDE.md "Layering mandate", this file contains only the
//! engine-bound responsibilities: prototype install, brand check, and
//! marshalling the engine-independent
//! [`elidex_api_crypto::CryptoKeyData`] into the four readonly
//! accessors.  All algorithm + key validation lives in
//! `elidex-api-crypto`.
//!
//! ## State + GC
//!
//! The per-key `CryptoKeyData` (algorithm / extractable / usages / secret
//! material) lives in `VmInner::crypto_key_states` keyed by the wrapper's
//! `ObjectId`.  The `algorithm` / `usages` accessors return the **cached**
//! ECMAScript object (WebCrypto §13.4 — `[[algorithm_cached]]` /
//! `[[usages_cached]]` internal slots, §13.3), built once on first read
//! and stored in [`VmInner::crypto_key_js_cache`]; `key.algorithm ===
//! key.algorithm` and `key.usages === key.usages` are therefore `true`.
//! Because those cached objects outlive the native call that built them
//! (GC runs between calls), [`ObjectKind::CryptoKey`] is **not**
//! payload-free for trace: its `vm/gc/trace.rs` arm marks the two cached
//! `ObjectId`s, and the sweep tail prunes the cache alongside
//! `crypto_key_states`.  Both end with the document
//! (`Vm::release_document_state`).

#![cfg(feature = "engine")]

use elidex_api_crypto::key::{CryptoKeyData, KeyAlgorithm};

use super::super::shape;
use super::super::value::{
    ElementKind, JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey,
    PropertyStorage, PropertyValue, VmError,
};
use super::super::{NativeFn, VmInner};
use super::array_buffer::create_typed_array_from_bytes;
use super::dom_exception::released_row_error;

/// Per-`CryptoKey` cache of the ECMAScript objects returned by the
/// `algorithm` / `usages` accessors — the `[[algorithm_cached]]` /
/// `[[usages_cached]]` internal slots (WebCrypto §13.3 / §13.4).
///
/// §13.4 requires both getters to return the **cached** object (not a
/// fresh build per read), so each is built lazily on first access and the
/// resulting `ObjectId` is stored here; later reads return the same id.
/// Web IDL declares neither member `[SameObject]`, but the prose mandates
/// the caching independently of that attribute (so `key.algorithm ===
/// key.algorithm` MUST hold).
///
/// Keyed in `VmInner::crypto_key_js_cache` by the `CryptoKey` wrapper's
/// own `ObjectId` (the same key as `crypto_key_states`).  GC contract:
/// the `ObjectKind::CryptoKey` trace arm marks the two cached `ObjectId`s
/// (they persist across native calls, when GC may run), and the sweep
/// tail prunes the entry with the key.
#[derive(Default)]
pub(crate) struct CryptoKeyJsCache {
    pub(crate) algorithm: Option<ObjectId>,
    pub(crate) usages: Option<ObjectId>,
}

impl VmInner {
    /// Allocate `CryptoKey.prototype` chained to `Object.prototype`,
    /// install the `type` / `extractable` / `algorithm` / `usages`
    /// readonly accessors, and expose the `CryptoKey` illegal-constructor
    /// stub on `globalThis`.
    ///
    /// # Panics
    ///
    /// Panics if `object_prototype` is `None` — call-order invariant
    /// from `register_globals()` violated.
    pub(in crate::vm) fn register_crypto_key_global(&mut self) {
        let object_proto = self
            .object_prototype
            .expect("register_crypto_key_global called before register_prototypes");

        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(object_proto),
            extensible: true,
        });

        // Four readonly accessors (WebCrypto §13 `CryptoKey`):
        // `readonly attribute KeyType type` / `boolean extractable` /
        // `object algorithm` / `object usages`.  `algorithm` / `usages`
        // return the cached object (§13.4) via `crypto_key_js_cache`.
        let accessors: [(_, NativeFn); 4] = [
            (
                self.well_known.event_type,
                native_crypto_key_get_type as NativeFn,
            ),
            (
                self.well_known.extractable,
                native_crypto_key_get_extractable,
            ),
            (self.well_known.algorithm, native_crypto_key_get_algorithm),
            (self.well_known.usages, native_crypto_key_get_usages),
        ];
        for (name_sid, getter) in accessors {
            self.install_accessor_pair(
                proto_id,
                name_sid,
                getter,
                None,
                shape::PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }

        self.crypto_key_prototype = Some(proto_id);

        // `CryptoKey` declares no constructor operation — registered as
        // an illegal constructor so call/construct both throw at the
        // gate (keys are produced only by `SubtleCrypto` operations).
        let ctor = self.create_illegal_constructor_function(
            "CryptoKey",
            super::super::value::native_illegal_constructor_unreachable,
        );
        let proto_key = PropertyKey::String(self.well_known.prototype);
        self.define_shaped_property(
            ctor,
            proto_key,
            PropertyValue::Data(JsValue::Object(proto_id)),
            shape::PropertyAttrs::BUILTIN,
        );
        let ctor_key = PropertyKey::String(self.well_known.constructor);
        self.define_shaped_property(
            proto_id,
            ctor_key,
            PropertyValue::Data(JsValue::Object(ctor)),
            shape::PropertyAttrs::METHOD,
        );
        let name_sid = self.well_known.crypto_key_global;
        self.define_global_property(
            name_sid,
            PropertyValue::Data(JsValue::Object(ctor)),
            shape::PropertyAttrs::METHOD,
        );
    }

    /// Allocate a `CryptoKey` wrapper backed by `data`, inserting the
    /// per-key state into `crypto_key_states`.  Used by
    /// `SubtleCrypto.{generateKey,importKey}`.
    ///
    /// # Panics
    ///
    /// Panics if `crypto_key_prototype` is `None` (registration order
    /// invariant).
    ///
    /// The key material is charged to the GC (VM-defined).
    pub(in crate::vm) fn alloc_crypto_key(&mut self, data: CryptoKeyData) -> ObjectId {
        let proto = self
            .crypto_key_prototype
            .expect("alloc_crypto_key before register_crypto_key_global");
        let id = self.alloc_object(Object {
            kind: ObjectKind::CryptoKey,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(proto),
            extensible: false,
        });
        self.gc_bytes_since_last = self
            .gc_bytes_since_last
            .saturating_add(data.retained_bytes());
        self.crypto_key_states.insert(id, data);
        id
    }
}

// ---------------------------------------------------------------------------
// Brand check
// ---------------------------------------------------------------------------

/// `value` if it is a `CryptoKey` that still has its key, so that
/// `crypto_key_states[&id]` cannot panic; `None` if it is no `CryptoKey`.
///
/// # Errors
///
/// The key is gone: the document has ended ([`released_row_error`]).
pub(super) fn crypto_key_of(
    ctx: &NativeContext<'_>,
    value: JsValue,
) -> Result<Option<ObjectId>, VmError> {
    let JsValue::Object(id) = value else {
        return Ok(None);
    };
    if !matches!(ctx.vm.get_object(id).kind, ObjectKind::CryptoKey) {
        return Ok(None);
    }
    if ctx.vm.crypto_key_states.contains_key(&id) {
        Ok(Some(id))
    } else {
        Err(released_row_error(ctx.vm, "CryptoKey"))
    }
}

/// [`crypto_key_of`] for the receiver of an accessor.
pub(super) fn require_crypto_key_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    accessor: &'static str,
) -> Result<ObjectId, VmError> {
    crypto_key_of(ctx, this)?.ok_or_else(|| {
        VmError::type_error(format!(
            "Failed to read the '{accessor}' property from 'CryptoKey': Illegal invocation"
        ))
    })
}

// ---------------------------------------------------------------------------
// Accessors (WebCrypto §13)
// ---------------------------------------------------------------------------

fn native_crypto_key_get_type(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_crypto_key_this(ctx, this, "type")?;
    let type_str = ctx.vm.crypto_key_states[&id].key_type.as_str();
    let sid = ctx.intern(type_str);
    Ok(JsValue::String(sid))
}

fn native_crypto_key_get_extractable(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_crypto_key_this(ctx, this, "extractable")?;
    Ok(JsValue::Boolean(ctx.vm.crypto_key_states[&id].extractable))
}

fn native_crypto_key_get_algorithm(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_crypto_key_this(ctx, this, "algorithm")?;
    // §13.4: return the cached `[[algorithm_cached]]` object; build it
    // once on first read.
    if let Some(cached) = ctx
        .vm
        .crypto_key_js_cache
        .get(&id)
        .and_then(|c| c.algorithm)
    {
        return Ok(JsValue::Object(cached));
    }
    // `KeyAlgorithm` is no longer `Copy` (the RSA variant owns the
    // public-exponent octets), so clone the side-store descriptor before the
    // re-borrow that builds the JS object.
    let algorithm = ctx.vm.crypto_key_states[&id].algorithm.clone();
    let obj = build_algorithm_object(ctx, algorithm);
    ctx.vm.crypto_key_js_cache.entry(id).or_default().algorithm = Some(obj);
    Ok(JsValue::Object(obj))
}

fn native_crypto_key_get_usages(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_crypto_key_this(ctx, this, "usages")?;
    // §13.4: return the cached `[[usages_cached]]` array; build it once on
    // first read.
    if let Some(cached) = ctx.vm.crypto_key_js_cache.get(&id).and_then(|c| c.usages) {
        return Ok(JsValue::Object(cached));
    }
    let usages = ctx.vm.crypto_key_states[&id].usages.clone();
    let elements = usages
        .iter()
        .map(|u| JsValue::String(ctx.intern(u.as_str())))
        .collect::<Vec<_>>();
    let arr = ctx.vm.create_array_object(elements);
    ctx.vm.crypto_key_js_cache.entry(id).or_default().usages = Some(arr);
    Ok(JsValue::Object(arr))
}

/// Build the JS algorithm dictionary for the `algorithm` accessor —
/// called once per key on the first read (the result is then cached in
/// `crypto_key_js_cache`, §13.4).  For HMAC:
/// `{ name: "HMAC", hash: { name: "SHA-256" }, length: N }`
/// (WebCrypto §31 `HmacKeyAlgorithm`); for AES:
/// `{ name: "AES-GCM", length: N }` (WebCrypto `AesKeyAlgorithm`, no
/// `hash` member); for HKDF / PBKDF2: `{ name: "HKDF" }` / `{ name:
/// "PBKDF2" }` (WebCrypto §33.4.2 / §34.4.2 — a name-only `KeyAlgorithm`,
/// no `hash` / `length`; the derive params live on the `deriveBits` call).
///
/// The intermediate `hash_obj` / `obj` are not separately rooted across
/// the inner `alloc_object` calls: GC is disabled for the whole duration
/// of a `NativeFunction` call (see `natives_array_hof.rs`), so
/// `alloc_object` here never triggers a collection.
#[allow(clippy::too_many_lines)] // flat exhaustive match: one `[[algorithm]]` object-shape per KeyAlgorithm family — splitting scatters the per-family marshalling
fn build_algorithm_object(ctx: &mut NativeContext<'_>, algorithm: KeyAlgorithm) -> ObjectId {
    let object_proto = ctx.vm.object_prototype;
    match algorithm {
        KeyAlgorithm::Hmac { hash, length } => {
            // Nested hash dictionary `{ name: "SHA-256" }`.
            let hash_obj = ctx.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: object_proto,
                extensible: true,
            });
            let name_key = PropertyKey::String(ctx.vm.well_known.name);
            let hash_name = ctx.intern(hash.canonical_name());
            ctx.vm.define_shaped_property(
                hash_obj,
                name_key,
                PropertyValue::Data(JsValue::String(hash_name)),
                shape::PropertyAttrs::DATA,
            );

            let obj = ctx.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: object_proto,
                extensible: true,
            });
            let hmac_name = ctx.intern("HMAC");
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.name),
                PropertyValue::Data(JsValue::String(hmac_name)),
                shape::PropertyAttrs::DATA,
            );
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.hash_attr),
                PropertyValue::Data(JsValue::Object(hash_obj)),
                shape::PropertyAttrs::DATA,
            );
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.length),
                PropertyValue::Data(JsValue::Number(f64::from(length))),
                shape::PropertyAttrs::DATA,
            );
            obj
        }
        // AES: `{ name: "AES-GCM", length: N }` (no `hash` member)
        // (WebCrypto §27.4 `AesKeyAlgorithm`, reused by AES-CBC / AES-GCM).
        KeyAlgorithm::Aes { variant, length } => {
            let obj = ctx.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: object_proto,
                extensible: true,
            });
            let name_sid = ctx.intern(variant.canonical_name());
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.name),
                PropertyValue::Data(JsValue::String(name_sid)),
                shape::PropertyAttrs::DATA,
            );
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.length),
                PropertyValue::Data(JsValue::Number(f64::from(length))),
                shape::PropertyAttrs::DATA,
            );
            obj
        }
        // HKDF / PBKDF2: a name-only `{ name: "HKDF" }` / `{ name: "PBKDF2" }`
        // (WebCrypto §33.4.2 / §34.4.2 set only the `name` attribute).
        KeyAlgorithm::Hkdf | KeyAlgorithm::Pbkdf2 => {
            let obj = ctx.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: object_proto,
                extensible: true,
            });
            let name = match algorithm {
                KeyAlgorithm::Hkdf => "HKDF",
                KeyAlgorithm::Pbkdf2 => "PBKDF2",
                _ => unreachable!("matched HKDF / PBKDF2 arm"),
            };
            let name_sid = ctx.intern(name);
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.name),
                PropertyValue::Data(JsValue::String(name_sid)),
                shape::PropertyAttrs::DATA,
            );
            obj
        }
        // ECDSA / ECDH: `{ name: "ECDSA" | "ECDH", namedCurve: "P-256"… }`
        // (WebCrypto §23.5 `EcKeyAlgorithm`, reused by ECDH §24).  Web IDL §2.7
        // orders members inherited-first: `name` (KeyAlgorithm) then
        // `namedCurve` (EcKeyAlgorithm) — here that coincides with lexicographic
        // (`name` < `namedCurve`), but see the RSA arm for where the two differ.
        KeyAlgorithm::Ecdsa { curve } | KeyAlgorithm::Ecdh { curve } => {
            let obj = ctx.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: object_proto,
                extensible: true,
            });
            let name = match algorithm {
                KeyAlgorithm::Ecdsa { .. } => "ECDSA",
                KeyAlgorithm::Ecdh { .. } => "ECDH",
                _ => unreachable!("matched ECDSA / ECDH arm"),
            };
            let name_sid = ctx.intern(name);
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.name),
                PropertyValue::Data(JsValue::String(name_sid)),
                shape::PropertyAttrs::DATA,
            );
            let curve_sid = ctx.intern(curve.as_str());
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.named_curve),
                PropertyValue::Data(JsValue::String(curve_sid)),
                shape::PropertyAttrs::DATA,
            );
            obj
        }
        // Web IDL §3.2.17 emits dictionary members from base to derived, so
        // the RSA object has name, modulusLength, publicExponent, then hash.
        // Build the exponent byte array when constructing the cached algorithm
        // object. Later reads of key.algorithm return that object (Web Crypto §13.4).
        KeyAlgorithm::Rsa {
            variant,
            modulus_length,
            public_exponent,
            hash,
        } => {
            // Nested hash dictionary `{ name: "SHA-256" }`.
            let hash_obj = ctx.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: object_proto,
                extensible: true,
            });
            let hash_name = ctx.intern(hash.canonical_name());
            ctx.vm.define_shaped_property(
                hash_obj,
                PropertyKey::String(ctx.vm.well_known.name),
                PropertyValue::Data(JsValue::String(hash_name)),
                shape::PropertyAttrs::DATA,
            );

            let obj = ctx.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: object_proto,
                extensible: true,
            });
            // name (KeyAlgorithm)
            let name_sid = ctx.intern(variant.canonical_name());
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.name),
                PropertyValue::Data(JsValue::String(name_sid)),
                shape::PropertyAttrs::DATA,
            );
            // modulusLength (RsaKeyAlgorithm)
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.modulus_length),
                PropertyValue::Data(JsValue::Number(f64::from(modulus_length))),
                shape::PropertyAttrs::DATA,
            );
            // publicExponent (RsaKeyAlgorithm) — a fresh Uint8Array over the
            // stored octets.  The octets are a whole number of u8 elements and
            // far below 4 GiB, so the typed-array build is infallible here.
            let exp_array =
                create_typed_array_from_bytes(ctx.vm, public_exponent, ElementKind::Uint8)
                    .expect("publicExponent octets are a valid Uint8Array");
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.public_exponent),
                PropertyValue::Data(JsValue::Object(exp_array)),
                shape::PropertyAttrs::DATA,
            );
            // hash (RsaHashedKeyAlgorithm, most-derived → last)
            ctx.vm.define_shaped_property(
                obj,
                PropertyKey::String(ctx.vm.well_known.hash_attr),
                PropertyValue::Data(JsValue::Object(hash_obj)),
                shape::PropertyAttrs::DATA,
            );
            obj
        }
    }
}
