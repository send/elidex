# rsa 0.9 → 0.10 の移行 — tests と問いの答え (companion)

親: [`2026-12-rsa-0-10-migration.md`](2026-12-rsa-0-10-migration.md) (本体)。本体が 1000 行を超えたので (CLAUDE.md の
「1000-line debt」、PM 1696 (2))、本体の §5 Tests と §8 問いの答えをここに移した。節の番号は本体と同じで、本体の §5 / §8 には
ここを指す 1 行が残る。§5 と §8 を 1 つの companion にまとめたのは、§8 の答えの多くが §5 の test / mutation を反映先として
名指しており、分けると片方の参照がまた file をまたぐため。
ここで「本体 §N」と書くのは本体の節。ID のうち R* (§0)、I* (§2)、D* (§4)、M-* (§6)、F* (§7) と、`file:line` の base・上流の
版・読んだ日付の約束は本体の冒頭と各節のもの。T-* (test) と X* (mutation) はここの §5.2 / §5.3 で定める。§8 は履歴なので、
移す前の文のまま (§0–§4・§6・§7・§9・§10 は本体の節を指す)。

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
  — ~~結果が crate の復元 (`PrivateKey::from_components(n, e, d, vec![])` の `primes()`) と等しい~~ (delta 3 で撤回: 本体 §7 F10 は偽で、
  crate の素数なしの復元は half 幅の方針でこの fixture に `InvalidPrime` を返す)。**oracle (delta 3)**: fixture 自身の素数 — crate と独立に
  `src/tests/rsa/gen_fixtures.py` (stdlib だけの Python、fixture ごとの seed) で作り、`fixtures.rs` に置いたもの。(a)–(c) とも export の
  p / q / dp / dq / qi (と `oth`) が fixture と等しい (順序は降順) ことを `assert_recovers` で見る。(c) は加えて d が L_n octet ちょうど (decode の
  上限の端) で modulusLength = 2048。(d) d の 1 bit を反転した JWK (d < n のまま) → DataError。
  **fixture の自己検査 `fixtures_agree_with_the_rsa_crate`** (`import_shapes.rs`、delta 3): oracle が crate と独立であることの裏側として、
  fixture が crate にとっても有効な鍵であることを確かめる。`SMALL_512` / `E3_1024` / `UNBALANCED_2048` / `MULTI3_2048` / `MULTI4_2048` /
  `REC_E65537_2048` / `REC_E2P33M1_2048` / `WIDE_K_2048` / `SHORT_D_1024` / `BIG_12288` の 10 個を、import と同じ wide の方針
  (`PrivateKey::from_components_with_wide_primes(n, e, d, primes)`) で組んで `expect` する。検査は `expect` 自体で、crate の `validate()` が
  積 = n と、d が各 p_i − 1 を法として e の逆元であることを確かめる (素数性は generator の Miller–Rabin だけが保つ)。n の一致は組み方から
  自明なので assert しない。`K_POW2_2048` / `K0_2048` は有効な鍵でない (n だけを使う) ので除く。`BIG_12288` は T-big-verify の import と
  sign / verify でも crate を通り、この test でも `from_components_with_wide_primes` で組まれる。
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
  modulus (W = 2048。**専用の fixture `K0_2048`**、delta 3)、e = 65537、d = e⁻¹ mod 2^W の CRT の無い JWK → DataError で、
  panic しない (test が abort しないことが確かめ)。この入力が前検査を通るには **d = e⁻¹ mod 2^W < n** が要る (d は奇数なので
  k の奇偶の検査は通る)。**d は一様ではない (delta 3 の訂正)**: e = 2^16 + 1 の逆元は交代級数 1 − 2^16 + 2^32 − … を mod 2^W で
  とったもので、W = 2048 では d ≈ 2^W·(1 − 2^−16) と範囲の上端に近い。したがって d < n は n が範囲の上の約 2^−16 にある時だけ
  成り立ち、T-recover (c) の鍵は使えない。`K0_2048` は 2 つの素数をどちらも 1024 bit の範囲の上の 2^−18 ((1 − 2^−18)·2^1024 以上) から
  取り、n ≥ (1 − 2^−17)·2^2048 > d にする (generator が d < n、bits(n) = W、n が奇数、素数が相異なることを assert する。d は有効な鍵の
  d ではない)。test の中でも d < n と bits(n) = W を assert
  してから import する (fixture の取り違えで前検査の DataError に化けて素通りするのを防ぐ)。n = 2^W − 1 でも同じ入力の形になるが、
  小さい素因数が多く葉が増えて test が遅くなるので使わない。
- **T-recover-wide-k** (`import_shapes.rs`、I8 / F8。e·d が W bit を超える有効な鍵): (a) e = 65537 の 2 素数 (T-recover (c) の鍵)、
  (b) e = 3、d = (1 + 2·φ(n))/3 (k' = 2、φ(n) ≡ 1 mod 3 の素数を選ぶ、d < n) で **bits(n) = W** の 2 素数 (例 1024 bit の素数 2 つで
  積がちょうど 2048 bit のもの。e·d = 1 + 2·φ(n) ≥ 2^W になって W bit を超えるのはこの時で、test は bits(n) = W を assert する)。どちらも CRT の無い JWK
  から正しく復元し、素数が fixture と等しい。
