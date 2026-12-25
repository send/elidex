//! Keys through the fields of a serialized record and back, and the field sets
//! that are refused.

use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;

use elidex_serialized_value::{Field, Num, StringForm, Value};

use crate::serialized::{from_fields, to_fields};
use crate::{
    AesVariant, CryptoKeyData, HashAlgorithm, KeyAlgorithm, KeyMaterial, KeyType, KeyUsage,
    NamedCurve, RsaVariant,
};

/// A string that a record of these tests holds itself.
#[derive(Clone, PartialEq, Debug)]
struct Text(String);

impl StringForm for Text {
    type BigInt = Infallible;
    type Table = ();
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn text(text: &str) -> Text {
    Text(text.to_owned())
}

type Fields = Vec<(Text, Field<Text>)>;

fn fields_of(key: &CryptoKeyData) -> Fields {
    to_fields(key, text)
}

fn read(fields: &Fields) -> Option<CryptoKeyData> {
    from_fields(fields, |text| text.0.clone())
}

fn key(
    key_type: KeyType,
    algorithm: KeyAlgorithm,
    usages: &[KeyUsage],
    material: KeyMaterial,
) -> CryptoKeyData {
    CryptoKeyData {
        key_type,
        extractable: false,
        algorithm,
        usages: usages.to_vec(),
        material,
    }
}

/// A run of bytes that is found in a field if it leaks into one.
fn bytes(len: usize) -> Vec<u8> {
    vec![0xC5; len]
}

fn raw(algorithm: KeyAlgorithm, usages: &[KeyUsage], len: usize) -> CryptoKeyData {
    let material = KeyMaterial::Raw(bytes(len));
    key(KeyType::Secret, algorithm, usages, material)
}

fn hmac(length: u32, len: usize) -> CryptoKeyData {
    let hash = HashAlgorithm::Sha256;
    let algorithm = KeyAlgorithm::Hmac { hash, length };
    raw(algorithm, &[KeyUsage::Sign, KeyUsage::Verify], len)
}

fn aes(variant: AesVariant, length: u32, len: usize) -> CryptoKeyData {
    raw(
        KeyAlgorithm::Aes { variant, length },
        &[KeyUsage::WrapKey, KeyUsage::UnwrapKey],
        len,
    )
}

/// A key pair's halves, the public one with no usage.
fn halves(algorithm: &KeyAlgorithm, material: impl Fn(bool) -> KeyMaterial) -> [CryptoKeyData; 2] {
    [
        key(KeyType::Public, algorithm.clone(), &[], material(false)),
        key(
            KeyType::Private,
            algorithm.clone(),
            &[KeyUsage::DeriveKey, KeyUsage::DeriveBits],
            material(true),
        ),
    ]
}

fn ec(algorithm: &KeyAlgorithm) -> [CryptoKeyData; 2] {
    let size = algorithm.named_curve().unwrap().coordinate_len();
    halves(algorithm, |private| KeyMaterial::Ec {
        public_point: bytes(1 + 2 * size),
        private_scalar: private.then(|| bytes(size)),
    })
}

fn rsa(variant: RsaVariant) -> [CryptoKeyData; 2] {
    let algorithm = KeyAlgorithm::Rsa {
        variant,
        modulus_length: 2048,
        public_exponent: vec![1, 0, 1],
        hash: HashAlgorithm::Sha512,
    };
    halves(&algorithm, |private| KeyMaterial::Rsa {
        public_spki_der: bytes(300),
        private_pkcs8_der: private.then(|| bytes(1200)),
    })
}

fn every_key() -> Vec<CryptoKeyData> {
    let mut keys = vec![
        hmac(256, 32),
        // A length that is not whole bytes.
        hmac(251, 32),
        raw(KeyAlgorithm::Hkdf, &[KeyUsage::DeriveBits], 5),
        raw(KeyAlgorithm::Pbkdf2, &[KeyUsage::DeriveKey], 0),
    ];
    for hash in [
        HashAlgorithm::Sha1,
        HashAlgorithm::Sha256,
        HashAlgorithm::Sha384,
        HashAlgorithm::Sha512,
    ] {
        keys.push(raw(KeyAlgorithm::Hmac { hash, length: 8 }, &[], 1));
    }
    for (length, len) in [(128, 16), (192, 24), (256, 32)] {
        keys.push(aes(AesVariant::Ctr, length, len));
        keys.push(aes(AesVariant::Cbc, length, len));
        keys.push(aes(AesVariant::Gcm, length, len));
        keys.push(aes(AesVariant::Kw, length, len));
    }
    for curve in [NamedCurve::P256, NamedCurve::P384, NamedCurve::P521] {
        keys.extend(ec(&KeyAlgorithm::Ecdsa { curve }));
        keys.extend(ec(&KeyAlgorithm::Ecdh { curve }));
    }
    keys.extend(rsa(RsaVariant::RsassaPkcs1V15));
    keys.extend(rsa(RsaVariant::RsaPss));
    keys.extend(rsa(RsaVariant::RsaOaep));
    let mut extractable = hmac(256, 32);
    extractable.extractable = true;
    keys.push(extractable);
    keys
}

#[test]
fn every_key_goes_through_its_fields() {
    for key in every_key() {
        assert_eq!(read(&fields_of(&key)), Some(key));
    }
}

#[test]
fn the_material_is_in_secret_fields_only() {
    for key in every_key() {
        let mut secrets = 0;
        for (name, field) in fields_of(&key) {
            match field {
                Field::Secret(bytes) => {
                    assert!(bytes.iter().all(|&b| b == 0xC5), "{name}");
                    secrets += 1;
                }
                Field::Bytes(bytes) => {
                    assert_eq!(
                        (name.0.as_str(), &*bytes),
                        ("publicExponent", &[1, 0, 1][..])
                    );
                }
                Field::Value(Value::String(text)) => assert!(text.0.is_ascii(), "{name}"),
                Field::Value(Value::Boolean(_) | Value::Number(_)) => {}
                Field::Value(other) => panic!("{name}: {other:?}"),
            }
        }
        let expected = 1 + usize::from(key.key_type == KeyType::Private);
        assert_eq!(secrets, expected, "{:?}", key.algorithm);
    }
}

#[test]
fn the_names_and_words_of_the_fields() {
    let fields = fields_of(&rsa(RsaVariant::RsaPss)[1]);
    let names: Vec<&str> = fields.iter().map(|(name, _)| name.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "type",
            "extractable",
            "name",
            "modulusLength",
            "publicExponent",
            "hash",
            "usages",
            "spki",
            "pkcs8"
        ]
    );
    let word = |name: &str| match fields.iter().find(|(n, _)| n.0 == name) {
        Some((_, Field::Value(Value::String(word)))) => word.0.as_str(),
        other => panic!("{other:?}"),
    };
    assert_eq!(word("type"), "private");
    assert_eq!(word("name"), "RSA-PSS");
    assert_eq!(word("hash"), "SHA-512");
    assert_eq!(word("usages"), "deriveKey deriveBits");
}

