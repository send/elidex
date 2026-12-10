# rsa 0.9 → 0.10 の移行 (Dependabot alert #26 / RUSTSEC-2023-0071) — per-PR plan memo

Status: **draft 8 + plan delta 1 + delta 2** (delta 2 = focused review round 4 (PM 1614 の (5) の review) の IMP 2 / MIN 5: D7 の e の上限の式の共有 (`exceeds_max_pub_exponent`)、`decode_uint` が上限を測った slice を読むこと、`from_be_slice_vartime` の tripwire (T-trip-decode)、RFC 3447 §3.2 の cite ほか。re-review (round 5) の MIN 4 も反映。§8 の delta 2 の行。PM 番号は未定。ratify の後の delta 1 = PM 1607 の 4 項目: D4 の crypto-bigint の直接の依存と pem の事実、§5.2 T-normalize (c) の差し替え、D10 の `recover_prime_factors` の signature。§8 の PM 1607 の行。delta 1 の第 2 round = PM 1609: D7 の精度の正規化と X13 の削除、rand_core 0.10 の直接の依存、D4 の証拠の差し替え。§8 の PM 1609 の行。delta 1 の第 3 round = PM 1614: D7 の成分の長さの上限と e の検査の統一、review iii の MIN 2 件 (I1×I8、§3.1)。§8 の PM 1614 の行。draft 8 = draft 7 の re-review の MIN 4 件。draft 7 = Step 4.5 の re-review (PM 1602) の IMP-1 / MIN-1 / MIN-2 と PM の追加 (a) / (b) を反映。draft 6 = Step 4.5 の re-review の MIN 7 件と PM 1601 を反映。draft 5 = PM 1594 の反映: D10 = (b) 教科書の形。plan-review r2 `fd63a120` の G1–G4 と MIN を反映。実装前。blocker なし)。
**実装を再開する前 (PM 1614)**: M1 → 案 2 の後 (PM 1613)、実装を再開する前に reviewer 1 体の focused review を回す。見るのは次の 2 点だけ:
(1) 成分の長さの上限 (D7 の「長さの上限」、§5.2 T-normalize (e)–(g)、§5.3 X32 / X33)、(2) e の検査の統一 (D7 の「e の検査」、§5.2 T-jwk-private-e-cap の pkcs8 の case、§5.3 X34)。
Owner: CI/tools (PM 1577、追加指示 PM 1580)。
Base: `a15f483d`。`file:line` はすべてこの commit のもの。パスは `crates/` か `docs/` で始まらない限り
`crates/api/elidex-api-crypto/src/` からの相対。上流のパスは rsa の tag `v0.10.0` の tarball (`RSA-0.10.0/…`、
2026-12-06 に読んだ)、pkcs1 0.8.0 (crates.io の `.crate`、2026-12-06)、crypto-bigint 0.7.10 と aws-lc-sys 0.45.0
(local registry `~/.cargo/registry/src/*/`) のもの。plan delta 1 (PM 1607) の rsa 0.10.0 の `Cargo.toml` / `Cargo.toml.orig` /
`src/lib.rs` と crypto-bigint 0.7.11 の `Cargo.toml` / `src/` は local registry のもの (2026-12-06 に読んだ)。PM 1609 の rsa 0.10.0 の
`src/private_key.rs` / `src/public_key.rs` / `src/algorithms/rsa.rs`、rsa 0.9.10 の `src/key.rs`、elliptic-curve 0.14.3・primefield 0.14.0・
crypto-primes 0.7.2・rand_core 0.10.1 の `Cargo.toml`、der 0.8.2 の `src/asn1/integer/uint.rs` も local registry のもの (2026-12-06)。PM 1614 の crypto-bigint 0.7.11 の `src/bitlen.rs` /
`src/uint/boxed/encoding.rs` も local registry、RFC 8017 は rfc-editor.org の `rfc8017.txt` (どちらも 2026-12-06 に読んだ)。
「実装の WIP」は worktree `rsa-0-10` の未 commit の実装 (2026-12-06 に読んだ) で、その行番号は base ではない。

**edge-dense の判定。** 交わる不変条件の軸が 3 つ以上ある (§2 の I1–I8)。そのため CLAUDE.md
「Edge-dense work」により、実装の前に `/elidex-plan-review` が必須。1 PR のまま (PM 1580 / 1583)。

**欠陥を欠陥として書く。** workspace は `rsa = "0.9"` (`Cargo.toml:163`) に固定されている。Marvin
(RUSTSEC-2023-0071) の修正版は semver major の 0.10.0 なので、Dependabot の security update は main への
push のたびに `security_update_not_possible` で失敗する (triage-2026-12-06 (1))。加えて `deny.toml:15-73`
の ignore の理由「There is no patched `rsa` release」は、0.10.0 (2026-11-08) が出た時点で偽になっている。
偽の理由が残ったまま ignore が効いているので、advisory gate は rsa について何も検査していない。

## §0. 0.10 について確かめた事実 (根拠付き)

| # | 事実 | 出典 |
|---|---|---|
| R1 | `num-bigint-dig` を `crypto-bigint` に置き換え (constant-time modexp)。秘密鍵の操作を `draft-irtf-cfrg-rsa-guidance` に沿って hardening。PKCS#1 v1.5 の implicit rejection | `CHANGELOG.md` 0.10.0 Security |
| R2 | maintainer は追跡 issue #711 を「complete as far as I am able to ascertain」として閉じ、marvin-toolkit による side channel の評価は「followup」とした (2026-11-05)。**これは証明ではなく hardening である** | `gh api repos/RustCrypto/RSA/issues/711/comments` (tarcieri 2026-11-05T20:47:29Z) |
| R3 | `PublicKey::MIN_SIZE = 1024`、`MAX_SIZE = 8192`、`MIN_PUB_EXPONENT = 2`、`MAX_PUB_EXPONENT = 2^33 − 1` | `src/public_key.rs:36-60` |
| R4 | `PublicKey::new` は 1024..=8192 の範囲で構築する。`new_with_size_limits(n, e, range)` は範囲を明示して構築し、それ以外の検査 (e < n、n が奇数、e が奇数、2 ≤ e ≤ 2^33−1) はそのまま行う。`new_with_max_size` は deprecated | `src/public_key.rs:89-135, 233-268` |
| R5 | `PrivateKey::new_with_exp` は `bit_size < 1024` のとき、RNG を引く前に `ModulusTooSmall` を返す。上限の検査は無い | `src/private_key.rs:180-196` |
| R6 | 秘密鍵の構築 (`from_components`、pkcs1/pkcs8 の decode) は modulus の大きさの下限も上限も検査しない (`check_public` は `max_size = None`) | `src/private_key.rs:533-537`、`src/public_key.rs:227-230` |
| R7 | `from_components` は、2 素数の鍵の各素数が `ceil(bits(n)/2)` bit に収まることを要求する (それ以外は `InvalidPrime`)。釣り合わない素数を受けるには `from_components_with_wide_primes` を使う。幅は「public configuration」で決め、失敗した後に retry してはならない。encoded key の decode は half 幅を使う | `src/private_key.rs:284-300, 365-403` |
| R8 | `d ≥ n` を拒否する (RFC 8017 §3.2) | `src/private_key.rs:679-685` |
| R9 | pkcs8 / SPKI の decode は `id-RSASSA-PSS` の OID も受ける | `src/encoding.rs:157-175` |
| R10 | RNG は `rand_core 0.10` の `TryCryptoRng` で、失敗は `Error::Rng` として返る (latch は不要) | `src/private_key.rs:158,180,607`、`src/algorithms/blinding.rs:24,46` |
| R11 | `getrandom` は既定で有効。有効だと `decrypt` / `sign` (rng 引数なし) は OS の RNG で blinding する。無効だと blinding しない (`DummyRng`) | `Cargo.toml:65,71`、`src/private_key.rs:549-560, 586-595` |
| R12 | `Pkcs1v15Sign` / `Pkcs1v15Encrypt` は opt-in の `pkcs1v15` feature の下にある | `Cargo.toml:70`、`src/lib.rs:264,288` |
| R13 | `Pss<D>` / `Oaep<D>` は digest の型で generic。`Pss::new_with_salt` は既定で `blinded: true` | `src/pss.rs:186-213` |
| R14 | OAEP の label は任意のバイト列 (`Option<Box<[u8]>>`) | `src/oaep.rs:124,170`、CHANGELOG #467 |
| R15 | 鍵生成は `crypto-primes` を使う。素数を取り直しながら `invert_mod(e, φ)` が成功するまで回る (反復回数の上限は無い)。素数の draw は `generate.rs:89` → `:132` | `src/algorithms/generate.rs:35-118, 122-150` |
| R16 | 依存: digest 0.11 / sha1・sha2 0.11 (`oid`) / signature 3 / pkcs1 0.8 / pkcs8 0.11 / spki 0.8 / crypto-bigint ≥ 0.7.11 / crypto-primes 0.7 / hmac 0.13。MSRV 1.87、edition 2024 | `Cargo.toml:1-60` |
| R17 | 0.9 も e が偶数、e < 2、e > 2^33−1 を拒否していた。したがって指数の扱いは 0.9 から変わらない | `~/.cargo/registry/.../rsa-0.9.10/src/key.rs:500-534` |
| R18 | **multi-prime の構築と sign はできる。** `from_components` / `from_components_with_wide_primes` は 3 個以上の素数を受け、積が n であることを検査する。multi-prime の素数は常に modulus 幅で持つ。`validate` は素数が相異なることと各 p−1 について de ≡ 1 を検査する。秘密鍵の操作は multi-prime なら CRT を使わず、base blinding (`blind`) と exponent blinding (`blind_exponent`、φ = ∏(p_i−1)) をした c^d mod n で行う | `src/private_key.rs:258-278, 280-300, 679-726`、`src/algorithms/rsa.rs:76-82, 84-90, 149-160`、`src/algorithms/blinding.rs:18-34` |
| R19 | **multi-prime の encode / decode は crate がしない。** `TryFrom<pkcs1::RsaPrivateKey>` は version が TwoPrime でなければ `Error::Version`、`to_pkcs1_der` は素数が 3 個以上なら `Error::Crypto`。pkcs1 0.8 の `RsaPrivateKey` 自体は `other_prime_infos` を持ち、`alloc` (rsa が有効にする) の下で decode / encode する。version と otherPrimeInfos の有無の不一致は decode error | `src/encoding.rs:47-50, 93-96`、`Cargo.toml:40`、pkcs1-0.8.0 `src/private_key.rs:91, 112-117, 127-155, 189`、`src/private_key/other_prime_info.rs:19-27` |
| R20 | **n, e, d だけからの構築は一部しかできない。** `from_components*` に素数を渡さなければ `recover_primes` (NIST SP 800-56B Rev.2 Appendix C.2 の決定的な方法) で p, q を求める。前提は **2 素数で e > 2^16** (`e ≤ 2^16` は `InvalidArguments`)。C.2 の途中の検査 (b が整数でない、b^2 ≤ 4n、平方根が整数でない) も `InvalidArguments`。`recover_primes` は crate の外から呼べない (`mod algorithms` は private、`hazmat` が re-export するのは `rsa_decrypt` / `rsa_decrypt_and_check` / `rsa_encrypt` だけ) | `src/private_key.rs:258-265, 355-364`、`src/algorithms/rsa.rs:287-355` (`:299` の前提、`:323, 332, 343` の検査)、`src/lib.rs:258`、`src/hazmat.rs:16` |
| R21 | **aws-lc-rs は multi-prime の秘密鍵を読まない。** `PrivateDecryptingKey::from_pkcs8` → `EVP_parse_private_key` → `rsa_priv_decode` → `RSA_parse_private_key` で、version が 0 (two-prime) でなければ `RSA_R_BAD_VERSION` | aws-lc-rs-1.18.1 `src/rsa/encryption.rs:97-100`、`src/evp_pkey.rs:234`、aws-lc-sys-0.45.0 `aws-lc/crypto/evp_extra/p_rsa_asn1.c:104-119`、`aws-lc/crypto/rsa_extra/rsa_asn1.c:101-147` |
| R22 | crypto-bigint の `BoxedUint` で D10 が使う関数は CT: `gcd` (safegcd、`Odd` の実装あり。`gcd_vartime` が別)、`trailing_zeros` (`_vartime` が別)、`shr` (shift 量について CT。**shift ≥ 精度で panic**)、`div_rem` (除数は `NonZero`。`div_rem_vartime` が別)、`checked_mul` (self の精度で積、溢れは `CtOption` の none)、`wrapping_sub`、`Odd::new` / `NonZero::new` (`CtOption`)、`BoxedMontyParams::new` (因子ごとに 1 回。`new_vartime` が別)、`BoxedMontyForm` の `pow_bounded_exp` (時間に出るのは `exponent_bits` だけ) と `square`。**`BoxedMontyForm::new` は整数と params の精度の一致を `debug_assert_eq!` でしか検査しない** — release では不一致が黙って通るので、精度を揃えるのは D10 の責務 (D10 手順 3、F8) | crypto-bigint-0.7.10 `src/uint/boxed/gcd.rs:6-40`、`bits.rs:54,67`、`shr.rs:6-11` (`ref_type/bits.rs:130-144`)、`div.rs:46,79`、`mul.rs:30`、`sub.rs:84`、`src/odd.rs:50`、`src/non_zero.rs:54`、`src/modular/monty_params.rs:232` (`new_vartime` は `:268`)、`src/modular/boxed_monty_form.rs:37`、`src/modular/boxed_monty_form/pow.rs:14-19`、`mul.rs:38` (0.7.11 は F12) |

workspace 側: toolchain は 1.99.1 (`rust-toolchain.toml`、MSRV 1.87 を満たす)、edition 2021 (dep の
edition 2024 とは独立)。Cargo.lock の crypto-bigint は 0.7.10 なので 0.7.11 への lock bump が要る
(lock の elliptic-curve 0.14.3 の要件 `0.7.8` (`elliptic-curve-0.14.3/Cargo.toml:127-128`) と primefield 0.14.0 の `0.7.5` の
範囲内)。R16 の下限 0.7.11 は lock だけでなく workspace の manifest にも書く (D4 の crypto-bigint の直接の依存、PM 1607)。
rand_core 0.10 も同じ規則で直接の依存にする (D4、PM 1609)。

### §0.1 blocker (Q-A の条件、PM 1586 / 1589)

PM 1586 の条件 (rsa 0.10.0 で (i) multi-prime の鍵、(ii) n, e, d だけの鍵を構築でき、sign できること) を source で
確かめた結果、(i) は構築と sign ができ (R18)、(ii) は crate だけでは「2 素数で e > 2^16」しかできない (R20)。

- **B1 (ii) — 解消 (PM 1589 = (a))**: crate の復元は使わず、すべての e と素数の個数について n, e, d から全部の素因数を
  求める関数を elidex-api-crypto に足す (D10)。blocker ではなくなった。
- **B2 (i) × D5 — 解消 (PM 1592 = (a)、user「for now」)**: RSA-OAEP の復号は aws-lc-rs で行い (D5)、aws-lc-rs は multi-prime の
  PKCS#8 を拒否する (R21)。RSA-OAEP の素数 3 個以上の秘密鍵の import は NotSupportedError にする (VM-defined の制限、仕様に
  対する欠陥として D5 に書く)。RSASSA / RSA-PSS の multi-prime は受けたまま (PM 1586 Q-A)。

## §1. Spec (webref、webcrypto-2)

各行の § と title の組は `.claude/tools/webref heading webcrypto-2 <n>` で引き、本文は
`.claude/tools/webref body webcrypto-2 <anchor>` で読んだ (2026-12-06)。RFC3447 / RFC 8017 / RFC 7518 (JWA) は webref の対象外。

| § = title | anchor | この PR で使う箇所 |
|---|---|---|
| §20.5 = RSA key generation parameter validation | `#rsa-key-generation-parameter-validation` | step 3: modulusLength < 4、e < 3、e が偶数、e ≥ 2^ml − 1 → OperationError。下限はこの 4 だけ |
| §20.9.3 / §21.4.3 / §22.4.3 = Generate Key | `#rsassa-pkcs1-operations-generate-key` 等 | step 3 で RFC3447 の鍵対を生成し、step 4「If generation of the key pair fails, then throw an OperationError」(§21.4.3 / §22.4.3 では「If performing the operation results in an error」) |
| §20.9.4 / §21.4.4 / §22.4.4 = Import Key | `#rsassa-pkcs1-operations-import-key` 等 | spki step 4 (rsaEncryption の OID でなければ DataError)、step 6 (RFC3447 で無効なら DataError)。pkcs8 step 4 (rsaEncryption の OID)、step 6 (RFC3447 で無効な RSAPrivateKey なら DataError)。jwk の d の分岐 (§20.9.4 / §22.4.4 は step 10、§21.4.4 は step 9): .1 JWA §6.3.2 を満たさなければ DataError、.2 JWA §6.3.2 で解釈 (失敗の枝なし)、.3 RFC3447 で無効なら DataError (§20.9.4 は「is not a valid」、§21.4.4 / §22.4.4 は「can be determined to not be a valid」)。末尾の「modulusLength = the length, in bits, of the RSA public modulus」。**大きさの下限・上限も、素数の個数の制限も書かれていない** |
| §20.9.5 / §21.4.5 / §22.4.5 = Export Key | `#rsassa-pkcs1-operations-export-key` 等 | jwk の分岐 step 5 (`n` / `e`)、step 6.1 (秘密鍵なら `d` / `p` / `q` / `dp` / `dq` / `qi`)、step 6.2 (「represented by more than two primes」なら JWA §6.3.2.7 の `oth`)。pkcs8 は RSAPrivateKey (RFC3447 A.1.2) |
| §20.9.1 / §21.4.1 = Sign | `#rsassa-pkcs1-operations-sign` / `#rsa-pss-operations-sign` | step 2 で RFC3447 §8.2 / §8.1 を実行し、step 3 の失敗は OperationError |
| §20.9.2 / §21.4.2 = Verify | `#rsassa-pkcs1-operations-verify` / `#rsa-pss-operations-verify` | 公開鍵の操作 (実装の backend だけが変わる) |
| §22.4.1 / §22.4.2 = Encrypt / Decrypt | `#rsa-oaep-operations-encrypt` / `#rsa-oaep-operations-decrypt` | step 3 で RFC3447 §7.1、step 4 の失敗は OperationError。backend はこの PR で変えない (D5) |

RFC3447 §3.2 は u ≥ 2 個の素数の秘密鍵を有効とし、JWA §6.3.2 は d 以外の秘密鍵の member を「どれかを含むなら
全部」とする (`oth` は素数が 3 個以上の時だけ)。rsaEncryption の AlgorithmIdentifier の parameters を NULL と定める (SHALL) 主たる根拠は RFC3447 Appendix A.1 — WebCrypto が
rsaEncryption の規範参照として引くのは [RFC3447] である (pkcs8 step 4「the rsaEncryption object identifier defined in [RFC3447]」、
spki step 4 も同じ。webref body `#rsassa-pkcs1-operations-import-key`、2026-12-06)。後継の RFC 8017 Appendix A.1 は同じ定めで、同等の後継として併記する。

