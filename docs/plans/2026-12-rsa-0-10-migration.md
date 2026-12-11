# rsa 0.9 → 0.10 の移行 (Dependabot alert #26 / RUSTSEC-2023-0071) — per-PR plan memo

Status: **draft 8 + plan delta 1〜5** (delta 5 = PM 1701 (案 A): pkcs8 の CRT の field を JWK と同じ述語で検査する (D7 の「CRT の整合」)。delta 4 を最後としていた後の例外 (tests §8)。delta 4 = PM 1700 (案 A): 素数の個数の上限 u_max (VM-defined、計画値 8、M-f で測るまで暫定) を pkcs8・JWK `oth`・D10 の復元に、bit 長の前検査 (RFC 3447 §3.2) を pkcs8 と JWK に置く (D10 の「素数の個数の上限と bit 長の前検査」、§6 M-f)。delta 4 の focused review (round 2) で u_max を 16 から 8 に下げた。各 draft / delta の契機と内容は tests §8 の各行が正。実装前。blocker なし)。
**実装を再開する前 (PM 1614)**: M1 → 案 2 の後 (PM 1613)、実装を再開する前に reviewer 1 体の focused review を回す。見るのは次の 2 点だけ:
(1) 成分の長さの上限 (D7 の「長さの上限」、tests §5.2 T-normalize (e)–(g)、tests §5.3 X32 / X33)、(2) e の検査の統一 (D7 の「e の検査」、tests §5.2 T-jwk-private-e-cap の pkcs8 の case、tests §5.3 X34)。
Owner: CI/tools (PM 1577、追加指示 PM 1580)。
Base: `a15f483d`。`file:line` はすべてこの commit のもの。パスは `crates/` か `docs/` で始まらない限り
`crates/api/elidex-api-crypto/src/` からの相対。上流のパスは rsa の tag `v0.10.0` の tarball (`RSA-0.10.0/…`、
2026-12-06 に読んだ)、pkcs1 0.8.0 (crates.io の `.crate`、2026-12-06)、crypto-bigint 0.7.10 と aws-lc-sys 0.45.0
(local registry `~/.cargo/registry/src/*/`) のもの。plan delta 1 (PM 1607) の rsa 0.10.0 の `Cargo.toml` / `Cargo.toml.orig` /
`src/lib.rs` と crypto-bigint 0.7.11 の `Cargo.toml` / `src/` は local registry のもの (2026-12-06 に読んだ)。PM 1609 の rsa 0.10.0 の
`src/private_key.rs` / `src/public_key.rs` / `src/algorithms/rsa.rs`、rsa 0.9.10 の `src/key.rs`、elliptic-curve 0.14.3・primefield 0.14.0・
crypto-primes 0.7.2・rand_core 0.10.1 の `Cargo.toml`、der 0.8.2 の `src/asn1/integer/uint.rs` も local registry のもの (2026-12-06)。PM 1614 の crypto-bigint 0.7.11 の `src/bitlen.rs` /
`src/uint/boxed/encoding.rs` も local registry、RFC 8017 は rfc-editor.org の `rfc8017.txt` (どちらも 2026-12-06 に読んだ)。RFC 3447 は rfc-editor.org の `rfc3447.txt` (2026-12-11 に読んだ、PM 1696 (4))。
「実装の WIP」は worktree `rsa-0-10` の未 commit の実装 (2026-12-06 に読んだ) で、その行番号は base ではない。
**companion (PM 1696 (2))。** §5 Tests と §8 問いの答えは companion [`2026-12-rsa-0-10-migration-tests.md`](2026-12-rsa-0-10-migration-tests.md)
にある (本体を 1000 行の下に保つため。節の番号は変えない)。この memo で「tests §N」と書くのは companion の §N で、T-* (test) と
X* (mutation) の ID は companion の §5.2 / §5.3 で定める。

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

- **B1 (ii) — 解消 (PM 1589 = (a))**: crate の復元は使わず、すべての e と素数の個数 (素数は u_max まで、D10、delta 4) について n, e, d から全部の素因数を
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
  type で拒否するか (D1 の表)。CRT の有無は大きさの上限にも効く: CRT の無い JWK だけが n ≤ 8192 bit に限られる (D10 の「復元の上限」、delta 3)。素数の個数は 3 つの入口のどれでも u_max まで (delta 4)。CRT の成分の整合は pkcs8 と JWK で 1 つの述語 (delta 5)。
- **I4 停止**: 鍵生成は draw の予算で必ず停止する (D2。`#11-rsa-keygen-search-budget` を閉じる)。D10 の復元は各因子の試行が高々 T 回 (成功で止まるか、T 回の失敗で葉) で構造的に止まり、同じ adapter の予算 B_rec (= T·(2u_max − 1)) が backstop。復元の仕事の量を抑えるのは素数の個数の上限 u_max (delta 4。n の上限 8192 ではない)。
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
  multi-prime は crate が常に modulus 幅にする (R18)。bit 長の前検査 (delta 4) は素数の bit 長を見るが、有効な鍵は必ず通る必要条件なので、受け入れを秘密値で分けない
  (拒否されるのは crate の積の検査でも拒否される集合だけ。開くのは拒否の枝だけで、bit 長は符号化の長さとして既に観測される、I1×I8)。
- I1×I4: 鍵生成は blinding の対象ではない。予算の数え方は draw の回数で、秘密値に依らない。D10 の秘密値への算術は CT で、試行の回数は乱数の g と分割木の形だけで決まる (PM 1594。残る観測は D10)。
- I1×I5: `reconstruct_private` は保存された DER から毎回同じ方針で鍵を組み直す。保存形は変えない。
- I1×I6: `getrandom` を無効にすると、rng 引数なしの `sign` / `decrypt` は blinding しない (R11)。そのため source
  tripwire でそれらの呼び出しを禁止する (tests §5.3 T-trip)。
- I1×I7: ignore を外した後の CT の根拠は deny.toml ではなく D5 と tripwire に移る。
- I1×I8: 秘密の成分の格納幅は公開の n の長さだけで決まる — rsa が d と素数を n の幅に揃え (rsa-0.10.0 `src/private_key.rs:247-251, 293-299`)、
  D10 は d を P に揃えて他の値を n の精度 W で持つ (D10)。decode は各成分を有効な octet 数 (先頭の 0 を除いた長さ) のまま読む (D7、delta 2)。観測されるのは各成分の
  符号化の長さで、それは base でも既に parse の時間に出ている (base64 / JSON / der の parse と base の `decode_biguint` は各成分の長さに
  比例した。unwrapKey で d / p / q の間の長さの配分が秘密でも同じ)。したがって新しい観測ではない (review iii の MIN-1)。長さの上限 (D7) の
  判定に使うのも各成分の octet 数と公開の n の octet 数だけである (pkcs8 の CRT の field も L_p でなく L_n、delta 5)。秘密値の大きさで分岐しない。
- I2×I3: RNG の失敗は Generate Key step 4 / Sign step 3 の OperationError で、seam が返した error をそのまま返す (D3)。D10 の復元の失敗と予算切れは jwk step 10.3 (RSA-PSS は 9.3) の DataError、seam の失敗は seam の error (D10)。
- I2×I4: 予算は seam の adapter (`TryClosureRng`) が数え、尽きたら error を返して crate のループを `Error::Rng` で止める (D2)。
- I2×I5: 交点なし (保存は決定的な DER encode)。
- I2×I6: seam の adapter は rand_core 0.10 の `TryClosureRng` 1 つ (EC と RSA で共用)。予算は RSA の鍵生成だけが付ける。
- I2×I7: rsa の `getrandom` feature を有効にしない。`cargo tree -e features -i rsa` で確かめる (§6)。
- I2×I8: seam の失敗は error として返り、panic しない (latch も代替列も無い)。
- I3×I4: 生成の下限 1024 と上限 8192 の間の入力に対して、予算は M-b の最大の draw 回数より十分大きく取る (D2)。
  予算が尽きた時の OperationError は step 4 が許す失敗である。D10 の復元は止まるが (I4) 費用は n で増えるので、CRT の無い JWK は
  生成と同じ上限 8192 bit を超えれば NotSupported で、復元に入らない (D10 の「復元の上限」、delta 3)。費用は u でも増えるので、因子の数が
  u_max を超える時点で NotSupported で止める (delta 4。PM 1698 の 2 素数の測定に基づく n の上限だけでは仕事が抑えられない)。
