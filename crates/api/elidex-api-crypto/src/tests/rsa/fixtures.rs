//! Fixed RSA keys for the import-shape tests (`import_shapes`): generated once
//! and pinned here, because rsa 0.10 cannot generate a key below 1024 bits,
//! cannot build unbalanced primes, and never generates multi-prime keys (the
//! plan's R5), so each shape needs a key made outside the crate.
//!
//! **Generator.**  `gen_fixtures.py` next to this file writes every `const`
//! from the first `#[rustfmt::skip]` line to the end (the part above it is
//! hand-written and kept): from the repository root, `python3 -I
//! crates/api/elidex-api-crypto/src/tests/rsa/gen_fixtures.py` (add `--check`
//! to compare without writing).  It is a stdlib-only script; every fixture
//! draws from `random.Random(seed)`, so the output is reproducible.  Primes:
//! a random odd start in the requested range, stepped by 2 with a sieve over
//! the odd primes below 20000, a base-2 Miller–Rabin filter, then 24 random
//! Miller–Rabin bases.  Every prime `p` has `gcd(e, p − 1) = 1` except in `K_POW2_2048` and
//! `K0_2048` (only their `n` is used; they are not valid keys).  The primes are
//! stored in descending order (the order the crate stores and exports them);
//! `d = e^−1 mod lcm(p_i − 1)` unless the row says otherwise; `dp = d mod
//! (p − 1)`, `dq = d mod (q − 1)`, `qi = q^−1 mod p`, and for each prime beyond
//! the second `(r, d mod (r − 1), (p·q·…)^−1 mod r)` (the RFC 3447 §A.1.2 field
//! definitions; their validity is §3.2).
//!
//! | const | name / seed | shape |
//! |---|---|---|
//! | `SMALL_512` | `small512` / 5121 | two 256-bit primes, e = 65537 |
//! | `E3_1024` | `e3_1024` / 1031 | two 512-bit primes, e = 3 (p − 1, q − 1 prime to 3) |
//! | `UNBALANCED_2048` | `unbal` / 2051 | primes of 768 and 1280 bits (3:5), e = 65537 |
//! | `MULTI3_2048` | `multi3` / 3031 | primes of 683 / 683 / 682 bits, e = 65537 |
//! | `MULTI4_2048` | `multi4` / 4041 | four 512-bit primes, e = 65537 |
//! | `REC_E65537_2048` | `rec_c1` / 6011 | primes of 1148 and 900 bits, e = 65537, `d = e^−1 mod φ(n)` |
//! | `REC_E2P33M1_2048` | `rec_c2` / 6022 | primes of 1198 and 850 bits, e = 2^33 − 1, `d = e^−1 mod φ(n)` |
//! | `WIDE_K_2048` | `wide_b` / 7071 | two 1024-bit primes ≡ 2 (mod 3), e = 3, `d = (1 + 2φ(n)) / 3` |
//! | `K_POW2_2048` | `kpow2` / 8081 | two 1024-bit primes ≥ 0.9·2^1024 (only `n` is used; `d = (2^2049 + 1) / 3`, which is not a valid key's `d`) |
//! | `K0_2048` | `k0` / 8091 | two 1024-bit primes ≥ (1 − 2^−18)·2^1024, e = 65537, `d = e^−1 mod 2^2048` (< n; not a valid key's `d`) |
//! | `SHORT_D_1024` | `short_d` / 9091 | `p = 2ga + 1`, `q = 2gb + 1` with a common 100-bit prime `g`: λ(n) < 2^960, so `d` is 116 octets for a 128-octet `n` |
//! | `BIG_12288` | `big12288` / 12288 | two 6144-bit primes, e = 65537 |
//! | `PRIMES_U8` / `PRIMES_U9` / `PRIMES_U32` | `primes_u8` / 8008, `primes_u9` / 9009, `primes_u32` / 32032 | 8 / 9 / 32 distinct 64-bit primes ≡ 3 (mod 4), prime to e = 65537 (n of about 512 / 576 / 2048 bits; the prime-count cap, D10) |

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;

use super::hex;
use crate::{JsonWebKey, RsaOtherPrimesInfo};

/// One fixed key: every value is big-endian hex without a `0x` prefix, minimal
/// (at most one leading `0` nibble, to make the digit count even).
pub(super) struct Fx {
    pub(super) n: &'static str,
    pub(super) e: &'static str,
    pub(super) d: &'static str,
    /// `[p, q, r_3, …]`, descending.
    pub(super) primes: &'static [&'static str],
    pub(super) dp: &'static str,
    pub(super) dq: &'static str,
    pub(super) qi: &'static str,
    /// `(r, d, t)` for each prime beyond the second.
    pub(super) oth: &'static [(&'static str, &'static str, &'static str)],
}

/// A minimal big-endian copy (leading zero octets dropped; zero is empty).
pub(super) fn minimal(bytes: &[u8]) -> &[u8] {
    let skip = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len());
    &bytes[skip..]
}

/// `Base64urlUInt` (RFC 7518 §2) of `bytes`: minimal octets, zero is `AA`.
pub(super) fn b64u(bytes: &[u8]) -> String {
    let m = minimal(bytes);
    if m.is_empty() {
        URL_SAFE_NO_PAD.encode([0u8])
    } else {
        URL_SAFE_NO_PAD.encode(m)
    }
}

/// `Base64urlUInt` of a hex value.
pub(super) fn b64h(h: &str) -> String {
    b64u(&hex(h))
}

// A small independent DER writer (the test oracle must not go through the
// code under test).

fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    if content.len() < 0x80 {
        out.push(u8::try_from(content.len()).expect("short form"));
    } else {
        let len = content.len().to_be_bytes();
        let len = minimal(&len);
        out.push(0x80 | u8::try_from(len.len()).expect("a length of at most 8 octets"));
        out.extend_from_slice(len);
    }
    out.extend_from_slice(content);
    out
}

/// DER INTEGER of the unsigned value `bytes` (minimal: leading zeros dropped, a
/// `0x00` octet added when the top bit is set; zero is `02 01 00`).
pub(super) fn der_uint(bytes: &[u8]) -> Vec<u8> {
    let m = minimal(bytes);
    let mut content = Vec::new();
    if m.first().is_none_or(|b| b & 0x80 != 0) {
        content.push(0);
    }
    content.extend_from_slice(m);
    tlv(0x02, &content)
}

fn der_seq(parts: &[Vec<u8>]) -> Vec<u8> {
    tlv(0x30, &parts.concat())
}

/// `rsaEncryption` (1.2.840.113549.1.1.1).
pub(super) const OID_RSA_ENCRYPTION: &[u8] =
    &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01];
/// `id-RSASSA-PSS` (1.2.840.113549.1.1.10).
pub(super) const OID_RSASSA_PSS: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0A];

/// An AlgorithmIdentifier: `oid` and, if given, the already-encoded parameters.
fn algorithm_identifier(oid: &[u8], parameters: Option<Vec<u8>>) -> Vec<u8> {
    let mut parts = vec![tlv(0x06, oid)];
    parts.extend(parameters);
    der_seq(&parts)
}

/// The DER `NULL`.
pub(super) fn der_null() -> Vec<u8> {
    vec![0x05, 0x00]
}

/// The RSA SubjectPublicKeyInfo of `(n, e)` (rsaEncryption, NULL parameters).
pub(super) fn spki_der(n: &[u8], e: &[u8]) -> Vec<u8> {
    let public_key = der_seq(&[der_uint(n), der_uint(e)]);
    let mut bits = vec![0u8];
    bits.extend_from_slice(&public_key);
    der_seq(&[
        algorithm_identifier(OID_RSA_ENCRYPTION, Some(der_null())),
        tlv(0x03, &bits),
    ])
}

/// The RFC 3447 §A.1.2 RSAPrivateKey of the given values (version 0, or 1 with
/// the `otherPrimeInfos` of `oth`).
#[allow(clippy::too_many_arguments)]
pub(super) fn rsa_private_key_der(
    n: &[u8],
    e: &[u8],
    d: &[u8],
    primes: [&[u8]; 2],
    crt: [&[u8]; 3],
    oth: &[[Vec<u8>; 3]],
) -> Vec<u8> {
    let mut parts = vec![
        der_uint(&[u8::from(!oth.is_empty())]),
        der_uint(n),
        der_uint(e),
        der_uint(d),
        der_uint(primes[0]),
        der_uint(primes[1]),
        der_uint(crt[0]),
        der_uint(crt[1]),
        der_uint(crt[2]),
    ];
    if !oth.is_empty() {
        let infos: Vec<Vec<u8>> = oth
            .iter()
            .map(|[r, d, t]| der_seq(&[der_uint(r), der_uint(d), der_uint(t)]))
            .collect();
        parts.push(der_seq(&infos));
    }
    der_seq(&parts)
}

/// A PKCS#8 PrivateKeyInfo around `inner` with the given algorithm OID and
/// parameters.
pub(super) fn pkcs8_wrap(oid: &[u8], parameters: Option<Vec<u8>>, inner: &[u8]) -> Vec<u8> {
    der_seq(&[
        der_uint(&[0]),
        algorithm_identifier(oid, parameters),
        tlv(0x04, inner),
    ])
}

impl Fx {
    pub(super) fn n_bytes(&self) -> Vec<u8> {
        hex(self.n)
    }

    pub(super) fn e_bytes(&self) -> Vec<u8> {
        hex(self.e)
    }

    pub(super) fn d_bytes(&self) -> Vec<u8> {
        hex(self.d)
    }

    /// The `oth` entries as raw bytes.
    pub(super) fn oth_bytes(&self) -> Vec<[Vec<u8>; 3]> {
        self.oth
            .iter()
            .map(|&(r, d, t)| [hex(r), hex(d), hex(t)])
            .collect()
    }

    /// The canonical PKCS#8 DER of this (two-prime or multi-prime) key.
    pub(super) fn pkcs8(&self) -> Vec<u8> {
        self.pkcs8_with(&self.n_bytes(), &self.e_bytes(), &self.d_bytes())
    }

    /// [`Self::pkcs8`] with `n`, `e`, `d` replaced (every other field kept).
    pub(super) fn pkcs8_with(&self, n: &[u8], e: &[u8], d: &[u8]) -> Vec<u8> {
        pkcs8_wrap(
            OID_RSA_ENCRYPTION,
            Some(der_null()),
            &self.rsa_private_key_with(n, e, d),
        )
    }