§19 の後は §20 RSASSA-PKCS1-v1_5 / §21 RSA-PSS / §22 RSA-OAEP / §23 ECDSA と続き
(`webref heading webcrypto-2 19..24`)、**RSAES-PKCS1-v1_5 (暗号化) は WebCrypto に無い**。したがって
0.10 の implicit rejection (PKCS#1 v1.5 の復号) は、どの backend を選んでも WebCrypto からは観測できない。

## §2. Coupled invariants (edge-dense、Pre-condition #3)

- **I1 constant-time**: 秘密鍵の操作は、CT として hardening された経路を通り、VM が供給した新しい entropy で
  blinding してからでなければ実行しない。復号 (Marvin の中心) は aws-lc-rs で行う (D5)。
- **I2 entropy の所有**: rsa crate と D10 の復元が引く乱数のバイトはすべて VM の `fill_random` seam から来る。rsa crate の
  `getrandom` は経路に存在しない (D3)。OAEP (aws-lc-rs) の乱数の経路はこの PR で変えない。
- **I3 WebCrypto で観測される受け入れ**: 鍵の大きさ・指数・素数の個数・CRT の有無について、何を受け、何をどの error
  type で拒否するか (D1 の表)。
- **I4 停止**: 鍵生成は draw の予算で必ず停止する (D2。`#11-rsa-keygen-search-budget` を閉じる)。D10 の復元は各因子の試行が高々 T 回 (成功で止まるか、T 回の失敗で葉) で構造的に止まり、同じ adapter の予算 B_rec が backstop。
- **I5 canonical な鍵の保存**: `KeyMaterial::Rsa` の SPKI / PKCS#8 DER が唯一の保存形であり、backend の間を
  渡す橋でもある (`key.rs:258-275`)。multi-prime は version multi の RSAPrivateKey で保存する。modulusLength は格納幅
  ではなく実際の bit 長である。
- **I6 依存の世代を 1 つにする**: crypto crate が直接使う rand_core / digest / sha1・sha2 / crypto-bigint の世代は 1 つ (D4)。
  crypto-bigint と rand_core は直接の依存として `crypto_bigint::` / `rand_core::` で使い、EC の crate の re-export
  (`elliptic_curve::bigint` / `elliptic_curve::rand_core`) を経ない (D4、PM 1607 / 1609)。
- **I7 supply chain**: `cargo deny check` が RUSTSEC-2023-0071 の ignore なしで通る。Dependabot の hold が外れる (D6)。
- **I8 page の内容で abort しない**: script が渡すどの入力 (DER、JWK、modulusLength、message) でも、crate や
  crypto-bigint の `assert` / `expect` / `unreachable` に届かない。届く入力は DataError / NotSupported /
  OperationError で返す。精度の違う成分については、精度の `assert` に届く呼び出しが無いことを列挙で確かめた (D7 の「精度」、
  §7 F8、PM 1609)。成分の長さについては、`from_be_slice_vartime` の bit 長の計算 (crypto-bigint の `bitlen.rs` の `mul` の `expect`、release では
  wrap) に届かないよう、`BoxedUint` にする前に octet 数で上限を置く (D7 の「長さの上限」、PM 1614)。

交点 (各ペアについて 1 行):

- I1×I2: blinding の乱数を seam から取る。seam が失敗したら `Error::Rng` で中断し、blinding されない操作は走らない
  (0.9 の SplitMix 代替列 + 事前 probe は廃止。D3)。
- I1×I3: 2 素数の鍵の幅の方針 (wide) は公開の設定で固定し、受け入れの判定に秘密値の大きさを使わない (D7、R7)。
  multi-prime は crate が常に modulus 幅にする (R18)。
- I1×I4: 鍵生成は blinding の対象ではない。予算の数え方は draw の回数で、秘密値に依らない。D10 の秘密値への算術は CT で、試行の回数は乱数の g と分割木の形だけで決まる (PM 1594。残る観測は D10)。
- I1×I5: `reconstruct_private` は保存された DER から毎回同じ方針で鍵を組み直す。保存形は変えない。
- I1×I6: `getrandom` を無効にすると、rng 引数なしの `sign` / `decrypt` は blinding しない (R11)。そのため source
  tripwire でそれらの呼び出しを禁止する (§5.3 T-trip)。
- I1×I7: ignore を外した後の CT の根拠は deny.toml ではなく D5 と tripwire に移る。
- I1×I8: 秘密の成分の格納幅は公開の n の長さだけで決まる — rsa が d と素数を n の幅に揃え (rsa-0.10.0 `src/private_key.rs:247-251, 293-299`)、
  D10 は d を P に揃えて他の値を n の精度 W で持つ (D10)。decode は各成分を有効な octet 数 (先頭の 0 を除いた長さ) のまま読む (D7、delta 2)。観測されるのは各成分の
  符号化の長さで、それは base でも既に parse の時間に出ている (base64 / JSON / der の parse と base の `decode_biguint` は各成分の長さに
  比例した。unwrapKey で d / p / q の間の長さの配分が秘密でも同じ)。したがって新しい観測ではない (review iii の MIN-1)。長さの上限 (D7) の
  判定に使うのも各成分の octet 数と公開の n の octet 数だけである。秘密値の大きさで分岐しない。
- I2×I3: RNG の失敗は Generate Key step 4 / Sign step 3 の OperationError で、seam が返した error をそのまま返す (D3)。D10 の復元の失敗と予算切れは jwk step 10.3 (RSA-PSS は 9.3) の DataError、seam の失敗は seam の error (D10)。
- I2×I4: 予算は seam の adapter (`TryClosureRng`) が数え、尽きたら error を返して crate のループを `Error::Rng` で止める (D2)。
- I2×I5: 交点なし (保存は決定的な DER encode)。
- I2×I6: seam の adapter は rand_core 0.10 の `TryClosureRng` 1 つ (EC と RSA で共用)。予算は RSA の鍵生成だけが付ける。
- I2×I7: rsa の `getrandom` feature を有効にしない。`cargo tree -e features -i rsa` で確かめる (§6)。
- I2×I8: seam の失敗は error として返り、panic しない (latch も代替列も無い)。
- I3×I4: 生成の下限 1024 と上限 8192 の間の入力に対して、予算は M-b の最大の draw 回数より十分大きく取る (D2)。
  予算が尽きた時の OperationError は step 4 が許す失敗である。
- I3×I5: import した鍵の modulusLength は `n` の実際の bit 長 (`bit_width_vartime`) で求め、格納幅 (`bits_precision`) は使わない。DER の正の INTEGER には先頭に 0x00 が付くため。
- I3×I6: sha1 / sha2 0.11 の `oid` が、DigestInfo の prefix と PSS / MGF1 の型を、hash.rs と同じ crate で与える。
- I3×I7: 生成の下限 1024 未満を作らないことは、rsa の `hazmat` feature を無効にしていることに依る (`new_with_exp_unchecked` は `hazmat` の下、R5)。feature の構成は §6 の `cargo tree` で確かめる。
- I3×I8: n より長い成分は decode の長さの上限で DataError (n 自身は 16384 bit を超えれば NotSupported、e は 2^33 − 1 を超えれば
  NotSupported) になり、`BoxedUint` に届かない (D7 の「長さの上限」、PM 1614)。上限の内側で長さの違う成分は、crate が揃えるか (d、素数)、
  精度に依らない比較 (`validate_jwk_crt`、D10 の前検査) を通るので、DataError か受け入れのどちらかで、abort にならない (D7 の「精度」、F8)。
- I4×I5: 生成した鍵は half 幅で釣り合っている。保存した後の再構築は wide でも同じ値になる。
- I4×I6: 交点なし (crypto-primes は rsa 内部の依存)。
- I4×I7: 予算の値は crate の draw の仕方に依る。rsa の版が変われば T-budget-normal が回帰を検出する (D2)。
- I4×I8: 予算が尽きても error で返る。crate の `generate_prime_with_rng` の `expect` (bit 長 < 2) は下限 1024 で届かない。
- I5×I6: pkcs1 0.8 / pkcs8 0.11 / spki 0.8 の API で DER を組み立て直す。byte 単位で同一の round-trip を test で固定する。
- I5×I7: 交点なし。
- I5×I8: 保存形からの再構築も pkcs8 の import と同じ `decode_rsa_pkcs8` → `private_key_from_parts` を通る (D7)。
- I6×I7: alias の crate (sha1 / sha2 0.10) と rand_core 0.6 は crypto crate の manifest から消える。lock から消えないものは
  他の dependent が持っている (sha1 0.10 ← tungstenite、sha2 0.10 ← cranelift-codegen、rand_core 0.9 ← rand 0.9 (← quinn-proto、
  tungstenite) と rand_chacha 0.9 (D4 の dev-dependency)。Cargo.lock を 2026-12-06 に `tomllib` で走査して確認)。
- I6×I8 / I7×I8: crypto-bigint の lock bump (0.7.10 → 0.7.11。I6 の世代の揃えと I7 の lock の変化。manifest の下限 0.7.11 は D4) は、I8 の根拠 (R22 の panic の条件、D7 の `assert` の位置) を読んだ版から動かす。F8 / F12 で 0.7.11 の source を読み直す。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web Cryptography API §20.5 RSA key generation parameter validation | step 3 | 4 条件 (変更なし) | `rsa/keygen_params.rs:53` `validate_rsa_keygen_params` | ✓ | yes |
| Web Cryptography API §20.9.3 Generate Key | step 3 | 1024 ≤ ml ≤ 8192、e ≤ 2^33−1 → `PrivateKey::new_with_exp` + 予算付きの `TryClosureRng` | `rsa.rs:508` `generate` | ✓ | yes |
| Web Cryptography API §20.9.3 Generate Key | step 4 | (i) ml < 1024 の下限 (VM-defined) | `rsa/keygen_params.rs:26` `validate_rsa_generate_capability` | ✓ | yes |
| Web Cryptography API §20.9.3 Generate Key | step 4 | (ii) ml > 8192 の上限 (VM-defined、変更なし) | `rsa.rs:539` | ✓ | yes |
| Web Cryptography API §20.9.3 Generate Key | step 4 | (iii) e > 2^33−1 の上限 (VM-defined。値は変わらない。式は import と共有の `exceeds_max_pub_exponent` (NEW) に寄せ、ここでは OperationError に写す、D7 の「e の検査」、delta 2) | `rsa/keygen_params.rs:37` `validate_rsa_generate_capability`、`rsa/components.rs` `exceeds_max_pub_exponent` (NEW) | ✓ | yes |
| Web Cryptography API §20.9.3 Generate Key | step 4 | (iv) RNG の失敗 → seam の error | `rsa.rs:556-563` | ✓ | no |
| Web Cryptography API §20.9.3 Generate Key | step 4 | (v) draw の予算が尽きた → OperationError (VM-defined) | `rng.rs` `TryClosureRng` (budget、NEW) | ✓ | yes |
| Web Cryptography API §21.4.3 Generate Key | step 3–4 | §20.9.3 と同じ関数 | `rsa.rs:508` | ✓ | yes |
| Web Cryptography API §22.4.3 Generate Key | step 3–4 | 上の (i)–(v) + OAEP の範囲 2048..=8192 (変更なし) | `rsa.rs:548` | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | spki step 4 | rsaEncryption 以外の OID → DataError (変更なし) | `rsa.rs:243` `decode_rsa_spki` → `rsa/components.rs` (NEW) | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | spki step 6 | n < 1024 を受ける (crate の既定の下限を外す)、n > 16384 / e > 2^33−1 → NotSupported (VM-defined。decode の前に octet 列で検査、D7 の「長さの上限」、PM 1614)、n が偶数 / e ≥ n / e が偶数 → DataError | `public_key_from_parts` (NEW)、`rsa/components.rs` の decode (上限)、`rsa.rs:280` `parse_spki` | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | pkcs8 step 3–4 | step 4: `id-RSASSA-PSS` の OID → DataError (0.10 の decode は受けるので、明示的な検査を新設)。step 3: parameters が NULL でない → DataError (D7 の読み) | `decode_rsa_pkcs8` (NEW) | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | pkcs8 step 6 | 釣り合わない素数を受ける (wide)、**multi-prime を受ける**、d ≥ n → DataError、n > 16384 → NotSupported、**e > 2^33−1 → NotSupported** (spki / jwk と同じ検査、PM 1614)、n より長い d / 素数 → DataError (decode の長さの上限、PM 1614) | `decode_rsa_pkcs8`、`private_key_from_parts` (NEW)、`rsa.rs:293` `parse_pkcs8` | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | jwk step 10 (d あり、CRT あり) | pkcs8 step 6 と同じ枝 + CRT の整合 (変更なし) + **`oth` を受ける** (r / d / t の整合を検査)。n より長い dp / dq / qi / `oth` の d / t → DataError (decode の長さの上限、PM 1614) | `rsa.rs:409-443` | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | jwk step 10 (d あり、CRT なし) | **受ける** (D10 の復元。e と素数の個数を問わない)。d の範囲・k の検査・復元の失敗・予算切れ → step 10.3 の DataError、seam の失敗 → seam の error (OperationError)。一部だけの CRT → DataError (JWA §6.3.2、変更なし) | `rsa.rs:425-430, 452` `jwk_primes`、`rsa/recover.rs` `recover_prime_factors` (NEW) | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | jwk step 10 (d なし) | spki step 6 と同じ枝 | `rsa.rs:403-406` | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | modulusLength | 実際の bit 長であって格納幅ではない | `rsa.rs:844` `modulus_bits` | ✓ | yes |
| Web Cryptography API §21.4.4 Import Key | spki / pkcs8 / jwk step 9 | §20.9.4 と同じ関数 (jwk の d の分岐は step 9) | `rsa.rs:160` `import` | ✓ | yes |
| Web Cryptography API §22.4.4 Import Key | spki / pkcs8 / jwk step 10 | §20.9.4 と同じ + OAEP の範囲 → NotSupported (変更なし)。pkcs8 step 6 / jwk step 10.3 の後で素数 3 個以上 → NotSupported (VM-defined、仕様に対する欠陥、D5) | `rsa.rs:203`、`private_key_from_parts` | ✓ | yes |
| Web Cryptography API §20.9.5 Export Key | jwk / spki / pkcs8 | 最小の Base64urlUInt (`BoxedUint` の先頭の 0 を削る)、canonical DER。jwk step 6.1 は復元した素数を含めて出す | `rsa.rs:707` `export_jwk` | ✓ | no |
| Web Cryptography API §20.9.5 Export Key | jwk step 6.2 / pkcs8 | multi-prime の `oth` (r_i、d_i = d mod (r_i − 1)、t_i)、version multi の RSAPrivateKey | `export_jwk`、`rsa/components.rs` `encode_rsa_pkcs8` (NEW) | ✓ | no |
| Web Cryptography API §21.4.5 Export Key | 同上 | 同上 | 同上 | ✓ | no |
| Web Cryptography API §22.4.5 Export Key | 同上 | 同上 | 同上 | ✓ | no |
| Web Cryptography API §20.9.1 Sign | step 2–3 | `sign_with_rng(TryClosureRng, Pkcs1v15Sign)`、RNG の失敗 → seam の error | `rsa/signing.rs:42` `sign` | ✓ | yes |
| Web Cryptography API §21.4.1 Sign | step 2–3 | `Pss::<D>::new_with_salt` (blinded)、saltLength の DoS 上限 (変更なし) | `rsa/signing.rs:84-103` | ✓ | yes |
| Web Cryptography API §20.9.2 Verify | step 2 | `PublicKey::verify` (rsa 0.10 surface)、16384 bit の鍵まで | `rsa/signing.rs:120` `verify` | ✓ | yes |
| Web Cryptography API §21.4.2 Verify | step 2 | 同上 + `Pss<D>` | 同上 | ✓ | yes |
| Web Cryptography API §22.4.1 Encrypt | step 3 | backend は変更なし (aws-lc-rs) | `rsa/oaep.rs:50` (comment のみ) | ✓ | yes |
| Web Cryptography API §22.4.2 Decrypt | step 3 | backend は変更なし (aws-lc-rs、D5)。multi-prime の鍵は import で弾かれるので届かない | `rsa/oaep.rs:82` (comment のみ) | ✓ | yes |

**Breadth**: K=1 spec (webcrypto-2。RFC 3447 / 8017 と JWA は webref の対象外なので数えていない)、M=29 entries (verified 2026-12-06 by `preflight.py` の `total entries (M): 29`)。
**Split decision**: 1 本 (PM 1580 / 1583)。label は `preflight.py` の `SPEC_LABEL_REVERSE` にある `Web Cryptography API` に
した (PM 1586 Q-C)。2026-12-06 の preflight の出力: `parsed citations: 29`、`unmapped-label rows: 0`、`citation verify: ok
(16 unique citation(s) checked)`、`SPLIT-RECOMMENDED`。preflight.py はこの PR で触らない。draft 4 までの「preflight の
shortname の訂正は別の PR」は PM 1586 の訂正で撤回された (前提が偽)。label の表が 2 つある重複は
`#11-k2-wire-base-defect-program` の CR#15 が持つ。

### §3.1 User-input touch audit

- script が制御するもの: `modulusLength` / `publicExponent` (generate)、DER と JWK のバイト列 (import。各成分の長さを含む)、
  sign の message と `saltLength`、verify の signature。
- import の DoS: 攻撃者が選んだ大きな `n` は、bit 長の検査 (`check_modulus_bits`、16384) を crate の構築より先に
  行う。この PR は検査を decode の段に移し、`BoxedUint` がまだ無い octet 列 (先頭の 0 を除いた slice) の bit 長で行う (D7 の「長さの
  上限」の 1、PM 1614 / delta 2)。これで実装の WIP の欠陥 (n を `BoxedUint` に読んでから検査するので、512 MiB 以上の n は切り詰められた
  後の bit 長で検査される、D7) が塞がる。spki の経路で crate の既定の上限 8192 を外すので、16384 の上限は引き続き elidex の検査だけが
  守る。multi-prime の素数の個数は n ≤ 16384 bit と素数 ≥ 2 で抑えられ、各素数の検査は crate の `validate` が行う。
- CRT の欠けた JWK の素数の復元 (D10): 各分割は最初の成功で止まり (期待値 2 試行以下)、葉ごとに T 回の失敗で止まる。
  費用は期待値で約 u·T + 2(u − 1) 試行 (1 試行は n の精度の modexp 約 2 回分) で、page が n (≤ 16384 bit) と素数の個数を選べる。
  M-e で計り、上限が要るかはその後で決める (D10 の「費用」、§8)。
- 成分の長さ: page が各成分の長さを決める。**長さの上限はこの PR が decode に置く** (D7 の「長さの上限」、PM 1614。slot
  `#11-rsa-import-component-length-bound` は登録の前に撤回した): n は 16384 bit を超えれば NotSupported、e は 2^33 − 1 を超えれば
  NotSupported、他の成分は n の有効な octet 数を超えれば DataError で、どれも `BoxedUint` にする前に拒否する (crypto-bigint の
  crypto-bigint の `bitlen.rs` の `mul` の `expect` / release の wrap に届かない)。上限の内側の成分について、精度の `assert` に届く呼び出しは無い (D7 の
  「精度」の列挙、PM 1609)。上限の内側で値が範囲の外の成分は crate が拒否する (d ≥ n は R8 の検査、`private_key.rs:679-685`。L_n
  octet 以下の d の精度は n の精度以下なので、`try_resize` の失敗 (`:247-251`) は page の入力からは届かない。素数は積 ≠ n の
  `InvalidModulus` (`:271-277`)。wide の経路では `InvalidPrime` (`:293-295`) に届かない — prime_bits = n の bit 長なので、bit 長が n を
  超える素数があれば他の因子 ≥ 1 との積は n と等しくならず (0 の因子なら積は 0 ≠ n)、積の検査が先に失敗する。review iii の MIN-2)。
  上限の内側の素数の積の費用 (crate の積の検査、`private_key.rs:273`) は base と同じで (rsa 0.9 も `validate` で積を計算した、
  `rsa-0.9.10/src/key.rs:397`)、上限によって base より小さくなる (base の `decode_biguint` (`rsa.rs:889-897`) には長さの検査が無かった)。
- 隣接する既存のコード: `rsa/signing.rs:94-97` の saltLength の上限 — exposure の増減なし (`n.bits()` の呼び方
  だけが変わる)。
- signature の長さ: 0.10 の「signature の decode は既定で 1024 byte まで」(CHANGELOG #767) は `Signature` 型だけに
  かかり、`PublicKey::verify(scheme, hashed, sig)` には無い (`grep -rn MAX_SIZE RSA-0.10.0/src` で該当するのは
  `pkcs1v15/signature.rs:35` / `pss/signature.rs:35` の 2 箇所だけ、2026-12-06 確認)。16384 bit (2048 byte) の
  signature の verify を F5 で固定する。

## §4. Decisions

各決定の後ろに **[段]** を書く (根拠の段: (1) 仕様 / (2) 設計原則 / (3) 測定・証拠)。

**D1. WebCrypto で観測される制限。**(PM 1580 (a)、PM 1586 Q-A) 「VM-defined」は、仕様の step が要求していない、
elidex が選んだ制限のことである。

| 制限 | 仕様の step が要求するか | elidex の挙動 (この PR の後) | 0.9 からの変化 |
|---|---|---|---|
| generate の modulusLength の下限 | **No** — §20.5 step 3 の下限は 4 だけ | **VM-defined** の下限 1024。ml < 1024 は step 4 の OperationError (crate より前に検査) | 70 → 1024 (70 ≤ ml < 1024 が成功から OperationError に変わる) |
| generate の上限 8192 | No — §20.9.3 に上限は無い | **VM-defined**。変更なし | なし |
| generate の e の上限 2^33−1 | No — §20.5 は e < 2^ml − 1 だけ | **VM-defined**。値は変わらない (R3 の定数は同じ)。判定の式は import の e の検査と同じ `exceeds_max_pub_exponent` (NEW) 1 つで、generate はそれを step 4 の OperationError に写す (D7 の「e の検査」、delta 2) | なし |
| generate の draw の予算 | No — step 4 が失敗を許す | **VM-defined**。尽きたら step 4 の OperationError (D2) | 新設 (0.9 では止まらなかった) |
| import の modulus の下限 | No — spki / pkcs8 step 6、jwk の d の分岐は「RFC3447 で有効か」だけ | **下限なし** (spec)。spki / jwk の公開鍵は `new_with_size_limits(n, e, 1..=16384)` で crate の既定の下限 1024 を外す。秘密鍵には crate の下限が元から無い (R6) | なし (0.9 と同じく受ける) |
| import の上限 16384 | No | **VM-defined** NotSupported。変更なし | なし (crate の既定の上限が 4096 → 8192 に変わるが、elidex は明示の範囲で構築する) |
| import の e | 「RFC3447 で有効」 — e が偶数 / e ≥ n は DataError | 2^33−1 を超えれば **VM-defined** NotSupported (3 つの format で同じ検査、D7 の「e の検査」、PM 1614)。偶数・< 2・≥ n は DataError | spki / jwk はなし (R17)。pkcs8 の e > 2^33−1 は DataError → NotSupported (base の不一致を直す、PM 1614) |
| import の成分の長さ | No — 仕様は沈黙 (Import Key に長さの枝は無い) | n の有効な octet 数を超える d / 素数 / CRT の値は DataError (jwk step 10.3、pkcs8 step 6)。`BoxedUint` にする前に検査する (**VM-defined** の置き場所と順序、D7 の「長さの上限」、PM 1614) | base は長さの上限なし (num-bigint は溢れない)。n より長い成分は値の検査で拒否されたので、class は DataError のまま (d ≥ n の 0.9 の扱いは F4) |
| pkcs8 の OID と parameters | **Yes** — OID は pkcs8 step 4。parameters NULL は step 2–3 の読み (D7) | rsaEncryption 以外 (`id-RSASSA-PSS` を含む)、parameters が NULL でないものは DataError | 0.10 の decode が PSS の OID を受けるので、明示的な検査を新設して挙動を保つ (D7) |
| 釣り合わない 2 素数の秘密鍵 | **Yes** (有効な RFC3447 の鍵) — pkcs8 step 6、jwk の d の分岐 | 受ける (wide の方針、D7) | なし (0.9 は受けた) |
| multi-prime の秘密鍵 (pkcs8 version multi、JWK `oth`) | **Yes** — RFC3447 §3.2 で有効、pkcs8 step 6 / jwk の d の分岐 | **受ける** (R18、D7)。export は `oth` と version multi を出す。RSA-OAEP は **NotSupportedError** (VM-defined、仕様に対する欠陥、D5、PM 1592) | RSASSA / PSS: DataError → 受ける。OAEP: DataError → NotSupportedError |
| CRT の欠けた JWK の秘密鍵 | **Yes** — JWA §6.3.2 は全部の欠落を許す | **受ける** (D10 の復元、すべての e と素数の個数)。一部だけの CRT は DataError (JWA §6.3.2) | DataError → 受ける |
| d ≥ n | **Yes** — RFC 3447 §3.2 では d < n | DataError | 0.9 は受けた可能性がある (F4)。仕様の側に寄る変化 |
| CRT の欠けた JWK の復元中の seam の失敗 | No — Import Key に RNG の失敗の枝は無い (仕様は沈黙) | seam の error (OperationError) をそのまま返す (**VM-defined**、D10) | 新設 (0.9 は復元しなかった) |

- 生成の下限 1024 の根拠 **[設計原則]** (PM 1583 で確定): 仕様 (段 1) は下限を 4 としか言わず、Generate Key の step 4 が
  UA の失敗を許している — §20.9.3「If generation of the key pair fails, then throw an OperationError.」、§21.4.3 /
  §22.4.3「If performing the operation results in an error, then throw an OperationError.」(webref body、
  `#rsassa-pkcs1-operations-generate-key` / `#rsa-pss-operations-generate-key` / `#rsa-oaep-operations-generate-key`)。
  したがって 1024 未満の拒否は仕様に反しない VM-defined の制限である。`hazmat` での 70..1023 の生成は採らない (PM 1583)。
  段 2 で決まる: (a) **Security by structure** — engine が新しく作る鍵は secure-by-default にする。1024 未満の鍵を作るには
  crate の `hazmat` feature (`new_with_exp_unchecked`) を有効にする必要があり、それは crate 全体の hazmat API を build に
  入れる。(b) import との非対称は、生成が engine の作る素材であるのに対し、import はページが既に持つ素材である、という
  違いによる。
- import に下限を置かない根拠、multi-prime と CRT の欠けた JWK を受ける根拠 **[仕様]**: 仕様は有効な RFC3447 の鍵を
  受けるよう求めており、RFC3447 に大きさの下限も素数の個数の上限も無く、JWA §6.3.2 は CRT の member の全部の欠落を
  許す。今の拒否の根拠は既存ブラウザの挙動だけで (`rsa.rs:15-18, 341, 425-430, 452`、allowlist class T、
  `#11-core-browser-parity-deviations`)、根拠の順位 (1) が先に決める (PM 1586 Q-A)。
- 上限 (8192 / 16384) と e の上限: 上限が**要ること**は **[設計原則]** — VM thread で script が制御する大きさの素数探索や
  鍵の検証を走らせると DoS になる (Concurrency by ownership。VM thread は 1 つ)。原則は値を決めない。**値は段 (3)
  [evidence]** で、既存のブラウザと TLS library の定数を借りている (`rsa.rs:56-58, 70-72`)。この PR は値を変えず、
  その根拠の行 (allowlist class D の行 11 / 16 / 18 / 20 / 21 / 22) を byte 単位で残す (D9)。値を elidex の測定した
  費用から導き直すのは `#11-core-browser-parity-deviations` group (h) の残りの仕事である。e の上限の値は crate の
  `MAX_PUB_EXPONENT` (R3)。

**D2. `#11-rsa-keygen-search-budget` — draw の予算で鍵生成を必ず止め、slot を閉じる。** (PM 1586 Q-B)
**[予算を置くこと: 設計原則 (Security by structure)。error type: 仕様 (Generate Key step 4)。値: 測定 (段 3、M-b)]**

- 消えた障害: slot の「Closed by」は、`ClosureRng` が infallible な rand_core 0.6 の `RngCore` で、戻り値でループを
  止められないことを障害にしていた。0.10 の RNG は fallible な `TryCryptoRng` で、素数の draw の失敗は
  `generate.rs:89, 132` で `Error::Rng` として鍵生成を抜ける (R10、R15)。したがって adapter が数えて error を返せば、
  crate のループは戻り値で止まる。unwind も crate の鍵生成の置き換えも要らない。
- 方法: `TryClosureRng::with_draw_budget(fill, budget)` (NEW)。adapter の各 draw (`try_fill_bytes` / `try_next_u32` /
  `try_next_u64` の 1 回の呼び出し) を 1 と数え、`budget` 回を超えた draw は seam を呼ばずに予算切れの error を返す。
  その error は `take_error()` (D3) が最初の error として保持する。予算を付けるのは `rsa::generate` と D10 の復元
  (`B_rec`) で、sign と EC は予算なしの `TryClosureRng::new` のまま (draw の回数がアルゴリズムで決まっている)。
- page が見るもの: Generate Key step 4 の `OperationError` (message は VM-defined、例「RSA key generation exceeded its
  random-draw budget」)。仕様の段で、生成の失敗は OperationError である。
- 値の決め方: M-b (§6) が各組 (ml × e × seed) の draw 回数を記録する。予算は ml の関数 B(ml) = 4 × D_max(ml) を
  2 の冪に切り上げた値とする (D_max(ml) は M-b のその ml での最大。draw 回数が ml に依らなければ定数 1 つ)。係数 4 は
  VM-defined の余裕で、M-b から推定した再試行の確率で正当な入力が予算を超える確率を PR 本文に書く。値が出るまでは
  PR は draft のまま。
- 置き換わる guard (slot の「One issue, one way」の条件): 停止の保証は予算 1 つになる。§20.5 の検査 (仕様) と下限
  1024・e の上限 (D1 の VM-defined) は停止のためでなく残る。0.9 の source に依る「ml ≥ 70 なら確率 1 で停止」の導出と
  `MIN_RSA_GENERATE_MODULUS_BITS` の `const _` の guard、その doc (`rsa.rs:79-93`) は停止の根拠でなくなるので同じ
  commit で削除する。0.10 の source の解析 (ループの形と sieve は 0.9 と同じ、`generate.rs:35-118, 122-150`) は、正当な
  入力の draw 回数が有限で小さいと見込む理由としてだけ残る (段は crate の source の解析であって仕様ではない)。
- 下限は `MIN_RSA_GENERATE_MODULUS_BITS = PublicKey::MIN_SIZE` (= 1024、crate の能力から導いた値) にする。
- Re-eval の日付は slot を閉じるので無くなる (PM 1583 の据え置きは PM 1586 で置き換わる)。

**D3. RNG の seam: `ClosureRng` を削除し、`TryClosureRng` 1 つにする。** **[設計原則: Security by structure、One issue, one way]**

- 0.10 は fallible な `TryCryptoRng` を受け、失敗を返す (R10)。したがって rng.rs の `ClosureRng` (rand_core 0.6、
  error の latch、SplitMix64 の代替列、`into_result`) は役目を失う。rng.rs:16-18 / 100-107 と Cargo.toml:171-175 は
  「0.10 では infallible な trait に移して latch を残す」と予告していたが、upstream の RustCrypto/RSA #779 (fallible な
  RNG への移行) によってその前提は崩れている。RSA は EC と同じ `TryClosureRng` を使う。
- `TryClosureRng` に最初の error を保持させる (`TryClosureRng::take_error` (NEW))。rsa は R::Error を
  `Error::Rng` に潰して返す。
- **seam から draw する rsa の呼び出し (全部)**: (a) `PrivateKey::new_with_exp` (生成。`generate.rs:89, 132`)、
  (b) `sign_with_rng(rng, Pkcs1v15Sign, …)` (`pkcs1v15.rs:366, 422` → `rsa_decrypt_and_check` → `algorithms/rsa.rs:223`
  base blinding、`blinding.rs:24` exponent blinding、`blinding.rs:46` modulus blinding。multi-prime は `rsa.rs:151-153`)、
  (c) `sign_with_rng(rng, Pss::<D>::new_with_salt(…), …)` (salt の `pss.rs:328, 345` + (b) と同じ blinding)。rsa の外では
  (d) D10 の `recover_prime_factors` (CRT の欠けた JWK の import だけ)。そのため `ops::import_key` (`ops.rs:198`) は
  `generate_key` / `sign` と同じ形で `fill_random` を受ける。呼び出し側 (F11):
  - VM `crates/script/elidex-js/src/vm/host/subtle_crypto/ops.rs:266` (importKey) と `:762` (unwrapKey の step 16)。crate の
    `unwrap_key` (`ops/cipher.rs:246`) は step 14 の復号までで import を呼ばない (VM の `:745` が呼び、step 16 の import は VM の
    `:762`)。closure を受けず、`ops/cipher.rs:244` の doc「needs no closure」はそのまま正しい。
  - crate の `derive_key` (`ops.rs:642` で step 16 の import。VM の `:596` から)。**`derive_key` も `fill_random` を受けて
    `import_key` にそのまま渡す** **[設計原則: I2「VM が entropy を持つ」、One issue, one way]**。deriveKey が import するのは
    get key length を持つ算法 (AES / HMAC / HKDF / PBKDF2、`ops.rs:651-652`) の raw の鍵だけなので draw は起きないが、退けた案は
    どちらも劣る: (x) entropy の無い closure (常に失敗する、panic する) を渡す — VM が持たない 2 本目の entropy の扱いを import の
    経路に作り、前提 (RSA が来ない) が崩れると黙って誤る。(y) 秘密鍵専用の import 関数を分ける — import の入口が 2 つになる。
  - crate の test: `git grep -n -P '(?<!\w)import_key\s*\(' -- crates/api/elidex-api-crypto/src/tests | grep -v 'fn import_key'`
    で 83 箇所 / 10 file (aes / aes_kw / derive / ec / ec_kat / hmac_ops / rsa/{mod,oaep,roundtrip,sign_verify}、2026-12-06、
    bfe94b8f)。draft 5 の `-w` 付きの式は `(` の直後が語の文字の行を落としていた (例 `tests/hmac_ops.rs:99`)。`derive_key(` は
    同じ式 (`import_key` を `derive_key` に替える) で 7 箇所 / 2 file (derive / ec)。計 90 箇所。
  verify・export・構築と、(d) 以外の
  import は draw しない。OAEP は aws-lc-rs (D5)。§5.3 T-trip が他の draw する呼び出し (`decrypt_blinded` 等) を
  禁止するので、この一覧は閉じている。
- **mapping は 1 箇所**: `rsa_error(err: rsa::Error, rng: &mut TryClosureRng) -> AlgorithmError` (NEW、`rsa.rs`)。
  `Error::Rng` なら `take_error()` の error (seam の error、VM では `OperationError("OS CSPRNG failure (…)")`、
  `crates/script/elidex-js/src/vm/host/subtle_crypto/ops.rs:199-202`、または D2 の予算切れ) を返し、それ以外の error は
  今の写し方のまま。(a)–(c) の呼び出し側はすべてこの関数を通す。(d) は rsa の error を経ないので、`rsa/recover.rs` の中で同じ
  `take_error()` を読み、seam の error はそのまま返し、予算切れだけを D10 の DataError に写す (D10、PM 1607)。`take_error()` が空なのに `Error::Rng` が来たら generic な
  OperationError (内部の不整合)。EC は `?` で元の error を受けるので、挙動は変わらない。
- 署名の前の entropy probe (`ENTROPY_PROBE_LEN`、`rsa.rs:150`、`rsa/signing.rs:56-69`) は削除する。probe があったのは、
  代替列で予測可能な blinding をしたまま秘密鍵の操作が走るのを防ぐためだった。fallible な RNG では、blinding の draw
  が失敗した時点で操作は中断する。
- **rsa の `getrandom` feature は無効にする。** VM が entropy を持つ (I2)。rsa の既定の経路 (rng 引数なしの `sign` /
  `decrypt`) は、注入も test もできない 2 本目の OS RNG の経路になる。無効にすると、それらの経路は blinding しない
  経路になる (R11)。そのため source tripwire で呼び出しそのものを禁止する (§5.3 T-trip)。

**D4. 依存を 1 つの世代にそろえる。** **[設計原則: One issue, one way]**

- `rsa = { version = "0.10", default-features = false, features = ["std", "encoding", "pkcs1v15"] }`
  (`getrandom` と `hazmat` は無効)。`pkcs1v15` は RSASSA-PKCS1-v1_5 の署名に要る。これによって `Pkcs1v15Encrypt` も
  型として現れるが、WebCrypto に RSAES-PKCS1-v1_5 は無く、T-trip が使用を禁止する。`encoding` が pkcs1 0.8 を
  `alloc` 付きで入れる (R19、multi-prime の decode / encode に要る)。
- **pem (事実の訂正、PM 1607)**: `encoding` は pkcs1 / pkcs8 の `pem` feature も有効にする。rsa 0.10.0 の `encoding` の feature は
  `encoding = ["dep:pkcs1", "dep:pkcs8", "dep:spki"]` で、その pkcs1 / pkcs8 の依存は rsa の manifest で
  `pkcs1 = { version = "0.8", optional = true, default-features = false, features = ["alloc", "pem"] }` /
  `pkcs8 = { version = "0.11", optional = true, default-features = false, features = ["alloc", "pem"] }` と宣言されている
  (rsa-0.10.0 `Cargo.toml.orig:68` (feature) と `:40-41` (依存)、正規化した `Cargo.toml:167-183`)。したがって pem を外す構成は無い。workspace の
  Cargo.toml にあった「pem は入れない」旨の comment は既に無い。elidex は pem の API を使わない (DER と JWK だけ)。
- workspace の `sha1` / `sha2` を `features = ["oid"]` にし、`sha1-oid` / `sha2-oid` の alias を削除する
  (`Cargo.toml:164-168` と crate の manifest)。DigestInfo の prefix と PSS / MGF1 の型は、hash.rs と同じ 0.11 の
  crate から来る。`oid` は additive な feature (他の dependent への影響は F6)。
- 直接の依存 `rand_core = "0.6"` を削除する (`Cargo.toml:169-176`、crate の manifest:32)。代わりに rand_core 0.10 を直接の依存に
  する (下の「rand_core 0.10 を直接の依存にする」、PM 1609)。dev-dependency の
  `rand_chacha = "0.3"` (rand_core 0.6 の世代) は、lock に既にある `rand_chacha 0.9` に替える。test の seed を作る
  RNG は closure で包まれていて rsa の trait とは独立しているので、世代を選んでも結合は生まれない。
- lock から消えるもの: rsa 0.9.10、num-bigint-dig、rand 0.8、rand_chacha 0.3、rand_core 0.6 (他に dependent が
  いないとき。`rand 0.8 ← num-bigint-dig` だけ)、signature 2、pkcs1 0.7、pkcs8 0.10、spki 0.7、der 0.7、const-oid 0.9
  (2026-12-06 に Cargo.lock を `tomllib` で走査し、dependent の一覧を確認)。増えるもの: crypto-primes 0.7、
  hmac 0.13 (rsa の依存)、pkcs1 0.8。manifest に増える直接の依存: crypto-bigint (下。lock には elliptic-curve の依存として既に
  あり、0.7.10 → 0.7.11 の bump だけ)。
- **crypto-bigint を直接の依存にする (PM 1607)** **[設計原則: One issue, one way、Security by structure]**: workspace の
  `Cargo.toml` に `crypto-bigint = { version = "0.7.11", default-features = false, features = ["alloc"] }` を足し、crypto crate
  の manifest から `crypto-bigint = { workspace = true }` で使う。D7 / D10 の code (`rsa/components.rs`、`rsa/recover.rs`) は
  `crypto_bigint::` で import する。
  - feature: `alloc` は crypto-bigint 0.7.11 の feature で (`Cargo.toml:64` の `alloc = ["serdect?/alloc"]`)、
    `BoxedUint` (`src/lib.rs:182-183` の `#[cfg(feature = "alloc")] pub use crate::uint::boxed::BoxedUint;`、`src/uint.rs:64-65`) と
    `BoxedMontyForm` / `BoxedMontyParams` (`src/modular.rs:36-37`) はこの feature の下にある。直接の entry は crypto-bigint の
    `rand_core` feature を有効にしない (D10 の乱数は seam から byte で取る、D10 手順 3)。graph で統合される feature は rsa の
    `["zeroize", "alloc"]` (rsa-0.10.0 `Cargo.toml:137-143`)、elliptic-curve 0.14.3 の `["hybrid-array", "rand_core", "subtle", "zeroize"]`
    (`Cargo.toml:127-136`)、crypto-primes 0.7.2 の `["rand_core"]` (`Cargo.toml:70-72`) の和で、直接の entry が足す feature は無い
    (`alloc` は rsa が既に有効にしている)。`rand_core` feature は EC と crypto-primes が有効にするので graph には入る。
  - EC の crate の re-export (`elliptic_curve::bigint::…`) を経ない理由: rsa 0.10.0 が re-export するのは `BoxedUint` だけで
    (`src/lib.rs:253`、`pub use crypto_bigint::BoxedUint;`)、D10 が使う `modular` / `Odd` / `NonZero` / `Resize` 等は無い。それらを
    `elliptic_curve::bigint` から借りると、RSA の code が EC の crate の re-export に依り、crypto-bigint の版の下限が
    elliptic-curve の要件 (lock の elliptic-curve 0.14.3 では `0.7.8`、`elliptic-curve-0.14.3/Cargo.toml:127-128`) で決まる。直接の
    依存にすれば、crypto-bigint の世代は 1 つで、elidex のコードの import の経路が 1 つになり (I6。graph の edge は直接・rsa・
    elliptic-curve・crypto-primes の複数のまま)、R16 の下限 0.7.11 (F8 / F12 で読む版、I8 の根拠) が lock だけでなく manifest に書かれる。
  - workspace の `Cargo.toml:138-143` の comment (RUSTSEC-2026-0387) を同じ commit で書き換える **(PM 1609)**: 今の文は「crypto-bigint
    ≥ 0.7.6 は 0.14 の EC の line からしか届かない」「≥ 0.7.6 は Cargo.lock が保証する」「elliptic-curve 0.14 / primefield の要件は
    ^0.7.5 だけ」と書いており、直接の依存の後は偽になる。新しい crypto-bigint の entry の comment に畳み、下限 0.7.11 は manifest が
    持つこと (rsa 0.10.0 の要件 = R16、F8 / F12 で読んだ版 = I8 の根拠)、それが RUSTSEC-2026-0387 の修正版 ≥ 0.7.6 を含むこと、
    crypto-bigint は直接・rsa・EC の 0.14 の line から同じ 1 つの版に届くことを書く。D9 の一覧にも入れる。
- **rand_core 0.10 を直接の依存にする (PM 1609)** **[設計原則: One issue, one way]**: crypto-bigint と同じ規則 (PM 1607 (1)) を
  rand_core に当てる。D4 の例外にする案は退けた (PM 1609)。workspace の `Cargo.toml` の `rand_core = "0.6"` の entry (上) を
  `rand_core = { version = "0.10", default-features = false }` に替え、crypto crate の manifest から `rand_core = { workspace = true }` で
  使う。同じ実装の commit で、`rng.rs` の `use elliptic_curve::rand_core as rand_core10;` (base `rng.rs:22`、base から在る行。実装の WIP
  では `:27`) と `rsa/recover.rs` (NEW) の `elliptic_curve::rand_core::TryRng` (実装の WIP の `:49`) を `rand_core::` の import に替える。
  - 版: rsa 0.10.0 (`Cargo.toml:185-187`)・elliptic-curve 0.14.3 (`Cargo.toml:176-178`)・crypto-primes 0.7.2 (`Cargo.toml:84-86`) は
    どれも `rand_core = { version = "0.10", default-features = false }` を要求し、lock は 0.10.1 の 1 つ。下限は rsa の要件と同じ `"0.10"`。
  - feature: rand_core 0.10.1 の manifest には `[features]` も `[dependencies]` も無く (`Cargo.toml` の table は `[package]` / `[lib]` /
    `[[test]]` / `[lints.*]` だけ)、`rng.rs` / `recover.rs` が使う `TryRng` (`src/lib.rs:189`) と `TryCryptoRng` (`:249`) は無条件。したがって
    `features` は書かない。`default-features = false` は他の dependent と同じ形で、0.10.1 では効果が無い。
- **PR が持つ証拠 (PM 1609 で差し替え)**: crypto-bigint と rand_core のそれぞれについて (a) と (b) を PR 本文に書く。
  - (a) `cargo tree -i crypto-bigint` が 1 つの版 (rsa 0.10 が使うのと同じ 0.7.11 以上の版) に解決され、elidex-api-crypto・rsa・
    elliptic-curve・crypto-primes がその 1 つに依る (版が 2 つあると `-i crypto-bigint` は曖昧さの error で止まる)。rand_core は lock に
    0.9 も残るので `cargo tree -i rand_core@0.10` で引き、1 つの版 (0.10.1 以上) に elidex-api-crypto・rsa・elliptic-curve が依ること。
  - (b) Cargo.lock の entry の数: `/usr/bin/grep -c '^name = "crypto-bigint"$' Cargo.lock` = 1。`/usr/bin/grep -c '^name = "rand_core"$' Cargo.lock`
    = 2 (0.9.5 と 0.10.1。0.9 は I6×I7 の dependent が持つ) で、そのうち 0.10 の entry は
    `/usr/bin/grep -A1 '^name = "rand_core"$' Cargo.lock | /usr/bin/grep -c '^version = "0\.10\.'` = 1。対照: 同じ式で、lock に 2 つある
    ことが分かっている `sha2` (0.10.9 と 0.11.1、I6×I7) が 2 を返すことを先に確かめる (実装の WIP の lock で crypto-bigint 1、rand_core 2、
    sha2 2。base `a15f483d` の lock では crypto-bigint 1 (0.7.10)、rand_core 3 (0.6.4 / 0.9.5 / 0.10.1)。2026-12-06)。
  - `cargo deny check` はこの証拠にならない: `deny.toml` の `multiple-versions = "warn"` (base `deny.toml:119`、ignore の block を消した
    後は `:60`) により、重複は警告として出るだけで bans の検査は通る。

**D5. aws-lc-rs: OAEP の backend として残す。** **[設計原則: Security by structure。測定 (段 3) が無いので決まる]** (PM 1580 (b))

- aws-lc-rs を選んだ理由は 2 つあった (`rsa/oaep.rs:8-24`)。(2) label を任意のバイト列で扱えることは、0.10 で
  解消した (R14)。(1) constant-time の復号については、**0.10 の Marvin の修正は hardening であって証明ではない** (R2)。
  `cargo checkct` / BINSEC の harness は upstream にある (CHANGELOG Added) が、timing の実測の結果はまだ出ていない。
- 復号は、Marvin が狙う、秘密鍵の chosen-ciphertext の oracle そのものである。今の backend は既に稼働しており、
  aws-lc-rs は workspace の TLS stack が使い続けるので、build graph から外れることもない (`Cargo.toml:177-186`)。
  backend を差し替えるには、差し替え先について良い方向の証拠が要る。それはまだ無い。したがって残す。
- 残すことのコスト (正直に書く): RSA の backend が 2 つのまま (One issue, one way の未収束が 1 点残る)。OAEP の鍵は
  2048..=8192 bit に制限されたまま (VM-defined。`rsa.rs:95-118`)。multi-prime の OAEP の鍵を受けられない (下の bullet)。
  差し替えれば、これらは消える。
- **RSA-OAEP の multi-prime の秘密鍵は NotSupportedError** (PM 1592 = (a)、user「for now」)。**[VM-defined の制限。理由は本節
  (段 2)。仕様に対する欠陥]** §22.4.4 pkcs8 step 6 / jwk の d の分岐 step 10.3 の後 (鍵が RFC3447 で有効と分かった後) に、
  素数が 3 個以上 (pkcs8 の otherPrimeInfos、JWK の `oth`、D10 で 3 個以上が求まった CRT の欠けた JWK) なら NotSupportedError を
  投げる。仕様はここで受けることを求める — RFC3447 §3.2 は u ≥ 2 個の素数の鍵を有効とし、§22.4.4 は有効な鍵に対して pkcs8
  step 7「Let key be a new CryptoKey that represents the RSA private key identified by rsaPrivateKey.」、jwk step 10.4「Let key
  be a new CryptoKey representing privateKey.」と続け、NotSupportedError は format が spki / pkcs8 / jwk のどれでもない時の枝
  だけにある (webref body `#rsa-oaep-operations-import-key`)。したがってこれは RFC3447 §3.2 と §22.4.4 の pkcs8 step 6–7 /
  jwk step 10.3–10.4 に対する欠陥である。理由: 復号の backend (本節) の aws-lc-rs が version two-prime 以外を
  `RSA_R_BAD_VERSION` で拒否する (aws-lc-sys-0.45.0 `aws-lc/crypto/rsa_extra/rsa_asn1.c:144-147`、R21)。受けても decrypt が
  必ず失敗する鍵を作らず、import の時点で欠陥を見える形にする。RSASSA / RSA-PSS (rsa crate) の multi-prime は受ける
  (PM 1586 Q-A)。検査は `private_key_from_parts` の呼び出し側で variant が OAEP の時だけ行い、comment にも「VM-defined、
  RFC3447 §3.2 / §22.4.4 に対する欠陥、理由 = D5 (aws-lc の two-prime 限定)」と書く。解除の条件は
  `#11-rsa-oaep-backend-reunify` が持つ (§9)。user の「for now」により、その slot の Re-eval (2027-01-31) で見直す。
- 再評価: 新しい slot `#11-rsa-oaep-backend-reunify` (§9)。encrypt (公開鍵の操作) も、今と同じく aws-lc-rs に残す。
  encrypt と decrypt を同じ実装にしておけば interop が保証される (`rsa/oaep.rs:22-24`)。

**D6. deny.toml と Dependabot。** **[仕様の外: supply chain の方針。PM 1577 / 1487]**

- `deny.toml:15-73` の RUSTSEC-2023-0071 の entry と comment block を丸ごと削除する。rsa 0.10.0 は advisory の
  patched version であり、ignore は要らなくなる。偽の理由も残らない。CT の根拠は D5 と T-trip に移る。
- `.github/dependabot.yml:23-39` の rsa / rand_core / rand_chacha の 3 つの hold と comment を削除する (書かれていた
  removal trigger は「rsa 0.10 stable」で、それが発火した)。**brief に無かった file だが、この PR の範囲に入れる。**
- PM 1487: この PR は、修正版の無い advisory を新しく ignore しない。新しい依存 (crypto-primes 0.7 / hmac 0.13 /
  pkcs1 0.8) に advisory が出た場合は ignore せず、PM に上げる。

**D7. 鍵の成分は自前の seam で読み書きする。成分の精度は揃えずに渡す (揃えるのは rsa と D10、PM 1609)。** **[仕様。精度: 設計原則 (設計優先、One issue, one way)]**

- pkcs8 step 4 は rsaEncryption 以外の OID を DataError にする。0.10 の `from_pkcs8_der` は `id-RSASSA-PSS` を受ける
  (R9)。そこで `decode_rsa_pkcs8` (NEW) が `PrivateKeyInfoRef` を読み、OID が rsaEncryption であること (step 4) と
  parameters が NULL であることを確かめる (spki の `decode_rsa_spki` と同じ形。`rsa.rs:243-259`)。
- parameters NULL の担当 step **[仕様、読み。PM 1601 で受けた]**: step 4 が比べるのは OID の field だけで、step 6 の検査は内側の rsaPrivateKey に
  かかる (webref body `#rsassa-pkcs1-operations-import-key`、2026-12-06)。担当は step 2–3 と読む: step 2 の「parse a privateKeyInfo」
  (`#concept-parse-a-privateKeyInfo`) は RFC5208 の PrivateKeyInfo の parse で、その AlgorithmIdentifier の parameters の型は
  algorithm が定め、rsaEncryption では NULL (RFC3447 Appendix A.1、SHALL。同等の後継は RFC 8017 Appendix A.1、§1)。つまり NULL は step 2 の RFC5208 の parse の一部として
  要求され、それ以外の値は parse の error で step 3 の DataError。spki も同じ形
  (spki step 2–3)。`rsa.rs:237-238, 245` の comment は step 4 としているので D9 で直す。
  そのうえで pkcs1 0.8 の `RsaPrivateKey` から n / e / d / 素数 (p、q と `other_prime_infos` の各 r_i) と CRT の成分を
  取り出す。version と otherPrimeInfos の不一致は pkcs1 の decode が拒否する (R19)。crate の `TryFrom` は multi-prime を
  拒否する (R19) ので使わない。
- 書き出しは `encode_rsa_pkcs8` (NEW) が pkcs1 0.8 の `RsaPrivateKey { other_prime_infos, … }` を組み立てる (crate の
  `to_pkcs1_der` は multi-prime を拒否する、R19)。d_i = d mod (r_i − 1)、t_i = (r_1 ⋯ r_{i−1})^−1 mod r_i
  (RFC3447 §3.2)。import の時に保存形を作る経路と export の経路はこの 1 本を通る (I5)。JWK の `oth` も同じ値を出す。
- **長さの上限 (PM 1614、I8)** **[仕様は沈黙 → 設計原則 (Security by structure、One issue, one way、Ideal over pragmatic)。n より長い成分が
  鍵の範囲の外だという読み: RFC 3447 §3.2 (同等の後継 RFC 8017 §3.2、delta 2)]**: `from_be_slice_vartime` は精度を `bitlen::from_bytes(len)` = `mul(len, 8)` で求める
  (crypto-bigint-0.7.11 `src/uint/boxed/encoding.rs:52-53`、`src/bitlen.rs:70-76`)。`mul` は debug では `checked_mul(…).expect("u32 overflow")`
  (`:72`) で 2^29 octet を超えると panic し、release では素の `*` で wrap する (elidex の `[profile.release]` は overflow-checks を設定しない)。
  wrap した精度では `from_be_slice_truncated` が下位の octet だけを残す。例: pkcs8 の privateExponent を 2^29 + 256 octet (0x01、0 の列、
  本物の d の 256 octet) にすると、release では本物の d として読まれて import が成功し (page が渡したのとは別の d を受ける)、debug では page の
  内容で panic する (I8)。p / q / `oth` の r、JWK の dp / dq / qi / `oth` の d / t、D10 の d も同じで、n では 16384 bit の上限を素通りする
  (wrap した後の n の bit 長を検査するため)。der の Length の上限は u32::MAX (der-0.8.2 `src/length.rs:69`)、ArrayBuffer の上限は usize なので、
  page から届く (memory が許せば)。review iii の IMP-1。
  - **置き場所は 1 つ: decode** (`rsa/components.rs`)。各成分の octet 列を `BoxedUint` にする**前に**、有効な octet 数 (先頭の 0 の octet を
    除いた数) で次の順に検査する。spki / pkcs8 / JWK (公開鍵・秘密鍵) のすべてと、D10 に渡る d がこの 1 本を通る。
    **上限を測る slice と読む slice は同じものにする (delta 2、round 4 の IMP-2)**: `decode_uint` はまず先頭の 0 を除き (既存の
    `minimal_be`、base `rsa/keygen_params.rs:17`)、その除いた slice で長さを測り、同じ slice を `from_be_slice_vartime` に渡す。符号化の
    slice をそのまま読む形にすると、上限 (有効な octet 数) と `bitlen::mul(len, 8)` が見る長さ (符号化の octet 数) が別の量になり、先頭の
    0 で膨らませた成分が上限を通ったまま溢れに届く。JWK の `decode_member` と DER の der が最小の符号化を強制することは第 2 の線であって、
    この保証の根拠にしない (decoder の規則は版や経路で変わり得る、Security by structure):
    1. n: 有効な octet 列から求めた bit 長 (L_n を有効な octet 数として 8·(L_n − 1) + 先頭の octet の bit 長) が
       `MAX_RSA_IMPORT_MODULUS_BITS` (16384) を超えれば **NotSupported**。error class は base が上限を超えた modulus に今返すものと同じ:
       base `rsa.rs:857-864` `check_modulus_bits` の `AlgorithmError::NotSupported("RSA modulus length exceeds the supported maximum")`
       (呼び出しは spki `:283`、pkcs8 `:296`、jwk `:400`)。段: Import Key に上限の step は無く (§20.9.4、D1 の「import の上限 16384」の行)、
       仕様の step に帰さない **VM-defined** の capability の境界である (base の doc `rsa.rs:848-856`「A capability boundary, not malformed
       material → NotSupported」)。上限が要ることは段 2、値は段 3 (D1 の上限の bullet)。`check_modulus_bits` は octet 列の bit 長を受ける形に
       して decode の中から呼び、decode の後の呼び出し (base `rsa.rs:283, 296, 400`、実装の WIP `rsa.rs:258, 378`) は削除する (One issue,
       one way: n の上限の検査は 1 か所)。
    2. e: 下の「e の検査」(上限を超えれば NotSupported)。
    3. それ以外の成分 (d、素数 p / q / `oth` の r、dp / dq / qi、`oth` の d / t): 有効な octet 数が L_n を超えれば **DataError** — jwk の d の
       分岐の step 10.3 (§21.4.4 は step 9.3)、pkcs8 step 6 (D1 の d ≥ n の行、D10 の「error の写し方」と同じ写し方)。
  - 根拠: WebCrypto は成分の長さに上限を置かない — Import Key の steps に長さの枝は無い (§1 の表) **[仕様は沈黙]**。そこで段 2 で決まる:
    (a) **Security by structure** — page の内容で abort しないこと・page が渡したのと別の値を黙って受けないこと (I8) を、上流の型の溢れの
    条件 (版で変わり得る) に依らず decode の入口で構造的に保証する。(b) **One issue, one way** — 長さの検査を decode 1 か所に置き、成分ごと・
    経路ごとに散らさない。n の上限の検査も同じ場所に寄せる。(c) **Ideal over pragmatic** — 2^29 octet を「現実には来ない」として放置せず、
    範囲の外の値を値の検査より前に拒否する。n より長い成分が鍵の範囲の外だという読みは RFC 3447 §3.2 (RSA private key) による — WebCrypto の
    Import Key が規範として引くのは [RFC3447] である (spki step 6・pkcs8 step 6・jwk step 10.3 の「valid … according to [RFC3447]」、webref body
    webcrypto-2 `#rsassa-pkcs1-operations-import-key` で 2026-12-11 に確かめた)。次の引用は同等の後継 RFC 8017 §3.2 の本文
    (rfc-editor.org の rfc8017.txt を 2026-12-06 に読んだ):「The RSA private exponent d
    is a positive integer less than n」、「the two factors p and q are the first two prime factors of the RSA modulus n」、「the CRT exponents dP
    and dQ are positive integers less than p and q, respectively」、「the CRT coefficient qInv is a positive integer less than p」、「The factors
    r_i are the additional prime factors of the RSA modulus n.」、「Each CRT coefficient t_i (i = 3, ..., u) is a positive integer less than r_i」。
    RFC 3447 §3.2 の本文がこれと同じ文言であることは **確かめていない** — RFC は webref の対象外 (`webref specs rfc3447` は 0 件、
    2026-12-11) で、この改訂では WebFetch を使わないので RFC 3447 の本文を読んでいない。実装の前に rfc3447.txt の §3.2 を読んで
    この段落を確かめる (F8 の一覧に入れる)。素数は n の約数なので ≤ n、他の値は n 以下の値
    より小さい。有効な octet 数が L_n を超える値は ≥ 256^{L_n} > n なので、どれも有効な鍵の成分になれない。`oth` の d (d_i) だけは §3.2 が
    上限を書かず「e * d_i == 1 (mod (r_i - 1))」だけを課すが、elidex は d_i を組み立てた鍵の d mod (r_i − 1) (< r_i ≤ n) と数値で比べる
    (`validate_jwk_crt`) ので、L_n を超える d_i はもともと受けられない値で、上限は受け入れを変えない (pkcs8 の CRT の field は decode しない、
    実装の WIP `rsa/components.rs:162-164`)。
  - ちょうど上限の成分 (L_n octet) は長さの上限では拒否しない — 値の検査に進む (d < n なら受け、d ≥ n は crate の R8 で DataError。CRT の
    値は `validate_jwk_crt` の整合)。L_n ≤ 2048 なので、上限を通った成分の `mul(len, 8)` は ≤ 16384 で溢れない。
  - これは**長さの上限であって精度の正規化ではない**: 上限を通った成分は有効な octet 数のまま (上限を測った slice のまま) `from_be_slice_vartime` で読み (下の「精度」)、
    n の精度に揃えない。X13 は欠番のまま。
  - 実装の WIP の既存の欠陥も同じ検査で塞ぐ: `public_pair` / `decode_rsa_pkcs8` の n は `decode_public_uint` で読んでから
    `check_modulus_bits` を呼ぶ (WIP `rsa.rs:258, 378`) ので、512 MiB 以上の n が切り詰められてから上限を検査される (base の num-bigint
    には無かった欠陥。review iii)。
  - 退けた案: 全成分に共通の固定の上限 (例 2048 octet) — n の上限と別の定数が増え、n より長い成分を値の検査まで通す。上限は n から決まる
    ので、n の octet 数に結び付けるほうが範囲 (RFC 3447 §3.2) に沿う。
- **e の検査を 1 つにする (PM 1614)** **[設計原則: One issue, one way。error class は D1 の「import の e」の行と上限の bullet の段のまま
  (VM-defined NotSupported)]**: base と実装の WIP では、spki と JWK は decode した e に `check_public_exponent` (base `rsa.rs:876-883`) を
  掛けて 2^33 − 1 を超える e を NotSupported にするが、pkcs8 は掛けない (base `parse_pkcs8` `:293-298`、WIP `rsa.rs:269-275`) ので、crate の
  `PublicExponentTooLarge` (rsa-0.10.0 `src/public_key.rs:246-247`) が DataError になる (base の doc `rsa.rs:871-874` が「a rare divergence」と
  書いていた不一致。review iii の範囲外の注記)。pkcs8 も同じ検査を通す: e の検査は上の decode の順序の 2 番目 (n の上限の後、他の成分の
  長さの前) に置き、3 つの format がここを通る。
  - **式は 1 つ: `exceeds_max_pub_exponent(e: &[u8]) -> bool` (NEW、`rsa/components.rs`、delta 2、round 4 の IMP-1)**。先頭の 0 を除いた
    slice (`minimal_be`) の長さが `MAX_PUB_EXPONENT` の octet 数 (2^33 − 1 は 33 bit なので 5。定数から `div_ceil(8)` で導き、5 を書き写さない)
    を超えれば値を読まずに true、以下なら u64 に畳んで `MAX_PUB_EXPONENT` と比べる。`BoxedUint` は作らない。e の長さの上限はこの cap
    そのものなので、e に別の長さの検査は置かない。呼び出し側は 2 つで、どちらもこの述語を呼び、error class だけを持つ:
    1. import: `check_public_exponent` (octet 列を受ける形にする) が true を **NotSupportedError** に写す (VM-defined の capability の境界。
       下の段)。spki / pkcs8 / JWK (公開鍵・秘密鍵) が decode の中でここを通る。
    2. generate: `validate_rsa_generate_capability` (base `rsa/keygen_params.rs:26-46`) が true を **OperationError** に写す (Generate Key
       step 4、§20.9.3。D1 の「generate の e の上限」の行)。base はここに別の写し (`e.len() > 8 || fold(u64) > MAX_PUB_EXPONENT`、
       `:37-39`) を持ち、閾値の octet 数 (8) が import の側 (5) と違っていた。受け入れる値の集合は同じだが、式が 2 つあると片方だけを
       変える変更が通る (One issue, one way)。この写しを削除して述語の呼び出しにする。
    受け入れる値 (≤ 2^33 − 1) は base と同じで、どの経路の観測も変わらない。値の境界 (両方の呼び出しで 2^33 − 1 を受け 2^33 を拒否する) は §5.2
    T-e-cap-shared が固定し、両方が同じ述語を通ること (`MAX_PUB_EXPONENT` を引くのは `exceeds_max_pub_exponent` の中だけ) は §5.2
    T-trip-decode の (b) が source で固定する (round 5 の MIN-3)。
  - error class は spki / JWK の側 (NotSupported) に揃える: その段は D1 の上限の bullet (上限が要ることは段 2
  (Concurrency by ownership の DoS)、値は crate の `MAX_PUB_EXPONENT` で段 3) で、base の doc の言う「an over-cap e is an unsupported
  capability, not malformed material」(`rsa.rs:869-871`)。pkcs8 だけを DataError にする理由は仕様にも原則にも無い (仕様は e の上限を書かず、
  base の不一致は `from_pkcs8_der` が e を中で読んでいたことの帰結)。D10 の「検査の順序」(e の上限 → `public_key_from_parts`) はこの順序の
  一部である。
- **精度 (PM 1609、I8)**: `decode_uint` (NEW) は、上の長さの上限を通った各成分 (n、e、d、素数、dp / dq / qi、`oth` の r / d / t) を **有効な octet 数のまま**
  (上限を測った、先頭の 0 を除いた slice をそのまま、delta 2)
  `BoxedUint` にする (`from_be_slice_vartime`、精度は octet 数 × 8 を limb に切り上げた幅、crypto-bigint-0.7.11
  `src/uint/boxed/encoding.rs:52-54`)。n の精度に揃える段 (draft 8 + delta 1 の「精度の正規化」) は置かない。理由
  **[設計原則: 設計優先 (dead code は接続するか削除)、One issue, one way (精度の正規化を 2 か所に置かない)]**: 精度を揃えるのは rsa の
  責務 (`from_components_inner` が d を `try_resize(n.bits_precision())` で揃え、素数を `resize_unchecked(prime_bits)` で揃える、
  rsa-0.10.0 `src/private_key.rs:247-251, 293-299`) と D10 自身の責務 (d を P に `resize`、実装の WIP `rsa/recover.rs:129`。他の値は n から
  導くので W) で、elidex の decode での正規化はどの呼び出しも支えていない (下の列挙)。
  - 列挙 (2026-12-06): (i) crypto-bigint 0.7.11 の精度の `assert` / `debug_assert` を
    `/usr/bin/grep -rn -E '(debug_)?assert(_eq)?!\(.*(precision|nlimbs|len\(\))' src/uint/boxed src/modular src/uint/ref_type` で並べた
    (対照: draft が引いていた `ct_select` の `src/uint/boxed/ct.rs:53` が同じ式で hit する。他に `ct.rs:65` (`ct_swap`)、`add.rs:50`、
    `sub.rs:52`、`src/modular/boxed_monty_form.rs:37`、`src/uint/boxed/mul_mod.rs:25`、`invert_mod.rs:111` 等)。(ii) elidex 側で page 由来の値が届く呼び出しを、実装の
    WIP の `rsa.rs`・`rsa/components.rs`・`rsa/recover.rs`・`rsa/signing.rs` に
    `/usr/bin/grep -n -E 'ct_select|ct_swap|BoxedMontyForm::new|carrying_add|wrapping_add|wrapping_sub|mul_mod|add_mod|sub_mod|neg_mod|invert|gcd\(|== \*|!= |ct_eq|ct_lt|ct_ne|concatenating_mul|checked_mul|\.rem\(|div_rem'`
    で並べた (対照: `rsa/recover.rs:174` の `BoxedMontyForm::ct_select` が hit する)。
    **(i) の式の漏れ (review iii、PM 1614)**: (i) の式は `assert` の形だけを拾い、`expect` を拾わない。そのため `from_be_slice_vartime` の
    bit 長の計算 (crypto-bigint の `bitlen.rs` の `mul` の `expect("u32 overflow")`) が列挙から落ち、長さの上限が無いまま「page の入力で panic しない」と読んでいた。
    (i') として decode の経路の `expect` / `debug_assert!` / `panic!` を
    `/usr/bin/grep -rn -E '\.expect\(|debug_assert!\(|panic!\(' src/bitlen.rs src/uint/boxed/encoding.rs` で並べた (2026-12-06。test module の
    hit (`encoding.rs` の 600 行台) を除く): `src/bitlen.rs:72` (`mul` の `expect("u32 overflow")`、len > 2^29 octet で debug の panic、release は
    wrap)、`:65` (`usize_to_u32` の `debug_assert!`、len ≥ 2^32、release は `as u32` の切り詰め)、`src/uint/boxed/encoding.rs:40, 85`
    (`from_be_slice_truncated` / `from_le_slice_truncated` の `expect("should fit in requested precision")`。精度を `from_bytes(len)` から求める限り
    当たらない)。前 2 つは長さの上限 (上) で届かなくなる (上限を通った成分は ≤ 2048 octet)。F8 はこの (i') を一覧に入れる。
  - 結果: 精度の違いで `assert` に当たる、または誤った結果になる呼び出しは 0。(a) D10 の `ct_select` (`:174`)・`ct_swap` (`:220`)・
    `BoxedMontyForm::new` (`:170`)・`gcd` (`:178`) の値は全部 n (と n から作った params) から導かれ、g は `rem(m)` が除数の精度で返す
    (`src/uint/boxed/div.rs:54`、戻り値の型は除数の型) ので W。d が使われるのは `is_zero`・`ct_lt(n)`・`resize(P)` だけで、`ct_lt` は精度に依らない
    (重なる limb を比べ、はみ出した limb の非 0 を見る、`src/uint/ref_type/cmp.rs:122-140`)。`pow_bounded_exp(&r, P)` の `r` は精度 P の k から
    作る。(b) `validate_jwk_crt` の `supplied == *expected` (実装の WIP `rsa.rs:467`) の `PartialEq` は `UintRef` の `ct_eq` で精度に依らない
    (`src/uint/boxed/cmp.rs:25-29`、`src/uint/ref_type/ct.rs:16-31`)。(c) `crt_values` / `encode_rsa_pkcs8` / export が触るのは crate が揃えた後の
    値。(d) crate の中: `check_public` の `e >= n` と e の範囲の比較 (`src/public_key.rs:242-248, 258`) は `PartialOrd` (精度に依らない、
    `cmp.rs:37-41`。crate 自身が e を `BoxedUint::from(u64)` と比べている)、公開鍵の操作は指数の bit 数に `e.bit_width()` を渡す
    (`src/algorithms/rsa.rs:36`) ので e の精度は効かない。(e) n: `decode_uint` が先頭の 0 を除いた slice を読む (delta 2) ので、n の精度は
    n の bit 長を limb に切り上げた幅と常に等しい。JWK が最小の Base64urlUInt だけを通し (`decode_member`)、DER で der が非 canonical な
    INTEGER を拒否する (§5.2 T-normalize の PM 1609 の段落) ことは第 2 の線である。
  - n より長い成分は decode の長さの上限が拒否し、上限の内側で値が範囲の外の成分は crate が拒否する (§3.1)。n = 0 と偶数の n は `Odd::new` の失敗で DataError (crate の `InvalidModulus`)。
  - 実装 (WIP) で消すもの: `components.rs` の module doc の「Precision normalization」、`modulus_precision`、`public_pair` の n / e の
    `resize`、`decode_component` / `decode_rsa_pkcs8` の精度の引数、`recover.rs` の `g_precision` と doc の「`n`, `e`, `d` are at the modulus
    precision」。長さの上限 (PM 1614) で置き換えるもの: decode の後の `check_modulus_bits` / `check_public_exponent` の呼び出し (WIP `rsa.rs:258-259, 378-379`)
    と、上限の前に n / e を読む `decode_public_uint` の使い方 (`public_pair`、`decode_rsa_pkcs8`)。delta 2 で書き換えるもの: WIP `rsa.rs:944-953`
    の `check_public_exponent` の doc comment (「Checked on the JWK + spki paths」と、pkcs8 は crate の DataError になる「a rare divergence」
    (`:952`) の文。pkcs8 も同じ検査を通るので偽になる。octet 列を受けて `exceeds_max_pub_exponent` を NotSupported に写す、と書き直す
    — round 4 の MIN-3)、`validate_rsa_generate_capability` の e の式 (WIP `rsa/keygen_params.rs:38-40`、`exceeds_max_pub_exponent` の
    呼び出しにする、上の「e の検査」)。
- 秘密鍵は `private_key_from_parts` (NEW) で組み立てる。中身は `PrivateKey::from_components_with_wide_primes` 1 本で、
  pkcs8 の import、jwk の import、`reconstruct_private` (export / sign) のすべてがここを通る。素数が 3 個以上なら crate が
  modulus 幅にし、CRT を使わない blinded な経路で sign する (R18。RSA-OAEP では素数 3 個以上を NotSupportedError にする、D5)。CRT の欠けた
  JWK は D10 で素数を求めてから渡す (crate の `recover_primes` の経路、つまり素数を渡さない呼び出しは使わない)。R7 の通り、幅の方針は公開の設定として固定し、失敗してから retry
  することはしない。wide を選ぶ根拠: 釣り合わない素数を持つ 2 素数の鍵も有効な RFC3447 の鍵で、0.9 は受けていた。
- 退けた案: (a) half 幅 (crate の既定) — 釣り合わない鍵が DataError になる。仕様との差であり、VM-defined として
  正当化する根拠も無い。(b) 鍵の出自で幅を変える — `KeyMaterial` に新しい状態が要り、性能という段 3 の動機だけでは
  正当化できない。wide の性能コストは M-d (§6) で記録する。
- JWK の CRT の整合: 渡された dp / dq / qi と `oth` の d / t は、組み立てた鍵から計算した値と数値で等しくなければ
  DataError (`validate_jwk_crt`、`rsa.rs:476-492` を `oth` に広げる)。一部だけの CRT は DataError (JWA §6.3.2)。
- 公開鍵は `public_key_from_parts` (NEW。今の `bounded_public_key`、`rsa.rs:268` を改名) で組み立てる:
  `PublicKey::new_with_size_limits(n, e, 1..=MAX_RSA_IMPORT_MODULUS_BITS)` (rsa 0.10 surface)。

**D8. 置き場所と命名。** **[設計原則: 1000 行の規律、設計優先]**

- `rsa.rs` は 929 行ある。新しい seam をここに足すと 1000 行を超えるので、decode・encode・構築の seam を新しい submodule
  `rsa/components.rs` (NEW) にまとめる。中身は `decode_rsa_spki` (移動)、`decode_rsa_pkcs8` / `encode_rsa_pkcs8` (NEW)、
  `public_key_from_parts`、`private_key_from_parts`、`decode_uint` (NEW、`decode_biguint` を置き換える。読む前に長さの上限 (n の上限 → e の上限 → 他の成分の長さ) を検査し、上限を測った slice (先頭の 0 を除いたもの) をそのまま読み、精度は揃えない、D7、PM 1614 / delta 2)、`exceeds_max_pub_exponent` (NEW、e の上限の述語。import と generate が共有する、D7、delta 2)、`b64`、
  `oth` の組み立て。DER / JWK と鍵の構築という 1 つのまとまりで、既存の `rsa/oaep.rs` / `rsa/signing.rs` /
  `rsa/keygen_params.rs` と同じ形になる。`rsa.rs` は約 850 行、`components.rs` は約 400 行の見込み。D10 の復元は
  別のまとまり (n, e, d からの因数分解) なので `rsa/recover.rs` (NEW、約 200 行) に置く。
- `RsaPrivateKey` / `RsaPublicKey` は deprecated alias なので使わず、`PrivateKey` / `PublicKey` に改名する。
  `BigUint` は `BoxedUint` に置き換える (modulus は `NonZero`、素数は `Odd`)。
- `Pss<D>` は generic になった。`pss_scheme` は値を返す関数ではなく、hash ごとに分岐して
  `sign_pss::<D>` / `verify_pss::<D>` (NEW、generic) を呼ぶ形にする。`Pkcs1v15Sign` は generic でないので、
  `pkcs1v15_scheme` はそのまま残す。
- ECS の状態の置き場所は変えない: `CryptoKeyData` / `KeyMaterial` の形は変わらない。VM の host/ は marshalling の引数が
  1 つ増える: `subtle_crypto/ops.rs:266` / `:596` / `:762` の 3 箇所で、generateKey と同じ `fill_random` の closure
  (`getrandom::fill`、`ops.rs:200-201`) を渡す (algorithm は増えない。Layering の変化なし)。crate の側は `import_key` /
  `derive_key` の signature の変更が test 90 箇所 (D3 (d) の 83 + 7) に及ぶ。

**D9. comment の書き換えと allowlist。** 古い前提を書いている comment は、すべて同じ commit で直す:
`Cargo.toml:138-143` (RUSTSEC-2026-0387 の crypto-bigint の文。新しい crypto-bigint の entry の comment に畳む、D4、PM 1609)、
`Cargo.toml:154-163` (rsa)、`:164-176` (alias と rand_core 0.6。削除し、rand_core 0.10 の entry を置く、D4)、`:177-185` (aws-lc-rs: label の理由を削り、
CT の理由を D5 の文言にする)、crate の `Cargo.toml:15-19`、`lib.rs:27`、`rng.rs:1-20` (`ClosureRng` の記述を削除、
予算を書く)、`rsa.rs:10-20` (multi-prime を受ける)、`rsa.rs:59-64` (crate の上限 4096 → 8192)、`:73-77`、`:79-93` (D2 で
削除)、`rsa.rs:336-341, 409-430, 445-456` (multi-prime と CRT の欠けた JWK を受ける)、`jwk.rs:104-107` (`oth` を import に
使う)、`jwk.rs:175-176` (RSA の member は今は使われている。「PR-5 まで無視」の古い文を削る)、`rsa/oaep.rs:1-28, 74-81`、
`rsa/signing.rs:28-41, 56-67, 149-180`、`rsa.rs:237-238, 245` (今は step 4 と書いている parameters NULL の担当 step を step 2–3 に、D7、PM 1601)、`key.rs:263`、
`tests/rsa/roundtrip.rs:126-131, 465-469`、`tests/rsa/keygen.rs:2, 114-116, 141`、`tests/rsa/mod.rs:17`、`tests/rsa/oaep.rs:6`、
`tests/rsa/sign_verify.rs:37-39, 114, 158`。

- **allowlist** (`.claude/tools/ecs-mission-allowlist.tsv`、header は「行の削除だけを手で行う」): class T の行
  12–15 / 17 / 19 / 23 は、該当する行 (`rsa.rs:17, 18, 341, 425, 426, 452`、`tests/rsa/roundtrip.rs:466`) を消すか
  書き換えるので、同じ commit で削除する。class D の行 11 / 16 / 18 / 20 / 21 / 22 (`rsa.rs:536, 70, 72, 57, 58`、
  `tests/rsa/keygen.rs:96`) は **byte 単位で変えない** (D1 の段 (3) の根拠の行。row の書き換えは re-key の道具が無いので
  できない、`#11-ecs-mission-ratchet-rekey`)。`rsa.rs:53-54` の「§20.8.4 は §20.9.4 の旧番号、re-key slot の着地で直す」
  という印と行 21 の §20.8.4 も残す (その slot の Known residue)。`rsa.rs:536` は `generate` の中にあるので、D2 / D3 の
  変更でその行を動かしても文言は変えない。
- 新しく書く行でブラウザの名前に触れるものには tag を付ける (`tools` job の ratchet)。
- 検査: `git grep -n -w -E 'RUSTSEC-2023-0071|ClosureRng|sha[12][-_]oid|11-closure-rng-rand-core-06-bridge|11-rsa-keygen-search-budget' -- ':!Cargo.lock' ':!docs/plans/'`
  と `git grep -n -F 'rand_core 0.6' -- ':!Cargo.lock' ':!docs/plans/'` は 0 行になること (`-w` は `TryClosureRng` の中の
  `ClosureRng` に当たらない)。`git grep -n -w Marvin -- ':!Cargo.lock' ':!docs/plans/'` の hit は D5 / T-trip の文言の file
  (`Cargo.toml` の aws-lc-rs の comment、crate の `Cargo.toml`、`lib.rs`、`rsa/oaep.rs`、`tests/rsa/oaep.rs` の T-trip、
  `tests/rsa/mod.rs`) だけになり、`deny.toml` / `rsa/signing.rs` / `tests/rsa/keygen.rs` / `tests/rsa/sign_verify.rs` には無いこと
  (base では後者の 4 file に hit する)。対照として、同じ式が base では
  `deny.toml` / `rng.rs` / `rsa.rs` / `signing.rs` に hit し、`TryClosureRng` だけの行には hit しないことを先に確かめる。

**D10. n, e, d から全部の素因数を求める (CRT の欠けた JWK)。** (PM 1589 B1 = (a)、PM 1594 D10 = (b))
**[受けること: 仕様 (jwk step 10 / 9、JWA §6.3.2)。CT と置き場所: 設計原則 (Security by structure、Layering)。最初の成功で止める形と残る観測: 設計原則 (PM 1594)。T・g の作り方・葉の判定・順序: VM-defined]**

- 置き場所: `rsa/recover.rs` (NEW、elidex-api-crypto。vm/host ではない) の
  `recover_prime_factors(n: &BoxedUint, e: &BoxedUint, d: &BoxedUint, fill_random: &mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>) -> Result<Vec<BoxedUint>, AlgorithmError>`
  1 本 (PM 1607。実装の形を正とする)。予算 B_rec は中で求め (`recovery_draw_budget`、下の「RNG と予算」)、予算付きの
  `TryClosureRng` も中で作る。予算を引数に取る内側の関数 `recover_with_budget` は `rsa/recover.rs` の private。返す error は
  `AlgorithmError` だけで、専用の error 型は作らない: 鍵の性質による失敗は jwk step 10.3 の DataError をそのまま返し、seam の
  失敗は seam の error (OperationError) を変えずに返す (下の「error の写し方」)。e の値と素数の個数を問わない。`jwk_primes` は CRT の全部が欠けた時にここを呼び、得た素数を `private_key_from_parts` (D7) に渡す。
  呼ぶのは公開鍵の検査の後。保存形 (I5) は復元した素数を持つ PKCS#8 なので、`reconstruct_private` は復元しない。
- **入口は 1 つ** (PM 1602 の追加 (b)): page の値が D10 に届く経路は、秘密鍵の JWK の分岐の `jwk_primes` だけである。順序は
  decode の長さの上限 (`check_modulus_bits` → `check_public_exponent` → d の長さ ≤ L_n、D7、PM 1614) → `public_key_from_parts` → 手順 1 の 1 ≤ d < n の前検査 → 手順 2 以降。他の
  呼び出し元は無い: pkcs8 と CRT 付きの JWK は素数を持っているので復元を呼ばず、`reconstruct_private` は保存形から組むので
  復元しない。検査 (実装の head): `git grep -n -w recover_prime_factors -- crates/api/elidex-api-crypto/src
  ':!crates/api/elidex-api-crypto/src/rsa/recover.rs' ':!crates/api/elidex-api-crypto/src/tests/'` (recover.rs は (NEW)) が
  出す hit が `jwk_primes` の本体の呼び出し 1 行と、`use` の行・コメントの行だけであること (定義と unit test は `rsa/recover.rs`、import の test は `src/tests/` にあるので除く)。予算を引数に取る内側の関数 `recover_with_budget` は `rsa/recover.rs` の private にし、外から呼べる入口を `recover_prime_factors` の 1 つに限る (別名の import も上の判定で見える)。0 行でないことが判定なので、対照として
  同じ pathspec で `git grep -n -w jwk_primes -- …` が base で `rsa.rs` に hit することを先に確かめる。F8 はこの入口を前提にする。
- **秘密鍵の分岐の公開鍵の検査は新しい呼び出し** (IMP-1、draft 7): base では、秘密鍵の JWK の分岐で走る公開鍵の検査は
  `check_public_exponent` (base `rsa.rs:401` の呼び出し、定義 `:876-883`) **だけ** である。`bounded_public_key` (e が奇数・2 ≤ e・
  e < n・n が奇数、`:268`) は `KeyType::Public` の arm (`:404`) でしか呼ばれず、`Private` の arm は `from_components` (`:435`) に
  直行する (`git show a15f483d:crates/api/elidex-api-crypto/src/rsa.rs | sed -n '398,440p'`、2026-12-06 に確認)。したがって秘密鍵の
  分岐の `public_key_from_parts` (`PublicKey::new_with_size_limits`、R4。`rsa/components.rs` に置く) は **この PR で足す新しい呼び出し**
  で、D10 より前に走る。足さないと、CRT の無い JWK で n が奇数、e = 1、d = 1 のとき k = 0 になり、0 は偶数なので手順 2 の奇偶の
  検査を通り、`trailing_zeros` = P で `shr(P)` が panic する (page の内容で release の abort、I8)。T-recover-pubcheck と X30 で固定する。
  `public_key_from_parts` を通った後は e ≥ 3 (奇数で 2 ≤ e) と e < n が成り立ち、`jwk_primes` は検査のどれかが失敗したら D10 を
  呼ばない。手順 2 の溢れない上限 (e·d < 2^{W+33}) は e の上限に、k ≥ 2 は e ≥ 3 に依る。
- **検査の順序** (MIN-1): `check_public_exponent` → `public_key_from_parts` → D10 の順に固定する (`check_public_exponent` は decode の中で、pkcs8 も同じ検査を通る、D7 の「e の検査」、PM 1614)。理由: rsa 0.10 の
  `check_public_with_max_size` も e > `MAX_PUB_EXPONENT` を `PublicExponentTooLarge` で拒否し (`RSA-0.10.0/src/public_key.rs:246-247`)、
  `public_key_from_parts` はそれを DataError に写すので、逆の順序では上限を超えた e が VM-defined の NotSupported ではなく黙って
  DataError になる。error type は D1 の表の spki step 6 の行と import の e の行に従う: 上限 2^33 − 1 を超えた e は NotSupported
  (**VM-defined**)。偶数の e、e < 2、e ≥ n は DataError — jwk step 10.3 (§21.4.4 は step 9.3) の「RFC3447 で有効な RSA の秘密鍵で
  ない」と RFC3447 §3.1 (3 ≤ e ≤ n − 1、gcd(e, λ(n)) = 1。§1 の通り RFC3447 は webref の対象外で、webref では確かめていない) **[仕様]**。
  順序は T-jwk-private-e-cap と X31 で固定する。
- 出典 (条件 (4)): NIST SP 800-56B Rev. 2 Appendix C.1「Probabilistic Prime-Factor Recovery」(p. 111–112、PDF を 2026-12-06 に
  読んだ)。k = de − 1 = 2^t·r、乱数の g、g^r から平方を繰り返して 1 の非自明な平方根 x を探し、gcd(x − 1, n) で分ける。
  C.1 の前提は「The modulus n is the product of two prime factors p and q」で、試行は最大 100 回、見つからなければ
  「prime factors not found」。Note 1 は 1 回の試行の成功確率を ≥ 1/2 とする ([Boneh 1999] の Fact 1)。同じ論法は HAC
  §8.2.2 (i) Fact 8.6 (p. 287、「for at least half of all a ∈ Z*_n」、2 素数) にもある。**multi-prime への一般化 (分けた因子に
  同じ k で繰り返す) の出典は確かめられていない** (通例は Miller 1976 とされるが未確認)。代わりに次の導出を根拠にする:
  因子 m | n と素数 p | m について、g が [0, m) で一様なら、g ≡ 0 (mod p) の確率は 1/p、それ以外では p − 1 の奇数部が r を
  割るので g^r mod p は位数 2^{s_p} (s_p = v2(p − 1)) の巡回群で一様になり、位数 2^{v_p} は v_p = s_p で最大確率 (1 − 1/p)/2
  を取る。CRT により素数ごとに独立。試行が m を分けないのは全部の v_p (g ≡ 0 を別の値として) が等しい時だけなので、
  相異なる 2 素数 p, q があれば失敗の確率 ≤ max_j P(v_q = j) ≤ 1/2。有効な鍵では λ(m) | λ(n) | k なので同じ k が各因子に効く。
- 手順 (PM 1594 = 教科書の形。各分割は最初の成功で止まる):
  1. 前検査: 1 ≤ d < n でなければ DataError (seam を呼ばない)。比較は CT で行い、結果は拒否の枝としてだけ開く。d は decode の長さの上限で
     L_n octet 以下に限られ (D7、PM 1614)、有効な octet 数の精度のまま来る (D7) が、`ct_lt` は精度に依らない (crypto-bigint-0.7.11 `src/uint/ref_type/cmp.rs:122-140`) ので比較はそのままでよく、
     精度は手順 2 で P に揃える (PM 1609)。
  2. k = e·d − 1 を **精度 P = W + 64** で求める (W = n の精度。e ≤ 2^33 − 1 は `check_public_exponent` が保証するので e·d < 2^{W+33} で
     wrap しない)。d を P に `resize` してから `checked_mul(e)` (none は DataError。`expect` は使わない、I8)、`wrapping_sub(1)`。
     e ≥ 3 (`public_key_from_parts`、上) かつ 1 ≤ d なので k ≥ 2。k が奇数なら DataError (有効な鍵では偶数の λ(n) が k を割るので起きない)。t = `trailing_zeros(k)` は
     k ≠ 0 なので < P で、`shr` の panic (R22) に届かない。r = `k.shr(t)`。**draft 4 の誤り (r2 G2)**: k を n の精度で wrap させて
     いたので、(i) page が d = e⁻¹ mod 2^W を選ぶと (W は n の精度で常に limb の整数倍。page が選ぶのは n と d で、
     d < n となる n なら前検査を通る) k = 0 になり、`trailing_zeros` = W で `shr(W)` が panic した
     (page の内容で release の abort)。(ii) 有効な鍵でも e·d は普通 W bit を超え、wrap した k は λ(n) の倍数でないので復元が
     失敗した。前者を T-recover-k0、後者を T-recover-wide-k で固定する。
  3. 作業の列を [n] で始め、因子 m を取り出して試行を繰り返す。試行: seam から 1 回の draw で ⌈bits(n)/8⌉ + 8 byte を取り、
     m で割った余りを g とする (偏りは ≤ 2^−64)。y = g^r mod m (`pow_bounded_exp`、指数の bit 数は P)。続けて P 回平方し、各段で
     y ≠ 1 なら x ← y を CT に選ぶ (x の初期値は 1)。D = gcd(m, x − 1) (`Odd` の `gcd`)。1 < D < m なら D は m の真の約数で、
     x の由来に依らない。
     **精度**: m、D、m / D と、g・y・x は分割の全体を通して **n の精度 W のまま** 持つ (因子が小さくなっても `resize` で縮めない。
     縮めると modexp・gcd・`div_rem` の時間に因子の bit 長が出る。下の「残る観測」の「出ないもの」)。`BoxedMontyParams::new(m)` は
     因子ごとに 1 回で、g は W に揃えてから `BoxedMontyForm::new` に渡す。`BoxedMontyForm::new` の精度の検査は `debug_assert_eq!`
     だけで release では不一致が黙って通る (R22) ので、精度が等しいことはこの規則で保証し、F8 で source を確かめる。
  4. 成功 (1 < D < m) したらその場で m の試行を止め、D と m / D (`div_rem`、除数は `NonZero`) を列に戻す。**T 回続けて失敗した
     m は葉にする** (下の「葉の判定」)。
  5. 葉を降順に並べ (CT の比較交換の網。網の形は葉の数だけで決まる)、`private_key_from_parts` に渡す。crate の `validate`
     (積 = n、相異なる、各 p_i − 1 について de ≡ 1、`private_key.rs:679-726`) が通らなければ DataError。
- 試行の回数 (PM 1594 で改めた条件 (1)「秘密値への算術は CT で、反復の回数は乱数の g と分割木の形だけで決まる」): 秘密値への
  算術は R22 の CT の関数だけで、開くのは各試行の成否だけ。回数 = Σ_分割 (最初の成功までの試行数) + u·T (u = 葉の数)。
- 葉の判定 (PM 1594 は分割の止め方を決めたが、葉の止め方は書いていない。この memo の補い): CRT が全部無い JWK には `oth` も
  無いので u は分からず、因子が素数かを知る手段が要る。T 回続けて失敗した因子を葉とする。相異なる素数を 2 つ以上持つ因子は
  1 回の試行で失敗する確率 ≤ 1/2 (上の導出) なので、有効な鍵の合成数の因子を葉と誤る確率は ≤ 2^−T、全体で ≤ (u − 1)·2^−T。
  誤った葉は `validate` で拒否されるか、拒否されなければ合成数を素数として持つ鍵になる。どちらもこの確率の事象。
  **この規則は VM-defined の確率の上限であり、その上限は ≤ (u − 1)·2^−64 (T = 64)** (PM 1601 で受けた)。PM 1594 が退けた (c)
  (T = 16、誤り ≤ 2^−16) との違い: (c) は有効な鍵を無視できない率で落とすが、2^−64 は標準的な Miller–Rabin の誤りの上限と同じ
  無視できる水準である。またここでの素数性の判断は、どの方法を使っても確率的である。
- 退けた案: (c) 小さい T (T = 16) — 有効な鍵を無視できない率で落とす (PM 1594)。draft 4 の固定 T 回の schedule と CT の最初の
  成功の選択 — PM 1594 で (b) に置き換わった。葉の判定を Miller–Rabin (指数 m − 1、1 回の誤り ≤ 1/4) にする案 — 葉の試行が 32 回に減るが、2 本目の検定と
  その誤りの解析が増える。M-e の後に見直す選択肢として §8 に残す (PM 1601)。
- **残る観測** (PM 1594 の条件 (1) / (2)) **[段 2: Security by structure の判断。量の上限は導出]**:
  - 何が出るか: u (時間が葉の数に比例)、分割木の形 (どの素数の組が先に分かれるか)、各分割の試行の回数。1 回の試行の成否は、
    因子の各素数 p での g^r の位数 2^{v_p} が全部等しいかで決まり、v_p の分布は s_p = v2(p − 1) だけで決まる (g ≡ 0 mod p の
    1/p の項を除く。上の導出)。したがって g の乱数を除くと、観測は (s_1, …, s_u) の関数であって、素数のそれ以外の bit ではない。
    page は同じ wrap した blob に unwrapKey を何度でも呼べるので、繰り返した標本から 1 回の試行の失敗の確率を推定でき、それは
    実際の s_i の値に依る (u = 2 なら、大小関係だけでなく s_p, s_q そのものが分かる)。
  - 出ないもの: 因子の大きさ。m、D、m / D は常に n の精度 W で演算する (手順 3 の「精度」)。精度を因子に合わせて縮める実装は、
    因子の bit 長を時間に出すので、この一覧の外の観測になる (縮めていないことは F8 で source を確かめる)。
  - 量: 繰り返しの呼び出しを前提に、**攻撃者は (s_1, …, s_u) を正確に知る** と仮定する。データ処理不等式により、観測が素数に
    ついて与える情報 ≤ H(s_1, …, s_u)。無作為に選ばれた素数では P(s_p = j) ≈ 2^−j で H(s_p) ≈ 2 bit、全体で ≈ 2u bit (2 素数で
    約 4 bit)。
  - 因数分解に効かない理由: s_p を知ることは p の下位 s_p + 1 bit (p ≡ 1 + 2^{s_p} mod 2^{s_p+1}) を知ることで、典型的には素数
    あたり約 2 bit、上の通り合計で数 bit。既知の bit からの因数分解 (Coppersmith 1996) は p の bit の約半分を要する (通例の結果。
    本 memo の作者は原典を読んでいない)。しかも公開の n から一部は既に分かる: n ≡ p·q (mod 2^j) なので、例えば n ≡ 1 (mod 4) ⇔
    p ≡ q (mod 4) ⇔ (s_p = 1) と (s_q = 1) が一致する。RSA の困難さの前提 (n の因数分解) は v2(p − 1) の秘匿に依らない。
  - 秘密についての観測になる経路: importKey では page が鍵そのものを渡すので、page に新しく漏れる秘密は無い。秘密についての
    観測になるのは **unwrapKey だけ** (§14.3.12 step 16 は page が平文を見ない JWK を import する)。そこでも u が 2 か 3 以上かは、
    import した鍵の Sign の時間で既に観測できる (R18: CRT は 2 素数だけ)。
- 値: **T = 64** (VM-defined)。
- RNG と予算 (条件 (2)): `recover_prime_factors` の中で `TryClosureRng::with_draw_budget(fill_random, B_rec)` を作る (D2 と同じ adapter。B_rec は `recovery_draw_budget` が n の bit 長から求める)。1 試行 1 draw。各因子の試行は高々 T 回
  (成功で止まるか、T 回の失敗で葉) で、因子の節は 2u − 1 個なので、draw の数は構造的に ≤ T·(2u − 1)。**B_rec = T·(2·bits(n) − 1)**
  (u < bits(n))。有効な鍵が B_rec を超える確率は 0 (構造的な上限の内側)。有効な鍵が DataError になる確率は葉の誤判定の
  ≤ (u − 1)·2^−64。B_rec の超過は実装の誤りでしか起きない backstop で、超えたら DataError (下)。
- error の写し方 (条件 (2)):
  - 前検査の失敗 (d の範囲、k が奇数、`checked_mul` の none)、復元の失敗 (葉が 1 つ、`validate` の失敗)、予算切れ → **DataError**。
    Import Key の jwk の d の分岐の step 10.3 (§20.9.4)「If privateKey is not a valid RSA private key according to [RFC3447], then
    throw a DataError.」、§21.4.4 step 9.3 / §22.4.4 step 10.3「If privateKey can be determined to not be a valid RSA private key
    according to [RFC3447], then throw a DataError.」(webref body、`#rsassa-pkcs1-operations-import-key` /
    `#rsa-pss-operations-import-key` / `#rsa-oaep-operations-import-key`) **[仕様]**。step 10.2 (RSA-PSS は 9.2、「interpreting jwk
    according to Section 6.3.2」) に失敗の枝は無く、この分岐が投げるのは DataError だけ。有効な鍵がここに来る確率は
    ≤ (u − 1)·2^−64 で、それを DataError と報告するのは VM-defined の近似 (段 2)。
  - seam の失敗 (OS CSPRNG) → seam の error (OperationError) をそのまま返す (`take_error`、D3)。Import Key に RNG の失敗の
    枝は無い (仕様は沈黙)。鍵の性質ではない失敗を DataError と報告しない **[段 2: seam の error の写し方は 1 箇所 (D3)]**。
    VM-defined (D1 の表)。
- VM-defined の部分 (条件 (4)): T = 64、葉の判定 (T 回の失敗)、g の作り方、素数の順序 (降順。2 素数では crate の C.2 の
  (p, q) = ((b + ϒ)/2, (b − ϒ)/2) と同じ順、`algorithms/rsa.rs:344-352`)、非 square-free の n (分かれない素数冪は T 回の失敗で
  葉になり `validate` に渡る。素数性は検査しない — 素数を渡す pkcs8 / CRT 付き JWK の経路と同じ)、葉が 1 つなら DataError。
- 費用: 1 試行は n の精度 W の modexp 約 2 回分 (指数 P bit の g^r と P 回の平方)。因子が小さくなっても精度は W のまま
  (手順 3 の「精度」、残る観測の「出ないもの」) なので、各試行の費用は因子に依らない。各分割は期待値 2 試行以下 (失敗 ≤ 1/2) で、
  葉ごとに T 回なので、期待値で約 u·T + 2(u − 1) 試行 (2 素数で約 130。draft 4 の固定 schedule は 192)。葉の T 回が支配的。
  page が n と u を選べるので、16384 bit では VM thread を長く占有し得る。**上限 (VM-defined の拒否) が要るかは M-e の後で
  決め、要るなら PM に上げる** (§6 M-e、§8)。

## §5. Tests

### §5.1 変わる既存の test (`src/tests/rsa/`)

| test | 変更 | 理由 |
|---|---|---|
| `keygen.rs:116` `floor_keygen_terminates_else_see_slot_11_rsa_keygen_search_budget` | ml 70 → 1024、名前から slot を外す (`floor_keygen_succeeds`) | D2 |
| `keygen.rs:139` `generate_surfaces_entropy_failure_without_hanging` | 512 → 1024 (512 のままだと下限で RNG に届かず vacuous になる)。error が seam の error と等しいことを assert する | D3 |
| `keygen.rs:293` `keygen_capability_boundary_table` | C1 / C2 を 1023 / 1024 に。C3–C7 の ml を 1024 に | D1 / D2 |
| `keygen.rs:362` `rejection_rows` | G11 (ml 69) → 1023。G9 / G10 (ml 12, e = 39) は残す | D1 |
| `mod.rs:24,41` の seed RNG、`mod.rs:73` の `panicking_fill` の doc | rand_chacha 0.9。panic の理由を「どの draw も test の失敗になる」に書き直す (latch の説明は削除) | D3 / D4 |
| `sign_verify.rs:112` `rsapss_sign_blinds_the_private_key_exponentiation` | 閾値を `salt_length` にする (probe は削除) | D3 |
| `sign_verify.rs:9` `rsapss_signature_verifies_under_standard_unblinded_pss` | 削除して T-xv に置き換える (前提だった「new_blinded = BSSA」の区別が 0.10 には無い) | D8 |
| `roundtrip.rs:228` `modulus_above_4096_imports_and_round_trips` | crate の既定の上限を超える 12288 bit に変え、test 名を改める | R3 |
| `roundtrip.rs:126` `jwk_multiprime_oth_is_data_error` | 反転して T-multi に統合する (受けて round-trip する) | D1 / D7 |
| `roundtrip.rs:465` `jwk_d_only_is_data_error` | 反転して T-recover に統合する (受ける) | D1 / D10 |
| `roundtrip.rs:376` / `:406` / `:431` (一部だけの CRT、整合しない CRT、空の `oth`) | 変更なし (JWA §6.3.2 / §6.3.2.7 で DataError のまま) | D7 |
| `oaep.rs:649` `rsa_oaep_decryption_runs_on_constant_time_aws_lc_not_rsa_crate` | T-trip に作り直す | D5 / D3 |

1000 行の見積もり: `tests/rsa/roundtrip.rs` は 491 行、`tests/rsa/oaep.rs` は 716 行 (base)。§5.2 の import の形の test (T-import-small /
T-pkcs8-pss-oid / T-unbalanced / T-multi / T-recover* / T-normalize) は fixture (512 bit・3 / 4 素数・2048 bit の鍵) を含めて約 600 行に
なり、roundtrip.rs に足すと 1000 行を超えるので、新しい `tests/rsa/import_shapes.rs` に置く (roundtrip.rs は 2 つの test を移して約
500 行のまま)。oaep.rs は T-oaep-multi と T-trip の作り直しで約 800 行 (1000 行未満)。

### §5.2 新しい test (各 test に、それを赤にする mutation を §5.3 で 1 つ以上付ける)

- **T-floor-gen** (`keygen.rs`): generate の ml 1023 は panic の seam の下で OperationError を返し、ml 1024 は成功する
  (3 つの variant すべて。OAEP の 1024 は OAEP の範囲で弾かれる)。
- **T-budget-exhausted** (`keygen.rs`): 予算を引数に取る内側の関数 (`generate_with_draw_budget`、production は D2 の定数で
  呼ぶ) を予算 1 で呼び、`OperationError` (予算切れの message) を返すこと、seam が 1 回しか呼ばれないこと。
- **T-budget-normal** (`keygen.rs`): production の予算で ml 1024 / 2048 × e ∈ {3, 65537} を seed 8 個ずつ生成して全部
  成功する (2048 は release の M-b でも確かめる)。
- **T-import-small** (`import_shapes.rs`): 512 bit の鍵を spki / pkcs8 / jwk (公開鍵・秘密鍵) で import して成功させ、
  modulusLength = 512 であることを確かめる。RSASSA で sign / verify も通す。fixture は固定の DER / JWK を test file に置く
  (0.10 では生成できない、R5)。
- **T-pkcs8-pss-oid** (`import_shapes.rs`): `id-RSASSA-PSS` の OID を持つ PKCS#8 → DataError。parameters が NULL でない
  rsaEncryption → DataError。同じ鍵を rsaEncryption + NULL にした control は成功する。
- **T-unbalanced** (`import_shapes.rs`): 素数の bit 長が 3:5 の 2 素数の鍵を、pkcs8 と jwk で import し、sign / verify と
  export の byte 単位の round-trip を確かめる (D7)。
- **T-multi** (`import_shapes.rs`): 固定の素数 3 つ (test file に置く) から `PrivateKey::from_primes` で組んだ鍵を、pkcs8
  (version multi) と jwk (`oth`) で import する。RSASSA / RSA-PSS で sign / verify、pkcs8 の export が byte 単位で一致、
  jwk の export の `oth` の r / d / t が入力と等しい。`oth` の d を 1 つ変えた JWK は DataError。
- **T-recover** (`import_shapes.rs`、D10。fixture は固定の素数と d を test file に置く): CRT を全部外した JWK を import し、
  RSASSA で sign / verify、export の jwk の p / q / dp / dq / qi (と `oth`) が fixture と等しい (順序は降順)。vector:
  (a) e = 3 の 2 素数。(b) 3 素数と 4 素数 (`oth` を含めて一致)。(c) e = 65537 と e = 2^33 − 1 の 2048 bit の 2 素数 (釣り合わない素数を含む)
  — 結果が crate の復元 (`PrivateKey::from_components(n, e, d, vec![])` の `primes()`) と等しい。(d) d の 1 bit を反転した
  JWK (d < n のまま) → DataError。
- **T-recover-schedule** (`recover.rs` の unit test。内側の関数 `recover_with_budget` が各分割の試行の回数を返す): (a) 数える seam の下で (u = 2, 3)、
  draw の数 = Σ 各分割の試行の回数 + u·T ≤ B_rec で、各分割では最後の試行だけが成功している (最初の成功で止まる)。(b) 最初の
  draw が g = 1 (必ず失敗) になる seam の下で、根の分割が 2 試行以上かかっても復元が成功する (1 回の失敗で葉にしない)。
- **T-recover-errors** (`recover.rs` / `import_shapes.rs`): 予算を引数に取る内側の関数 `recover_with_budget` を予算 1 で呼ぶと DataError。seam が N 回目に
  失敗すると import は seam の error と **等しい** error を返す (DataError ではない)。d = 0、d ≥ n、偶数の d (k が奇数) →
  DataError で、seam は 1 回も呼ばれない (前検査)。d ≥ n の case の d は **奇数** にする (d = n。n は奇数で n の精度に収まる):
  e·d − 1 が偶数なので k の奇偶の検査を通り、範囲の検査だけが拒否する (X29 を赤にする)。どの case も panic しない (I8 / F8)。
  **PM 1602 の追加 (a) の d = 0 の行はこの test の d = 0 の case が持つ** (手順 1 の 1 ≤ d の検査で DataError、seam は呼ばれない。
  X27 で赤)。
- **T-recover-seam-op** (`import_shapes.rs`、PM 1607。seam の失敗の error の種類): CRT を全部外した有効な JWK (T-recover (a) の鍵) を、
  production の入口 (`import_key` → `jwk_primes` → `recover_prime_factors`) で import する。seam は VM と同じ形の
  `AlgorithmError::Operation` (VM の `OperationError("OS CSPRNG failure (…)")` に当たる値) を (i) 最初の draw、(ii) 2 回目以降の draw で
  返す。期待: import の error が **OperationError** で、seam が返した値と等しい。DataError ではない (`matches!(err, AlgorithmError::Data(_))`
  が偽であることも assert する)。panic しない。X22 の後半 (seam の失敗を DataError に写す) で赤になる。
- **T-recover-pubcheck** (`import_shapes.rs`、I8 / F8、IMP-1。D10 より前の `public_key_from_parts` の回帰): どれも CRT の無い秘密鍵の
  JWK で、DataError を返し、seam は 1 回も呼ばれず、panic しない (test が abort しないことが確かめ)。(a) n は奇数の 2048 bit
  (T-recover (c) の n)、e = 1、d = 1 — e < 2 で `public_key_from_parts` が拒否する (これが無いと k = 0 で `shr(P)` が panic する、
  D10 の「新しい呼び出し」)。(b) e ≥ n (PM 1602 の追加 (a)): 小さい奇数の n (例 n = 3233 = 61·53) と奇数の e = 3235 (≤ 2^33 − 1、
  e ≥ n)、d = 1 — e ≥ n で `public_key_from_parts` が拒否し、D10 に届かない。
- **T-recover-k-pow2** (`import_shapes.rs`、I8 / F8、PM 1602 の追加 (a)。k = e·d − 1 が 2 の冪になる入力): n は bits(n) = W = 2048 で
  上位 2 bit が立った 2 素数の積 (n ≥ 3·2^{W−2})、e = 3、d = (2^{W+1} + 1)/3 (W + 1 は奇数なので 2^{W+1} ≡ 2 mod 3 で割り切れる)。
  k = 2^{W+1}、t = W + 1、r = 1。test は d < n と bits(n) = W を assert してから import する。期待: **DataError で、panic しない**。
  経路: t = W + 1 < P = W + 64 なので `trailing_zeros` / `shr` は範囲内 (k は精度 P で wrap しない)。y = g mod m からの平方で分割が
  起きても D は m の真の約数 (手順 3)。実際にはどの素数でも g^{2^j} ≡ 1 となる確率は無視できるので分割は起きず、n は T 回の失敗で葉 1 つになり、素数の個数の検査 (rsa 0.10 `private_key.rs:436-437` の `NprimesTooSmall`) が拒否する。分かれた場合は crate の `validate` が拒否する。理由: validate は各 p_i − 1 について
  de ≡ 1 (mod p_i − 1)、つまり p_i − 1 | 2^{W+1} を要し、p_i は Fermat 素数でなければならない。import の上限 16384 bit の内側の
  Fermat 素数は F0–F4 だけ (積 2^32 − 1) で、2048 bit の n はその積の約数になれないので、正しい復元の結果は存在しない (n が
  F0–F4 の積の約数なら有効な鍵で正しく復元されるが、この test の範囲外)。X25 (k を W で wrap) の下では k ≡ 0 で `shr(W)` が
  panic して赤になる。
- **T-jwk-private-e-cap** (`roundtrip.rs`、MIN-1。検査の順序): 上限を超えた e (2^33 + 1。奇数で、2048 bit の n より小さいので
  上限以外の理由では拒否されない) を持つ秘密鍵の JWK を、CRT 付きと CRT 無しの 2 つで import → **NotSupported** (VM-defined、
  D1 の import の e の行)。seam は呼ばれない。既存の `jwk_public_exponent_over_cap_is_not_supported` (base `roundtrip.rs:273`) は公開鍵の
  JWK だけを見るので、秘密鍵の分岐の順序はこの test が新しく固定する。
  **pkcs8 の case (PM 1614、D7 の「e の検査」)**: 同じ e (2^33 + 1) を持つ pkcs8 の RSAPrivateKey (他の field は 2048 bit の鍵のもの) →
  **NotSupported** (base は crate の `PublicExponentTooLarge` の DataError だった)。control: e = 2^33 − 1 の pkcs8 の鍵 (T-recover (c) の鍵) は
  上限の検査を通って成功する。X34 で赤になる。
- **T-e-cap-shared** (`import_shapes.rs` と `keygen.rs`、delta 2 / round 4 の IMP-1。D7 の「e の検査」の述語 `exceeds_max_pub_exponent` を
  2 つの呼び出し側で同じ境界に固定する): 境界の 2 値 e = 2^33 − 1 (5 octet、受ける) と e = 2^33 (5 octet、拒否) を、(a) generate
  (`publicExponent` を 2^33 − 1 にした generate は上限の検査を通る — 鍵の生成そのものは走らせず、`validate_rsa_generate_capability` を直接
  呼んで `Ok`。2^33 は **OperationError**)、(b) spki、(c) pkcs8、(d) 公開鍵の JWK、(e) 秘密鍵の JWK (CRT 付き) の各 import (2^33 − 1 は
  上限の検査を通る。2^33 は **NotSupported**) で見る。import の側は e が偶数でも上限の検査が先なので、2^33 の case は e の検査の error で
  判定でき、2^33 − 1 の case は 2048 bit の n と組んで成功まで見る (T-recover (c) の鍵の e と同じ値)。加えて述語の unit test
  (`rsa/components.rs`) で、先頭に 0 を 4 octet 付けた 2^33 − 1 (9 octet) が false、2^33 が true、6 octet の 2^40 + 1 が true であることを見る
  (この test が固定するのは**値の境界だけ**で、X35 (generate だけが別の閾値) を赤にする。base の generate の写しの閾値 8 octet と import の
  5 octet の違いは値の集合を変えないので、同じ値を受ける別の写しはこの test では区別できない。「どちらも同じ述語を通る」ことは
  T-trip-decode の (b) が source で固定する (X38、round 5 の MIN-3))。
- **T-recover-k0** (`import_shapes.rs`、I8 / F8。page が選ぶ d で k = e·d − 1 が n の精度で 0 に wrap する入力): n は 2048 bit の
  modulus (W = 2048。T-recover (c) のものを第一候補にする)、e = 65537、d = e⁻¹ mod 2^W の CRT の無い JWK → DataError で、
  panic しない (test が abort しないことが確かめ)。この入力が前検査を通るには **d = e⁻¹ mod 2^W < n** が要る (d は奇数なので
  k の奇偶の検査は通る)。fixture は n を選んで d を計算し、d < n を確かめてから置く (成り立たなければ別の素数の組で n を作り直す。
  d は [0, 2^W) でほぼ一様、n ≥ 2^{W−1} なので 1 回あたり約 1/2 以上で成り立つ)。test の中でも d < n と bits(n) = W を assert
  してから import する (fixture の取り違えで前検査の DataError に化けて素通りするのを防ぐ)。n = 2^W − 1 でも同じ入力の形になるが、
  小さい素因数が多く葉が増えて test が遅くなるので使わない。
- **T-recover-wide-k** (`import_shapes.rs`、I8 / F8。e·d が W bit を超える有効な鍵): (a) e = 65537 の 2 素数 (T-recover (c) の鍵)、
  (b) e = 3、d = (1 + 2·φ(n))/3 (k' = 2、φ(n) ≡ 1 mod 3 の素数を選ぶ、d < n) で **bits(n) = W** の 2 素数 (例 1024 bit の素数 2 つで
  積がちょうど 2048 bit のもの。e·d = 1 + 2·φ(n) ≥ 2^W になって W bit を超えるのはこの時で、test は bits(n) = W を assert する)。どちらも CRT の無い JWK
  から正しく復元し、素数が fixture と等しい。
- **T-oaep-multi** (`oaep.rs`): T-multi の 3 素数の鍵 (pkcs8 version multi と jwk `oth`) と、T-recover (b) の CRT の欠けた 3 素数の
  JWK を RSA-OAEP で import → NotSupportedError。同じ鍵を RSASSA-PKCS1-v1_5 / RSA-PSS で import → 受ける (control)。
  2 素数の OAEP の鍵は受ける (control)。
- **T-normalize** (`import_shapes.rs`、I8。名前は draft の名残で、正規化の段は無い、PM 1609): (a) n = 0 の JWK / DER → DataError。
  (b) 偶数の p (積は n) → DataError。
  (c) 各成分が最小の符号化のまま、成分ごとに長さが違う有効な鍵 (短い d。fixture `SHORT_D_1024` (NEW、test file に置く) = 1024 bit
  の n と、n より octet 数の少ない d) を jwk (CRT 付きと CRT 無し) と pkcs8 で import → 成功し、export は最小の符号化。有効な octet 数で
  読んだ d の精度が n の精度より小さいことを、`Limb::BITS` から求めた値で test の中で assert する — 精度 = octet 数 × 8 を
  `Limb::BITS` の倍数に切り上げた幅 (`from_be_slice_vartime`、D7) で、`(d の octet 数 × 8).div_ceil(Limb::BITS) < (n の octet 数 × 8).div_ceil(Limb::BITS)`。
  octet 数の差では書かない: 差が `Limb::BITS / 8` 以上 (64 bit の limb で 8、32 bit で 4) なら必ず満たすが、逆は限らない (n の octet 数が
  limb の倍数でなければ 1 octet の差でも limb が減り得る)。assert が成り立たないと、精度の違う d が rsa の `try_resize`
  (rsa-0.10.0 `src/private_key.rs:247-251`) と D10 の `resize` (実装の WIP `rsa/recover.rs:129`) に届く経路を通らない。無作為な鍵の d は
  ほぼ n と同じ長さなので、fixture は λ(n) < 2^{W−64} の鍵 (p − 1 と q − 1 が 64 bit を超える共通の因子を持つ素数) で作り、
  d = e⁻¹ mod λ(n) < 2^{W−64} とする。(d) L_n octet で値が n 以上の d (d = n) → DataError (CRT 付きと pkcs8 は crate の R8 の d < n の検査、
  CRT 無しは D10 の前検査)。L_n octet 以下の d の精度は n の精度以下なので、crate の `try_resize` の失敗には page の入力から届かない (§3.1)。
  L_n を超える d は (e)。どれも panic しない (test が abort しないことが確かめ)。
  (e) **長さの上限の境界** (PM 1614、D7 の「長さの上限」): decode の seam の unit test (`rsa/components.rs`) と import の test の 2 段で見る。
  seam: n を L_n octet として、L_n octet の d と L_n octet の qi は上限を通り (`Ok`)、L_n + 1 octet の d と L_n + 1 octet の qi (先頭の octet は
  非 0) は DataError を返し、`BoxedUint` を作らない (seam の戻り値で判定する)。import: CRT 付きの JWK の d と qi、pkcs8 の d をそれぞれ
  L_n + 1 octet にした鍵 → DataError。ちょうど上限の側は、L_n octet の d を持つ有効な鍵 (T-recover (c) の鍵) が成功し、L_n octet の qi
  (≥ p) を持つ JWK は `validate_jwk_crt` の整合の DataError — これは長さの上限の error ではなく値の検査の正しい結果で、上限を通ったことは
  seam の段が確かめる。import の段だけでは X32 を赤にできない (上限が無くても、1 octet 長い d は crate の `try_resize`、qi は整合の検査で
  同じ DataError になる) ので、seam の段が X32 を赤にする役を持つ。2^29 octet を超える入力 (512 MiB 以上の fixture) は test にしない —
  上限が crypto-bigint の `bitlen.rs` の `mul` より前に効くことは (e) の境界と F8 の (i') で確かめる。
  **上限を測る slice と読む slice (delta 2 / round 4 の IMP-2)**: seam の段に、先頭の 0 を L_n octet 付けた L_n octet の d (符号化は 2·L_n
  octet、有効な octet 数は L_n) を足す → 上限を通り、返った `BoxedUint` の精度が L_n octet × 8 を limb に切り上げた幅 (先頭の 0 を除いた
  slice の幅) に等しい。X36 (符号化の slice をそのまま読む) の下では精度が 2·L_n octet の幅になって赤になる。
  (f) **n の上限の境界** (PM 1614): n = 2^16384 − 1 (2048 octet の 0xFF、奇数)、e = 65537 の spki と公開鍵の JWK → 成功し、
  modulusLength = 16384。n = 2^16384 + 1 (2049 octet、16385 bit、奇数) の spki と公開鍵の JWK → **NotSupported**。2049 octet の n を持つ
  pkcs8 の RSAPrivateKey (他の field は小さい値) → **NotSupported** (n の上限は他のどの検査よりも先)。X33 の下では spki / JWK は crate の
  `new_with_size_limits(…, 1..=16384)` の DataError、pkcs8 は値の検査の DataError になって赤になる。既存の `jwk_oversized_modulus_is_rejected`
  (base `roundtrip.rs:180`、2200 octet) は上限から遠い値だけを見るので、境界はこの case が新しく固定する。
  (g) e の長さ: e = 2^40 + 1 (6 octet) の spki / JWK / pkcs8 → NotSupported (値を読まずに e の検査が拒否する、D7 の「e の検査」)。
  **役割 (PM 1609)**: (a)–(d) は I8 の「page の入力で panic しない」の確かめで、mutation を赤にする役は持たない ((e) の seam の段は X32、
  (f) は X33 を赤にする、PM 1614)。draft 8 + delta 1 の
  X13 (`decode_uint` の正規化の削除) は、正規化そのものを削除したので無い (§5.3 で欠番)。delta 1 の review が示した通り、X13 の下でも
  (c) は緑のままだった (crate と D10 が揃えるので)。
  **(c) の差し替え (PM 1607)**: draft 8 までの (c) は「p を先頭の 0 で n より長く、dp を 1 byte 長く」としていたが、その入力は
  有効な鍵として表せない。DER の INTEGER は最小の octet 数で符号化する — X.690 (02/2021) §8.3.2「If the contents octets of an integer
  value encoding consist of more than one octet, then the bits of the first octet and bit 8 of the second octet: a) shall not all be
  ones; and b) shall not all be zero.」(同 NOTE「These rules ensure that an integer value is always encoded in the smallest possible
  number of octets.」。ITU-T の PDF を 2026-12-06 に読んだ)。JWK の RSA の member は Base64urlUInt で、RFC 7518 §2 の定義は
  「The octet sequence MUST utilize the minimum number of octets needed to represent the value.」(rfc-editor.org の rfc7518.txt を
  2026-12-06 に読んだ。§1 の通り RFC は webref の対象外)。elidex は既に先頭の 0 を持つ Base64urlUInt を DataError にしている
  (`tests/rsa/roundtrip.rs` の `jwk_non_minimal_base64urluint_is_data_error`、base `:454`。**この test が固定するのは公開鍵の `n` だけ**で、
  d / p / dp 等に効くのは同じ decoder (base `rsa.rs:889-897` の `decode_biguint`、実装では `decode_member`) を通るからであって、それらの
  member の test は無い)。DER の側では、pkcs1 0.8.0 の `UintRef` の decode が der 0.8.2 の `decode_to_slice` (`src/asn1/integer/uint.rs:358-365`、
  `UintRef` の `DecodeValue` が `:129-134` で呼ぶ) を通り、`[0x00, b < 0x80, …]` を non-canonical の error、`[b ≥ 0x80, …]` を value の error で
  拒否する (lock は der 0.8.2 / pkcs1 0.8.0)。import の経路は X.690 §8.3.2 の shall を実際に強制する。(PM 1609 の追記) I8 の目的 (精度の
  違う成分で abort しないこと) は、最小の符号化のまま長さの違う成分 (短い d) で確かめる。
- **T-d-ge-n** (`roundtrip.rs`): d ≥ n の jwk → DataError (R8)。
- **T-modlen-precision** (`roundtrip.rs`): DER の modulus が先頭に 0x00 を持つ 2048 bit の鍵 → modulusLength = 2048 (I3×I5)。
- **T-big-verify** (`sign_verify.rs`): 12288 bit の鍵の sign / verify (signature は 1024 byte を超える。§3.1)。
- **T-rng-fail-sign** (`sign_verify.rs`): RSASSA / PSS の sign で seam が N 回目に失敗するとき、signature を返さず、
  返る error が seam の返した error と **等しい** (N = 1 と、blinding の途中の draw。multi-prime の鍵でも 1 回)。
- **T-xv** (`sign_verify.rs`): rsa crate の PSS (SHA-256、salt 32) と PKCS#1 v1.5 の signature を aws-lc-rs の
  verify で確かめる (別の実装による interop)。
- **T-trip-decode** (`import_shapes.rs`。source を走査する、T-trip と同じ形。delta 2 / round 4 の MIN-1、round 5 の MIN-1 / MIN-2 / MIN-3):
  `src/` の source (`src/tests/` を除く) を 1 行ずつ走査し、行ごとに囲む関数 (直前の `fn <name>` の行で決める) を数える。2 つの検査を持つ。
  - **走査の範囲**: 先頭 (空白を除く) が `//` の行 (`///` と `//!` を含む) は飛ばす (WIP の `rsa/components.rs:84` の doc comment のように、
    constructor の名前を説明に書く行を数えない)。`/* */` の block comment は飛ばさない (crate は使っていない。使えば hit になり、`//` に
    書き直す)。`src/` の中の `#[cfg(test)]` の module (例 `rsa/components.rs` の述語の unit test、`rsa/recover.rs:225` 以下) は**走査する**:
    line の走査で `#[cfg(test)]` の範囲を正しく閉じるには構文の解析が要り、範囲の判定を誤ると本番の code が黙って除外される。除外の判定を
    持たないことで、許可は下の一覧だけになる。実装の WIP の `rsa/recover.rs:239` の fixture (`from_be_slice_vartime` を直接呼ぶ) は
    `decode_uint` を通す形に書き換える。
  - **(a) 精度を長さから求める constructor の出現**: 識別子が `from_be_slice` で始まるもの (`from_be_slice` / `from_be_slice_vartime` /
    `from_be_slice_truncated`) と `from_le_slice` で始まるもの (同じ `bitlen::from_bytes` を通る little-endian の兄弟。elidex は使わないので
    許可は 0)、および `BoxedUint::from_be_bytes` (crypto-bigint 0.7.11 に在るかは F1 で確かめる。在れば同じ扱い。`u32::from_be_bytes`
    (`aes.rs:251`) のような primitive の受け手は対象外なので、この名前だけは受け手 `BoxedUint::` 込みで照合する)。`_` は word の文字なので
    `-w` の `from_be_slice` では `from_be_slice_vartime` / `_truncated` を拾えない。式は前方一致の正規表現 `from_(be|le)_slice\w*` で書く。
    **許可は関数ごとに 1 件ずつ**:
    1. `rsa/components.rs` の `decode_uint`: `from_be_slice_vartime` が 1 件 (長さの上限の後、上限を測った slice を読む)。
    2. `rsa.rs` の `generate_with_draw_budget` (WIP `:541`): `from_be_slice_vartime` が 1 件 (e の読み、WIP `:591`。
       `validate_rsa_generate_capability` の e の上限の後なので ≤ 5 octet)。
    他の関数の hit、許可した関数の 2 件目、許可した関数での別の名前 (例 `from_be_slice`) はどれも赤で、失敗の message は D7 の「長さの上限」を
    指す。**`from_be_slice` (呼び出し側が精度を渡す形) の許可は 0 件**: 実装の WIP の `rsa/components.rs:89` の `decode_uint(bytes, precision)`
    は draft 8 の精度の正規化の形で、D7 の「精度」(PM 1609) が削除したもの。最終 head の `decode_uint` は精度の引数を持たず
    `from_be_slice_vartime` を 1 回呼ぶ形に畳む (WIP の `decode_public_uint` (`:96`) も同じ `decode_uint` に畳む、D7)。呼び出し側が計算した
    精度は wrap した値でも型の上は区別できないので、許可の一覧に残さない。
  - **(b) e の上限の定数の出現 (round 5 の MIN-3)**: `MAX_PUB_EXPONENT` の出現 (word で照合、上と同じ comment の扱い) がすべて
    `rsa/components.rs` の `exceeds_max_pub_exponent` の中にあること。octet 数 (`div_ceil(8)`) もこの関数の本体で導き、module の
    `const` に出さない。述語の unit test は境界の値を literal (2^33 − 1 など) で書き、定数を引かない (定数から作ると oracle が実装と同じ
    式になる)。これで generate と import が同じ述語を通ること (D7 の「e の検査」の「式は 1 つ」) を source で固定する —
    T-e-cap-shared は値の境界だけを固定し、同じ閾値の別の写しは値では区別できない (X38)。
  **対照**: (a) は許可した 2 つの関数のそれぞれで hit を 1 件見つけること、(b) は `exceeds_max_pub_exponent` の中で 1 件以上見つけること
  を assert する (関数の名前を変えた・constructor を別の名前に変えた時に 0 件で緑にならない)。X37 (a) と X38 (b) で赤になる。F8 の
  `git grep` の確かめをこの test が毎回固定する。
- **T-trip** (`oaep.rs`。source を走査する): POSITIVE は、`oaep_decrypt` が aws-lc-rs の
  `OaepPrivateDecryptingKey` を通ること。NEGATIVE は、`src/` の中に次の marker が無いこと: `Oaep::` / `Oaep<` /
  `Pkcs1v15Encrypt` / `.decrypt(` と `.decrypt_blinded(` の rsa の `PrivateKey` への呼び出し / `.oaep_decrypt` /
  `.pkcs1v15_decrypt` (いずれも method 呼び出しの形。elidex の自由関数 `oaep_decrypt(` とは区別する)、および rng の無い署名の
  `.sign(` / `.pss_sign` / `.pkcs1v15_sign` (許すのは `.sign_with_rng(` だけ。D3)。失敗の message は deny.toml ではなく
  D5 / `#11-rsa-oaep-backend-reunify` を指す。
- **VM** (`crates/script/elidex-js/src/vm/tests/tests_crypto/rsa.rs`、375 行): `generateKey({modulusLength: 512})` が
  `OperationError` で reject されること (script から観測できる変化。crate より前で検査するので速い)。
- WPT: repo に WebCryptoAPI の subset は無い (`git grep -l -i WebCryptoAPI` は 0 件。対照として同じ式で
  `git grep -l -i webcrypto` が hit することを確かめる)。supported surface は crate の unit test と VM の test で守る。

### §5.3 Mutations (最終 head で 1 回、debug build。結果は PR 本文に書く)

| # | mutation | 赤になる test |
|---|---|---|
| X1 | 生成の下限 1024 → 1023 | T-floor-gen、capability table C1 |
| X2 | 生成の下限の検査を削除 | T-floor-gen (panic の seam。crate の `ModulusTooSmall` は seam より前に返るので、message の assert で区別する) |
| X3 | `public_key_from_parts` の範囲を `PublicKey::new` に戻す | T-import-small (spki / jwk) |
| X4 | `decode_rsa_pkcs8` の OID 検査を削除 | T-pkcs8-pss-oid |
| X5 | `private_key_from_parts` を `from_components` (half) に替える | T-unbalanced |
| X6 | `modulus_bits` に `bits_precision` を使う | T-modlen-precision |
| X7 | `rsa_error` で `take_error` を使わずに `Error::Rng` を generic な OperationError にする | entropy failure test、T-rng-fail-sign (error の等値) |
| X8 | PSS の scheme の `blinded` を false にする | `rsapss_sign_blinds_the_private_key_exponentiation` |
| X9 | `sign_with_rng` を `sign` に替える | T-trip |
| X10 | `oaep_decrypt` を rsa の `PrivateKey::decrypt_blinded` (rsa 0.10 surface) で書く | T-trip |
| X11 | sign の呼び出し側で `rsa_error` を通さず `map_err(\|_\| operation(…))` にする | T-rng-fail-sign (error の等値) |
| X12 | `TryClosureRng` の予算の検査を削除 | T-budget-exhausted |
| X13 | **欠番** (PM 1609)。draft 8 + delta 1 の X13 (`decode_uint` の正規化の削除) は、正規化そのものを削除した (D7) ので無い。番号は付け直さない | — |
| X14 | `decode_rsa_pkcs8` で version multi を DataError に戻す | T-multi |
| X15 | `jwk_primes` で CRT の全部の欠落を DataError に戻す | T-recover |
| X16 | export で `oth` を出さない / `other_prime_infos: None` にする | T-multi |
| X17 | `decode_rsa_pkcs8` の parameters NULL の検査を削除 | T-pkcs8-pss-oid |
| X18 | 分割が最初の成功の後も試行を続ける (draft 4 の固定 T 回に戻す) | T-recover-schedule (a) |
| X19 | 復元で最初の分割の後に再帰しない (2 つの因子を葉にする) | T-recover (b) |
| X20 | 葉の降順の並べ替えを削除 | T-recover (c) (crate の結果との等値) |
| X21 | `jwk_primes` を素数なしの `from_components` (crate の C.2) に戻す | T-recover (a) / (b) |
| X22 | 復元の予算切れを OperationError に写す / seam の失敗を DataError に写す | T-recover-errors、T-recover-seam-op (後半) |
| X23 | 復元の失敗 (葉が 1 つ、`validate` の失敗) を OperationError に写す | T-recover (d) |
| X24 | OAEP の素数の個数の検査を削除 (multi-prime を受けて保存する) / 検査を RSASSA・PSS にも掛ける | T-oaep-multi |
| X25 | k = e·d − 1 を n の精度で wrap させて求め、k の検査もしない (draft 4 の形) | T-recover-k0 (`shr(W)` の panic) |
| X26 | X25 に「`shr` の前で k = 0 だけを DataError にする」を足す (panic は塞ぐが wrap は残す) | T-recover-wide-k |
| X27 | 前検査 (1 ≤ d < n、k の奇偶) を削除 | T-recover-errors (seam が呼ばれる) |
| X28 | 葉の判定を 1 回の失敗にする (T → 1) | T-recover-schedule (b) |
| X29 | 前検査から d < n の比較だけを削除する (k の奇偶の検査は残す) | T-recover-errors (奇数の d = n で seam が呼ばれる) |
| X30 | 秘密鍵の JWK の分岐から `public_key_from_parts` の呼び出しを削除する (base の形) | T-recover-pubcheck (a) (k = 0 で `shr(P)` の panic)、(b) (seam が呼ばれる) |
| X31 | `public_key_from_parts` を `check_public_exponent` より前に呼ぶ (順序を逆にする) | T-jwk-private-e-cap (NotSupported ではなく DataError) |
| X32 | decode の長さの上限 (n 以外の成分の有効な octet 数 ≤ L_n) を削除する | T-normalize (e) の seam の段 (L_n + 1 octet の d / qi が `Ok` になる) |
| X33 | n の上限 (octet 列の bit 長 > 16384 → NotSupported) を削除する (decode の後の `check_modulus_bits` も無い、上限は 1 か所) | T-normalize (f) (2049 octet の n が DataError になる) |
| X34 | pkcs8 の decode で e の検査 (`check_public_exponent`) を飛ばす (base の形) | T-jwk-private-e-cap の pkcs8 の case (NotSupported ではなく DataError) |
| X35 | generate の e の検査を `exceeds_max_pub_exponent` から外し、有効な octet 数 > 5 だけで判定する (generate だけが別の式を持つ形、delta 2) | T-e-cap-shared (a) (2^33 が generate で通る) |
| X36 | `decode_uint` が先頭の 0 を除く前の符号化の slice を `from_be_slice_vartime` に渡す (上限を測る slice と読む slice が別、delta 2) | T-normalize (e) の seam の段の先頭の 0 の case (精度が 2·L_n octet の幅になる) |
| X37 | `public_pair` で n を `decode_uint` を通さず `from_be_slice_vartime` で直接読む (実装の WIP の `decode_public_uint` の形、delta 2) | T-trip-decode (許していない出現) |
| X38 | `validate_rsa_generate_capability` が `exceeds_max_pub_exponent` を呼ばず、同じ閾値の写し (有効な octet 数 > `MAX_PUB_EXPONENT` の octet 数なら拒否、以下なら u64 に畳んで `MAX_PUB_EXPONENT` と比べる) を持つ (受ける値は同じで式が 2 つ、round 5 の MIN-3) | T-trip-decode (b) (`exceeds_max_pub_exponent` の外の `MAX_PUB_EXPONENT`)。T-e-cap-shared は緑のまま (値の境界は同じ) |

## §6. 検証 (CI slot で行う。この memo の作者は cargo も mise も走らせていない)

```sh
cargo fmt --all
cargo test -p elidex-api-crypto --all-features
cargo test -p elidex-js --all-features tests_crypto
cargo tree -e features -i rsa            # getrandom / hazmat が無いこと (I2、I3×I7)
cargo tree -d | grep -E 'rsa|num-bigint-dig'   # rsa 0.9 / num-bigint-dig が無いこと (rand_core は 0.9 が他の dependent で残る、I6×I7。下の数で見る)
cargo tree -i crypto-bigint               # 1 つの版 (0.7.11 以上) に解決され、elidex-api-crypto・rsa・elliptic-curve・crypto-primes がそれに依る (D4)
cargo tree -i rand_core@0.10              # 1 つの版 (0.10.1 以上) に elidex-api-crypto・rsa・elliptic-curve が依る (D4、PM 1609)
/usr/bin/grep -c '^name = "crypto-bigint"$' Cargo.lock   # 1 (D4)
/usr/bin/grep -c '^name = "rand_core"$' Cargo.lock       # 2 (0.9 と 0.10)。0.10 の entry は 1 (D4 の式)
/usr/bin/grep -c '^name = "sha2"$' Cargo.lock            # 対照: 2 (先に確かめる)
cargo deny check                          # RUSTSEC-2023-0071 の ignore なしで advisories / licenses / bans が通る (重複は multiple-versions = "warn" で警告だけ、D4)
python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-12-rsa-0-10-migration.md
mise run ci                               # push の前
```

測定 (結果は PR 本文に記録する。測定の並列度は 2 本まで):
- M-a: §5.2 の T-floor-gen (1024、最悪の指数 2 つ) を debug / release で時間を計る。
- M-b: ml ∈ {1024, 2048} × e ∈ {3, 65537, 2^33−1, 3·5·7·…·29} を seed 32 個ずつ、ml ∈ {4096, 8192} を同じ e で seed 8 個
  ずつ release で回し、wall time と **draw 回数** の最大と中央値を記録する。D2 の予算 B(ml) はこの draw 回数から決める。
- M-c: RNG を失敗させた生成が最初の draw で終わること (draw 回数 = 1)。
- M-d: sign のレイテンシで、2048 / 4096 bit について half 幅 (crate の既定) と wide を比べる (release、32 回の中央値。
  D7 の記録用で、判定には使わない)。
- M-e (PM 1594 の条件 (3)): D10 の復元の時間 (release、T = 64) を、2 素数 **2048 / 4096 / 16384 bit** (と 8192 bit、3・4 素数
  2048 / 4096 bit) で計り、中央値と最大を PR 本文に書く。上限 (VM-defined の拒否) が要るかは M-e の後で決め、要るなら PM に
  上げる (§8)。

## §7. 実装の時に確かめる事実 (test を書く前に)

- F1. crypto-bigint 0.7 の `BoxedUint` で、big-endian の slice を有効な octet 数 (先頭の 0 を除いた slice の長さ、D7) のまま読む API (`from_be_slice_vartime`、
  精度 = octet 数 × 8 を limb に切り上げた幅、0.7.11 `src/uint/boxed/encoding.rs:52-54`) を最終 head で確かめる。T-trip-decode (a) の照合の
  対象を決めるため、`BoxedUint` の big-endian / little-endian の constructor の一覧 (`from_be_slice*` / `from_le_slice*` / `from_be_bytes` の有無)
  も同じ 0.7.11 で引く (round 5 の MIN-1)。`validate_jwk_crt` の比較 (`rsa.rs:482-490`) が精度の
  違う値どうしで数値の等値になること (0.7.11 の `PartialEq` は `UintRef` の `ct_eq`、D7 の「精度」の (b)。PM 1609 で読んだ)。
- F2. wide の方針で作った鍵、および multi-prime の鍵を `encode_rsa_pkcs8` で書いた DER が最小の DER INTEGER を出し、export が
  byte 単位で round-trip するか。
- F3. aws-lc-rs の `PrivateDecryptingKey::from_pkcs8` は釣り合わない素数を受けるか (今の挙動の確認)。
- F4. 0.9 で d ≥ n の jwk が受けられていたか (D1 の表の「変化」欄を確定する)。
- F5. `PublicKey::verify` が、1024 byte を超える signature で crate の制限にかからないこと (T-big-verify)。
- F6. workspace の `sha1` / `sha2` に `oid` を足しても、他の workspace crate の build と `cargo deny` に影響しないこと。
- F7. aws-lc-rs の RSA verify API が SPKI DER を受けるか、PKCS#1 の `RSAPublicKey` を受けるか (T-xv の組み立て)。
- F8. **到達性 (I8)**: lock bump 後の crypto-bigint 0.7.11 で、page 由来の `BoxedUint` が通る crate の呼び出し
  (`from_components_inner`、`validate_private_key_parts`、`recover_primes`、`precompute`、`rsa_decrypt`、`PublicKey` の
  構築と verify) と、**D10 自身の crypto-bigint の呼び出し** (`resize`、`checked_mul`、`wrapping_sub`、`trailing_zeros`、`shr`
  (shift ≥ 精度で panic)、`div_rem` (除数の `NonZero::new`)、`Odd::new`、`Odd` の `gcd`、`BoxedMontyForm::new` /
  `pow_bounded_exp` / `square`、`BoxedMontyParams::new` (因子ごとに 1 回、0.7.10 `monty_params.rs:232`)、`ct_select` / `ct_eq`) を
  列挙し、精度の `assert` (0.7.10 の `ct.rs:53, 65`、`add.rs:50` と同等のもの) **と `debug_assert`** (例 `BoxedMontyForm::new` の
  `debug_assert_eq!`、`boxed_monty_form.rs:37`。release では不一致が黙って通る) に届く呼び出しが、有効な octet 数のまま来た精度の違う
  入力でも当たらないこと (crate が揃える・比較が精度に依らない・D10 の値は n から導く) を source で確かめる。PM 1609 の列挙 (D7 の
  「精度」の式と対照) を最終 head と 0.7.11 で引き直し、hit が増えていればここで判定する。rsa が d と素数を揃えること
  (`private_key.rs:247-251, 293-299`) もこの一覧に入れる。D10 の値 (m、D、m / D、g、y、x) が分割の全体で W のままであること (D10 手順 3 の「精度」) も
  ここで確かめる。D10 への page の値の入口は `jwk_primes` の 1 つだけで、`check_public_exponent` → `public_key_from_parts` →
  1 ≤ d < n の後である (D10 の「入口は 1 つ」の grep) ので、D10 の呼び出しの列挙はこの入口の後の値について行う。
  `expect` / `unreachable` (例 `generate.rs:127`) に page の入力が届かない
  ことも同じ一覧で確かめる。**crypto-bigint の decode の `expect` / `debug_assert!`** (`src/bitlen.rs:72` の `mul` の `expect("u32 overflow")`、
  `:65` の `usize_to_u32` の `debug_assert!`。D7 の「精度」の (i') — PM 1609 の (i) の式は `expect` を拾わなかった) もこの一覧に入れる
  (PM 1614)。page の値が `BoxedUint` の constructor に届くのは decode の長さの上限 (D7) の後だけであることを、最終 head で
  `git grep -n -P 'from_(be|le)_slice\w*|BoxedUint::from_be_bytes' -- crates/api/elidex-api-crypto/src ':!crates/api/elidex-api-crypto/src/tests/'`
  の各 hit について確かめる (式は T-trip-decode (a) と同じ。`-w from_be_slice` は `_vartime` / `_truncated` を拾わない、round 5 の MIN-1。
  `//` の行の hit は数えない。実装の WIP では `rsa/components.rs:89` の `from_be_slice(bytes, precision)` (精度の正規化の形、D7 で削除し
  `decode_uint` に畳む)、`:96` の `decode_public_uint` (上限より前に呼ばれている、D7 で `decode_uint` に畳む)、`rsa.rs:591` の
  `generate_with_draw_budget` の e (`validate_rsa_generate_capability` の e の上限の後なので ≤ 5 octet)、`rsa/recover.rs:239` (unit test の
  fixture、`decode_uint` を通す形に書き換える)。最終 head の期待は T-trip-decode (a) の許可の一覧 (関数ごとに 1 件、計 2 件))。この確かめは最終 head の 1 回ではなく、T-trip-decode (§5.2、delta 2) が test として
  毎回固定する。T-normalize の各 case はこの一覧から選ぶ。RFC 3447 §3.2 の本文 (D7 の「長さの上限」の根拠の引用は RFC 8017 §3.2 のもので、
  RFC 3447 の本文と同じ文言であることは未確認、delta 2) もここで読んで確かめる。
- F9. rsa の re-export `rsa::pkcs1` が `other_prime_infos` を持つ型を出すこと (`alloc` が有効、R19) と、workspace が pkcs1 を
  直接の依存に足す必要があるか。
- F10. crate の復元 (素数なしの `from_components`) が T-recover (c) の fixture (e = 65537 / 2^33 − 1、釣り合わない素数、
  d = e^−1 mod φ) で p, q を返すこと (test の oracle として使うため)。
- F11. `ops::import_key` (`ops.rs:198`) の呼び出し側を実装の時の head で数え直す (D3 (d) の一覧: VM `subtle_crypto/ops.rs:266` /
  `:762`、crate の `derive_key` `ops.rs:642` (VM `:596`)、test 83 + 7 箇所。D3 (d) の `git grep` の式)。crate の `unwrap_key`
  (`ops/cipher.rs:246`) は import を呼ばないので変えない。
- F12. crypto-bigint 0.7.11 で R22 の関数が同じ名前と CT の性質を保つこと (0.7.10 で読んだ)。

## §8. 問いの答え

**PM 1586** (plan-review r1 `4890fbae` の Q-A / Q-B / Q-C):

- Q-A = (a): multi-prime の鍵と CRT の欠けた JWK の秘密鍵を受ける (RFC3447 §3.2、JWA §6.3.2、pkcs8 step 6 / jwk step 10、
  RSA-PSS は step 9)。条件 = rsa 0.10.0 で構築と sign ができること。結果は §0.1: (i) はできる (R18)、(ii) は e > 2^16 の
  2 素数だけ (R20、**B1**)、(i) は RSA-OAEP で D5 と衝突する (R21、**B2**)。B1 / B2 は PM 1589 / 1592 で決まった (下)。export (pkcs8 / jwk の `oth`) は D7。landing で
  `#11-core-browser-parity-deviations` の rsa の facet と allowlist の行 12–15 / 17 / 19 / 23 を外す (§9、§10)。
- Q-B = (a): `TryClosureRng` に draw の予算を入れ、`#11-rsa-keygen-search-budget` を閉じる (D2)。値は M-b から決める。
- Q-C = (a): spec の label を `Web Cryptography API` にした (§3)。draft 4 の「preflight の shortname の訂正は別の PR」は PM 1586 の
  訂正で撤回 (前提が偽)。label の表の重複は `#11-k2-wire-base-defect-program` の CR#15 が持つ。

**PM 1589** (draft 3 の §0.1):

- B1 = (a): n, e, d から全部の素因数を求める関数を elidex-api-crypto に足す (D10)。条件 (1) CT と固定の schedule (PM 1594 で改めた、下)、(2) seam と
  draw の予算、error の写し方、(3) test vector と mutation、(4) 出典と VM-defined の部分は D10 / §5.2 / §5.3 に書いた。
  鍵生成の停止は draw の予算だけに依る (ml ≥ 70 の導出は削除、D2) ことも PM が受けた。

**PM 1592** (B2、user が (a) を「for now」で選んだ):

- RSA-OAEP の素数 3 個以上の秘密鍵の import は NotSupportedError (VM-defined、仕様に対する欠陥、D5)。RSASSA / RSA-PSS の
  multi-prime は受ける。解除の条件は `#11-rsa-oaep-backend-reunify` が持ち、その Re-eval (2027-01-31) で見直す (§9)。

**PM 1594** (r2 と並べて回した D10 の形):

- D10 = (b): 教科書の形で、各分割は最初の成功で止まる。PM 1589 の条件 (1) は「秘密値への算術は CT で、反復の回数は乱数の g と
  分割木の形だけで決まる」に改めた。条件は 3 つ: (1) 観測量 (v2(p_i − 1) の大小関係と各分割の試行の回数) を名指し、数 bit に
  とどまり因数分解に効かない根拠を段付きで書く、(2) 秘密についての観測になるのは unwrapKey だけで、u は Sign の時間で既に
  見えると書く、(3) M-e (2048 / 4096 / 16384 bit) を PR 本文に書き、上限の要否は M-e の後で決め、要るなら PM に戻す。
  (c) 小さい T は退けた (有効な鍵を落とす)。反映は D10 (残る観測、退けた案、B_rec、費用)、§5.2 T-recover-schedule、§5.3 X18、§6 M-e。
- この memo が補ったもの: 葉の判定 (T 回の失敗で葉、D10)。PM 1594 は分割の止め方だけを決めていて、u が分からない JWK では
  葉の止め方が別に要る。

**PM 1601** (draft 5 の 2 つの開いた点):

- 葉の判定 (T = 64 回続けて分かれない因子を素数とみなす) を受けた。D10 に VM-defined の確率の上限 ≤ (u − 1)·2^−64 として名指し、
  PM 1594 の (c) (T = 16、2^−16) との違い (2^−64 は標準的な Miller–Rabin の誤りの上限と同じ無視できる水準で、ここでの素数性の
  判断はどの方法でも確率的) を書いた。Miller–Rabin は退けた案のまま、M-e の後に見直す。
- parameters NULL の読み (NULL は pkcs8 step 2 の RFC5208 の parse の一部として要求され、それ以外は step 3 の DataError) を
  受けた。根拠は RFC 8017 Appendix A.1 (rsaEncryption の parameters は NULL、SHALL) で、§1 と D7 の引用を RFC3447 から改めた。
  `rsa.rs:237-238, 245` の comment (今は step 4) を直すことは D9 の一覧にある。

**PM 1602** (draft 6 の Step 4.5 の re-review): draft 7 が IMP-1 / MIN-1 / MIN-2 と PM の追加 (a) / (b) に答えた (D10、§1、D7、§5.2、§5.3 X30 / X31、F8)。MIN-2: 主たる cite を RFC3447 A.1 に戻し、RFC 8017 A.1 は後継として併記した (上の PM 1601 の行の「RFC 8017 へ改めた」は draft 7 で覆った)。draft 7 の re-review (CRIT 0 / IMP 0 / MIN 4) の MIN は draft 8 で直した。

**PM 1607** (ratify (PM 1604) の後の plan delta 1。実装の途中で分かった 4 点。4 点とも PM が決めた):

- (1) crypto-bigint を直接の依存にする: `crypto-bigint = { version = "0.7.11", default-features = false, features = ["alloc"] }`、
  import は `crypto_bigint::`。rsa 0.10.0 の re-export は `BoxedUint` だけで、`elliptic_curve::bigint` から借りる経路は採らない。
  PR は `cargo deny` の duplicate の結果の行と `cargo tree -i crypto-bigint` (1 つの版) を持つ (証拠は PM 1609 で差し替えた、下)。反映は D4、I6、§0 の workspace の段落、
  I6×I8、§6、§10 (i)。
- (2) T-normalize (c) を差し替えた: 旧 (c) の「先頭の 0 で長い p / dp」は X.690 §8.3.2 と RFC 7518 §2 (Base64urlUInt) の最小の
  符号化により有効な鍵として表せない。新 (c) は最小の符号化のまま短い d (`SHORT_D_1024`)。I8 の目的は保たれる。反映は §5.2
  T-normalize、§5.3 X13。
- (3) `recover_prime_factors` の signature は実装の形を正とする (`fill_random` を受け、予算と `TryClosureRng` は中で作り、
  `AlgorithmError` を返す。`recover_with_budget` は private)。`RecoverError` は無い。seam の失敗が OperationError で返る test
  (T-recover-seam-op) を足した。入口は 1 つ (PM 1602) は変わらない。反映は D10、D3 の `rsa_error` の段落、§5.2、§5.3 X22。
- (4) pem: rsa 0.10.0 の `encoding` は pkcs1 / pkcs8 の `pem` を有効にする (依存の宣言の features)。elidex は pem の API を使わない。
  反映は D4。
- Step 4.5 の focused review が (i) (1) の D4 の依存の決定と証拠、(ii) (2) の新しい cite (X.690 §8.3.2、RFC 7518 §2) を見る。
  その結果は下の PM 1609 (同じ delta 1 の第 2 round)。

**PM 1609** (delta 1 の focused review (i) / (ii) への答え。同じ plan delta 1 の第 2 round。PM が決めた):

- A (ii-IMP-1): X13 は T-normalize (c) で赤にならない (rsa 0.10.0 が d と素数を n の幅に揃え、D10 も d を揃える)。そこで elidex の decode の
  精度の正規化がどれかの呼び出しを支えているかを列挙した (式と対照は D7 の「精度」)。結果は **0** — 精度の違いで crypto-bigint の
  `assert` / `debug_assert` に当たる、または誤った結果になる呼び出しは無い。したがって正規化と X13 を plan から削除した (設計優先、
  One issue, one way)。精度を揃えるのは rsa (`private_key.rs:247-251, 293-299`) と D10 (`recover.rs:129`) の責務。SHORT_D_1024 と T-normalize
  (c) は I8 の「panic しない」の確かめとして残し、(c) の精度の条件は `Limb::BITS` から求める形にした (ii-MIN-1)。n の精度を超える成分は
  crate が拒否し、その費用は base と同じ (§3.1) (この文は PM 1614 で置き換え: n より長い成分は `BoxedUint` にする前に decode の
  長さの上限が拒否する、D7 の「長さの上限」。delta 2 の注記)。反映は I8、I1×I8、I3×I8、I5×I8、§3.1、D7、D8、D10 手順 1、§5.2 T-normalize、§5.3 X13
  (欠番)、F1、F8、§10 (iii)。
- B (i-IMP-2): rand_core 0.10 も直接の依存にする (PM 1607 (1) と同じ規則。D4 の例外にする案は退けた):
  `rand_core = { version = "0.10", default-features = false }`。`rng.rs` (base `:22`) と `rsa/recover.rs` の `elliptic_curve::rand_core` は同じ
  実装の commit で `rand_core::` に替える。反映は §0 の workspace の段落、I6、D4、D9、§10 (i)。
- i-IMP-1: D4 の証拠を差し替えた — `cargo tree -i` が 1 つの版に解決すること、Cargo.lock の entry の数 (crypto-bigint 1、rand_core 2 で
  0.10 は 1)、対照 `sha2` = 2。`deny.toml` の `multiple-versions = "warn"` により `cargo deny` は重複で落ちないので、証拠から外した。
  §6 の `cargo tree -d | grep rand_core` (rand_core 0.9 が残るので常に hit する) も直した。反映は D4、§6、§10 (i)、I6×I7。
- i-IMP-3: workspace の `Cargo.toml:138-143` の comment (「0.14 の EC の line からしか届かない」「lock が保証する」) を新しい crypto-bigint の
  entry の comment に畳む指示を足した。反映は D4、D9、§10 (i)。
- MIN: elliptic-curve 0.14.3 の crypto-bigint の要件は `0.7.8` (`^0.7.5` を直した、§0、D4)。直接の entry が足す feature は無い (D4)。
  「経路も 1 つ」→「elidex のコードの import の経路が 1 つ」(D4)。ii-MIN-2: DER の側の証拠 (der 0.8.2 `src/asn1/integer/uint.rs:358-365`) と、
  引いた JWK の test が `n` だけを固定することを §5.2 T-normalize の PM 1607 の段落に足した。

**PM 1614** (delta 1 の review iii への答え。同じ plan delta 1 の第 3 round。PM が決めた。開き直さない):

- (1) 成分の長さの上限 (review iii の IMP-1): crypto-bigint 0.7.11 の `from_be_slice_vartime` は `bitlen::mul(len, 8)` で精度を求め、2^29 octet を
  超えると debug で panic、release で wrap して下位の octet だけを残す (別の値を受ける)。そこで decode の 1 か所で、`BoxedUint` にする前に
  octet 数で上限を置く: n は 16384 bit を超えれば base と同じ NotSupported (base `rsa.rs:857-864` `check_modulus_bits`、VM-defined の
  capability の境界)、他の成分は n の有効な octet 数を超えれば DataError (jwk step 10.3、pkcs8 step 6)。段: 仕様は沈黙 → 設計原則 (Security
  by structure、One issue, one way、Ideal over pragmatic)。n より長い成分が範囲の外だという読みは RFC 8017 §3.2 (d < n、dP < p、dQ < q、
  qInv < p、t_i < r_i、素数は n の因子)。長さの上限であって精度の正規化ではなく、X13 は欠番のまま。PM 1609 の列挙 (i) の式が `expect` を
  拾わなかったことを書き、(i') を足して F8 の一覧に `bitlen` の panic を入れた。反映は I8、I1×I8、I3×I8、§3 の表、§3.1、D1 の表、D7
  (「長さの上限」、「精度」の (i')、WIP で置き換えるもの)、D8、D10 (入口の順序、手順 1)、§5.2 T-normalize (d)–(g)、§5.3 X32 / X33、F8。
- (2) slot `#11-rsa-import-component-length-bound` は登録の前に撤回した。§3.1 の受け側はこの PR の上限 (D7) で、slot は無い。
- (3) e の検査を 1 つにする: pkcs8 は `check_public_exponent` を通らず、2^33 − 1 を超える e が crate の `PublicExponentTooLarge` の DataError に
  なっていた (spki / JWK は NotSupported)。pkcs8 も decode の中の同じ検査を通す (One issue, one way)。error class は spki / JWK の側
  (NotSupported、D1 の上限の bullet の段のまま)。反映は D1 の表、§3 の表、D7 (「e の検査」)、D10 (検査の順序)、§5.2 T-jwk-private-e-cap の
  pkcs8 の case、§5.3 X34。
- (4) review iii の MIN: I1×I8 の観測は各成分の符号化の長さで、base でも parse の時間に出ている (新しくない)。§3.1 の「`InvalidPrime`」は wide の
  経路では届かない (積の検査が先に失敗する) と書いた。
- (5) 実装を再開する前 (M1 → 案 2 の後、PM 1613) に、reviewer 1 体の focused review で (1) と (3) だけを見る (冒頭の Status の次の行)。

**delta 2 (review round 4)** (PM 1614 の (5) の focused review への答え。CRIT 0 / IMP 2 / MIN 5。**PM 番号は未定** — driver が PM に
諮る。review は crypto-bigint 0.7.11 の wrap (`bitlen.rs:70-76`、`boxed/encoding.rs:52-54`、`[profile.release]` に overflow-checks が無い) と
error class (webcrypto-2 Import Key の spki step 6 / pkcs8 step 6 / jwk step 10.3 → DataError、Generate Key step 4 → OperationError) を確かめた。
修正の方針は review の後に driver が受けたもの。PM の ratify はまだ):

- IMP-1: generate の e の上限は `validate_rsa_generate_capability` に別の写し (閾値 8 octet) を持ち、import の `check_public_exponent`
  (閾値 5 octet) と式が 2 つあった。byte 列の述語 `exceeds_max_pub_exponent` (NEW) 1 つに寄せ、import は NotSupportedError、generate は
  Generate Key step 4 の OperationError に写す。反映は D7 の「e の検査」、§3 の表 (iii)、D1 の「generate の e の上限」の行 (「変更なし」を
  値は変わらない・式を共有、に直した)、D7 の WIP で書き換えるもの、D8、§5.2 T-e-cap-shared、§5.3 X35、§9 の
  `#11-rsa-keygen-search-budget` の Sites。
- IMP-2: `decode_uint` は先頭の 0 を除いた slice で上限を測り、同じ slice を `from_be_slice_vartime` に渡す。JWK / DER の decoder の最小の
  符号化の強制は第 2 の線であって保証ではない (「普通は」を削除)。反映は D7 の「長さの上限」の置き場所、「精度」(本文と (e))、
  I1×I8、D8、D10 手順 1、§5.2 T-normalize (e) の先頭の 0 の case、§5.3 X36。
- MIN-1: `from_be_slice_vartime` の出現を `decode_uint` と generate の e (上限の後) の 2 か所に限る source tripwire T-trip-decode (対照:
  許した 2 か所を見つけること) を足した。§5.2、§5.3 X37、F8。
- MIN-2: §3.1 の「変更なし」を外し、n の bit 長の検査が `BoxedUint` の無い decode の段に移って WIP の切り詰めの欠陥を塞ぐことを書いた。
- MIN-3: WIP `rsa.rs:944-953` の `check_public_exponent` の doc comment (pkcs8 の「a rare divergence」) を D7 の書き換える一覧に足した。
- MIN-4: 上の PM 1609 の A の「n の精度を超える成分は crate が拒否し」に「PM 1614 で置き換え」の注記を足した (履歴は書き換えない)。
- MIN-5: 長さの上限の根拠の cite を、WebCrypto が規範として引く RFC 3447 §3.2 にし、RFC 8017 §3.2 を同等の後継として併記した
  (D7 の「長さの上限」の見出しと根拠、退けた案)。WebCrypto が [RFC3447] を引くことは webref で確かめた。RFC 3447 §3.2 の本文は
  webref の対象外で読んでいない (未確認、F8 で読む)。PM 1614 の行の「RFC 8017 §3.2」は履歴なのでそのまま。
- **re-review (round 5): CRIT 0 / IMP 0 / MIN 4, applied** (delta 2 (162d4171..07e69e32) の focused re-review。PM 番号は無い):
  - MIN-1: T-trip-decode の照合を `from_be_slice_vartime` から、`BoxedUint` の constructor のうち精度を長さから求めるもの全部
    (`from_(be|le)_slice\w*` の前方一致と `BoxedUint::from_be_bytes`) に広げた (`-w from_be_slice` は `_` が word の文字なので兄弟を拾わない)。
    F8 の `git grep` を同じ式にした。WIP `rsa/components.rs:89` の `from_be_slice(bytes, precision)` は精度の正規化の形 (PM 1609 で削除) なので
    `decode_uint` に畳み、`from_be_slice` の許可は 0 件とした。
  - MIN-2: 許可を件数 (2 件) から関数ごと (`decode_uint` と `generate_with_draw_budget` に 1 件ずつ) にし、`//` / `///` の行を飛ばし、
    `src/` の中の `#[cfg(test)]` の module も走査する (範囲の判定を持たない) と理由付きで書いた。
  - MIN-3: T-e-cap-shared の主張を値の境界だけに弱め、述語の共有は T-trip-decode (b) (`MAX_PUB_EXPONENT` は `exceeds_max_pub_exponent`
    の中だけ、対照は同関数の中の 1 件以上) で固定する。§5.3 X38 を足した。D7 の「e の検査」の末尾も同じに直した。
  - MIN-4: F1 / F8 / T-normalize (c) の「符号化の長さ」を delta 2 に合わせて「有効な octet 数」に直した。

**未決 (M-e の後)**: D10 の費用の上限。page が n (≤ 16384 bit) と素数の個数を選べるので、復元は VM thread を長く占有し得る。
上限 (u の上限、または復元だけの n の上限。どちらも VM-defined の拒否) が要るかを M-e の結果で決め、要るなら PM に上げる。
葉の判定を Miller–Rabin にして葉の試行を半分にする案 (D10 の退けた案) もその時の選択肢。

**PM 1583** (draft 2 の問い):

- Q1 (D2): Re-eval 2026-12-31 の据え置きは PM 1586 Q-B で置き換わった (slot を閉じる)。
- Q2 (D5): `#11-rsa-oaep-backend-reunify` を登録 (pmo-queue:11 で登録待ち)。`#11-rsa-oaep-decrypt-pure-rust-on-marvin-fix` の再開。
- Q3 (D1): 下限 1024 は保つ。根拠は Generate Key step 4 (D1 に引用)。hazmat の生成は採らない。
- 分割: 1 本のまま (preflight は SPLIT-RECOMMENDED で SPLIT-DEFAULT ではない、PM 1580 / 1583)。

## §9. Slots (landing の時に PM に `<path>:<lines>` で渡す)

閉じる行は ledger の形 `~~\`#11-…\`~~ — **✅ CLOSED by [#<PR>](…) \`<sha>\` (<日付>; PM <n>; CI/tools; <要約>)**. History: <元の本文>` に書き換える。

- `#11-closure-rng-rand-core-06-bridge` → **✅ CLOSED by** この PR。要約: 予告 (0.10 の trait に移す) とは違い、`ClosureRng` を
  削除した (D3)。印は `rng.rs:18,107`、`Cargo.toml:175`、`.github/dependabot.yml:32` (同じ commit で消える)。
- `#11-rsa-keygen-search-budget` → **✅ CLOSED by** この PR (D2、PM 1586 Q-B)。要約と各 field:
  - Defect: 「(解消) 鍵生成の停止は `TryClosureRng` の draw の予算で構造的に保証される。予算が尽きた生成は Generate Key
    step 4 の OperationError」。
  - Sites: `rng.rs` `TryClosureRng::with_draw_budget`、`rsa.rs` `generate` / `generate_with_draw_budget` / `rsa_error`、
    `rsa/keygen_params.rs` `validate_rsa_generate_capability` (下限 1024 = `PublicKey::MIN_SIZE`、e の上限)、`rsa/components.rs`
    `exceeds_max_pub_exponent` (e の上限の述語。generate と import が共有し、generate は OperationError に写す、D7 の「e の検査」、delta 2)。
    `MIN_RSA_GENERATE_MODULUS_BITS` の導出の doc と `const _` の guard は削除した。
  - Trigger: 発火した (この PR = rsa の版の変更)。印 (a) (`rng.rs` の「When `rsa` 0.10 is stable」の pointer) は `ClosureRng` と
    一緒に消え、印 (b) (lane SSoT の Dependabot triage の手順) は CI/tools の driver が lane SSoT から外す。
  - Measured: M-b の draw 回数と、それから決めた予算 B(ml) (PR 本文)。
  - Closed by: 「draw の予算 (候補として書かれていた方法)。0.10 の fallible な RNG で戻り値によってループが止まるので、
    unwind も鍵生成の置き換えも要らなかった」。
- `#11-core-browser-parity-deviations`: group (h) の multi-prime と CRT の欠けた JWK の部分を外す (allowlist の行 12–15 /
  17 / 19 / 23 の削除と一緒)。group (h) の大きさの上限 (8192 / 16384) の部分と class D の行 11 / 16 / 18 / 20 / 21 / 22 は残る。
- `#11-ecs-mission-ratchet-rekey`: 変更なし。`rsa.rs` の §20.8.4 (行 21) は Known residue のまま。

新規 (PM 1583、D5、pmo-queue:11):

| Slot | Why deferred | Trigger | Re-eval |
|---|---|---|---|
| `#11-rsa-oaep-backend-reunify` | rsa 0.10 の constant-time は hardening であって検証ではない (R2)。復号は Marvin の oracle そのもので、差し替えには差し替え先についての良い方向の証拠が要り、それがまだ無い (D5) | rsa ≥ 0.10 の constant-time が検証されたという証拠: upstream の marvin-toolkit の結果の公開、独立の audit 等 (PM 1583)、または elidex 自身の timing の測定 | 2027-01-31 (PM 1592 の OAEP の multi-prime の制限もこの日に見直す。user の「for now」) |

`#11-rsa-oaep-backend-reunify` の他の field:
- Owner: CI/tools。
- Defect: ([elidex principle] One issue, one way) RSA の backend が 2 つ (RSASSA / PSS = rsa crate、OAEP = aws-lc-rs)。OAEP の鍵は 2048..=8192 bit の VM-defined の制限を持つ。aws-lc-rs は multi-prime の秘密鍵を読まない (R21) ので、RSA-OAEP の素数 3 個以上の秘密鍵の import は NotSupportedError (VM-defined、RFC3447 §3.2 と §22.4.4 pkcs8 step 6–7 / jwk step 10.3–10.4 に対する欠陥、D5、PM 1592)。
- Sites: `rsa/oaep.rs` (`oaep_encrypt` / `oaep_decrypt`)、`rsa.rs:95-118` (OAEP の範囲)、`Cargo.toml:177-186`、`tests/rsa/oaep.rs` の T-trip と T-oaep-multi、`private_key_from_parts` の呼び出し側の OAEP の素数の個数の検査 (D5)。
- Closed by: OAEP を rsa crate に移し、crypto crate から aws-lc-rs の edge を外し、OAEP の範囲の制限と素数の個数の NotSupportedError を外し、T-trip と T-oaep-multi を反転させる PR (閉じた `#11-rsa-oaep-decrypt-pure-rust-on-marvin-fix` の再開)。

## §10. DoD

- (i) `Cargo.toml` で `rsa = "0.10"`。sha1-oid / sha2-oid の alias と rand_core 0.6 が manifest に無い。`crypto-bigint = { version = "0.7.11", default-features = false, features = ["alloc"] }` と `rand_core = { version = "0.10", default-features = false }` が直接の依存にあり、`git grep -n -E 'elliptic_curve::(bigint|rand_core)' -- crates/api/elidex-api-crypto/src/rsa.rs crates/api/elidex-api-crypto/src/rsa crates/api/elidex-api-crypto/src/rng.rs` が 0 行 (対照: base では同じ式が `rng.rs:22` に hit する) (D4、PM 1607 / 1609)。`cargo tree` で I2 / I6 を確認し、D4 の「PR が持つ証拠」((a) `cargo tree -i`、(b) Cargo.lock の entry の数と `sha2` の対照) を PR 本文に書く。workspace の `Cargo.toml:138-143` の comment を書き換えている (D4)。
- (ii) deny.toml に RUSTSEC-2023-0071 が無く、`cargo deny check` が通る。dependabot の 3 つの hold が無い。
- (iii) D1 の表の各行が test で固定されている (§5.1 / §5.2)。§5.3 の X1–X38 (X13 は欠番、PM 1609。X35–X37 は delta 2、X38 は delta 2 の re-review (round 5)) がすべて最終 head で赤になったことを記録する。
- (iv) T-trip が復号と rng の無い署名を禁止し、message が D5 を指す。
- (v) §4 D9 の grep が 0 行 (対照付き)。この PR で足したり変えたりした WebCrypto の cite は、最終 head で webref の `heading` を引き直す。
- (vi) allowlist の行 12–15 / 17 / 19 / 23 が削除され、行 11 / 16 / 18 / 20 / 21 / 22 と対応する source の行が base と byte 単位で同じ。ratchet (`tools` job) が通る。
- (vii) M-a〜M-e を PR 本文に記録し、D2 の予算の値を M-b から決めて PR 本文に書く。`/pre-push` を通す。
- (viii) landing の時に、PM に §9 の slot の扱い (2 つを閉じる、1 つを登録、1 つの facet を外す) を `<path>:<lines>` で渡す。
- (ix) PM 1589 / 1594 (D10、T-recover*) と PM 1592 (D5 の OAEP の制限、T-oaep-multi) が test で固定されている。
