//! A `CryptoKey` as the fields of a serialized record (WebCrypto §13.5
//! Serialization and deserialization steps), and back.
//!
//! Every name is the specification's word, never the number of an enum of ours, so
//! a stored key outlives a reordered enum. All of `[[handle]]` is
//! [`Field::Secret`], the public parts included; `[[algorithm]]` is not, being what
//! script reads.

use std::sync::Arc;

use elidex_serialized_value::{Field, Num, StringForm, Value};

use crate::algorithm::{AesVariant, NamedCurve, RsaVariant};
use crate::hash::HashAlgorithm;
use crate::key::{normalize_usages, CryptoKeyData, KeyAlgorithm, KeyMaterial, KeyType, KeyUsage};

const HMAC: &str = "HMAC";
const HKDF: &str = "HKDF";
const PBKDF2: &str = "PBKDF2";
const ECDSA: &str = "ECDSA";
const ECDH: &str = "ECDH";

/// The fields of `key`. `enter` gives the record's string for a text.
pub fn to_fields<S: StringForm>(
    key: &CryptoKeyData,
    mut enter: impl FnMut(&str) -> S,
) -> Vec<(S, Field<S>)> {
    let mut word = |text: &str| Field::Value(Value::String(enter(text)));
    let mut fields = vec![
        ("type", word(key.key_type.as_str())),
        ("extractable", Field::Value(Value::Boolean(key.extractable))),
    ];
    match &key.algorithm {
        KeyAlgorithm::Hmac { hash, length } => fields.extend([
            ("name", word(HMAC)),
            ("hash", word(hash.canonical_name())),
            ("length", number(*length)),
        ]),
        KeyAlgorithm::Aes { variant, length } => fields.extend([
            ("name", word(variant.canonical_name())),
            ("length", number(*length)),
        ]),
        KeyAlgorithm::Hkdf => fields.push(("name", word(HKDF))),
        KeyAlgorithm::Pbkdf2 => fields.push(("name", word(PBKDF2))),
        KeyAlgorithm::Ecdsa { curve } => {
            fields.extend([("name", word(ECDSA)), ("namedCurve", word(curve.as_str()))]);
        }
        KeyAlgorithm::Ecdh { curve } => {
            fields.extend([("name", word(ECDH)), ("namedCurve", word(curve.as_str()))]);
        }
        KeyAlgorithm::Rsa {
            variant,
            modulus_length,
            public_exponent,
            hash,
        } => fields.extend([
            ("name", word(variant.canonical_name())),
            ("modulusLength", number(*modulus_length)),
            (
                "publicExponent",
                Field::Bytes(Arc::from(public_exponent.as_slice())),
            ),
            ("hash", word(hash.canonical_name())),
        ]),
    }
    let usages: Vec<&str> = key.usages.iter().map(|usage| usage.as_str()).collect();
    fields.push(("usages", word(&usages.join(" "))));
    match &key.material {
        KeyMaterial::Raw(bytes) => fields.push(("raw", secret(bytes))),
        KeyMaterial::Ec {
            public_point,
            private_scalar,
        } => {
            fields.push(("publicPoint", secret(public_point)));
            fields.extend(private_scalar.iter().map(|s| ("privateScalar", secret(s))));
        }
        KeyMaterial::Rsa {
            public_spki_der,
            private_pkcs8_der,
        } => {
            fields.push(("spki", secret(public_spki_der)));
            fields.extend(private_pkcs8_der.iter().map(|der| ("pkcs8", secret(der))));
        }
    }
    fields
        .into_iter()
        .map(|(name, field)| (enter(name), field))
        .collect()
}

fn number<S: StringForm>(n: u32) -> Field<S> {
    Field::Value(Value::Number(Num::new(f64::from(n))))
}

fn secret<S: StringForm>(bytes: &[u8]) -> Field<S> {
    Field::Secret(bytes.into())
}