- **T-recover-cap** (`import_shapes.rs`、D10 の「復元の上限」、PM 1698、delta 3): どれも panic する seam (`panicking_fill`) の下で、復元の
  仕事が走らないことも見る。(a) 境界の内側: n = 2^8192 − 1 (8192 bit、奇数)、e = 65537、d = 2 の CRT の無い JWK → **DataError** (上限を
  通り、手順 2 の k = 2e − 1 が奇数の前検査で止まる。NotSupported でないことが「8192 は受ける側」の確かめで、seam は呼ばれない)。
  (b) 境界の外側: 同じ形で n = 2^8193 − 1 (8193 bit) → **NotSupported**、seam は呼ばれない。16384 bit (2^16384 − 1) も NotSupported
  (import の上限の内側で、復元の上限だけが拒否する)。n は公開鍵の検査 (n が奇数、e < n) を通れば足り、素数の積である必要は無い
  (上限は復元の前に効くので)。test は bits(n) を assert してから import する。(c) CRT 付きは上限を受けない: `BIG_12288` の CRT 付きの
  JWK と pkcs8 は受け (modulusLength = 12288)、同じ鍵の CRT を全部外した JWK は NotSupported。(d) 順序: 8193 bit の偶数の n (公開鍵の
  検査で拒否される) の CRT の無い JWK → DataError (公開鍵の検査が上限より先)。X39 / X40 / X41 で赤になる。
- **T-prime-cap** (`prime_cap.rs` (1000 行の規則で import_shapes.rs から分けた)、本体 D10 の「素数の個数の上限と bit 長の前検査」、PM 1700、delta 4): fixture `PRIMES_U8` / `PRIMES_U9` / `PRIMES_U32` (NEW) =
  相異なる **64 bit** の素数 8 / 9 / 32 個 (≡ 3 mod 4、gcd(65537, r_i − 1) = 1。`gen_fixtures.py` に固定の seed で足す)。n は 512 / 576 / 2048 bit で、
  u = 8 の鍵は SHA-256 で署名できる (rsa 0.10 `pkcs1v15.rs:71` は k ≥ t_len + 11 = 62 octet を要り、512 bit = 64 octet は足りる。32 bit の素数では n ≤ 256 bit で足りない)。DER と JWK は test の中で fixture の
  素数から組む (crate は個数を制限しない)。(a) pkcs8 version multi: u = 8 は受ける (RSASSA の import と sign / verify)、u = 9 は **NotSupported** (`DecodeError::TooManyPrimes` の message)。
  (b) JWK `oth` 6 個 (u = 8) は受け、7 個 (u = 9) は NotSupported。(c) CRT の無い JWK: u = 8 は復元して素数が fixture と等しい (降順)、
  u = 9 は NotSupported で、seam は呼ばれている (復元は手順 4 の上限まで走る。前に置いた検査ではないことの確かめ)。(d) 1 つの述語:
  `src/` (`src/tests/` を除く) で `exceeds_max_prime_count` の呼び出しが pkcs8 の decode・`jwk_primes`・復元の 3 か所、`MAX_RSA_PRIME_COUNT` の
  出現が定義と述語 (`components.rs`) と復元の予算の定数とその import (`recover.rs`) だけ (`//` の行は数えない。T-trip-decode (b) と同じ形)。(e) **仕事の上限** (focused review round 2 の IMP-2):
  `PRIMES_U32` (u = 32 ≫ u_max、n は 2048 bit で復元の上限 8192 の内側) の CRT の無い JWK を数える seam の下で import → NotSupported で、seam の呼び出しは
  ≤ T·(2u_max − 1) = 960。上限が loop の後なら葉だけで 32·64 = 2048 draw が要り、B_rec (960) が先に切れて DataError になる。X42 / X43 / X47 で赤になる。
- **T-prime-bitlen** (`prime_cap.rs` と `components.rs` の unit test、delta 4): 前検査の message (VM-defined、例「RSA private key primes are too long
  for the modulus」) を assert する — 外すと crate の積の検査が同じ DataError を別の message で返すため (T-floor-gen の X2 と同じ区別)。
  (a) **crate の fold に届く集合**: pkcs8 の 2 素数で p の bit 長 = bits(n) (L_n octet、奇数。長さの上限は通る)、q = 3 → DataError (`DecodeError::PrimesTooLong` の前検査の message。Σ = bits(n) で境界ちょうど)。
  (b) JWK `oth` 1 個で、3 素数どれも bit 長 = bits(n) → DataError (同)。(c) unit `check_prime_bit_lengths_edges`: n = 15 (4 bit) で [3, 5]
  (Σ = 3 = bits(n) − 1、有効な鍵が届く境界) は通り、[5, 7] (Σ = 4) は拒否、0 の素数は 0 と数える (飽和。拒否は crate に任せる)。
  (d) control: T-multi / T-unbalanced / T-recover の有効な鍵は緑のまま。X44 / X45 / X48 で赤になる。