    /// The RSAPrivateKey (RFC 3447 §A.1.2) of this key with `n`, `e`, `d` replaced.
    pub(super) fn rsa_private_key_with(&self, n: &[u8], e: &[u8], d: &[u8]) -> Vec<u8> {
        rsa_private_key_der(
            n,
            e,
            d,
            [&hex(self.primes[0]), &hex(self.primes[1])],
            [&hex(self.dp), &hex(self.dq), &hex(self.qi)],
            &self.oth_bytes(),
        )
    }

    /// The SubjectPublicKeyInfo DER of `(n, e)`.
    pub(super) fn spki(&self) -> Vec<u8> {
        spki_der(&self.n_bytes(), &self.e_bytes())
    }

    /// The public JWK.
    pub(super) fn jwk_public(&self) -> JsonWebKey {
        JsonWebKey {
            kty: Some("RSA".to_string()),
            n: Some(b64h(self.n)),
            e: Some(b64h(self.e)),
            ..Default::default()
        }
    }

    /// The private JWK with every CRT member (and `oth` for more than two primes).
    pub(super) fn jwk_private(&self) -> JsonWebKey {
        let mut jwk = self.jwk_private_without_crt();
        jwk.p = Some(b64h(self.primes[0]));
        jwk.q = Some(b64h(self.primes[1]));
        jwk.dp = Some(b64h(self.dp));
        jwk.dq = Some(b64h(self.dq));
        jwk.qi = Some(b64h(self.qi));
        if !self.oth.is_empty() {
            jwk.oth = Some(
                self.oth
                    .iter()
                    .map(|&(r, d, t)| RsaOtherPrimesInfo {
                        r: Some(b64h(r)),
                        d: Some(b64h(d)),
                        t: Some(b64h(t)),
                    })
                    .collect(),
            );
        }
        jwk
    }

    /// The private JWK with only `n`, `e`, `d` (RFC 7518 §6.3.2: every CRT
    /// member omitted).
    pub(super) fn jwk_private_without_crt(&self) -> JsonWebKey {
        JsonWebKey {
            d: Some(b64h(self.d)),
            ..self.jwk_public()
        }
    }
}

#[rustfmt::skip]
pub(super) const SMALL_512: Fx = Fx {
    n: concat!(
        "fcdd52cb4269aff8e5a5dabe05f4f9d1dbe25a1f47a5c984ce9c57009754adabe5501ff11880094dd56c8aeac4ec0c4f",
        "3fc9854001d20b972b8733d9e19522fb",
    ),
    e: "010001",
    d: concat!(
        "7df7a3af2e3e88336df3d9aca03b11d8c1b9593c0bed431eadeea448df1a8809048c08af1687eee1494c2d0cca640629",
        "6db1d056602160a7ba9feea6ea4689c1",
    ),
    primes: &["ff8aee4302f671121c1b28673d4e2c083c7c16cd8026e56ec0c6500befb72d65", "fd512a710de46286ef793b2cb758fe9888035cf1b7fe92cc0d9a3d03e294b8df"],
    dp: "d918b1b47286e5a6aa04147e28e2099c71ae463d0dbb7dbd6abecff06415edd5",
    dq: "3d0e372090ac9f62ce8d75c9cd5751e609c265c08d0c7aed5bc9f532de85e219",
    qi: "f00395c311ebb61b6557d2bf404c629eefc499d7ce286d028fb73a5980a9ecf9",
    oth: &[],
};

#[rustfmt::skip]
pub(super) const E3_1024: Fx = Fx {
    n: concat!(
        "f78a59d93fd5a103a7b419887cd84697fb37a2c3543f0cd265dd8b98cb82f3efbfd1ed2598a14e011793fbbd095866fd",
        "02faab0d02a8aa02eb9672c8e6c3835b5f4193c8fb4b621a9ff8dfe38a0da05e68ad66ee7d863f3842faa67a36a8ae77",
        "fff927eb4dbd3dd2d396a66410438fd73b772ce5783a42681c2585c9579c0a37",
    ),
    e: "03",
    d: concat!(
        "2941b9a4354e45809bf35996bf796119548945cb38b52ccdbba4ec9977407dfd4aa2fcdb997037aad943549f818ebbd4",
        "d5d471d7807171ab2743bdcc2675eb39914bd762870fa4f737d323546adba94963ebce49e9498b17394f0edccd92e81a",
        "466d6f13ff581298915f5f605399fd40511d348d318996aa7f2fea8caeaa611f",
    ),
    primes: &[concat!(
        "fd442bed92b29aebe5135f75cee8501bdc53f7f80bc87da75197043c506380b1ff573061d909682108e33a3ef801d1c7",
        "0a1db1c48d0ce95792094b03b36ec763",
    ), concat!(
        "fa365b8c3e3ae9636bf2ac7339ff588a34d2993afa047f059989491114d3bd285a115d1178a3661e62772fe322a5ce8e",
        "4aaa3fd1c1f3d1118efcbb798c2efc1d",
    )],
    dp: concat!(
        "a8d81d490c7711f298b794f9349ae01292e2a55007dafe6f8bba02d2e04255cbff8f759690b0f01605ecd17f50013684",
        "b169212db35df0e50c063202779f2f97",
    ),
    dq: concat!(
        "a6cee7b2d427464247f71da226aa3b06cde1bb7ca6adaa03bbb0db60b88d28c59160e8b6506ceebeec4f75421719345e",
        "dc717fe12bf7e0b65f5327a65d74a813",
    ),
    qi: concat!(
        "c3476bfd19f6017bf8b4532d0e1ef0965684df9f44b66040043ff2ca41a2788f84e9481876c0e7c15c9b5288cfa25af6",
        "89649f895fa1f3310e28e33014d96551",
    ),
    oth: &[],
};

#[rustfmt::skip]
pub(super) const UNBALANCED_2048: Fx = Fx {
    n: concat!(
        "f35351bb62eac52c79d09661db0e36d0e377e800e3cacc3defc4baa72c6b89b29bf9d1ee407012ba84f4ded4b9575cf0",
        "bd865f60ce20950c9b4dccfb4b7c7929c3380a970f6c8511dc4e83db534538f8b68f26049b4c5f2240c8dd0ca840296d",
        "154168b7f794d4c666642ce07208a98f8300957656a098c1f991c8ee65671308d6f24808824fd4e9b9db275077204df4",
        "4794398bac0f82b7f5f82d4bf0a40879d30d06784726b5eedc0696760434c96935f0e33ebd232609bb398c9ba522e9f0",
        "1657c28e2b165147ab35175430dfd6e33917b855b1c8a72342a39dcce75e5ce4fbeb57d3151357490cfb695338434cba",
        "276154156b16be487364c3ff21683a69",
    ),
    e: "010001",
    d: concat!(
        "3888e455907f11beeab2af2e1f52672413a5d96ed37e5c040c007e89b7056961e9619b082b4a9edf5d62f39f234d0c18",
        "1740f04a32ba59472b92610d0615eea4e869cdf4192e52a0baba3762af2f47346a5e4a2c09d52dc96c99feda21017f5e",
        "51aaada544a88444e0a03edd13106a1a4c4a56c3d349ae1585f2f44a2bf4b5eeb574a9455c535fabccc471117933bfed",
        "91f0a7f6571f12981275623a1fff56cdac85900c961392543761bbc30b9ff57c7382f26f16b81f1ab9b236880edb976b",
        "3f589a89afe0bda03ac4bcdd84f16f7863aafffd5e296c568680051991fa55b1b1e3e07bead9757f46a6d0362d21d590",
        "b9959e0698c054b2007f9c0452a175ad",
    ),
    primes: &[concat!(
        "facf552f06bb99f58b12d4568d7ae1c4ccc7ced6f51b9b0a6f61b2a72446241bd4b891ce1392f688d8b3d51ee5f72df8",
        "d2357d4c8a6ddd9eb53c11ef40166d4b7d4703560452905a4a41d9618f89fdafd472438c11cab50b2359feaceeba0f76",
        "a755d000fdfa1a3f9324059ab9080ef3c544091daeb6d10b58111d1b92eb8b57347204c45939905548c0085d1e2f7137",
        "573099817e46c0e8b40f645eba3087f3",
    ), concat!(
        "f85c5673ea7e996b9605d998e116d8a1096899c787de3c75758b2fd01fe0f048543a6bf6ef5e543c27a6f4decfb45576",
        "b8aeebfd2658638d6fc439258d354edf2c9b544e1c3ee9ed16ee0b7456d63a9774c6c48f8a71fc286e8ea4e934c48733",
    )],
    dp: concat!(
        "4d60c7dc114cb18c129305958a629de2b476f47656fa6453ccd72c61ea8c0539dcdff083ce8029b5407e02c35c996cc2",
        "763ff05f3bd9f764ae6f50ed2a2d811ca812cf91ab15b9d9514d8d7e4ee578b1d56e472ea0929456525ac27aa1d01f53",
        "30ff058438d6ff601bca223c80d75e9d907f93fc67599996d15dbe4832849ee1919997a4e80e1d5c626c74681e16eeeb",
        "eee75c8499ebc43a46caf4e150ba0647",
    ),
    dq: concat!(
        "88c95a78273ba8c5ff6fa363b6fcfd3cdc50b6f995144a5a2aee08dc68e25b948a874eb5472abddc0fbebd79060e7d4f",
        "90f20e5973c814b46e4d356840388f030daf53245e1c2c7c7f378629823625390b80f9fb50b5ecba5c01c64406e302cf",
    ),
    qi: concat!(
        "4c631cd91280e90108bb2ef3e913fb73d1de35093d79f8fd433dd005af86d53a78bf31d134690419287078066310905a",
        "082611cf036927dcea88d8e487099baf431b85e0c4dbe562d82f833141700afe76c5fc19cffc5dba5d8286cc1da17b66",
        "75d4840ba7880cb7501d23f84454a89a1a157e102f7fc41f4fbe41bebd30c501631ceee5f1c6d6e65ca140edf0ef1541",
        "9bfb688b2cc36a2b50e5a007e9c22451",
    ),
    oth: &[],
};