- I3×I5: import した鍵の modulusLength は `n` の実際の bit 長 (`bit_width_vartime`) で求め、格納幅 (`bits_precision`) は使わない。DER の正の INTEGER には先頭に 0x00 が付くため。
- I3×I6: sha1 / sha2 0.11 の `oid` が、DigestInfo の prefix と PSS / MGF1 の型を、hash.rs と同じ crate で与える。
- I3×I7: 生成の下限 1024 未満を作らないことは、rsa の `hazmat` feature を無効にしていることに依る (`new_with_exp_unchecked` は `hazmat` の下、R5)。feature の構成は §6 の `cargo tree` で確かめる。
- I3×I8: n より長い成分は decode の長さの上限で DataError (n 自身は 16384 bit を超えれば NotSupported、e は 2^33 − 1 を超えれば
  NotSupported) になり、`BoxedUint` に届かない (D7 の「長さの上限」、PM 1614)。上限の内側で長さの違う成分は、crate が揃えるか (d、素数)、
  精度に依らない比較 (`crt_mismatch`、D10 の前検査) を通るので、DataError か受け入れのどちらかで、abort にならない (D7 の「精度」、F8)。
- I4×I5: 生成した鍵は half 幅で釣り合っている。保存した後の再構築は wide でも同じ値になる。
- I4×I6: 交点なし (crypto-primes は rsa 内部の依存)。
- I4×I7: 予算の値は crate の draw の仕方に依る。rsa の版が変われば T-budget-normal が回帰を検出する (D2)。
- I4×I8: 予算が尽きても error で返る。crate の `generate_prime_with_rng` の `expect` (bit 長 < 2) は下限 1024 で届かない。
- I5×I6: pkcs1 0.8 / pkcs8 0.11 / spki 0.8 の API で DER を組み立て直す。byte 単位で同一の round-trip を test で固定する。
- I5×I7: 交点なし。
- I5×I8: 保存形からの再構築も pkcs8 の import と同じ `private_key_from_pkcs8` (decode → `private_key_from_parts` → CRT の整合) を通る (D7、delta 5)。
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
| Web Cryptography API §20.9.4 Import Key | pkcs8 step 6 | 釣り合わない素数を受ける (wide)、**multi-prime を受ける**、d ≥ n → DataError、n > 16384 → NotSupported、**e > 2^33−1 → NotSupported** (spki / jwk と同じ検査、PM 1614)、**素数 > u_max → NotSupported** (otherPrimeInfos の個数、素数の decode の前)、n より長い d / 素数 → DataError (decode の長さの上限、PM 1614)、**Σ(bitlen(r_i) − 1) ≥ bits(n) → DataError** (bit 長の前検査、crate の積の前。delta 4)、**CRT の field (exponent1 / exponent2 / coefficient、OtherPrimeInfo の exponent / coefficient) が鍵から計算した値と違う → DataError** (JWK と同じ述語、crate と `private_crt` の後。delta 5、PM 1701) | `decode_rsa_pkcs8`、`rsa/components.rs` `exceeds_max_prime_count` / `check_prime_bit_lengths` / `crt_mismatch` (NEW)、`private_key_from_parts` / `private_key_from_pkcs8` (NEW)、`rsa.rs:293` `parse_pkcs8` | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | jwk step 10 (d あり、CRT あり) | pkcs8 step 6 と同じ枝 + CRT の整合 (pkcs8 と共有の述語 `crt_mismatch` に寄せる、delta 5) + **`oth` を受ける** (r / d / t の整合を検査)。2 + `oth` の個数 > u_max → NotSupported (CRT の分岐の最初)、bit 長の前検査 → DataError (delta 4)。n より長い dp / dq / qi / `oth` の d / t → DataError (decode の長さの上限、PM 1614) | `rsa.rs:409-443` | ✓ | yes |
| Web Cryptography API §20.9.4 Import Key | jwk step 10 (d あり、CRT なし) | **受ける** (D10 の復元。e を問わず、素数は u_max まで: 分割で因子の数が u_max を超えたら NotSupported、delta 4)。n > 8192 bit → NotSupported (VM-defined の復元の上限。公開鍵の検査の後、復元の前。CRT 付きと pkcs8 には無い。D10、delta 3)。d の範囲・k の検査・復元の失敗・予算切れ → step 10.3 の DataError、seam の失敗 → seam の error (OperationError)。一部だけの CRT → DataError (JWA §6.3.2、変更なし) | `rsa.rs:425-430, 452` `jwk_primes`、`rsa/recover.rs` `recover_prime_factors` (NEW) | ✓ | yes |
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
  守る。素数の個数は n ≤ 16384 bit と素数 ≥ 2 では抑えられない (draft の前提を delta 4 で撤回。事実は tests §8 の delta 4 の 1)。素数の個数は 3 つの入口で
  u_max まで、素数の集合は crate の積の前に bit 長の前検査を通す (D10 の「素数の個数の上限と bit 長の前検査」)。各素数の検査は crate の `validate` が行う。
- CRT の欠けた JWK の素数の復元 (D10): 各分割は最初の成功で止まり (期待値 2 試行以下)、葉ごとに T 回の失敗で止まる。
  費用は期待値で約 u·T + 2(u − 1) 試行 (1 試行は n の精度の modexp 約 2 回分) で、page が n と素数の個数を選べる。
  M-e の後に上限を置いた (PM 1698): CRT の無い JWK は n ≤ 8192 bit (2 素数で約 50 s、16384 bit の約 6 分を塞ぐ、D10 の「復元の上限」)。
  **それだけでは抑えられない (delta 4)**: 8192 bit でも u ≈ 20 で約 8 分、u ≈ 700 で約 5 時間 (M-e の 1 試行の時間からの外挿、測っていない)。因子の数を u_max で止め、試行は入力に依らず ≤ T·(2u_max − 1) = 960 (D10 の「素数の個数の上限と bit 長の前検査」)。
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
| pkcs8 の CRT の field と鍵の不整合 | **Yes** — pkcs8 step 6 (RFC3447 §3.2 / §A.1.2 の読み、D7 の「CRT の整合」) | DataError (JWK の dp / dq / qi / `oth` と同じ述語、delta 5) | 2 素数: 受ける → DataError (0.9 は field を読まなかった)。multi-prime は新設 |
| CRT の欠けた JWK の秘密鍵 | **Yes** — JWA §6.3.2 は全部の欠落を許す | **受ける** (D10 の復元、すべての e、素数 ≤ u_max、n ≤ 8192 bit)。一部だけの CRT は DataError (JWA §6.3.2) | DataError → 受ける |
| CRT の欠けた JWK の復元の n の上限 8192 | No — 仕様は沈黙。§6.1 が実装の上限を許す (D10) | **VM-defined** NotSupported (値は生成の上限と同じ定数。CRT 付きの JWK と pkcs8 には無い、D10 の「復元の上限」、PM 1698) | DataError → NotSupported (0.9 は CRT の欠けた JWK をすべて DataError にした) |
| import の素数の個数の上限 u_max (pkcs8・JWK `oth`・復元) | No — RFC3447 §3.2 は u ≥ 2 だけで上限は無い。§6.1 が実装の上限を許す | **VM-defined** NotSupported。計画値 8 (復元の試行の構造的な上限 T·(2u_max − 1) = 960 ≈ 291 s、M-f で測った [evidence])。crate の算術の前 (D10 の「素数の個数の上限と bit 長の前検査」、PM 1700) | 新設 (0.9 は multi-prime を DataError にした) |
| 素数の bit 長の和 Σ(bitlen(r_i) − 1) ≥ bits(n) | **Yes** — RFC3447 §3.2 (n は u 個の素数の積) で無効、pkcs8 step 6 / jwk step 10.3 | DataError。crate の積の前に置くこと (置き場所と順序) は **VM-defined** (同上) | 新設 (値の検査で拒否されたので class は DataError のまま) |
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
  許す。今の拒否の根拠は既存ブラウザの挙動だけで [history] (`rsa.rs:15-18, 341, 425-430, 452`、allowlist class T、
  `#11-core-browser-parity-deviations`)、根拠の順位 (1) が先に決める (PM 1586 Q-A)。