- **T-prime-order** (`prime_cap.rs`、delta 4。本体 D10 の「順序」): (a) pkcs8 u = 9 で 1 つの素数が L_n octet を超える → NotSupported (個数が
  長さの上限より先)。(b) pkcs8 u = 9 で bit 長が前検査に落ちる → NotSupported (個数が前検査より先)。(c) JWK `oth` 7 個で dq が無い →
  NotSupported (個数が CRT の全部の有無より先)。(d) 経路の差の記録: n が偶数で u = 9 の JWK → DataError (`public_key_from_parts` が個数より先)、
  同じ値の pkcs8 → NotSupported (公開部分は crate が個数の後に検査する)。(e) 前検査に落ち、かつ 1 つの素数が L_n octet を超える pkcs8 → 長さの
  上限 (`DecodeError::Malformed`、「invalid PKCS#8 RSA private key」) の DataError で、`PrimesTooLong` の message ではない (長さが前検査より先)。X46 で赤になる。
- **T-pkcs8-crt** (`crt_consistency.rs` (NEW)、本体 D7 の「CRT の整合」、PM 1701、delta 5): fixture は T-unbalanced の 2 素数の鍵、T-multi の 3 素数の鍵、T-recover (b) の 4 素数の鍵 (`gen_fixtures.py` で作り `fixtures.rs` に置いた素数。CRT は test の中で計算する)。DER と JWK は
  test の中で fixture から組み、1 つの field だけを変える (値は L_n octet 以下に保ち、長さの上限でなく比較で落ちることを message で確かめる)。
  (a) 2 素数の pkcs8 で exponent1 / exponent2 / coefficient を 1 つずつ +1 → どれも **DataError** で、message が変えた field を名指す (VM-defined)。
  (b) 3 素数の pkcs8 で OtherPrimeInfo の exponent (d_3) / coefficient (t_3) を 1 つずつ +1 → **DataError** (同)。4 素数の pkcs8 で 2 つ目の OtherPrimeInfo の d_4 と t_4 を 1 つずつ +1 → **DataError** で、message が 2 つ目の entry を名指す (最初の entry だけ比べる・entry の組を取り違える実装を落とす)。
  (c) control: 整合した 2 素数・3 素数・4 素数の pkcs8 は受け、export が byte 単位で round-trip し、sign / verify が通る (`reconstruct_private` の経路も整合を通って成功する)。
  (d) 同じ素材は同じ結果: (a) / (b) の 7 つの変更を JWK の dp / dq / qi / `oth` の d / t に同じ値で入れたものは、pkcs8 と同じく DataError。(c) の鍵は JWK でも受け、
  pkcs8 で入れた鍵と JWK で入れた鍵の pkcs8 の export が byte 単位で等しい。
  (e) §A.1.2 の読みの記録: d_3 + (r_3 − 1) (§3.2 の合同式は満たし、§3.2 は d_i に上限を書かない) → pkcs8 と JWK のどちらも DataError。JWK 側の根拠は §A.1.2 (pkcs8 の RSAPrivateKey だけを定義する) でなく、One issue, one way と既存の code (本体 D7 の「CRT の整合」)。
  (f) 順序: exponent1 が L_n + 1 octet → 長さの上限の DataError (`DecodeError::Malformed` の message で、整合の message ではない)。u = 9 で OtherPrimeInfo の
  exponent が L_n + 1 octet → NotSupported (個数が CRT の field の decode より先)。**上限は L_n で L_p ではない (IMP-1)**: T-unbalanced の鍵で exponent1 を L_p + 1 octet (≤ L_n。L_p は p の octet 数) の値にする → 整合の DataError (message が exponent1 を名指す) で、`DecodeError::Malformed` の message ではない。(f) の L_n + 1 の case は「上限が無い」mutant を落とし、こちらは「上限が L_p」の mutant を落とす。
  (g) 1 つの述語: `src/` (`src/tests/` を除く) で `crt_mismatch` の呼び出しが `validate_jwk_crt` と `private_key_from_pkcs8` の 2 か所だけ (`//` の行は数えない。
  T-prime-cap (d) と同じ形)。(h) decode の入口が 1 つ: `src/` (`src/tests/` を除く) で `decode_rsa_pkcs8` の呼び出しが `private_key_from_pkcs8` の中の 1 か所だけ (同じ comment の扱い)。**対照**: (g) は 2 つの関数のそれぞれで hit を 1 件、(h) は `private_key_from_pkcs8` の中で hit を 1 件見つけることを assert する (名前を変えた時に 0 件で緑にならない)。X49–X53 で赤になる。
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
  CRT 無しは D10 の前検査)。L_n octet 以下の d の精度は n の精度以下なので、crate の `try_resize` の失敗には page の入力から届かない (本体 §3.1)。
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
  2026-12-06 に読んだ。本体 §1 の通り RFC は webref の対象外)。elidex は既に先頭の 0 を持つ Base64urlUInt を DataError にしている
  (`tests/rsa/roundtrip.rs` の `jwk_non_minimal_base64urluint_is_data_error`、base `:454`。**この test が固定するのは公開鍵の `n` だけ**で、
  d / p / dp 等に効くのは同じ decoder (base `rsa.rs:889-897` の `decode_biguint`、実装では `decode_member`) を通るからであって、それらの
  member の test は無い)。DER の側では、pkcs1 0.8.0 の `UintRef` の decode が der 0.8.2 の `decode_to_slice` (`src/asn1/integer/uint.rs:358-365`、
  `UintRef` の `DecodeValue` が `:129-134` で呼ぶ) を通り、`[0x00, b < 0x80, …]` を non-canonical の error、`[b ≥ 0x80, …]` を value の error で
  拒否する (lock は der 0.8.2 / pkcs1 0.8.0)。import の経路は X.690 §8.3.2 の shall を実際に強制する。(PM 1609 の追記) I8 の目的 (精度の
  違う成分で abort しないこと) は、最小の符号化のまま長さの違う成分 (短い d) で確かめる。