#[rustfmt::skip]
pub(super) const MULTI3_2048: Fx = Fx {
    n: concat!(
        "f1c126668ca335aae80884faf198118a3c1bb4f792745e82f2e6d01d7ef0a37d5cef0004287f4a97db220f635c31242c",
        "971ebaaf5d2e9d50ed7ebc5136e239d7ce6c356231a81b241ddf1b93af879c94c2cf248c7d3b05ee2b002a0a41c15adb",
        "1fba2cc4c9b9ca0c605cc12fcff66a1585eb64ac2d70221b39c2d683752c9e69baddb3c5355438efad4d3da98fc186d2",
        "7d921bcbdadc725c60fae7c5b08d0e33ce49409bf935ddf11124029bac4c225ec86b6f3d26e5d3ce9134ddb72c966a5a",
        "784727345d2fa596180e66fb4e7d20910fb99ea813202f166713f78db5c1f3cfae5bff32a07acaaef73d362e812c3f02",
        "f0322d6405b8dd7e4e71903f4b5882f5",
    ),
    e: "010001",
    d: concat!(
        "01cf53bc2db6ff1596600651052cbbd13f067fe4f80b4387539f7a8f33c9fe50cc0a2203fd39fd476d3701ca4da36316",
        "c2bbf586037aaa50799b0f32c4d10e0770c18ad00aed20705853735c95698e0a15fa2f3422c639eac78447173dcbdf70",
        "6d4bc647715f881b57ed7be9fe138d44a406761a417f4a156ca0050a0ca1d1599a65a06313607e0ae1dc4c861894f0a0",
        "44fb71644bb4696a4b5b5aed5ec796563405dd52baf71ca6cdccf5982483cfe4b4275b3b5e2da6a405a99f5f117efb9f",
        "dd985456a2983182fca8e2ae0e73d627ff5b5800bc6c899dd9aed0388ef448e325dc06ebcd9dbe7da96a37d40246cbe3",
        "a11e0ba4dc23e30746f1a1490e40c8a1",
    ),
    primes: &[concat!(
        "07f01120986942269356fa3479ea338c10b7cd777cd9eab182584d21e2b9baf01d9a2b3a7c931bd9ffcfeabf76958ccc",
        "b1d4ae993ec3ebe6241dbaaa1a3fc0a09fa060db979ef064e36e0b8a07f5058d7b68815d7a29",
    ), concat!(
        "07b6ed2c68950dd36a606d2fb40b0de52c7b149a418586874e3217191b29cd53b60234e51db9630034d9d349bbc1b02d",
        "f10f4532bfd400ed7c1d3950315b679cf2cef5cff600db7e4d956d7e1fe7b435efe6a16b47eb",
    ), concat!(
        "03f2a938ec950caefd0af30e25f80c8ee302ced5e31c0e619ee007397b685dd0dce387ad3c4f84614eb9f4624f49544a",
        "c776a76e05650066c20ba1404a782a00e38fa0f4739e329a9742e0e76c6a5ce937547d3fd587",
    )],
    dp: concat!(
        "072b0d5c812674dd7f2b099240127670635c88c901cf8cf8b63be593d73a608d9c3df011c613d70ffbca983444f3728e",
        "1b7d741ae1aa6e2a8bace937d9b27ed2ceb43723b6fd8a1ba1a26bfb3f8a4e7460e0940a8559",
    ),
    dq: concat!(
        "0228ba3c6190c5ebd3abe52322baad4ae4a615e00e5276924bda4d08a3c79145ca7cd79d0032b07890521e86565c2118",
        "da8cb18b4090ef2988410d975a1900e8b634222befe7d18689e4365ec4432ef6a18be4c587bd",
    ),
    qi: concat!(
        "0694207861957a5d70307110b39f4dc32184664ce6a0fedf60b293ef3efd238b958a6727ef1f1e62adee743a985d1a5e",
        "eb5abb3113b0ced1e54995651629d5d9155b2ec4ae7644972a65381262f83af1f3bc8ee4848c",
    ),
    oth: &[(concat!(
        "03f2a938ec950caefd0af30e25f80c8ee302ced5e31c0e619ee007397b685dd0dce387ad3c4f84614eb9f4624f49544a",
        "c776a76e05650066c20ba1404a782a00e38fa0f4739e329a9742e0e76c6a5ce937547d3fd587",
    ), concat!(
        "c77d2f87434465a5fceb4cf7a1a698eda6383d6fbeb1f802ec2580eb2306a19b782de7bbe7d6317ee0a5a462120f5953",
        "55d0669f19f8a24fdb0bd12ce1db28a1c24ffaf0776175b235b93ef4df69c77eec666c9b31",
    ), concat!(
        "0129ba017e296cfbce0dad6042d267b280e33063917fc309af3413b1ae5badc6b5022721b78c260205da3a1752d91f10",
        "710a773964d545add4290858c0ee8c264f905ccbdad8c780bdc133e3062627234c6981be66f7",
    ))],
};

#[rustfmt::skip]
pub(super) const MULTI4_2048: Fx = Fx {
    n: concat!(
        "eb10a890508fda2c577e25da3369006e15b0dbb43121298af38c6825454564ee99b93c6faa0fc89bed2d0439bfc5de5a",
        "cc14121197ab87bc22651e14d6b622e8d813ce56461664abfb4d5470fbcdad41db13bf73471dc31857107c4eb30b846a",
        "efcf87485c8b954caa931d9d507ea383b98bd9627251bdb8007c07a46ba2343e8899de2ec5a47ecc2ebdddacd1cf1bbc",
        "5f9f73346b905565e3ba633f9b7ccea0ef11f447ce382488d7c438e6956ce2549d48ad991c660782891103d5099dd711",
        "d8a84f3f73965a9a944fbc763e4573d4d164c005137fd527f256622c539c7fe455d3b369667112f7813e2b6a45ba678c",
        "50bd17c7130a5e408e6648c0b53c9669",
    ),
    e: "010001",
    d: concat!(
        "0271fd2ae927a1efa1a65e8aef4b79956b94d8283ef5971acaaf4c7b0cc62cc75da2836a2ef4f49388ab55f6aad3ca5d",
        "1befde833fd66936500e48ba93443847354ffb01291104f3670282a0cb4e685d4fdc87825e570b148cbdce269a8cec6e",
        "0e5a7e52b020e7741db6e8cc6578a1e38a6add5cdcdf46a31500002fa72474af679fdb41716359eb04df99044a23995b",
        "19be8bead343eb2061ae48e48d2ef5c95f160aed3c33cae8654a1c96ca980fc9e0c7d691811653630d622e78a7912fb2",
        "b61dc47398722305e03e011468980f4b1f44d1ffdba952a1a116e6492117096a4bbfb34deeebbfa04e26aa431940eb9d",
        "6fa86fe32c971c15676baed7aeda02c1",
    ),
    primes: &[concat!(
        "fe317d631d88a781f9c2324a843706cc570a7661ae1797c486b30519a47fa7cf64358e5b37f7d8f7fac57d35adabdecb",
        "f09e2066540485c80f5c86b6cdec9917",
    ), concat!(
        "fe26dfdbdef772578222ffbb58b6cfec0c7ca27fc1aba0b84402a6ada23c4311c6890f124414c82d4e6b52f819274b41",
        "6da571efd0a7dc41bb38f1ecf416852f",
    ), concat!(
        "f82990d2bfb76309f0b1efd59507d6c0462b41bb6bda01d43a91c048aa0e86855bad965bfb5f243decd6a3ba2631fd51",
        "52ac030b898140c98c18045fa6751f99",
    ), concat!(
        "f5fd0920cbcb5ac10e4f55e0f1ff0bce3fa07c160368388851e334b626a48b6aa4fe2cf151e081044c72c6b04af848fb",
        "9fa38075c96eedf9c1c3ee33659aa9d9",
    )],
    dp: concat!(
        "96341c49a33c0aef6cec69d74a85518911ade70215636f94fb9b715a13b03333039df9fec0f5bdc9daef33ebb2322b37",
        "0b7a04df32aa717b2448a27a06f8d605",
    ),
    dq: concat!(
        "cfbb78981f8bc3b2d114c8501a37fa84e6c3ec925dfb69779367535372daacbb57ba694e35c582c4bd672dbec9d87b43",
        "745a996139fc2a24b3e1dca41ff25453",
    ),
    qi: concat!(
        "a118e4ba5552b05591213f3337c7e5740d109cf6b5154db0657d2c0851676de9589a7754684e577e1e8d38825401739e",
        "2a9356cf2be9392d9f30699dbf7fd770",
    ),
    oth: &[(concat!(
        "f82990d2bfb76309f0b1efd59507d6c0462b41bb6bda01d43a91c048aa0e86855bad965bfb5f243decd6a3ba2631fd51",
        "52ac030b898140c98c18045fa6751f99",
    ), concat!(
        "70bef9b436340c4404dde2b7e7b8a301c21f7f02b6b25a68609fbd7b85ff897067418b7188d825f0187d3fef9fd0d065",
        "35293f4ceb9114ad3cffe064d08c9fe9",
    ), concat!(
        "89e840bce6597a66586a394f1642ac6d74b565af1ce316c12038449d5309babba1a33869f83a3e267e717800be251856",
        "e0ab52fa912b995112a0500866258b03",
    )), (concat!(
        "f5fd0920cbcb5ac10e4f55e0f1ff0bce3fa07c160368388851e334b626a48b6aa4fe2cf151e081044c72c6b04af848fb",
        "9fa38075c96eedf9c1c3ee33659aa9d9",
    ), concat!(
        "6c84e4b203360323881c97d654ec1f592dd8aee5473b8335206b0ba61006273b34eead050909f1e0e398feee6724818e",
        "002f314cc5409adbc40f9bd630ccba81",
    ), concat!(
        "b6e43cbd0f765911eecd9edf3c76a9467734187e0705ab6cc86905d630bad3d6a910fa01779d967a388f509a957f4a92",
        "904548021570cc79cdba41f9cc7400ac",
    ))],
};

