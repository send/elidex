# WebCrypto の操作を in parallel にする — umbrella plan

Status: **draft 3: PM 1711** (2026-12-11)。base `61a8f960` (origin/main、rsa 0.10 移行 #934 の着地後)。slot `#11-webcrypto-ops-not-in-parallel` (PM 1702)、
範囲は PM 1706 (user 承認) の 5 項目。この memo は **umbrella** で、構造・境界・切り方だけを決める。実装の細部は per-PR plan が決め、
各 per-PR plan は実装前に `/elidex-plan-review` を通す (CLAUDE.md「Edge-dense work」)。次の gate: architect の差分の再 review
(`.claude/skills/architect/SKILL.md` §4) → `/elidex-plan-review`。

draft 1 (`b88ffc18`) からの変更 (切り方・順序・最終形は変えていない。architect の構造 review r1 = REVISE、切り直しなし):

- **architect r1 の R-1〜R-5 と追加の 4 行を反映。** 共有 pool の置き場所と持ち主 (旧 Q1 → U-D2)、完了で loop を起こす仕組み (旧 Q2 → U-D5)、
  同時実行数の上限の単位 (I7・U-D8)、PR-2 が直す設計文書の一覧 (§5)、in-process の iframe の drain の条件 (§5 PR-2)、in-flight の表と
  例外 (a) の区別 (§2 I2×I3)、文書が変わる経路の問い (§9 の 6)、§3 の T の step 番号の空欄の行き先 (§3)。
- **PM 1707**: slot は最後の PR の着地まで開けておく (旧 Q3)。PR-4 は生成の上限 8192 と import の上限 16384 も導き直す (旧 Q4)。
  PR-0 はこの umbrella の最初の PR (旧 Q5)。
- **PM 1708**: fetch の完了の poll に別の slot は立てず、**PR-5** を足す (architect R-4 の受け手)。PR-3 は PR-2 の直後。
- **PM 1709**: dedicated worker の loop が `drain_tasks` を呼ばない欠陥は、この umbrella の外の小さな PR が PR-0 の前に直す。
  `teardown_document` が guard なしで bind する slot の受け手は PR-0。
- **PM 1710**: wasm の storage が bracket をまたいで失われる欠陥 (F2 の兄弟) の受け手も PR-0。PR-0 の条件 4 つ (§5 PR-0)。
- **scout の結果** (§9 の 1〜5 を解消、§1.2 の F2・F3・F7〜F9 と各 PR に反映)。

draft 3 (draft 2 `9c3b3648` = architect PASS からの変更。切り方・順序・最終形は変えていない):

- **PM 1711**: §7 Q6 は (A)。PR-2 は破棄された document の task を **すべての** task queue から捨てる (Cache / IDB / FileReader の
  完了を含む)。`timer_queue` も PR-2 の範囲に入り、同じ破棄の処理で捨てる (別の slot は立てない)。PR-0 の分割の条件 (§5)。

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
  (対照: `git grep -n 'rayon' -- docs/design/ja/06-thread-model.md` は 20 件以上)。`Cargo.lock` の rayon は推移的依存だけ (F9)。
  この program が共有 pool の **最初の利用者** になる。
- **F2. `CryptoKey` の状態は batch をまたいで生き残らない。** `Vm::unbind` は `crypto_key_states` と `crypto_key_js_cache` を clear する
  (`crates/script/elidex-js/src/vm/lifecycle.rs:498-499`)。shell は `eval` / `drain_timers` / `tick_network` などをそれぞれ別の
  `with_bound` で囲み (`crates/shell/elidex-shell/src/lib.rs` の 13 か所: `:309` `:322` `:333` `:347` `:368` `:387` `:420` `:444` `:462`
  `:479` `:515` `:534` `:554`。verified 2026-12-11 via `git grep -n 'with_bound(' -- crates/shell/elidex-shell/src/lib.rs` = 13 行)、
  `with_bound` は `UnbindGuard` の `Drop` で必ず `Vm::unbind` に届く (`crates/script/elidex-js/src/engine.rs:430-448`、`:413-415`)。
  したがって、ある batch で得た `CryptoKey` を後の batch (timer の callback、fetch の後など) で使うと brand check
  (`crates/script/elidex-js/src/vm/host/crypto_key.rs:167-190`) が落ちる。今は同期 settle が `await` の連鎖を 1 つの checkpoint に
  畳むので見えにくいが、**結果を後の turn に渡す設計では必ず踏む**。既存の欠陥であり、この program の前提条件 (PR-0)。
  - **兄弟 (PM 1710)**: 同じ `Vm::unbind` が wasm の storage 7 つも clear する (`lifecycle.rs:483-489` — `wasm_module_storage` /
    `wasm_instance_storage` / `wasm_memory_storage` / `wasm_table_storage` / `wasm_global_storage` / `wasm_exported_func_storage` /
    `wasm_backed_buffers`)。wrapper は生き残るので、後の bracket で使うと `.expect` の panic (`instance.exports`、`memory.buffer`、
    table、global)、cache 済みの export 関数の TypeError、`byteLength` が黙って 0、のどれかになる (scout の静的な読み。window と
    iframe だけ — worker と SW の VM は unbind しない)。**根は 1 つ**: clear の理由の comment (`lifecycle.rs:462-474`) は「cross-DOM
    rebind」を前提にしているが、shell は同じ文書のまま bracket ごとに unbind する — `Vm::unbind` を文書の終わりとして扱っている。
    slot `#11-wasm-objects-lose-storage-across-bind-brackets`、受け手は PR-0。
- **F3. event loop の入口は 1 つではない。** `crypto.subtle` は scope の種類に依らず登録される
  (`crates/script/elidex-js/src/vm/globals.rs:483-485`、IDL は `[Exposed=(Window,Worker)]`)。turn を回す場所は少なくとも 5 つ:
  content thread (`crates/shell/elidex-shell/src/content/event_loop.rs:274`)、in-process の iframe
  (`crates/shell/elidex-shell/src/content/iframe/render.rs:137`)、iframe thread
  (`crates/shell/elidex-shell/src/content/iframe/thread.rs:104`)、dedicated worker
  (`crates/script/elidex-js/src/vm/worker_thread.rs:226-228`)、service worker の pump
  (`crates/script/elidex-js/src/vm/sw_thread.rs:466`)。(verified 2026-12-11 via
  `git grep -n 'drain_timers\|fn pump_once' -- crates/shell crates/script/elidex-js/src/vm/worker_thread.rs crates/script/elidex-js/src/vm/sw_thread.rs`)
  1 つの loop が 1 つの VM を回すとは限らない: content thread の loop は main の VM と in-process の iframe の VM を全部回し、
  in-process の iframe は **timer の期限が来た時しか drain されない** (`content/iframe/render.rs:124-137`)。
- **F4. 完了を loop に知らせる仕組みは無い。** 5 つの loop はどれも crossbeam の `recv_timeout` で待つ (`content/event_loop.rs:124`、
  `content/iframe/thread.rs:65`、`worker_thread.rs:214`、`sw_thread.rs:234`)。content thread の上限は
  `DEFAULT_POLL_INTERVAL` = 100 ms (`crates/shell/elidex-shell/src/content/mod.rs:29`、`content/event_loop.rs:63`)。fetch の応答は
  turn ごとの poll で拾われる (`crates/script/elidex-js/src/vm/host/fetch_tick.rs:73`)。poll の turn に乗っているのは fetch だけでは
  ない — `idle_wait_timeout` の doc は「periodic work (caret blink) runs on poll turns」と書く (`content/event_loop.rs:36-38`)。
- **F5. 鍵と操作の入力・出力は所有データだけでできている。** `CryptoKeyData` / `KeyMaterial` は `Vec<u8>` と enum
  (`crates/api/elidex-api-crypto/src/key.rs:244-342`)、crate に `Rc` / `RefCell` は無い
  (`/usr/bin/grep -rn 'Rc<\|RefCell' crates/api/elidex-api-crypto/src` は 0 件、対照: 同じ式で `dyn ` は `rng.rs:49` ほかに当たる)。
  thread を越えるのを妨げているのは型ではなく **形**: 各 native の closure が `&mut NativeContext` を握ったまま marshal → 計算 → JS の
  値の生成を一続きに行い (`crates/script/elidex-js/src/vm/host/subtle_crypto/ops.rs:128-798`)、鍵は `ctx.vm.crypto_key_states[&id]` への
  借用で渡る。
- **F6. 同期 settle は意図された暫定だった。** `crates/api/elidex-api-crypto/src/pbkdf2.rs:44-55` は「cross-cutting ideal is
  off-main-thread async-settle for the whole vertical, not a per-op cap」と書く。この program がその ideal を実装し、その comment を消す。
- **F7. `teardown_document` は task も timer も捨てない。** `Vm::teardown_document` (`lifecycle.rs:519`〜) の本体に `pending_tasks` と
  `timer_queue` は現れない (`/usr/bin/grep -n 'pending_tasks\|timer_queue' crates/script/elidex-js/src/vm/lifecycle.rs` は 0 件、
  対照: 同じ file で `crypto_key_states` は `:498` に当たる)。経路は `engine.rs:418-427` (bind → `Vm::teardown_document` → 末尾で
  unbind)、backstop は engine の `Drop` (`engine.rs:845-846`、bind 中は skip)。したがって「破棄で queue の task を捨てる」処理は
  **既存のものに乗れず、新しく作る** (U-D6 の L2)。`engine.rs:418` の bind は `UnbindGuard` を通らない (slot
  `#11-teardown-document-bind-without-unbind-guard`、受け手は PR-0、PM 1709)。
- **F8. dedicated worker の loop は `PendingTask` を drain しない。** loop の 1 周は `drain_microtasks` → `drain_timers` →
  `tick_network` (`worker_thread.rs:226-228`) で、`drain_tasks` は eval の終わり (`vm/interpreter.rs:68`) と timer の発火
  (`vm/natives_timer.rs:306`、`:334`) でしか走らない。module の doc (`worker_thread.rs:15-17`) は「Window の `pending_tasks` は
  使わない」と書くが、worker の realm は既に同じ queue に積む (`CacheDeliver` `vm/host/cache/mod.rs:118`、`FileRead`
  `vm/host/file_reader.rs:431`、IDB `vm/host/indexeddb/factory.rs:182` ほか — scout の読み)。timer の無い worker では積んだ task が
  走らない。SW の `pump_once` (`sw_thread.rs:466-470`) は `drain_tasks` から始める。slot `#11-worker-loop-pending-tasks-not-drained`
  (PM 1709) で、**この umbrella の外の小さな PR が PR-0 の前に直す** (worker の loop を SW の `pump_once` の step に寄せる)。
- **F9. rayon の利用者は wasmtime だけ。** `Cargo.lock` で rayon に依るのは wasmtime (`Cargo.lock:6706`)。root の `Cargo.toml` は
  wasmtime の `parallel-compilation` を有効にし、comment は「that compile runs its functions on rayon's global pool」と書く
  (`Cargo.toml:259-260`、`:273`)。workspace の中に `rayon::` を書いた箇所は無い (`git grep -n 'rayon::' -- crates` は 0 件、対照:
  `git grep -c 'crossbeam' -- crates` は当たる)。共有 pool を rayon の **global** pool として作ると、wasmtime の compile が同じ pool に
  断りなく入る。

### 1.3 目的 (最終形)

1. §14.3 の全メソッドが、仕様の 3 つの段 (同期の段 / 並行の段 / task の段、§2 I1) のとおりに走る。**[仕様]**
2. 並行の段は Renderer の共有 rayon pool で走り、VM の heap と ECS には触れない。結果は所有権の移動で agent の event loop に戻り、
   task として Promise を settle する。**[設計原則: Concurrency by ownership and phases]**
3. 文書の破棄・worker の終了・batch の境界での扱いが決まっている (§4 U-D6)。
4. RSA の上限 (u_max、d だけの復元の n の上限 8192、生成の上限 8192、import の上限 16384) がすべて、停止の番人ではなく資源の上限
   として、elidex の測定で根拠づけ直される (§5 PR-4、PM 1707)。
5. 「loop の外で終わった仕事が loop を起こす」仕組みが 1 つになる: crypto の完了も fetch の完了も同じ合図で loop を起こし、
   完了を拾うための poll が残らない (§5 PR-5、PM 1708)。**[設計原則: One issue, one way]**

### 1.4 位置

- 至上命題との関係: 「script thread が唯一の owner、CPU の仕事は所有権を渡して共有 pool へ、結果は phase の決まった場所で受け取る」
  という *Concurrency by ownership and phases* を、Web API の操作で初めて端から端まで通す。lock を 1 つも足さずに済むことが、
  ECS-native な ownership の設計が script の非同期 API にも及ぶことの検証になる。
- 終了条件 (PM 118) との関係: core の supported surface の仕様に対する欠陥の解消。B1 (agent-scoped World) を前提にしない
  (§4 U-D6 の L3 だけが B1 の受け手に乗る)。PR-0b の前提は origin を宛先に持つ通知 (#1517、着地済み。rsa 0.10 も #934 で着地済み)。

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
| I7 | **資源**: 共有 pool を page が占有できない。上限 (同時実行数、u_max、n の上限) は資源の量で根拠づける。同時実行数の上限の単位は **pool 全体** で、持ち主は pool の crate (U-D2 の条件 3) — page は worker と iframe で VM を増やせるので、VM ごとの上限だけではこの行を満たせない |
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
  この表が `Vm::unbind` をまたぐことは、CLAUDE.md の例外 (a) の「unbind-clear」と衝突しない: 例外 (a) の clear は **entity を key に
  した表** の話 (entity の番号が別の DOM を指し得る) で、job の id を key にし値が Promise の表は entity を持たない。寿命は文書
  (I4×I6、U-D6 の L1)。**[設計原則: ECS-native first (Side-store→component 判定ルール)。architect r1]**
- **I2×I5**: 完了は channel で agent の loop に移り、loop の決まった場所で `PendingTask` になる。pool の thread からの settle、
  task の途中での settle、描画の window の中での settle は無い。T の後の reaction は script を走らせ、その script は ScriptSession を
  通して DOM を書き得るので、T が走れるのは **bind された batch の中の task の phase** だけ (U-D5)。
- **I2×I9**: seam の closure は `Send`。今の実体は OS の CSPRNG を呼ぶ関数 (`ops.rs:39`) で thread に依らない。draw の予算の
  adapter (rsa plan D2) は job の中で作る。
- **I3×I6**: 文書の破棄で表を空にする = root を外す。以後に届いた完了は id が表に無いので捨てる。receiver を落とすので、
  pool 側の送信は失敗して結果はそこで drop される。既に queue に入った task は、今の `teardown_document` が queue を捨てないので
  (F7)、捨てる処理を新しく置く (U-D6 の L2)。
- **I3×I5**: 同じ Promise への settle は 1 回。完了は job ごとに必ず 1 つ届く (panic と取り消しを含む、I8) か、文書ごと捨てられるか。
  「届かないまま pending が残る」経路を作らない。
- **I4×I6**: `CryptoKey` の状態と in-flight の表は同じ寿命の class (文書)。`Vm::unbind` では消さず、`teardown_document` で消す。
  T で作った `CryptoKey` が次の batch で生きていること (F2) がこの交点。裏側の条件: 文書の寿命に移した秘密が **次の文書に
  渡らない** こと — VM が指す文書が変わる経路のすべてで clear されること (§9 の 6、PR-0)。**[設計原則: Security by structure]**
- **I4×I7**: job が鍵を `Arc` で持つので、同じ鍵への N 個の並行操作で秘密の copy は増えない。入力 byte の copy は仕様の step
  (「getting a copy of the bytes」) そのもので、page が増やせる memory は今と同じ式。
- **I5×I6**: 文書が fully active でない間の task は走らない (HTML §8.1.7.1 の runnable)。これは task queue 全体の性質で、
  crypto の task に固有の gate は置かない (§4 U-D6 の L3)。
- **I6×I7**: 取り消しは協調的。検査点は job の開始、seam の draw、長い loop の区切り。取り消しから停止までの時間の上限が、
  資源の上限 (I7) の一部になる (PR-3 が測る)。
- **I6×I8**: 取り消された job の結果は「取り消し」として pool 側で捨てる。JS に見える error にはしない (settle しないのが仕様)。
- **I7×I8**: 上限を超えた入力の error (NotSupportedError) は今と同じく crate が返す。同時実行数の上限を超えた呼び出しは error に
  せず待たせる (仕様に対応する error が無い)。待たせる場所は pool の crate の入場の制限 (I7)。
- **I7×I9**: 鍵生成と復元の停止性は draw の予算で保たれたまま (rsa plan I4)。thread を移しても予算の数え方は変わらない。

---

## §3. Spec coverage map

引用は 2026-12-11 に `.claude/tools/webref` で引いた (`heading webcrypto 14`、`body webcrypto subtlecrypto-interface`、
`body html queuing-tasks`、`body html destroying-documents`、`body html destroy-a-document`、`body html unloading-documents`、
`body html unloading-document-cleanup-steps`、`body html timers`、`body html map-of-active-timers`、`body html fully-active`、
`body html definitions-3`、`body html parallelism`、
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
| WHATWG HTML §7.5.10 Destroying documents | destroy a document step 3–5 | step 3 で salvageable を false にし、step 4 で unloading document cleanup steps を走らせ、step 5 でその document の task を **すべて** 走らせずに取り除く | `teardown_document` の破棄の処理 (PR-2): 表を空にし、queue からその document の task をすべて捨て (crypto / Cache / IDB / FileReader ほか)、`timer_queue` を空にする (U-D6 の L2、PM 1711) | ✓ | no |
| WHATWG HTML §7.5.9 Unloading documents | unloading document cleanup steps 5.1–5.2 | salvageable が false (破棄では step 3 により常に) → map of active timers を clear | 同じ破棄の処理で `timer_queue` を空にする (PR-2) | ✓ | no |
| WHATWG HTML §8.7 Timers | run steps after a timeout 4.1 | Window の timer は associated Document が fully active である時間だけ待つ (破棄された document は fully active に戻らない) → 期限の来ていない timer は発火しない | `timer_queue` を空にすることで、まだ queue されていない timer の task も作られない (PR-2) | ✓ | no |
| WHATWG HTML §7.3.3 Fully active documents | — | fully active の定義 | 既存の述語 `window_has_fully_active_document` (単一文書 model では常に真) | ✓ | no |
| WHATWG HTML §10.2.4 Processing model | terminate a worker | worker の終了で task は捨てられる | worker VM の drop で取り消し (U-D6 の L4) | ✓ | no |

**Breadth**: K=2 specs、M=24 entries (verified 2026-12-11 via `python3 .claude/skills/elidex-plan-review/preflight.py` の total entries)。
**Split decision**: M≥20 → 分割推奨。この memo は umbrella で、§5 の 6 PR に分割する (単一 PR の主張はしない)。PR-5 (fetch の完了)
が触る仕様の節 (Fetch の task の queue) はこの表に入れていない — PR-5 の plan が自分の coverage map を持つ。

verify・digest・deriveBits・unwrapKey の T の最後の step 番号は空欄のまま (この表では範囲の始まりだけを確かめた)。PR-1 の plan が
`webref body` で引き直して埋め、PR-1 の `/elidex-plan-review` が確かめる (architect r1 の注 5: plan-review 行き)。

### §3.1 User-input touch audit

- page が選ぶ入力で費用が動くもの: RSA の modulusLength と publicExponent (generateKey)、d だけの JWK の n と素数の個数 (importKey)、
  PBKDF2 の iterations と length、digest / encrypt / sign の data の長さ、同時に出す呼び出しの数。前 4 つは今は script thread の停止、
  移した後は pool の worker の占有になる (I7)。最後の 1 つは移した後に初めて「並行」になる (今は直列) — 同時実行数の上限が要る理由。
- 隣接する既存の面: (i) F2 の `Vm::unbind` での鍵と wasm の storage の clear (PR-0 が直す)。(ii) `CryptoKey` の structured clone
  (`crates/script/elidex-js/src/vm/host/structured_clone.rs:772` の `.cloned()`) は鍵の状態の型が `Arc` になると共有に変わる — 露出の増減なし
  (鍵は不変)。(iii) fetch の完了が poll で拾われること (F4)。PR-2 の後は「合図で起きる完了 (crypto)」と「poll で拾う完了 (fetch)」が並ぶので、
  **PR-5 が fetch の完了を同じ合図に寄せる** (PM 1708。別の slot は立てない)。(iv) dedicated worker の loop が task を drain しない
  こと (F8) は umbrella の外の PR が先に直す (PM 1709)。(v) `teardown_document` が queue と timer を捨てないこと (F7) — task も
  timer も PR-2 が L2 の同じ破棄の処理で扱う (PM 1711、§7 Q6)。

---

## §4. 構造の決定

- **U-D1. 全メソッドを 1 つの形で移す。** 12 個すべてが同じ S / P / T の harness を通り、同期に settle する経路を残さない。pool が
  無い時に inline で走らせる fallback も置かない。**[仕様 (12 個すべてが in parallel)。設計原則: One issue, one way]**
- **U-D2. 並行の段は Renderer の共有 rayon pool で走る。** design doc §6.3 が定める 1 つの pool を、この program が初めて実体にする
  (F1)。crypto 専用の pool・thread は作らない。job は `spawn` で投げ、script thread は待たず参加もしない (§6.3.3 の「main thread が
  参加する」形は phase の中の並列 (style / layout) のもので、event loop と並んで走る仕事には当てない)。
  **[設計原則: Concurrency by ownership and phases (Thread pool は重複させない)。機構そのものは仕様が定めない (HTML §2.1.1)]**
  - **置き場所と持ち主 (architect r1、旧 Q1 = A)**: `crates/core` の新しい小さな crate (NEW、名前は PR-2 の plan)。作るのは process の
    入口 (shell)、寿命は process。VM は handle を受け取るだけで、自分が起こす worker / SW の VM には同じ handle を渡す (pool は VM
    ごとでも thread ごとでもない)。**[設計原則: Concurrency by ownership and phases → A。Layering mandate (script の crate に engine
    全体の資源を置かない) → A。Plugin-first (`elidex-plugin` は拡張点の型の crate) → B を棄却。設計文書 6 章 §6.1 / §6.3.1 の
    「Renderer に 1 つ」の当てはめ]**
    - **条件 1 (依存の向き)**: pool の crate は script・shell・`elidex-api-crypto` のどれにも依らない。`elidex-api-crypto` も pool に
      依らない (job は「走らせれば結果を返す所有データ」で、どこで走るかを知らない)。pool に投げるのは host。
    - **条件 2 (面)**: crate が外に出すのは elidex の名前の handle (NEW) で、「loop と並んで走る job を投げる」入口を持つ。test の
      手で進める executor も同じ crate の同じ面の実装にする (VM は rayon の型を直接握らない)。§6.3.3 の「phase の中の fork-join」は
      別の入口で、この program は足さない。
    - **条件 3 (上限の持ち主)**: 同時実行数の上限は pool の crate が持つ (共有資源の入場の制限は資源の持ち主のもの)。単位は pool
      全体 (I7)。VM ごとの公平さを足すかは PR-3 の plan。
  - **global pool にしない**: pool は rayon の ThreadPoolBuilder の build (外部 crate の API) で作る独立の pool で、`build_global` は使わない。rayon の
    global pool は wasmtime の parallel-compilation が使っており (F9)、共有 pool を global にすると、入場の上限 (条件 3) の外から
    wasm の compile が同じ worker を使う。wasmtime の compile を共有 pool に寄せるか (「pool は 1 つ」の読み) はこの program の
    範囲外で、§9 の 8 に問いとして残す。**[測定 (F9 の grep)。設計原則: Concurrency by ownership and phases]**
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
  整理か) は PR-2 の plan が決める。制約: 入口は 1 つ、poll 用の新しい定数を足さない。
  **[設計原則: ScriptSession as the sole Script↔ECS boundary、Concurrency by ownership and phases]**
  - **T の置き場所 (architect r1)**: T の後の reaction は script を走らせ、その script は ScriptSession を通して DOM を書き得る。
    したがって入口は **bind の内側、描画の window の前**。bind の外で settle する経路を作らない。
    **[設計原則: ScriptSession as the sole Script↔ECS boundary、Concurrency by ownership and phases (phase の所有)]**
  - **完了で loop を起こす仕組み (architect r1、旧 Q2 = A)**: 形を 2 つに分ける。
    - **結果の道は VM ごと**。所有権の移動で渡り、receiver の drop が破棄 (U-D6 の L2)。
    - **起こす合図は loop (thread) ごとに 1 つ** (NEW)。中身を持たない。持ち主は loop を回す側 (shell の各 loop、worker / SW の
      thread)。VM は「合図を鳴らせる handle」を executor と一緒に受け取るだけで、loop がどう待つかを知らない。1 つの loop が複数の
      VM を回す (content thread と in-process の iframe、F3) ので、合図は VM ごとにしない。
    - loop から見た合図は **「早く来た timeout」** と同じ扱い。`pump_turn` の step 1 (「channel / buffer の読み手は 1 つ、1 turn に
      message は 1 つ」、`content/event_loop.rs:112-116`) は変えない。合図を IPC の message の型の variant にしない。
    - 合図に crypto の名を付けない。PR-5 が fetch の完了を同じ 1 つに寄せる。
    - 2 つの receiver を select で待つか、合図の closure を渡すかは PR-2 の plan。
    **[設計原則: Concurrency by ownership and phases (readiness は loop の待ちの境界に寄せる) → A。Ideal over pragmatic → B・C を
    棄却。One issue, one way → 合図は loop に 1 つ。設計文書 5 章 §5.4.2 の Phase 5 (待つ場所は 1 つ、起こす条件が複数) の当てはめ]**
- **U-D6. 寿命と取り消し。**
  - **L1 batch の境界 (`Vm::unbind`)**: 何も取り消さない。in-flight の表と `CryptoKey` の状態は文書の寿命の class
    (`lifecycle.rs:405-430` の taxonomy の 2) で、`Vm::unbind` をまたぐ。**[設計原則: 設計優先 (既存の taxonomy に載せる)。仕様: CryptoKey は
    参照がある限り使える object]**
  - **L2 文書の破棄 (`teardown_document`)**: Promise は settle しない。表を空にし、queue に入った crypto の task を捨て、channel の
    receiver を落とす。以後に終わった job の結果は pool 側で drop される。**[仕様: HTML §7.5.10 destroy a document step 5]**
    今の `teardown_document` は `pending_tasks` も `timer_queue` も捨てない (F7) ので、破棄の処理は PR-2 が新しく置く。step 5 の
    単位は「その document の task すべて」で、crypto 以外の task (`CacheDeliver`、IDB、`FileRead` など) も同じ処理で捨てる
    (PM 1711)。`timer_queue` も同じ処理で空にする: step 4 が走らせる unloading document cleanup steps の step 5.2 が map of active
    timers を clear し、run steps after a timeout の step 4.1 は fully active でない document の timer を待たせ続ける。
    **[仕様: HTML §7.5.10 destroy a document step 3–5、§7.5.9 unloading document cleanup steps 5.2、§8.7 run steps after a timeout
    4.1。破棄の規則を種類ごとに持たない — 設計原則: One issue, one way (PM 1711)]**
    あわせて job に取り消しを知らせる。並行の仕事を止めるかどうかに仕様は沈黙 — 結果が観測されない仕事に共有 pool を使わせない
    ために止める。**[VM-defined。設計原則: Concurrency by ownership (pool は共有資源)]**
  - **L3 fully active でない文書**: task は runnable でないので queue に残り、fully active に戻れば走る。並行の仕事は止めない
    (結果はまだ観測され得る)。**[仕様: HTML §8.1.7.1]** elidex は単一文書 model で、述語は常に真 (`window_viewport.rs` の `window_has_fully_active_document`)。runnable の
    gate は task queue 全体の性質なので crypto の task には固有の gate を置かず、queue の gate は agent-scoped World の実装
    (`docs/plans/2026-06-agent-scoped-ecsdom-world.md` §5 req 5、`#11-browsing-context-state-ecs-components` を畳んだ先) が持つ。
    crypto の task は通常の `PendingTask` なので、その gate が入った時に追加の作業なしで従う。
  - **L4 worker の終了**: worker の VM の drop が L2 と同じ処理 (取り消しと receiver の drop) を行う。**[仕様: HTML §10.2.4 terminate a worker]**
    worker と SW の VM は unbind しない (scout) ので L1 は window と iframe の VM だけの話。worker の loop の入口は、PM 1709 の PR が
    入れる `pump_once` の step (F8) の上に作る。
  - **L5 取り消しの形**: 協調的。job は開始時・seam の draw のたび・長い loop の区切りで取り消しを読む。検査点の一覧と、取り消しから
    停止までの時間の上限は PR-3 が測って決める。**[VM-defined]**
- **U-D7. panic と取りこぼし。** job の panic は pool の thread で捕まえ、OperationError の outcome として届ける (process を落とさない。
  page content から届く release の abort を作らない)。job は完了を必ず 1 つ送る。**[VM-defined。設計原則: Ideal over pragmatic]**
- **U-D8. 上限の役割。** 移した後の u_max・d だけの復元の n の上限 (8192)・生成の上限 (8192)・import の上限 (16384)・同時実行数の
  上限は、どれも「共有 pool の資源の上限」で、置いてよい根拠は Web Cryptography API §6.1。値は elidex の測定で決める (PR-3 / PR-4)。
  PR-4 の着地まで今の値は変えない (資源の上限としても安全側)。生成と import の上限を PR-4 に含めるのは PM 1707 — 同じ種類の上限を
  2 つの基準で根拠づけない。同時実行数の上限の単位は pool 全体、持ち主は pool の crate (U-D2 の条件 3、architect r1 の R-3)。
  **[上限を置いてよいこと: 仕様 (§6.1)。上限が要ること: 設計原則 (Concurrency by ownership)。上限の根拠を 1 つにすること:
  設計原則 (One issue, one way)。値: 測定、VM-defined]**

ECS-native check: 足す状態は (1) in-flight の表 — VM の `ObjectId` を持ち entity の事実でない → VM の side-store が正、(2) job と
outcome — 所有権が thread を移る値で、共有されない、(3) 取り消しの flag — 一方向の `AtomicBool` で、データを守る lock ではない、
(4) loop ごとの合図 — 中身の無い readiness で、状態を運ばない (状態は VM ごとの結果の道が運ぶ)。`crypto_key_states` 自体が
例外 (a) の side-store のままか component かは PR-0 の plan が決める (PM 1707)。
observer registry・callback の登録・共有の可変状態は足さない。OO の「worker に callback を渡し、終わったら呼び戻す」を
「job を渡し、完了を queue で受け、loop の phase で読む」に置き換えている (callback → event queue)。

---

## §5. PR の切り方

順序は (前提: worker の loop の PR、umbrella の外) → PR-0 → PR-1 → PR-2 → PR-3 → PR-4 → PR-5。各 PR は自分の plan memo を持ち、
実装前に `/elidex-plan-review` を通す。slot `#11-webcrypto-ops-not-in-parallel` は **最後の PR (PR-5) の着地まで開けておく**
(PM 1707 / PM 1708。受け手を増やさない — 設計原則: TODO 先送り禁止)。

- **前提 (umbrella の外、PM 1709)**: slot `#11-worker-loop-pending-tasks-not-drained` (F8) を直す小さな PR が PR-0 の前に着地する
  (dedicated worker の loop を SW の `pump_once` の step に寄せる)。PR-2 の worker の入口はその上に作る。
- **PR-0 を最初に置く (PM 1707 / PM 1710)**: PR-2 の前提であり、panic する欠陥 (F2 の兄弟) を含むので早く直す。
- **PR-0 の分割 (PM 1711 の 3)**: PR-0 が 1000 行を超える、または edge-dense になるなら、PR-0 の plan が分割案を PM に出す。
- **PR-3 は PR-2 の直後 (PM 1708)**: 上限なしで並行になる窓 (§6) を短くする。
- **PR-5 の依存は PR-2 だけ**。PR-3 より前には置かない (上の行)。PR-4 との前後は依存が無く、PM のスケジュール。

| PR | 範囲 (1 行) | 不変条件の軸 | 依存 | 主な場所 |
|---|---|---|---|---|
| PR-0a | `teardown_document` の bind を guard に通す (着地済み) | I4×I6 | 前提の PR (PM 1709) | `engine.rs` |
| PR-0b | `Vm::unbind` が文書の終わりとして clear していた状態 (`CryptoKey` の 2 つ、wasm の storage 7 つ、IDB の 6 つ、`cache_handle_states`) を文書の寿命にする (F2 とその兄弟の修正)。plan = [`2026-12-webcrypto-pr0-document-lifetime-stores.md`](2026-12-webcrypto-pr0-document-lifetime-stores.md) | I4×I6 | PR-0a、#1517 | `vm/lifecycle.rs`、`vm/host/` の鍵・wasm・IDB・Cache の wrapper |
| PR-1 | 12 メソッドを S / P / T に分け、P を `CryptoJob` にする (実行はまだ同じ thread で inline、settle は今と同じ) | I1、I8、I9 | PR-0 | `elidex-api-crypto` (job と outcome)、`vm/host/subtle_crypto/` |
| PR-2 | 共有 pool の crate・VM ごとの結果の道・loop ごとの合図・task での settle・5 つの loop への接続・破棄時の安全 (L1 / L2 / L4 の表と receiver、その document の task すべてと `timer_queue` の破棄、PM 1711)。12 メソッドを同時に切り替える | I2、I3、I5、I6 (構造の部分) | PR-1 | `crates/core` の新しい crate、`vm/host/subtle_crypto/mod.rs`、`vm/host/pending_tasks.rs`、shell と worker / SW の loop |
| PR-3 | 協調的な取り消し (L5) と同時実行数の上限 (pool 全体、pool の crate が持つ) | I6×I7 | PR-2 (直後) | `elidex-api-crypto` (検査点)、pool の crate |
| PR-4 | RSA の上限 4 つ (u_max、d だけの復元の n、生成の 8192、import の 16384) を資源の上限として測り直し、値と根拠を決める | I7 | PR-3 | `elidex-api-crypto/src/rsa/`、rsa 移行 plan の D10 の記述 |
| PR-5 | fetch の完了を PR-2 の合図に寄せ、完了を拾うための 100 ms の poll をなくす | I2×I5 (合図は loop に 1 つ) | PR-2 | `vm/host/fetch_tick.rs`、`content/event_loop.rs` (`idle_wait_timeout`)、`content/mod.rs`、worker / SW / iframe の loop |

切り方の理由:

- **PR-1 と PR-2 を分ける**: PR-1 は振る舞いを変えない組み替えで、既存の test がそのまま守る。段の境界 (どの失敗が S でどれが P か) を
  thread の移動と切り離して review できる。PR-1 の後の状態は strangler ではない — 12 個すべてが同じ harness を通り、実行の場所が
  1 か所 (inline) なだけ。PR-2 はその 1 か所を差し替える。
- **pool を PR-2 に入れる**: 利用者の無い pool は dead code になる (設計優先)。pool の crate を独立の commit にするかは PR-2 の plan。
- **PR-2 に L1 / L2 / L4 の構造を入れる**: 破棄の後に届いた完了が settle しないことは安全の条件で、切り替えと同時でなければならない。
  PR-3 に送るのは「CPU を止める」部分だけ。PR-2 の時点で取り消された job は走り切って結果が捨てられる (上限は今の u_max と 8192 が
  抑えている)。
- **PR-4 を PR-3 の後に置く**: 測る対象 (取り消しまでの時間、上限つきの pool の占有) が PR-3 で初めて存在する。
- **PR-5 を足す (PM 1708)**: PR-2 の後に fetch の poll を残すと、「合図で起きる完了」と「poll で拾う完了」が共存する strangler に
  なる。別の slot に送らず、同じ umbrella の中で 1 つの形に収束させる。PR-2 に入れないのは、PR-2 が既に大きく (§6)、fetch の
  完了の経路 (broker、SW の fetch の待ち) は crypto と別の交点を持つから。**[設計原則: One issue, one way]**
- **PR-0 に wasm を入れる (PM 1710)**: 欠陥の根が同じ (`Vm::unbind` を文書の終わりとして扱う) なので、規則を 1 回で直す。
  `CryptoKey` だけを直すと、同じ clear の並びに 2 つの寿命の読みが残る。**[設計原則: One issue, one way]**

各 per-PR plan が決めること:

- **PR-0** (受ける slot: `#11-wasm-objects-lose-storage-across-bind-brackets` (PM 1710)、
  `#11-teardown-document-bind-without-unbind-guard` (PM 1709))。PM 1710 の条件 4 つ:
  - **(a) architect の review を通す。** PR-0 の plan は architect の review を受け、CLAUDE.md の例外 (a) の「unbind-clear」が
    **文書の境界** を指すのか **bracket の境界** を指すのかを明示する (今の `lifecycle.rs:462-474` の comment は cross-DOM の rebind を
    前提にして bracket ごとに clear している)。あわせて `crypto_key_states` が例外 (a) の side-store か component かを決める
    (PM 1707。値は `Send + Sync` な所有データ (F5) で、key は VM の `ObjectId`)。
  - **(b) 受け入れ条件。** VM が指す文書が変わる **すべての経路** で clear され、秘密の鍵の素材が次の文書に渡らない (architect r1 の
    注 1、設計原則: Security by structure)。経路の一覧は PR-0 の plan が grep の artifact つきで列挙する (§9 の 6) — navigation、
    pipeline の差し替え、engine の `Drop` の backstop (`engine.rs:845-846`、bind 中は skip する)、`teardown_document` を通らない
    rebind があればそれも。realm の global が rebind をまたいで残る既知の漏れ (`lifecycle.rs` の comment、B1 が受ける) と同じ面。
  - **(c) 直す前に実行で再現する。** `CryptoKey` と wasm の両方について、欠陥を再現する test を先に書いて落ちることを確かめる
    (wasm の症状は scout の静的な読みで、実行では未確認)。形: bind → 得る → unbind → bind → 使う。`Vm::new()` だけの test は
    unbind が no-op なので、`with_bound` を 2 回通す harness で書く (fixture は実物の形)。
  - **(d) umbrella の早い位置。** panic する欠陥を含むので PR-1 より前 (上の順序)。
  ほかに plan が決めること: wasm の `ScriptHostBinding { session, dom, document }` は export 関数の呼び出しごとに作られ、
  storage に残らない (張り直しは要らない)。`wasm_backed_buffers` の key の扱い。`teardown_document` の bind を
  `UnbindGuard` に通す形 (`engine.rs:418-427`)。`crypto_key.rs:167` の brand check の doc。worker と SW の VM (unbind しない) で
  同じ寿命になること。1000 行を超える file を触る場合の prereq split。
- **PR-1**: メソッドごとの S / P / T の step の表 (§3 を step 単位に展開)。`CryptoJob` / `CryptoOutcome` の variant、`Send` の静的な
  assert、seam の型 (`FnMut + Send`)、鍵の `Arc` 化と structured clone への波及。wrapKey / unwrapKey の fallback の normalize が S に
  残ること。`ops.rs` (798 行) と crate の `ops.rs` の分割の要否 (1000-line の規則)。`pbkdf2.rs:44-55` の comment の扱い。
- **PR-2**:
  - pool の crate の名前と面 (U-D2 の条件 1〜3 の中で)、rayon の ThreadPoolBuilder の build での初期化と worker の本数、process の終了時の
    drop。
  - VM が executor と合図の handle を得る経路 (`Vm::new()` を含む。inline の fallback は置かない)。実行中に host の資源を入れる
    既存の入口は `install_host_data` (`vm/vm_api.rs:137`)、`install_network_handle` (`:675`)、`install_idb_backend` (`:701`)、
    `vm/host/context_config.rs` の `install_web_storage` (`:22`) / `install_cache_storage` (`:49`) / `install_cookie_jar` (`:74`) ほか
    (scout の一覧、§9 の 5)。executor はこれらと同じ「shell が作って入れる」形にし、最初の eval の前に入っていること・VM が起こす
    worker / SW の VM に同じ handle が渡ることを plan が示す。
  - VM ごとの結果の道と loop ごとの合図 (U-D5)。select か closure か。4 種類の loop の thread (content、iframe thread、worker、SW)
    それぞれで合図の持ち主と待ち方。SW の `pump_lifetime` の待ち方。
  - **in-process の iframe**: 今は timer の期限が来た時しか drain されない (F3、`content/iframe/render.rs:124-137`)。完了が届いた
    VM を drain する条件を決める (architect r1。合図は loop に 1 つなので、どの VM に完了が届いたかは VM ごとの結果の道で分かる)。
  - **dedicated worker**: PM 1709 の PR が入れた `pump_once` の step の上に入口を置く (F8)。`dispatch_worker_message`
    (`vm/host/worker_scope.rs:224`) の中の drain は scout が未確認 — plan が読む。
  - `PendingTask` の variant と GC の root (`gc/roots.rs`)、in-flight の表の key。
  - 5 つの loop のどこで `drain_parallel_completions` を呼ぶか (bind の内側、描画の window の前 — U-D5)。
  - `teardown_document` での処理 (新しい処理、F7。PM 1711): 表を空にする・receiver を落とす・その document の task を
    **すべての** task queue から捨てる (crypto / Cache / IDB / FileReader の完了を含む)・`timer_queue` を空にする。task と timer は
    1 つの破棄の処理で捨て、種類ごとの破棄を置かない (§4 U-D6 の L2 の仕様の根拠)。worker の drop での処理。
  - panic の捕捉 (U-D7)、test の決定的な executor、既存の crypto test の harness の変更 (下)。
  - 設計文書の更新 (ja と en の両方、architect r1 の R-5): `docs/design/ja/05-process-async.md` §5.4.2 の Phase 5 (起こす条件に
    並列 job の完了を足す)、`docs/design/ja/06-thread-model.md` §6.3 (loop と並んで走る job という 2 つ目の使い方、入場の上限、
    §6.3.2 の作業分散)、`docs/design/en/` の同じ節、`docs/architecture/script.md` と `docs/architecture/core.md` (新しい crate)。
- **PR-3**: 取り消しの検査点の一覧 (seam の draw、PBKDF2 の反復、大きな data の digest / cipher)、検査点ごとの最大間隔の測定、
  同時実行数の上限の値 (単位は umbrella が決めた: pool 全体、pool の crate)、VM ごとの公平さを足すか、上限を超えた呼び出しの
  待ち行列 (error にしない、I7×I8)、style / layout が pool を使い始めた時に上限を見直す条件。
- **PR-4**: 下の「上限の再評価」。
- **PR-5**: fetch の完了が loop に届く経路 (broker の応答 → `tick_network`、`fetch_tick.rs:73`) を PR-2 の合図に乗せる形。
  100 ms の上限 (`DEFAULT_POLL_INTERVAL`) の turn に **今乗っているものの一覧** — fetch のほか、`idle_wait_timeout` の doc は caret
  blink を名指す (`content/event_loop.rs:36-38`)、`tick_network` が拾う WebSocket / EventSource / IDB などの応答も候補 (§9 の 7)。
  完了を拾うものはすべて合図に寄せ、周期の仕事 (caret blink) は期限つきの wake に寄せて、poll の定数を消す。合図に寄せられない
  ものが見つかったら、定数を残す前に PM に返す。worker / SW / iframe thread の loop の `FRAME_INTERVAL` の待ち
  (`worker_thread.rs:214`、`sw_thread.rs:52`) が同じ「完了を拾うための poll」に当たるかの判定。SW の fetch の待ちの loop
  (`drain_host::dispatch_or_buffer_reentrant`) との関係。PR-5 自身の spec coverage map (Fetch の task の queue) と test。
  worker から届く message も、同じ合図で loop を起こす。

### test の方針 (Supported-surface testing)

- **engine-independent** (`elidex-api-crypto`): job の実行 = 今の `ops` の test を job 経由に向け直す。`Send` の assert。取り消しの
  検査点 (seam が取り消しを返すと job が止まる)。
- **VM、決定的に**: 時計にも thread の速さにも依らない。settle は loop が完了を drain した時にしか起きないので、「呼び出しの後、
  microtask checkpoint と `drain_tasks` を済ませても pending」は実 pool でも決定的に書ける。job の開始と完了の時点を test が握るために、
  PR-2 は **手で進める executor** (job を溜め、test が 1 つずつ走らせる) を用意する。これで次を固定する:
  (1) 2 つの完了の間に microtask checkpoint が入る (1 つ目の reaction が 2 つ目の settle より先)。(2) S の失敗は task を待たずに reject
  される (同じ checkpoint で reaction が走る)。(3) 呼び出し → `teardown_document` → job を走らせる、で Promise は pending のまま、
  task は queue に無く、取り消しが立っている。(3') 破棄された document について、crypto の完了・IDB の完了・FileReader の完了の
  task と、期限前の timer (`setTimeout`) を 1 つずつ用意し、`teardown_document` の後に queue と timer を回しても **どれも走らない**
  (PM 1711)。(4) 呼び出し → unbind → bind → 完了、で settle され、得た鍵が使える (PR-0 との交点)。
  (5) job の panic が OperationError の reject になる。
- **loop ごと**: F3 の 5 つの入口それぞれで、完了が次の turn に settle されることを 1 本ずつ (shell は `pump_turn` を 1 turn ずつ回す
  既存の形)。in-process の iframe は「timer が 1 つも無い iframe で完了が settle される」、dedicated worker は「timer が 1 つも無い
  worker で settle される」を含める (どちらも今の loop では drain されない形、F3 / F8)。合図は「待ち時間の上限より前に loop が
  起きた」ことを、時計ではなく turn の数で確かめる。
- **PR-0**: 上の (c)。`CryptoKey` と wasm のそれぞれで、直す前に落ちる test を実行で確かめる。文書が変わる経路ごとに「前の文書の
  鍵が使えない」test を 1 本ずつ。
- **PR-5**: fetch の完了が poll の上限を待たずに settle されること (turn の数で)、caret blink などの周期の仕事が poll の定数なしで
  続くこと。
- **既存の test**: `crates/script/elidex-js/src/vm/tests/tests_crypto/` は `eval` の直後に結果を読む形で、`crypto.subtle` の出現は
  elidex-js 全体で 322 行 (verified 2026-12-11 via `git grep -c 'crypto\.subtle' -- crates/script/elidex-js` の合計)。共有の helper
  (`tests_crypto/mod.rs` の `eval_*`) に「in-flight が 0 になるまで完了を待って drain する」step を入れて吸収する。待ちは channel の
  受信で、sleep と timeout の assert を使わない。
- **WPT**: `crates/tools/elidex-wpt` は WebCryptoAPI の subset を宣言していない (`git grep -n 'subtle' -- crates/tools/elidex-wpt` は
  0 件、対照: `git grep -c 'wpt' -- crates/tools/elidex-wpt` は当たる)。この program は subset を足さない。守るのは上の unit / VM / loop の
  test。

### 上限の再評価 (PM 1706 の 5 と PM 1707、PR-4)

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
`#11-core-browser-parity-deviations` group (h) が持っていたが、**PR-4 に含める** (PM 1707): 上限はすべて資源の上限になり、同じ
種類の上限を 2 つの基準で根拠づけない (設計原則: One issue, one way)。group (h) の該当の行を PR-4 が受け手として書き換えることを
PR-4 の plan に入れる (台帳の反映は PM)。

---

## §6. Risks

- **PR-0 が広がった**: `CryptoKey` の 2 つに加えて wasm の storage 7 つ、IDB の 6 つ、`cache_handle_states` と
  `teardown_document` の guard (PM 1709 / PM 1710 / PM 1714)。`ScriptHostBinding` は export 関数の呼び出しごとに作られる。PR-0 の plan-review で M≥20 か
  交点が 3 軸以上なら、`CryptoKey` と wasm を同じ規則の 2 つの commit に切る (規則の決定は 1 つ、PR は 1 つ)。
- **PR-2 が大きい**: pool の導入・5 つの loop・12 メソッドの切り替え・test の harness が 1 つの PR に入る。PR-1 で段の分割を先に
  済ませること、切り替えが harness の 1 か所であることで抑える。PR-2 の plan-review で M≥20 なら、pool の crate を prereq の commit に
  切る (利用者と同じ PR の中で)。
- **pool の占有**: PR-2 と PR-3 の間は、同時実行数の上限が無いまま並行になる (今は直列)。page は worker の本数だけ長い job を
  並べられる。pool の利用者が crypto だけの間は他の仕事を止めないが、PR-3 を PR-2 の直後に置く (PM 1708)。style / layout が pool を
  使い始める前に PR-3 が着地していること — architect は `dependency-order.md` に「PR-3 → 共有 pool の 2 人目の利用者」の辺を 1 本
  足す (umbrella が origin/main に着地した後、architect r1)。wasmtime の compile は rayon の global pool を使い続けるので (F9)、
  この窓でも crypto の job と wasm の compile は worker を取り合わない。
- **PR-2 と PR-5 の間**: 合図で起きる完了 (crypto) と poll で拾う完了 (fetch) が並ぶ。PR-5 が閉じる (PM 1708)。slot を最後の PR まで
  開けておくので、この中間状態は台帳から見える。
- **PR-5 の広がり**: 100 ms の上限には fetch 以外も乗っている (F4 — caret blink)。「poll をなくす」は完了の経路だけでなく周期の
  仕事の起こし方にも触る。PR-5 の plan の一覧 (§5) で大きさが分かった時点で PM に報告する。
- **同じ file を触る他の仕事**: `content/event_loop.rs` は rAF (`M4-13:#raf-tick`、VM P4) も触る。技術的な依存は無く、衝突は PM の
  スケジュール (architect r1 の注 4)。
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

### 答えが出た問い (draft 1 の Q1〜Q5)

| 問い | 答え | 決めた人 | 反映先 |
|---|---|---|---|
| Q1 共有 pool の置き場所と持ち主 | (A) `crates/core` の小さな crate、shell が作って engine に install する。条件 3 つ (依存の向き・面・上限の持ち主) | architect r1 (R2 の問い) | U-D2 |
| Q2 完了が loop を起こす仕組み | (A) 待ちの境界で起こす。結果の道は VM ごと、合図は loop (thread) ごとに 1 つ・中身なし・loop の側の持ち物・「早く来た timeout」として扱う。`pump_turn` の step 1 と IPC の message の型は変えない。合図に crypto の名を付けない。select か closure かは PR-2 の plan | architect r1 (R2 の問い) | U-D5 |
| Q3 slot を閉じる時点 | (B) 最後の PR の着地まで `#11-webcrypto-ops-not-in-parallel` を開けておく。最後の PR は PR-5 | PM 1707 (PR-5 は PM 1708) | §5 |
| Q4 PR-4 に生成の上限 8192 と import の上限 16384 を含めるか | (A) 含める。上限はすべて資源の上限になる | PM 1707 | U-D8、§5「上限の再評価」 |
| Q5 PR-0 の扱い | (A) umbrella の最初の PR。test は欠陥を実行で再現する。`crypto_key_states` が例外 (a) か component かは PR-0 の plan が決める | PM 1707 | §5 PR-0 |

draft 1 の後に PM が決めたこと (問いの番号は無い):

- **PM 1708**: architect R-4 (fetch の poll の受け手) は slot を立てず **PR-5** を足す。PR-3 は PR-2 の直後。文書が変わる経路の一覧は
  PR-0 の plan。
- **PM 1709**: `#11-worker-loop-pending-tasks-not-drained` は umbrella の外の小さな PR が PR-0 の前に直す。
  `#11-teardown-document-bind-without-unbind-guard` の受け手は PR-0。
- **PM 1710**: `#11-wasm-objects-lose-storage-across-bind-brackets` の受け手は PR-0。条件 (a)〜(d) は §5 PR-0。

### 答えが出た問い (draft 2 の Q6)

- **Q6. `teardown_document` で捨てる task の範囲** → **(A)、PM 1711**。PR-2 は破棄された document の task を **すべての** task
  queue から捨てる (`CacheDeliver`、IDB、`FileRead` などの完了を含む)。根拠は HTML §7.5.10 destroy a document step 5「Remove any
  tasks whose document is document from any task queue (without running those tasks).」。`timer_queue` も PR-2 の範囲に入り、同じ
  破棄の処理で空にする (別の slot は立てない — One issue, one way)。timer の根拠: destroy a document step 3 が salvageable を false に
  し、step 4「Run any unloading document cleanup steps for document that are defined by this specification and other applicable
  specifications.」が走らせる §7.5.9 unloading document cleanup steps の step 5.2「Clear window's map of active timers.」(step 5 の
  条件「If document's salvageable state is false」は破棄では常に真)。加えて §8.7 run steps after a timeout の step 4.1「If global
  is a Window object, wait until global's associated Document has been fully active for a further milliseconds milliseconds (not necessarily consecutively).」により、
  破棄された document (destroy a document step 7 で session history entry の document が null になり、§7.3.3 の fully active に戻らない) の timer は期限が来ても task を作らず、既に queue された timer の task は
  step 5 で取り除かれる。したがって「破棄された document の timer は走らない」は仕様の要求で、`timer_queue` を空にするのはその
  実現 (map of setTimeout and setInterval IDs は仕様では clear されないが、残っても観測できない)。反映先: U-D6 の L2、§3、§5 PR-2。
- 開いている問いは無い。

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

draft 2 で足した棄却 (architect r1 と PM の決定から):

- **pool を `elidex-plugin` に置く (旧 Q1 の B)**: plugin の crate は拡張点の型の置き場で、実行時の資源の置き場ではない
  (*Plugin-first*)。architect r1。
- **pool を `elidex-js` の中に置く (旧 Q1 の C)**: pool は style / layout / decode と共有する engine 全体の資源 (*Layering mandate*、
  *Thread pool は重複させない*)。architect r1。
- **共有 pool を rayon の global pool として作る (`build_global`)**: wasmtime の parallel-compilation が global pool を使っており (F9)、
  入場の上限の外から同じ worker を使われる。
- **同時実行数の上限を VM ごとにだけ置く**: page は worker と iframe で VM を増やせるので I7 を満たせない。単位は pool 全体。
  architect r1 の R-3。
- **上限の単位を PR-3 の plan に送る**: 資源の持ち主を決める構造の決定で、umbrella が決める。architect r1 の R-3。
- **既存の poll (最大 100 ms) に完了を乗せる (旧 Q2 の B)**: 結果を最大 100 ms 遅らせ、poll で辻褄を合わせる (*Ideal over
  pragmatic*、*Concurrency by ownership and phases*)。architect r1。
- **job の実行中だけ待ち時間を縮める (旧 Q2 の C)**: poll の定数を増やす近道。architect r1。
- **合図を IPC の message の型の variant にする**: 4 つの loop の message 型それぞれに variant が要り、`pump_turn` の step 1 の
  「1 turn に message は 1 つ」に合図が混ざる。architect r1。
- **合図を VM ごとに持つ / crypto の名を付ける**: 1 つの loop は複数の VM を回す。名を付けると fetch の完了 (PR-5) が 2 つ目の合図を
  作る (*One issue, one way*)。architect r1。
- **fetch の poll を別の slot に送る**: 合図で起きる完了と poll で拾う完了が共存する strangler を、期限の無い受け手に預けることに
  なる。umbrella の PR-5 にする。PM 1708。
- **PR-2 の着地で slot を閉じ、残りに新しい slot を立てる (旧 Q3 の A)**: 受け手が増える。PM 1707。
- **生成の上限 8192 と import の上限 16384 を group (h) に残す (旧 Q4 の B)**: 同じ種類の上限に 2 つの根拠が残る。PM 1707。
- **PR-0 を別の slot で先に直す (旧 Q5 の B)**: 交点 I4×I6 はこの program の不変条件。PM 1707。
- **wasm の storage の欠陥を PR-0 と別に直す**: 根が同じ規則 (`Vm::unbind` を文書の終わりとして扱う) で、2 回に分けると clear の
  並びに 2 つの読みが残る。PM 1710。
- **worker の loop の drain を PR-2 の中で直す**: crypto と無関係に今ある欠陥 (Cache / IDB / FileReader の task が走らない) で、
  小さく先に直せる。PM 1709。
- **`teardown_document` で crypto の task だけを捨てる (§7 Q6 の B)**: 仕様の step 5 は「any tasks whose document is document」で、
  破棄の規則を variant ごとに持つことになる。PM 1711。
- **`timer_queue` の破棄を別の slot に送る**: task と timer で破棄の処理が 2 つになる (*One issue, one way*)。PM 1711。

---

## §9. 確かめた事実と、まだ確かめていない事実

### 解消した問い (draft 1 の 1〜5。scout の静的な読み @`61a8f960`。「自分で確かめた」と書いた行だけ、この改訂で読み直した)

1. **`teardown_document` は `pending_tasks` も `timer_queue` も空にしない。** `Vm::teardown_document` (`lifecycle.rs:519`〜) →
   末尾で unbind。呼び出しは `engine.rs:418-427`、backstop は `engine.rs:845-846`。自分で確かめた (F7 の grep と `engine.rs` の両方)。
   → L2 の task と timer の破棄は新しい処理 (U-D6、§5 PR-2、§7 Q6 = PM 1711)。
2. **dedicated worker の loop に、timer が無い時に `PendingTask` を drain する経路は無い。** `worker_thread.rs:226-228`、
   `interpreter.rs:68`、`natives_timer.rs:306` / `:334`、`fetch_tick.rs:73` (drain なし)。SW は `sw_thread.rs:466-470` で drain する。
   loop の本体 (`worker_thread.rs:208-228`) と `pump_once` は自分で確かめた。→ F8、PM 1709 の PR が先に直す。
3. **rayon に依るのは wasmtime だけ。** `Cargo.lock:6706`、`Cargo.toml:259-260` / `:273`。自分で確かめた (F9)。→ 独立の pool を
   rayon の ThreadPoolBuilder の build で作る (U-D2)。
4. **shell の `with_bound` は 13 か所すべてが `Vm::unbind` に届く。** `engine.rs:430-448` の `UnbindGuard`。自分で確かめた (F2)。
   `teardown_document` の bind だけが guard の外 (`engine.rs:418`) → PR-0。実行での確認は PR-0 の test。
5. **実行中に入れる host の資源の一覧。** `install_host_data` (`vm/vm_api.rs:137`)、`install_network_handle` (`:675`)、
   `install_idb_backend` (`:701`)、`set_navigation_referrer` (`:187`)、viewport の setter (`vm/vm_api_viewport.rs:39` / `:51` / `:89`)、
   `vm/host/context_config.rs` の `install_web_storage` (`:22`) / `install_cache_storage` (`:49`) / `install_cookie_jar` (`:74`) /
   `set_sandbox_flags` (`:91`) / `set_origin` (`:144`) / `set_iframe_depth` (`:163`) / `set_visibility` (`:174`)、`set_sw_clients`
   (`vm/host/service_worker/mod.rs:180`)、`set_window_entity` (`vm/host/bind.rs:504`)。scout の一覧で、自分では読み直していない。
   executor の install との順序の制約は見つかっていない — PR-2 の plan が一覧を引き直して示す (§5 PR-2)。

### まだ確かめていない事実 (per-PR plan の前に scout に回す問い)

6. **VM が指す文書が変わる経路は、すべて `teardown_document` を通るか** (architect r1 の注 1)。PR-0 の plan が経路を grep の
   artifact つきで列挙する (PM 1708)。通らない経路が 1 つでもあれば、文書の寿命に移した秘密が次の文書に渡る。
7. **100 ms の上限の turn に乗っているものは何か** (PR-5)。`DEFAULT_POLL_INTERVAL` と各 loop の `FRAME_INTERVAL` の待ちで拾われて
   いる完了・周期の仕事の一覧 (fetch、WebSocket / EventSource、IDB、caret blink、ほか)。
8. **wasmtime の parallel-compilation を共有 pool に寄せられるか、寄せるべきか** (wasmtime が rayon の global pool 以外を受け取れるか)。
   この program は決めない — 設計文書 6 章の「pool は 1 つ」の読みとして architect / PM に渡す。
9. **`dispatch_worker_message` (`vm/host/worker_scope.rs:224`) の中で task が drain されるか** (scout が未確認)。PR-2 の worker の入口と
   PM 1709 の PR の両方に効く。
10. **SW の thread がどの process にあるか** (architect r1 が未確認と書いた点)。pool の handle を SW の VM に渡す経路に効く (PR-2)。
11. **wasm の欠陥の症状を実行で確かめる** (F2 の兄弟は scout の静的な読み)。PR-0 の条件 (c) が test で行う。