- 上限 (8192 / 16384) と e の上限: 上限が**要ること**は **[設計原則]** — VM thread で script が制御する大きさの素数探索や
  鍵の検証を走らせると DoS になる (Concurrency by ownership。VM thread は 1 つ)。原則は値を決めない。**値はまだ根拠の段を持たない**:
  出所は既存のブラウザと TLS library の定数の借用 [history] (`rsa.rs:56-58, 70-72`) で、axes.md 2d の class D の既知の残りであって段 (3) の証拠ではない。この PR は値を変えず、
  その出所の行 (allowlist class D の行 11 / 16 / 18 / 20 / 21 / 22。行番号は base `a15f483d` のもの) を byte 単位で残す (D9)。値を elidex の測定した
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
- **値 (delta 3、測定 M-b、`7ecccfa3`)**: D_max は ml 1024 / 2048 / 4096 / 8192 で 106 / 304 / 52 / 108 (最悪はどの ml でも e = 3·5·…·29)。
  draw 回数は ml で増えないので定数 1 つ: 4 × 304 = 1216 を 2 の冪に切り上げて **2048** (`RSA_GENERATE_DRAW_BUDGET`、係数 4 は VM-defined)。
  正当な生成が予算を超える確率の推定は exp(−2048/47.5) ≈ 2·10^−19 (e = 3·5·…·29 の 80 回 (seed 32 × 2 + 8 × 2) を合わせた標本の平均 47.5・
  最大 304 に幾何分布の裾を当てた外挿で、観測ではない。他の e の平均は 2〜9 で、超える確率はさらに小さい)。PR 本文にこの行を書く。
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
  import は draw しない。OAEP は aws-lc-rs (D5)。tests §5.3 T-trip が他の draw する呼び出し (`decrypt_blinded` 等) を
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
  経路になる (R11)。そのため source tripwire で呼び出しそのものを禁止する (tests §5.3 T-trip)。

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
- **実装済み (delta 3)**: crypto-bigint と rand_core 0.10 の直接の依存は `45288a13` で入った。(a) / (b) の結果 (`cargo tree -i crypto-bigint` と
  `cargo tree -i rand_core@0.10 --depth 1` が elidex-api-crypto を直接の dependent に出す、lock の crypto-bigint 1 / rand_core 2 / sha2 2、
  `cargo deny check` 通過) は driver の測定 (rustc 1.99.1) で、PR 本文に書く。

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
  `to_pkcs1_der` は multi-prime を拒否する、R19)。d_i = d mod (r_i − 1)、t_i = (r_1 ⋯ r_{i−1})^−1 mod r_i。t_i は RFC3447 §3.2 の定め
  (R_i * t_i == 1 (mod r_i)、t_i < r_i) そのもの。d_i は §3.2 の「e * d_i == 1 (mod (r_i - 1))」を満たす値の 1 つで、§3.2 は d_i を
  一意に定めない (§3.2 の上ではこの式は elidex の選択。PM 1696 (4) で訂正。RSAPrivateKey の field としては §A.1.2 がこの式を定める、「CRT の整合」)。import の時に保存形を作る経路と export の経路はこの 1 本を通る (I5)。JWK の `oth` も同じ値を出す。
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
       material → NotSupported」)。上限が要ることは段 2、値の出所は D1 の上限の bullet (段を持たない)。`check_modulus_bits` は octet 列の bit 長を受ける形に
       して decode の中から呼び、decode の後の呼び出し (base `rsa.rs:283, 296, 400`、実装の WIP `rsa.rs:258, 378`) は削除する (One issue,
       one way: n の上限の検査は 1 か所)。
    2. e: 下の「e の検査」(上限を超えれば NotSupported)。
    3. それ以外の成分 (d、素数 p / q / `oth` の r、dp / dq / qi、`oth` の d / t、pkcs8 の CRT の field (delta 5)): 有効な octet 数が L_n を超えれば **DataError** — jwk の d の
       分岐の step 10.3 (§21.4.4 は step 9.3)、pkcs8 step 6 (D1 の d ≥ n の行、D10 の「error の写し方」と同じ写し方)。
    素数の個数の上限と bit 長の前検査の位置と pkcs8 の `DecodeError` の variant は D10 の「素数の個数の上限と bit 長の前検査」(delta 4)。
  - 根拠: WebCrypto は成分の長さに上限を置かない — Import Key の steps に長さの枝は無い (§1 の表) **[仕様は沈黙]**。そこで段 2 で決まる:
    (a) **Security by structure** — page の内容で abort しないこと・page が渡したのと別の値を黙って受けないこと (I8) を、上流の型の溢れの
    条件 (版で変わり得る) に依らず decode の入口で構造的に保証する。(b) **One issue, one way** — 長さの検査を decode 1 か所に置き、成分ごと・
    経路ごとに散らさない。n の上限の検査も同じ場所に寄せる。(c) **Ideal over pragmatic** — 2^29 octet を「現実には来ない」として放置せず、
    範囲の外の値を値の検査より前に拒否する。n より長い成分が鍵の範囲の外だという読みは RFC 3447 §3.2 (RSA private key) による — WebCrypto の
    Import Key が規範として引くのは [RFC3447] である (spki step 6・pkcs8 step 6・jwk step 10.3 の「valid … according to [RFC3447]」、webref body
    webcrypto-2 `#rsassa-pkcs1-operations-import-key` で 2026-12-11 に確かめた)。RFC 3447 §3.2 の本文 (PM 1696 (4)。行の折り返しは
    空白 1 つにし、式の行は「…」で略した):
    # source: https://www.rfc-editor.org/rfc/rfc3447.txt §3.2, fetched 2026-12-11, sha256 817490b4ad83445b5fe708bf70cec2897e119eb6c0f616bdc6a75961a35b61fe
    「In a valid RSA private key with the first representation, the RSA modulus n is the same as in the corresponding RSA public key and is
    the product of u distinct odd primes r_i, i = 1, 2, ..., u, where u >= 2.」、「The RSA private exponent d is a positive integer less than n
    satisfying …」、「In a valid RSA private key with the second representation, the two factors p and q are the first two prime factors of the
    RSA modulus n (i.e., r_1 and r_2), the CRT exponents dP and dQ are positive integers less than p and q respectively satisfying … and the
    CRT coefficient qInv is a positive integer less than p satisfying …」、「The factors r_i are the additional prime factors of the RSA modulus
    n.」、「Each CRT exponent d_i (i = 3, ..., u) satisfies e * d_i == 1 (mod (r_i - 1)).」、「Each CRT coefficient t_i (i = 3, ..., u) is a
    positive integer less than r_i satisfying …」。後継の RFC 8017 §3.2 (rfc-editor.org の rfc8017.txt、sha256 1e72dc473d18df3fc5598cdc12795a9f18f36f1aef15abc23a55eb0d58151d11、2026-12-11 に
    語の単位で突き合わせた) は同じ文言で、違いは句読点と引用の key だけ: 見出し (`3.2.  RSA Private Key`)、「(i.e., r_1 and r_2);」、
    「p and q, respectively,」、Notes の「Notes:」、Note 1 の [22] / [37] → [GARNER] / [HANDBOOK]、Note 2 の [40] → [FASTDEC] と
    「Chinese Remainder Theorem」→「CRT」。この段落の主張と引用の照合 (2026-12-11): 素数は n の約数 (n は u 個の素数の積、u ≥ 2) なので ≤ n、
    d < n、dP < p、dQ < q、qInv < p、t_i < r_i なので、d_i 以外の値は n 以下の値より小さい — 引用どおり。有効な octet 数が L_n を
    超える値は ≥ 256^{L_n} > n なので、どれも有効な鍵の成分になれない。`oth` の d (d_i) だけは §3.2 が
    上限を書かず (成分の一覧の「a positive integer」と上の合同式だけ。引用で確かめた) が、elidex は d_i を組み立てた鍵の d mod (r_i − 1) (< r_i ≤ n) と数値で比べる
    (`validate_jwk_crt`) ので、L_n を超える d_i はもともと受けられない値で、上限は受け入れを変えない (pkcs8 の CRT の field も同じ上限で decode して同じ比較を通す、
    delta 5)。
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
    受け入れる値 (≤ 2^33 − 1) は base と同じで、どの経路の観測も変わらない。値の境界 (両方の呼び出しで 2^33 − 1 を受け 2^33 を拒否する) は tests §5.2
    T-e-cap-shared が固定し、両方が同じ述語を通ること (`MAX_PUB_EXPONENT` を引くのは `exceeds_max_pub_exponent` の中だけ) は tests §5.2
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
    作る。(b) CRT の整合の比較 (delta 5 の後は `crt_mismatch` の中の比較。delta 5 の前は `validate_jwk_crt` の `supplied == *expected`、実装の WIP `rsa.rs:467`) の `PartialEq` は `UintRef` の `ct_eq` で精度に依らない
    (`src/uint/boxed/cmp.rs:25-29`、`src/uint/ref_type/ct.rs:16-31`)。(c) `crt_values` / `encode_rsa_pkcs8` / export が触るのは crate が揃えた後の
    値。(d) crate の中: `check_public` の `e >= n` と e の範囲の比較 (`src/public_key.rs:242-248, 258`) は `PartialOrd` (精度に依らない、
    `cmp.rs:37-41`。crate 自身が e を `BoxedUint::from(u64)` と比べている)、公開鍵の操作は指数の bit 数に `e.bit_width()` を渡す
    (`src/algorithms/rsa.rs:36`) ので e の精度は効かない。(e) n: `decode_uint` が先頭の 0 を除いた slice を読む (delta 2) ので、n の精度は
    n の bit 長を limb に切り上げた幅と常に等しい。JWK が最小の Base64urlUInt だけを通し (`decode_member`)、DER で der が非 canonical な
    INTEGER を拒否する (tests §5.2 T-normalize の PM 1609 の段落) ことは第 2 の線である。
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
- JWK の一部だけの CRT は DataError (JWA §6.3.2)。
- **CRT の整合 (JWK と pkcs8 で 1 つの述語、PM 1701 = 案 A、delta 5)** **[受け入れ: 仕様 (pkcs8 step 6 と RFC 3447 §3.2 / §A.1.2、jwk step 10.3)。JWK の `oth` の d の拒否: 設計原則 (One issue, one way) と既存の code (`rsa/jwk.rs:96-102` @ `8f32d0b6`) — §A.1.2 が定義するのは pkcs8 の RSAPrivateKey だけで、JWK の member の根拠にならない。述語を 1 つにすること・置き場所: 設計原則 (One issue, one way、Security by structure)]**。契機: `/elidex-review` Axis 4 (`8f32d0b6`) — pkcs8 の decode (`rsa/components.rs:263-265` @ `8f32d0b6`、`rsa.rs:274` @ `8f32d0b6`) は DER の CRT の field (exponent1 / exponent2 / coefficient、OtherPrimeInfo の exponent / coefficient) を読まずに計算し直すので、合わない field の鍵を黙って受け (保存形と export は計算し直した値)、JWK は同じ不整合を DataError にする (`rsa/jwk.rs:96-102, 172-175` @ `8f32d0b6`、test `jwk_inconsistent_crt_member_is_data_error`)。base (rsa 0.9 の `from_pkcs8_der`、rsa-0.9.10 `src/encoding.rs:25-45`) も 2 素数の field を読まなかった (multi-prime の pkcs8 はこの PR で新しい)。退けた案 B (slot にして後に回す): 同じ鍵の素材の不整合を format で別に扱う状態が残る。
  - 述語は 1 つ: `crt_mismatch(supplied: &CrtValues, computed: &CrtValues) -> Option<&'static str>` (NEW、`rsa/components.rs`)。dp / dq / qi と各追加素数の d_i / t_i を数値で比べ (精度に依らない、上の「精度」の (b))、最初に合わない field の名前を返す。`computed` は `private_crt` (`rsa.rs:302` @ `8f32d0b6`) が 1 回計算して encode と共有する値。`validate_jwk_crt` は member を decode して `CrtValues` を組みこの述語を呼ぶ (比較の式を 2 つ持たない)。r_i は鍵の構築に使った素数そのものなので比べない。
  - pkcs8: `decode_rsa_pkcs8` が CRT の field を `PrivateParts` (supplied の `CrtValues` を足す) に、d・素数と同じ `decode_uint` と上限 **L_n** (`component_octets(n)`) で読む。JWK が dp / dq / qi / `oth` の d / t を今 `component_octets(n)` で読む (`validate_jwk_crt` の `max_octets`) のと同じで、上の「長さの上限」の 3 のとおり。L_p にしないのは、上限の判定に公開の n の octet 数だけを使う I1×I8 を保つため (素数の長さで上限を変えると秘密値の長さで分岐する)。上限は受け入れを変えない (L_n 以下で範囲の外の値は比較で落ちる)。
  - 置き場所と順序: n → e → 個数 → 成分の長さ ≤ L_n (d・素数・**CRT の field**) → 前検査 → crate → `private_crt` → **整合** (pkcs8 step 6 の DataError、message は field を名指す)。個数の上限の後なので u_max を超える鍵の field は読まない。整合は比べる値を組み立てた鍵から計算するので crate の後にしか置けない。JWK は member の decode が crate の後 (`validate_jwk_crt` の中) だが、長さに落ちた時の class はどちらも DataError で、違うのは message だけである。
  - `reconstruct_private` も同じ 1 本: import と組み直しを `private_key_from_pkcs8(der) -> (PrivateKey, CrtValues)` (NEW、`rsa.rs`) 1 つにし、`parse_pkcs8` と `reconstruct_private` がこれを呼ぶ。`reconstruct_private` も `(PrivateKey, CrtValues)` を返し (組み直しの失敗は他の decode の失敗と同じ `key_inaccessible`)、`export_jwk` は返った `CrtValues` を使って `crt_values` を 2 度呼ばず、署名 (`rsa/signing.rs:82` @ `8f32d0b6`) は捨てる。`decode_rsa_pkcs8` の呼び出し元は `private_key_from_pkcs8` だけ (tests §5.2 T-pkcs8-crt (h))。保存形は `encode_rsa_pkcs8` が同じ `crt_values` から書くので必ず通る。費用: rsa 0.10 の `precompute` が計算するのは dp / dq / qinv だけなので、u = 2 では同じ種類の計算をもう 1 度し、u > 2 では `crt_values` が追加の素数ごとの d_i と t_i (u − 2 回の逆元と接頭辞の積) を足す。この追加の仕事は署名のたびに払い、u ≤ u_max で抑えられる。modexp は無い (測っていない。sign の回帰は M-d の記録で見る)。skip の flag は decode を 2 通りにする (One issue, one way) ので置かない。
  - 仕様 **[spec]**: pkcs8 step 6 (webref body `webcrypto-2 rsassa-pkcs1-operations-import-key`):
    # source: rendered ReSpec page as served (2026-10-22)
    「If an error occurred while parsing, or if rsaPrivateKey is not a valid RSA private key according to [RFC3447], then throw a DataError.」。RFC 3447 (行の折り返しは空白 1 つ):
    # source: https://www.rfc-editor.org/rfc/rfc3447.txt §3.2 / §A.1.2, fetched 2026-12-11, sha256 817490b4ad83445b5fe708bf70cec2897e119eb6c0f616bdc6a75961a35b61fe
    §3.2「For the purposes of this document, an RSA private key may have either of two representations.」、「e * dP == 1 (mod (p-1))」「e * dQ == 1 (mod (q-1))」「q * qInv == 1 (mod p).」「e * d_i == 1 (mod (r_i - 1)).」「R_i * t_i == 1 (mod r_i)」(dP / dQ / qInv / t_i の上限は上の「長さの上限」の引用)、「A recommended syntax for interchanging RSA private keys between implementations, which includes components from both representations, is given in Appendix A.1.2」。§A.1.2「exponent1 is d mod (p - 1).」「exponent2 is d mod (q - 1).」「coefficient is the CRT coefficient q^(-1) mod p.」「exponent is d_i = d mod (r_i - 1).」「coefficient is the CRT coefficient t_i = (r_1 * r_2 * ... * r_(i- 1))^(-1) mod r_i.」。dP / dQ / qInv / t_i は §3.2 の上限と合同式で一意で、§A.1.2 の値と等しい。d_i は §3.2 では一意でなく、§A.1.2 の定義と比べる。
  - 読みの残り: 2 つの表現の「either」の下で、(n, d) は有効で第 2 の表現の成分が合わない RSAPrivateKey を「有効でない」と読むかは本文から一意には決まらない。JWK は既に DataError にしており、同じ素材を format で別に扱わない One issue, one way が pkcs8 も同じ側に決める (PM 1701)。逆向きに、JWK の `oth` の d (d_i) を §A.1.2 の値と比べる根拠も仕様の段ではない: §A.1.2 は pkcs8 の RSAPrivateKey だけを定義し、JWK 側は One issue, one way と既存の code (`rsa/jwk.rs:96-102` @ `8f32d0b6`) による。RFC 7518 §6.3.2.7.2 は webref の対象外で読んでいないので根拠にしない (未確認)。2 素数の既存の挙動 (base は受けた) も同じ述語で直る (D1 の表)。
  - test: tests §5.2 T-pkcs8-crt、tests §5.3 X49–X53。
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
  `tests/rsa/keygen.rs:96`。この項の allowlist の行番号と `rsa.rs` の行は base `a15f483d` のもので、削除の後は詰まる) は **byte 単位で変えない** (D1 の値の出所の行。row の書き換えは re-key の道具が無いので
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
  1 本 (PM 1607。実装の形を正とする)。予算 B_rec は定数 (`RECOVERY_DRAW_BUDGET`、下の「RNG と予算」)、予算付きの
  `TryClosureRng` も中で作る。予算を引数に取る内側の関数 `recover_with_budget` は `rsa/recover.rs` の private。返す error は
  `AlgorithmError` だけで、専用の error 型は作らない: 鍵の性質による失敗は jwk step 10.3 の DataError をそのまま返し、seam の
  失敗は seam の error (OperationError) を変えずに返す (下の「error の写し方」)。e の値を問わず、素数の個数は u_max まで (delta 4)。`jwk_primes` は CRT の全部が欠けた時にここを呼び、得た素数を `private_key_from_parts` (D7) に渡す。
  呼ぶのは公開鍵の検査の後。保存形 (I5) は復元した素数を持つ PKCS#8 なので、`reconstruct_private` は復元しない。
- **入口は 1 つ** (PM 1602 の追加 (b)): page の値が D10 に届く経路は、秘密鍵の JWK の分岐の `jwk_primes` だけである。順序は
  decode の長さの上限 (`check_modulus_bits` → `check_public_exponent` → d の長さ ≤ L_n、D7、PM 1614) → `public_key_from_parts` → 復元の上限 (n > 8192 bit → NotSupported、下の「復元の上限」、delta 3) → 手順 1 の 1 ≤ d < n の前検査 → 手順 2 以降 (因子の数の上限は手順 4 の分割の中、delta 4)。他の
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
     m は葉にする** (下の「葉の判定」)。**因子の数の上限 (delta 4)**: 成功の直後、`div_rem` と列に戻す前に、分割の後の因子の数
     (葉の数 + 列の数 + 2) が u_max を超えるなら NotSupported で止める (下の「素数の個数の上限と bit 長の前検査」)。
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
  その誤りの解析が増える。M-e の後に見直す選択肢として tests §8 に残す (PM 1601)。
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
- RNG と予算 (条件 (2)): `recover_prime_factors` の中で `TryClosureRng::with_draw_budget(fill_random, B_rec)` を作る (D2 と同じ adapter)。1 試行 1 draw。各因子の試行は高々 T 回 (成功で止まるか、T 回の失敗で葉)。因子の数の上限 (手順 4) の下で
  節の数は入力に依らず ≤ 2u_max − 1 (u ≤ u_max の有効な鍵は 2u − 1 個。それ以外は u_max 回目の成功で止まり、それまでの葉は ≤ u_max − 1) なので、
  draw の数は構造的に ≤ T·(2u_max − 1)。**B_rec = T·(2u_max − 1) = 960** (定数 `RECOVERY_DRAW_BUDGET` (NEW)。delta 4 の focused review round 2 で
  n の式 T·(2·bits(n) − 1) から改めた: 節の数を縛るのは u_max で、n ではない)。有効な鍵が B_rec を超える確率は 0。有効な鍵が DataError になる確率は葉の誤判定の ≤ (u − 1)·2^−64。`recovery_draw_budget(n_bits)` は削除し、定数に置き換える (`recover.rs` の `recover_prime_factors` の budget 2 か所と test の assert、`tests/rsa/measure.rs` の M-e の budget、`recover.rs` の module doc)。B_rec の超過は実装の誤りでしか起きない backstop で、超えたら DataError (下。上限の検査が loop の後に置かれる誤りでも draw は 960 で止まり、error type で見える、tests X47)。
- error の写し方 (条件 (2)):
  - 因子の数が u_max を超えた (手順 4) → **NotSupportedError** (VM-defined、delta 4。DataError ではない: 鍵の無効ではなく capability の境界)。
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
  page が n と u を選べるので、16384 bit では VM thread を長く占有し得る。上限 (VM-defined の拒否) が要るかは M-e の後で
  決めることにしていた。M-e の後に PM 1698 で n の上限が決まり (次の項)、PM 1700 で u の上限を足した (その次の項)。
- **復元の上限 (PM 1698、delta 3)** **[上限を置いてよいこと: 仕様 (§6.1)。上限が要ること: 設計原則 (Concurrency by ownership、D1 の上限と同じ)。
  値と error type: VM-defined。値の根拠: 測定 (M-e)]**: CRT の member を 1 つも持たない JWK (d だけ) で、n の bit 長 (`modulus_bits` =
  `bit_width_vartime`、modulusLength と同じ量、I3×I5) が 8192 を超えれば **NotSupportedError**。CRT 付きの JWK と pkcs8 には上限を置かない
  (素数を持つので復元しない。16384 bit までは import の上限 (D1) だけ)。
  - 置き場所: `jwk_primes` の CRT が全部欠けた分岐で、`public_key_from_parts` の後、`recover_prime_factors` を呼ぶ前 (上の「入口は 1 つ」の順序)。
    d だけの経路に固有の検査のうち最初で、復元の仕事 (B_rec と adapter を作ること、手順 1 の前検査、seam の draw) はどれも走らない。
    公開鍵の検査より後に置くのは、decode の上限と公開鍵の検査は CRT の有無に依らず秘密鍵の JWK の全部の分岐で同じに走り (同じ公開部分の
    鍵は CRT の有無に依らず同じ error になる)、上限は d だけの分岐の性質だからである。`public_key_from_parts` は 16384 bit 以下の n を
    拒否しないので、この順序で上限が DataError に隠れることは無い (D10 の「検査の順序」の問題は起きない)。`recover_prime_factors` が
    返す error (DataError と seam の error) は変わらない。
  - 値: 生成の上限と**同じ定数** `MAX_RSA_GENERATE_MODULUS_BITS` (= 8192、`rsa.rs:83`) を使い、新しい定数も literal も置かない
    **[設計原則: One issue, one way]** — どちらも VM thread で script が大きさを選ぶ素数の探索の費用を抑える上限である。定数の名前は
    変えない (D9 の allowlist の行と対応する source の行を base と byte 単位で保つ、§10 (vi))。定数の doc に、復元の上限でもあることを
    1 行足す。同じ値の別の写しは値の test では区別できない (X38 と同じ形) ので、review で見る。
  - 仕様の根拠 **[spec]**: Import Key の jwk の d の分岐に大きさの枝は無い (仕様は沈黙)。§6.1 Security considerations for implementers
    (webref body `webcrypto-2 security-implementers`、`# source: rendered ReSpec page as served (2026-10-22)`) は実装の上限を許す:
    「Implementations should take steps to mitigate these risks, such as limiting the amount of operations an implementation performs
    concurrently, requiring user consent for operations that may be known to be disruptive for the executing environment, or defining
    device-specific limits on attributes such as key sizes or iteration counts.」。値 8192 と NotSupportedError は仕様のものではなく
    **VM-defined** (error type は import の上限 16384 の NotSupported (D1) に揃えた)。
  - 測定の根拠 **[evidence: M-e]**: 2 素数・e = 65537 の復元の中央値 / 最大は 2048 bit で 0.76 / 0.77 s、4096 bit で 5.8 / 7.4 s、
    8192 bit で 47.7 / 50.4 s、16384 bit で 374 / 382 s。3・4 素数は 2048 bit で 1.1〜2.0 s、4096 bit で 9〜14.5 s (§6 の結果)。上限は
    16384 bit の約 6 分 (VM thread の占有) を塞ぎ、8192 bit の約 50 s は生成の 8192 bit の最悪 (M-b、e = 3·5·…·29 で 477 s) の内側に入る。
    **PM 1700 (2) による訂正 (delta 4)**: この根拠は 2 素数の測定で、u を page が選べることを見ていない。8192 bit の上限は残るが、仕事の量を
    抑えるのは素数の個数の上限 (次の項) である。
  - 0.9 からの変化: base は CRT の欠けた JWK をすべて DataError にした。8192 bit 以下は受けるに、超えるものは NotSupported に変わる (D1 の表)。
  - test: tests §5.2 T-recover-cap、tests §5.3 X39–X41。
- **素数の個数の上限と bit 長の前検査 (PM 1700 = 案 A、delta 4)** **[上限を置いてよいこと: 仕様 (§6.1)。上限が要ること: 設計原則
  (Concurrency by ownership、One issue, one way)。値と error type: VM-defined。値: evidence (M-e からの外挿、M-f で測る)。前検査: 仕様 (RFC 3447 §3.2)]**。
  契機: `/code-review` max (`7e5b001f`) が §3.1 の前提の偽を見つけた (§3.1)。D10 の費用は期待値で約 64u + 2(u − 1) 試行で u は page が選ぶので、
  PM 1698 の n の上限 (2 素数の M-e で正当化) は仕事を抑えない。PM 1700 が退けた案 B (復元だけに上限): pkcs8 / `oth` の crate の積は上限の外に残る。
  - 上限 **u_max** を 1 つ (`MAX_RSA_PRIME_COUNT` (NEW)、判定は共有の述語 `exceeds_max_prime_count` (NEW、`rsa/components.rs`) の 1 つ。
    `exceeds_max_pub_exponent` と同じ形) にし、3 つの入口のどれでも crate の算術の前に検査して **NotSupportedError** (VM-defined):
    (a) pkcs8: `decode_rsa_pkcs8` で 2 + otherPrimeInfos の個数を、`decode_public_pair` (n と e の上限) の後・d と素数の `decode_uint` の前に。
    pkcs8 の個数と前検査は `DecodeError` の新しい variant `TooManyPrimes` (→ NotSupported、message 例「RSA private key has more primes than supported」) と
    `PrimesTooLong` (→ DataError、前検査の message) で返す — `Malformed` は crate の失敗と同じ message に写る (`rsa.rs:278-279`) ので区別できない。
    `decode_rsa_pkcs8` は `reconstruct_private` (`rsa.rs:597`) と共有なので保存形の組み直しでも 2 つの検査が走る (保存形は検査を通った鍵で必ず通る。害は無い)。
    (b) JWK: `jwk_primes` の CRT の分岐の最初で 2 + `oth` の個数を (CRT の全部の有無の検査、`oth` が空の検査、素数の decode の前)。
    (c) 復元: 手順 4 の成功の直後、`div_rem` と列に戻す前に、葉の数 + 列の数 + 2 > u_max なら止める。各因子は素数を 1 つ以上持つので
    因子の数 ≤ u で、u ≤ u_max の有効な鍵は止まらない。u > u_max の鍵は u_max − 1 回の成功の後の分割で止まり、試行は ≤ T·(2u_max − 1) = 960。B_rec は同じ値の backstop (上の「RNG と予算」)。
  - 前検査: 素数 r_1 … r_u について **Σ max(bitlen(r_i) − 1, 0) ≥ bits(n) なら DataError** (O(入力)、積の前。`check_prime_bit_lengths` (NEW、
    `rsa/components.rs`) の 1 本を pkcs8 と JWK が呼ぶ)。bit 長は n の上限 (D7 の 1) と同じ式で有効な octet 列から求める。理由: r_i ≥ 2^(bitlen−1)
    なので積 ≥ 2^Σ で、Σ ≥ bits(n) なら積 > n。有効な鍵は必ず通る (必要条件)。通った集合では fold の幅 (精度の和) が bits(n) + 64u 未満に収まる。復元は積 = n を構成で保つので前検査は無い。RFC 3447 §3.2 の本文:
    # source: https://www.rfc-editor.org/rfc/rfc3447.txt §3.2, fetched 2026-12-11, sha256 817490b4ad83445b5fe708bf70cec2897e119eb6c0f616bdc6a75961a35b61fe
    「In a valid RSA private key with the first representation, the RSA modulus n is the same as in the corresponding RSA public key and is
    the product of u distinct odd primes r_i, i = 1, 2, ..., u, where u >= 2.」(行の折り返しは空白 1 つ)。Σ ≥ bits(n) の集合は積が n を超えて n の
    素因数になり得ないので、この定めで無効で、jwk step 10.3 / pkcs8 step 6 の DataError **[仕様]**。積の前に置くことは VM-defined の置き場所。
  - **順序**: pkcs8 = n の上限 → e の上限 → **個数** → 成分の長さ ≤ L_n → **前検査** → crate (fold と `validate`) → `private_crt` → CRT の整合 (delta 5)。JWK (CRT 付き) = n → e →
    d の長さ → `public_key_from_parts` → **個数** → CRT の全部の有無 → 素数の長さ → **前検査** → crate → `private_crt` → CRT の整合。JWK (CRT なし) = … → `public_key_from_parts`
    → 復元の n の上限 → 手順 1〜4 (個数は手順 4)。理由: (i) 素数の集合の検査の中では capability の境界 (NotSupported) を validity (DataError)
    より前に置き、VM-defined の拒否が DataError に隠れないようにする (D10 の「検査の順序」と同じ理由)。(ii) 安い順: 個数は O(1)、前検査は bit 長
    だけ、積は最後。(iii) 前検査は長さの上限の後なので各 bit 長 ≤ 8·L_n で和が溢れない。JWK で公開部分の検査が個数より前なのは「復元の上限」
    と同じ理由 (同じ公開部分は CRT の有無に依らず同じ error)。pkcs8 の公開部分は crate が検査するので個数より後になる (経路の差は D7 の decode の形による)。
  - 根拠 **[spec]**: §6.1 (`security-implementers`) が実装の上限を許す (引用は上の「復元の上限」の仕様の根拠、2026-12-11 に引き直した)。値 8 と NotSupportedError は仕様のものではなく **VM-defined**。
  - 値 **[evidence: M-f の測定 (head `2c08e716` + harness)。M-e からの外挿は 375 s だった]**: 計画値 **u_max = 8**。復元の試行は (c) により入力に依らず ≤ T·(2u_max − 1) = 64·15 = 960。1 試行の費用は
    n の精度だけで決まり入力 (u・素数・d) に依らない (`recover.rs` の `pow_bounded_exp` と P 回の平方) ので、上限 = 960 × 1 試行の時間。M-e の 8192 bit・2 素数の最大 50.4 s を期待試行数 130 で割ると 1 試行 ≈ 0.39 s で、960 試行 ≈ 375 s ≤ M-b の生成の最悪 477 s (確率の議論なしに構造で、余裕 ≈ 100 s)。
    delta 4 の計画値 16 は有効な鍵の期待値 (64·16 + 2·15 試行 ≈ 410 s) だけを見ていた: d だけの入力は 1 ≤ d < n・k が偶数・n ≤ 8192 を通せば分割に入り (`validate` は後)、page は各分割の成功の確率を低くできるので、上限は T·(2·16 − 1) = 1984 試行 ≈ 770 s だった (focused review round 2 の IMP-1)。
    8 で失うものは無い: 使われている multi-prime の鍵は素数 4 個以下である (値の理由で、仕様の主張ではない)。pkcs8 と JWK `oth` も同じ u_max (One issue, one way)。
    **M-f (1) で測った [evidence]**: 8192 bit・u = 8 の d だけの JWK の import 1 回は wall 159.36 s・draw 526 (= 試行) で、t_trial = 0.3030 s、上限 960·t_trial = 290.8 s ≤ 477 s (余裕 186 s)。u_max = 8 を確定する (暫定の印は外した)。外挿 (0.39 s / 試行) は実測より約 30% 高かった。test: tests §5.2 T-prime-cap / T-prime-bitlen / T-prime-order、tests §5.3 X42–X48。

## §5. Tests

移した (PM 1696 (2)、1000 行の規則): 本文は companion [`2026-12-rsa-0-10-migration-tests.md`](2026-12-rsa-0-10-migration-tests.md) の §5 (§5.1 / §5.2 / §5.3)。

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
- M-a: tests §5.2 の T-floor-gen (1024、最悪の指数 2 つ) を debug / release で時間を計る。
- M-b: ml ∈ {1024, 2048} × e ∈ {3, 65537, 2^33−1, 3·5·7·…·29} を seed 32 個ずつ、ml ∈ {4096, 8192} を同じ e で seed 8 個
  ずつ release で回し、wall time と **draw 回数** の最大と中央値を記録する。D2 の予算 B(ml) はこの draw 回数から決める。
- M-c: RNG を失敗させた生成が最初の draw で終わること (draw 回数 = 1)。
- M-d: sign のレイテンシで、2048 / 4096 bit について half 幅 (crate の既定) と wide を比べる (release、32 回の中央値。
  D7 の記録用で、判定には使わない)。
- M-e (PM 1594 の条件 (3)): D10 の復元の時間 (release、T = 64) を、2 素数 **2048 / 4096 / 16384 bit** (と 8192 bit、3・4 素数
  2048 / 4096 bit) で計り、中央値と最大を PR 本文に書く。上限 (VM-defined の拒否) が要るかは M-e の後で決め、要るなら PM に
  上げる (tests §8)。→ PM 1698 で上限を置いた (D10 の「復元の上限」)。
- **M-f (PM 1700 (1)、delta 4。focused review round 2 で改めた。最終 head で release)**: (1) **上限の判定**: 8192 bit の 1 試行の時間 t_trial を測り、
  上限 T·(2u_max − 1)·t_trial = 960·t_trial ≤ 477 s (M-b の生成の最悪) を確かめて D10 の「素数の個数の上限と bit 長の前検査」の値を [evidence] として
  記録する (超えたら u_max を下げて PM に上げる)。1 試行の費用は入力に依らない (D10 の「値」) ので、有効な 8192 bit・u = u_max の d だけの JWK の復元の
  wall time を、数える seam で数えた draw の数 (= 試行の数) で割る。入力は `src/tests/rsa/gen_fixtures.py` に固定の seed で足す (stdlib の Miller–Rabin、1024 bit の相異なる素数 8 個で gcd(e, r_i − 1) = 1、e = 65537、積がちょうど 8192 bit を assert、d = e⁻¹ mod λ(n)、n・e・d だけを渡す)。(2) **sanity check
  だけ**: 16384 bit の pkcs8 (version multi、2048 bit の素数 u_max 個) の RSASSA の import の wall time。fold・素数ごとの `validate`・precompute だけで素数の探索は無いのでミリ秒の桁で、u_max を縛らない (u_max は (1) だけで決まる)。

結果 (delta 3。driver の測定、rustc 1.99.1、head `cad57906` + harness `14a0746c` (`src/tests/rsa/measure.rs` の `#[ignore]` の test)、release・
test thread 1 本。他の process が同時に走ったので時間は目安。PR 本文にも書く):
- M-a (ml 1024、seed 7): e = 2^33 − 1 は debug 117.8 ms / release 8.1 ms (2 draw)、e = 3·5·…·29 は debug 922.5 ms / release 61.9 ms (42 draw)。
- M-b: draw 回数の最大は ml 1024 / 2048 / 4096 / 8192 で 106 / 304 / 52 / 108 (どれも e = 3·5·…·29)。e = 65537 は常に 2、e = 3 は最大 40、
  e = 2^33 − 1 は最大 8。wall の最大は 8192 bit・e = 3·5·…·29 の 477 s。adapter の draw の数 = seam の呼び出しの数 (確かめた)。予算は D2 の「値」。
- M-c: RNG を失敗させた生成は RSASSA (1024 / 2048 / 8192)・RSA-PSS (2048)・RSA-OAEP (2048 / 8192) のどれも seam の呼び出し 1 回で、
  error は seam の error と等しい。
- M-f (rustc 1.99.1、head `2c08e716` + harness の `measure_prime_cap_time`、release・test thread 1 本、load average 12.8 → 10.7 で他の process が走っていた (目安)): (1) 8192 bit・u = 8・d だけの JWK の import は wall 159.36 s、draw 526、t_trial 0.3030 s、上限 960·t_trial = 290.8 s ≤ 477 s。(2) 16384 bit・u = 8 の pkcs8 は 0.076 s。入力は `gen_fixtures.py --mf` (seed 8192 / 16384)。
- M-d (記録用): RSASSA SHA-256 の sign の中央値は 2048 bit で half 1.683 ms / wide 8.780 ms (5.2 倍)、4096 bit で 9.946 ms / 66.201 ms (6.7 倍)。
- M-e (T = 64、e = 65537、素数は検証済み、鍵は openssl の素数で T-recover の generator とは別): 2 素数の中央値 / 最大は 2048 bit 0.76 / 0.77 s、
  4096 bit 5.8 / 7.4 s、8192 bit 47.7 / 50.4 s、16384 bit 374 / 382 s (draw 129、B_rec 2097088)。3 素数は 2048 bit 1.14 / 1.60 s、4096 bit
  9.4 / 10.1 s、4 素数は 2048 bit 1.60 / 2.04 s、4096 bit 12.4 / 14.5 s。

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
  fixture、`decode_uint` を通す形に書き換える)。最終 head の期待は T-trip-decode (a) の許可の一覧 (関数ごとに 1 件、計 2 件))。この確かめは最終 head の 1 回ではなく、T-trip-decode (tests §5.2、delta 2) が test として
  毎回固定する。T-normalize の各 case はこの一覧から選ぶ。**済 (PM 1696 (4))**: RFC 3447 §3.2 の本文を rfc3447.txt から読み、D7 の
  「長さの上限」に引用した。主張はすべて引用どおりで、d_i に上限が無いことも確かめた。訂正は 1 件 (D7 の書き出しの「d_i = d mod (r_i − 1)」を
  §3.2 に帰していたのを elidex の選択に直した)。RFC 8017 §3.2 との違いは句読点と引用の key だけ。