#[rustfmt::skip]
pub(super) const REC_E65537_2048: Fx = Fx {
    n: concat!(
        "f5cbb95b032daf6b683efdc4592f4fe49d089e39d60b60b83669df8678a6ac1efe647bf022dd3e0dc55df85a39790f8b",
        "4a78eba61678a19ead56b7aa84a8ec9e2b6174db9741c39d35fb28d75b8b38115a98e7d56f873aeb2a86913341df7537",
        "dcabdfbc6615d56552642d2392be03e85c0b0ae811c70a07a09b3ee786b47d9ff18af2e7691df61d77767ca33cb28d75",
        "cd549e181e144e8d619d4eafe2ab73510738ecc14a20891098463ac3fcb5fa46985292ae2f73e65850e424ab18d4fbad",
        "ba9e5d1f61d7416a5c0d692836a9a967d12c5ca8c9707bb2c16cf89bffbbf816724cd020f18e3249fa5656415ac3f7ef",
        "4d062c81f5e6ebdb06b83e1276780ca3",
    ),
    e: "010001",
    d: concat!(
        "68146f1589e00382e0aea3b84be78bd60b64c5d349bea1a2ff6f8f761a8ac12192a92c0e00455cec69e1a3b358d8d96b",
        "2b0acf061247dc701b8837d79dbb060ee7e1a9a0fe889b736b9341b5078f891b58189d3ab4b23791b2fd2e68dd00e95a",
        "d1377a53058b43445742121719211af877cf73e26641f6ade677ea456dbf5457dba27b4cb340e95df2f29bde8ec88dfa",
        "1cf396a970fc3b3611a504bfc3788949ce314c077b79f667804f59068bdebf6a1115a5145e5e53871187ea4482b836a8",
        "b0d0c9ecbf37754e2b0803b3fd618e0865af0ea549a225d99ada4ed97bfd83adf0e2d9e3fccfeaa93d2ba54c1b6f5671",
        "d5c6349907fea64a255cf7a539dbf4e9",
    ),
    primes: &[concat!(
        "0f70bb3de0ca3b48627f36b346b6d54014220b41885fe2cf0644ac93efab27fb8a03b1f0a552abf9899d8fd44e0c68f3",
        "1a0e4748adc2b4ec6a1558a013f258c31f86d7c8dc9a2398f0a601fc5068190fae34239b5ca192fc44987f5580247653",
        "97a3878511960161a4c610c931bea3eb55baca16d737e3a71d607b37b173a2e84187edd3c049314c8eb967d8f06f25e7",
    ), concat!(
        "0feb46c7565d7683d403702f22cb7128794ad116cd0d01f0cc7dc1cda71b4ba1818c691d4c2fb02aa98efc432b3c6e4f",
        "c466b686b208664d0bda468876aa8cf42f22e92efc9ed99676da8c1512cef54c04c48a0715576f3a7cd23b9e819b1cd2",
        "4a6e4381ab63eff038381cade4458d13e5",
    )],
    dp: concat!(
        "016f7ca903162a2ecfa17e276ac2a2cee3504af59bc5366402f42d8b4f73fd32a0a13950e33ded6934c7265119b483a9",
        "5e59c77cd552cdd950ff8d0eccebf21ea9f6b26725435b5de3b9bb6386e236ba437aeb788d43245439d867b63e44a58f",
        "9e00811ff903963b4ac3735a113ae52882feebbcf5e36751e9244830645a18e238fd773a019d8c6cceb42418823a032f",
    ),
    dq: concat!(
        "0edf747b5cf76978f5265933d0c05e72c00fe495f6f2063421fa048dcd68b51aa9dcb38089e3ac25cfd12562e40c4bcb",
        "fee52ff75c727891d75711bb01938aa9c1384ec075893c2555da0e32ca25ce0c3e101a1d50152678709242dd6e9dab29",
        "d61c7ab9b5956360fe457e9600c5f26ef9",
    ),
    qi: concat!(
        "046e08a55e46d982883ad0788373a9fa51bfcf5afe9904ea437a77062799829ea430cff10f3a8e3b344fa4ef2946acd9",
        "ea4650013cbd69aef85b4abb5e4ae584850711f13c2dcac5d450f615c5d9360085ab3488794723bb142aff09e9ce7a39",
        "276b8cb294ff9f87b7b111eac15865066ebc6b88ec85c4128cb8800b1388e29d22f17ad69153011d55eeba2d04dec20b",
    ),
    oth: &[],
};

#[rustfmt::skip]
pub(super) const REC_E2P33M1_2048: Fx = Fx {
    n: concat!(
        "f4cc027c01875bae71de6d1d8cc0d93e00b1c48148cc9b0a431dcb75171cdf6c667be4e2bff55ce3bac851be7b9ddc0e",
        "1f50ce1e6a8f61d05b15728d3728ab0cae6889d87a26f24789969a35ce844e0bd0384cfefee17c6cbcb4fe7bae78191a",
        "a0753aad6c1f6545fa0a65a347039b2e0ce4390e826a1940db063b13afaba8e196262d3d1c5bd14d578c0a89dc044b70",
        "e7e93d400f357904391a390a2767037345ec0dc252f3db3a4f507becfac6abe8e0fe56dbd38d6baff7509ea5b1606fc5",
        "2fc881ff8aacb05b22424c12f4e009c89132f235ce1a1aa7e0bc56ac6fe5941b5d17ed11b52120b2606d7905a0e6b66e",
        "d27c8b35ba673ed07e2d86bf63b2a401",
    ),
    e: "01ffffffff",
    d: concat!(
        "34c75e65a2603de351f6e47dc41bb27706952ff7d929f1820ed4c9bdf93478b1e43980e2056254827ec9026cdbad143a",
        "7dc8a8a12f75074dcd7ed9519908e96b99a4a0280fa43b3cf309fda82dfacc90533a5040cbc661e7785956fd62aa0fa5",
        "32904e211de62cf1dba1dc045ac62fd0209d15f845b3c27e00e28c3fef2033922992653379aae587a4f690e90a5c185a",
        "4ac8812e12e326376244179576295da730659a67c36bf46af7b57a2e50534ea17d1a13a35902ef31188033ddc1083f7e",
        "b06f28a8c31b005a6c72ac2b844a7c5e7d4503808a4acebe5f0328e30f62fd169cece0d3cdbf739b4bba8720154921d9",
        "c8d38a4434ae9f2d92dbb3582868f8ff",
    ),
    primes: &[concat!(
        "3eca3fe335cff905fb40ca352ecd378c35498a76b37e91a3038c48403628e175fd9cfac8de33975db3800524c0f1c9cd",
        "8b62a55ab4301dd23641ef7e7cdd19349f1f56acfd710e3aa40cbbe1527df90f1fa2b1cdbf7134315a23821a8e8fffa8",
        "1c831381c484f092895c7742d1af8326ef2d8f04fe860a759e291c68eac17dae010253dcba30ecf5ab123741c56c54af",
        "e802d9cf1a31",
    ), concat!(
        "03e60e7bca1caf18f738ec8da50b42c01994c9a994be67415c9cf02d68a7d0f57338f4958a19fb167f7c010f93778db6",
        "e1330c308499819691aa407840c4d6e3e7a8c2fdc1b0231d42d61582d439f0dbabff8feb2e4b89e76e8f2f6430600c6c",
        "a40c28f5bf18c2e5afe2d1",
    )],
    dp: concat!(
        "1bc890ad096d811f784a5dbd32bbe7b4df05bfa92bc8b0e5fb25c2be04085cf518e87dfa7096eff96513bc18aa4f1167",
        "47aa1414e5730c4127758b7eb16cb621db922ac473e53b86d90d850ef3f350f57b70f98fdaf18b09174277ffe8b1266f",
        "de3a98933f4eeb7c762a158d15be2df2519c35dd7ebdc0efe21999bd3e4f1c8ccaaaf6be01b25a67f6ad1579329626d8",
        "a6f8faef76ff",
    ),
    dq: concat!(
        "02aa92b126c594e40dec53fb65aecb1813a3b384a87cb6be74079cd4af18623ae5ba97a2c378361a2b0b024edf2eba71",
        "536cb053035cd39759aeb993701095baf93e4ae2de5e773777cec11f0e6fe6edf8e6d52a59f4e5941dbe26d7c7185af7",
        "4ed89b6bab5b13ab2f430f",
    ),
    qi: concat!(
        "06fa7ac21fac1e24b8fad538bd08234a3e8b14add4b59893a70b7fb18dd4459e15f040f320cd39367a832e4930465a80",
        "45cd2701d36048c73be2869cedf145501112e5e3cc2ac93d207a693c8e197a18f78e965da2ede4cb1e7ba35f9f7f873b",
        "fdee04ad12b5742922bf2f4a52619d48adcd9ea0b514463ea0f75b61460cbad34c55ea413fac6484bcd6c5a21ec59af7",
        "ce04da109373",
    ),
    oth: &[],
};

#[rustfmt::skip]
pub(super) const WIDE_K_2048: Fx = Fx {
    n: concat!(
        "f28ed445813f0db91751153fa6a97d1c2c35e7e1b254fa74199e97a9d4caf13eb6cae2f1c882073a78f780c069f48976",
        "9e950d137e02918273b160709c6653af8eababd1b19083b43a2079674126a2e78767a4eb3a9341cd80f84d349f84cbc0",
        "d738efb230bfd9bf9544d2cc8562d9153b49916cb1b9e3b13e789f6375eae1732787f0a7ae04760ffa6d2cd6a22055ea",
        "f5f67a4f8ed4e0528b550df8fb0caebc2b1836b273354805704d9335befc73023bfe12db0234fc9481f6cc88145c3beb",
        "1dff12763bec20ebe0caaebb574903e8bd8a9d1d9971e06cdeaf247fe8f33525a0f43ae21f4587082d431b4761f3c322",
        "e91a079a48996f475b2ba523485c4c89",
    ),
    e: "03",
    d: concat!(
        "a1b48d83ab7f5e7b64e0b8d519c653681d794541218dfc4d6669ba7138874b7f248741f685ac04d1a5fa55d59bf85ba4",
        "69b8b3625401b656f7cb95a0684437ca5f1d1d36766057cd7c15a644d619c1efaf9a6df2270cd68900a588cdbfaddd2b",
        "3a25f52175d53bd50e2de1ddae41e60e278660f3212697cb7efb14ecf94740f6236eecd2324d12ac392fb22648941452",
        "1a8f6502f9107510c0332a56cd546d3dac17de5a069335d0e1d4f22da5be754302e99362043d6dd34cd93299fc20ceb9",
        "5c610b84207bf00f95d72195003a893de3baf3a08854041fc21d133d2a9f0981d2b3e962f5ca808669851e026e060ff9",
        "e3a4c488312152e55a43299718922f63",
    ),
    primes: &[concat!(
        "fa3c4e43d06f5d6a99ad37bc660b98da1f83e6cab3d042708ea189317513c3cddbf15c948e69b81c69fd8e4e03f8fabd",
        "0357765b69e11a3a28618c150dbf1c98813e27ae196de0e7ebada359f236a187122815753e56fc4fbe5d9a060953de8e",
        "5672405c51c3228f5b90631d2c11fe308d5a0ef2ec15b4d2c0f594b2ef2eddb7",
    ), concat!(
        "f8253f2892217ca30af869e0cf369e95ae9b7c00656bee48dc66c54551fa4711cd030c96daeebf2fb39099a34265c860",
        "b4483f6c91f7bd9d664f748c0c6be93c922f5981f1c457ec945a5901e4ba9484d5ca1a378e9cdded7d25ed9e1fb0c854",
        "8e741c715cd2a3af336b0b2690d8acfb8648d1db12d1be1c92d1520db45227bf",
    )],
    dp: concat!(
        "a6d2ded7e04a3e47111e25284407bb3c150299dc77e02c4b09c10620f8b7d7de92a0e863099bd012f153b43402a5fc7e",
        "023a4ee79beb66d17041080e092a131056296fc96649409a9d1e6ce6a179c104b6c563a37ee4a8352993bc040637e9b4",
        "39a1803d8bd76c5f9260421372b6a975b3915f4c9d63cde1d5f90dcc9f7493cf",
    ),
    dq: concat!(
        "a56e2a1b0c1653175ca59beb34cf1463c9bcfd5598f29edb3d99d8d8e15184b688acb30f3c9f2a1fcd0b111781993040",
        "78302a48614fd3be4434f85d5d9d46286174e656a12d8ff30d9190abedd1b8588e86bc2509bde948fe1949141520858d",
        "b44d684b933717ca22475cc4609073525985e13cb7367ebdb73636b3cd8c1a7f",
    ),
    qi: concat!(
        "e9411076a6f5fc70b003041f8c1b73b4c4280b7adea685194524c648722c458b589327a6e84b7ea5d8ed8605fca16403",
        "0a0c40646636c924edd506c307e4ef16b2f724edc491bc80c8870d44ce0b728fe3e9f28304bd000e71684151aab1f75d",
        "3e00ffa8e00bd4ae7b8ae2301ece7e34b7b67a3fac6d2524a018be4ead295ff3",
    ),
    oth: &[],
};

