# WebCrypto の操作を in parallel にする — umbrella plan

Status: **draft 1** (2026-12-11)。base `61a8f960` (origin/main、rsa 0.10 移行 #934 の着地後)。slot `#11-webcrypto-ops-not-in-parallel` (PM 1702)、
範囲は PM 1706 (user 承認) の 5 項目。この memo は **umbrella** で、構造・境界・切り方だけを決める。実装の細部は per-PR plan が決め、
各 per-PR plan は実装前に `/elidex-plan-review` を通す (CLAUDE.md「Edge-dense work」)。次の gate: PM → architect の構造 review
(`.claude/skills/architect/SKILL.md` §4) → `/elidex-plan-review`。

根拠の段の書き方: 決定の行末に **[仕様]** / **[設計原則: <原則名>]** / **[測定]** / **[VM-defined]** を付ける。仕様が沈黙している点は
「仕様は沈黙」と書き、VM が決めた値・挙動は VM-defined と書く。既存ブラウザの振る舞い・構造はこの memo のどの決定の根拠にもしていない。

---

## §1. 問題と目的

### 1.1 欠陥

Web Cryptography API §14.3 の全メソッドは「Return promise and perform the remaining steps in parallel」を持ち、結果は
「Queue a global task on the crypto task source, given realm's global object」で渡す。elidex は操作の本体を script thread で同期に
実行してから Promise を settle している: `crates/script/elidex-js/src/vm/host/subtle_crypto/mod.rs:236` の `run_op` →
`settle_promise` (`:258`) → `resolve_promise_sync` / `reject_promise_sync`。これは **仕様に対する欠陥** で、観測できる差が 2 つある。

- (a) **停止**: 操作の間、その agent の script・timer・event がすべて止まる。最悪の入力は RSA の鍵生成で約 477 s、d だけの JWK の
  素数復元で約 291 s (`docs/plans/2026-12-rsa-0-10-migration.md` D10・§6 M-b / M-f の測定 [evidence])。
- (b) **順序**: 並行する段の失敗と成功が task でなく呼び出しの中で settle される。reaction は同じ microtask checkpoint で走り、
  §14.3 が置いた task の境界 (呼び出しと結果の間に他の task が入り得ること) が無い。

### 1.2 コードを読んで分かった、欠陥の記述に無い事実 (base `61a8f960` で自分で読んだ箇所)

- **F1. 共有 rayon pool はまだコードに無い。** `docs/design/ja/06-thread-model.md` §6.3 は Renderer に 1 つの rayon pool
  (`create_renderer_thread_pool`) を定めるが、`git grep -n 'create_renderer_thread_pool\|ThreadPoolBuilder' -- crates` は 0 件
  (対照: `git grep -n 'rayon' -- docs/design/ja/06-thread-model.md` は 20 件以上)。`Cargo.lock` の rayon は推移的依存だけ。
  この program が共有 pool の **最初の利用者** になる。
- **F2. `CryptoKey` の状態は batch をまたいで生き残らない。** `Vm::unbind` は `crypto_key_states` を clear する
  (`crates/script/elidex-js/src/vm/lifecycle.rs:490-499`)。shell は `eval` / `drain_timers` / `tick_network` をそれぞれ別の
  `with_bound` で囲む (`crates/shell/elidex-shell/src/lib.rs:309-554`、`HostDriver` の doc は bind / unbind を batch 単位と定める)。
  したがって、ある batch で得た `CryptoKey` を後の batch (timer の callback、fetch の後など) で使うと brand check
  (`crates/script/elidex-js/src/vm/host/crypto_key.rs:167-190`) が落ちる。今は同期 settle が `await` の連鎖を 1 つの checkpoint に
  畳むので見えにくいが、**結果を後の turn に渡す設計では必ず踏む**。既存の欠陥であり、この program の前提条件 (PR-0)。
- **F3. event loop の入口は 1 つではない。** `crypto.subtle` は scope の種類に依らず登録される
  (`crates/script/elidex-js/src/vm/globals.rs:483-485`、IDL は `[Exposed=(Window,Worker)]`)。turn を回す場所は少なくとも 5 つ:
  content thread (`crates/shell/elidex-shell/src/content/event_loop.rs:274`)、in-process の iframe
  (`crates/shell/elidex-shell/src/content/iframe/render.rs:137`)、iframe thread
  (`crates/shell/elidex-shell/src/content/iframe/thread.rs:104`)、dedicated worker
  (`crates/script/elidex-js/src/vm/worker_thread.rs:226-228`)、service worker の pump
  (`crates/script/elidex-js/src/vm/sw_thread.rs:466`)。(verified 2026-12-11 via
  `git grep -n 'drain_timers\|fn pump_once' -- crates/shell crates/script/elidex-js/src/vm/worker_thread.rs crates/script/elidex-js/src/vm/sw_thread.rs`)
- **F4. 完了を loop に知らせる仕組みは無い。** content thread は IPC の channel を `recv_timeout` で待ち、上限は
  `DEFAULT_POLL_INTERVAL` = 100 ms (`crates/shell/elidex-shell/src/content/mod.rs:29`)。fetch の応答は turn ごとの poll で拾われる
  (`crates/script/elidex-js/src/vm/host/fetch_tick.rs:73`)。
- **F5. 鍵と操作の入力・出力は所有データだけでできている。** `CryptoKeyData` / `KeyMaterial` は `Vec<u8>` と enum
  (`crates/api/elidex-api-crypto/src/key.rs:244-342`)、crate に `Rc` / `RefCell` は無い
  (`/usr/bin/grep -rn 'Rc<\|RefCell' crates/api/elidex-api-crypto/src` は 0 件、対照: 同じ式で `dyn ` は `rng.rs:49` ほかに当たる)。
  thread を越えるのを妨げているのは型ではなく **形**: 各 native の closure が `&mut NativeContext` を握ったまま marshal → 計算 → JS の
  値の生成を一続きに行い (`crates/script/elidex-js/src/vm/host/subtle_crypto/ops.rs:128-798`)、鍵は `ctx.vm.crypto_key_states[&id]` への
  借用で渡る。
- **F6. 同期 settle は意図された暫定だった。** `crates/api/elidex-api-crypto/src/pbkdf2.rs:44-55` は「cross-cutting ideal is
  off-main-thread async-settle for the whole vertical, not a per-op cap」と書く。この program がその ideal を実装し、その comment を消す。

### 1.3 目的 (最終形)

1. §14.3 の全メソッドが、仕様の 3 つの段 (同期の段 / 並行の段 / task の段、§2 I1) のとおりに走る。**[仕様]**
2. 並行の段は Renderer の共有 rayon pool で走り、VM の heap と ECS には触れない。結果は所有権の移動で agent の event loop に戻り、
   task として Promise を settle する。**[設計原則: Concurrency by ownership and phases]**
3. 文書の破棄・worker の終了・batch の境界での扱いが決まっている (§4 U-D6)。
4. u_max と d だけの復元の n の上限が、停止の番人ではなく資源の上限として、elidex の測定で根拠づけ直される (§5 PR-4)。

### 1.4 位置

- 至上命題との関係: 「script thread が唯一の owner、CPU の仕事は所有権を渡して共有 pool へ、結果は phase の決まった場所で受け取る」
  という *Concurrency by ownership and phases* を、Web API の操作で初めて端から端まで通す。lock を 1 つも足さずに済むことが、
  ECS-native な ownership の設計が script の非同期 API にも及ぶことの検証になる。
- 終了条件 (PM 118) との関係: core の supported surface の仕様に対する欠陥の解消。B1 (agent-scoped World) を前提にしない
  (§4 U-D6 の L3 だけが B1 の受け手に乗る)。未着地の前提は無い (rsa 0.10 は #934 で着地済み)。

---

## §2. 同時に満たす不変条件と交点 (edge-dense)

| # | 不変条件 |
|---|---|
| I1 | **段の分割**: 各メソッドは S (同期: 引数の変換・normalize・byte の copy・Promise の生成。失敗は rejected promise を返す)、P (並行: 鍵の name / usage / extractable の検査・操作・事後検査)、T (task: realm での値の生成と resolve / reject) の 3 段。境界はメソッドごとに仕様の step 番号で決まる (§3) |
| I2 | **単一の owner**: VM の heap・`HostData`・ECS に触れるのは、その agent の event loop の thread だけ。pool の thread は job が所有する入力だけを読む |
| I3 | **Promise の同一性と root**: 呼び出しが返した Promise を T が settle する。P の間、Promise は GC の root |
| I4 | **鍵の寿命と不変性**: `CryptoKey` の状態は文書の寿命。job は呼び出し時点の鍵を共有参照で持ち、wrapper が GC されても P は完走できる |
| I5 | **task の順序**: P の後の settle は必ず task。task の後に microtask checkpoint。S の失敗は task を経ない |
| I6 | **寿命と取り消し**: batch の境界では何も失わない。文書の破棄・worker の終了の後は settle しない。取り消された job は CPU を使い続けない |
| I7 | **資源**: 共有 pool を page が占有できない。上限 (同時実行数、u_max、n の上限) は資源の量で根拠づける |
| I8 | **error の写像**: P の失敗は engine-independent な `AlgorithmError` のまま thread を越え、DOMException は T で realm の中に作る。job の panic は process を落とさない |
| I9 | **entropy の所有**: 乱数はこれまでどおり VM の `fill_random` seam から来る (rsa 移行 plan の I2)。seam は pool の thread で呼ばれる |

交点 (1 行 = 1 つの機構の決定。per-PR plan はこの行を具体の list / key / loop に落とす):

- **I1×I2**: S の終わりで、P が読むものをすべて所有データの job に詰め切る (`JsValue` / `ObjectId` を job に入れない)。T が要る VM 側の
  情報 (Promise、出力の形) は VM 側の表に残し、job の id で引く。
- **I1×I4**: 仕様は鍵の internal slot を P の中で読むが、slot を変える API は無いので、S の終わりの snapshot と等価。snapshot は
  `Arc` の共有で、秘密の copy を増やさない (§4 U-D3)。
- **I1×I5**: S の失敗 (normalize、IDL の変換、brand check) は今と同じ rejected promise。P の失敗と成功だけが task になる。
  「どの失敗がどちらか」はメソッドごとの step 番号で固定する (§3)。
- **I1×I8**: P の事後検査 (generateKey step 9 の SyntaxError 等) は crate の中 = P。T は変換だけで、失敗しない設計にする
  (T で起き得る失敗 = 割り当ての失敗の扱いは PR-2 の plan)。
- **I2×I3**: in-flight の表 (job id → Promise) は VM の side-store。pool の thread は id だけを持ち帰る。表は per-VM identity handle
  を持ち、entity の事実でもないので component にしない (Side-store→component 判定ルールの対象外)。
- **I2×I5**: 完了は channel で agent の loop に移り、loop の決まった場所で `PendingTask` になる。pool の thread からの settle、
  task の途中での settle、描画の window の中での settle は無い。
- **I2×I9**: seam の closure は `Send`。今の実体は OS の CSPRNG を呼ぶ関数 (`ops.rs:39`) で thread に依らない。draw の予算の
  adapter (rsa plan D2) は job の中で作る。
- **I3×I6**: 文書の破棄で表を空にする = root を外す。以後に届いた完了は id が表に無いので捨てる。receiver を落とすので、
  pool 側の送信は失敗して結果はそこで drop される。
- **I3×I5**: 同じ Promise への settle は 1 回。完了は job ごとに必ず 1 つ届く (panic と取り消しを含む、I8) か、文書ごと捨てられるか。
  「届かないまま pending が残る」経路を作らない。
- **I4×I6**: `CryptoKey` の状態と in-flight の表は同じ寿命の class (文書)。`Vm::unbind` では消さず、`teardown_document` で消す。
  T で作った `CryptoKey` が次の batch で生きていること (F2) がこの交点。
- **I4×I7**: job が鍵を `Arc` で持つので、同じ鍵への N 個の並行操作で秘密の copy は増えない。入力 byte の copy は仕様の step
  (「getting a copy of the bytes」) そのもので、page が増やせる memory は今と同じ式。
- **I5×I6**: 文書が fully active でない間の task は走らない (HTML §8.1.7.1 の runnable)。これは task queue 全体の性質で、
  crypto の task に固有の gate は置かない (§4 U-D6 の L3)。
- **I6×I7**: 取り消しは協調的。検査点は job の開始、seam の draw、長い loop の区切り。取り消しから停止までの時間の上限が、
  資源の上限 (I7) の一部になる (PR-3 が測る)。
- **I6×I8**: 取り消された job の結果は「取り消し」として pool 側で捨てる。JS に見える error にはしない (settle しないのが仕様)。
- **I7×I8**: 上限を超えた入力の error (NotSupportedError) は今と同じく crate が返す。同時実行数の上限を超えた呼び出しは error に
  せず待たせる (仕様に対応する error が無い)。
- **I7×I9**: 鍵生成と復元の停止性は draw の予算で保たれたまま (rsa plan I4)。thread を移しても予算の数え方は変わらない。

---

## §3. Spec coverage map

引用は 2026-12-11 に `.claude/tools/webref` で引いた (`heading webcrypto 14`、`body webcrypto subtlecrypto-interface`、
`body html queuing-tasks`、`body html destroying-documents`、`body html definitions-3`、`body html parallelism`、
`body webcrypto security-implementers`、`dfn html 'terminate a worker'`)。

「in parallel」を持つメソッドは §14.3.1〜§14.3.12 の 12 個すべて (verified 2026-12-11 via
`.claude/tools/webref body webcrypto subtlecrypto-interface | grep -c 'Return promise and perform the remaining steps in parallel'` = 12。
elidex の native も 12 個: `mod.rs:115` の `methods: [(_, NativeFn); 12]`)。

Step 欄は「S の最後 / P の範囲 / T の範囲」を仕様の step 番号で書く。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web Cryptography API §14.2 Task Source | — | crypto task source の定義。応答の順序は要求しない (Note) | `PendingTask` の新しい variant (PR-2)。task source ごとの queue は作らない (U-D4) | ✓ | no |
| Web Cryptography API §14.3.1 The encrypt method | S 1–7 / P 8–11 / T 12–14 | P: name 不一致・usage 無し → InvalidAccessError、操作の失敗 | `native_subtle_crypto_encrypt` → job | ✓ | yes |
| Web Cryptography API §14.3.2 The decrypt method | S 1–7 / P 8–11 / T 12–14 | encrypt と同形 | `native_subtle_crypto_decrypt` → job | ✓ | yes |
| Web Cryptography API §14.3.3 The sign method | S 1–7 / P 8–11 / T 12–14 | encrypt と同形 (usage は sign) | `native_subtle_crypto_sign` → job | ✓ | yes |
| Web Cryptography API §14.3.4 The verify method | S 1–8 / P 9–12 / T 13– | T は boolean で resolve | `native_subtle_crypto_verify` → job | ✓ | yes |
| Web Cryptography API §14.3.5 The digest method | S 1–7 / P 8–9 / T 10– | 鍵なし | `native_subtle_crypto_digest` → job | ✓ | yes |
| Web Cryptography API §14.3.6 The generateKey method | S 1–6 / P 7–9 / T 10–12 | P step 9: usages が空 → SyntaxError (単一の鍵 / 鍵の対) | `native_subtle_crypto_generate_key` → job。T で `CryptoKey` / `CryptoKeyPair` を作る | ✓ | yes |
| Web Cryptography API §14.3.7 The deriveKey method | S 1–10 / P 11–19 / T 20–22 | S で normalize を 3 回 (deriveBits / importKey / get key length) | `native_subtle_crypto_derive_key` → job | ✓ | yes |
| Web Cryptography API §14.3.8 The deriveBits method | S 1–6 / P 7–10 / T 11– | length が null の枝を含む | `native_subtle_crypto_derive_bits` → job | ✓ | yes |
| Web Cryptography API §14.3.9 The importKey method | S 1–7 / P 8–12 / T 13–15 | S step 4: format = jwk とそれ以外 (TypeError は S)。P: import の失敗、usages が空 → SyntaxError | `native_subtle_crypto_import_key` → job。JWK の marshal は S | ✓ | yes |
| Web Cryptography API §14.3.10 The exportKey method | S 1–4 / P 5–8 / T 9–11 | S に normalize が無い。T step 10: jwk → object / それ以外 → ArrayBuffer | `native_subtle_crypto_export_key` → job。JWK の object は T で作る | ✓ | yes |
| Web Cryptography API §14.3.11 The wrapKey method | S 1–7 / P 8–15 / T 16–18 | S step 2–4: wrapKey → encrypt の fallback。P step 14: jwk の JSON 化 (新しい global の文脈 = crate の中) | `native_subtle_crypto_wrap_key` → job | ✓ | yes |
| Web Cryptography API §14.3.12 The unwrapKey method | S 1–10 / P 11–19 / T 20– | wrapKey の逆。P: 復号・JSON の parse・import・事後検査 | `native_subtle_crypto_unwrap_key` → job | ✓ | yes |
| Web Cryptography API §14.4 Exceptions | — | error は「relevant realm of this」に属する | DOMException への写像は T (`algorithm_error_to_vm`) | ✓ | no |
| Web Cryptography API §6.1 Security considerations for implementers | — | 「limiting the amount of operations an implementation performs concurrently」を許す | 同時実行数の上限 (PR-3)、u_max / n の上限 (PR-4) | ✓ | yes |
| WHATWG HTML §2.1.1 Parallelism | — | in parallel の機構は仕様が定めない | 共有 rayon pool (U-D2) | ✓ | no |
| WHATWG HTML §8.1.7.1 Definitions | — | task は document が null か fully active の時だけ runnable。task source は queue に coalesce してよい | 既存の単一の queue (`pending_tasks`) | ✓ | no |
| WHATWG HTML §8.1.7.2 Queuing tasks | queue a global task 1–3 | global が Window → task の document = associated Document / それ以外 → null | settle の task の document (U-D6) | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | 2.1–2.6 と task の後の checkpoint | 最初の runnable な task を 1 つ実行 | `drain_tasks` (既存。task ごとに checkpoint) | ✓ | no |
| WHATWG HTML §7.5.10 Destroying documents | destroy a document step 5 | その document の task を走らせずに取り除く | `teardown_document` で表と queue の crypto task を捨てる (U-D6 の L2) | ✓ | no |
| WHATWG HTML §7.3.3 Fully active documents | — | fully active の定義 | 既存の述語 `window_has_fully_active_document` (単一文書 model では常に真) | ✓ | no |
| WHATWG HTML §10.2.4 Processing model | terminate a worker | worker の終了で task は捨てられる | worker VM の drop で取り消し (U-D6 の L4) | ✓ | no |

**Breadth**: K=2 specs、M=22 entries (verified 2026-12-11 via `python3 .claude/skills/elidex-plan-review/preflight.py` の total entries)。
**Split decision**: M≥20 → 分割推奨。この memo は umbrella で、§5 の 5 PR に分割する (単一 PR の主張はしない)。

verify・digest・deriveBits・unwrapKey の T の最後の step 番号は PR-1 の plan が `webref body` で引き直して埋める (この表では範囲の
始まりだけを確かめた)。

### §3.1 User-input touch audit

- page が選ぶ入力で費用が動くもの: RSA の modulusLength と publicExponent (generateKey)、d だけの JWK の n と素数の個数 (importKey)、
  PBKDF2 の iterations と length、digest / encrypt / sign の data の長さ、同時に出す呼び出しの数。前 4 つは今は script thread の停止、
  移した後は pool の worker の占有になる (I7)。最後の 1 つは移した後に初めて「並行」になる (今は直列) — 同時実行数の上限が要る理由。
- 隣接する既存の面: (i) F2 の `Vm::unbind` での鍵の clear (PR-0 が直す)。(ii) `CryptoKey` の structured clone
  (`crates/script/elidex-js/src/vm/host/structured_clone.rs:772` の `.cloned()`) は鍵の状態の型が `Arc` になると共有に変わる — 露出の増減なし
  (鍵は不変)。(iii) fetch の完了が poll で拾われること (F4) は変えない。crypto の完了の起こし方は PR-2 が決める (U-D5)。

---

## §4. 構造の決定

- **U-D1. 全メソッドを 1 つの形で移す。** 12 個すべてが同じ S / P / T の harness を通り、同期に settle する経路を残さない。pool が
  無い時に inline で走らせる fallback も置かない。**[仕様 (12 個すべてが in parallel)。設計原則: One issue, one way]**
- **U-D2. 並行の段は Renderer の共有 rayon pool で走る。** design doc §6.3 が定める 1 つの pool を、この program が初めて実体にする
  (F1)。crypto 専用の pool・thread は作らない。job は `spawn` で投げ、script thread は待たず参加もしない (§6.3.3 の「main thread が
  参加する」形は phase の中の並列 (style / layout) のもので、event loop と並んで走る仕事には当てない)。pool の置き場所は未決 (§7 Q1)。
  **[設計原則: Concurrency by ownership and phases (Thread pool は重複させない)。機構そのものは仕様が定めない (HTML §2.1.1)]**
- **U-D3. P は engine-independent な job。** `elidex-api-crypto` に、P の入力を所有データで持つ型 `CryptoJob` (NEW) と結果の型
  `CryptoOutcome` (NEW) を置く。どちらも `Send`。host の native は S (marshal と normalize) で job を作り、T で outcome を JS の値に
  変える。P の中身 (鍵の検査・操作・事後検査) は今の `ops::*` を job から呼ぶ形に寄せ、host に algorithm を書かない。鍵は
  `Arc<CryptoKeyData>` で job に渡す (`crypto_key_states` の値の型を変える)。**[設計原則: Layering mandate、Security by structure
  (秘密の copy を増やさない)]**
- **U-D4. 結果は既存の task queue で settle する。** 完了は VM ごとの channel を所有権の移動で渡り、agent の loop が決まった 1 か所で
  受け取って `PendingTask` の新しい variant に載せ、既存の `drain_tasks` が T を実行する (task の後の microtask checkpoint は既存)。
  crypto task source に専用の queue は作らない — HTML §8.1.7.1 は task source を queue に coalesce することを許し、§14.2 は応答の
  順序を要求しない。完了が届いた順に queue に入る。**[仕様。「VM の非同期の引き渡しは 1 つの model」は設計原則: One issue, one way
  (`pending_tasks.rs` の `CacheDeliver` の doc と同じ線)]**
- **U-D5. ScriptSession と phase の境界。** crypto の操作は ECS を読まず書かない。したがって ScriptSession の操作ではなく、
  MutationRecord・版・寿命の効果を生まない (ScriptSession を通す対象ではないことをここで明示する)。Promise の settle は VM の中の事で、
  起きる場所は **agent の event loop の task の phase だけ**。loop への入口は F3 の 5 か所すべてが同じ 1 つの VM の step
  (`VmInner::drain_parallel_completions` (NEW)) を通る。`HostDriver` の面をどう変えるか (新しい method か、`tick_network` の役割の
  整理か) と、完了が loop を起こす仕組みは PR-2 の plan が決める。制約: 入口は 1 つ、poll 用の新しい定数を足さない、完了は待たずに
  loop を起こす (§7 Q2)。**[設計原則: ScriptSession as the sole Script↔ECS boundary、Concurrency by ownership and phases]**
- **U-D6. 寿命と取り消し。**
  - **L1 batch の境界 (`Vm::unbind`)**: 何も取り消さない。in-flight の表と `CryptoKey` の状態は文書の寿命の class
    (`lifecycle.rs:405-430` の taxonomy の 2) で、`Vm::unbind` をまたぐ。**[設計原則: 設計優先 (既存の taxonomy に載せる)。仕様: CryptoKey は
    参照がある限り使える object]**
  - **L2 文書の破棄 (`teardown_document`)**: Promise は settle しない。表を空にし、queue に入った crypto の task を捨て、channel の
    receiver を落とす。以後に終わった job の結果は pool 側で drop される。**[仕様: HTML §7.5.10 destroy a document step 5]**
    あわせて job に取り消しを知らせる。並行の仕事を止めるかどうかに仕様は沈黙 — 結果が観測されない仕事に共有 pool を使わせない
    ために止める。**[VM-defined。設計原則: Concurrency by ownership (pool は共有資源)]**
  - **L3 fully active でない文書**: task は runnable でないので queue に残り、fully active に戻れば走る。並行の仕事は止めない
    (結果はまだ観測され得る)。**[仕様: HTML §8.1.7.1]** elidex は単一文書 model で、述語は常に真 (`window.rs:748-761`)。runnable の
    gate は task queue 全体の性質なので crypto の task には固有の gate を置かず、queue の gate は agent-scoped World の実装
    (`docs/plans/2026-06-agent-scoped-ecsdom-world.md` §5 req 5、`#11-browsing-context-state-ecs-components` を畳んだ先) が持つ。
    crypto の task は通常の `PendingTask` なので、その gate が入った時に追加の作業なしで従う。
  - **L4 worker の終了**: worker の VM の drop が L2 と同じ処理 (取り消しと receiver の drop) を行う。**[仕様: HTML §10.2.4 terminate a worker]**
  - **L5 取り消しの形**: 協調的。job は開始時・seam の draw のたび・長い loop の区切りで取り消しを読む。検査点の一覧と、取り消しから
    停止までの時間の上限は PR-3 が測って決める。**[VM-defined]**
- **U-D7. panic と取りこぼし。** job の panic は pool の thread で捕まえ、OperationError の outcome として届ける (process を落とさない。
  page content から届く release の abort を作らない)。job は完了を必ず 1 つ送る。**[VM-defined。設計原則: Ideal over pragmatic]**
- **U-D8. 上限の役割。** 移した後の u_max・d だけの復元の n の上限 (8192)・同時実行数の上限は、どれも「共有 pool の資源の上限」で、
  置いてよい根拠は Web Cryptography API §6.1。値は elidex の測定で決める (PR-3 / PR-4)。PR-4 の着地まで今の値は変えない (資源の上限と
  しても安全側)。**[上限を置いてよいこと: 仕様 (§6.1)。上限が要ること: 設計原則 (Concurrency by ownership)。値: 測定、VM-defined]**

ECS-native check: 足す状態は (1) in-flight の表 — VM の `ObjectId` を持ち entity の事実でない → VM の side-store が正、(2) job と
outcome — 所有権が thread を移る値で、共有されない、(3) 取り消しの flag — 一方向の `AtomicBool` で、データを守る lock ではない。
observer registry・callback の登録・共有の可変状態は足さない。OO の「worker に callback を渡し、終わったら呼び戻す」を
「job を渡し、完了を queue で受け、loop の phase で読む」に置き換えている (callback → event queue)。

---

## §5. PR の切り方

順序は PR-0 → PR-1 → PR-2 → PR-3 → PR-4。各 PR は自分の plan memo を持ち、実装前に `/elidex-plan-review` を通す。

| PR | 範囲 (1 行) | 不変条件の軸 | 依存 | 主な場所 |
|---|---|---|---|---|
| PR-0 | `CryptoKey` の状態を文書の寿命にする (F2 の修正) | I4×I6 | なし | `vm/lifecycle.rs`、`vm/host/crypto_key.rs` |
| PR-1 | 12 メソッドを S / P / T に分け、P を `CryptoJob` にする (実行はまだ同じ thread で inline、settle は今と同じ) | I1、I8、I9 | PR-0 | `elidex-api-crypto` (job と outcome)、`vm/host/subtle_crypto/` |
| PR-2 | 共有 pool・完了の channel・task での settle・5 つの loop への接続・破棄時の安全 (L1 / L2 / L4 の表と receiver)。12 メソッドを同時に切り替える | I2、I3、I5、I6 (構造の部分) | PR-1、§7 Q1 | pool の置き場所、`vm/host/subtle_crypto/mod.rs`、`vm/host/pending_tasks.rs`、shell と worker / SW の loop |
| PR-3 | 協調的な取り消し (L5) と同時実行数の上限 | I6×I7 | PR-2 | `elidex-api-crypto` (検査点)、executor |
| PR-4 | u_max と d だけの復元の n の上限を資源の上限として測り直し、値と根拠を決める | I7 | PR-3 | `elidex-api-crypto/src/rsa/`、rsa 移行 plan の D10 の記述 |

切り方の理由:

- **PR-1 と PR-2 を分ける**: PR-1 は振る舞いを変えない組み替えで、既存の test がそのまま守る。段の境界 (どの失敗が S でどれが P か) を
  thread の移動と切り離して review できる。PR-1 の後の状態は strangler ではない — 12 個すべてが同じ harness を通り、実行の場所が
  1 か所 (inline) なだけ。PR-2 はその 1 か所を差し替える。
- **pool を PR-2 に入れる**: 利用者の無い pool は dead code になる (設計優先)。pool の crate を独立の commit にするかは PR-2 の plan。
- **PR-2 に L1 / L2 / L4 の構造を入れる**: 破棄の後に届いた完了が settle しないことは安全の条件で、切り替えと同時でなければならない。
  PR-3 に送るのは「CPU を止める」部分だけ。PR-2 の時点で取り消された job は走り切って結果が捨てられる (上限は今の u_max と 8192 が
  抑えている)。
- **PR-4 を最後に置く**: 測る対象 (取り消しまでの時間、上限つきの pool の占有) が PR-3 で初めて存在する。

各 per-PR plan が決めること:

- **PR-0**: `crypto_key_states` と `crypto_key_js_cache` を clear する場所 (`teardown_document`)。「次の bind に秘密を持ち越さない」
  という今の comment の意図を文書の境界で保つこと。worker VM と SW VM での同じ寿命。`crypto_key.rs:167` の brand check の doc。
  test: bind → 鍵を得る → unbind → bind → その鍵で sign (今は落ちる)。`Vm::new()` だけの test は unbind が no-op なので、bind を伴う
  harness で書く (fixture は実物の形)。
- **PR-1**: メソッドごとの S / P / T の step の表 (§3 を step 単位に展開)。`CryptoJob` / `CryptoOutcome` の variant、`Send` の静的な
  assert、seam の型 (`FnMut + Send`)、鍵の `Arc` 化と structured clone への波及。wrapKey / unwrapKey の fallback の normalize が S に
  残ること。`ops.rs` (798 行) と crate の `ops.rs` の分割の要否 (1000-line の規則)。`pbkdf2.rs:44-55` の comment の扱い。
- **PR-2**: pool の置き場所と初期化 (§7 Q1)、VM が executor を得る経路 (`Vm::new()` を含む。inline の fallback は置かない)、
  完了の channel と起こし方 (§7 Q2)、`PendingTask` の variant と GC の root (`gc/roots.rs`)、in-flight の表の key、5 つの loop の
  どこで `drain_parallel_completions` を呼ぶか (dedicated worker の loop は今 `drain_tasks` を直接は呼ばない — `worker_thread.rs:226-228`)、
  `teardown_document` と worker の drop での処理、SW の `pump_lifetime` の待ち方、panic の捕捉 (U-D7)、test の決定的な executor、
  既存の crypto test の harness の変更 (下)。design doc `docs/design/ja/06-thread-model.md` §6.3.2 と en の同じ節・
  `docs/architecture/script.md` の更新。
- **PR-3**: 取り消しの検査点の一覧 (seam の draw、PBKDF2 の反復、大きな data の digest / cipher)、検査点ごとの最大間隔の測定、
  同時実行数の上限の単位 (VM ごとか process ごとか) と値、上限を超えた呼び出しの待ち行列 (error にしない、I7×I8)、style / layout が
  pool を使い始めた時に上限を見直す条件。
- **PR-4**: 下の「上限の再評価」。

### test の方針 (Supported-surface testing)

- **engine-independent** (`elidex-api-crypto`): job の実行 = 今の `ops` の test を job 経由に向け直す。`Send` の assert。取り消しの
  検査点 (seam が取り消しを返すと job が止まる)。
- **VM、決定的に**: 時計にも thread の速さにも依らない。settle は loop が完了を drain した時にしか起きないので、「呼び出しの後、
  microtask checkpoint と `drain_tasks` を済ませても pending」は実 pool でも決定的に書ける。job の開始と完了の時点を test が握るために、
  PR-2 は **手で進める executor** (job を溜め、test が 1 つずつ走らせる) を用意する。これで次を固定する:
  (1) 2 つの完了の間に microtask checkpoint が入る (1 つ目の reaction が 2 つ目の settle より先)。(2) S の失敗は task を待たずに reject
  される (同じ checkpoint で reaction が走る)。(3) 呼び出し → `teardown_document` → job を走らせる、で Promise は pending のまま、
  task は queue に無く、取り消しが立っている。(4) 呼び出し → unbind → bind → 完了、で settle され、得た鍵が使える (PR-0 との交点)。
  (5) job の panic が OperationError の reject になる。
- **loop ごと**: F3 の 5 つの入口それぞれで、完了が次の turn に settle されることを 1 本ずつ (shell は `pump_turn` を 1 turn ずつ回す
  既存の形)。
- **既存の test**: `crates/script/elidex-js/src/vm/tests/tests_crypto/` は `eval` の直後に結果を読む形で、`crypto.subtle` の出現は
  elidex-js 全体で 322 行 (verified 2026-12-11 via `git grep -c 'crypto\.subtle' -- crates/script/elidex-js` の合計)。共有の helper
  (`tests_crypto/mod.rs` の `eval_*`) に「in-flight が 0 になるまで完了を待って drain する」step を入れて吸収する。待ちは channel の
  受信で、sleep と timeout の assert を使わない。
- **WPT**: `crates/tools/elidex-wpt` は WebCryptoAPI の subset を宣言していない (`git grep -n 'subtle' -- crates/tools/elidex-wpt` は
  0 件、対照: `git grep -c 'wpt' -- crates/tools/elidex-wpt` は当たる)。この program は subset を足さない。守るのは上の unit / VM / loop の
  test。

### 上限の再評価 (PM 1706 の 5、PR-4)

今の根拠 (`docs/plans/2026-12-rsa-0-10-migration.md`): 上限が要る理由は「VM thread は 1 つで、script が大きさを選ぶ仕事を走らせると
DoS になる」(D1、D10「復元の上限」PM 1698、「素数の個数の上限」PM 1700)。値は、d だけの復元 8192 bit が 2 素数で約 50 s (M-e)、
u_max = 8 での構造上の上限 960 試行 × 0.3030 s = 290.8 s が生成の最悪 477 s 以下 (M-f) — つまり **「既に許している停止より長く
止めない」** という比較で決めている。

PR-2 / PR-3 の後はこの比較の前提 (停止) が無くなる。PR-4 は次を測って、値を保つ・上げる・外すのどれかを決める:

1. job 1 つが pool の worker 1 本を占める時間の最悪 (今の M-b / M-e / M-f の値は [evidence] として使える。16384 bit の d だけの復元と、
   u_max より大きい u は測り直す)。
2. 取り消しから停止までの時間の最悪 (PR-3 の検査点。復元は 1 試行 ≈ 0.30 s が単位になる見込み — 測る)。
3. 同時実行数の上限のもとで page が占有できる worker・時間 (worker の本数 × 1 の最悪)。

判定の基準はこの umbrella が決める: 上限は「取り消せる job 1 つが共有 pool の worker を占める量」で根拠づけ、他の実装の定数や
「生成の最悪より短い」という相対の比較では根拠づけない。error の種類 (NotSupportedError) と検査の位置は、値を外さない限り変えない。
rsa 移行 plan の D10 の該当の記述は PR-4 が改訂する。生成の上限 8192 と import の上限 16384 の値の導き直しは既存の
`#11-core-browser-parity-deviations` group (h) が持っており、PR-4 に含めるかは未決 (§7 Q4)。

---

## §6. Risks

- **PR-2 が大きい**: pool の導入・5 つの loop・12 メソッドの切り替え・test の harness が 1 つの PR に入る。PR-1 で段の分割を先に
  済ませること、切り替えが harness の 1 か所であることで抑える。PR-2 の plan-review で M≥20 なら、pool の crate を prereq の commit に
  切る (利用者と同じ PR の中で)。
- **pool の占有**: PR-2 と PR-3 の間は、同時実行数の上限が無いまま並行になる (今は直列)。page は worker の本数だけ長い job を
  並べられる。pool の利用者が crypto だけの間は他の仕事を止めないが、PR-3 を PR-2 の直後に置く。style / layout が pool を使い始める
  前に PR-3 が着地していること (architect の依存の順序に 1 行)。
- **終了時**: 長い job が走っている間の process の終了。PR-3 までは取り消しが効かないので、pool の drop が job を待たないことを
  PR-2 の plan が確かめる (rayon の挙動を測る)。
- **時刻に依る test**: 負荷で落ちる assert を作らない (手で進める executor と channel の待ち)。
- **秘密の所在**: 鍵の素材が pool の thread の stack / heap を通る。zeroize は今の crate に無く
  (`/usr/bin/grep -rn -i 'zeroiz' crates/api/elidex-api-crypto/src` は 0 件、対照は F5 と同じ)、この program は方針を変えない。copy の
  数は `Arc` で増やさない (U-D3)。
- **観測できる変化**: `await crypto.subtle.*` の間に timer や他の task が入るようになる。仕様が許す変化 (§14.2 の Note) で、
  既存の test のうち順序に依るものは PR-2 が洗い出す。

---

## §7. PM への問い

- **Q1. 共有 pool の置き場所と持ち主。** 選択肢: (A) `crates/core` に小さな crate を新設し、shell が作って engine に install する
  (`install_network_handle` と同じ形)。(B) `elidex-plugin` に置く。(C) `elidex-js` の中に置く。推奨は **(A)**: pool は style / layout /
  decode と共有するもの (design doc §6.3) で script の crate のものではなく (C を棄却 — *Thread pool は重複させない* に反する形に
  育つ)、plugin の型の crate に実行時の資源を混ぜない (B を棄却)。決める原則は *Concurrency by ownership and phases*。分野をまたぐ
  資源の持ち主なので architect の R2 に当たると考える。
- **Q2. 完了が loop を起こす仕組み。** 選択肢: (A) loop が IPC の channel と完了の channel の両方を待つ。(B) 既存の poll (最大 100 ms、
  F4) に乗せる。(C) job の実行中だけ待ち時間を縮める。推奨は **(A)**: (B) は結果を最大 100 ms 遅らせ、(C) は poll の定数を増やす
  近道。決める原則は *Ideal over pragmatic* と *Concurrency by ownership* (readiness は runtime の境界に寄せる)。fetch の完了が同じ
  poll に乗っていること (F4) はこの program の範囲外で、同じ仕組みに寄せるかは別の判断。
- **Q3. slot を閉じる時点。** 選択肢: (A) PR-2 の着地で `#11-webcrypto-ops-not-in-parallel` を閉じ、PR-3 / PR-4 に新しい slot を
  立てる。(B) PR-4 の着地まで開けておく。推奨は **(B)**: 欠陥の記述 (同期実行) は PR-2 で消えるが、PM 1706 の範囲 3 と 5 は PR-3 /
  PR-4 で、slot を 1 つのままにすれば受け手が増えない。決める原則は *TODO 先送り禁止* (受け手の明示)。
- **Q4. PR-4 に生成の上限 8192 と import の上限 16384 の導き直しを含めるか。** 選択肢: (A) 含める (同じ測定の道具、同じ基準)。
  (B) 含めず `#11-core-browser-parity-deviations` group (h) に残す。推奨は **(A)**: 同じ種類の上限を 2 つの基準で根拠づけない
  (*One issue, one way*)。ただし PM 1706 の範囲 5 は u_max と 8192 (復元) だけを名指すので、範囲の追加として確認が要る。
- **Q5. PR-0 の扱い。** F2 は欠陥の記述に無い既存の欠陥。選択肢: (A) この umbrella の PR-0。(B) 別の slot で先に直す。推奨は **(A)**:
  PR-2 の前提で、交点 (I4×I6) がこの program の不変条件。

---

## §8. 棄却した案

- **crypto 専用の thread / pool**: *Thread pool は重複させない* に反する。
- **重い操作 (RSA) だけを移す**: 仕様は 12 個すべてに in parallel を課す。同期と非同期の 2 つの形が残る strangler。
- **script thread で時間を切って少しずつ進める**: thread を譲るだけで in parallel ではなく、全 algorithm を中断可能に書き直す費用が
  かかり、pool を使う設計原則にも合わない。
- **pool の thread から直接 settle する (VM を lock で共有)**: 単一の owner を壊す。
- **microtask で settle する**: 仕様は global task を queue する。task の境界が消える。
- **tokio の blocking 用の thread に載せる**: CPU の仕事は rayon、I/O は runtime という分担に反する。
- **操作ごとに thread を起こす**: 本数に上限が無く、pool の重複。
- **executor が無い時は inline で実行する fallback**: 2 つ目の経路。test は手で進める executor で足りる。
- **crypto task source 専用の queue**: 仕様が求めない。既存の queue は 1 本で、task source ごとの queue を足すのは別の設計。
- **上限 (u_max、8192) を今すぐ外す**: 取り消しと同時実行数の上限が入るまでは、上限が pool の占有を抑える唯一のもの。

---

## §9. 確かめていない事実 (per-PR plan の前に scout に回す問い)

1. `teardown_document` は今 `pending_tasks` と timer を空にしているか (L2 で crypto の task だけを捨てる処理が要るか、queue ごと
   捨てられているか)。
2. dedicated worker の loop で、timer が 1 つも無い時に `PendingTask` が drain される経路があるか (`worker_thread.rs:226-228` は
   `drain_tasks` を直接は呼ばない)。
3. `Cargo.lock` で rayon に依存している crate はどれか (共有 pool と rayon の global pool が 2 つ並ばないことの確認)。
4. shell の各 `with_bound` が `Vm::unbind` まで届くこと (F2 は `lib.rs` の呼び出しと `HostDriver` の doc から読んだ。実行での確認は
   PR-0 の test が行う)。
5. `Vm::install_network_handle` のように、実行中に差し替わる host の資源が他にあり、executor の install と順序の関係を持つか。