/// The key that `fields` hold; `text` gives the text of a string of the record.
/// `None` where a field is missing, extra, of another type or holds an unknown
/// word, where the usages are not in the order of `normalize_usages`, or where the
/// algorithm, `[[type]]` and material do not fit each other: the operations of this
/// crate rely on that fit. What the bytes of a point, a scalar or a DER structure
/// say is checked by the operation that uses the key.
pub fn from_fields<S: StringForm>(
    fields: &[(S, Field<S>)],
    text: impl Fn(&S) -> String,
) -> Option<CryptoKeyData> {
    let mut reader = Reader {
        fields,
        text,
        read: 0,
    };
    let word = reader.word("type")?;
    let key_type = [KeyType::Secret, KeyType::Public, KeyType::Private]
        .into_iter()
        .find(|t| t.as_str() == word)?;
    let extractable = reader.boolean("extractable")?;
    let algorithm = reader.algorithm()?;
    let usages = parse_usages(&reader.word("usages")?)?;
    let material = reader.material(&algorithm)?;
    let key = CryptoKeyData {
        key_type,
        extractable,
        algorithm,
        usages,
        material,
    };
    (reader.read == fields.len() && fits(&key)).then_some(key)
}

struct Reader<'a, S: StringForm, T> {
    fields: &'a [(S, Field<S>)],
    text: T,
    /// The number of fields read with the type asked for. A field that was not
    /// read, or has another type, leaves it short of the field count.
    read: usize,
}

impl<'a, S: StringForm, T: Fn(&S) -> String> Reader<'a, S, T> {
    fn find(&self, name: &str) -> Option<&'a Field<S>> {
        self.fields
            .iter()
            .find_map(|(n, field)| ((self.text)(n) == name).then_some(field))
    }

    fn read<R>(&mut self, name: &str, as_type: impl FnOnce(&Field<S>) -> Option<R>) -> Option<R> {
        let found = as_type(self.find(name)?)?;
        self.read += 1;
        Some(found)
    }

    fn word(&mut self, name: &str) -> Option<String> {
        let Field::Value(Value::String(word)) = self.find(name)? else {
            return None;
        };
        self.read += 1;
        Some((self.text)(word))
    }

    fn boolean(&mut self, name: &str) -> Option<bool> {
        self.read(name, |field| match field {
            Field::Value(Value::Boolean(b)) => Some(*b),
            _ => None,
        })
    }

    fn number(&mut self, name: &str) -> Option<u32> {
        self.read(name, |field| match field {
            Field::Value(Value::Number(n)) => as_u32(*n),
            _ => None,
        })
    }

    fn secret(&mut self, name: &str) -> Option<Vec<u8>> {
        self.read(name, |field| match field {
            Field::Secret(bytes) => Some(bytes.to_vec()),
            _ => None,
        })
    }

    fn hash(&mut self) -> Option<HashAlgorithm> {
        let word = self.word("hash")?;
        HashAlgorithm::from_canonical_ci(&word).filter(|hash| hash.canonical_name() == word)
    }

    fn curve(&mut self) -> Option<NamedCurve> {
        NamedCurve::from_name(&self.word("namedCurve")?)
    }

    fn algorithm(&mut self) -> Option<KeyAlgorithm> {
        let name = self.word("name")?;
        Some(match name.as_str() {
            HMAC => KeyAlgorithm::Hmac {
                hash: self.hash()?,
                length: self.number("length")?,
            },
            HKDF => KeyAlgorithm::Hkdf,
            PBKDF2 => KeyAlgorithm::Pbkdf2,
            ECDSA => KeyAlgorithm::Ecdsa {
                curve: self.curve()?,
            },
            ECDH => KeyAlgorithm::Ecdh {
                curve: self.curve()?,
            },
            _ => return self.aes(&name).or_else(|| self.rsa(&name)),
        })
    }

    fn aes(&mut self, name: &str) -> Option<KeyAlgorithm> {
        let variant = [
            AesVariant::Ctr,
            AesVariant::Cbc,
            AesVariant::Gcm,
            AesVariant::Kw,
        ]
        .into_iter()
        .find(|v| v.canonical_name() == name)?;
        Some(KeyAlgorithm::Aes {
            variant,
            length: self.number("length")?,
        })
    }

    fn rsa(&mut self, name: &str) -> Option<KeyAlgorithm> {
        let variant = [
            RsaVariant::RsassaPkcs1V15,
            RsaVariant::RsaPss,
            RsaVariant::RsaOaep,
        ]
        .into_iter()
        .find(|v| v.canonical_name() == name)?;
        Some(KeyAlgorithm::Rsa {
            variant,
            modulus_length: self.number("modulusLength")?,
            public_exponent: self.read("publicExponent", |field| match field {
                Field::Bytes(bytes) => Some(bytes.to_vec()),
                _ => None,
            })?,
            hash: self.hash()?,
        })
    }

    fn material(&mut self, algorithm: &KeyAlgorithm) -> Option<KeyMaterial> {
        Some(match algorithm {
            KeyAlgorithm::Hmac { .. }
            | KeyAlgorithm::Aes { .. }
            | KeyAlgorithm::Hkdf
            | KeyAlgorithm::Pbkdf2 => KeyMaterial::Raw(self.secret("raw")?),
            KeyAlgorithm::Ecdsa { .. } | KeyAlgorithm::Ecdh { .. } => KeyMaterial::Ec {
                public_point: self.secret("publicPoint")?,
                private_scalar: self.secret("privateScalar"),
            },
            KeyAlgorithm::Rsa { .. } => KeyMaterial::Rsa {
                public_spki_der: self.secret("spki")?,
                private_pkcs8_der: self.secret("pkcs8"),
            },
        })
    }
}