#[rustfmt::skip]
pub(super) const K_POW2_2048: Fx = Fx {
    n: concat!(
        "e6843cd4f69e49eece6dc1765b4a0a7ad5d6599daa85a38e813b08afe34d479569676d0178b42517c01f7ca39af3fa65",
        "011f417a58314ad8f0e6382861bfb54adc28870f76b17d0e1b2118de11fb19c20b446272cebff7c1cd059be9172be367",
        "7bc3fb8a1e9b45125cc52cb487c443042f4cb0b0e8ad585d46b6a708dbfe5c5935111a2b46fde3a5314c9b77097f0335",
        "147d5d6e2991eb218da3b0c78000a37f18e7569ca1d6a8e35d042c5871e3d59840c23b28e0a5190df2aff537ca36a06c",
        "9cc605acaa265c55bb5d5dbb6c3c86bc0252745797a1dd601b22cda9c79118e1cf355545ccf45c75544c557eba2001cb",
        "f0131d23610152d8dc9e4fde86bde989",
    ),
    e: "03",
    d: concat!(
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab",
    ),
    primes: &[concat!(
        "f5475c1840fd8413e21d535b861c77118d25177842f842dc58a6aca9c81c0d7002b41b61e4f36868fa8e2bdaf5764755",
        "0e61ebe14cde5e8b64e901c8d979c1acb88c0407c848bff4bc6f2f6e397ac29f85987fd9b157d4a91503c384a95b9e8f",
        "d88cc5ca1be04c861bb4f95f77697c4df4bf48752f18c8391512fabbe0bf04ef",
    ), concat!(
        "f097b0ce7deb857e8373e7260b3d0a1414d593e0a15e17f73cbbb0f350619bc3dabe9c38275fbea4951d10e132379b5f",
        "0855e189ce34e02ad02dc5097a49f2e026c05e2f57e5af818d16021275f79ae2cfbbe5567562e87776c35ef36d8bda88",
        "79de07d8f15867d5a247646bd34a061f06d5bec563dc21f58a2286b1aaeda907",
    )],
    dp: "",
    dq: "",
    qi: "",
    oth: &[],
};

#[rustfmt::skip]
pub(super) const K0_2048: Fx = Fx {
    n: concat!(
        "ffffe34459124c8358a45fd20938a7ef2764c88143516c10f66932e400536c235f20e9c859f9d7208aadcb0acf62dc81",
        "5ca5f27bca8a12dc0d9406a254777b8404dd87e119b3913ebcecfccce5af19f61d6c2cad520d99fb5b0ed45507437062",
        "a54acfa3443018923da4ce385fb4a11006f7bdf9ea85905004766d10c83da68e2a4dccb441ccbf5e29d889c3ee8d7f5b",
        "c22fcc952fa23de3b674ee00e3fa6ee40505fe530b352aaf63f3bf0901b8db3a26a29cbe684c33b21bfa27ee53ff4bd7",
        "a785a59f3e5196072fdeec876306c26162db2212480aa40243a991c2356277a4a6c934355ed8c59c0d5c3494e007bde2",
        "cd60235ea62ef61a56c0c7aa5d874e89",
    ),
    e: "010001",
    d: concat!(
        "ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000",
        "ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000",
        "ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000",
        "ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000",
        "ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000ffff0000",
        "ffff0000ffff0000ffff0000ffff0001",
    ),
    primes: &[concat!(
        "fffffb40ee9ebee70971b0eacca869689607704dcaae31382462fb35bc0d6173d59c03f451bde4b2e55af87dfe36698d",
        "c0ab565a475513ab24979e76a7f1c219db6c640f025fba9f2da511c23c40e0858ae882f2eb08bbeabfb7c3a7e7de7cb9",
        "08128a26316479401d95d770b0a7e4696124682c0b21ecec9919d8a63390d2fb",
    ), concat!(
        "ffffe8036a01b42f8a84ab4867b1eeb66b7ccbdf4fafad81cf264b35a24625c720366c7b47f26d2b58cf0964c2689b40",
        "98a3b24c7c2352e3bb1c181d24fa45bd849ded43fe795eaa55a06d44e4e008cfe9d45cbdf669917dff2dfc3354682570",
        "d0ab682fb86c3ea7a0666d81396313c3017772ce1887a123167d8e7836ac4d4b",
    )],
    dp: "",
    dq: "",
    qi: "",
    oth: &[],
};

#[rustfmt::skip]
pub(super) const SHORT_D_1024: Fx = Fx {
    n: concat!(
        "ca888b59d646b76d808970ff19c1c02af99cfbd04c5366a39e1e08a63ca934085b304aa38894ad8ec157659bdbd3928b",
        "9b4a4f9397cc901f48258e0df57f38fb9e754b06f14f02d2cae3b8bcf7d8780f2f75362577903359b80168c3a5ec9f44",
        "ad6b14478149e005ece6ea4af5e9f8b4994f71558bedeaf49ecc07cab3849063",
    ),
    e: "010001",
    d: concat!(
        "060df1837f685365b1c91a8d417f43c49248c7d616f2ff74f2c6af7db686f4fc5015d28d0c8c555f845803c0b353fbdb",
        "3ff7bfc22e15de6a2c933e04dec1fc67293a50d50c68ee21b4e7c9ff529ff09d437e1fac1a894bbe814cecc46deedc3f",
        "8ad939b6f55ab4e7baf9d67e9b550c797dde3701",
    ),
    primes: &[concat!(
        "f38b7b20f52b5434479bf97b2f97036b8b8871a23f0a718743e9f26a036fb2c4b41433a7b5a1682cb897c27abd33769d",
        "6955e668c391d7779d15b457fcc7d2d1",
    ), concat!(
        "d4e422db0361e6429c12aca2b9ef035322d48790c8573b1855f9f977b9bd562b22101452cc7de2785a9be0cc13bcf2b2",
        "afee09a2651d1f3264738afa19f534f3",
    )],
    dp: concat!(
        "a7ac1fd950f1c3c73a85e7fd278690943a3c75ff7de772c1edbfe36599780d5bdf9f08f12ddb321d97f8e3ac1d169153",
        "4e72156f8b359d627c83b4e5dee2b401",
    ),
    dq: concat!(
        "57f78c8f82ee48feed0eaa56f30d580a5a32077243d6078d1eb993e36cd4576eab3c89a94ce6175633da8520ce671cc1",
        "c9004aead76d191ef172ecd23b379f11",
    ),
    qi: concat!(
        "914280c2f436e33b5817c7170dc218b32909184fdde1abd276069e41c2f1cbfae740f443add48de2684418e474356418",
        "d16dd83d9ceb92f6897730edbcb765b7",
    ),
    oth: &[],
};