- **T-d-ge-n** (`roundtrip.rs`): d ≥ n の jwk → DataError (R8)。
- **T-modlen-precision** (`roundtrip.rs`): DER の modulus が先頭に 0x00 を持つ 2048 bit の鍵 → modulusLength = 2048 (I3×I5)。
- **T-big-verify** (`sign_verify.rs`): 12288 bit の鍵の sign / verify (signature は 1024 byte を超える。本体 §3.1)。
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
  **`.decrypt(` / `.decrypt_blinded(` の範囲 (delta 3)**: この 2 つは、同じ file が `PrivateKey` を word として (前後が識別子の文字でない形で)
  書いている時だけ hit にする (file 単位の条件。`//` の行は飛ばす)。理由: POSITIVE の経路そのものである `rsa/oaep.rs` の aws-lc-rs の
  `OaepPrivateDecryptingKey::decrypt` も `.decrypt(` の形なので、無条件の marker は POSITIVE と矛盾する。aws-lc-rs の型名
  (`OaepPrivateDecryptingKey` / `PrivateDecryptingKey`) は word としての `PrivateKey` に当たらないので、`rsa/oaep.rs` は範囲の外になる。
  他の marker (`Oaep::` / `Oaep<` (前が識別子の文字でない形)、`Pkcs1v15Encrypt`、上の method の形) は無条件のまま。残り: crate の鍵を
  型の名前を書かずに (helper の戻り値などで) 受け取って `.decrypt(` を呼ぶ file は外れる。X10 (`PrivateKey::decrypt_blinded`) は
  `PrivateKey` を書くので赤になる。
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
| X6 | `modulus_bits` に `bits_precision` を使う | `modulus_length_is_the_exact_bit_length_for_widths_off_the_limb_grid` (spki / jwk の public import、1025・1032・2047 bit。1032 は DER の先頭に 0x00 が付く)。2048 bit の T-modlen-precision は limb 幅に揃うので X6 を赤にしない (mutation run で生き残った) |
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
| X20 | 葉の降順の並べ替えを削除 | T-recover (a)–(c) (fixture の素数との降順での等値。delta 3 で crate の結果との等値から替えた) |
| X21 | `jwk_primes` を素数なしの `from_components` (crate の C.2) に戻す | T-recover (a) / (b) |
| X22 | 復元の予算切れを OperationError に写す / seam の失敗を DataError に写す | T-recover-errors、T-recover-seam-op (後半) |
| X23 | 復元の失敗 (葉が 1 つ、`validate` の失敗) を OperationError に写す | 葉が 1 つの半分 (X23a) は T-recover (d)。`validate` の失敗の半分 (X23b) は `normalize_d_equal_to_n_is_data_error_on_every_path` / `zero_components_are_data_errors_on_every_import_path` / `jwk_d_not_below_n_is_data_error` (T-recover (d) では赤にならない) |
| X24 | OAEP の素数の個数の検査を削除 (multi-prime を受けて保存する) / 検査を RSASSA・PSS にも掛ける | T-oaep-multi |
| X25 | k = e·d − 1 を n の精度で wrap させて求め、k の検査もしない (draft 4 の形) | T-recover-k0 (`shr(W)` の panic) |
| X26 | X25 に「`shr` の前で k = 0 だけを DataError にする」を足す (panic は塞ぐが wrap は残す) | T-recover-wide-k |
| X27 | 前検査 (1 ≤ d < n、k の奇偶) を削除 | T-recover-errors (seam が呼ばれる) |
| X28 | 葉の判定を 1 回の失敗にする (T → 1) | T-recover-schedule (b) |
| X29 | 前検査から d < n の比較だけを削除する (k の奇偶の検査は残す) | T-recover-errors (奇数の d = n で seam が呼ばれる) |
| X30 | 秘密鍵の JWK の分岐から `public_key_from_parts` の呼び出しを削除する (base の形) | T-recover-pubcheck (a) (k = 0 で `shr(P)` の panic)、(b) (seam が呼ばれる) |
| X31 | `public_key_from_parts` を `check_public_exponent` より前に呼ぶ (順序を逆にする) | T-jwk-private-e-cap (NotSupported ではなく DataError) |
| X32 | decode の長さの上限 (n 以外の成分の有効な octet 数 ≤ L_n) を削除する | `decode_uint_length_bound_edges` の unit test (`components.rs`、T-normalize (e) の seam の段にあたる。import の段の test は赤にならない) |
| X33 | n の上限 (octet 列の bit 長 > 16384 → NotSupported) を削除する (decode の後の `check_modulus_bits` も無い、上限は 1 か所) | T-normalize (f) (2049 octet の n が DataError になる) |
| X34 | pkcs8 の decode で e の検査 (`check_public_exponent`) を飛ばす (base の形) | T-jwk-private-e-cap の pkcs8 の case (NotSupported ではなく DataError) |
| X35 | generate の e の検査を `exceeds_max_pub_exponent` から外し、有効な octet 数 > 5 だけで判定する (generate だけが別の式を持つ形、delta 2) | T-e-cap-shared (a) (2^33 が generate で通る) |
| X36 | `decode_uint` が先頭の 0 を除く前の符号化の slice を `from_be_slice_vartime` に渡す (上限を測る slice と読む slice が別、delta 2) | T-normalize (e) の seam の段の先頭の 0 の case (精度が 2·L_n octet の幅になる) |
| X37 | `decode_public_pair` で n を `decode_uint` を通さず `from_be_slice_vartime` で直接読む (実装の WIP の `decode_public_uint` の形、delta 2) | T-trip-decode (許していない出現) |
| X38 | `validate_rsa_generate_capability` が `exceeds_max_pub_exponent` を呼ばず、同じ閾値の写し (有効な octet 数 > `MAX_PUB_EXPONENT` の octet 数なら拒否、以下なら u64 に畳んで `MAX_PUB_EXPONENT` と比べる) を持つ (受ける値は同じで式が 2 つ、round 5 の MIN-3) | T-trip-decode (b) (`exceeds_max_pub_exponent` の外の `MAX_PUB_EXPONENT`)。T-e-cap-shared は緑のまま (値の境界は同じ) |
| X39 | 復元の上限を削除する (CRT の無い JWK を 16384 bit まで復元に渡す) | T-recover-cap (b) (8193 bit と 16384 bit が NotSupported でなく前検査の DataError)、(c) (CRT を外した `BIG_12288` (d は有効) が前検査を通り、復元の最初の draw で seam が panic する) |
| X40 | 上限の比較を `>=` にする (8192 bit を拒否する) | T-recover-cap (a) (DataError でなく NotSupported) |
| X41 | 上限を decode の段に置き、CRT 付きの JWK と pkcs8 にも掛ける | T-recover-cap (c) (`BIG_12288` の CRT 付きの import が NotSupported) |
| X42 | 素数の個数の上限を 1 つの入口から削除する (X42a pkcs8、X42b JWK `oth`、X42c 復元。入口ごとに 1 回) | T-prime-cap (a) / (b) / (c) の u = 9 が受けられる (X42c は復元が 9 素数を返す)。X42c は (e) も (B_rec 切れの DataError) |
| X43 | 上限の off-by-one (X43a 比較を `>=` にして u_max を拒否する、X43b u_max + 1 まで受ける) | X43a: T-prime-cap の u = 8 の 3 つが NotSupported。X43b: u = 9 の 3 つが受けられる |
| X44 | bit 長の前検査を削除する | T-prime-bitlen (a) / (b) (crate の message の DataError)、(c) |
| X45 | 前検査を crate の構築 (`private_key_from_parts`、積の fold) の後に置く | T-prime-bitlen (a) / (b) (crate の積の検査が先に別の message を返す) |
| X46 | 個数の上限を成分の長さの上限と前検査の後に置く (pkcs8 と JWK) | T-prime-order (a) / (b) (NotSupported でなく DataError)、(c) は JWK で個数を CRT の有無の後に置いた形で DataError |
| X47 | 復元の個数の上限の検査を分割の loop の後 (全部の葉を得た後) に置く (delta 4 の review round 2、IMP-2) | T-prime-cap (e) (B_rec 960 が先に切れて NotSupported でなく DataError。B_rec が無ければ seam の呼び出しが ≥ 2048 > 960) |
| X48 | 前検査の比較を `≥` から `>` にする (Σ = bits(n) を通す、MIN-4) | T-prime-bitlen (c) の [5, 7] (Σ = 4 = bits(15) が通る)、(a) (Σ = bits(n) が crate に届き別の message) |
| X49 | pkcs8 の整合の検査を削除する (JWK は残す、delta 5) | T-pkcs8-crt (a) / (b) が受けられ、(d) の JWK と pkcs8 の結果が分かれる、(e) の pkcs8 が受けられる。(g) (呼び出しが 1 か所) |
| X50 | 述語で field を 1 つ比べない (X50a exponent1 / dp、X50b exponent2 / dq、X50c coefficient / qi、X50d d_i、X50e t_i。field ごとに 1 回) | T-pkcs8-crt (a) / (b) のその field の case が pkcs8 と JWK の両方で受けられる (X50d は (e) も) |
| X51 | pkcs8 で DER の field を鍵から計算した値でなく DER 自身と比べる (computed に supplied を渡す) | T-pkcs8-crt (a) / (b) / (e) の pkcs8 が受けられ、(d) で JWK と分かれる |
| X52 | pkcs8 の CRT の field の長さの上限を L_n でなく L_p (または対応する素数の octet 数) にする (delta 5 の focused review の IMP-1) | T-pkcs8-crt (f) の L_p + 1 octet の case が整合の message でなく `DecodeError::Malformed` の message になる |
| X53 | `reconstruct_private` が `private_key_from_pkcs8` を通らず `decode_rsa_pkcs8` を直接呼ぶ (整合を飛ばす組み直し、delta 5 の focused review の MIN-3) | T-pkcs8-crt (h) (呼び出しが 2 か所) |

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