/// One key per row of the plan's refusal table that breaks the row.
#[test]
fn a_material_that_does_not_fit_its_algorithm_is_refused() {
    let p256 = KeyAlgorithm::Ecdh {
        curve: NamedCurve::P256,
    };
    let with_type = |key: &CryptoKeyData, key_type| CryptoKeyData {
        key_type,
        ..key.clone()
    };
    let with_material = |key: &CryptoKeyData, material| CryptoKeyData {
        material,
        ..key.clone()
    };
    let [ec_public, ec_private] = ec(&p256);
    let [rsa_public, rsa_private] = rsa(RsaVariant::RsaOaep);
    let refused = [
        ("HMAC, bytes short", hmac(257, 32)),
        ("HMAC, bytes over", hmac(248, 32)),
        ("HMAC, the largest length", hmac(u32::MAX, 32)),
        ("HMAC, public", with_type(&hmac(256, 32), KeyType::Public)),
        (
            "HMAC, EC material",
            with_material(&hmac(256, 32), ec_public.material.clone()),
        ),
        ("AES, 200 bits", aes(AesVariant::Gcm, 200, 25)),
        ("AES, bytes short", aes(AesVariant::Kw, 256, 16)),
        (
            "HKDF, private",
            with_type(&raw(KeyAlgorithm::Hkdf, &[], 5), KeyType::Private),
        ),
        (
            "PBKDF2, RSA material",
            with_material(
                &raw(KeyAlgorithm::Pbkdf2, &[], 5),
                rsa_public.material.clone(),
            ),
        ),
        (
            "EC, a short point",
            with_material(
                &ec_public,
                KeyMaterial::Ec {
                    public_point: bytes(64),
                    private_scalar: None,
                },
            ),
        ),
        (
            "EC, a short scalar",
            with_material(
                &ec_private,
                KeyMaterial::Ec {
                    public_point: bytes(65),
                    private_scalar: Some(bytes(31)),
                },
            ),
        ),
        (
            "EC, public with a scalar",
            with_type(&ec_private, KeyType::Public),
        ),
        (
            "EC, private without a scalar",
            with_type(&ec_public, KeyType::Private),
        ),
        ("EC, secret", with_type(&ec_public, KeyType::Secret)),
        (
            "RSA, public with pkcs8",
            with_type(&rsa_private, KeyType::Public),
        ),
        (
            "RSA, private without pkcs8",
            with_type(&rsa_public, KeyType::Private),
        ),
    ];
    for (what, key) in refused {
        assert_eq!(read(&fields_of(&key)), None, "{what}");
    }
}