#[rustfmt::skip]
pub(super) const BIG_12288: Fx = Fx {
    n: concat!(
        "efcf5c0cd10c24d28581ce1430254e8b6d85f0afe0991c4d77638e00d3ad8f689e9a425182f0e45b8da5bb72b270f6b5",
        "cdad669646b70985e13ec90c471e0a710fda5fe60532fe52fda351161f3c1f0ef4968460610f1645a02eea53b6f7000e",
        "584a246c3650a5dd10c0798d3aa7a3959862eda2a5e1e211eef4637d7285ec4bc7cc96a0507fe5b40fda511d5e244820",
        "37a47cdf22f320b084ce82c1c050c3163d81a36962beb4d9117f793763719a0756a9cf47c426a4ab62133c88cfab88a7",
        "4b1b1e4ee2b505c70cf07400a7d19be558c54df46d4645fd1b85360e2cf6accc53154a67447e02c59c2895e9baa474a8",
        "8e7d447cad16e9a3f4ae23c1dfd35decc51d5cfe8581ead0fc780f7cfe61729f9e27cd5bb1107829cebc89ae0ac6d0d8",
        "0f74209bfecac9bb7ddc14762c1fec708b879f2beb0425bb716880c175e41898bd0200520b7562cf050df146649831d9",
        "32bcc4a810d16dcf68227804200ec316a6ad6f273550bd2ac9e568d01a707b4508a2a9f6bf7294abfb7f8a46e8bb7ce2",
        "288a4f1b310bfd8b0066733745c65bc0b24e96c19527f07a23c6ee41b8ef6f241602cd87531e845240f10743d7c787ed",
        "6dfa965905989b7b10872a3de89c3a095dc1b195e15cf22983c500ddce908cc77c3d1b9854c57892df88ce82406f0a30",
        "76695691ed6a558bb7dd8b60192fab3ab9f40f2ccc72b4a0cfb0353ae72cde054d85d665b808234c8822ecc4249d9e86",
        "fc9f170479f7c5a90f04b49a74cee1f16a5048a16e74258ccf5cf719aee74462f9bc2ef60f4fcdd82bb0965382a4b362",
        "6e39e908cf8dbcf9a91825a51e4bf3ccb53eb00751abfc8ccc406a74e7a0f3e2f43a39f42a76a6633df804070fc8a22b",
        "1f7349d052cd0eea68e86ee8d9066264732d6e1d3c7d257de21d2f03102e6274b3cdd4f9e14f3a82a31e672ee7940fe8",
        "53effad0f9871e27073182f5203ee16a4e428d38273dc3323ad0b59fef446b2306e38553081052ea8bb845c1dae2b833",
        "ee1fb62ca90d3c629465960e69dce7abe84051a07d5581bc9c23ae856ab9ea34d60d7f41247d00660d026f81e41cda98",
        "8041423985d2c5a59e89bfa269df81fd9a021f6a245764dd174596edd29c0289f65dfd78f24c304a3bd8eeea11df2e3f",
        "318dba9bc79ed3a48e6fc957a3a370c7f310a3a2797b011e9b2ae9eef47a99f2ae03904ec844988c1bc41781cbba94ac",
        "d212f8a3c80a15a53f30443dad7833b0ea0a379133788d3c243d52a0dd12e7db43bac577036e09daa332c26e98800334",
        "55eb28b0f35a1888137e73766882d20b2a2bd6f22e180a9c868e04d5207dc7762df79ed86e85a701889c47df3bcba837",
        "fbbb67adc906c5f6533023e7d741f927187b58f6f55137115087d4f166da5fbcdf3120142aeffe86d0f56a30827159ff",
        "2b8197f2772d3a99032c8e98642362cc240147075b6481a3ca12dcdf51deffbd54f3f40a7a52c6de8a631efa9d32d31b",
        "7edbefaf03e14920a47492a53d10e8571df039d6515c3dd03a64338fa176473db965b3ec283cc4ef5de3b4fe8778d651",
        "3ce20560a5fefa02088f4591ed3b2a0236ab0610f4551ec54e8b6b4b9d6dc34ac75e885a2422597b17d9ae9804dea1cf",
        "3c24645bd4fa68dd11a715e165e14778a4b08cbfce8a73f0b381122fa5f3e4d8810746420587d31ff1be733976046e85",
        "20c3b2fc561c594d0b618442ac66f65f6cb48c9298f52fa99267d828d2e13af51c4fb4cf9e8fad93082e4397f9b1c631",
        "8c8b8b65d7c55e9fa5f11bd434c618bd2a2b78e9070ada0773bd670a4e812415ddec4e112dcfbd2d819084fa5095366e",
        "1c0f92bb75426a9186575f327882460f64a15bdec0b4756adf568de97319a15ae1735c902b5d43d968d79a2b8243bec1",
        "c6ef539a913018dd944630265931b7fbb29816f334c385307e75ce7355843a42f20e19949228bb63bbf8e4502ee135cf",
        "4b82b3501e49ee00a82b4c9366a5e3850739ea60ea08bae554905ab802969ca351c54628bac3009dbd9749ffae5b49fc",
        "c3c542d45531993cd7987c74067806493e1cafbe1bde4afc13ab6159fccf1d7109b8e10bead155a94a0b61a14cb5d496",
        "8f9060385d9f2ce9e61ef415076a82af28a70ba04bcd69f327688f920d4f01ed19f3a020a95f54dfce4495c86c0c3337",
    ),
    e: "010001",
    d: concat!(
        "043f1741b0d7f6b4f5a1414d7136cfe7bf263e8756c24f527dd938f401cb927d0745f303af7e6584cb82d2496b287ded",
        "e538fb5690e4ffd9ab8de9907a97e9166c71f0fdc93cc86d1ec9ac0f68b92f519bfa2858ee8f0e55684b3c62041ce696",
        "da7061a9bae27db566ed0999fb1e69d2a5d2a6a3992d614bf0ffc9dd38506fc93dbdfd32d48a173eb38329a98bf7b781",
        "3e8afe9d12e8dc3cd3f53632891dc4fe995338da0e621320bee31379ec1c605e5de5fee225f28b3aefaf2884c1aca76c",
        "52f3a57b3f1f767d3a58edacef4bd26762c587a65ae3022d43b5fda98d9946a10d9d946634bbc87fc84e9dacf85d9e25",
        "37f4b6e840466617bda6f1c2269cff0e48c546d6c8f56e7b89e4f45d41c1e6fe35963dd8304ffad8beacef013276a7cf",
        "13a2fa4ad8ddad69d1063b24868e8028d407b0455e5181fb8a3c0fff9cff4f8230e29eafd53d1c654f111aa324f7def6",
        "1a246695154b281722a06da0a112b1d8ae55e6e07a5cb624d2536a22393da1a92cc8789b0273dc77192a7e7fd7f22df9",
        "713f55bc450791d34acc05a1466e874467c3e57e830e247f7d2fb21b5ed37a93d881ef32c4c187154fca14d75a3451cf",
        "5e01b074de190033d32c998e6416941e8357013686b9971e2e13a87ac50421420d0ca5f6f2155717beb694f5907f86de",
        "29d29eb251d26eb65d28a2a5ae7c7e1b399cbd420d52c0a912546bf4e190155461b58b80dc9be4482027022b4cfcaf88",
        "7363bbcc1bfecbb4bd2bd7a8de85a5519990d760686ccd176bba99338eb9d0a7b205678d7ae2ee61b41059f11ba09ffe",
        "8fb61dcec6a21b650e5dfb98ab6b2be385981914e018dc0d803669cc2d27d7f9be5a639953c12b1c19c65107f0fb1c08",
        "087409ac1333475ed641bb690b22c64e420ddd63ce24e72b8dfbf74fa61334321dd6f8bcfe04e1a3db9097c2285ea253",
        "7a5d0703794fafb480379bba8c7a2092b9d50adc2231c1499bea0335544ed158daefdf7603700a8fd5ae8b29ae1f12a4",
        "f4c401fd5377050937d87eaa3daca83b8e8ec9033f04eb19b4681b588875c7546d2feaff73ce74d9d9c41fc65c8c3840",
        "af4a2ed941787f9cee33781679529680fbd447713b0be32aca1c22809c053f37acdd42ce2a82a90179a19b1d0073c769",
        "a513f20f70a6fea2d27a4fb951db57930b52868b8474f25ea2dd6c1310e4e8b8ea546145c2fc29a20a048c8e9c20a1f4",
        "2d13b4c82d323fba20f80711acd405ae4a956bdc352df4d4c7f193a720f1b22f684da12871f7a23d9feebc0d2ee930bb",
        "8c0cd3af7c78de9ecc98a920025c3de487e2aeb9b4d45f8981214796d3bc38b89e4f91ffcee3d60d11a01cac65262c32",
        "095c31e4e313fef4821c5d49a472b92766530eb39494518ebfc921d3fc12f49ee91e2fd0ee000e0da4562c8e224dff23",
        "2af01bc5eeb7d4d9e56fececd0eb327d781e4f668d0f3b6d64b7acdac435ef642a477e8a730cb72f0b9731234610d51c",
        "f75f99dc3ae2bdb13bb4217dacd34985283ceb5ee7d8800c74c2c9d21e3f149a4c8d7ccdf310877a00c36f73539ed9fc",
        "8a84596920ad7ee883ddb59c7561ce25668e24a9a71b4cf92602d73287a1209ae5c579301e253ee2f4e9e036a78b031d",
        "676d223f064d0b86eef8dcdf4816316e32e1c1aa2e603aa89bb40ef7e90976af27986e403f4ac7993e9c2451d93d9fcf",
        "aa7af32648ae74bf32111795d9cce73db3b59e669d3a4f6795ce970b782cb3bc26d18b83e687e0129c928602a26a9f0c",
        "16dee759d52350d4a2bedc8485606cee0125b525bd491bd97ed3c70f86aa5b6c47e7e897346c625d6bf768c29a2a073c",
        "7c4449750cb6a2f6569606ef9a45dc888434888b37bae709a5bf838f3034e6b1ec1396ff48a7f8d40a4e63499cff63ab",
        "a95a32a412053e968af8f172ad23861199f83da4889c25d526607666345f464960226acade64fc2d1f7ace1c486b70fa",
        "3fc7953d301492c76df38139ef5eb7c09727b71ecdfb0d25bcbdfbc781e630815401d6014a95ddb998da7dde9d854bd6",
        "f7eb43e12e9c285281201153b5c16513dfccc325c9a070f780d4ccf7e100a635eb857f7708a8bebb902a3feb30d54ac5",
        "fbb0dc9da7befc5a23c3ed9eb470818ff6daa941802369ccba8b02d64433a8e492ca33334879294cffc3c3759c484105",
    ),
    primes: &[concat!(
        "fa714ab7785d0a5ec7d0831767ffab468ecbb3a5f02943a18940482761b789d632c3373e92af0d7eff6797459a937e09",
        "1945780f9f1037f828e773111334af1ceda8abf88b8c858d2f994443fc07e78869849b28a50f74adc3cf3cffcbf900f9",
        "c7557402285c57a7f3b4f51fc1bfdb4f23498d5700a47a8cc741ac6e9ea50ccd296bed15f0e0b36ec2241ac19add6bf9",
        "115796d0d8de44de30080ba9d0442d5fcd9b4f13722fd2546ef3a15e7128e38d18c7156c8d3de0f24fba9e18816c13ed",
        "ad42770cf56aab489546cd4edc24dd0a0b06207adcdeba8df878df9d1e5c2dea5dfc0acad9801bf56593d959a60df852",
        "d2eba68a5c3ed9664efa989a84e200505b02b5f287ae6f6883344c020bd6003b71b06f0eaac82537ea2eae18ea73c012",
        "522d66dddd479f97dfaf413c1dbf6a58756d6db91fe8ec4cb23a67e995f5d1d73fa63115209305406e0005a1a60b5cbe",
        "54fa1dcc1abe07df03c51f2fa88e824ad9e08aa44f96ca769364ad5adb149e8794bbd2b5ed3a50688670287808d8439f",
        "315348ce298f22c67fa98c5d0f9c02015b6a7c7d19017de7b9e5e22494f8a517a5af0657e88e4e75b2f16e91487a4fe5",
        "c67bb6f39d0aed72a1f4bc34a59b8394e9ac02daa1e2eb1d00002c28344679816527fcc7fe4efb1b7725ad882975ebe6",
        "94c818f28f13c2d61bf2269cca7fefa72a479e708cea4f55be687b940ba2c61f6dc27060cbd1098b99ff4cad30224dd8",
        "9d72a54b6ddfdf6c864a6cf446d2f4d4010d6caa1541af2d2e805a2e86d1896b58984c0798dd86d29ce8ee0c524eef1b",
        "a07e709f28eb3e37692a5fa72e4730a73edb656fb2a68d477d6ba5a0893a1910b2c68d3cee1e16202d505efd31de49f9",
        "239b05e4780cde41bcacaf148504cd4136ff5a3ce98e1ecfdc86cbf07e4b58afe4efd4f9ff0452059da6e28e41fe821a",
        "cd2de1567ea1f903427d39ecc51fe5f05b273733bf36861cac2714c34b0b54eebf45c2d526ee6d15a92199198fcbc2eb",
        "611814d1de9bcfa4bcc9dd18cf435686a0340ae903bff3d8a64da30ff6037fe20fae0144c89f57eb0052ae0149892855",
    ), concat!(
        "f521aaa4f2454ae6426558caab2ac4d4c027079d4578888acc228300900729a2dedcb1d6d0d13152c2e0940fc552ff6b",
        "ec087a45da266c81afbbb0e93c213b92565953c0a677829bd8c0187d6cb4f5bc34fd39b8ff283594f66f281f3e054813",
        "e04d443e5c69ed1d046a6cda388dc4bc296bf81199b3177c5861c3613588a1204deb415da02809eda92ae504e7ef3738",
        "72b5610e100989d6669d66e11cfcbd6d17b1277ea72756dc67b9fed954535b111d16e122724a1a58f8de8249cce36b36",
        "a94e6b5efc3999f5f8d69c3194911ebbc66f96faa7a2a7f48b26fa608c3a8a16f259d3a2421befdedf581aa498a3092d",
        "b548e8af2379e3f5ddd10a3bac4b8d5a3b1728a9134a504d1cf0f839cc716d5762bb73ca282f24bc9fee9287a6971b76",
        "7b6b4fd4a043b933c09c061ed28f4af07bb69cf204e93fe0393f2cd7553f3225416eea500e10a5a56608093282c0d606",
        "d3db204734c0df29cbefe06b17f222df775ce8a9e8cea2bd7915ee477db569242d26315ffa29a7bee57ee4c0da043cc9",
        "3c7138a30e8f997a47796f747697e15702b17b97f5bf70b8b58418ff7be327caf1466a56f793f5622cd8f2210ce5c3e4",
        "e2cdbf1931ca67d95996c56b95769ee3023ee3e3f203ade7f62f73f5522172d7a20b84f963328e6719a97ddf303f0f30",
        "677f038ca7a084f767ea29f6ea1ed3bb353a26b29e568ec08f380beec429ae3a878138e13dcc3b7381b09acb52d370cc",
        "4fc9702d0a6ea331e4f27855f8e3c0540aff8794c9dd26f5ef3ab9b25f14d3b35cd82e3b3854651dedeb73faf268eac5",
        "5bf7572d1da37718f97a5b55ad3e4f0cf891df8eb3ed7164616a2ae1d94f2b17056b4cf7f8c83b2252c8607728bffe53",
        "10e3d01abb232c33ac878298ab708778e305ab7d6e41ab05479170731997d53561539e98d1c502c259ef95315d61aa27",
        "80f68062ed89cb893a8958db8112ad06f6738d602af898a7dbec76cafb53ac96a5059886d049d6f8aef656b770ec5c9c",
        "3061107f742c435297811fab5bbb859dafe871f4a14d564e7d311ebe158be69533cb315661423051c548a8efabc0695b",
    )],
    dp: concat!(
        "85521a3c614ee65e5e7099d8b3fc5ee948cb17ef9651e136f521cb476bb59122fe12fe2dc958770ecc581127748a5fe5",
        "e8161b3bf5a964a22ee4475527ac3c2c6238109457758f0301fbcd63839f919a04d21ae72037821d9ec78be980642628",
        "d1fca3ad225f462a9a8a1293bd48ad2f0bd1f3f404db8a81b6f137220c4240f656bea58fb0936df1e057e80678b2b6ef",
        "f853706ded852594426d8607f85ed2e8d543806d11b4737b8f35130a7ba310bfe418d746da49be9e3fe350962b0fa5ec",
        "38f7d0f88d0d23f197c60135a1ebdddfa2ceb82bafb8c20721e6f6e3656e1ce34ef505a9c6ef73f2c70856046b69b470",
        "22e85fd7f8135d1821a335e9cc23a397235be6101e3ab60425148a01ecdb17748da926f5dfe47c2baff6f9a739e834af",
        "8c1faf4b1ca92c4465479eaaaa0b644982f9a6178eed281e0c231b7e35de8ebecf9b6135a6099e1a1674dc8a99222355",
        "0f57b6d518c760d94fe078219ed17e7aea51a67ca201dbf613b0dcb8293868cc3459686a80c73256f27a7290b3e4acda",
        "ea1f33facc14eea64cffad413d3607bb413706de719961b522394691c2dc3ac6c3e4d0b3ab9156234207549cf2c06a18",
        "1ff96c0373ee854928fe67d27ef6b2ad6b57ae8d44f0cfc8b85f5f2267f1bc6d2db483d4d384a8188eecf7dc2c762206",
        "b5dd6faa70904c803e90420de59f05ad2fccc0839a00820b5b39b3cfb4020b06601fca433d3d229fb6733a1658316acf",
        "8dc1a24ced48e85f957db952b1014c642fcb3db5ad6b321e134b30b6e3fe57f155507de8ed6fc07e0e19d1dfad5167e8",
        "851fca44703c0afae47932428558508637e803afdaa2df42d7799eca3f433664b5470d990a09ea2d66f20a1f2f94ee3c",
        "3ac023fae40db5a3b915147f0ff0e673791ba6a6168f19c7fdd5a46b7a5011fe51197b7f3a4aca7f42d5bc758e9c3616",
        "9e737629dd6fcc67f7d54228d12791f8ca0dae4d55d568bf8ac5a33ff38b2cc38bff4f20b980e3814c701e58853c2b9f",
        "b22867acf19c70857a1adc2080f58ff24b066968721e956917deec976a97a2546d946c0879e499a0f8a30b0e945ef7a1",
    ),
    dq: concat!(
        "b1022a93094ef812e5870162f7cede6b3285fc7d9898bd205cdfdef11d0fcf0509211c5a1e57b0e22e4eb51bde455ca3",
        "b5c1396a0f6907996e287e4b2d5c6203fdce6b28060cee875331037e2e6d4db5261e64fc2d63ffad1d768ee66086b7d1",
        "827ac8f8af0ade69c1b287ffdc2ea30dac6b86aa4eee7fdb0e8729ea9c19992016a3f683810ee87c7157c42092caae79",
        "587b9925ea76b8cdd5337c02ba47d7115bb654eaa411482bc7cb0b382c2834ee5aaf16cb24f455aa41ab8b31777e1101",
        "5ba880e80a021e26fc151c9cc0c73a0625f896715173a70c731f2655696d2c21fdc6d787a76d3cfd17122bcb075d5357",
        "6a3cc7a91059083f967948866697f7ee5c15110b661e9775d79c39e2a2ba955630b963976b04ffe62526c530a71f1e79",
        "a40d8d8be05e86f1d3f7d68393505db0e1e4afd823abbab05326475f06f3a76637a5bc152ad2e28a58ef1c9518cddebe",
        "f764981e52fda3282f577c1a5924440251d3093f08198e727b6956b2d1179a60c1297f25eb23013a5bc611b120bd4697",
        "99c9b838265f9358351c7f5afdf816841a31c729a80f217a7fb86fc4acd50efb00d6f41af0942af145a932cea2dd9763",
        "445385d6cf9974fc02315945a29c1187a32b7eac2f2a70fdbb4bf0d409069643178471f513a88223f8e7e738af4219d9",
        "be227d91a7c9c5ba519349d23ea51c07671c22ad80a0c85c4c0f10aecd7fbb8c102543c98232640bb86eaa987faaa71d",
        "21d037ec8e47ee182d56d9865b3f3ab6756aa7a0cd53a0ba9e912d5e9c4211ccc71263efe77129c33ef672bd972623c1",
        "77f3574400cef5455780ff4b12da9782aa4bcbbee436655732f0d31e5b294bd847d57fb2e036d65ca6a282e608cafaff",
        "4886f8d314a705581b118f40672bcee78027abf9db10184aabaf5e1fff2f208a77494690db8903c10be87137405331e7",
        "6cbc9360dc5e50573ba9ca3c572c013db1e12709767e24ddb1754322b7f16803300ea661532ebec8bcaead57b1773c38",
        "9cc6ba7f0e8897e49ffa61bfff719dbe8c33b17610b423ca71a472aa982c79c8eba9a26ad9b84de3fe2dc5afabba3959",
    ),
    qi: concat!(
        "04f3dea27086c099b9edff69f262773495f73ab99c9218e1523d47a67a73cdf63b601ef36ce1ddf2a07748a4db1bb705",
        "13866f84a01dc2a85152bc45a7859c626d5f8af39319841fa03c74eecdf710b5f99c57e1f95fe65cf9c31b223e43c526",
        "0e0631ca37de3631217177e0ecc0ee4b5967569acc8641dd8430afdb71b97a9c17f9b4aaa63e5475b6323880068efa8a",
        "c630fe2f640b1304713c4fc7c905bc2f3b4c7d0edbb8a2b7a5f0bfff9d283443a56347493bab8c9a3af8588ab1e3095e",
        "93f653f10ea42b5f8bc20a1a457bd35ea73cee71fe75e14d8f45427782672c87e87875470cd13f7270bc80c3e02c5136",
        "b2dac46214ea54c71c6708a4a4fad222e567ac7d72c5ab28729aed129d60a71f2063d32f84ab8940c6eb1dd4bd04ca37",
        "89efcc391e22d1523bbc54ed834d089c22f78fc90587f5410960124d99269c60e331cd5d68697d046d4d1d5e3ae784e9",
        "19d476c11a366925fca371a249351f4f1d9f21fda811477a53b14b145784190a8d9d8bbbb21e7c560a354b27cfa6ef46",
        "568c9deb92e45ff78ea3f8175cc7399326bbece37a63e9381f2105edf1fd0544a3a294783653e58ee13184e7b6a46df9",
        "c7659690ff812dd935e81761d70d73a3f650454f5eaa96a7a0fc769a51d219c150f6cc40ce8eeb02b631276705b9c52d",
        "15cc63a699232db55409ee051a0fdf52af759a1cafda73f27d4776d00c87c4e211ec38575bcd106173798ce800948767",
        "fdacc49f6ae5c223cca7312ae76400ed111fe2dffbbdb35f6cb9d6b79dd7523803d395a959319249f201acca0f8ff2e9",
        "19eeaa9afb1f6939877ce43417c7e8e1ab045b35ea025b30d42e91eb60eec3b60a2eee348d1ce14362d1bc008567dd35",
        "52398737831eab1b60b5fa8f12619d9b0f1c50c28f854ab97257d7324e0aeab19d5710a8d5140b3642e0420d0b2a7c2c",
        "676ab42ed90298ce6f3fc402b10f87a6a216a9dcd917a37502021423620f7c87fa592f7ae75190a611aa4703e8909333",
        "5ec79a86ab32c681db504c527dab417e6ee38c70c93386bc69efa9e7583374fee6ef9f78d49a49a4b8152a562dbd3d7c",
    ),
    oth: &[],
};