**PM 1696** (delta 2 と round 5 の re-review の受理、実装の前の plan だけの変更 2 つ):

- delta 2 (上の「delta 2 (review round 4)」の行と round 5 の MIN 4) を受理した (上の行の「PM 番号は未定」はこの番号)。
- (2) 分割: 本体が 1000 行を超えたので、§5 と §8 をこの companion に移した。節の番号は変えず、本体の §5 / §8 には移した先を指す
  1 行を残した。本体から §5 / §8 を指す参照は「tests §N」に直した。
- (4) F8 の RFC 3447 §3.2: rfc-editor.org の rfc3447.txt (sha256 817490b4…、2026-12-11) から §3.2 を読み、本体 D7 の「長さの上限」に
  引用した。主張は引用どおり (d < n、dP < p、dQ < q、qInv < p、t_i < r_i、d_i には上限なし)。訂正は 1 件: 本体 D7 の書き出しの
  「d_i = d mod (r_i − 1)」を §3.2 に帰していた (§3.2 は合同式だけを課し d_i を一意に定めない) のを elidex の選択に直した。
  RFC 8017 §3.2 との違いは句読点と引用の key だけ (語の単位の突き合わせ)。F8 の RFC の項は済。

**delta 3 (PM 1697 / PM 1698)** (ratify の後の 3 つ目の delta。delta 1 = PM 1607 / 1609 / 1614、delta 2 = PM 1696 で受理。実装の測定と
PM の 2 つの決定を plan に戻す。plan だけの変更と、fixture の generator を repo に置く変更):