/// The integer that `n` is, bit for bit: `-0` is refused.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // compared after the cast
fn as_u32(n: Num) -> Option<u32> {
    let cast = n.get() as u32;
    (Num::new(f64::from(cast)) == n).then_some(cast)
}

fn parse_usages(word: &str) -> Option<Vec<KeyUsage>> {
    if word.is_empty() {
        return Some(Vec::new());
    }
    let usages = word
        .split(' ')
        .map(KeyUsage::from_ident)
        .collect::<Option<Vec<_>>>()?;
    (normalize_usages(usages.clone()) == usages).then_some(usages)
}

/// Whether `[[type]]`, the lengths and the material fit the algorithm.
fn fits(key: &CryptoKeyData) -> bool {
    let of_pair = |private: bool| {
        if private {
            KeyType::Private
        } else {
            KeyType::Public
        }
    };
    let (key_type, lengths) = match (&key.algorithm, &key.material) {
        (KeyAlgorithm::Hmac { length, .. }, KeyMaterial::Raw(raw)) => (
            KeyType::Secret,
            raw.len() as u64 == u64::from(length.div_ceil(8)),
        ),
        (KeyAlgorithm::Aes { length, .. }, KeyMaterial::Raw(raw)) => (
            KeyType::Secret,
            matches!(length, 128 | 192 | 256) && raw.len() as u64 == u64::from(length / 8),
        ),
        (KeyAlgorithm::Hkdf | KeyAlgorithm::Pbkdf2, KeyMaterial::Raw(_)) => (KeyType::Secret, true),
        (
            KeyAlgorithm::Ecdsa { curve } | KeyAlgorithm::Ecdh { curve },
            KeyMaterial::Ec {
                public_point,
                private_scalar,
            },
        ) => {
            let size = curve.coordinate_len();
            (
                of_pair(private_scalar.is_some()),
                public_point.len() == 1 + 2 * size
                    && private_scalar.as_ref().is_none_or(|s| s.len() == size),
            )
        }
        (
            KeyAlgorithm::Rsa { .. },
            KeyMaterial::Rsa {
                private_pkcs8_der, ..
            },
        ) => (of_pair(private_pkcs8_der.is_some()), true),
        _ => return false,
    };
    key.key_type == key_type && lengths
}