#[rustfmt::skip]
pub(super) const PRIMES_U8: Fx = Fx {
    n: concat!(
        "ced86e0a646550439ab36f740721c04c64b82e9eeebd51f5b2421269ed960a040b1a3fdfebca4483391f8b711b662332",
        "31fcac13dc2c61012350b2fded45a45d",
    ),
    e: "010001",
    d: concat!(
        "d8eea9a03b86c523f7dc99694a7adb9514e7b9c1a9f754f32e41b5c1d3c9c521207c5d55c34951a4d4e22b4bcbbd501c",
        "3b83c645cd1d90c1f40eacd0e9",
    ),
    primes: &["fe69d66235b6c397", "fe1236ba7ea3010f", "fbb7827b559d0d8b", "faa5cc05fbc78363", "fa01f1bdc7346d23", "f588ab7eb99f5967", "f40a5b4aef9fb937", "f3f71b2a8a6849f7"],
    dp: "a2316d387d50000f",
    dq: "dc3032c80b89ff17",
    qi: "3e7cb2627beecd29",
    oth: &[("fbb7827b559d0d8b", "d1bb8fbed010f20d", "c9f0e58fd76d7f44"), ("faa5cc05fbc78363", "bd64e49aacdae043", "0ef044b74272b72f"), ("fa01f1bdc7346d23", "cd16bf3ad1a9be45", "e81f98b4e43e4ce4"), ("f588ab7eb99f5967", "8d3398b45b1979b7", "cec49473de55eaff"), ("f40a5b4aef9fb937", "4caea86b0e8aa0d7", "4e2fb7499d8e6009"), ("f3f71b2a8a6849f7", "1106e8107a047955", "b325dcd9b8c7bd10")],
};