fn word(word: &str) -> Field<Text> {
    Field::Value(Value::String(text(word)))
}

fn number(n: f64) -> Field<Text> {
    Field::Value(Value::Number(Num::new(n)))
}

/// `key`'s fields with the one named `name` replaced; the field must be there.
fn with(key: &CryptoKeyData, name: &str, field: Field<Text>) -> Fields {
    let mut fields = fields_of(key);
    fields.iter_mut().find(|(n, _)| n.0 == name).unwrap().1 = field;
    fields
}

#[test]
fn a_defect_of_a_field_is_refused() {
    let key = hmac(8, 1);
    let [_, private] = rsa(RsaVariant::RsaPss);
    let [_, ec_private] = ec(&KeyAlgorithm::Ecdsa {
        curve: NamedCurve::P256,
    });
    let refused = [
        ("unknown type", with(&key, "type", word("Secret"))),
        ("unknown name", with(&key, "name", word("hmac"))),
        ("unknown hash", with(&key, "hash", word("sha-256"))),
        (
            "unknown curve",
            with(&ec_private, "namedCurve", word("P256")),
        ),
        ("unknown usage", with(&key, "usages", word("sign seal"))),
        (
            "usages, another order",
            with(&key, "usages", word("verify sign")),
        ),
        ("a usage twice", with(&key, "usages", word("sign sign"))),
        ("two spaces", with(&key, "usages", word("sign  verify"))),
        (
            "a word for a Boolean",
            with(&key, "extractable", word("true")),
        ),
        (
            "a Boolean for a word",
            with(&key, "type", Field::Value(Value::Boolean(true))),
        ),
        ("a fraction", with(&key, "length", number(7.5))),
        ("a negative number", with(&key, "length", number(-8.0))),
        ("NaN", with(&key, "length", number(f64::NAN))),
        (
            "a number past u32",
            with(&key, "length", number(4_294_967_304.0)),
        ),
        ("a word for a number", with(&key, "length", word("8"))),
        (
            "material not secret",
            with(&key, "raw", Field::Bytes(Arc::from([1_u8]))),
        ),
        (
            "an optional field not secret",
            with(&private, "pkcs8", Field::Bytes(Arc::from([1_u8]))),
        ),
        (
            "an exponent that is secret",
            with(&private, "publicExponent", Field::Secret(Box::new([1]))),
        ),
    ];
    for (what, fields) in refused {
        assert_eq!(read(&fields), None, "{what}");
    }
}

#[test]
fn a_missing_or_extra_field_is_refused() {
    for key in every_key() {
        // Without the last half of a private key's material it is another key
        // whose `[[type]]` does not fit, so every field is missed.
        for at in 0..fields_of(&key).len() {
            let mut fields = fields_of(&key);
            let (name, _) = fields.remove(at);
            assert_eq!(read(&fields), None, "{:?} without {name}", key.algorithm);
        }
        let mut fields = fields_of(&key);
        fields.push((text("extra"), word("")));
        assert_eq!(read(&fields), None, "{:?}", key.algorithm);
        let mut fields = fields_of(&key);
        let again = fields_of(&key).swap_remove(0);
        fields.push(again);
        assert_eq!(read(&fields), None, "{:?}: type twice", key.algorithm);
    }
}

/// The fields are a set: what reads them asks by name.
#[test]
fn the_order_of_the_fields_does_not_matter() {
    for key in every_key() {
        let mut fields = fields_of(&key);
        fields.reverse();
        assert_eq!(read(&fields), Some(key));
    }
}