- F9. rsa の re-export `rsa::pkcs1` が `other_prime_infos` を持つ型を出すこと (`alloc` が有効、R19) と、workspace が pkcs1 を
  直接の依存に足す必要があるか。
- F10. crate の復元 (素数なしの `from_components`) が T-recover (c) の fixture (e = 65537 / 2^33 − 1、釣り合わない素数、
  d = e^−1 mod φ) で p, q を返すこと (test の oracle として使うため)。
  **結果 (実装の時の測定、delta 3): 偽**。素数なしの `from_components(n, e, d, vec![])` は half 幅の方針を当てるので、T-recover (c) の
  釣り合わない素数の fixture に `InvalidPrime` を返す。T-recover (c) の oracle は fixture 自身の素数 (crate と独立に作ったもの) に替え、
  fixture と crate の一致は `fixtures_agree_with_the_rsa_crate` が wide の方針で確かめる (tests §5.2 T-recover (c)、tests §8 の delta 3)。
- F11. `ops::import_key` (`ops.rs:198`) の呼び出し側を実装の時の head で数え直す (D3 (d) の一覧: VM `subtle_crypto/ops.rs:266` /
  `:762`、crate の `derive_key` `ops.rs:642` (VM `:596`)、test 83 + 7 箇所。D3 (d) の `git grep` の式)。crate の `unwrap_key`
  (`ops/cipher.rs:246`) は import を呼ばないので変えない。