#[rustfmt::skip]
pub(super) const PRIMES_U9: Fx = Fx {
    n: concat!(
        "cb1c8b82d84659fa35671abcee7d03ff9ae8bfbf8ee4d1c38e67cfa39aba4eb80b04c6ed5a0509f9d4c21ad8091b76a0",
        "463b929d983754136226edb45b205f15a62307246b5ad99b",
    ),
    e: "010001",
    d: concat!(
        "4cea63aac65192aaa72d11ddf4ade8a502e2fbfd3a3300c4b84e2c562b5f2823bd9213ef188d724c49e9fa46d35f9b56",
        "c1aec4529d60edbf0bef8f4c2d70eccd51727e891f",
    ),
    primes: &["fdcad7f26a5e5217", "fd57563faf4b242b", "fd5127ddac491637", "fcd9dbeb15c4ded3", "fac7bbb62efbb403", "f674e7761e35399b", "f5af8bfed58a03f7", "f507ba784a4afc33", "f4842295285274bf"],
    dp: "bcec8d08862a248d",
    dq: "b59764bb416b1b01",
    qi: "5e4714cb6c8f05bd",
    oth: &[("fd5127ddac491637", "c641aa0dd8352b69", "57ffa6323e9354a6"), ("fcd9dbeb15c4ded3", "22085cbe5e96b9fb", "5e5128dd6369eee1"), ("fac7bbb62efbb403", "ce27b18d13d480e7", "0531e4063f89a9ea"), ("f674e7761e35399b", "7066569daf1f351b", "218c7549c7837878"), ("f5af8bfed58a03f7", "bb1d44b903f74647", "2e340b305c1ee842"), ("f507ba784a4afc33", "ba69c5c86c24fe17", "1d2f43ff94e67724"), ("f4842295285274bf", "321970cc86fa7e19", "019fcaa18c16a561")],
};

#[rustfmt::skip]
pub(super) const PRIMES_U32: Fx = Fx {
    n: concat!(
        "745b0f10e1d4c0a44bd48e6808dc99d1f1065f8c118506e5537e6ba28a7d781d620639747cc012352d99e3cdd36576e8",
        "c5d0da3ad7d043e794f18e90d1eed0f78325457b9a8e4f974552c237196ab35edee2a78460854b58ac728aeb61148b22",
        "e3462df28d759f7f32fae110546b6626a0148abc961f5aaffbe5847c87850b3989d869e1a350c29d2743cfcbfc525a4c",
        "749f5811b61ec382d39f4e9b836d84389424c80a7ef340a2a453a01de922ff737204d395ae4cb32cbb79c1defe3a1409",
        "3090d67455257587bbb89cc55c5538f4aac4d2306f6bf4278cef7a83bfd24463e05f8ab74e92b181b1384a4e94256798",
        "a9013dde58c0ef3d124b49a3d318c255",
    ),
    e: "010001",
    d: concat!(
        "0124a68dd810c44d0005ec415301345661f35d925b85e4f796a7dfb59c019467da6fd319b31cb59062df134957ac8011",
        "fe12da8d0099a4d3d0910b5e5780997416d6fb76ad3ded5e7603979917510917e1f0c6d3ae205e6bfc4490b7f66cec7c",
        "45af081b512a5bb52f5ad7e4601e3e3a2ceb02679251ec4a35ef775cfa2ee416c2e4f844524b827b41054dbf600da768",
        "0a32f47d683d414950527095a4a63f5c459d6cd1301fa85cf8b8945d021859ab4cad9123bf2b46119021d51d7fbaf2e4",
        "deea64e26981c2e49246fe1236b7ee5f7c02204e73406f6fff8be38f572e0844f7766cfa717979c25c54f75e445fc7",
    ),
    primes: &["ffeb42c282199c4b", "ffe75da2ff906dcf", "ffe05d59877810fb", "ff896e116cc8e9db", "fd7535e42750248f", "fd3a36a443f7368b", "fd152abf022001fb", "fcd18bac7e2c4bd3", "fc86354f07b6fad3", "fc349c7da5d12cc3", "fc2c7627e4d13687", "fc27917934d2d3cf", "fc028d4c9773ff0f", "fba075df74ce0243", "fab48a3bb43464ff", "f9f8ced5021e0217", "f9864e61e5288147", "f98582b3a416362b", "f93a71644dc0a3c7", "f8f107da2fd32c3f", "f84befe7f388d8fb", "f7a9d05ded85e683", "f750ba8774c5d9c3", "f74d90b720e50ef3", "f649f2c4ab0ec293", "f6164977ce88149b", "f5123553043bd5e3", "f473833626f45d9f", "f3bb447dba822483", "f3b35ff5bec341bf", "f3a542f62fbafd53", "f395746277fa629f"],
    dp: "17d7f97e59d4bd05",
    dq: "d100106cb0972fe7",
    qi: "2a482278f49426a5",
    oth: &[("ffe05d59877810fb", "ab9c1cbf98fdcbd5", "77be69b526a09c86"), ("ff896e116cc8e9db", "0e2461f60eea339f", "7f379ee7ce2f1a2f"), ("fd7535e42750248f", "dc6340db047c216d", "687ef9ac94f617ae"), ("fd3a36a443f7368b", "a223e316dcf9eeaf", "027fcf6dc38438f1"), ("fd152abf022001fb", "a4eda766c4e6c103", "897e489f3e1a77b5"), ("fcd18bac7e2c4bd3", "56c81709bec5b5c1", "85a732897ee1cece"), ("fc86354f07b6fad3", "60db553d1fd76633", "294883979003fbdf"), ("fc349c7da5d12cc3", "fa3f29d7f2a42f09", "668d233b952ff674"), ("fc2c7627e4d13687", "ce782ce9ef0c6923", "5b99a7a174c2eb78"), ("fc27917934d2d3cf", "a95a29ea2e002b21", "874c47c674361769"), ("fc028d4c9773ff0f", "76deb949b472d98f", "8f5ff7d0f178da0d"), ("fba075df74ce0243", "09d33f27058991bf", "74c342ef1305b99c"), ("fab48a3bb43464ff", "e2f0226141125c89", "498ba8b74a540bde"), ("f9f8ced5021e0217", "943a53fbbfaba7b5", "4cf602fff3acca"), ("f9864e61e5288147", "19c1c863889126cf", "78ae416768f61cb1"), ("f98582b3a416362b", "5a86eec98011b2eb", "1bfbffb399a449f5"), ("f93a71644dc0a3c7", "18af3429e6158d63", "db4ad927f749f547"), ("f8f107da2fd32c3f", "dbc3ed2ab10dbc01", "063feedbda89e1b2"), ("f84befe7f388d8fb", "f5d390f94fb73c43", "91050e06c92a05e6"), ("f7a9d05ded85e683", "bc0fa9d6b937754b", "8913e18f070643c8"), ("f750ba8774c5d9c3", "5fdae94101108233", "af39023067d3bd70"), ("f74d90b720e50ef3", "f665b8e74d060c13", "4ee2f4ceba8e9b14"), ("f649f2c4ab0ec293", "cf07664d2fc59e85", "e6ac3b455eb8d534"), ("f6164977ce88149b", "bd323155cd11ce55", "371ae04db58d9e17"), ("f5123553043bd5e3", "9998dee8f8075487", "b5e9da153335f3f6"), ("f473833626f45d9f", "c301b745a6d3c02f", "99c3d658cbc552e3"), ("f3bb447dba822483", "aae154b7c19794f9", "df19886e78c21792"), ("f3b35ff5bec341bf", "99c69444b32cee6d", "a2e1b77220bfdc20"), ("f3a542f62fbafd53", "3fddb316cb5e2da7", "295c62e9744f145d"), ("f395746277fa629f", "c7b439d65d6d701b", "d621925abc0c9653")],
};