1. **F10 は偽 (実装の測定)**: crate の素数なしの復元 `from_components(n, e, d, vec![])` は half 幅の方針を当て、T-recover (c) の釣り合わない
   素数の fixture に `InvalidPrime` を返す。本体 §7 F10 に結果を書き、§5.2 T-recover (c) の oracle を fixture 自身の素数 (crate と独立に
   generator で作ったもの) に替えた。fixture が crate にとって有効な鍵であることは `fixtures_agree_with_the_rsa_crate` (wide の方針、9 つの
   fixture。§5.2 T-recover の段落に実際の範囲) が確かめる。§5.3 X20 の「赤になる test」を fixture との等値に直した。
2. **generator を repo に置く (PM 1697 A)**: `crates/api/elidex-api-crypto/src/tests/rsa/gen_fixtures.py` (1 本の entry。stdlib だけ、
   fixture ごとの seed、Python 3.8 以上、3.15.2 で確かめた)。`python3 -I crates/api/elidex-api-crypto/src/tests/rsa/gen_fixtures.py` が
   `fixtures.rs` の最初の `#[rustfmt::skip]` から末尾までを書き直し (上の手書きの部分は保つ)、`--check` は書かずに比べる。この commit の
   `fixtures.rs` は再生成で byte 単位で同じになる (書き直しの mode と `--check` の両方で確かめた。`fixtures.rs` の変更は header の generator の
   path だけ)。T-trip-decode (`source_files`) と T-trip (`scan`) は `src/` の `.rs` だけを読み、どちらも `src/tests/` を飛ばすので、`.py` は
   走査に入らない。置き場所の理由 (driver が確かめた): `crates/**` は `.github/ci-paths.yml` の `rust` の key の entry なので補集合の表の行は
   要らない。P3 (a) は gate された task が名指す path だけを見る。python-suites の補集合の (a) / (b) は当たらない (unittest の `TestCase` が無く、
   `"--self-test"` の文字列も無い。名前は `test_*.py` に当たらない)。固定の interpreter (`.tool-versions` の python 3.15.2) で parse できる。
   先例 `crates/core/elidex-render/tests/fixtures/generate_digits.py`。
3. **T-recover-k0 の専用の fixture `K0_2048`**: e = 65537 では d = e⁻¹ mod 2^W ≈ 2^W·(1 − 2^−16) なので、d < n は n が範囲の上の約 2^−16 に
   ある時だけで、T-recover (c) の鍵は使えない。素数を 2 つとも 1024 bit の範囲の上の 2^−18 から取った鍵にした。§5.2 T-recover-k0 の
   「d はほぼ一様」の誤りも直した。
4. **T-trip の `.decrypt(` の範囲**: `.decrypt(` / `.decrypt_blinded(` は同じ file が `PrivateKey` を word として書く時だけ hit にする。
   `rsa/oaep.rs` の aws-lc-rs の `.decrypt(` (POSITIVE の経路) を範囲の外にするため。§5.2 T-trip に規則・理由・残りを書いた。
5. **D10 の復元の上限 (PM 1698)**: CRT の member の無い JWK で n > 8192 bit → NotSupportedError。CRT 付きの JWK と pkcs8 には上限なし。
   値は生成の上限と同じ定数 `MAX_RSA_GENERATE_MODULUS_BITS` (One issue, one way)。仕様の根拠は webcrypto-2 §6.1 (`security-implementers`) の
   実装の上限の許し、値と error type は VM-defined、測定の根拠は M-e。置き場所は `public_key_from_parts` の後・`recover_prime_factors` の前。
   反映は本体 D10 の「復元の上限」と「入口は 1 つ」の順序、D1 の表 (2 行)、§2 I3 と I3×I4、§3 の jwk step 10 (CRT なし) の行、§3.1、
   §5.2 T-recover-cap、§5.3 X39–X41、§10 (iii)。あわせて M-a〜M-e の結果を本体 §6 に、D2 の予算の値 (定数 2048、`7ecccfa3`) と超える確率の
   推定を本体 D2 に、D4 の直接の依存が `45288a13` で入ったことを本体 D4 に書いた。