- F12. crypto-bigint 0.7.11 で R22 の関数が同じ名前と CT の性質を保つこと (0.7.10 で読んだ)。

## §8. 問いの答え

移した (PM 1696 (2)、1000 行の規則): 本文は companion [`2026-12-rsa-0-10-migration-tests.md`](2026-12-rsa-0-10-migration-tests.md) の §8。

## §9. Slots (landing の時に PM に `<path>:<lines>` で渡す)

閉じる行は ledger の形 `~~\`#11-…\`~~ — **✅ CLOSED by [#<PR>](…) \`<sha>\` (<日付>; PM <n>; CI/tools; <要約>)**. History: <元の本文>` に書き換える。

- `#11-closure-rng-rand-core-06-bridge` → **✅ CLOSED by** この PR。要約: 予告 (0.10 の trait に移す) とは違い、`ClosureRng` を
  削除した (D3)。印は `rng.rs:18,107`、`Cargo.toml:175`、`.github/dependabot.yml:32` (同じ commit で消える)。
- `#11-rsa-keygen-search-budget` → **✅ CLOSED by** この PR (D2、PM 1586 Q-B)。要約と各 field:
  - Defect: 「(解消) 鍵生成の停止は `TryClosureRng` の draw の予算で構造的に保証される。予算が尽きた生成は Generate Key step 4 の OperationError」。
  - Sites: `rng.rs` `TryClosureRng::with_draw_budget`、`rsa.rs` `generate` / `generate_with_draw_budget` / `rsa_error`、`rsa/keygen_params.rs` `validate_rsa_generate_capability` (下限 1024 = `PublicKey::MIN_SIZE`、e の上限)、`rsa/components.rs` `exceeds_max_pub_exponent` (e の上限の述語。generate と import が共有し、generate は OperationError に写す、D7 の「e の検査」、delta 2)。`MIN_RSA_GENERATE_MODULUS_BITS` の導出の doc と `const _` の guard は削除した。
  - Trigger: 発火した (この PR = rsa の版の変更)。印 (a) (`rng.rs` の「When `rsa` 0.10 is stable」の pointer) は `ClosureRng` と一緒に消え、印 (b) (lane SSoT の Dependabot triage の手順) は CI/tools の driver が lane SSoT から外す。
  - Measured: M-b の draw 回数と、それから決めた予算 B(ml) (PR 本文)。
  - Closed by: 「draw の予算 (候補として書かれていた方法)。0.10 の fallible な RNG で戻り値によってループが止まるので、unwind も鍵生成の置き換えも要らなかった」。
