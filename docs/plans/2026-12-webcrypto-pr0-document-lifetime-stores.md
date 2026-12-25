# WebCrypto in parallel PR-0 — `CryptoKey`・wasm・IDB・Cache の side-store を bracket の寿命から文書の寿命へ

Status: **draft 3 (PM 1718 / 1719 / 1720)** (2026-12-12)。draft 2 からの差分: PR-0 を PR-0a (guard) と PR-0b (17 の寿命の移動) に
分けた (PM 1718、§5.3)。prereq split A・B を、per-PR plan を持たない移動だけの独立 PR として PR-0 の前に置き、path を split の後のものに
した (§5.4)。§4 D1 の 3 案の節を architect の裁定 r2 (読み N、PM 1719) に置き換え、裁定の注 1〜3 と Q2 の答え (先例の表の訂正、IDB の
transaction の 3 層、N4 を構造で保つ形、B1 の plan への 1 行) を入れた (§4 D1・D2・D3)。PR-0 が taxonomy の見出し「Wrapper-lifetime
taxonomy」を保つ制約を書いた (PM 1720、§4 D2)。例外 (a) を引く箇所を #939 の CLAUDE.md の文面に揃えた。base は origin/main を
merge した `c34cf114`。merge で動いた行は `gc/trace.rs` だけで、本文の `trace.rs` の行はこの改訂で付け直した (verified 2026-12-12 via
`git diff 2615fc1f HEAD -- crates/script/elidex-js/src/vm/mod.rs crates/script/elidex-js/src/vm/object_kind.rs crates/script/elidex-js/src/vm/gc/trace.rs`
の hunk の見出し — `mod.rs` と `object_kind.rs` は行数の増減 0、`trace.rs` は `:548` の後が 6 行上がる)。この改訂で読み直した行は §10。
umbrella = `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md` (draft 3、architect PASS @ `9c3b3648`) の **PR-0** の per-PR plan。
受ける slot: `#11-wasm-objects-lose-storage-across-bind-brackets` (PM 1710、PR-0b)、`#11-teardown-document-bind-without-unbind-guard`
(PM 1709、PR-0a)、umbrella F2 (`CryptoKey` の状態が bracket をまたいで失われる、PR-0b)、IDB と Cache の handle の同じ欠陥 (PM 1714、
slot は立てない — §8、PR-0b)、`#11-idb-transaction-turn-spanning` (PM 1743、PR-0b が閉じる — §8)。
次の gate: `/elidex-plan-review` (architect の review は裁定 r2 で済 — PM 1719) → 前提の PR → PR-0a → PR-0b。前提の PR:
`#11-worker-loop-pending-tasks-not-drained` (PM 1709、umbrella の外、#938 で着地) と、prereq split B (§5.4、PR-0 より前に独立 PR で着地)。
PR-0b はさらに prereq C (IDB の connection ごとの transaction の直列化、`docs/plans/2026-12-idb-connection-transaction-queue.md` (NEW)、
per-PR plan と plan-review が必須 — PM 1737) の後に置く (§4 D1)。順: B → PR-0a ∥ C-1 → C-2 → C-3 → PR-0b (PM 1738 / 1742)。PR-0b は VM-P4 の Slice F (`#11-vm-structured-clone-file-split`) の着地の後 — `structured_clone.rs` の
分割は Slice F が唯一の分割 (PM 1415、PM 1742 が prereq A を取り下げた)。

根拠の段の書き方は umbrella と同じ: 決定の行末に **[仕様]** / **[設計原則: <原則名>]** / **[測定]** / **[VM-defined]**。既存ブラウザの
振る舞い・構造はどの決定の根拠にもしていない。行番号はすべて自分で読んだもの (scout の報告から写した行は §10 に分けた)。

---

## §1. 問題と目的

### 1.1 欠陥 (根は 1 つ、PM 1710)

`Vm::unbind` (`crates/script/elidex-js/src/vm/lifecycle.rs:15`) は bracket の終わりごとに走る。shell は同じ文書のまま
`eval` / timer / event / network の turn をそれぞれ別の `with_bound` で囲み (`crates/shell/elidex-shell/src/lib.rs` に 13、
`crates/shell/elidex-shell/src/pipeline.rs` に 3。verified 2026-12-11 via `git grep -c 'with_bound(' -- crates/shell/elidex-shell/src/lib.rs`
= 13、同じ式で `pipeline.rs` = 3)、guard の `Drop` が必ず `Vm::unbind` に届く (`crates/script/elidex-js/src/engine.rs:430-448`)。
その `Vm::unbind` が次の 17 を **毎回** clear する (path の `host/` は `crates/script/elidex-js/src/vm/host/`):

| # | field | clear の行 | key → value | page から見える症状 (後の bracket で使った時、静的な読み) |
|---|---|---|---|---|
| 1 | `wasm_module_storage` | `lifecycle.rs:483` | `ObjectId` → `WasmModulePayload` | `.expect` の panic (`host/wasm/module.rs:128` ほか、`host/wasm/instance.rs:178`) |
| 2 | `wasm_instance_storage` | `:484` | `ObjectId` → `WasmInstancePayload` | `instance.exports` で panic (`host/wasm/exported_func.rs:86`) |
| 3 | `wasm_memory_storage` | `:485` | `ObjectId` → `WasmMemoryPayload` | `memory.buffer` で panic (`host/wasm/memory.rs:115`) |
| 4 | `wasm_table_storage` | `:486` | `ObjectId` → `WasmTablePayload` | panic (`host/wasm/table.rs:92` ほか) |
| 5 | `wasm_global_storage` | `:487` | `ObjectId` → `WasmGlobalPayload` | panic (`host/wasm/global.rs:94`) |
| 6 | `wasm_exported_func_storage` | `:488` | `ObjectId` → `WasmExportedFuncPayload` | 保持した export 関数の呼び出しが TypeError (`exported_func.rs:272-279`) |
| 7 | `wasm_backed_buffers` | `:489` | ArrayBuffer の `ObjectId` → Memory の `ObjectId` | 保持した `memory.buffer` の `byteLength` が黙って 0 (`host/array_buffer.rs:202-213` が `body_data` の枝に落ちる) |
| 8 | `crypto_key_states` | `:498` | `ObjectId` → `CryptoKeyData` | brand check が落ちて TypeError (`host/crypto_key.rs:167-190`、`host/subtle_crypto/marshal/key.rs:22`) |
| 9 | `crypto_key_js_cache` | `:499` | `ObjectId` → 2 つの `ObjectId` | 8 と同じ (brand check が先に落ちる) |
| 10 | `idb_database_states` | `:192` | `ObjectId` → `IdbDatabaseState` | `db.transaction()` が TypeError「IDBDatabase state missing」(`host/indexeddb/database.rs:234-239`)、`db.name` が黙って `""` (`:84-90`)、`db.version` が黙って 0 (`:317`) |
| 11 | `idb_key_range_states` | `:194` | `ObjectId` → `IdbKeyRange` | `range.includes(k)` が黙って false (`host/indexeddb/key_range.rs:116-121`) |
| 12 | `idb_request_states` | `:190` | `ObjectId` → `IdbRequestState` | 未読 (`host/indexeddb/request.rs:320`・`:349` の lookup の枝。§10 U2) |
| 13 | `idb_transaction_states` | `:191` (先に `:183-189` が開いた backend の transaction を abort) | `ObjectId` → `IdbTransactionState` | 未読 (`host/indexeddb/txn.rs:394`・`:405` は `and_then` で黙って空になる形。U2) |
| 14 | `idb_object_store_states` | `:193` | `ObjectId` → `IdbObjectStoreState` | 未読 (U2) |
| 15 | `idb_index_states` | `:195` | `ObjectId` → `IdbIndexState` | 未読 (U2) |
| 16 | `idb_cursor_states` | `:196` | `ObjectId` → `IdbCursorState` | 未読 (U2) |
| 17 | `cache_handle_states` | `:203` | `ObjectId` → `CacheHandleState` (cache の名前) | `cache.*()` が TypeError「Cache handle has no internal state」(`host/cache/natives.rs:55-67`) |

wrapper (JS の object) は VM の heap に残るので、後の bracket の script はそれを使える。panic の `.expect` は wasm の host に
13 (verified 2026-12-11 via `git grep -c 'brand-check guarantees storage entry exists' -- crates/script/elidex-js/src/vm/host/wasm`
= exported_func 1 / global 2 / instance 1 / memory 2 / module 3 / table 4)。IDB と Cache の host は brand check が `ObjectKind` だけを
見て、state の lookup で TypeError か既定値に落ちる (panic の `.expect` は「checked above」の形だけ — `cursor.rs:383` ほか)。
症状の欄は **静的な読み** で、実行での再現は §6 の最初の step (PM 1710 の条件 (c)、IDB と Cache は PM 1714)。

IDB の 12〜16 の症状 (未読) について: IDB の task (`PendingTask::IdbDeliver` ほか) は同じ bracket の `drain_tasks` で流れ
(`crates/script/elidex-js/src/vm/interpreter.rs:66-68`、`engine.rs:169-171`)、transaction は request list が空になった checkpoint で
auto-commit する。したがって request / transaction / store / index / cursor の wrapper は、ふつう作った bracket の中で役目を終え、
後の bracket で使うと仕様どおりでも `TransactionInactiveError` になる操作が多い。後の bracket で見える差は属性の読み (`req.result`、
`tx.db` 等) に限られる見込みで、**症状が無い可能性がある**。それでも PR-0 で動かす理由は §4 D1 の判定表 (u7) と §2 J8。

window と iframe の VM だけの欠陥 — worker と SW の VM は `bind_worker` の後 unbind しない
(`crates/script/elidex-js/src/vm/worker_thread.rs:171`「The VM is never `unbind`-ed」、`:193`、`crates/script/elidex-js/src/vm/sw_thread.rs:205`)。

あわせて、`teardown_document` の bind だけが guard を通らない (`engine.rs:418-427`: `self.bind(ctx)` → `self.vm.teardown_document()`)。
途中で unwind すると VM は bound のまま残り、`Drop` の backstop は bound の VM を skip する (`engine.rs:845-847`)。

### 1.2 読んで分かった、umbrella の記述と違う事実

- **N1. wasm の adapter は bind ごとの `ScriptHostBinding` を保持していない。** `ScriptHostBinding<'a>` は `&'a mut SessionCore` と
  `&'a mut EcsDom` を持つ借用の型で (`crates/script/elidex-wasm-runtime/src/handle.rs:46-50`)、map に入れておけない。作られるのは
  **呼び出しのたび**: `call_wasm_exported_function` がその時点の bind から `document` と session / dom を取り
  (`host/wasm/exported_func.rs:296-318`、bound でなければ TypeError)、`WasmFunc::call` の中の guard が `HostState` を bind して
  戻る時に必ず unbind する (`handle.rs:180-188`、`crates/script/elidex-wasm-runtime/src/host/state.rs:114-138`)。呼び出しの間の
  `HostState` の pointer は null (`state.rs:61-65`)。JS の関数を import する経路はまだ無い (`instantiate` は空でない import を
  `LinkError` にする、`crates/script/elidex-wasm-runtime/src/runtime.rs:115-127`、`host/wasm/instance.rs:16-17`、slot
  `#11-wasm-user-import-host-fn-builder`)。したがって `lifecycle.rs:465-470` の comment「call adapters also carry a
  `ScriptHostBinding` … sourced from the outgoing bind」は **事実と合わない** — storage を残しても古い pointer は残らない。
  条件 (f) の「binding に依る部分を bind ごとに張り直す」設計は、既にある「呼び出しごとに張る」形で満たされている (§4 D5)。
- **N2. `wasm_backed_buffers` の key は entity ではない。** comment (`lifecycle.rs:470-472`) は「ArrayBuffer ObjectIds whose
  entity space is rebuilt on rebind」と書くが、key も value も VM の heap の `ObjectId` で、bind をまたいで作り直されるものは無い。
- **N3. 17 のどれも `Entity` を持たない。** key は wrapper 自身の `ObjectId`、値は所有データか engine-bridge の handle か別の
  `ObjectId` か名前 (`crates/script/elidex-js/src/vm/wasm_payload.rs:50-133`、`crates/script/elidex-js/src/vm/mod.rs:1177`、`:1193`、
  `:2254-2330`)。IDB と Cache の host に `Entity` の参照は無い (verified 2026-12-11 via
  `git grep -n -w -E 'Entity|entity_bits' -- crates/script/elidex-js/src/vm/host/indexeddb crates/script/elidex-js/src/vm/host/cache`
  = 0 行。対照: 同じ式で `host/node_proto.rs` は 10 行)。したがって 17 は CLAUDE.md の例外 (a) の対象外 — #939 の後の文面は
  「entity を参照しない `ObjectId` / 名前が key の表は本ルールの対象外で、本項を clear の理由に引かない (寿命は仕様と同じ taxonomy の
  class が決める)」(CLAUDE.md の Side-store→component 判定ルール、例外 (a))。今の IDB と wasm の clear の comment が例外 (a) を引いて
  いるのは、この文面に対する誤った引用 (§4 D1)。
- **N4. 生きている VM が別の文書に張り替えられる経路は production に無い。** `ElidexJsEngine::new()` を呼ぶのは
  `crates/shell/elidex-shell/src/pipeline.rs:226` の 1 か所だけで (verified 2026-12-11 via
  `git grep -n 'ElidexJsEngine::new()' -- crates` から test を除いて 1 行)、pipeline は `dom` と `runtime` を一緒に所有し、
  文書の交代は pipeline ごとの差し替え (§4 D3 の一覧)。同じ読みが既に 3 か所に書かれている: `lifecycle.rs:316-320`
  (「a live `Vm` only ever rebinds the SAME `EcsDom` (navigation allocates a NEW `Vm`)」)、
  `crates/script/elidex-js/src/vm/host/media_query.rs:184-190`、`docs/plans/2026-06-agent-scoped-ecsdom-world.md` §1.3
  (「every `unbind`→`bind` re-binds the *same* World」)。今この事実を支えているのは「pipeline の field を個別に代入する行が無い」という
  grep の事実で (§4 D3)、このうち別の World への張り替えは C1 の拒否 (`WorldBinding`、
  `docs/plans/2026-12-vm-unbind-c1-world-binding.md`) が保ち、経路ごとに新しい VM になることは PR-0b の test の pin で保つ
  (§4 D3-5、裁定 r2 の注 2)。
- **N5. 同じ形の先例が着地済み。** `docs/plans/2026-07-per-batch-unbind-document-lifetime-plan.md` (slot
  `#11-per-batch-unbind-document-lifetime-state`、#459) は Custom Elements の registry と `navigator.serviceWorker` の client 状態を
  「per-turn の `unbind` に誤って置かれた文書の寿命の clear」として `teardown_document` に移した。その時に `lifecycle.rs:411-434` の
  3 class の taxonomy (見出し「Wrapper-lifetime taxonomy」、`:411`) が書かれた。PR-0b はその taxonomy の class 2 に 17 を足す
  (新しい class は作らない)。
- **N6. IDB と Cache の backend は VM ごとか origin の共有で、bracket の clear と関係が無い。** IDB の backend は shell が入れず
  (`install_idb_backend` の呼び出しは shell に無い — verified 2026-12-11 via `git grep -n -w 'install_idb_backend' -- crates` が
  `engine.rs:787-788`、`vm/vm_api.rs:701`、`elidex-script-session` の trait だけ)、`ensure_idb_backend` が VM ごとに in-memory の
  backend を作る (`host/indexeddb/mod.rs:289-299`、`Rc`)。Cache の backend は `HostData` が持ち (`host_data/mod.rs:310-320`)、
  `HostData::unbind` は pointer と epoch だけを触る (`host_data/engine_feature/bind.rs:118-126`)。したがって
  `host/cache/backend.rs:49-50` と `host_data/mod.rs:317-319` の「in-memory の backend は `Vm::unbind` で失われる」は **事実と合わない**
  (VM と一緒に落ちる)。`cache_handle_states` の clear の comment (`lifecycle.rs:197-202`) の「rebind 後に前の bind の store を見せない」は
  別 origin への rebind を前提にしていて、N4 によりその経路は無い。

### 1.3 目的

1. 17 の side-store が bracket をまたいで生き残り、wrapper が参照されている限り使える。 **[仕様: Web Cryptography API §13.3 /
   WASM JS API 2 §4.1・§4.2 / Indexed Database API 3.0 §2.1.1 / Service Workers §5.4]**
2. 文書の終わり (VM が指す文書が替わる・無くなるすべての経路) で 17 が clear され、新しい文書が古い wrapper とその秘密を暗黙に
   引き継がず、開いた IDB の backend の transaction は abort される (保証の範囲は §4 D3-2 — export 済みの byte と実行中の job が持つ
   参照までは clear が消さない)。 **[設計原則: Security by structure]**
3. `teardown_document` の bind が `with_bound` と同じ guard の bracket を通り、bracket の形が 1 つになる。
   **[設計原則: One issue, one way]**
4. 「`Vm::unbind` は文書の終わりではない」という規則が taxonomy と field の doc に 1 回だけ書かれ、`Vm::unbind` の clear の 15 群の
   すべてがその規則の同じ判定で分類される (§4 D1 の判定表、PM 1714)。17 の clear の理由の comment (cross-DOM rebind、例外 (a) の
   誤った引用) が事実に合う形に直る (裁定 r2 の 1)。 **[設計原則: One issue, one way]**

範囲外 (受け手は §4 D1 の判定表と D3-4): entity を参照する per-bracket の clear (u2・u4・u5・u6・u10 —
umbrella (`docs/plans/2026-12-vm-unbind-held-object-state.md`)、u11 — `#11-cross-batch-wrapper-identity` と B1)、sessionStorage の寿命 (u12 — `#11-session-storage-cleared-per-turn`)、OOP iframe の thread が
`teardown_document` を明示的に呼ばないこと (umbrella PR-2、PM 1714)。

---

## §2. 同時に満たす不変条件と交点 (edge-dense: 5 軸)

| # | 不変条件 |
|---|---|
| J1 | **bracket をまたぐ生存**: 17 の entry は `Vm::unbind` で消えない。wrapper が到達可能な間、entry がある |
| J2 | **brand と entry の対**: wrapper の brand check が通る ⇔ side-store に entry がある。host の `.expect` / index / 既定値の fallback はこの対に依る |
| J3 | **GC との lockstep**: entry の寿命 ⊆ wrapper の寿命。sweep が collect された key の entry を落とす (`ObjectId` は再利用されるので、残った entry は別の object に鍵の素材を結びつける — 正しさの条件、`vm/mod.rs:1171-1174`) |
| J4 | **文書の終わりでの解放と秘密の非継承**: VM が指す文書が終わる経路のすべてで 17 が空になる。次の文書の script は前の文書の鍵に届かない |
| J5 | **bracket の形は 1 つ**: bind したら guard が unbind する。document の解放も同じ bracket の中で走る。`Drop` の backstop は unbound の VM にだけ走る |
| J6 | **wasm の結合の不変条件**: `wasm_backed_buffers[buf] == mem` ⇔ `wasm_memory_storage[mem].view.is_some()` (`host/array_buffer.rs:254-258`)。7 つは一緒に生き、一緒に消える |
| J7 | **host binding は呼び出しごと**: wasm の呼び出しが見る session / dom / document は、その呼び出しの時点の bind のもの |
| J8 | **IDB の結合の不変条件**: 7 つは互いを `ObjectId` で指す (request → transaction、transaction → database、store → transaction、index → store、cursor → source / request)。7 つは一緒に生き、一緒に消える。開いた backend の transaction (`backend_txn`) は state を落とす前に必ず abort する (`IdbTransaction` に `Drop` の rollback は無い — `host/indexeddb/mod.rs:156-159`) |

交点 (1 行 = 1 つの機構の決定):

- **J1×J2**: `Vm::unbind` から 17 の clear を消す。これで document が生きている間は対が保たれ、13 の `.expect` は書かれた前提
  (「brand-check guarantees storage entry exists」) どおりになる。
- **J1×J3**: per-bracket の clear が無くなると、entry を落とすのは sweep だけになる。sweep は 17 すべてを prune している
  (今の `crates/script/elidex-js/src/vm/gc/collect.rs:1478-1479` が crypto の 2 つ、`:1557-1568` が wasm の 7 つ、`:1700-1720` 近くが
  IDB、`:1734` が Cache。どれも phase 4 の中で、prereq B の後は `crates/script/elidex-js/src/vm/gc/prune.rs` (NEW: prereq B が作る —
  §5.4) の `VmInner::prune_side_stores` (NEW: prereq B) に移る。verified 2026-12-11 via
  `git grep -n 'wasm_[a-z_]*_storage\|wasm_backed_buffers\|crypto_key_states\|crypto_key_js_cache\|cache_handle_states' -- crates/script/elidex-js/src/vm/gc/collect.rs`。
  IDB の 7 つの prune の全行は §10 U6)。trace は instance → module、memory → buffer、export 関数 → instance、`CryptoKey` → cache の
  2 つ、IDB の handler / listener / result / source / transaction を mark する (`gc/trace.rs:1158-1198`、`:745-754`、IDB の arm)。
  足す機構は無い。bracket をまたいだ prune を test で固定する (§6 L1)。
- **J1×J6**: 7 つを同じ場所で扱う (同じ clear の並びを同じ関数に移す)。1 つだけ残す・1 つだけ消す形を作らない。
- **J1×J8**: IDB の 7 つと abort の loop (`lifecycle.rs:183-189`) を同じ関数に一緒に移す。database だけ残して transaction を落とす
  形を作らない (`tx.db` が state の無い transaction から辿られる)。
- **J1×J7**: storage は残り、binding は残らない (N1)。後の bracket の呼び出しは `ctx.host_if_bound()` からその bracket の binding を
  取る。unbound で呼ばれたら今と同じ TypeError (`exported_func.rs:299-303`)。
- **J2×J4**: 文書の解放の後、同じ VM の heap には wrapper が残る (production ではその VM で script はもう走らないが、
  `teardown_document` の後に同じ `Vm` を bind し直す test の経路は既にあり、その経路の整合は #459 で守る対象になった —
  `lifecycle.rs:598-611`)。解放の後は対が崩れるので、**brand check が entry の有無も見る** (`CryptoKey` と `Cache` が既にしている形に
  wasm の 5 種類と IDB の 7 種類を揃える)。解放後の wrapper は TypeError で、panic も黙った既定値も返さない (§4 D4)。
- **J4×J6**: 解放の時、`wasm_backed_buffers` に載っている ArrayBuffer は既存の `array_buffer_detach` で detach してから 7 つを
  clear する。黙って長さ 0 の「生きた」buffer を残さない (§4 D4)。
- **J4×J8**: 解放の時、開いた `backend_txn` を abort してから IDB の 7 つを clear する (今 `Vm::unbind` にある loop をそのまま移す)。
  abort に要るのは `VmInner::idb_backend` だけで binding は要らない。
- **J3×J4**: 解放 (clear) と sweep (prune) は同じ entry を落とす 2 つの経路。どちらが先でも結果は同じ (map の remove。IDB の prune も
  開いた transaction を abort してから落とす — 今の `gc/collect.rs:1700-1712`、prereq B の後は `gc/prune.rs`)。解放の後の sweep は空の map を走る。
- **J4×J5**: 解放は bound の時 (明示の `teardown_document`) にも unbound の時 (`Drop` の backstop) にも走る。17 の clear と abort と
  detach は binding を要らないので、どちらでも同じ結果。unwind しても guard が unbind するので、backstop は skip されない。
- **J4×J7**: 文書の解放で wasm の store ごと落ちる (`WasmStoreHandle` は `Rc`、payload が最後の持ち主)。解放後に binding を
  必要とする呼び出しは brand check で止まる。
- **J5×J2**: `teardown_document` の中の clear が走った後、guard の unbind までの間に script は走らない (closure は解放の 1 呼び出し
  だけ)。

---

## §3. Spec coverage map

引用は 2026-12-11 に `.claude/tools/webref` で引いた (`body webcrypto cryptokey-interface-internal-slots`、
`body webcrypto cryptokey-interface-members`、`body webcrypto cryptokey-interface-serializable`、`body wasm-js-api-2 store`、
`body wasm-js-api-2 instances` / `memories` / `tables` / `globals` / `modules` / `exported-function-exotic-objects`、
`dfn wasm-js-api-2 'object cache'`、`body html destroy-a-document`、`body IndexedDB-3 database-connection`、`heading IndexedDB-3 4`、
`body service-workers cache-interface`、`heading service-workers 5.4`、`coverage-map` で表の骨組み)。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web Cryptography API §13.3 CryptoKey internal slots | — | 「All CryptoKey objects have internal slots named [[type]], [[extractable]], [[algorithm]], [[algorithm_cached]], [[usages]], [[usages_cached]], and [[handle]]」— slot は object のもので、object が生きている限りある | `crypto_key_states` (type / extractable / algorithm / usages / handle) と `crypto_key_js_cache` (2 つの cached)。`Vm::unbind` の clear を消す | ✓ | yes |
| Web Cryptography API §13.4 CryptoKey interface members | — | `type` / `extractable` は slot を反映、`algorithm` / `usages` は cached の object を返す | `require_crypto_key_this` と 4 つの accessor (`host/crypto_key.rs:175-264`)。code は変えず doc だけ直す | ✓ | yes |
| Web Cryptography API §13.5 Serialization and deserialization steps | serialization 1–5 | 5 つの slot を読む | `clone_crypto_key` (今の `host/structured_clone.rs:764`) の `crypto_key_states.get` (`:772`)。code は変えず doc (`:762`) だけ直す。Slice F (`#11-vm-structured-clone-file-split`) の後は F の plan が決めた file (PM 1742) | ✓ | yes |
| Web Cryptography API §14.3.3 The sign method | — | key の引数を使う 12 メソッドの代表 (段の分割は umbrella §3)。後の bracket で鍵を引数に渡す | `require_crypto_key_arg` (`host/subtle_crypto/marshal/key.rs:22-40`)。code は変えず doc だけ直す | ✓ | yes |
| WASM JS API 2 §4.1 Interaction of the WebAssembly Store with JavaScript | — | 「Each agent has an associated store」— store の寿命は agent | wasm の 7 つの寿命。`Vm::unbind` の clear を消す | ✓ | no |
| WASM JS API 2 §4.2 WebAssembly JS Object Caches | — | Memory / Table / Global / Exported Function の object cache は「the surrounding agent's associated」cache | `wasm_memory_storage` / `wasm_table_storage` / `wasm_global_storage` / `wasm_exported_func_storage` と `exports_id` の同一性 | ✓ | no |
| WASM JS API 2 §5.1 Modules | — | `moduleObject.[[Module]]` / `[[Bytes]]` を読む static method 3 つと Instance の構築 | `wasm_module_storage`、`require_module` (`host/wasm/instance.rs:115`)、`require_module_argument` (`host/wasm/module.rs:222`) に entry の有無の検査 | ✓ | yes |
| WASM JS API 2 §5.2 Instances | — | 「The getter of the exports attribute of Instance returns this.[[Exports]]」 | `native_wasm_instance_exports_get` (`host/wasm/instance.rs:82-112`) に entry の有無の検査 | ✓ | yes |
| WASM JS API 2 §5.3 Memories | refresh the Memory buffer 5.1 | `[[Memory]]` / `[[BufferObject]]`。fixed length の buffer は `DetachArrayBuffer(buffer, "WebAssembly.Memory")` で付け替える | `require_memory_this` (`host/wasm/memory.rs:181`) に entry の有無の検査。`wasm_backed_buffers` は 7 つと一緒に生きる | ✓ | yes |
| WASM JS API 2 §5.4 Tables | — | `this.[[Table]]` | `require_table_this` (`host/wasm/table.rs:198`) に entry の有無の検査 | ✓ | yes |
| WASM JS API 2 §5.5 Globals | — | `global.[[Global]]` | `require_global_this` (`host/wasm/global.rs:175`) に entry の有無の検査 | ✓ | yes |
| WASM JS API 2 §5.6 Exported Functions | — | `[[FunctionAddress]]` は「the surrounding agent's associated store」に対する address。call an Exported Function | `call_wasm_exported_function` (`host/wasm/exported_func.rs:266`)。既に entry が無ければ TypeError。binding は呼び出しごと (N1) | ✓ | yes |
| Indexed Database API 3.0 §2.1.1 Database connection | — | 「If the execution context where the connection was created is destroyed (for example due to the user navigating away from that page), the connection is closed」— connection の寿命は execution context (文書)。bracket は境界でない | `idb_database_states` ほか IDB の 7 つの寿命。`Vm::unbind` の clear と abort の loop を `release_document_state` へ | ✓ | yes |
| Indexed Database API 3.0 §4.4 The IDBDatabase interface | — | `name` / `version` / `transaction()` は connection を読む | `require_db_this` (`host/indexeddb/database.rs:34`) に entry の有無の検査 | ✓ | yes |
| Indexed Database API 3.0 §4.7 The IDBKeyRange interface | — | range は object の値 (connection に依らない) | `require_key_range_this` (`host/indexeddb/key_range.rs:26`) に entry の有無の検査 | ✓ | yes |
| Indexed Database API 3.0 §4.1 The IDBRequest interface | — | `result` / `error` / `readyState` は request の状態 | `require_request_this` (`host/indexeddb/request.rs:282`) に entry の有無の検査。§4.5 / §4.6 / §4.9 / §4.10 の 4 つ (`object_store.rs:49`、`index.rs:78`、`cursor.rs:181`、`txn.rs:275`) も同じ形 | ✓ | yes |
| Service Workers §5.4 Cache | — | 「A Cache object represents a request response list」— object と list の結びつきは object の寿命 | `cache_handle_states`。`require_cache_name` (`host/cache/natives.rs:55-67`) は既に entry を見る。clear を `release_document_state` へ | ✓ | yes |
| WHATWG HTML §7.5.10 Destroying documents | destroy a document 1–9 | 9 step のどれも JS の object や agent の store を壊さない (「Even after destruction, the Document object itself might still be accessible to script」) | `Vm::teardown_document` (の本体 `release_document_state`) に 17 の clear を足す。clear すること自体は仕様の要求ではない (§4 D2) | ✓ | no |
| ECMA-262 §25.1.3.5 DetachArrayBuffer ( arrayBuffer [ , key ] ) | — | detach した buffer の長さは 0、操作は TypeError | 文書の解放で wasm-backed の buffer に既存の `array_buffer_detach` (`host/array_buffer.rs:259`) を呼ぶ。呼ぶ時点は VM が決める | ✓ | no |

**Breadth**: K=6 specs、M=19 entries (verified 2026-12-11 via `python3 .claude/skills/elidex-plan-review/preflight.py` の
`total entries (M): 19`・`unique specs (K): 6`)。**Split decision**: K≥6 なので分割 default の域 (`SPLIT-DEFAULT`)。仕様の軸では
分けず、1000 行の軸で guard (PR-0a) と移動 (PR-0b) に分けた (PM 1718、§5.3)。仕様の軸で 1 つの規則の PR (PR-0b) を保つ理由: 6 つの仕様のうち振る舞いを変える行は「clear の場所」の 1 つの規則に集まり、
wasm と IDB の行は同じ形 (brand check に entry の検査を足す) の繰り返しで、規則の決定を store ごとの PR に分けると clear の並びに
2 つの読みが残る (umbrella §5「PR-0 に wasm を入れる」、PM 1710、PM 1714 の Q3)。preflight の label の表に WASM JS API・Indexed
Database API・Service Workers が無いので、その 13 行は citation の自動検査の対象外 (`unmapped-label`) — 節の番号と題は上の
`heading` / `coverage-map` の出力から写した。

### §3.1 User-input touch audit

- page が動かせる入力: 鍵・wasm・IDB・Cache の object を **どの turn で作り、どの turn で使うか** (script の構造そのもの)。timer の
  callback、event の listener、fetch の後の reaction、`await` の続きは、作った bracket と別の bracket で走る。今は wasm で panic に届く
  (page content から届く release の abort)、IDB と Cache は TypeError か黙った既定値。直した後は使えるようになるだけで、新しい入力の
  経路は増えない。
- page が増やせる量: bracket をまたいで生きる entry の数。上限は wrapper の到達可能性 (GC) で、今も 1 つの bracket の中では同じ式。
  per-bracket の clear が「上限」として働いていたわけではない (wrapper と store 本体は heap に残っていた)。IDB の backend の
  transaction は auto-commit (checkpoint) と GC の prune と文書の解放の 3 つで閉じる。bracket をまたいで開いたまま残る transaction は
  production の経路で作れる (§10 U9 の答え: animation の microtask checkpoint の bracket)。何が起きるかと、PR-0b の前に prereq C が
  connection ごとの直列化を入れること (PM 1737) は §4 D1「IDB の transaction の 3 層」。
- 隣接する既存の面: (i) `structuredClone(key)` は entry が無いと DataCloneError (今の `structured_clone.rs:772-776`、VM-P4 の Slice F (`#11-vm-structured-clone-file-split`) の後の file は F の plan が決める) — 直した後は後の
  bracket でも clone できる。露出の増減なし (鍵は同じ heap の中)。(ii) `clear_crypto_instance_cache` (`lifecycle.rs:364`) は payload の
  無い singleton の slot で、taxonomy の class 1 の「redundant-but-benign」— 触らない (§4 D1 の判定表 u13)。(iii) realm の global が
  同じ `Vm` の rebind をまたいで残る既知の面 (`lifecycle.rs:382-407`、B1 が受ける) — §4 D3-2 の「秘密の境界は VM の heap」の前提で、
  PR-0 は広げない。(iv) Cache の backend は origin の共有で、cache の名前は秘密でない。wrapper を残しても、同じ origin の同じ文書が
  既に `caches.open` で得られる list 以上のものは見えない。

---

## §4. 設計の決定

### D1. 例外 (a) の読みと、15 群への当てはめ — **読みは architect の裁定 r2 (PM 1719)、当てはめは PM 1714**

**裁定** (`elidex-pm-trial/handoff/architect/rulings/2026-12-11-unbind-clear-scope.md` **r2**、採る = PM 1719。CLAUDE.md の文面の改訂は
user が承認し #939 で着地 — PM 1720): **読み N**。

1. 例外 (a) とその clear は、**entity を参照する per-VM の表** (key か値に `Entity`、または entity を包む wrapper) の規則である。
   entity を参照しない `ObjectId` / 名前が key の表は判定ルールの対象外で、例外 (a) を clear の理由に引けない。その寿命は仕様が決め
   (object / agent / execution context)、置き場は `lifecycle.rs` の taxonomy の class。17 は class 2 で、`Vm::unbind` をまたぐ。
   **[設計原則: ECS-native first (判定ルール自身の主語)]**
2. 「clear が守るのは DOM の交代であって bracket の終わりではない」は #459 で既に記録された読みで、裁定はそれを保つ。
   **[ratify 済みの記録]**
3. entity を参照する表 (u2・u4・u5・u6・u10・u11) の clear を今 文書の境界に移すべきかは決めない。その表の理想の最終形は component
   (B1 の後) か wrapper の同一性の設計で、受け手 (`#11-cross-batch-wrapper-identity`、B1) が既にある。**PR-0 はそれらを動かさず、
   受け手が決める。** **[設計原則: ECS-native first の最終形、受け手の所在]**
4. 案 B (`Vm::unbind` の呼び出しごと) は棄却。 **[仕様: Web Cryptography API §13.3、Indexed Database API 3.0 §2.1.1、WASM JS API 2 §4.1]**

#939 の後の CLAUDE.md の文面 (Side-store→component 判定ルール、例外 (a)) はこの裁定を写している: 「clear が防ぐのは、World が替わった後に
古い entity の参照を解決し直すことで、`with_bound` の bracket の終わりそのものではない」「entity を参照する既存の表をいつ clear するかは
表ごとの判断で、wrapper-lifetime taxonomy (`git grep -n 'Wrapper-lifetime taxonomy' -- crates/script/elidex-js`) と各 clear の comment が
指す受け手が正」「entity を参照しない `ObjectId` / 名前が key の表は本ルールの対象外で、本項を clear の理由に引かない」。同じ文の grep
(`git grep -n 'must be cleared on unbind' -- crates/script/elidex-js`) は今 2 行に当たり (`lifecycle.rs:159` = DnD / touch、`:175` = IDB。
verified 2026-12-12)、PR-0b が IDB の comment を書き直した後は `:159` の 1 行 (entity を参照する表) になって文面と合う。

**直す comment** (例外 (a) の誤った引用、または「次の bind = 別の DOM」の前提): wasm (`lifecycle.rs:461-474`「cross-DOM rebind
invalidates per CLAUDE.md side-store→component rule "per-VM identity handle (一時的例外)"」)、IDB (`:172-182`「per-VM identity handles …
cross-DOM-aliasing per the side-store→component rule exception (a)」)、`CryptoKey` (`:490-497`「clear on unbind so it does not leak into the
next bind cycle」)、Cache (`:197-202`「must not observe the prior bind's store after a rebind」)。書き直した後の comment は例外 (a) を
引かず、taxonomy の class 2 と判定の段 (下の r5) を指す (§4 D2)。

**先例** (両側。裁定 r2 の注 1・注 3 で訂正した形。行は自分で読んだもの):

| 側 | 先例 | 何の証拠か / PR-0 との関係 |
|---|---|---|
| 文書 | primary の wrapper (`Entity` が key、値が `ObjectId`) を `unbind` で残し (`lifecycle.rs:149-155`)、`teardown_document` で落とす (`:565`) | bracket をまたぐ `el === el`。entity を参照する表でも、bracket の clear が無条件でない例 |
| 文書 | CE の registry と SW の client 状態を `teardown_document` に移した #459 (`docs/plans/2026-07-per-batch-unbind-document-lifetime-plan.md:25`・`:54`「A per-turn unbind is not a document-teardown event」) | 移した群についての証拠と、「per-turn の unbind は文書の終わりではない」の記録。同じ「Decision on record」は per-turn に残す例 (異 DOM への rebind の scrub、dispatcher、IDB の rollback) も挙げているので、「`Vm::unbind` の clear はすべて文書へ」という一般命題の証拠には数えない (注 3) |
| 文書 | `lifecycle.rs:316-320`、B1 の plan §1.3 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md:96-103`) | 生きている `Vm` は別の DOM に張り替えられない (N4)。PR-0b はこれを構造で保つ (§4 D3-5) |
| 文書 | umbrella の構造 review (architect r1、umbrella I2×I3) | 例外 (a) の clear は entity を key にした表の話 |
| 文書 | PM 1714 (Q3) | IDB の 7 つと `cache_handle_states` を PR-0 で文書の寿命に移す |
| (bracket で消さないだけ) | realm の singleton (`:365-378`)、GC だけで刈る `vm_event_listeners` / `listener_store` (`:386-388`)、detach 済みの buffer の集合 (`vm/mod.rs:1768`)、`HostData::window_entity` (`vm_api.rs:228-243`) | 「bracket で clear しない」証拠まで。「`teardown_document` で clear する」証拠ではない (注 3) |
| bracket | #459 の plan `:502` (§8 Carve list):「the txn state must be aborted every turn (genuinely per-turn, STAYS §4)」 | **PR-0b が覆す**。abort は文書の終わりと GC に移る。bracket の終わりに開いた backend の transaction が残る時に何が起きるかは下の「IDB の transaction の 3 層」 |
| bracket | #459 の plan §8 (`:499-508`): `idb_database_states` の生存は per-bracket の rollback と絡むので `#11-idb-connection-queue` に渡した | **PR-0b が受ける**: database を rollback ごと (abort の loop と 7 つを 1 つの塊で) 文書の終わりに移すので、絡みが解ける。slot への注は §8 |
| bracket | #459 の plan の「STAYS」(`:335-343`) | 群ごとに理由が違う — bind / install との対 (dispatcher、range ほか)、dispatch の一時状態 (SW の worker 側)、unbound の時の null 安全 (global の `entity_bits`)、cross-DOM aliasing (live collection、secondary の wrapper、DnD / touch、IntersectionObserver の root)、IDB の rollback。u11 (slotchange の signal、notify の microtask と flag) は STAYS の行から漏れている (注 3)。PR-0b が覆すのは IDB の行だけ |
| bracket | CLAUDE.md の旧文面「それまでの正は per-VM HostData (unbind-clear)」 | #939 で消えた。旧文面を引いた u7・u14 の comment は PR-0b が直す |
| bracket | u2・u4・u5・u6・u10・u11 (entity を参照する表) は今も bracket ごとに clear (`el.classList` の同一性は bracket をまたがない) | PR-0 は動かさない。受け手が決める (裁定 3) |
| bracket | taxonomy の class 3 の文が「IDB caches」を名指す (`lifecycle.rs:432-434`) | class 2 の拡張と対で直す (§4 D2、注 3) |

**IDB の transaction の 3 層** (裁定 r2 の注 1。17 の表が bracket をまたぐことは、transaction を文書の終わりまで active にする許可ではない):

- **(i) JS の状態の行** (`idb_*_states` の 7 つ): 文書の寿命 (r5)。bracket をまたぎ、GC の prune と文書の解放で落ちる。
- **(ii) transaction の状態** (active / inactive、commit / abort): PR-0b は変えない。task の後の microtask checkpoint の「cleanup Indexed
  Database transactions」(`natives_promise.rs:353` の `idb_cleanup_transactions`、本体は `host/indexeddb/mod.rs:369`) が inactive にし、
  request list が空なら auto-commit する (`host/indexeddb/txn.rs:32` の `commit_transaction`)。これは bracket と無関係に、作った task の
  中で走る。 **[仕様: Indexed Database API 3.0 の transaction の寿命。bracket が境界でないこと: §2.1.1]**
- **(iii) backend の handle** (`backend_txn`。今 (prereq C の前) は `db.transaction()` の時点で `IdbTransaction::begin` が BEGIN する —
  `host/indexeddb/database.rs:288-289`。PR-0b の base (prereq C-2 の後) では BEGIN は transaction の start の task
  (`IdbStartTransaction` → `txn::dispatch_start_transaction` (NEW: prereq C-2)、prereq C plan §4 D3) が行い、`db.transaction()` は BEGIN しない): 正常な進行では commit で閉じる。残った handle は GC の prune (wrapper が到達不能) と文書の解放
  (`release_document_state` の abort の loop) が明示に abort する。**bracket の終わりでは abort しない。**
- **bracket の終わりに開いた backend の transaction が残る場合** (request の配送の task がその bracket で流れきらなかった場合。今の
  task の流し方で起き得る — §10 U9):
  - 今: `Vm::unbind` が abort して state を落とす。pending の request は配送されず、書いた内容は黙って rollback され、wrapper は state を
    失う (仕様上は生きている transaction の abort)。
  - PR-0b の後: handle と state が残る。transaction は (ii) により inactive のまま、配送の task が後の bracket で流れた時に続き、request
    list が空になれば commit する (仕様どおりの継続)。その commit より前に後の bracket で `db.transaction()` が呼ばれると、同じ
    connection で 2 つ目の BEGIN になる。今の backend には直列化が無く、2 つ目の BEGIN は error で throw する (§10 U14 の答え)。
  - **決定 (PM 1737)**: `#11-idb-connection-queue` のうち connection ごとの transaction の直列化を **prereq C** として切り出し、PR-0b の
    前に置く (plan は `docs/plans/2026-12-idb-connection-transaction-queue.md` (NEW、prereq C)、per-PR plan と plan-review が必須)。PR-0b は C の上で、bracket の終わりの abort を残さない
    (残すと、仕様上生きている transaction の書き込みを黙って捨てる今の欠陥が残る — 棄却。C を待たずに動かす案は 2 つ目の
    transaction の error という退行 — 棄却)。T-2 (§6) が「bracket の終わりで abort しない」を固定し、PR-0b は T-3〜T-5 (§6) を持つ:
    (a) animation の checkpoint の経路で bracket をまたぐ transaction が後の bracket で commit する (T-3)、(b) その commit より前に後の
    bracket で始めた 2 つ目の transaction が error にならず、前の transaction の後に走る (T-4 = prereq C の X1 の bracket 版)、(c) bracket
    をまたいで blocked の open が残り、後の bracket の `close()` で進む (T-5 = prereq C の Y2 の bracket 版)。
  - **prereq C から PR-0b への入力** (prereq C の plan `docs/plans/2026-12-idb-connection-transaction-queue.md` §8 の「webcrypto PR-0 plan (PR-0b) への入力」の箇条、C の着地を
    待たずにここに書いた): (i) U14 の答え: C-2 の後、2 つ目の transaction は error にならず待つ (C plan §4 D1・D3、X1) — 上の「2 つ目の
    BEGIN は error で throw する」は C の前の事実で、PR-0b は C-3 の後の main から切る (§5.1)。(ii) U9 の答え: production の経路で
    起き得る (C plan §6 X0 の base の pin)。C-2 の後の X0 は start の task が pending の形を記録し、開いた `BEGIN` が bracket をまたぐ形は
    T-3 が固定する。(iii) X1 と Y2 の bracket 版 = T-4・T-5。(iv) C は 17 の clear の数を変えない (新しい表を作らない — C plan §4 D2)。
    (v) C-3 の後、同じ bracket で blocked になった open は bracket の終わりの `Vm::unbind` で event なしで消える (C plan §4 D6。待っている delete は、event は無いが
    削除そのものは unbind が行う) —
    PR-0b が 7 つの表を文書の寿命に移して直す (PM 1741 で受領済み)。T-5 がこれを固定する。(vi) 保持者の transaction が開いている間の
    `deleteDatabase` の経路 (C plan §2.2 — PR-0b が bracket をまたいで広げる経路) は C-2-queue (削除が占有の順に入る) が閉じ、C-3 が接続の閉じるのを待つことを足す (C plan §4 D9、Y5)。PR-0b が足す
    処理は無い。

**判定の規則 (PM 1714: 15 群すべてに同じ形で当てる)**。`Vm::unbind` が clear する群ごとに、上から順に問い、最初に当たった行で決める:

| 段 | 問い | 判定 | PR-0 での扱い |
|---|---|---|---|
| r1 | 中身が bracket の外で意味を持たないか (pointer、bind と対の install、dispatch ごと・turn ごとの transient) | **bracket** | `Vm::unbind` に残す (正しい場所) |
| r2 | `Entity` を key か値に持つか (entity の bits、entity を包む wrapper の `ObjectId` を含む) | **PR-0 は動かさない。受け手が決める** (裁定 r2 の 3) | `Vm::unbind` に残す。受け手: 同一性は `#11-cross-batch-wrapper-identity`、cross-DOM の前提が消えるのは B1 |
| r3 | realm の構造の singleton (taxonomy class 1) か | **realm** | 動かさない (#459 R3 / R4 で ratify 済みの「redundant-but-benign」) |
| r4 | 文書より長い寿命の資源 (browsing session / origin) のデータか | **文書より長い** | 文書の clear も誤り。動かさず、既存の受け手 |
| r5 | 上のどれでもない (`ObjectId` か名前が key、`Entity` を参照しない、文書の間ずっと意味を持つ) | **文書** (taxonomy class 2。例外 (a) の対象外 — 裁定 r2 の 1) | `release_document_state` へ移す |

**`Vm::unbind` が clear するものの全部** (`lifecycle.rs:15-501` を通読。class は `:411-434` の taxonomy) と判定:

| # | 対象 | 行 | 何を持つか | 今の理由 | 判定 (段) | 扱い |
|---|---|---|---|---|---|---|
| u1 | mutation dispatcher、transient な MutationObserver の登録 | `:37-48` | `EcsDom` の上の登録 | bind の install と対 | bracket (r1) | 残す |
| u2 | Range / NodeIterator / TreeWalker の状態と instance、Selection | `:49-64` | `Entity` | per-DOM の session | r2 | 残す (受け手あり) |
| u3 | host の pointer (`hd.unbind()`)、global の `entity_bits` | `:71`、`:95-101` | raw pointer | bracket の終わり | bracket (r1) | 残す |
| u4 | `live_collection_states` | `:111` | `Entity` | cross-DOM aliasing | r2 | 残す (受け手あり) |
| u5 | `wrapper_store` の secondary (primary と SW の 2 種は残す) | `:147-156` | `Entity` / `ObjectId` が key | cross-DOM aliasing。「until … (B1)」 | r2 | 残す (受け手あり) |
| u6 | `data_transfer_states` / `touch_states` / `touch_list_states` | `:169-171` | `entity_bits`、entity の wrapper | 「must be cleared on unbind」 | r2 | 残す (受け手あり) |
| u7 | **IDB**: 開いた transaction の abort と状態 7 つ | `:183-196` | handler / result の `ObjectId`、backend の transaction | 「exception (a) … must be cleared on unbind」(例外 (a) の誤った引用 — N3) | **文書 (r5)** — `Entity` 無し (N3)、connection の寿命は execution context (Indexed Database API 3.0 §2.1.1) | **移す** (PM 1714)。abort の loop も一緒に (J8)。#459 `:502` を覆す (上の 3 層) |
| u8 | **`cache_handle_states`** | `:197-203` | cache の名前 | rebind 後に前の bind の store を見せない | **文書 (r5)** — 名前だけ、`Entity` 無し。backend は origin の共有で、別 origin への rebind は無い (N4・N6) | **移す** (PM 1714) |
| u9 | SW の worker 側の dispatch ごとの状態 5 つ | `:208-212` | event / client の snapshot | dispatch ごとの transient | bracket (r1) | 残す。SW の VM は unbind しないので production では走らない (§1.1) |
| u10 | MutationObserver の pending record、IntersectionObserver の root、CE の reaction queue | `:298-328` | `Entity` | per-DOM の Entity の scrub | r2 (reaction queue は r1 にも当たる — turn ごとに流れる) | 残す |
| u11 | slotchange の signal、notify の microtask と flag | `:347-354` | `Entity` | 前の DOM の entity | r2 | 残す |
| u12 | Storage の instance cache、`session_storage` / `fallback_local_storage` (compat) | `:357`、`:458-459` | origin / session の data | 既知の欠陥 (field の doc が名指す) | 文書より長い (r4) — sessionStorage の寿命は browsing session | 残す。受け手 `#11-session-storage-cleared-per-turn` (`host_data/mod.rs:321-323`)。instance cache の寿命は §10 U10 |
| u13 | `crypto` / `crypto.subtle` の singleton の slot | `:364` | payload なし | hygiene (class 1、benign) | realm (r3) | 残す |
| u14 | **wasm の 7 つ** | `:483-489` | `ObjectId`、engine-bridge の handle | cross-DOM rebind、例外 (a) (誤った引用 — N3) | **文書 (r5)** — N1〜N3 | **移す** |
| u15 | **`CryptoKey` の 2 つ** | `:498-499` | `ObjectId`、鍵の素材 | 次の bind cycle に漏らさない | **文書 (r5)** — N3、D3-2 | **移す** |

判定の結果: 移す 4 群 (u7・u8・u14・u15 = 17 の map と IDB の abort)、bracket に正しく残る 3 群 (u1・u3・u9)、受け手つきで残る
6 群 (u2・u4・u5・u6・u10・u11 — PR-0 は動かさず、u2・u4・u5・u6・u10 の受け手は umbrella (`docs/plans/2026-12-vm-unbind-held-object-state.md`)、u11 は
`#11-cross-batch-wrapper-identity` / B1 が決める)、realm 1 群 (u13)、文書より長い 1 群 (u12 →
`#11-session-storage-cleared-per-turn`)。**移す群のうち症状が無い可能性があるもの**: IDB の request / transaction / store / index /
cursor (§1.1)。それでも移すのは、(1) 判定が r5 で、群の単位は IDB の 7 つと abort の 1 つの clear であること (`lifecycle.rs:183-196`
が 1 つの塊)、(2) 7 つは互いを `ObjectId` で指し (J8)、database だけ移すと `tx.db` などが state の無い相手を辿る半分の状態が
できること。 **[設計原則: One issue, one way (同じ判定の群を同じ場所に置く)。仕様: Indexed Database API 3.0 §2.1.1]**

### D2. 17 の object はどの寿命の class の side-store か (PM 1710 の条件 (b)。class の書き方は裁定 r2 の Q2 の答え)

- **entity にしない。** 理由は 4 つ: (1) `CryptoKey`・IDB の object・`Cache` は仕様上 JS の object で (Web Cryptography API §13.3、
  Indexed Database API 3.0 §4、Service Workers §5.4)、同一性は object、寿命は到達可能性 (IDB は加えて execution context)。DOM の木にも
  browsing context にも属さず、system が query する対象でもない。(2) entity にしても、wrapper から引くための `ObjectId` → `Entity` の
  表が要り、それは entity を参照する per-VM identity handle の表 = 例外 (a) の対象そのもの (side-store が 1 つ増えるだけ)。(3) wasm の payload は `Send` でない
  (`WasmStoreHandle` は `Rc<RefCell<Store<HostState>>>`、`HostState` は raw pointer を持つ — `handle.rs:64-66`、`state.rs:17-31`) ので
  hecs の component になれない。IDB の backend も `Rc` (N6)。(4) `CryptoKeyData` は `Send + Sync` の所有データ (umbrella F5) だが、
  適格であることは「すべき」と別 (CLAUDE.md の判定ルールの但し書き)。
  **[設計原則: ECS-native first (Side-store→component 判定ルール — per-entity の状態の規則で、対象外)]**
- **class**: taxonomy (`lifecycle.rs:411-434`) の **class 2 (DOCUMENT-LIFETIME)**。今の class 2 の文は「String / Scope が key」と
  書くので、「**wrapper 自身の `ObjectId` が key で、`Entity` を参照しない side-store** (`CryptoKey` の 2 つ、wasm の 7 つ、IDB の 7 つ、
  `cache_handle_states`) を含む。entry は sweep が wrapper と一緒に落とし、残りは `teardown_document` が落とす」を足す。class 3 の文の
  「IDB caches」を消す。新しい class は作らない。taxonomy の直後に D1 の判定の段 (r1〜r5) を 5 行で書き、各 clear の comment はその段を
  指す (理由を clear ごとに書き直さない)。class 2 の文は例外 (a) を引かない (裁定 r2 の 1、#939 の CLAUDE.md の文)。
  **[設計原則: 設計優先 (既存の taxonomy に載せる)。One issue, one way。umbrella U-D6 の L1]**
- **制約 (PM 1720)**: taxonomy の comment (`lifecycle.rs:411`) を書き直す時、見出しの語 **「Wrapper-lifetime taxonomy」** を保つ。
  CLAUDE.md の例外 (a) の文がこの comment を `git grep -n 'Wrapper-lifetime taxonomy' -- crates/script/elidex-js` で指している
  (#939)。PR-0b の後もこの grep が taxonomy の見出しの 1 行に当たることを、PR-0b の説明に式と結果で書く。
- **寿命の正確な形** (class 2 の文に書く。2 つを分ける):
  - **鍵と wasm**: entry の寿命 = wrapper の寿命 (GC)。上限 = VM (agent)。`teardown_document` の clear は、VM と文書が 1 対 1 の今の
    構造で「agent の終わり」に当たる時点での **早めの解放**。 **[寿命が object / agent の store であること: 仕様 (Web Cryptography
    API §13.3、WASM JS API 2 §4.1)。`teardown_document` で clear すること: VM-defined、設計原則: Security by structure (umbrella I4×I6、
    PM 1710 の条件 (b))]**
  - **IDB と Cache**: 早めの解放ではなく **仕様の寿命**。IDB の connection は execution context が壊れた時に閉じる (Indexed Database
    API 3.0 §2.1.1)。Cache の handle (object と request response list の結びつき) は object のもので、object の realm は今の
    1 VM = 1 文書の構造では文書と一緒に終わる。文書の破棄で落ちるのは、その execution context の connection と未完了の backend の
    処理、その文書の handle で、他の文書の connection・connection を持たない key range・他の文書からも共有できる Cache の list
    (origin の backend にある) は巻き添えにしない (裁定 r2 の Q2)。 **[仕様: Indexed Database API 3.0 §2.1.1、Service Workers §5.4。
    realm が文書と一緒に終わること: 今の構造 (N4)]**
- **IDB の connection を閉じる形について**: Indexed Database API 3.0 §2.1.1 は execution context が壊れた時に connection が閉じると
  書く。PR-0 の解放は開いた transaction の abort と state の clear で、`close` の event も versionchange の待ちの解除も起こさない
  (backend は VM ごとで、他の connection が無い — N6)。 **[VM-defined]**
- **B1 への引き渡し** (裁定 r2 の Q2、PM 1719 で採用。B1 の plan への 1 行は PM が承認): B1 では同じ agent の文書が 1 つの `Vm` を
  共有する (`docs/plans/2026-06-agent-scoped-ecsdom-world.md` §5 req 1 / req 7)。その時、VM の全表の一括の clear は agent の終わりだけ
  になる。鍵と wasm は object の到達可能性と agent の store に従い、作成した文書の終わりだけでは無効にしない (鍵を使う job の配送先と
  取消は作成した文書の単位 — umbrella I4×I6)。IDB と Cache は上の限定つきで所有者別。どの行を作成した文書の終わりで落とすかは、
  所有者と生きた参照を見て B1 の実装が決める。
  - **PR-0b が同じ PR で** B1 の plan の §8 (「Handed off to the B1 implementation plan-memo」、`2026-06-agent-scoped-ecsdom-world.md:661`)
    の一覧の末尾に次の 1 行を足す (義務を作る PR が受け手の側にも書く):
    `- **Document-lifetime ObjectId-keyed side-stores under a shared Vm (webcrypto PR-0, PM 1719).** PR-0 clears the CryptoKey / wasm /
    IndexedDB / Cache side-stores in Vm::release_document_state because today one Vm serves one document. Under B1 the VM-wide bulk clear
    happens only at agent end; keys and wasm objects follow object reachability and the agent's store and are not invalidated at their
    creating document's end (key-job delivery and cancellation stay per creating document); IndexedDB / Cache rows are dropped at a
    document's destruction only for that execution context's connections, unfinished backend work and handles — decide per owner and live
    reference.`
  - clear の場所 (`release_document_state`) の comment にも同じ pointer (B1 の plan §8) を書く (CE の表が `lifecycle.rs:321-324` で同じ
    doc の §5 を受け手にしているのと同じ線)。
  **[設計原則: TODO 先送り禁止 (受け手を同じ場所に書く)]**

### D3. 文書が替わる経路の全部と、秘密が次の文書に渡らないこと (PM 1710 の条件 (b) = 受け入れ条件、umbrella §9 の 6)

構造の事実: VM を作るのは 1 か所 (N4)。`PipelineResult` は `dom` / `document` / `session` / `runtime` を一緒に所有し
(`crates/shell/elidex-shell/src/lib.rs:200-209`)、bind はすべて同じ pipeline の field から `ScriptContext` を作る (`lib.rs` の 13 と
`teardown_document` の `:494`、`pipeline.rs:128` / `:159` / `:350` は呼び出し元が同じ pipeline の 4 つ組を渡す)。pipeline の field を
個別に差し替える代入は無い (`git grep -n -E '\.dom *= |\.runtime *= |\.session *= |\.document *= ' -- crates/shell/elidex-shell/src`
は 0 行、対照: 同じ式の形で `pipeline *= ` は 20 行以上に当たる)。したがって **文書が替わる = pipeline (VM と DOM の組) が
替わる・落ちる**。

| # | 経路 | 場所 | 17 を落とすもの |
|---|---|---|---|
| P1 | app mode の cross-document navigation / traversal の rebuild | `crates/shell/elidex-shell/src/app/navigation.rs:322` (`teardown_document`) → `:342` (pipeline の代入) | 明示の teardown、続いて古い VM の drop |
| P2 | content thread の navigation (traversal の rebuild も同じ chokepoint) | `crates/shell/elidex-shell/src/content/navigation.rs:223` → `:295` | 同上 |
| P3 | content thread の Shutdown (recv の経路と、SW の待ちの中からの再入) | `crates/shell/elidex-shell/src/content/message_dispatch.rs:102`、再入は `crates/shell/elidex-shell/src/content/drain_host.rs:94-95` から同じ handler | 明示の teardown、thread の終わりで VM の drop |
| P4 | in-process の iframe の文書の破棄 (要素の削除、`src` / `srcdoc` の変更、`navigate_iframe`、`shutdown_all`) | `crates/shell/elidex-shell/src/content/iframe/lifecycle.rs:177` (`unload_iframe_handle`。呼び出しは `:59`・`:123` が `unload_iframe_entry` 経由、`:341`、`crates/shell/elidex-shell/src/content/iframe/mod.rs:157-161`) | 明示の teardown、続いて drop |
| P5 | OOP の iframe の thread の `Navigate` | `crates/shell/elidex-shell/src/content/iframe/thread.rs:258` (`*pipeline = new_pipeline`、明示の teardown なし) | 古い pipeline の drop → engine の `Drop` の backstop (unbound) → VM の drop |
| P6 | OOP の iframe の thread の Shutdown | `thread.rs:67` (`break`、明示の teardown なし) | P5 と同じ |
| P7 | engine の `Drop` の backstop (上のどれでもない pipeline の drop: process の終わり、error の経路、test) | `engine.rs:845-847` (unbound の時だけ `Vm::teardown_document`) | backstop、続いて VM の drop。bound のままの VM は teardown を skip するが VM ごと落ちる |
| P8 | dedicated worker の VM の終わり | `worker_thread.rs` の loop の終わり (VM は unbind も teardown もしない、`:171`) | VM の drop |
| P9 | service worker の VM の終わり | `sw_thread.rs` (`bind_worker` は `:205`) | VM の drop |
| P10 | 生きている同じ `Vm` を別の `EcsDom` に bind し直す | production に **0** (N4)。VM の test harness (`vm/tests/` の `bind` → `unbind` → 別の dom に `bind`) だけ | `teardown_document` を通れば clear。通らない rebind は harness だけで、下の「秘密の境界」で扱う |

verified 2026-12-11 via `git grep -n 'teardown_document' -- crates/shell/elidex-shell/src` (呼び出しは `app/navigation.rs:322`、
`content/iframe/lifecycle.rs:177`、`content/message_dispatch.rs:102`、`content/navigation.rs:223`、定義は `lib.rs:492`) と
`git grep -n -E 'pipeline *= ' -- crates/shell/elidex-shell/src` (代入は `app/navigation.rs:342`、`content/navigation.rs:295`、
`content/iframe/thread.rs:258`)。10 paths のうち明示の teardown が 4 (P1〜P4)、drop だけが 5 (P5〜P9)、存在しないものが 1 (P10)。

- **D3-1. 受け入れ条件の形**: 17 の clear (と IDB の abort、wasm-backed の buffer の detach) を `Vm::release_document_state` (D6) に
  置く。P1〜P4 は `PipelineResult` の `teardown_document` (`lib.rs:492`) の 1 つの入口から、P5〜P7 は backstop から同じ本体に届く。
  P8・P9 は VM の drop。 **[設計原則: Security by structure、One issue, one way (解放の本体は 1 つ)]**
- **D3-2. 秘密の境界は VM の heap。保証は「新しい文書が古い wrapper とその秘密を暗黙に引き継がない」に限る** (裁定 r2 の注 2)。
  鍵の素材に届く道は wrapper の参照だけで、wrapper は VM の heap の中にしか無い。次の文書は必ず新しい VM (N4、D3-5 が構造で保つ)
  なので、前の文書の heap ごと届かない。`teardown_document` の clear はその上の層 (古い VM が drop されるまでの間に素材を持ち続けない、
  同じ `Vm` を teardown の後に使い回す harness でも残らない)。clear が消さないもの: export 済みの byte (heap の ArrayBuffer)、実行中の
  job が持つ参照 (job の完了を次の文書に届けないのは umbrella の I4×I6 — PR-2)。IDB と Cache の backend は VM / origin の単位で (N6)、
  文書の間で共有される秘密は増えない。
  - **PR-0b で変わる差 (P10)**: teardown を通らずに同じ `Vm` を別の `EcsDom` に bind する列 (bind A → 鍵を作る → unbind → bind B) では、
    今は per-bracket の clear で B での鍵の操作が失敗するが、PR-0b の後は **通る** (抽出できない鍵でも `sign` などの操作に使える)。
    realm の global と heap は今も B に見えている (`lifecycle.rs:382-407` の既知の面、B1 が受ける) が、entry が残ることで鍵の *操作* が
    新しく届く。production の経路ではない (N4) が、`PipelineResult` の field は `pub` (`lib.rs:201-209`) で、型は使い回しを排除して
    いない。したがって N4 を grep の事実のままにせず、D3-5 で構造として保つ。
    **C1 の後**: bind A → unbind → bind B は bind B で panic する (`WorldBinding`) ので、この新しい届き方は無い。
  **[設計原則: Security by structure, not review convention。測定 (上の grep)]**
- **D3-3. bracket ごとの clear は境界を守っていなかった。** 今の `Vm::unbind` の clear は entry を消すが、鍵を `exportKey` した
  byte や wasm の memory を copy した ArrayBuffer は heap に残る。origin の分離を担っているのは「navigation は新しい VM」で、
  per-bracket の clear ではない。直しても origin の分離は弱くならない。 **[設計原則: Security by structure]**
- **D3-4. P5・P6 は PR-0 では明示の teardown に変えない。受け手は umbrella の PR-2 (PM 1714、slot は立てない)。** 17 は backstop と
  VM の drop で落ちるので、PR-0 の受け入れ条件は満たす。
  - **PR-2 への引き継ぎの注**: OOP の iframe の thread は `Navigate` (`content/iframe/thread.rs:258`) でも Shutdown (`:67`) でも明示の
    `teardown_document` を呼ばず、`Drop` の backstop に頼る。backstop は unbound で走るので、bound の時だけ走る処理 (realtime の
    強制 close — `engine.rs:825-829` の comment、unload の event) は skip される。PR-2 の破棄の処理 (破棄された document の task を
    すべての task queue から捨て、`timer_queue` を空にする — umbrella §4 / §5 PR-2、PM 1711) は「破棄の経路はすべて
    `teardown_document` を通る」ことを前提にしているので、P5・P6 をその前提に乗せる (明示の teardown を呼ぶ形にするか、破棄の処理を
    backstop から届く本体に置くか) のは PR-2 の plan が決める。`Navigate` は production の送り手がまだ無い (`thread.rs:239-243` の
    KNOWN-INCOMPLETE、slot `#11-oop-iframe-navigate-completeness`) — PR-2 の plan はこの slot との境界も書く。
  - 同じ注を §7「umbrella に要る反映」に置き、umbrella の次の改訂で PR-2 の範囲に足す。
- **D3-5. N4 (生きている VM は別の文書に張り替えられない) を test の pin で保つ** (裁定 r2 の注 2、PR-0b)。
  - **選んだ形: 経路ごとの pin の test** (§6 D-4 の P1・P2・P4 の行と、S3)。各経路で、前の文書の script が `globalThis` に置いた印
    (`globalThis.__pr0_mark = 1`) と鍵の global が、経路を通った後の新しい文書の script から **見えない** ことを assert する。同じ `Vm` を
    張り替えた場合は realm の global が残る (`lifecycle.rs:382-407`) ので印が見え、test が落ちる — 「新しい文書は新しい VM」を振る舞い
    で固定する。加えて shell の入口で 1 本 (S3): `build_pipeline_interactive` で作った 2 つの pipeline について、一方の `eval_script`
    で置いた印が他方から見えない (pipeline ごとに VM が別であることの pin)。置き場所は §6 D-4 と同じ shell の test (§10 U4)。
  - **field の可視性は取らない**: `PipelineResult` は crate root (`crates/shell/elidex-shell/src/lib.rs:201`) の struct で、Rust の
    private は定義した module とその子孫に見えるので、crate root の field を private にしても shell crate の中の代入は防げない
    (`PipelineResult` を使う crate は shell の外に無い — verified 2026-12-12 via
    `git grep -l -P '\bPipelineResult\b|build_pipeline_interactive' -- crates ':!crates/shell/elidex-shell'` が 0 行。対照: 同じ式で
    shell の中は当たる)。効かせるには struct を子の module に移して accessor にする必要があり、触る行は `.runtime` 179・`.dom` 555
    (verified 2026-12-12 via `git grep -n -P '\.runtime\b' -- crates/shell/elidex-shell/src` ほかの件数)。しかも `&mut EcsDom` を返す
    accessor は `std::mem::replace` で中身を差し替えられるので、可視性だけでは閉じない。PR-0 の軸 (17 の寿命) を越える変更で、
    それでも閉じない (§9)。
  - **pin が守らない残り**: 新しい経路が足された時は、その経路の pin を足す必要がある (D-4 の表の行として)。§9 が棄却した「bind で
    検出する」案は取り直さない (裁定 r2 の注 2)。
  - **規則 (PM の答え 1、12-12、draft 3 への返事)**: 文書を切り替える経路を足す PR は、同じ PR でその経路の pin (D-4 の表の行) を足す。PR-0b はこの規則を
    review の慣行に置かず、code の側に書く — pin の test の置き場 (§10 U4) の冒頭の comment と、`lifecycle.rs` の taxonomy の comment
    (見出しの語「Wrapper-lifetime taxonomy」は保つ、PM 1720) の N4 の行に、同じ 1 文を置く。
  - **C1 の拒否との関係**: C1 (`WorldBinding`) は別の World への bind を拒むだけで、§9 で棄却した「検出して clear する」案では
    ない。上の pin は残る。
  **[設計原則: Security by structure, not review convention]**

### D4. 解放の後の wrapper — brand check が entry の有無を見る

- 文書の解放の後、同じ VM の heap に残った wrapper は「解放済み」になる。`CryptoKey` と `Cache` は既に brand check が entry の有無を
  見る (`host/crypto_key.rs:175-190`、`marshal/key.rs:25-40`、`host/cache/natives.rs:55-67`)。wasm の 5 種類と IDB の 7 種類の brand
  check を同じ形に揃える:
  - wasm: `require_module` (`host/wasm/instance.rs:115`)、`require_module_argument` (`host/wasm/module.rs:222`)、
    `native_wasm_instance_exports_get` の inline の検査 (`host/wasm/instance.rs:88-97`)、`require_memory_this`
    (`host/wasm/memory.rs:181`)、`require_table_this` (`host/wasm/table.rs:198`)、`require_global_this` (`host/wasm/global.rs:175`)。
    export 関数の呼び出しは既に TypeError (`exported_func.rs:272-279`)。これで 13 の `.expect` は文書の解放の後も届かない。
  - IDB: `require_request_this` (`host/indexeddb/request.rs:282`)、`require_txn_this` (`txn.rs:275`)、`require_db_this`
    (`database.rs:34`)、`require_store_this` (`object_store.rs:49`)、`require_key_range_this` (`key_range.rs:26`)、`require_index_this`
    (`index.rs:78`)、`require_cursor_this` (`cursor.rs:181`)。これで「黙って既定値」の枝 (`database.rs:84-90`・`:317`、
    `key_range.rs:116-121` ほか) は brand check を通った後には届かなくなる。枝の形は変えない (helper の戻り値の型を変えると
    7 つの helper の全呼び出しに波及し、寿命の軸と別の変更になる — 届かないことは §6 D-2 が固定する)。
  **[設計原則: One issue, one way (side-table を持つ brand の検査の形は 1 つ)。TypeError の文言と「解放済み」という状態: VM-defined]**
- 解放の時、`wasm_backed_buffers` に載っている buffer を既存の `array_buffer_detach` で detach してから 7 つを clear する
  (`host/array_buffer.rs:259-269` が逆引きと `view` / `buffer_id` を一緒に外す — J6 の SoT)。解放後に保持された buffer は
  detach 済みとして振る舞う (長さ 0、view の操作は TypeError)。 **[detach した buffer の振る舞い: 仕様 (ECMA-262 §25.1.3.5)。
  解放の時に detach すること: VM-defined]**
- brand check が entry を見ることは、document が生きている間の振る舞いを変えない (対は常に成り立つ、J2)。IDB の 7 種の wrapper が
  生きている間に state の無い時間が無いこと (alloc と insert の間に script が走らない) は §10 U11。

### D5. wasm の host 状態が bracket をまたぐ形 (PM 1710 の条件 (f))

- **残すもの** (文書の寿命): 7 つの storage 全部 — module、instance と wasmtime の store (`WasmStoreHandle`)、memory と view、
  table、global、export 関数の handle、buffer の逆引き、`exports_id` の cache。
- **bind ごとに新しくなるもの**: 何も保持しない。`ScriptHostBinding` は呼び出しごとに、その時点の bind から作る (N1)。store の
  `HostState` は呼び出しの間だけ bind され、戻る時に guard が null に戻す。したがって「張り直す」処理を足さない — 足すと、
  呼び出しごとの bind と 2 つ目の経路になる。 **[設計原則: 設計優先 (既存の抽象で足りる)、One issue, one way]**
- **JS の関数の import が入る時** (`#11-wasm-user-import-host-fn-builder`): import した JS の関数は `ObjectId` で、store の寿命
  (文書) の間 GC の root になる必要がある。binding に依る値 (pointer) を store に入れない、という今の形を保つこと — その slot の
  plan が受ける (台帳の 1 行は §8)。PR-0 は `lifecycle.rs` の wasm の comment にこの条件を 1 行書く。
  **[設計原則: Concurrency by ownership and phases]**
- 事実と合わない comment を直す: `lifecycle.rs:461-474`、`vm/mod.rs:1859-1876` (field の doc)、`wasm_payload.rs:25-33`
  (「`WasmStoreHandle` lifetime is bounded to the bind cycle」)。

### D6. `teardown_document` を guard の bracket に通す (PM 1709、条件 (e)) — PR-0a

- `Vm::teardown_document` の本体 (文書の解放) を `Vm::release_document_state` (NEW: `pub(crate)`) に切り出す。
  `Vm::teardown_document` は「`release_document_state` → `unbind`」の合成のまま残す (直接呼ぶ VM の test と `Drop` の backstop の
  振る舞いを変えない)。
- `ElidexJsEngine` の `teardown_document` (`engine.rs:418-427`) は `with_bound(ctx, |engine, _| engine.vm.release_document_state())`
  にする。bind → 解放 → guard の unbind で、unbind は bracket に 1 回。unwind しても guard が unbind するので、`Drop` の backstop の
  gate (`!is_bound()`) が効く。 **[設計原則: One issue, one way (bracket の形は 1 つ)。Security by structure (unwind で bound の
  まま残さない)]**
- `Vm::teardown_document` をそのまま closure から呼ぶ形 (本体の末尾の `unbind` と guard の `unbind` で 2 回) は取らない (§9)。
- trait の doc (`crates/script/elidex-script-session/src/engine.rs:194-208`「Binds `ctx`, runs the teardown while bound …, then
  unbinds as its final step」) と shell の doc (`lib.rs:486-490`「Bracketless」) を新しい形に合わせる。trait の面は変えない
  (実装は 1 つ — `git grep -n 'impl HostDriver for' -- crates` = `engine.rs:384` の 1 行)。
- `release_document_state` の中の順: 今の本体 (realtime の close、worker の terminate、primary の wrapper、CE / SW の clear) の後に、
  「wasm-backed の buffer を detach → wasm の 7 つ → crypto の 2 つ → 開いた IDB の transaction を abort → IDB の 7 つ → Cache」。
  17 の clear どうしに順の依存は無い (J6・J8 の内側の順だけが要る)。

### D7. ScriptSession・Layering との関係

17 は ECS を読まず書かない。動かすのは VM の lifecycle (どの時点でどの side-table を空にするか) と brand check だけで、
ScriptSession の操作でも engine-independent な algorithm でもない (crate の対応表は該当なし、#459 と同じ)。IDB の abort は既存の
backend の呼び出し (`elidex-indexeddb`) をそのまま移すだけ。
**[設計原則: ScriptSession as the sole Script↔ECS boundary、Layering mandate (host/ は brand check と marshalling)]**

---

## §5. 実装の step と file

### 5.1 step (PR-0a → PR-0b の順。各 commit の前に `cargo fmt --all`)

0. **前提**: §5.4 の prereq split B と `#11-worker-loop-pending-tasks-not-drained` (#938) が main に着地している (PR-0a の branch はその後の
   main から切る)。PR-0b は PR-0a・prereq C (C-1〜C-3)・VM-P4 の Slice F (`#11-vm-structured-clone-file-split`) の着地の後の main から切る。
   **PR-0b の IndexedDB の部分** (IDB の 7 つの表を `Vm::unbind` で消すのをやめること) は、`#11-tab-notice-without-document-identity` (Owner VM P4) の修正の後か、
   それと同じ PR で着地する (PM 2034 / 2042)。

**PR-0a** (guard。commit 2 つ):

1. **G1 を先に書いて落とす** (§6 G)。base の code で bound のまま残ることを実行で確かめ、落ち方を PR の説明に写す (squash で消える)。
2. **guard**: `Vm::release_document_state` (NEW) の切り出しと `ElidexJsEngine` の `teardown_document` の `with_bound` 化 (D6)。
   `release_document_state` の中身は今の `Vm::teardown_document` の本体のまま (17 はまだ入れない)。trait の doc
   (`elidex-script-session/src/engine.rs:194-208`) と shell の doc (`lib.rs:486-490`「Bracketless」)、`engine.rs` の `Drop` の comment を
   新しい形に。振る舞いは unwind の時だけ変わる。G1 が通り、G2 が緑のまま。

**PR-0b** (17 の寿命の移動。commit 3 つ):

1. **再現の test を先に書いて落とす** (§6 の R、R-IDB、R-Cache)。base (PR-0a の後) の code で実行し、test ごとの落ち方 (panic の
   message / assert の左右) を PR の説明に写す。
2. **寿命の移動**: `Vm::unbind` から 17 の clear と IDB の abort の loop を消し、`release_document_state` に D6 の順で足す。prereq C-2-queue が abort の loop と clear の間に
   置いた「待っている `deleteDatabase` の実行」(`VmInner::idb_run_waiting_deletions` (NEW: prereq C-2-queue)) も一緒に動かす: unbind から外し (表が残るので、削除は後の bracket の task で走る)、
   `release_document_state` では rollback → 待っている削除 → clear の順を保つ (prereq C の plan §4 D6・§8)。wasm の
   brand check 6 か所と IDB の 7 か所に entry の検査 (D4)。taxonomy の class 2 / class 3 の文と D1 の判定の段 (D2。見出し
   「Wrapper-lifetime taxonomy」を保つ — PM 1720)。R・R-IDB・R-Cache がすべて通る。
3. **doc と残りの test**: 古い寿命を書いた comment / doc の一掃 (下の表の PR-0b の行)、B1 の plan §8 への 1 行 (D2)、§6 の D・L・S・T。

### 5.2 file

| file | PR | 何をするか | 行数 (今) |
|---|---|---|---|
| `crates/script/elidex-js/src/vm/lifecycle.rs` | 0a | `teardown_document` の本体を `release_document_state` (NEW) に切り出す | 654 |
| 同上 | 0b | 17 の clear と IDB の abort を `unbind` から `release_document_state` へ。comment の書き直し (例外 (a) を引かない)、taxonomy の class 2 / 3 と判定の段 (見出しの語を保つ) | (同上) |
| `crates/script/elidex-js/src/engine.rs` | 0a | `teardown_document` を `with_bound` に。`Drop` の comment | 849 |
| `crates/script/elidex-script-session/src/engine.rs` | 0a | `HostDriver::teardown_document` の doc | 735 |
| `crates/shell/elidex-shell/src/lib.rs` | 0a | `PipelineResult` の `teardown_document` の doc (「Bracketless」) | 742 |
| `crates/script/elidex-js/src/vm/host/wasm/instance.rs`、`module.rs`、`memory.rs`、`table.rs`、`global.rs` | 0b | brand check に entry の検査 (6 か所) | 248 / 289 / 226 / 344 / 313 |
| `crates/script/elidex-js/src/vm/host/indexeddb/request.rs`、`txn.rs`、`database.rs`、`object_store.rs`、`key_range.rs`、`index.rs`、`cursor.rs` | 0b | brand check に entry の検査 (7 か所) | 行数は §10 U11 (`database.rs` 352、`key_range.rs` 183。7 file の合計は `host/indexeddb` 全体の 5282 より小さい) |
| `crates/script/elidex-js/src/vm/host/indexeddb/mod.rs` | 0b | `backend_txn` の doc (`:156-159`「`Vm::unbind` must explicitly abort」→ GC の prune と文書の解放が abort する、D1 の 3 層) | 404 |
| `crates/script/elidex-js/src/vm/host/cache/backend.rs`、`crates/script/elidex-js/src/vm/host_data/mod.rs` | 0b | 「in-memory の backend は `Vm::unbind` で失われる」(`backend.rs:49-50`、`host_data/mod.rs:317-319`) を「VM と一緒に落ちる」に (N6) | 68 / 702 |
| `crates/script/elidex-js/src/vm/host/wasm/mod.rs`、`crates/script/elidex-js/src/vm/wasm_payload.rs` | 0b | module の doc (「unbind scrub」「Cross-DOM unbind」) | 97 / 134 |
| `crates/script/elidex-js/src/vm/host/crypto_key.rs`、`crates/script/elidex-js/src/vm/host/subtle_crypto/marshal/key.rs` | 0b | doc だけ (`crypto_key.rs:25`・`:55`・`:171-174`、`marshal/key.rs:22`・`:112`)。「`Vm::unbind` が clear する」→「文書の解放が clear する」 | 478 / 140 |
| `crates/script/elidex-js/src/vm/mod.rs` | 0b | field の doc 13 か所 (crypto `:1174-1175`・`:1192`、wasm `:1785-1864` の各 doc と `:1875-1876`、IDB `:2259-2260`・`:2283-2284`・`:2291-2292`、Cache `:2326-2329`) | **2758** |
| `crates/script/elidex-js/src/vm/object_kind.rs` | 0b | variant の doc (`:1385-1387` と wasm の variant) | **1595** |
| `crates/script/elidex-js/src/vm/host/structured_clone.rs` (Slice F の後は F の plan が決めた file — §5.4) | 0b | doc 1 か所 (今の `structured_clone.rs:762`「e.g. retained across `Vm::unbind`」) | 約 420 (split の後) |
| `crates/script/elidex-js/src/vm/gc/prune.rs` (NEW: prereq B が作る — §5.4) | 0b | IDB の prune の comment (今の `collect.rs:1710`「mirrors the `Vm::unbind` rollback」) | 約 640 (split の後) |
| `docs/architecture/script.md` | 0b | `:15`・`:22` の近くに「bracket をまたぐ side-store の寿命」を 2〜3 行 | — |
| `docs/plans/2026-06-agent-scoped-ecsdom-world.md` | 0b | §8 の一覧の末尾に 1 行 (D2 の文言、PM が承認) | 687 |
| `vm/tests/` の下の新しい file `tests_document_lifetime_stores.rs` (NEW) と `vm/tests/mod.rs` の 1 行 | 0b | §6 の R・R-IDB・R-Cache・D・L・T | — |
| G1 の置き場所 (`crates/script/elidex-js/src/tests_engine_s1a.rs` — `drop_unbound_engine_runs_document_teardown` (`:406`) の隣) | 0a | §6 の G1 | — |
| `crates/script/elidex-js/src/vm/tests/tests_wasm.rs` | 0b | 既存の定数 `MEM_WRITE_MODULE_BYTES` を `pub(super)` に (1 行。997 行なので test は足さない) | 997 |
| `crates/script/elidex-js/src/vm/tests/tests_crypto/crypto_key.rs` | 0b | `:219-222` の comment (「retained across `Vm::unbind`, which clears the side-store」) を直す | — |
| shell の test (置き場所は §10 U4) | 0b | §6 の D-4 と S (N4 の pin を含む — D3-5) | — |

**1000-line の規則** (CLAUDE.md「1000-line debt = touch-time split」): PR-0 が触る file のうち、prereq split の前に 1000 行を超えていた
ものは 4 つ。
- `vm/host/structured_clone.rs` (1032 行): PR-0b が doc 1 行を触る (書かれた寿命が PR-0b の後は誤りになるので、行を消して避けない。
  PM 1714 の Q6)。触る行は `clone_crypto_key` の doc の「A `CryptoKey` brand that lost its side-store entry (e.g. retained across
  `Vm::unbind`) is a `DataCloneError`」— PR-0b の後は unbind で entry が消えないので誤りになる (verified 2026-12-12 via
  `git show origin/main:crates/script/elidex-js/src/vm/host/structured_clone.rs`、`:760-762`)。この file の分割は VM-P4 の Slice F (`#11-vm-structured-clone-file-split`) が唯一の分割 (PM 1415)。PR-0b は F の着地の後に、F が
  `clone_crypto_key` を置いた file を触る (PM 1742)。
- `vm/gc/collect.rs` (2065 行): PR-0b が IDB の prune の comment 1 行を触る (同じ理由)。prereq B が phase 4 を `gc/prune.rs` に移した
  後に触るので、PR-0b が触るのは `prune.rs` (約 640 行)。`collect.rs` に残る約 1430 行 (orchestrator と平らな `proto_roots` の
  literal) は PR-0 は触らない。
- `vm/mod.rs` (2758 行): 触る所は `VmInner` の 1 つの struct の field の doc で、触る線に沿った seam は無い (sub-struct への分解は別の
  設計)。対象外と読む。
- `vm/object_kind.rs` (1595 行): variant の平らな表 (規則の対象外)。
`vm/mod.rs` と `object_kind.rs` の読みは PM の答えに含まれていない — この plan の cohesion の判断として置き、plan-review の Axis 5 に
委ねる。

### 5.3 PR-0a と PR-0b (PM 1718: 2 つに分ける。store ごとには分けない)

- **見積もり** (変更行、prereq split の 2 本を除く): code と comment が約 405〜475 行、test が約 515〜585 行、合計 920〜1060 行 (draft 2
  の内訳のまま)。これに N4 の pin (D-4 の印の assert と S3、約 +40) と B1 の plan の 1 行を足す。
- **PR-0a = guard** (約 80〜100 行):
  - store: なし (17 はどれも動かさない)。
  - 経路: P1〜P4 の入口 (`PipelineResult` の `teardown_document` (`lib.rs:492`) → `HostDriver::teardown_document`) が `with_bound` の guard を通る。P7
    (backstop) の本体は `Vm::teardown_document` = `release_document_state` → `unbind` で、振る舞いは同じ。
  - test: G1 (新規)、G2 (既存、緑のまま)。
  - 閉じる slot: `#11-teardown-document-bind-without-unbind-guard`。
  - まとまりの理由: 「bracket の形は 1 つ」(J5) だけを変える。PR-0b の解放の本体 (`release_document_state`) の置き場を先に作り、
    PR-0b はそこに clear を足すだけになる。振る舞いの差は unwind の時だけで、17 の寿命の判断を含まない。
- **PR-0b = 17 の寿命の移動** (約 880〜1000 行):
  - store: 17 すべて (`CryptoKey` の 2 つ、wasm の 7 つ、IDB の 7 つと abort の loop、`cache_handle_states`)。
  - 経路: P1〜P7 で 17 が落ちる (D3-1)。N4 の pin (D3-5)。
  - code: `Vm::unbind` から `release_document_state` への移動、wasm と IDB の brand check (D4)、taxonomy と判定の段 (D2)、doc の一掃
    (`cache/backend.rs:49-50` を含む)、B1 の plan §8 への 1 行。
  - test: R1〜R13、R-IDB、R-Cache、D-1〜D-4、T-1・T-2、L1、S1〜S3。
  - 閉じる slot: `#11-wasm-objects-lose-storage-across-bind-brackets`、umbrella F2、IDB と Cache の同じ欠陥 (§8)。
  - まとまりの理由: 判定の段 (D1 の r5) と 4 群の移動を 1 つの PR に保つ。store ごとに切ると判定の段が 2 つの PR に分かれ、間に
    「同じ段なのに場所が違う」状態が残る (§9)。IDB と Cache は PR-0 に残す (PM 1714 の Q3)。
  - 大きさ: 1000 行前後のまま。これ以上は store ごとに切ることになるので切らない (PM 1718)。
- **順**: PR-0a → PR-0b。PR-0b の D-3 / D-4 は PR-0a の `release_document_state` を前提にする。

### 5.4 PR-0 の前提 (独立 PR、PR-0a より前に着地。per-PR plan は持たない — 移動だけで、振る舞いを変えない)

CLAUDE.md の規則どおり feature の PR に束ねない。test は足さず、既存の test がそのまま守る。

- **A (取り下げ、PM 1742)**: `structured_clone.rs` の分割は PM 1415 で VM-P4 の Slice F (`#11-vm-structured-clone-file-split`) が唯一の分割と決まっていた。
  PR-0b は F の着地を待つ。下の seam は記録として残す (F の plan への入力の候補として VM P4 に渡した、PM 1742。commit e2bc7008 は残す)。
- **(記録) A の seam** (PM 1714 の Q6)。
  - seam: 「Per-kind clone helpers」の節 (`structured_clone.rs:445-859` — `clone_ordinary`・`clone_array`・`clone_regexp`・
    `clone_error`・`is_error_like_proto`・`alloc_wrapper`・`clone_array_buffer`・`clone_blob`・`clone_crypto_key`・`clone_typed_array`・
    `clone_data_view`)。入口 (`clone_value`)・再帰 (`clone_recursive`)・分類 (`classify`)・error の helper・global の登録はもう一方。
  - file: `vm/host/structured_clone.rs` → `vm/host/structured_clone/mod.rs` (約 615 行: `:1-444` と `:860-1032`) と
    `vm/host/structured_clone/kinds.rs` (NEW: 約 420 行: `:445-859`、種類ごとの clone の関数)。外からの path
    (`super::super::structured_clone::clone_value`、`pending_tasks.rs:53`・`:651`、`indexeddb/value.rs:382`) は `mod.rs` に残るので
    変わらない。`kinds.rs` の関数は `pub(super)`。
  - 大きさ: 移動 約 420 行 (rename の検出で diff は小さい) と、`use` と visibility の約 15〜25 行。test は既存の
    `vm/tests/tests_structured_clone.rs`。
- **B. `gc/collect.rs` の split** (同じ規則の当てはめ。PM が認めた)。
  - seam: `collect_garbage` の phase 4 (`collect.rs:1431-2057`、AbortSignal ほか out-of-band の side-store の prune。crypto・wasm・IDB・
    Cache の prune もここ)。
  - file: phase 4 を `vm/gc/prune.rs` (NEW: 約 640 行) の `impl VmInner { fn prune_side_stores(&mut self, …) }` (NEW) に移す。
    `collect.rs` の残り (約 1430 行) は 1 つのまま保つ — `collect_garbage` の orchestrator (phase の順の呼び出し) と、header が inline に
    置くと決めた平らな `proto_roots` の literal (`collect.rs:1-9`)。phase 4 が phase 2・3 の局所変数を読むかは §10 U12 (読むなら引数に
    渡す)。
  - 大きさ: 移動 約 630 行と、関数の境界の約 20〜30 行。test は既存の GC の test (`vm/gc/tests.rs` ほか) と、各 side-store の prune の
    test。
- この plan の path の参照は split の後のものに揃えた (今の行番号は「今の `…:N`」と書き、split の後の file に「prereq B」と付けた。
  `structured_clone.rs` は Slice F が決めるので今の path のまま)。

---

## §6. Test (再現が先)

PR の割り当て: **G は PR-0a**、R・R-IDB・R-Cache・D・T・L・S は **PR-0b** (§5.3)。

harness: **実物の bracket を 2 回以上通す**。`ElidexJsEngine` に対して `crate::tests_engine_common::with_bound_ctx`
(`crates/script/elidex-js/src/tests_engine_common.rs:15-27` — `ScriptContext` を作って `HostDriver::with_bound` を呼ぶ、shell の
`eval_script` と同じ入口) を、同じ session / dom / document で複数回呼ぶ。script は `ScriptEngine::eval`。`Vm::new()` だけの test は
unbind が no-op で欠陥を通すので使わない (fixture は実物の形)。置き場所は `vm/tests/` の下の新しい file (NEW) — wasm の module の
定数 (`ANSWER_MODULE_BYTES_JS`、`MEM_WRITE_MODULE_BYTES`) が `vm::tests` の中で見える。IDB と Cache の backend は VM が in-memory で
作る (N6) ので、harness に足すものは無い。

### R. 再現 (直す前に落ちることを実行で確かめ、落ち方を記録する。「1 つ目」= bracket 1、「2 つ目」= bracket 2)

| # | 1 つ目 | 2 つ目で確かめること | 直す前の見込み (静的な読み) |
|---|---|---|---|
| R1 | `generateKey` (HMAC) の結果を global `k` に置く | `k.type === 'secret'`、`k.extractable`、`k.algorithm.name`、`k.usages.length` | TypeError (Illegal invocation) |
| R2 | 同上 | `crypto.subtle.sign('HMAC', k, data)` が 32 byte で resolve | TypeError で reject |
| R3 | 同上、`a = k.algorithm` も置く | `k.algorithm === a` (cached の同一性が bracket をまたぐ) | R1 と同じ |
| R4 | 同上 | `structuredClone(k).type === 'secret'` | DataCloneError |
| R5 | `i = new WebAssembly.Instance(new WebAssembly.Module(…))` (exports に触れない) | `i.exports.main() === 42` | panic (`exported_func.rs:86`) |
| R6 | `f = i.exports.main`、`e = i.exports` | `f() === 42`、`i.exports === e` | TypeError (non-exported-function) |
| R7 | `m = new WebAssembly.Memory({initial:1})` | `m.buffer.byteLength === 65536` | panic (`memory.rs:115`) |
| R8 | `b = m.buffer`、`new Uint8Array(b)[0] = 7` | `b.byteLength === 65536`、`new Uint8Array(b)[0] === 7`、`m.buffer === b` | 長さが黙って 0 |
| R9 | `t = new WebAssembly.Table({element:'anyfunc', initial:2})` | `t.length === 2` | panic (`table.rs:92`) |
| R10 | `g = new WebAssembly.Global({value:'i32', mutable:true}, 5)` | `g.value === 5`、代入して 6 | panic (`global.rs:94`) |
| R11 | `mod = new WebAssembly.Module(…)` | `WebAssembly.Module.exports(mod).length === 1`、`new WebAssembly.Instance(mod)` が成功 | panic (`module.rs:128` / `instance.rs:178`) |
| R12 | memory を export する module を instantiate、`v = new Uint8Array(i.exports.mem.buffer)` | `i.exports.write(9)` の後 `v[0] === 9` (2 つ目の bracket の binding で呼び出しが走り、同じ store に書く) | panic か TypeError |

timer をまたぐ形を 1 本: 1 つ目で鍵を作り `setTimeout` の callback で `k.type` を読む → `drain_timers` の bracket で発火 (R13)。
入口が eval → timer と違っても同じであることを固定する。

**R-IDB** (PM 1714 の Q3、実行での再現 1 本。同じ文書の実物の bracket を 3 回):
- 1 つ目: `indexedDB.open('d', 1)`、`onupgradeneeded` で `createObjectStore('s')`、`onsuccess` で `globalThis.db = req.result`
  (task は同じ bracket の `drain_tasks` で流れる — §1.1)。bracket の終わりで `db` が置かれていることを確かめる。
- 2 つ目: `db.name === 'd'`、`db.version === 1`、`const tx = db.transaction('s', 'readwrite'); tx.objectStore('s').put(1, 'k');
  tx.oncomplete = () => { globalThis.done = true; }`。
- 3 つ目: `done === true`、新しい transaction で `get('k')` の結果が 1。
- 直す前の見込み: 2 つ目で `db.name === ''`・`db.version === 0` (黙った既定値) と `db.transaction` の TypeError「IDBDatabase state
  missing」。assert は値ごとに分け、どれが落ちたかを PR の説明に写す。

**R-Cache** (PM 1714 の Q3、実行での再現 1 本。同じ文書の実物の bracket を 3 回):
- 1 つ目: `caches.open('v1').then(c => { globalThis.c = c; })`。
- 2 つ目: `try { c.keys().then(k => { globalThis.r = k.length; }, e => { globalThis.r = e.name; }); } catch (e) { globalThis.r = e.name; }`
  (同期の throw か reject かを問わない形)。
- 3 つ目: `r === 0`。
- 直す前の見込み: `r === 'TypeError'` (「Cache handle has no internal state」、`cache/natives.rs:63`)。

IDB の request / transaction / store / index / cursor (§1.1 の 12〜16) は再現の test を足さない: 後の bracket で見える差は属性の読みに
限られる見込みで、症状が無いこともあり得る (§1.1)。移す理由は症状ではなく D1 の判定 (r5) と J8 で、移した後の整合は D-1 / D-2 が
7 つそれぞれで固定する。R-IDB が見込みと違う落ち方 (落ちない、を含む) をした時は、その事実を PR の説明に書き、判定 (r5) で移すことを
変えない。

### G. guard (PR-0a)

- **G1**: CE の registry の mutex を poison してから (`ce_registry` の `Arc` を clone し、lock を持ったまま panic する closure を
  `catch_unwind` で受ける) `HostDriver::teardown_document` を `catch_unwind` の中で呼ぶ。unwind の後 `engine.vm().is_bound()` が
  false。直す前は bound のまま (落ちる)。slot `#11-teardown-document-bind-without-unbind-guard` の実行での再現。
- **G2**: 既存の `teardown_document_is_idempotent` (`content/iframe/lifecycle.rs:786`) と `drop_unbound_engine_runs_document_teardown`
  (`crates/script/elidex-js/src/tests_engine_s1a.rs:406`) が緑のまま。

### D. 文書の終わりでの clear と非継承

- **D-1 (17 それぞれ)**: 1 つの bracket で 17 すべてに entry を作る (`.buffer`・`.exports`・`.algorithm` に触れて逆引きと cache も
  埋める。IDB は open → upgrade で store と index を作り、cursor を開き、`IDBKeyRange.only(1)` を置く。Cache は `caches.open`)。
  各 map が空でないことを assert → `HostDriver::teardown_document` → 17 を **1 つずつ** 空と assert (1 つの clear を消す mutation が
  1 つの assert で落ちる形)。
- **D-2 (解放後の wrapper)**: D-1 の後、同じ engine を bind し直し (harness だけの経路)、`k.type`・`sign(k)`・`i.exports`・
  `m.buffer`・`t.length`・`g.value`・`f()`・`Module.exports(mod)`・`db.name`・`db.transaction('s')`・`range.includes(1)`・
  `req.result`・`tx.mode`・`store.name`・`index.name`・`cursor.key`・`c.keys()` がどれも **TypeError** (panic しない、黙った既定値を
  返さない)。保持した `b` は `byteLength === 0` で `new Uint8Array(b)` が TypeError (detach 済み)。
- **D-3 (backstop の本体)**: bracket を閉じた unbound の engine で `engine.vm().teardown_document()` (`Drop` が呼ぶのと同じ呼び出し、
  `engine.rs:846`) → 17 が空。`Drop` がそれを呼ぶこと自体は既存の G2 の test が固定している。
- **D-4 (経路ごと、umbrella §5 の test の方針)**: P1〜P4 は同じ `PipelineResult` の `teardown_document` を通る。その入口で 1 本
  (shell: 鍵と instance と IDB の database を作る → `teardown_document` → 17 が空)、加えて経路ごとに「経路を通った後、新しい文書の
  script から前の文書の鍵の global が見えない」を 1 本ずつ (P1・P2・P4。P3 は Shutdown の後に走る script が無いので、teardown の後の
  17 が空であることを見る)。P5・P6 は D-3 と G2 で守る (thread の harness は足さない — 受け手は PR-2、D3-4)。P8・P9 は VM の drop で、
  足す test は無い。既存の harness でどこまで書けるかは §10 U4。
  **P1・P2・P4 の行は N4 の pin を兼ねる (§4 D3-5)**: 前の文書の script で `globalThis.__pr0_mark = 1` と鍵の global を置き、経路を
  通った後の新しい文書の script で `typeof __pr0_mark === 'undefined'` と鍵の global が無いことを assert する。同じ `Vm` を張り替える
  変更が入ると realm の global が残って印が見え (`lifecycle.rs:382-407`)、この assert が落ちる。書けない経路があれば (U4)、その経路の
  pin を S3 だけで代えずに PM に返す (D3-5 の構造の保証が欠けるため)。

### T. IDB の transaction の abort

- **T-1**: 開いた backend の transaction を持つ state を作る → `release_document_state` → 同じ backend で新しい transaction が
  BEGIN できる (開いたまま残ると nested BEGIN で落ちる)。今の task の流し方では bracket の終わりに開いた transaction を行動から
  作れない (§3.1) ので、既存の white-box の先例 (`tests_indexeddb.rs` の `backend_swap_aborts_pending_requests_in_place` (`:638`)、
  `:670-680` の注) と同じ形で、`IdbTransaction::begin` の handle を state に入れて作る。abort の loop を消す mutation がこの test で
  落ちる。
- **T-2 (bracket の終わりで abort しない — §4 D1 の 3 層)**: T-1 と同じ white-box の形で開いた backend の transaction を持つ state を
  作る → bracket を閉じる (`Vm::unbind`) → state が残り、`backend_txn` が `Some` のまま (abort されていない) → 続けて
  `release_document_state` で abort される (T-1 と同じ確かめ方)。`Vm::unbind` に abort の loop を戻す mutation がこの test で落ちる。
- **T-3 (bracket をまたぐ transaction が後の bracket で commit する — §4 D1 の (a)、prereq C の後)**: 実物の bracket で、`db` を置いた後に
  `const tx = db.transaction('s', 'readwrite'); tx.objectStore('s').put(1, 'k'); tx.oncomplete = () => { globalThis.done = true; }` を走らせ、
  その bracket の task の流れを start の task の後・`IdbDeliver` の前で止める (white-box。書ける形 — prereq C plan §6 の「task を 1 つずつ
  進める seam」: `with_bound_ctx` の中で、関数を `engine.vm().eval(..)` で定義し本体を `engine.vm().call(..)` で走らせる (`Vm::call` は
  drain しない) → `engine.vm().inner.run_next_task()` (prereq C-2 が足す `#[cfg(test)]` の seam) で `IdbStartTransaction` だけを進める →
  残りは animation の checkpoint の経路と同じく `engine.vm().inner.drain_microtasks()` だけを走らせる) → bracket を閉じる → `backend_txn` が `Some` のまま残る → 次の bracket で task が流れ
  `done === true`、さらに次の bracket で `get('k')` が 1。直す前 (PR-0b の前) は `Vm::unbind` の rollback で `done` が立たず `get('k')` が
  `undefined`。
- **T-4 (prereq C の X1 の bracket 版 — §4 D1 の (b)、入力 (iii))**: T-3 と同じく A が bracket の終わりに開いたまま → 次の bracket で
  `db.transaction('s', 'readwrite')` の B を作り `get('k')` → B の作成は例外にならず (prereq C-2)、B は待ち、A の配送と complete の後に
  始まって A の put を見る。event の順は A の complete → B の get の success → B の complete。直す前は A が `Vm::unbind` で消え、B は
  A の put を見ない。
- **T-5 (prereq C の Y2 の bracket 版 — §4 D1 の (c)、入力 (iii)(v))**: 1 つ目の bracket で `c1 = open('n', 1)` を開いて global に置き
  (versionchange の handler は閉じない)、`open('n', 2)` → versionchange と blocked が出る (prereq C-3)。bracket を閉じる → 2 つ目の bracket で
  `c1.close()` → その後の checkpoint で upgradeneeded → success (old 1、new 2)。直す前 (PR-0b の前) は 1 つ目の bracket の終わりの
  `Vm::unbind` が blocked の open の request を event なしで消し、2 つ目の bracket で upgradeneeded も success も出ない。
- T-3〜T-5 は prereq C (C-1〜C-3) の着地の後の main でだけ書ける (PR-0b は C-3 の後に切る — §5.1)。置き場は R と同じ実物の bracket の
  harness (`with_bound_ctx` を複数回)。

### L. GC との lockstep

- **L1**: 1 つ目で鍵と instance と IDB の database と Cache を作って global に置く。2 つ目で global を消す。bracket の外で GC →
  該当の entry が無い (teardown を待たずに sweep が落とす)。続けて 3 つ目で新しい鍵を作り、`type` が新しい鍵のもの (`ObjectId` の
  再利用で古い entry に当たらない)。

### S. shell の入口 (end-to-end を 1 回)

- **S1**: `build_pipeline_interactive` の pipeline で `eval_script` を 2 回 (`lib.rs:317-324`): 鍵 → 使う。wasm と IDB の database も
  1 本ずつ。
- **S2**: `eval_script` で鍵を作って `setTimeout` を置く → `drain_timers` (`lib.rs:343-347`) の後に結果の global を読む。
- **S3 (N4 の pin、§4 D3-5)**: `build_pipeline_interactive` で 2 つの pipeline を作り、一方の `eval_script` で `globalThis.__pr0_mark = 1`
  を置く → 他方の `eval_script` で `typeof __pr0_mark === 'undefined'`。pipeline ごとに VM が別であることを固定する。

mutation の確認 (最終の head で 1 回、並列 2 本まで): `Vm::unbind` に 17 の clear のどれか 1 つを戻す → R / R-IDB / R-Cache / D-1 の
どれかが落ちる (戻した clear が IDB の 12〜16 なら D-1 の「bracket をまたいで entry がある」の assert — D-1 に 1 つ目と teardown の間で
bracket を 1 回挟む形にして、この mutation を捕まえる)。`release_document_state` から 1 つ消す → D-1 が落ちる。wasm / IDB の brand の
検査を 1 つ消す → D-2 が panic か既定値で落ちる。IDB の abort を `release_document_state` から消す → T-1 が落ちる。`Vm::unbind` に
abort の loop を戻す → T-2 が落ちる。`Vm::unbind` に IDB の 7 つの clear を戻す → T-3〜T-5 が落ちる。

守り方 (Supported-surface testing): engine-independent な crate に変更は無いので、VM の unit / integration (上の R・G・D・T・L) と
shell の integration (S) で守る。WPT の subset は足さない (umbrella §5 と同じ — `elidex-wpt` は WebCryptoAPI も wasm も宣言していない
ことは umbrella が確かめた。IndexedDB と Cache の宣言は §10 U13)。

---

## §7. architect / PM への問い

- **Q1 (architect — 裁定 r2、PM 1719 で採用)**: 読み N。例外 (a) は entity を参照する表の規則で、17 は対象外 (class 2)。entity を
  参照する 6 群は PR-0 は動かさず受け手が決める。案 B は棄却。CLAUDE.md の文面は user が承認し #939 で着地 (PM 1720)。§4 D1。
- **Q2 (architect — 裁定 r2 の Q2、PM 1719 で採用)**: class の書き方は鍵と wasm が「早めの解放」、IDB と Cache が仕様の寿命 (限定つき)。
  B1 への引き渡しは PR-0b が同じ PR で B1 の plan §8 に 1 行足す (PM が承認)。§4 D2。
- **Q3 (PM — PM 1714 で答え済み)**: IDB の状態 7 つと `cache_handle_states` は **PR-0 に入れる**。D1 の規則を clear の 15 群すべてに
  同じ形で当てる (§4 D1 の判定表)。IDB と Cache の再現の test を 1 本ずつ (§6 R-IDB・R-Cache)。症状が無い store は、そう書いて規則で
  移す理由を書く (§1.1、§4 D1 の判定表の後の段落)。
- **Q4 (PM — PM 1714 で答え済み)**: OOP の iframe の thread が明示の `teardown_document` を呼ばないことの受け手は **umbrella PR-2**
  (破棄の処理はすべての経路が teardown を通ることを前提にしている)。slot は立てない。PR-2 への引き継ぎの注は §4 D3-4、umbrella への
  反映は下の (4)。
- **Q5 (PM — PM 1714 で答え済み)**: 着地時の台帳の文言は §8 に書く (`#11-wasm-user-import-host-fn-builder` の 1 行を含む)。
- **Q6 (PM — PM 1714 で答え済み)**: PR-0 が `structured_clone.rs` を触るなら、CLAUDE.md の touch-time split に従い、独立の prereq split
  の PR を PR-0 より前に着地させる。doc の行を消して規則を避けない。→ PR-0 は触る (`:762`)。分割は VM-P4 の Slice F (`#11-vm-structured-clone-file-split`)
  (PM 1415。PM 1742 が prereq A を取り下げた)。
  draft 1 が見落としていた `gc/collect.rs` の touch (`:1710`) は prereq B で受ける (PM が認めた)。B は per-PR plan を持たない
  移動だけの独立 PR (§5.4)。
- **Q7 (PM — PM 1718 で答え済み)**: PR-0a (guard) と PR-0b (17 の移動) に分ける。store ごとには分けない。§5.3。
- **umbrella に要る反映 (この memo は umbrella を編集しない。umbrella の次の改訂で)**:
  1. §5 PR-0 の行からこの file への link。PR-0 の範囲に IDB の 7 つと `cache_handle_states` を足す (PM 1714) — 行の file の欄に
     `vm/host/indexeddb/` と `vm/host/cache/`。
  2. §5「ほかに plan が決めること」と §6 Risks の「wasm の adapter が bind ごとの `ScriptHostBinding` を持つ」は N1 で事実と合わないと
     分かった — 「binding は呼び出しごとで、storage を残すだけで足りる」に直す。
  3. §9 の 6 と 11 はこの memo の D3 と §6 R が受けた。
  4. **§5 PR-2 の範囲に足す (PM 1714 の Q4)**: OOP の iframe の thread の `Navigate` (`content/iframe/thread.rs:258`) と Shutdown
     (`:67`) は明示の `teardown_document` を呼ばず `Drop` の backstop (unbound) に頼るので、破棄の処理 (task と `timer_queue` を捨てる)
     を P5・P6 にも通す形を PR-2 の plan が決める (§4 D3-4 の注)。`#11-oop-iframe-navigate-completeness` との境界も PR-2 の plan が書く。
  5. **§5 の順序に PR-0 の前提を足す (PM 1714 の Q6 / PM 1737 / 1738 / 1742)**: `gc/collect.rs` の prereq split (§5.4 の B、PR-0a より前の
     移動だけの独立 PR)、prereq C (IDB の connection queue、C-1〜C-3、PR-0b の前)、VM-P4 の Slice F (`#11-vm-structured-clone-file-split`) (PR-0b の前)。
     PR-1 の plan の「鍵の `Arc` 化と structured clone への波及」は Slice F の後の file を触ることになる。
  6. §5 の PR の表の PR-0 を PR-0a / PR-0b の 2 行にする (PM 1718)。PR-0a = guard (`#11-teardown-document-bind-without-unbind-guard`)、
     PR-0b = 17 の寿命の移動 (`#11-wasm-objects-lose-storage-across-bind-brackets`、F2)。順は PR-0a → PR-0b。
  7. §5 PR-0 の条件 (a) の「`unbind-clear` が文書の境界か bracket の境界か」は裁定 r2 (読み N、PM 1719) で答えが出た — 条件の文を
     裁定への pointer に直す。
  8. **§1.4 の「未着地の前提は無い」(umbrella `:125`) は古い**: PR-0b の前に prereq B (`gc/collect.rs` の prune の split)、prereq C
     (C-1〜C-3、`docs/plans/2026-12-idb-connection-transaction-queue.md`)、VM-P4 の Slice F (`#11-vm-structured-clone-file-split`) が
     着地している必要がある (PM 1737 / 1738 / 1742)。文を「前提は §5 の順 (5 の項) — rsa 0.10 は #934 で着地済み」に直す。

---

## §8. 着地時の台帳の反映 (pmo への文言、PM 1714 の Q5)

PR-0a と PR-0b それぞれの着地の時に、PM が pmo に渡す文言 (どの PR の着地で渡すかを行頭に書いた)。`<PR>` と `<sha>` は着地の時に埋める。

- (PR-0b) `#11-wasm-objects-lose-storage-across-bind-brackets` → **閉じる**: 「wasm の 7 つの side-store を `Vm::unbind` から
  `Vm::release_document_state` (文書の解放) へ移した。bracket をまたいで使え、解放後の wrapper は TypeError。<PR> (<sha>)」
- (PR-0a) `#11-teardown-document-bind-without-unbind-guard` → **閉じる**: 「`ElidexJsEngine` の `HostDriver::teardown_document` を `with_bound` の guard に
  通した (本体は `Vm::release_document_state`)。unwind でも unbind される。<PR> (<sha>)」
- (PR-0b) `#11-wasm-user-import-host-fn-builder` → **1 行足す**: 「import した JS の関数は store の寿命 (文書) の間 GC の root。binding に依る値
  (pointer) を store に入れない — binding は呼び出しごとに張る (webcrypto PR-0 の D5)。」
- (PR-0b) `#11-idb-connection-queue` → **注を 1 行足す** (#459 の plan §8 `:499-508` が `idb_database_states` の生存をこの slot に渡して
  いるので、必ず足す):「bracket をまたぐ IDB の状態の生存は webcrypto PR-0b が受けた (<PR>、IDB の 7 つと abort の loop を 1 つの塊で
  文書の終わりに移した — #459 の plan `:502` の per-turn の abort を覆した)。connection ごとの transaction の直列化は prereq C が
  受けた (<C の PR>)。この slot に残るものと受け手は prereq C の plan の §8 が正。」
- (PR-0b) `#11-idb-transaction-turn-spanning` (PM 1743 で open に登録 — Owner CI/tools、Re-eval 2027-01-15) → **閉じる**: 「PR-0b が
  bracket の終わりの per-turn の IDB の rollback (`Vm::unbind` の abort の loop) を消し、transaction は bracket をまたいで生きて後の
  bracket で commit する (§6 T-2〜T-5、<PR> (<sha>))。prereq C (`docs/plans/2026-12-idb-connection-transaction-queue.md` §1.1 の U9) が
  前提として引いた slot。」
- (PR-0b) umbrella F2 (`CryptoKey` の状態が bracket をまたいで失われる) → umbrella の台帳の行を **済** に: 「<PR> (<sha>)」。
- (PR-0b) IDB と Cache の handle の同じ欠陥 (PM 1714) → slot は立てていないので、PR-0 の行に「IDB の 7 つと `cache_handle_states` も同じ規則で
  移した」を添えるだけ。
- `#11-cross-batch-wrapper-identity` → 変えない。裁定 r2 の 3 により、entity を参照する 6 群のうち u2・u4・u5・u6・u10 の clear の時点は
  umbrella (`docs/plans/2026-12-vm-unbind-held-object-state.md`) が、u11 はこの slot と B1 が決める (PR-0 は判定表で受け手を名指しただけ)。裁定が受け手への入力として採った「群の中でも解除・配送・取消の時点を
  分ける」は裁定の file に在る。
- (PR-0b) B1 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md` §8) → PR-0b 自身が 1 行足す (§4 D2)。台帳の操作は無い。
- `#11-session-storage-cleared-per-turn` → 変えない (PR-0 の判定表 u12 が受け手として名指しただけ)。

---

## §9. 棄却した案

- **案 B: bracket ごとの clear を残し、wasm の panic だけ TypeError に直す。** 症状の修正。鍵・wasm・IDB・Cache の object が turn を
  またいで使えないままで、仕様に対する欠陥が残る (§4 D1)。umbrella I4 と PM 1714 に衝突する。
- **`Vm::bind` で「前と違う文書か」を検出して、その時だけ clear する。** 棄却するのは検出して **clear** する形だけ。World の
  同一性は C1 の `WorldBinding` が持ち、別の World への bind は拒否する (clear はしない)。`EcsDom` の address は pipeline の move
  で変わり、`Entity` の番号は World の間で重なる。
- **`unbind(teardown: bool)` の flag。** 決定の表面を呼び出し元に移すだけ (2f と #459 が同じ理由で棄却)。
- **`CryptoKey` を entity + component にする。** §4 D2 の 4 つの理由。
- **`teardown_document` では clear せず、GC と VM の drop だけに任せる。** 仕様の寿命 (object / agent) には最も近いが、古い VM が
  drop されるまで素材を持ち続け、同じ `Vm` を使い回す経路 (harness) で残る。umbrella I4×I6 と PM 1710 の受け入れ条件
  (「すべての経路で clear」) に合わない。IDB は開いた transaction を abort する時点が無くなる。B1 で agent の終わりに移す時に、この
  形に近づく (§4 D2)。
- **bracket をまたいで `ScriptHostBinding` を保存し、bind のたびに張り直す。** 借用の型は保存できず、呼び出しごとに作る今の形で
  足りる (N1)。張り直しを足すと 2 つ目の経路になる。
- **`Vm::teardown_document` を `with_bound` の closure からそのまま呼ぶ (unbind が 2 回)。** 動くが、「body が自分で unbind する
  bracket」という 2 つ目の形になる。本体を切り出して unbind を bracket に 1 回にする (§4 D6)。
- **解放の後の wasm / IDB の wrapper を `.expect` / 既定値のまま残す (production では解放後に script が走らないから)。** 同じ `Vm` の
  teardown → rebind の整合は #459 で守る対象になっている。pub な API の列で届く panic と黙った誤りを残さない。
- **store ごとに PR を切る (`CryptoKey` と wasm / IDB と Cache)。** 判定の段 (D1) が 2 つの PR に分かれ、間に「同じ段 (r5) なのに
  場所が違う」状態が残る (PM 1710、umbrella §8、PM 1714 の Q3)。分割は guard と移動で切った (PM 1718、§5.3)。
- **IDB の 7 つのうち症状の見える database と key range だけを移す。** 7 つは互いを `ObjectId` で指し (J8)、clear と abort は 1 つの
  塊 (`lifecycle.rs:183-196`)。半分だけ移すと `tx.db` などが state の無い相手を辿る状態を作る。
- **entity を参照する clear (u2・u4・u5・u6・u10・u11) も PR-0 で動かす。** 同一性の問題 (`#11-cross-batch-wrapper-identity`) と
  cross-DOM の前提 (B1) という別の軸が入り、PM 1714 の範囲 (IDB と Cache) を越える。判定表で受け手を名指すに留める
  (u2・u4・u5・u6・u10 の受け手は umbrella (`docs/plans/2026-12-vm-unbind-held-object-state.md`))。
- **P5・P6 に明示の `teardown_document` を PR-0 で足す。** realtime の close と unload の event の振る舞いが変わり、17 の寿命と
  別の軸が入る。受け手は PR-2 (PM 1714、§4 D3-4)。
- **案 D (「unbind-clear」は文書の境界。entity を参照する 6 群も文書の寿命であるべき残りと書く)。** 裁定 r2 が棄却 — entity の表の
  行き先を、その設計を持つ slot を読まずに決めることになり、最終形 (component) とも違う中間の形を正準にする (PM 1719)。
- **IDB の backend の transaction を bracket の終わりで abort し続ける (state だけ文書の寿命にする)。** 仕様上生きている transaction を
  bracket の終わりで abort する欠陥が残り (§4 D1 の 3 層)、abort した transaction の state を残すと J8 の結合が崩れる。#459 `:502` を
  覆す理由。
- **N4 を `PipelineResult` の field の可視性で保つ。** crate root の private は crate の中に見えるので、struct を子の module に移して
  accessor にする変更 (`.runtime` 179・`.dom` 555 か所) が要り、`&mut EcsDom` を返す accessor は `std::mem::replace` で閉じない
  (§4 D3-5)。pin の test を選んだ。
- **N4 を grep の事実 (pipeline の field の個別の代入が 0 行) のままにする。** review の慣習に頼る形で、Security by structure に合わない
  (裁定 r2 の注 2)。
- **`structured_clone.rs` / `collect.rs` の doc の行を書き換えずに残す・消して 1000-line の規則を避ける。** 書かれた寿命が誤りになる
  行を残すのは事実と合わない comment を作ることで、消すのは規則の回避 (PM 1714 の Q6)。

---

## §10. 確かめた事実と、まだ確かめていない事実

### 自分で読んで確かめたもの (draft 1 は `2615fc1f`、draft 2 の追加は `9752215a`、draft 3 の追加は `c34cf114`)

draft 1: `lifecycle.rs` の全文 (654 行)、`engine.rs:384-448`・`:821-847`、`handle.rs:40-75`・`:165-225`、`host/state.rs:12-65`・
`:108-138`、`host/wasm/exported_func.rs:255-318`、`runtime.rs:115-127`、`wasm_payload.rs:22-70`、`vm/mod.rs:1160-1193`・`:1840-1878`、
`host/crypto_key.rs:160-190`、`marshal/key.rs:16-30`、`host/array_buffer.rs:196-216`・`:240-270`、shell の P1〜P6 の各行と
`lib.rs:196-209`・`:312-324`・`:484-502`、先例の plan の冒頭〜§1・§4 の STAYS・§5・§6.1、B1 の plan の `:92-103`・`:447-470`。

draft 2 の追加: `lifecycle.rs:150-215`・`:405-501`・`:540-654` (読み直し)、`vm/mod.rs:2250-2335` (IDB と Cache の field の doc)、
`host/cache/natives.rs:40-90`、`host/cache/marshal.rs:60-85`、`host/cache/mod.rs:80-105`、`host/cache/backend.rs:44-52`、
`host/indexeddb/request.rs:85-150`、`host/indexeddb/database.rs:30-60`・`:84-90`・`:228-330`、`host/indexeddb/key_range.rs:20-45`・
`:112-126`、`host/indexeddb/mod.rs:152-162`・`:280-325`、`host_data/mod.rs:300-325`、`host_data/engine_feature/bind.rs:110-150`、
`engine.rs:160-172`、`interpreter.rs:55-75`、`gc/collect.rs:1-30`・`:1700-1712` と phase の番号の行、`structured_clone.rs` の節の
見出しと `:1-55`・`:755-780`、`tests_indexeddb.rs:670-722`、`tests_indexeddb_common.rs:20-75`、umbrella §5 PR-0 / PR-2 の条件。
draft 3 の追加 (`c34cf114`): CLAUDE.md の全文 (#939 の後の例外 (a))、裁定 r2 と文面の案の file、umbrella §5 PR-0、#459 の plan の
`:25`・`:54`・`:333-343`・`:497-510`、B1 の plan §8 (`:661-687`)、`lifecycle.rs:170-200`・`:380-440`、`lib.rs:196-212`、
`gc/collect.rs:1-12`、`gc/trace.rs:745-754`・`:1158-1162`・`:1196-1199`、`host/indexeddb/mod.rs:150-162`・`:280-300`、
`natives_promise.rs:335-356`、`host/indexeddb/txn.rs:30-34`、`elidex-script-session/src/engine.rs:177-230`。
§1・§4・§5 の grep は本文に式と結果を書いた。

### まだ確かめていないもの (実装の前に scout に回す問い、または test が答えるもの)

- **U1. 症状の実行での確認。** §1.1 の表と §6 R / R-IDB / R-Cache の「直す前の見込み」は静的な読み。PR-0b の step 1 が実行で確かめる
  (PM 1710 の条件 (c)、PM 1714)。見込みと違う落ち方をした行は、PR の説明に実際の落ち方を書く。
- **U2. IDB の request / transaction / store / index / cursor の wrapper を後の bracket で使った時の症状** (§1.1 の 12〜16)。各
  native が state の lookup の失敗で TypeError か既定値か panic かを読んでいない。D1 の判定 (r5) は症状に依らないので PR-0 の範囲は
  変わらない。D-2 が 7 つの解放後の形を固定する。
- **U3. `structuredClone` が engine の test の VM で使えるか** (R4)。global の登録は `vm/globals.rs:920` にあるが、mode の gate は
  読んでいない。使えなければ R4 は worker への `postMessage` の clone に置き換えるか、落とす。
- **U4. shell の test の置き場所と、経路ごとの harness** (D-4、S)。`build_pipeline_interactive` を使う test は shell に多数ある
  (`git grep -c 'build_pipeline_interactive(' -- crates/shell/elidex-shell/src` の合計が 90) が、P1 (app の navigation)・P2
  (content の navigation)・P4 (iframe の unload) を network なしで通す既存の harness (`app_test_support.rs`、
  `content_test_support.rs`、`content/iframe/lifecycle.rs` の test) がどこまで使えるかは読んでいない。書けない経路があれば、
  その経路は N4 の pin (§4 D3-5) が欠けるので、D-4 の入口の test と S3 で代えずに PM に返す。
- **U5. wasm の呼び出しが DOM の host 関数に届く module を test で作れるか** (J7 を DOM の読み書きで直接見る R の追加)。VM の経路の
  `instantiate` は空の import だけを受ける。runtime の linker が host 関数を既定で定義しているかは読んでいない。作れなければ
  J7 は N1 の型の議論 (借用の型は保存できない) と R12 で守る。
- **U6. `gc/trace.rs` / `gc/collect.rs` の wasm・`CryptoKey`・IDB・Cache の arm が unbound の間の GC でも同じに働くこと。** arm が DOM を
  読まないことは grep の行から読んだが、関数の全文は読んでいない (IDB の 7 つの prune の全行を含む)。L1 が実行で確かめる。
- **U7. VM の test のうち「`unbind` の後に 17 が空」を期待するもの。** `tests_wasm.rs` の `unbind` の 13 行と
  `tests_crypto/crypto_key.rs:219-222` を見た限り、clear を assert する test は無い (`:219` は entry を手で消す形)。IDB と Cache の
  test (`tests_indexeddb*.rs`、`tests_cache.rs`) は `UnbindOnDrop` で 1 bracket を閉じる形で、`idb_*_states` を読む行
  (`tests_indexeddb.rs:650-717`) は unbind の後の clear を assert していない。PR-0b の step 2 の後に `cargo test -p elidex-js --all-features` で
  確かめ、落ちた test は「古い寿命の assert」か「回帰」かを 1 件ずつ判定する。
- **U8. scout の報告から写した行** (自分では読み直していない): worker と SW の VM が unbind しないことの全体
  (`worker_thread.rs:171` の comment と `bind_worker` の 2 行は読んだ。loop の全文は読んでいない)。
- **U9 (答え済み 2026-12-12、PM 1737): bracket の終わりに開いた IDB の transaction は残り得る。** 経路: shell の
  `animation_microtask_checkpoint` (`crates/shell/elidex-shell/src/lib.rs:333`) は `run_microtasks` → `drain_microtasks` だけで task を
  流さない (`crates/script/elidex-js/src/engine.rs:328-332`)。その bracket の promise job が書き込むと BEGIN が走り、`IdbDeliver` が
  `pending_tasks` に残り、checkpoint の `idb_cleanup_transactions` (`natives_promise.rs:353`) が transaction を inactive にする。扱いは
  §4 D1 の決定 (prereq C の後の PR-0b)。
- **U14 (答え済み 2026-12-12): 直列化は無い。** `IdbTransaction::begin` (`crates/dom/elidex-indexeddb/src/transaction.rs`) は connection の
  状態を見ずに BEGIN を実行し、失敗は JS の throw になる (`host/indexeddb/database.rs:288-290`)。connection は `backend.conn()` の 1 本を
  共有する。2 つ目の BEGIN が error になるのは SQLite の振る舞いからの推測で、prereq C の plan が test で固定する。
- **U10. Storage の instance cache (`lifecycle.rs:357`、`clear_storage_instance_cache`) の判定。** u12 の data は r4 (文書より長い) だが、
  instance cache は wrapper の slot で、field の doc (`VmInner::storage_local_instance`) を読んでいない。class 1 (r3) なら判定表の
  u12 の行を分ける。どちらでも PR-0 は動かさない。
- **U11. IDB の 7 種の wrapper の作成で、state の insert が alloc と同じ関数の中にあるか** (D4 の前提 — brand check が entry を見ても
  生きている wrapper を拒まない)。`database.rs:22`・`key_range.rs:22` は同じ関数の中と読んだ。残りの 5 種と、IDB の 7 file の行数
  (§5.2) は読んでいない。
- **U12. `collect.rs` の phase 4 が phase 2・3 の局所変数を読むか** (§5.4 の B の関数の境界。prereq B の PR が答える)。
- **U13. `elidex-wpt` が IndexedDB と Cache の subset を宣言しているか** (§6 の守り方)。宣言していれば、その subset が PR-0 の前後で
  変わらないことを確かめる。