**delta 4 (PM 1700)** (ratify の後の 4 つ目で、**この PR の最後の delta**。plan だけの変更):

1. **契機**: `/code-review` max (`7e5b001f`) が本体 §3.1 の前提「multi-prime の素数の個数は n ≤ 16384 bit と素数 ≥ 2 で抑えられる」の偽を見つけた。
   rsa 0.10 の `from_components_inner` (rsa-0.10.0 `src/private_key.rs:233-279`、PM が確かめた) は渡された全部の素数を検査の前に
   `concatenating_mul` で畳み、pkcs8 の otherPrimeInfos は上限の無い `Vec` (pkcs1 0.8)、JWK の `oth` は 4096 個 (`MAX_CRYPTO_SEQUENCE_LEN`) だけで
   抑えられる。D10 の復元は約 64u + 2(u − 1) 試行で u を page が選ぶので、PM 1698 の上限 (2 素数の M-e で正当化) は仕事を抑えない (8192 bit で
   u ≈ 20 で約 8 分、u ≈ 700 で約 5 時間。M-e の 1 試行の時間からの外挿で、測っていない)。`crt_values` の u^2 は `afdb6927` で前置積に直した。
2. **決定 (PM 1700 = 案 A。案 B = 復元だけの上限は退けた)**: 素数の個数の上限 u_max を 1 つ (VM-defined、NotSupportedError) にし、pkcs8 の
   otherPrimeInfos・JWK `oth`・D10 の復元 (手順 4 の分割で因子の数が u_max を超える時点) のどれでも crate の算術の前に検査する。値は計画値 16
   (M-e から外挿、復元の最悪が M-b の生成の最悪 477 s 以内。→ 8 に改めた、下の 6)。**M-f で測った: 確定** (PM 1700 (1)。8192 bit・u = 8 の d だけの JWK は wall 159.36 s・draw 526・t_trial 0.3030 s・上限 960·t_trial = 290.8 s ≤ 477 s、16384 bit・u = 8 の pkcs8 は 0.076 s。head `2c08e716` + harness、rustc 1.99.1、他の load あり (目安)): 最終 head で 8192 bit・u = u_max の d だけの
   復元と 16384 bit・u = u_max の pkcs8 の import を 1 回ずつ測り、≤ 477 s を確かめて [evidence] にする (本体 §6 M-f、§10 (x))。加えて O(入力) の
   前検査 Σ(bitlen(r_i) − 1) < bits(n) (でなければ DataError、RFC 3447 §3.2) を積の前に置く。順序と理由は本体 D10 の「順序」。
3. **PM 1700 (2)**: PM 1698 の根拠 (2 素数の測定) はこの delta で訂正した。8192 bit の n の上限は残り、仕事を抑えるのは素数の個数の上限である
   (本体 D10 の「復元の上限」の測定の根拠)。
4. **反映**: 本体の Status、§2 I3 / I4 / I1×I3 / I3×I4、§3 の pkcs8 step 6・jwk step 10 (CRT あり / なし) の行、§3.1、D1 の表 (2 行を新設、
   CRT の欠けた JWK の行)、D7 の長さの上限の順序の pointer、D10 (入口の順序、手順 4、error の写し方、費用、復元の上限の訂正、新しい項
   「素数の個数の上限と bit 長の前検査」)、§6 M-f、§10 (iii) / (vii) / (x)。tests §5.2 T-prime-cap / T-prime-bitlen / T-prime-order、§5.3 X42–X46。
5. **member の順序 (確認済み、欠陥ではない)**: `wrapKey('jwk')` の payload の member の順序は規定されない (webcrypto-2 §14.3.11 step 14.1 とその note)。
6. **focused review (round 2 of delta 4)**: CRIT 0 / IMP 2 / MIN 5、反映した (delta 4 のまま。5 つ目の delta ではない)。**u_max 16 → 8 (IMP-1)**: 2 の値は
   有効な鍵の期待値だけを見ていた。d だけの入力の試行の構造的な上限 T·(2u_max − 1) は 16 で 1984 ≈ 770 s、8 で 960 ≈ 375 s ≤ 477 s (1 試行 0.39 s、
   入力に依らない)。B_rec を定数 T·(2u_max − 1) に、M-f を 1 試行の時間の測定 + 上限の式に改め、pkcs8 の import は sanity check に下げた (本体 D10 の
   「RNG と予算」「値」、§6 M-f、§10 (x))。IMP-2: T-prime-cap (e) (u = 32、seam ≤ 960) と X47。MIN-1: pkcs8 の `DecodeError::TooManyPrimes` /
   `PrimesTooLong` と `reconstruct_private` との共有 (D10 (a)、T-prime-bitlen (a)、T-prime-order (e))。MIN-2: 本体 B1 (ii) の pointer。MIN-3: B_rec の
   根拠を IMP-1 に結んだ。MIN-4: X48 (前検査の `≥` → `>`)。MIN-5: M-f (2) の文言。本体の行の予算のため Status・§3.1 の撤回の文・§6.1 の 2 つ目の引用を pointer にした。

**delta 5 (PM 1701)** (delta 4 を「この PR の最後の delta」とした後の**例外**。plan だけの変更):