- `#11-core-browser-parity-deviations` (allowlist の行番号は base `a15f483d` のもの、D9): group (h) の multi-prime と CRT の欠けた JWK の部分を外す (allowlist の行 12–15 /
  17 / 19 / 23 の削除と一緒)。group (h) の大きさの上限 (8192 / 16384) の部分と class D の行 11 / 16 / 18 / 20 / 21 / 22 は残る。
- `#11-ecs-mission-ratchet-rekey`: 変更なし。`rsa.rs` の §20.8.4 (行 21) は Known residue のまま。

登録済み (PM 1583 で ledger に登録。D5): `#11-rsa-oaep-backend-reunify` — RSA の backend が 2 つ (RSASSA / PSS = rsa crate、OAEP = aws-lc-rs) で、
OAEP の素数 3 個以上の秘密鍵は NotSupportedError (D5、PM 1592)。Owner・Re-eval (2027-01-31)・「解除の条件」(PM 1592) は ledger の entry が正で、この PR は変えない (entry に Closed by / Sites の field は無い)。

## §10. DoD

- (i) `Cargo.toml` で `rsa = "0.10"`。sha1-oid / sha2-oid の alias と rand_core 0.6 が manifest に無い。`crypto-bigint = { version = "0.7.11", default-features = false, features = ["alloc"] }` と `rand_core = { version = "0.10", default-features = false }` が直接の依存にあり、`git grep -n -E 'elliptic_curve::(bigint|rand_core)' -- crates/api/elidex-api-crypto/src/rsa.rs crates/api/elidex-api-crypto/src/rsa crates/api/elidex-api-crypto/src/rng.rs` が 0 行 (対照: base では同じ式が `rng.rs:22` に hit する) (D4、PM 1607 / 1609)。`cargo tree` で I2 / I6 を確認し、D4 の「PR が持つ証拠」((a) `cargo tree -i`、(b) Cargo.lock の entry の数と `sha2` の対照) を PR 本文に書く。workspace の `Cargo.toml:138-143` の comment を書き換えている (D4)。
- (ii) deny.toml に RUSTSEC-2023-0071 が無く、`cargo deny check` が通る。dependabot の 3 つの hold が無い。
- (iii) D1 の表の各行が test で固定されている (tests §5.1 / tests §5.2)。tests §5.3 の X1–X53 (X13 は欠番、PM 1609。X35–X37 は delta 2、X38 は delta 2 の re-review (round 5)、X39–X41 は delta 3、X42–X48 は delta 4、X49–X53 は delta 5) がすべて最終 head で赤になったことを記録する。
- (iv) T-trip が復号と rng の無い署名を禁止し、message が D5 を指す。
- (v) §4 D9 の grep が 0 行 (対照付き)。この PR で足したり変えたりした WebCrypto の cite は、最終 head で webref の `heading` を引き直す。
- (vi) allowlist の行 (base の番号) 12–15 / 17 / 19 / 23 が削除され、行 11 / 16 / 18 / 20 / 21 / 22 と対応する source の行が base と byte 単位で同じ。ratchet (`tools` job) が通る。
- (vii) M-a〜M-f を PR 本文に記録し、D2 の予算の値を M-b から決めて PR 本文に書く。`/pre-push` を通す。
- (viii) landing の時に、PM に §9 の slot の扱い (2 つを閉じる、1 つの facet を外す。`#11-rsa-oaep-backend-reunify` は登録済み) を `<path>:<lines>` で渡す。
- (ix) PM 1589 / 1594 (D10、T-recover*) と PM 1592 (D5 の OAEP の制限、T-oaep-multi) が test で固定されている。
- (x) PM 1700: 素数の個数の上限が 3 つの入口で共有の述語 1 つを通り (T-prime-cap)、§6 M-f (1) の上限 960·t_trial が ≤ 477 s で、その値を D10 と PR 本文に [evidence] として記録している (暫定の印を外す)。