1. **契機**: `/elidex-review` Axis 4 (`8f32d0b6`) — pkcs8 の import (`rsa/components.rs` `decode_rsa_pkcs8` の doc `:263-265`、`rsa.rs:274`) は DER の CRT の field
   (exponent1 / exponent2 / coefficient、OtherPrimeInfo の exponent / coefficient) を読まずに計算し直すので、field が合わない RSAPrivateKey を黙って受け、JWK は
   同じ不整合を DataError にする (`rsa/jwk.rs:96-102, 172-175`、`jwk_inconsistent_crt_member_is_data_error`)。base (rsa 0.9 `from_pkcs8_der`、rsa-0.9.10
   `src/encoding.rs:25-45`) も 2 素数の鍵で field を読まなかった。multi-prime の pkcs8 はこの PR で新しい。
2. **決定 (PM 1701 = 案 A。案 B = slot にして後に回す、は退けた)**: pkcs8 で CRT の field を d・素数と同じ上限 L_n で decode し、`private_crt` が計算する値と
   JWK と同じ述語 `crt_mismatch` で比べ、合わなければ DataError。根拠は webcrypto-2 pkcs8 step 6 と RFC 3447 §3.2 / §A.1.2 (本体 D7 の「CRT の整合」に引用)。
   §3.2 の「either of two representations」の読みの残りは One issue, one way が JWK と同じ側に決める。2 素数の既存の挙動も同じ述語で直る。
   `reconstruct_private` も同じ 1 本 (`private_key_from_pkcs8`) を通す (保存形は必ず通る。skip の flag は置かない)。
3. **反映**: 本体の Status、§2 I3 / I1×I8 / I3×I8 / I5×I8、§3 の pkcs8 step 6・jwk step 10 (CRT あり) の行、D1 の表 (1 行を新設)、D7 (長さの上限の 3 と d_i の注記、
   書き出しの d_i の注記、「CRT の整合」の新しい項)、D10 の「順序」、§10 (iii)。tests §5.2 T-pkcs8-crt、§5.3 X49–X51。
4. **例外であること**: delta 4 で最後とした後、PM 1701 が例外として認めた。**6 つ目の delta は、例外とする理由を先に PM に書いてから**にする。
5. **同じ commit の wording (挙動の変更なし)**: Axis 2 MIN — 本体 D1 の上限の値の出所を [evidence] から [history] に (中身は定数の借用で axes.md 2d の class D、
   段 (3) の証拠ではない)、拒否の来歴の句に [history]。Axis 5 MIN — 本体 D9 / §9 / §10 (vi) の allowlist の行番号と `rsa.rs:53-54` が base (origin/main) の
   番号であると明記。Axis 5 の FP の文言 — `#11-rsa-oaep-backend-reunify` は登録済み (PM 1583): 本体 §9 の「新規」の表を pointer にし、上の Q2 の「登録待ち」を直した。
6. **focused review (`8f32d0b6..9370f43f`): CRIT 0 / IMP 1 / MIN 8、applied** (delta 5 のまま): IMP-1 — CRT の field の上限が L_p でなく L_n であることを T-pkcs8-crt (f) の L_p + 1 の case と X52 で固定。MIN-1 — delta 5 の code の行に `@ 8f32d0b6`。
   MIN-2 — 本体の「base (origin/main)」を `a15f483d` に。MIN-3 — `reconstruct_private` も `(PrivateKey, CrtValues)` を返す (署名は捨てる)、T-pkcs8-crt (h) と X53。MIN-4 — 費用の文言 (precompute は dp / dq / qinv だけ、u > 2 の追加の仕事)。
   MIN-5 — 4 素数の鍵の d_4 / t_4 の case。MIN-6 — §A.1.2 は pkcs8 だけを定義し、JWK の `oth` の d の拒否は One issue, one way と既存の code による (RFC 7518 §6.3.2.7.2 は未確認)。MIN-7 — 本体の「精度」の (b) の比較の場所を `crt_mismatch` に。
   MIN-8 — 本体 §9 の `#11-rsa-oaep-backend-reunify` の pointer を ledger の entry の field (Owner・Re-eval・「解除の条件」) に合わせた。

**未決 (M-e の後)**: D10 の費用の上限。page が n (≤ 16384 bit) と素数の個数を選べるので、復元は VM thread を長く占有し得る。
上限 (u の上限、または復元だけの n の上限。どちらも VM-defined の拒否) が要るかを M-e の結果で決め、要るなら PM に上げる。 → **決まった (PM 1698、上の delta 3 の 5)**: 復元だけの n の上限 8192 bit。→ **訂正 (PM 1700、上の delta 4)**: 仕事を抑えるのは素数の個数の上限 u_max。
葉の判定を Miller–Rabin にして葉の試行を半分にする案 (D10 の退けた案) もその時の選択肢。

**PM 1583** (draft 2 の問い):

- Q1 (D2): Re-eval 2026-12-31 の据え置きは PM 1586 Q-B で置き換わった (slot を閉じる)。
- Q2 (D5): `#11-rsa-oaep-backend-reunify` を登録 (PM 1583 で ledger に登録済み。本体 §9)。`#11-rsa-oaep-decrypt-pure-rust-on-marvin-fix` の再開。
- Q3 (D1): 下限 1024 は保つ。根拠は Generate Key step 4 (D1 に引用)。hazmat の生成は採らない。
- 分割: 1 本のまま (preflight は SPLIT-RECOMMENDED で SPLIT-DEFAULT ではない、PM 1580 / 1583)。
