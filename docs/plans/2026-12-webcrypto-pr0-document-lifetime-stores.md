# WebCrypto in parallel PR-0b — `CryptoKey`・wasm・IDB・Cache の表を bracket の寿命から文書の寿命へ

Status: **実装済み** (§6.1 の step 1〜4。前提 PR は #1517)。umbrella = `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md` の PR-0 の per-PR plan。PR-0 は guard (PR-0a) と寿命の移動 (PR-0b) に分かれ (PM 1718)、PR-0a と前提 (GC の prune の分割、IDB の connection queue、structured clone の分割、`WorldBinding`) は着地済み。この文書は **PR-0b** と、その前に出る小さい前提 PR (§5) を述べる。受ける slot: `#11-wasm-objects-lose-storage-across-bind-brackets` (PM 1710)、`#11-idb-transaction-turn-spanning` (PM 1743)、umbrella F2 (`CryptoKey`)、IDB と Cache の handle の同じ欠陥 (PM 1714)。

根拠の段は決定の行末に **[仕様]** / **[設計原則: <名>]** / **[測定]** (読んだ code と grep を含む) / **[VM-defined]** で書く。既存ブラウザの振る舞い・構造はどの決定の根拠にもしていない。path の `vm/` は `crates/script/elidex-js/src/vm/`、`shell/` は `crates/shell/elidex-shell/src/` の略。code の参照は file と symbol で書く (行番号は書かない)。

---

## §1. 問題と目的

### 1.1 今の形

`Vm::unbind` (`vm/lifecycle.rs`) は bracket の終わりごとに走る。shell は同じ文書のまま script / timer / event / network の turn を別々の `with_bound` で囲むので、次の **16 の表** は turn ごとに空になる。wrapper (JS の object) は heap に残るので、後の turn の script は行の無い wrapper を持つことになる。

| 群 | 表 | key → value |
|---|---|---|
| IDB (6) と処理 | `idb_request_states`・`idb_transaction_states`・`idb_database_states`・`idb_object_store_states`・`idb_index_states`・`idb_cursor_states`。clear の前に `idb_roll_back_and_delete` (開いた取引の巻き戻しと、待っている削除の実行) | wrapper の `ObjectId` → 状態 (handler・結果・相手の `ObjectId`、backend の取引) |
| Cache (1) | `cache_handle_states` | `ObjectId` → cache の名前 |
| wasm (7) | `wasm_module_storage`・`wasm_instance_storage`・`wasm_memory_storage`・`wasm_table_storage`・`wasm_global_storage`・`wasm_exported_func_storage`・`wasm_backed_buffers` | `ObjectId` → engine-bridge の handle (最後の 1 つは ArrayBuffer → Memory) |
| `CryptoKey` (2) | `crypto_key_states`・`crypto_key_js_cache` | `ObjectId` → 鍵の data / cached の 2 つの `ObjectId` |

`idb_key_range_states` と `idb_record_states` は taxonomy の class 4 (SNAPSHOT、clear しない) で、この計画の対象外。

### 1.2 確かめた事実 (79c1c18a9)

- **N1. 16 のどれも `Entity` を持たない** (`git grep -n -w -E 'Entity|entity_bits' -- vm/host/indexeddb vm/host/cache vm/host/wasm vm/host/crypto_key.rs vm/wasm_payload.rs` = 0 行、対照: 同じ式で `vm/host/node_proto.rs` = 13 行)。したがって CLAUDE.md の例外 (a) の対象外で、寿命は仕様と taxonomy の class が決める。今の clear の comment が例外 (a) や「次の bind = 別の DOM」を理由に引くのは誤り。
- **N2. 新しい文書は新しい VM。** `ElidexJsEngine::new()` を呼ぶ production の code は `shell/pipeline.rs` の 1 か所で、pipeline は dom と runtime を一緒に持つ。別の World への bind は `WorldBinding` が拒む (C1)。
- **N3. wasm の host binding は呼び出しごと。** `ScriptHostBinding` は借用の型で保存できず、`call_wasm_exported_function` (`vm/host/wasm/exported_func.rs`) が呼び出しの時点の bind から作り、戻る時に guard が外す。表を残しても古い pointer は残らない。
- **N4. 16 の表の member で DOM か session を pointer 越しに読むのは wasm の export 関数の呼び出しだけで、既に `host_if_bound()` を先に見る** (`git grep -n 'host()\|host_if_bound\|\.dom()\|session()' -- vm/host/indexeddb vm/host/cache vm/host/crypto_key.rs vm/host/subtle_crypto vm/host/wasm` が当たるのは `exported_func.rs` の 2 行だけ)。`indexedDB.open()` の `storage_origin_key` と `ensure_cache_backend` は `host_data` を `Option` で読み、unbound でも止まらない。IDB の event の配送は `deliver_idb_versionchange` が `is_bound()` を先に見て、残りは bracket の中の task。
- **N5. backend。** IDB の backend は VM ごとに in-memory で作られる (`ensure_idb_backend`。`install_idb_backend` を呼ぶ shell の code は無い — `git grep -n -w install_idb_backend -- crates/shell` = 0 行、対照: `crates/script` は 13 行)。Cache の backend は `HostData` が持つ。
- **N6. 文書の終わりの入口。** `PipelineResult::unload` (`shell/pipeline/document_end.rs`) = `fire_unload` → `take_queued_for_others` → `destroy`。`destroy` = `mark_destroyed` → `HostDriver::teardown_document` → (bracket の中で) `Vm::release_document_state`。engine の `Drop` は unbound の VM に `Vm::teardown_document` を呼ぶ。経路の一覧は §4 D3。
- **N7. worker と service worker の VM は engine を持たず、unbind も release も通らない** (`vm/worker_thread.rs` の `run_worker_with_source` は関数の終わりで VM を drop する。`vm/sw_thread.rs` に `release_document_state` の呼び出しは無い)。`indexedDB` は worker の global にも登録される (`register_indexeddb_global` は scope の種類で分けない)。
- **N8. GC。** 16 の表はすべて sweep が key の mark で刈る (`vm/gc/prune.rs`)。終わっていない取引と、connection queue に居る open request は root (`vm/gc/roots.rs`)、listener を持つ開いた connection は keepalive (`KeepaliveClass::IdbDatabase`)。GC を始める量 (`gc_bytes_since_last`) に足されるのは object 1 つあたりの固定の見積もりと、配列・Map・live collection の分だけ。

### 1.3 目的

1. 16 の表が bracket をまたいで生き、wrapper が参照されている限り使える。 **[仕様: Web Cryptography API §13.3 / WASM JS API 2 §4.1・§4.2 / Indexed Database API 3.0 §2.1.1 / Service Workers §5.4]**
2. 文書の終わりのすべての経路で 16 が空になり、開いた取引は巻き戻され、次の文書の open は待たされない (PM 3763 / 4133)。**[仕様: Indexed Database API 3.0 §2.1.1。設計原則: Security by structure]**
3. 同じ文書の前の script の connection は `versionchange` を受け取り、閉じるまで upgrade を待たせる (PM 3763 / 4133)。**[仕様: Indexed Database API 3.0 §5.1 step 10]**
4. 「`Vm::unbind` は文書の終わりではない」が taxonomy に 1 回だけ書かれ、16 の clear の理由の comment が事実に合う。**[設計原則: One issue, one way]**

範囲外: entity を参照する表 (C3 / C4、D1 の表)、sessionStorage (`#11-session-storage-cleared-per-turn`)、別の context の connection を待つこと (`#11-idb-cross-tab-versionchange-vm`)、origin の backend を入れること (`#11-idb-origin-backend-not-installed`)。

---

## §2. 同時に満たす不変条件と交点 (edge-dense: 6 軸)

| # | 不変条件 |
|---|---|
| J1 | **bracket をまたぐ生存**: 16 の行は `Vm::unbind` で消えない |
| J2 | **brand と行は別の問い**: brand は slot (`ObjectKind`) だけが決める。行が無い = 解放された、で答えは 1 つ (D4) |
| J3 | **GC との lockstep**: 行の寿命 ⊆ wrapper の寿命。`ObjectId` は再利用されるので、sweep が刈ることは正しさの条件 |
| J4 | **文書の終わりでの解放**: 文書が終わるすべての経路で 16 が空になり、巻き戻しと待っている削除が必ず走る |
| J5 | **結合**: wasm の 7 つは一緒に生き一緒に消える (`wasm_backed_buffers[buf] == mem` ⇔ `wasm_memory_storage[mem].view.is_some()`)。IDB の 6 つは互いを `ObjectId` で指し、開いた `backend_txn` は行を落とす前に必ず巻き戻す (backend の取引に `Drop` の巻き戻しは無い) |
| J6 | **量の上限**: bracket ごとの clear が無くなった表は、GC を始める量に自分の大きさを足す (D11) |

交点 (1 行 = 1 つの機構の決定):

- **J1×J2**: 文書が生きている間は行が必ずある (作成と挿入は同じ関数で、間に script は走らない — §10)。行を見る問いは解放の後にだけ「無い」と答える。
- **J1×J3**: clear が無くなると行を落とすのは sweep と解放だけ。足す機構は無い。bracket をまたいだ prune を試験で固定する (L1)。
- **J1×J5**: 群ごとに 1 つの塊で動かす。database だけ残して取引を消す形、Memory だけ残して逆引きを消す形を作らない。
- **J1×J6**: 到達できない行は次の GC まで残る。GC は量で始まるので、script が大きさを決める行は量に数える (D11)。
- **J2×J4**: 解放の後も wrapper は heap に残る (production ではその VM で script は走らず、試験だけが届く)。行を読む member は InvalidStateError、行を使わない member は拒まない (D4)。
- **J3×J4**: 解放と sweep は同じ行を落とす 2 つの経路で、どちらが先でも結果は同じ (どちらも開いた取引を巻き戻してから落とす)。
- **J4×J5 (wasm)**: 解放は wasm-backed の ArrayBuffer を `array_buffer_detach` で detach してから 7 つを落とす。
- **J4×J5 (IDB)**: 解放は `idb_roll_back_and_delete` → 6 つの clear の順。要るのは backend だけで、unbound でも同じ結果になる。
- **J4×J1 (通知)**: 待っている削除を bracket の終わりに強制しなくなるので、強制が起きるのは文書の終わりだけになる。そこで積まれる `versionchange` の要求が送られるよう、文書の終わりの順を決める (D8)。
- **J1×J3 (待ち)**: 前の script の connection は、閉じるか collect されるまで開いている。後の open が待つのは仕様どおり。collect が待ちを終わらせる時は、それを見る task を GC が積む (D9)。
- **J3×J5 (wasm)**: export した Table / Global の wrapper は、作った Instance を辿る。Instance は exports を通して関数の wrapper を残すので、中の funcref の同一性が GC で失われない (D5)。関数から Instance への向きは今ある。
- **J6×J4**: 解放は量を見ない (表ごと落とす)。量の検査は C2 が `Vm::unbind` に置いた bracket の終わりの 1 つだけ。

---

## §3. Spec coverage map

引用は 2026-12-28 に `.claude/tools/webref` で引いた (`heading webcrypto 13.3` ほか、`heading wasm-js-api-2 4.1` ほか、`body IndexedDB-3 database-connection` / `close-a-database-connection` / `open-a-database-connection` / `delete-a-database` / `transaction-lifecycle` / `database-interface`、`heading service-workers 5.4`、`body html destroy-a-document` / `unload-a-document` / `the-storage-interface`、`aoid ecma262 DetachArrayBuffer`)。

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web Cryptography API §13.3 CryptoKey internal slots | — | slot は object のもので、object が生きている限りある | `crypto_key_states` / `crypto_key_js_cache` の clear を `Vm::unbind` から外す | ✓ | yes |
| Web Cryptography API §13.4 CryptoKey interface members | — | `algorithm` / `usages` は cached の object を返す | `require_crypto_key_this` を brand と行に分ける (D4) | ✓ | yes |
| Web Cryptography API §13.5 Serialization and deserialization steps | serialization | 5 つの slot を読む | `vm/host/serialized_value/interfaces.rs` の `crypto_key_states` の読み (D4) | ✓ | yes |
| Web Cryptography API §14.3.3 The sign method | — | key を引数に取る method の代表 | `require_crypto_key_arg` と `vm/host/subtle_crypto/marshal/params.rs` の同じ形の検査 (D4) | ✓ | yes |
| WASM JS API 2 §4.1 Interaction of the WebAssembly Store with JavaScript | — | 「Each agent has an associated store」 | wasm の 7 つの寿命 | ✓ | no |
| WASM JS API 2 §4.2 WebAssembly JS Object Caches | — | Memory / Table / Global / Exported Function の cache は agent のもの | 4 つの表と `exports_id` の同一性 | ✓ | no |
| WASM JS API 2 §5.1 Modules | — | `[[Module]]` を読む static method と Instance の構築 | `require_module` / `require_module_argument` (D4)、`WasmModule` の大きさ (D11) | ✓ | yes |
| WASM JS API 2 §5.2 Instances | — | `exports` getter は `[[Exports]]` を返す | `native_wasm_instance_exports_get` (D4)、`WasmInstance` の大きさ (D11) | ✓ | yes |
| WASM JS API 2 §5.3 Memories | — | `[[Memory]]` / `[[BufferObject]]` | `require_memory_this` (D4)、作成と `grow` の量 (D11)、解放の時の detach | ✓ | yes |
| WASM JS API 2 §5.4 Tables | — | `[[Table]]` | `require_table_this` (D4)、作成と `grow` の量 (D11) | ✓ | yes |
| WASM JS API 2 §5.5 Globals | — | `[[Global]]` | `require_global_this` (D4) | ✓ | yes |
| WASM JS API 2 §5.6 Exported Functions | — | `[[FunctionAddress]]` は agent の store に対する address | `call_wasm_exported_function` と、funcref の引数の 3 か所 (D4) | ✓ | yes |
| Indexed Database API 3.0 §2.1.1 Database connection | — | 「If the execution context where the connection was created is destroyed …, the connection is closed」。bracket は境界でない | IDB の 6 つの寿命。解放の場所 (D6)、閉じる手順 (D9) | ✓ | yes |
| Indexed Database API 3.0 §2.7.1 Transaction lifecycle | lifetime 4–5 | 「When a transaction is aborted the implementation must undo (roll back) any changes」。commit の条件は「all requests … have completed and their returned results handled」 | bracket の終わりの巻き戻しを消す。文書の終わりの巻き戻し (D9) | ✓ | yes |
| Indexed Database API 3.0 §4.4 The IDBDatabase interface | — | 「If an IDBDatabase object is garbage collected, the associated connection must be closed」 | `require_db_this` と行の読み (D4)、`connections_to` の「行が無い = 閉じた」 | ✓ | yes |
| Indexed Database API 3.0 §5.1 Opening a database connection | 10.1–10.5 | openConnections は「the set of all connections, except connection, associated with db」。`versionchange` → `blocked` → 全部が閉じるまで待つ | `vm/host/indexeddb/conn_queue.rs` (code は変えない。前の script の connection が残ることで初めて届く枝 — D9) | ✓ | yes |
| Indexed Database API 3.0 §5.2 Closing a database connection | 1–4 | step 2 と 4 は forced の時だけ | 文書の終わりに行う / 行わない手順 (D9) | ✓ | no |
| Indexed Database API 3.0 §5.3 Deleting a database | 6–11 | step 6 が `versionchange` を積み、step 11 が削除する | `idb_run_waiting_deletions` を文書の終わりだけに (D8) | ✓ | yes |
| Service Workers §5.4 Cache | — | 「A Cache object represents a request response list」 | `cache_handle_states` の寿命、`require_cache_name` (D4) | ✓ | yes |
| WHATWG HTML §7.5.9 Unloading documents | unload 12・18 | `unload` の event の後に cleanup | `PipelineResult::unload` の順 (D8) | ✓ | yes |
| WHATWG HTML §7.5.10 Destroying documents | destroy a document 5–6 | step 5「Run any unloading document cleanup steps … defined by this specification and other applicable specifications」、step 6 が task を走らせずに捨てる | `Vm::release_document_state` に 16 の解放を足す | ✓ | no |
| WHATWG HTML §12.2.1 The Storage interface | broadcast | storage の変更の broadcast は origin を宛先に持つ | 前提 PR (§5) | ✓ | yes |
| ECMA-262 §25.1.3.5 DetachArrayBuffer ( arrayBuffer [ , key ] ) | — | detach した buffer の長さは 0、操作は TypeError | 解放の時に wasm-backed の buffer に既存の `array_buffer_detach` を呼ぶ (呼ぶ時点は VM-defined) | ✓ | no |

**Breadth**: K=6 specs、M=23 entries (verified 2026-12-28 via `python3 .claude/skills/elidex-plan-review/preflight.py` の `total entries (M): 23`・`unique specs (K): 6`)。**Split decision**: K≥6 で分割 default の域。仕様の軸では分けない — 6 つの仕様で振る舞いを変える行は「clear の場所」と「解放の後の答え」の 2 つの規則に集まり、表の種類ごとに PR を切ると同じ規則に 2 つの読みが残る (PM 1718)。preflight の label の表に WASM JS API・Indexed Database API・Service Workers が無いので、その行は citation の自動検査の対象外 — 節の番号と題は上の `heading` の出力から写した。

### §3.1 User-input touch audit

- page が動かせる入力は「どの turn で作り、どの turn で使うか」。直した後は使えるようになるだけで、新しい入力の経路は増えない。
- page が増やせる量: bracket をまたいで生きる行の数と大きさ。上限は到達可能性 (GC) で、GC が量を見られるよう D11 が足す。
- 隣接する面: (i) `structuredClone(key)` は行を読む (D4 の答えに揃う)。(ii) `crypto` の singleton の slot は class 1 で触らない。(iii) Cache の backend は origin の共有で、cache の名前は秘密でない。(iv) 別の文書からの `versionchange` は前提 PR (§5) が宛先を持たせる。

---

## §4. 設計の決定

### D1. 判定と分担 — 読みは architect の裁定 r2 (PM 1719)、分担は VM P4 と確認済み

**判定**: 例外 (a) とその clear は entity を参照する per-VM の表の規則で、entity を参照しない `ObjectId` / 名前が key の表は対象外。その寿命は仕様が決め (object / agent / execution context)、置き場は taxonomy の class。16 は class 2 で `Vm::unbind` をまたぐ。bracket ごとの clear を残す案は棄却 (§9)。 **[設計原則: ECS-native first (判定ルールの主語)。仕様: §1.3 の 1 の各節]**

**`Vm::unbind` が今触るものの分担** (正は `docs/plans/2026-12-vm-unbind-held-object-state.md` §3a と §4。両方が触る所は `Vm::unbind` の本体と taxonomy の comment の class 2 / class 3 の文で、後から着地する側が合わせる。C1 / C2 は着地、C3 / C4 は未着手なので PR-0b が先):

| 表・処理 | 動かす側 | 行き先 |
|---|---|---|
| IDB の巻き戻しと待っている削除 (`idb_roll_back_and_delete`) | PR-0b | `release_document_state` |
| IDB の 6 つ | PR-0b | 同上 |
| `cache_handle_states` | PR-0b | 同上 |
| wasm の 7 つ | PR-0b | 同上 |
| `crypto_key_states` / `crypto_key_js_cache` | PR-0b | 同上 |
| `touch_states` / `touch_list_states` / `data_transfer_states`、IntersectionObserver の root | VM P4 C3 | 同上 |
| Range / NodeIterator の登録と instance、Selection、mutation dispatcher の取り外し | VM P4 C4 | 同上 |
| CE の reaction queue、transient な MutationObserver の登録、slot-change の印、notify の microtask | VM P4 (C3 が pin、C4 が判定し直す) | 残す |
| `mutation_observers.clear_pending_records()` | VM P4 (C3 が pin) | 残す |
| SW の worker 側の dispatch ごとの 5 つ、host の pointer、global の `entity_bits`、`crypto` の singleton の cache | どちらも動かさない | 残す |

PR-0b は `HostData` を別の `Vm` へ移す code を足さない (PM 3658)。

### D2. 16 はどの class か

- **entity にしない。** (1) `CryptoKey`・IDB の object・`Cache` は仕様上 JS の object で、同一性は object、DOM の木にも browsing context にも属さず、system が query する対象でもない。(2) entity にしても wrapper から引く `ObjectId` → `Entity` の表が要り、それは例外 (a) の対象そのもの。(3) wasm の payload と IDB の backend は `Rc` で `Send` でない。(4) `CryptoKeyData` は `Send + Sync` だが、適格であることは「すべき」と別。 **[設計原則: ECS-native first (Side-store→component 判定ルールは per-entity の状態の規則で、対象外)]**
- **class**: taxonomy (`vm/lifecycle.rs` の comment) の **class 2 (DOCUMENT-LIFETIME)** に「wrapper 自身の `ObjectId` が key で、`Entity` を参照しない表 (`CryptoKey` の 2 つ、wasm の 7 つ、IDB の 6 つ、`cache_handle_states`)。行は sweep が wrapper と一緒に落とし、残りは `release_document_state` が落とす」を足し、class 3 の例から「IDB handles」を消す。新しい class は作らない。見出しの語**「Wrapper-lifetime taxonomy」** は保つ (CLAUDE.md が `git grep -n 'Wrapper-lifetime taxonomy' -- crates/script/elidex-js` で指す、PM 1720)。PR の説明にこの式が見出しの 1 行に当たることを書く。 **[設計原則: 設計優先 (既存の taxonomy に載せる)、One issue, one way]**
- **寿命の形** (class 2 の文に書く):
  - 鍵と wasm: 行の寿命 = wrapper の寿命 (GC)、上限 = agent。文書の終わりの clear は、VM と文書が 1 対 1 の今の構造での早めの解放。**[寿命: 仕様 (Web Cryptography API §13.3、WASM JS API 2 §4.1)。早めの解放: VM-defined、設計原則: Security by structure]**
  - IDB と Cache: 仕様の寿命。connection は execution context が壊れた時に閉じる。 **[仕様: Indexed Database API 3.0 §2.1.1]**
- **B1 への引き渡し** (PM 1719): 同じ agent の文書が 1 つの `Vm` を共有するようになると、全表の一括の clear は agent の終わりだけになる。PR-0b は同じ PR で `docs/plans/2026-06-agent-scoped-ecsdom-world.md` の §8 の一覧の末尾に次の 1 行を足し、`release_document_state` の comment にも同じ受け手を書く。 **[設計原則: TODO 先送り禁止 (受け手を同じ場所に書く)]** `- **Document-lifetime ObjectId-keyed side-stores under a shared Vm (webcrypto PR-0b, PM 1719).** PR-0b clears the CryptoKey / wasm / IndexedDB / Cache side-stores in Vm::release_document_state because today one Vm serves one document. Under B1 the VM-wide bulk clear happens only at agent end; keys and wasm objects follow object reachability and the agent's store; IndexedDB / Cache rows are dropped at a document's destruction only for that execution context's connections, unfinished backend work and handles — decide per owner and live reference.`

### D3. 文書が終わる経路と、秘密が次の文書に渡らないこと

| # | 経路 | 入口 | 16 を落とすもの |
|---|---|---|---|
| P1 | app mode の navigation と閉じる時 | `shell/app/navigation.rs` の `unload_with_frames` (navigation と `close_documents`) | `unload` → `destroy` |
| P2 | content thread の navigation | `shell/content/navigation.rs` の `unload_with_frames` → `send_queued_for_others` | 同上 |
| P3 | content thread の Shutdown | `shell/content/message_dispatch.rs` の `unload_with_frames` → `send_queued_for_others` | 同上 |
| P4 | content thread の channel が閉じた | `shell/content/event_loop.rs` の `run_event_loop` の終わり (`destroy_all` → `destroy`) | `destroy` |
| P5 | in-process の frame | `shell/content/iframe/lifecycle.rs` の `unload_entries` (`unload`) と `destroy_iframe_handle` (`destroy`) | `unload` / `destroy` |
| P6 | frame の thread | `shell/content/iframe/thread.rs` の `Unload`・`Navigate` (`unload`) と loop の終わり (`destroy`) | 同上 |
| P7 | `App` の `Drop` | `shell/app/mod.rs` (`destroy`) | `destroy` |
| P8 | engine の `Drop` (上のどれも通らなかった pipeline) | `crates/script/elidex-js/src/engine.rs` (unbound の時だけ `Vm::teardown_document`) | 同じ本体。bound のまま落ちる VM は VM ごと落ちる |
| P9 | worker / service worker の VM の終わり | `vm/worker_thread.rs`・`vm/sw_thread.rs` | VM の drop (D10) |

P1〜P8 はすべて `Vm::release_document_state` の 1 つの本体に届く。 **[測定: `git grep -n '\.unload()\|\.destroy()\|unload_with_frames' -- crates/shell/elidex-shell/src` の呼び出しを読んだ。設計原則: One issue, one way (解放の本体は 1 つ)]**

- **D3-1. 秘密の境界は VM の heap。** 鍵の素材に届く道は wrapper の参照だけで、次の文書は必ず新しい VM (N2)。文書の終わりの clear はその上の層 (古い VM が drop されるまで素材を持ち続けない)。clear が消さないのは export 済みの byte と、実行中の job が持つ参照 (後者は umbrella の PR-2)。bracket ごとの clear は境界を守っていなかった (export した byte は heap に残る) ので、外しても分離は弱くならない。**[設計原則: Security by structure]**
- **D3-2. 「新しい文書は新しい VM」を試験の pin で保つ** (C1 の拒否は同じ World への bind を通すので、別の性質)。navigation の経路ごとに、前の文書の script が `globalThis` に置いた印と鍵の global が新しい文書の script から見えないことを assert する (§7 S-pin)。文書を切り替える経路を足す PR は同じ PR でその経路の pin を足す — この 1 文を pin の試験の冒頭と taxonomy の comment に置く (PM 12-12)。`PipelineResult` の field の可視性では保てない (crate の中から代入でき、`&mut EcsDom` の accessor は差し替えを通す)。 **[設計原則: Security by structure]**

### D4. 解放の後の member — brand は slot、行が無ければ InvalidStateError (PM 3724)

- **2 つの問いに分ける。** (1) brand: `ObjectKind` だけを見る。合わなければ今と同じ TypeError。(2) 行: brand が通った後、その member が行を読むなら行を引く。**行が無い = 解放された = InvalidStateError**。行を使わない member (EventTarget の member、event handler の属性、`IDBDatabase.close()`、`IDBFactory` の member) は拒まない。 **[設計原則: One issue, one way (1 つの状態に 1 つの答え)。型と文言: VM-defined]**
- **helper は 1 つ**: `released_row_error` (NEW、`vm/host/dom_exception.rs`、既存の `invalid_state_error` の上に作る) が InvalidStateError の `VmError` を返す。16 の表の「行が無い」の枝はすべてこれを呼ぶ:
  - wasm: `require_module`・`require_module_argument`・`native_wasm_instance_exports_get`・`require_memory_this`・`require_table_this`・`require_global_this` の 6 か所が brand の後に行を見る。`WebAssembly.instantiate(module)` は `require_module` を通らないので、共通の `instantiate_module` の中の `.expect` は helper の error を返す形に替える (constructor は throw、非同期は reject)。これで `.expect("…brand-check guarantees storage entry exists")` の 13 か所のうち残る 12 か所 (13 か所は `git grep -c 'brand-check guarantees storage entry exists' -- vm/host/wasm` = exported_func 1 / global 2 / instance 1 / memory 2 / module 3 / table 4 の和) は解放の後も届かない不変条件のままになる。export 関数の呼び出しと、funcref の引数が行を引く 3 か所 (`exported_func.rs`・`global.rs`・`table.rs` の `wasm_exported_func_storage.get`) も同じ helper に替える。引数の 3 か所は、行を引く前に kind (`ObjectKind::WasmExportedFunction`) を見る: 別種の object は今と同じ TypeError、kind が合って行が無い時だけ InvalidStateError。
  - IDB: `require_request_this`・`require_txn_this`・`require_db_this`・`require_store_this`・`require_index_this`・`require_cursor_this` は slot だけを見るまま。行を読む member は行の accessor を通し、今の 2 種類の枝を helper に寄せる: 「… state missing」の TypeError (`git grep -n 'state missing' -- vm/host/indexeddb` の 8 行のうち `value.rs` の key range を除く 7 行) と、黙った既定値 (`db_name_of` の `unwrap_or_default`、`native_db_get_version` の `map_or(0, …)`、取引の getter の `and_then` ほか)。
  - Cache: `require_cache_name` の「Cache handle has no internal state」を helper に。
  - `CryptoKey`: `require_crypto_key_this`・`require_crypto_key_arg`・`marshal/params.rs` の同じ形の 3 か所は今 brand と行を 1 つの条件で見て TypeError を返す。brand と行に分け、行が無ければ helper。`serialized_value/interfaces.rs` の行の読みも同じ。
  - Promise を返す method (`SubtleCrypto`、`Cache`) では、同期の throw か reject かは今の経路のまま。
- **unbound の印**: 行が残るので「行が無い = unbound」は使えない。DOM や session を読む member は `host_if_bound()` を先に見る。16 の表で該当するのは wasm の export 関数の呼び出しだけで、既にそうなっている (N4)。PR-0b が足す gate は無い。 **[測定: N4 の式]**
- **wasm-backed の buffer**: 解放は `wasm_backed_buffers` に載っている buffer を `array_buffer_detach` で detach してから 7 つを落とす。保持された buffer は detach 済みとして振る舞う。 **[振る舞い: 仕様 (ECMA-262 §25.1.3.5)。解放の時に detach すること: VM-defined]**
- collection・walker ほか C2 の kind の解放の後の答え (今は TypeError) は、その kind が brand check の計画の gate の下に移る PR が同じ helper に揃える (裁定)。PR-0b は触らない。

### D5. wasm の host 状態が bracket をまたぐ形

残すのは 7 つの表の全部。bind ごとに張り直すものは無い (N3) — 張り直しを足すと、呼び出しごとの bind と 2 つ目の経路になる。JS の関数の import が入る時 (`#11-wasm-user-import-host-fn-builder`)、import した関数は store の寿命の間 GC の root になり、binding に依る値を store に入れない — PR-0b は `vm/lifecycle.rs` の wasm の comment にこの条件を 1 行書く。 **[設計原則: 設計優先、One issue, one way]**

**export した Table / Global は作った Instance を残す。** funcref を JS に返す時は、既にある関数の wrapper を引く (`funcref_reverse_lookup`)。script が表だけを持っていると、GC が Instance と exports と関数の wrapper を落とし、同じ要素が `null` に変わる。`WasmTablePayload` と `WasmGlobalPayload` に `instance_id: Option<ObjectId>` (NEW。constructor が作ったものは `None`) を足し、`vm/gc/trace.rs` の 2 つの kind の arm がそれを mark する (関数の `instance_id` と同じ形)。Memory は wrapper を引かないので要らない。 **[仕様: WASM JS API 2 §4.2 (同じ function address には agent の cache の同じ関数が返る)]**

### D6. 解放の本体

PR-0a が `Vm::release_document_state` を切り出し、`HostDriver::teardown_document` を `with_bound` に通した (着地済み)。PR-0b は `VmInner::release_object_stores` (NEW) (`vm/lifecycle.rs`) を足し、`release_document_state` が worker の停止の後・task を捨てる前に呼ぶ。中の順: wasm-backed の buffer の detach → wasm の 7 つ → `CryptoKey` の 2 つ → `idb_roll_back_and_delete` → IDB の 6 つと `idb_conn_queue_bound = 0` → `cache_handle_states`。群の間に順の依存は無い。document の事情を読まない関数にしておく (D10 の受け手が worker の終わりから呼べる)。`Vm::unbind` からは 16 の clear と巻き戻しを消す。 **[設計原則: One issue, one way]**

### D7. ScriptSession・Layering

16 は ECS を読まず書かない。動かすのは VM の lifecycle と brand / 行の検査で、ScriptSession の操作でも engine-independent な algorithm でもない。IDB の巻き戻しは既存の `elidex-indexeddb` の呼び出しのまま。D11 の大きさの計算は engine-independent な crate に置く。**[設計原則: ScriptSession as the sole Script↔ECS boundary、Layering mandate]**

### D8. 文書の終わりの順 — 解放が積む `versionchange` の要求を送る

- **事実**: 待っている削除を強制するのは `idb_run_waiting_deletions` で、まだ通知していない削除には `enqueue_versionchange` で他の context 宛ての要求を積む (§5.3 step 6)。PR-0b の後、これが走るのは文書の終わり (と backend の差し替え) だけ。`unload` は今 queue を `destroy` の前に取るので、解放が積んだ要求は取られない。解放が他者宛てに積むのはこの 1 種類だけで、解放は service worker の client の要求 (`sw_client_outgoing`) を消す。 **[測定: `release_document_state` から届く `enqueue_` は `enqueue_versionchange` だけ]**
- **決定**: `PipelineResult::unload` = `fire_unload` → `take_queued_for_others` → `destroy` → `take_pending_idb_versionchange_requests` をもう一度呼んで `queued.idb_versionchange_requests` に足す。各 queue を、その最後の作り手の後に取る: storage の変更と service worker の要求は `unload` の event が最後の作り手、IDB の要求は解放が最後の作り手。 **[設計原則: Concurrency by ownership and phases。仕様: Indexed Database API 3.0 §5.3 step 6 (削除は開いた connection に `versionchange` を送る)]**
- **経路ごとに起きること**:
  - P2・P3: 要求は `send_queued_for_others` で送られる。
  - P1 (navigation と、`App` の `close_documents`) と frame (P5・P6 の `unload`): 戻り値は今も捨てている。変えない。app mode は 1 文書だけで読む相手が無い。frame は親の thread の channel が生きているが、積んだ物を親へ渡す経路が無い。frame の queue の受け手は `#11-storage-broadcast-per-document-recipient` (Owner L3、§8)。
  - `destroy` だけの経路 (P4・P7、P5・P6 の `destroy`): 巻き戻しと削除は走る。要求は `HostData` の FIFO に積まれ、読まれずに VM と落ちる (channel の相手が居ないか、process の終わり)。
  - turn ごとの take (`shell/content/event_loop.rs` の `pump_turn`): 行が残るので、待っている削除は後の turn の task として普通に進み、その turn の take が通知を運ぶ。bracket の終わりの強制が無くなるだけで、code は変えない。
  - engine の `Drop` (P8、unbound): 巻き戻しと削除は backend だけで走る。要求は積まれるが読まれない。
- `enqueue_versionchange` と `idb_run_waiting_deletions` の doc (「before an unbind」「after an unbind the request is gone」) を文書の終わりに書き直す。

### D9. connection を閉じる手順 — 行うこと・行わないこと

文書の終わり (execution context の破棄) に **行う**:
- 終わっていない取引を中止し、開いた `backend_txn` を巻き戻す。仕様は connection が閉じるとだけ書き、forced とは言わず、未完了の取引をどうするかも書かない。明示の `commit()` を呼んだ取引は、結果の受け取りを待たずに commit してよい (§2.7.1 lifetime 5、§5.4 step 2.1)。PR-0b は、backend の transaction がまだ開いている取引を、どちらも区別せず中止する。backend の commit が済み、`complete` の前に文書が終わった取引の書き込みは残る (§5.4)。backend が VM ごとの今は、失われた書き込みを見る相手が居ない。origin の backend を入れる PR が、`commit()` 済みの取引を文書の終わりに書き終えるようにする (§8)。中止した書き込みを戻すことは §2.7.1 の「must undo (roll back) any changes」。 **[中止すること: VM-defined。巻き戻すこと: 仕様]**
- 待っている削除を実行する。§5.3 の先行する request の待ち (step 3)、通知の完了 (step 7)、connection が閉じる待ち (step 9) は行わず、削除の後に通知を積む。HTML §7.5.9 / §7.5.10 は task を捨てるだけで、削除を強制する根拠ではない。今の main が bracket の終わりに行う処理をそのまま文書の終わりに移したもの。 **[VM-defined]**
- 6 つの表を落とす = connection が閉じる (`idb_close_pending` は行の無い connection に true を返す)。 **[仕様: §2.1.1]**

**行わない**:
- §5.2 step 2 の request ごとの `AbortError` と `abort` の event、step 4 の `close` の event。どちらも forced の時だけの手順で、§2.1.1 は文書の終わりに forced を立てない。加えて HTML §7.5.10 step 6 が task を走らせずに捨てる。 **[仕様]**
- §5.2 step 3 の「取引が終わるのを待つ」。上の巻き戻しで即座に終わる。 **[VM-defined]**
- 別の context で待っている upgrade / 削除を進めること。今の VM は自分の connection だけを待つ (`#11-idb-cross-tab-versionchange-vm`)。

**同じ文書の前の script の connection による待ちは正しい。** §5.1 step 10.1 の openConnections は db の connection の全部で、script や task の終わりは connection を閉じない。閉じるのは `close()`、execution context の破棄、GC (§4.4。`abort` / `error` / `versionchange` の listener を持つ開いた connection は collect されない — `KeepaliveClass::IdbDatabase`) だけ。したがって前の script が開いて閉じていない connection は `versionchange` を受け取り、閉じなければ request に `blocked` が出て、閉じるまで upgrade は待つ。参照も listener も無い connection が閉じる時点は GC で、VM-defined (§10 U9)。 **[仕様: Indexed Database API 3.0 §5.1 step 10、§4.4]**

**GC が connection を閉じた時は、待っている request を進める。** 待ちを見直すのは microtask checkpoint だけで、`Vm::unbind` の GC は最後の checkpoint の後に走る。何も起きない tab では次の入力まで進まない。`collect_garbage` は、`prune_side_stores` が `idb_database_states` の行を落とし、かつ connection queue に request が居る時だけ、`PendingTask::IdbRecheckQueues` (NEW) を 1 つ積む (既に積んであれば積まない)。task の中身は空で、その後の checkpoint の `idb_schedule` が見直す。積むのは sweep と prune の後で、heap の割り当ても script も無い。積んだ task は `has_queued_tasks` に見えるので shell の loop は待たずに次の turn に入る。 **[仕様: §4.4 と §5.1 step 10.5 (全部が閉じたら進む)。設計原則: 設計優先 (task と checkpoint の既存の経路に載せる)]**

### D10. worker / service worker の終わり — 受け手の slot に条件として渡す

- **事実** (N5・N7): worker の VM は unbind しないので、16 の表は今も worker の寿命の間ある (PR-0b は worker の振る舞いを変えない)。終わりは VM の drop で、巻き戻しは通らない。今は backend が VM ごとの in-memory で VM と一緒に落ちるので、開いた取引も待っている削除も、見える相手が居ない。見えるようになるのは origin の backend が worker の VM に入る時。
- **決定**: PR-0b は worker の終わりに解放を通さない。`#11-idb-origin-backend-not-installed` (Owner VM P4) に次を条件として渡す (台帳の文は §8): 「worker / service worker の VM に共有の backend を入れる PR は、その thread の終わりのすべての出口で `VmInner::release_object_stores` を呼ぶ。engine の `Drop` の経路 (P8) で積まれる `versionchange` の要求を誰が読むかも、その PR が決める」。出口はどちらの関数にも 2 つある: script の評価が失敗した時の `return` と、loop を抜けた後の関数の終わり (`run_worker_with_source`・`run_service_worker`。loop の中の `break` はすべて後者に来る)。同じ 1 行を、2 つの file の `bind_worker` の前の comment に書く。**[仕様: Indexed Database API 3.0 §2.1.1 は worker の context にも当たる — 受け手が満たす。設計原則: Supported-surface testing (今足す呼び出しは、production と同じ形でそれを落とせる試験が書けない)、TODO 先送り禁止 (受け手と条件を同じ場所に書く)]**
- この slot の受け入れには PM 3763 が「文書の終わりと worker の終わりで接続が閉じる」を既に足している。上の条件はその満たし方を書く。逆の案は §9。

### D11. GC の量の勘定 — bracket ごとの clear が無くなった表は自分の大きさを足す

- **なぜ要るか**: 今は bracket の終わりに表ごと落ちるので、到達できない `WebAssembly.Memory` の linear memory や鍵の素材は turn ごとに返る (Memory・Instance は自分の store を持ち、payload の drop で返る — `WasmRuntime::new_memory` / `instantiate`)。PR-0b の後は次の GC まで残り、GC は量で始まるが、その量は object 1 つの固定の見積もりしか見ない (N8)。C2 が同じ問いに量の勘定で答えた (`docs/plans/2026-12-vm-unbind-c2-kept-rows.md` §1.4)。 **[設計原則: clear しなくなった表は別の上限を要る (C2 の先例)]**
- **足すもの** (配列・Map・live collection と同じ形で `gc_bytes_since_last` に足す。大きさの計算は engine-independent な crate) **[VM-defined]**:

  | 表 | 足す量 | 足す所 |
  |---|---|---|
  | wasm の store (`wasm_instance_storage`・`wasm_memory_storage`・`wasm_table_storage`・`wasm_exported_func_storage` が持つ) | その store の linear memory と table が、前に数えた時から増えた byte 数 (下の「store の増加」) | `Instance` の構築と `instantiate`、`Memory` / `Table` の constructor、2 つの `grow`、export 関数の呼び出しの後 |
  | `wasm_module_storage` | `WasmModule::retained_bytes` (NEW) (`crates/script/elidex-wasm-runtime/src/module.rs`): 持っている byte 列の長さ + compile した image の長さ (`wasmtime::Module::image_range`) | `Module` の構築、`compile`、`instantiate(bytes)` |
  | `crypto_key_states` | `CryptoKeyData::retained_bytes` (NEW) (`crates/api/elidex-api-crypto/src/key.rs`): 素材の byte 数 | `alloc_crypto_key` |
  | 残り (Global、export 関数、逆引き、cached の 2 つ、IDB の 6 つ、Cache) | 足さない | Global・export 関数・Cache の行は固定の大きさと名前だけ。IDB の結果の値は heap の object で、既に数えられている。IDB の request は実行を待つ `put` の record を持つ (`pending_op`) が、その取引は終わるまで GC の root で、GC を早めても減らない (実行した時に消える) |

- **store の増加は store が数える。** wasmtime は store に付けた `ResourceLimiter` に、linear memory と table の作成 (`current` = 0) と増加を大きさつきで知らせる。export していないもの、start 関数や wasm の中の `memory.grow` による増加も通る (通らないのは shared memory だけ)。`HostState` に数えるだけの limiter (NEW。常に許す。table は要素数 × pointer の大きさ) を 1 つ持たせ、`WasmRuntime` の `Store::new` の 4 か所 (`git grep -n 'Store::new(' -- crates/script/elidex-wasm-runtime/src` の 5 行のうち `engine_conv.rs` の試験を除く) を、limiter を付ける 1 つの関数にまとめる。`take_grown_bytes` (NEW) が前に取った後の増加を返して 0 に戻し、host は上の所でそれを `gc_bytes_since_last` に足す。export 関数の呼び出しと `grow` では、成功でも trap や例外でも足す (trap の前に増えた memory は残る)。構築が失敗した時は store ごと落ちるので足す物が無い。同じ store を複数の wrapper が持っても 2 重に数えない。許した後に確保が失敗した増加も数えるが、collect が早まるだけ。上限は置かない (`#11-vm-memory-limit` が受ける)。 **[設計原則: One issue, one way (memory を作る / 増やす経路ごとに大きさを足さない)。測定: wasmtime 51.0.2 の `runtime/limits.rs` の doc と、`runtime/vm/memory.rs`・`table.rs` の `limit_new` / 増加の呼び出し]**
- **検査の場所は足さない**: C2 が `Vm::unbind` に置いた `collect_if_over_threshold(0)` がそのまま働く。16 の clear が無くなるので、その検査の後に `unbind` が手放す物の一覧から IDB の行が外れる (C2 の計画の文を直す — §6.4)。
- **上限**: bracket の終わりの後、前の GC から後に作られた到達できない行の量は `gc_threshold` を超えない (超えた turn の終わりで collect する)。1 つの長い bracket の中では main と同じ (native の中で GC が始まらないことは `#11-vm-native-call-blocks-gc` のまま)。§7 L2。
- IDB の cursor が持つ key と範囲の copy は足さない: script が作った値と同じ大きさで、量が string を数えないのと同じ扱い。

### D12. 速さ — checkpoint ごとの全表の走査

- **事実**: microtask checkpoint ごとに `idb_cleanup_transactions` と `reserve_backend` が `idb_transaction_states` の全行を見る。待っている open があると `conn_queue_requests` が全部の request も見る。終わった取引と request の行は、script が wrapper を持つ間と次の GC まで残るようになるので、表の大きさは仕事の量を表さなくなる。
- **決定**: 走査は表でなく、終わっていないものの一覧を見る。`IdbUnfinished` (NEW、`vm/host/indexeddb/schedule.rs`) は `ObjectId` の `Vec` を 2 つ持つ: 用の済んでいない取引と、connection queue に居る request。`VmInner` では今の `idb_conn_queue_bound` と置き換える (field の数は変わらない)。
  - 入れる所は 1 か所ずつ: 取引は `create_transaction` / `create_upgrade_transaction` の行の挿入、request は `idb_conn_queue_bound` を増やしている所。
  - 抜く所は走査そのもの: 見た時に用の済んだもの・行が無いものを `retain` で落とす。終わりの 2 か所 (`txn.rs`) に外す処理は足さない。取引の「用が済んだ」は **`Finished` で、かつ `upgrade_request` が `None`**。upgrade の取引は commit の時に `Finished` になるが、open request への結果はその後の task の中の `settle_open_request` が渡し、そこで初めて `upgrade_request` が消える。その間も `has_running_upgrade` は「まだ」と答えなければならない (次の request が先に進む)。`Finished` だけで抜くとこの窓の答えが変わる。`connections_to` と `reserve_backend`、`gc/roots.rs` は今と同じ `Finished` の判定を残す。
  - GC の prune は、mark の無い id を 2 つの一覧からも落とす (`ObjectId` は再利用される)。終わっていない取引と queue の request は root なので、落ちるのは終わったものだけ。`vm/gc/roots.rs` のその 2 つの走査も一覧を見る。
  - 同じ一覧に替える所: `idb_cleanup_transactions`・`reserve_backend`・`conn_queue_requests` (upgrade の request を先に探す枝は要らなくなり、消す)・`connections_to`・`has_running_upgrade`。`idb_roll_back_and_delete` は表のまま。
  - **connection も同じ形にする**: 待っている open があると、checkpoint ごとに `connections_to` が `idb_database_states` の全行を見て並べ替える。閉じた connection の行も残るので、それまでに開いた数だけ遅くなる (測定で見つけた)。`IdbUnfinished` に 3 つ目の一覧 `connections` を足す。入れるのは `create_database_wrapper` の 1 か所。抜くのは `connections_to` の走査で、条件は §5.2 step 3 の「閉じた」= close pending で、終わっていない取引が無い。`close()` の後も取引が走っている connection は残る。閉じた connection には取引を作れないので、抜けたものは戻らない。**root ではない**: 前の 2 つと違い、`gc/roots.rs` はこの一覧を見ない。script が離した connection が回収されて閉じる規則 (§4.4) は変わらない。event の順は今と同じ id 順で、一覧の順には依らない。
  - 行は getter のために残す。
  **[設計原則: One issue, one way (「まだ動いているもの」の答えを 1 つに)。PM 4189]**
- **測り方**: `crates/script/elidex-js/benches/idb_put_get.rs` に group を 1 つ足す。前の turn までに `keep.push(db.transaction("s"))` で作って終わった取引を K 個 (K = 0 / 1,000 / 10,000) 持たせ、(a) microtask checkpoint だけの bracket、(b) `put` の発行から `complete` まで (複数の bracket)、(c) `unbind` と GC を含む 1 turn、(d) 待っている open が 1 つある時の (a) を測る。main の `db` は bracket の終わりに失効するので、測る connection は両側とも測る turn の中で開き直し、`success` と `complete` が届いたことを毎回確かめる。既存の group も測る。
- **線**: main に対する時間の比 ≤ 1.05。走るたびの散らばりが線までの距離より大きい時は命令数で決め、比 ≤ 1.02 (`docs/plans/2026-12-serialized-value-and-idb-storage.md` §4.7 と同じ規則)。(c) は残る行を GC が見る分だけ増え得るので、K に対する増え方を別に書く。超えたら止めて PM に上げる。toolchain の版は同じ command の中で出す。**[測定で決める]**
- **wasm の limiter は測らない**: repo に wasm の bench は無い (`git grep -l -i 'wasm\|WebAssembly' -- '*/benches/*'` = 0 行、対照: `crates/script/elidex-js/benches/` に 3 file)。limiter が呼ばれるのは memory と table の作成と増加の時だけで、足し算 1 回。この理由を PR の説明に 1 行書く (PM 12-28)。

### D13. backend の差し替え (`Vm::install_idb_backend`)

形は今のままにする: 同じ backend なら何もしない (`Rc::ptr_eq`)。違う backend なら古い backend で `idb_roll_back_and_delete`、待っている request を `AbortError` で終わらせ (`abort_pending_idb_requests`)、取引・database・store・index・cursor の 5 つを落とす。**直すのは未配送の 2 つ**: (1) `abort_pending_idb_requests` は connection queue の所属を先に消すので、upgrade が走っていて結果をまだ受け取っていない open request を見落とす。所属を消す前に集め、同じ `AbortError` にする。(2) 差し替えの前に積んだ取引の `complete` / `abort` の task は、取引の行が無ければ何もしない。一覧 (D12) も空にする。shell に差し替えの呼び手は無い (N5)。行が bracket をまたいで残るので、同じ backend を bracket ごとに渡す呼び手では `ptr_eq` の早い return が行を守る唯一の物になり、「普通は空の状態に入るので no-op」という comment は誤りになる (直す)。差し替えで行を失った 5 種類の wrapper は D4 の答え (InvalidStateError) になる — 「行が無い」の原因が文書の解放でも backend の交代でも、表現が無いという同じ状態。 **[設計原則: One issue, one way。差し替えは仕様に無い: VM-defined]**

---

## §5. 前提 PR — origin を宛先に持つ通知

PR-0b の前に、独立の小さい PR を 1 つ出す (gate は無く、差分を PM が読む — PM 4187)。HTML §12.2.1 の broadcast と IndexedDB の versionchange は origin を宛先に持ち、受ける文書が照合する。

- `DocumentTarget` (`crates/script/elidex-script-session/src/window_message.rs`) に `Origin(SecurityOrigin)` を足す (この origin の全文書)。
- `BrowserToContent::StorageEvent` と `BrowserToContent::IdbVersionChange` (`shell/ipc.rs`) が `target` を持つ。送る側 (`shell/app/content_messages.rs`) が宛先を書き、受ける文書 (`shell/content/message_dispatch.rs`) が自分の origin と照合して、合わなければ捨てる。opaque な origin は自分とだけ等しい。
- versionchange の答え (`ContentToBrowser::IdbConnectionsClosed`) は、合わない時も返す (connection を持たない文書を待たせない)。
- service worker の答えと `IdbUpgradeReady` (文書宛て) は `#11-tab-notice-without-document-identity` (Owner L3) に残る。
- 試験は `crates/shell/elidex-shell/src/content_origin_notice_tests.rs` (NEW: 前提 PR が作る)。versionchange の対照の期待値は、前提 PR では `None` (connection が turn を越えない)、**PR-0b が `Some("1:2")` に変える** (§7 S-notice)。

**[仕様: WHATWG HTML §12.2.1 (broadcast storage の相手は、origin が同じ settings object の `Storage`)、Indexed Database API 3.0 §5.1 step 10.2 (db に結び付いた connection に送る)。設計原則: Security by structure (宛先は送る側が決め、受ける側が照合する)]**

---

## §6. 実装の step と file

### 6.1 step (commit 4 つ。各 commit の前に `cargo fmt --all`)

0. **前提**: §5 の前提 PR が main に着地している。
1. **走査の一覧と wasm の trace** (寿命を変える前に入れられ、それだけで緑になる): D12 の `IdbUnfinished`、D5 の Table / Global → Instance。
2. **寿命の移動と解放の後の答え**: 試験を先に書く (§7 の K・T・R・S)。`Vm::unbind` から 16 の clear と巻き戻しを消し、`release_object_stores` を足す (D6)。`released_row_error` と member の直し (D4)。taxonomy (D2)。`unload` の順 (D8)。待ちの見直しの task (D9)。差し替え (D13)。
3. **量の勘定**: store の limiter、2 つの accessor、足す所 (D11)、L2、bench の group (D12)。測った値を PR の説明に書く。
4. **comment と文書**: §6.3 の一覧、`docs/architecture/script.md`、§6.4 の他の計画書の行、B1 の計画の 1 行 (D2)。

### 6.2 file

| file | 何をするか |
|---|---|
| `vm/lifecycle.rs` | 16 の clear と巻き戻しを `unbind` から消す。`release_object_stores` (NEW)。taxonomy と comment |
| `vm/host/dom_exception.rs` | `released_row_error` (NEW) |
| `vm/host/wasm/` の `instance.rs`・`module.rs`・`memory.rs`・`table.rs`・`global.rs`・`exported_func.rs` | brand の後の行の検査 (D4)、量を足す所 (D11) |
| `vm/host/indexeddb/` の `database.rs`・`txn.rs`・`request.rs`・`object_store.rs`・`index.rs`・`cursor.rs` | 行の accessor と helper (D4) |
| `vm/host/indexeddb/` の `mod.rs`・`schedule.rs`・`conn_queue.rs`・`factory.rs`・`dispatch.rs` | `IdbUnfinished` (D12)、差し替えの未配送 (D13)、doc (§6.3) |
| `vm/gc/collect.rs`・`prune.rs`・`roots.rs`・`trace.rs`、`vm/wasm_payload.rs`、`vm/host/pending_tasks.rs` | 待ちの見直しの task (D9)、一覧の prune と root (D12)、Table / Global → Instance (D5) |
| `vm/host/cache/natives.rs`、`vm/host/crypto_key.rs`、`vm/host/subtle_crypto/marshal/key.rs`・`params.rs`、`vm/host/serialized_value/interfaces.rs` | D4、`alloc_crypto_key` の量 (D11) |
| `crates/script/elidex-wasm-runtime/src/` の `host/state.rs`・`runtime.rs`・`handle.rs`・`instance.rs`・`module.rs`、`crates/api/elidex-api-crypto/src/key.rs` | store の増加を数える limiter と `take_grown_bytes`、大きさの accessor (D11) |
| `vm/vm_api.rs` | `install_idb_backend` の comment (D13) |
| `vm/mod.rs`、`vm/object_kind.rs`、`vm/host/wasm/mod.rs`、`vm/host/cache/backend.rs`、`vm/host_data/mod.rs`、`vm/worker_thread.rs`、`vm/sw_thread.rs` | doc だけ (§6.3、D10) |
| `shell/pipeline/document_end.rs` | `unload` の順 (D8) |
| `crates/script/elidex-js/benches/idb_put_get.rs` | group を 1 つ (D12) |
| `crates/script/elidex-js/src/vm/tests/` の `tests_document_lifetime_brackets.rs`・`tests_document_lifetime_stores.rs`・`tests_document_lifetime_release.rs`・`tests_document_lifetime_charges.rs` (NEW) と `vm/tests/mod.rs` の 4 行 | 順に §7 の K、T と L3、R、L1 と L2 |
| `vm/inner.rs` | object 1 つ分の加算を飽和にする (断られた `memory.grow` が `usize` の上限に近い量を足し得る) |
| `crates/shell/elidex-shell/src/content/idb_document_end_tests.rs` (NEW) と `shell/content/mod.rs` の 1 行、shell の `Cargo.toml` (dev-dependency に `elidex-indexeddb`) | §7 の S |
| `crates/shell/elidex-shell/src/content_origin_notice_tests.rs` (NEW: 前提 PR が作る) | 期待値を変える (§7 S-notice) |
| `docs/architecture/script.md` | 「Unbind retires batch-scoped registrations」の段に、bracket をまたぐ 16 の表の寿命を 2〜3 行 |

見積もり: code と comment が約 600〜750 行、試験と bench が約 850〜1000 行。PR は 1 つ (PM 1718)。

**1000 行の規則** (CLAUDE.md「1000-line debt = touch-time split」): 触る file で 1000 行を超えるのは 2 つ。`vm/mod.rs` (2807 行) は field の doc だけを触る — comment だけの touch は seam の判断を要らない (C1 の先例、`docs/plans/2026-12-vm-unbind-held-object-state.md` §5b)。D12 は field を 1 つ置き換えるだけで、数は増えない (`IdbUnfinished` は `vm/gc/roots.rs` が読むので、`vm/gc/tests_root_coverage.rs` の `UNTRACED` には載せない)。`vm/object_kind.rs` (1725 行) は variant の平らな表で対象外 (同じ §5b)、触るのは `CryptoKey` の variant の doc の 1 文。新しい試験は新しい file に置く (`vm/tests/tests_wasm.rs` 997 行、`vm/tests/tests_indexeddb.rs` 958 行、`vm/tests/tests_indexeddb_scheduling.rs` 941 行には足さない)。分割の前提 PR は要らない。

### 6.3 今の main で古くなる comment (PR-0b が直す)

式: `git grep -n -i 'unbind\|bind cycle\|rebind\|cross-DOM' -- <file>` を file ごとに読み、16 の表に関する行を挙げた。

| file | 直す所 |
|---|---|
| `vm/lifecycle.rs` | `unbind` 冒頭の一覧の「PR-0b …」の項。IDB の塊 (「exception (a) … must be cleared on unbind」)、Cache の塊 (「must not observe the prior bind's store after a rebind」)、wasm の塊 (「`ScriptHostBinding` … sourced from the outgoing bind」「entity space is rebuilt on rebind」「一時的例外」)、`CryptoKey` の塊 (「does not leak into the next bind cycle」)。taxonomy の class 2 / class 3。CLAUDE.md が引く `git grep -n 'must be cleared on unbind' -- crates/script/elidex-js` は IDB の行が消えて events-modern-input の 1 行になる |
| `vm/mod.rs` | field の doc: `crypto_key_states` (「`Vm::unbind`: cleared」)、`crypto_key_js_cache`、wasm の 7 つ (「Cleared on `Vm::unbind`」、`wasm_module_storage` の「per-VM identity handle」、`wasm_backed_buffers` の「cross-DOM rebind invalidates」)、`wasm_runtime` の「unbind (per-VM identity-handle、一時的例外)」、`idb_request_states` (「exception (a)」「cleared on `Vm::unbind`」「PR-0b … removes this clear」)、`idb_database_states` (「Side-store as above」)、`idb_index_states`、`idb_cursor_states`、`cache_handle_states` (「cleared on `Vm::unbind` … must not outlive the bind」「`gc/collect.rs`」→ `gc/prune.rs`) |
| `vm/object_kind.rs` | `CryptoKey` の variant の doc (「`Vm::unbind` clears both」) |
| `vm/gc/prune.rs` | IDB の prune の comment (「mirrors the `Vm::unbind` rollback」→ 文書の解放の巻き戻し) |
| `vm/host/indexeddb/mod.rs` | `backend_txn` の doc (「`Vm::unbind` must explicitly abort」→ GC の prune と文書の解放と backend の差し替えが巻き戻す) |
| `vm/host/indexeddb/schedule.rs` | `idb_roll_back_and_delete` (「The caller drops the requests next (unbind)」)、`idb_run_waiting_deletions` (「neither the end of a bracket nor a backend swap」「after an unbind the request is gone」) |
| `vm/host/indexeddb/conn_queue.rs` | `conn_queue_entry_for` (「It does not after an unbind or a backend swap」) |
| `vm/host/indexeddb/factory.rs`・`dispatch.rs` | `enqueue_versionchange` (「before an unbind」)、`dispatch_idb_delete_step`・`dispatch_idb_upgrade`・`dispatch_idb_version_change`・`dispatch_idb_blocked` の「(unbind, backend swap)」 |
| `vm/vm_api.rs` | `install_idb_backend` (「the IDB portion of `unbind`」「Normal bind installs onto empty state … defensive no-op」「As in `unbind`」) |
| `vm/host/crypto_key.rs` | module の doc と `CryptoKeyJsCache` の doc (「the sweep tail / `Vm::unbind` prune」)、`require_crypto_key_this` の doc (「retained across `Vm::unbind`, which clears the side-store」) |
| `vm/host/subtle_crypto/marshal/key.rs` | `require_crypto_key_arg` の doc (「retained across `Vm::unbind`」)、usages の doc (「traced + unbind-cleared」)。`subtle_crypto/mod.rs` の singleton の記述は今も正しいので触らない |
| `vm/host/wasm/mod.rs`・`vm/wasm_payload.rs` | 「unbind scrub」、「## Cross-DOM unbind」の節 (「flushed in `Vm::unbind`」「lifetime is bounded to the bind cycle」) |
| `vm/host/cache/backend.rs`・`vm/host_data/mod.rs` | 「per-VM and lost on `Vm::unbind`」(`CacheBackend::in_memory` と `cache_backend` の doc) → VM と一緒に落ちる |
| `vm/tests/tests_crypto/crypto_key.rs` | 行を手で消す試験の comment (「retained across `Vm::unbind`」) と期待値 (D4) |

structured clone の file (`vm/host/structured_clone_binding.rs`・`vm/host/structured_serialize.rs`・`vm/host/serialized_value/`) で同じ式が当たるのは 1 行: `serialized_value/interfaces.rs` の `CRYPTO_KEY` の「A wrapper can outlive its key, which `Vm::unbind` clears」(対照: `vm/host/crypto_key.rs` は 3 行)。comment を文書の解放に直し、その枝の DataCloneError を D4 の helper に替える。

### 6.4 他の計画書で PR-0b が直す行 (この改訂では編集しない)

- `docs/plans/2026-12-vm-unbind-c2-kept-rows.md` §1.4 の「What `unbind` still lets go after the check」の文: 列挙の末尾の「, and the IndexedDB rows」を消し、「the cached `Storage` and `crypto` objects, and a `MutationObserver` that is alive only by …」の形にする。
- `docs/plans/2026-12-vm-unbind-held-object-state.md`: §3a の「the 17 `ObjectId` stores」→ 16、§4 の u7 の「7 state maps」→ 6 (key range は class 4)。u7・u8・u14・u15 の「out → PR-0b」に着地した PR を書く。
- `docs/plans/2026-06-agent-scoped-ecsdom-world.md` §8: D2 の 1 行。
- `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md` (次の改訂で): PR-0 の行を PR-0a / PR-0b に分けてこの file へ link、範囲に IDB の 6 つと `cache_handle_states`、「adapter が bind ごとの `ScriptHostBinding` を持つ」を「binding は呼び出しごと」に、「未着地の前提は無い」を前提 PR (§5) に、frame の thread が明示の teardown を呼ばないという PR-2 への注は解消済み (D3 の P6)。

---

## §7. Test

harness: VM の試験は **実物の bracket を 2 回以上通す** — K・T・L は `tests_indexeddb_common` の `Page::with_bound`、R は `ElidexJsEngine` と `crate::tests_engine_common::with_bound_ctx` を、同じ session / dom / document で複数回呼ぶ (`Vm::new()` だけの試験は unbind が no-op で、形が実物と違う)。shell の試験は `ContentState` に `pump_turn` と `handle_navigate` を通す。各試験が直す前の code でどう違うかは、この計画には書かない。

### K. bracket をまたいで使える (VM)

| # | 1 つ目の bracket | 後の bracket で確かめること |
|---|---|---|
| K1 | HMAC の鍵を作り global に置く。`a = k.algorithm` も置く | `k.type`・`k.extractable`・`k.algorithm.name`・`k.usages.length`、`sign` が 32 byte で resolve、`k.algorithm === a`、`structuredClone(k).type` (§10 U1) |
| K2 | 同上、`setTimeout` の callback で `k.type` を読む | timer の bracket で発火して値が読める (入口が違っても同じ) |
| K3 | `Instance` を作る (exports に触れない)。別に `f = i.exports.main`、`e = i.exports` | `i.exports.main() === 42`、`f() === 42`、`i.exports === e` |
| K4 | `Memory`、`b = m.buffer` に 1 byte 書く | `m.buffer.byteLength`、`b` の長さと中身、`m.buffer === b` |
| K5 | `Table`、`Global` (mutable)、`Module` | `t.length`、`g.value` の読み書き、`Module.exports(mod)`、`new Instance(mod)`。`t.set(0, {})` と、funcref の Global・引数に別種の object を渡すと TypeError |
| K6 | memory を export する module。`v = new Uint8Array(i.exports.mem.buffer)` | `i.exports.write(9)` の後 `v[0] === 9` (後の bracket の binding で同じ store に書く) |
| K7 | `open('d', 1)` で store と index を作り、`db`・request・取引・store・index・cursor を global に置く | `db.name`・`db.version`、新しい取引で `put` → その次の bracket で `get`、各 wrapper の属性 (`req.result`・`tx.mode`・`store.name`・`index.name`・`cursor.key`) |
| K8 | `caches.open('v1')` の結果を global に置く | `c.keys()` が resolve する |

### T. IDB の取引と connection (VM。bracket の途中で task を止める形は connection queue の試験の `run_next_task` の seam)

- **T1**: 開いた `backend_txn` を持つ取引は bracket の終わりで巻き戻されず (行と handle が残る)、`release_document_state` で巻き戻される (同じ backend で新しい取引が始められる)。対照: backend の commit が済んで `complete` の task を待つ取引の書き込みは、解放の後も残る。
- **T2**: microtask だけの bracket (animation の checkpoint の形) で始まった取引が、後の bracket で task が流れて commit し、その次の bracket の `get` が書いた値を返す。
- **T3**: T2 の取引が終わる前に後の bracket で作った 2 つ目の取引は例外にならず、1 つ目の `complete` の後に始まって、その書き込みを見る。
- **T4**: 1 つ目の bracket で `blocked` になった open が、後の bracket の `close()` の後に `upgradeneeded` → `success` へ進む。
- **T4b (D12)**: 同じ名前の 2 つ目の open が並んでいる時、upgrade の commit と、その open request の `success` の間に checkpoint をはさんでも、2 つ目は進まない。`success` の後に進む。
- **T5 (受け入れ条件)**: 前の bracket が開いて閉じていない connection は、後の bracket の `open(name, 2)` で `versionchange` (1 → 2) を受け取る。(a) handler がその場で `close()` すると `blocked` は出ず `upgradeneeded` に進む (§5.1 step 10.4 は閉じていない時だけ)。(b) handler が閉じなければ `blocked` が出て、後の bracket の `close()` で進む。
- **T7 (D9)**: 参照も listener も無い connection が version を保っていて open が `blocked` の時、`Vm::unbind` の GC がその connection を落とすと、入力も timer も無しで `upgradeneeded` → `success` に進む。対照: 待ちが無い時は GC が task を積まない。GC の前、connection が参照されている間は進まない。
- **T8 (D12)**: 終わった取引を持たせたまま、2 つの一覧が空に戻る。GC で刈られた id を新しい取引が再利用しても一覧に 2 度入らない。 connection の一覧も同じ: 閉じた connection を script が持っていても、待っている open が見るのは開いているものだけ。一覧にあるだけの connection は回収され、id の再利用で 2 度入らない。
- **T6**: 待っている `deleteDatabase` は bracket の終わりでは実行されず、後の bracket の task で event つきで終わる。文書の終わりまで待っていた削除は解放で実行され、通知していなければ `versionchange` の要求が 1 つ積まれる。

### R. 解放 (VM)

- **R1**: 16 の表すべてに行を作り (逆引きと cached の 2 つも埋める)、bracket を 1 回はさんで空でないことを確かめ、`HostDriver::teardown_document` の後に 16 を **1 つずつ** 空と assert する。
- **R2**: R1 の後に同じ engine を bind し直し (harness だけの経路)、行を読む member が kind ごとに **InvalidStateError** (`e.name`) になる: `k.type`・`sign(k)`・`structuredClone(k)`・`i.exports`・`m.buffer`・`t.length`・`g.value`・`f()`・`Module.exports(mod)`・`new Instance(mod)`・`WebAssembly.instantiate(mod)` (reject)・`t.set(0, f)`・`db.name`・`db.transaction('s')`・`req.result`・`tx.mode`・`store.name`・`index.name`・`cursor.key`・`c.keys()`。対照: 別の種類の object を receiver にした同じ member と、`t.set(0, {})` は TypeError。行を使わない member (`db.close()`、`db.addEventListener`) は例外にならない。保持した `b` は detach 済み。
- **R3**: unbound の engine で `engine.vm().teardown_document()` (engine の `Drop` と同じ呼び出し) → 16 が空、開いた取引は巻き戻される。
- **R4**: backend の差し替えの後、保持した `db`・取引・store・index・cursor の行を読む member は InvalidStateError、待っていた request と、`upgradeneeded` の後で結果がまだ届いていない open request は `AbortError`、差し替えの前に積まれた `complete` / `abort` は発火しない (既存の `backend_swap_aborts_pending_requests_in_place` は緑のまま)。

### L. GC (VM)

- **L1**: 鍵・instance・database・Cache を作って global に置き、後の bracket で global を消し、GC の後に行が無い。続けて作った新しい鍵の `type` は新しい鍵のもの (`ObjectId` の再利用で古い行に当たらない)。
- **L3 (D5)**: 同じ instance が `f` と、`f` を入れた Table と Global を export する。Table だけ (Global だけ) を global に残して GC → `t.get(0)()` (`g.value()`) が動き、`t.get(0)` は GC の前と同じ object。
- **L2 (D11)**: timer の turn ごとに `new WebAssembly.Memory({initial: 16})` を作って捨てる。turn を重ねても `wasm_memory_storage` の行数は `gc_threshold` を 1 つの Memory の大きさで割った数を超えない。同じ形を、export していない memory を持つ `Instance` と、wasm の中の `memory.grow` で増やす `Instance` と、`memory.grow` の後に trap する export 関数 (例外を受けた後も量に足されている) と、長い raw の HMAC の鍵の import で 1 本ずつ。足す所ごとに 1 本置く: constructor (Memory・Table・Module・Instance)、`compile`、`instantiate(bytes)`、2 つの `grow`、export 関数。同じ memory を 2 つの名前で export しても 1 回だけ数えることを対照にする。加えて `elidex-wasm-runtime` の unit: 作成・table・start 関数の中の増加・`grow` が `take_grown_bytes` に 1 回ずつ現れ、2 度目は 0。

### S. shell (文書を替える試験)

- **S-rollback (受け入れ条件)**: shell の試験では作れない (`eval_script`・turn・`unload` の event は task を流し切るので、終わっていない取引を navigation まで残せない)。R3 が確かめる: 終わっていない取引の書き込みは解放で巻き戻され、同じ backend を入れた次の文書の VM からは見えない。
- **S-next-open (受け入れ条件)**: A が connection を開いたまま navigation → 次の文書の `open(name, 2)` は `blocked` を経ずに進む。
- **S-same-script** (対照): 1 つの script の中で開いた connection は、同じ script の `open(name, 2)` を待たせる (`versionchange` → `blocked`)。
- **S-earlier-script (受け入れ条件)**: navigation なしで、前の script が開いた connection が後の script の `open(name, 2)` を待たせる。
- **S-doc-end-notice (D8)**: 文書の終わりまで待っていた削除の `versionchange` の要求が、navigation の後に `ContentToBrowser::IdbVersionChangeRequest` として送られる。
- **S-worker** (D10 の事実の pin。既存の `shell/content/worker_end_tests.rs` が確かめる): connection を持つ worker が、取引が終わっている時も request を待たせている時も、`terminate()` と page の navigation のどちらでも終わる。
- **S-notice (§5)**: `content_origin_notice_tests.rs` の versionchange の期待値を `None` から `Some("1:2")` に変える (同じ origin の文書と、同じ origin の次の page。別の origin の page は `None` のまま)。
- **S-frame-queue (U7)**: frame の `unload` の handler が頼んだ削除は実行され、`versionchange` の要求は親の `ContentToBrowser` に現れない (今の範囲の pin)。
- **S-pin (D3-2)**: content の navigation の後、前の文書が `globalThis` に置いた印と鍵の global が新しい文書から見えない。pipeline を 2 つ作り、一方の印が他方から見えない。app の navigation と frame の経路の pin は §10 U2。
- **S-e2e**: `build_pipeline_interactive` の pipeline で `eval_script` を 2 回 (鍵・wasm・database を 1 本ずつ) と、timer をまたぐ 1 本。

**mutation** (最終の head で 1 回、並列 2 本まで): `Vm::unbind` に 16 の clear のどれか 1 つを戻す → K か R1 が落ちる。`unbind` に巻き戻しを戻す → T1〜T3。`release_object_stores` から 1 つ消す → R1。巻き戻しを消す → T1・R3。行の検査を 1 つ消す → R2。`unload` の 2 度目の take を消す → S-doc-end-notice。量を足す所を 1 つ消す → L2。待ちの見直しの task を消す → T7。Table の trace を消す → L3。`connections_to` を全行の走査に戻す・connection の一覧を root にする → T8。`close()` だけで一覧から抜く → Y3。

**守り方** (Supported-surface testing): VM の unit / integration と shell の integration。WPT の subset は足さない (`elidex-wpt` が IndexedDB と Cache の subset を宣言しているかは §10 U6)。

---

## §8. 着地時の台帳の反映 (pmo への文言。`<PR>` と `<sha>` は着地の時に埋める)

- (前提 PR) `#11-tab-notice-without-document-identity` → **注を 1 行**: 「origin 宛ての 2 つの通知 (`StorageEvent`、`IdbVersionChange`) は `DocumentTarget::Origin` (NEW: 前提 PR) を持ち、受ける文書が照合する (<PR>)。残るのは service worker の答えと `IdbUpgradeReady`。」
- `#11-wasm-objects-lose-storage-across-bind-brackets` → **閉じる**: 「wasm・`CryptoKey`・IDB・Cache の 16 の表を `Vm::unbind` から `Vm::release_document_state` へ移した。bracket をまたいで使え、解放の後に行を読む member は InvalidStateError。<PR> (<sha>)」
- `#11-idb-transaction-turn-spanning` → **閉じる**: 「bracket の終わりの巻き戻しを消し、取引は後の bracket で commit する (§7 T1〜T6)。<PR>」
- umbrella F2 (`CryptoKey` の状態が bracket をまたいで失われる) → **済**: 「<PR> (<sha>)」。IDB と Cache の同じ欠陥 (PM 1714) は上の行に含む。
- `#11-idb-origin-backend-not-installed` → **条件を足す**: D10 の「」の文と、「文書の終わりの巻き戻しと待っている削除は `release_document_state` が必ず行う (<PR>)。共有の backend を入れる PR は、文書の終わりを R3・S-next-open の形で確かめ、`commit()` を呼んだ取引を文書の終わりに書き終える (IndexedDB §2.7.1 lifetime 5、§5.4 step 2.1)。」
- `#11-listener-capturing-its-target-is-kept` → **Owner を CI/tools に、期限を 2027-01-31 に** (PM 4189): 「PR-0b の直後の独立の PR。IDB の閉じた connection と終わった取引の行も、自分を捕まえた listener が残す。」
- `#11-wasm-user-import-host-fn-builder` → **1 行足す**: 「import した JS の関数は store の寿命 (文書) の間 GC の root。binding に依る値を store に入れない — binding は呼び出しごとに張る (PR-0b の D5)。1 つの memory・table・global・関数に 2 つの export 名がある時、JS の object は 1 つ (WASM JS API 2 の cache は agent の store の address ごと)。」
- `#11-idb-connection-queue` → **注を 1 行**: 「bracket をまたぐ IDB の状態の生存は PR-0b が受けた (<PR>)。」
- `#11-storage-broadcast-per-document-recipient` (Owner L3) → **1 行足す** (PM 4188): 「frame の文書が他者宛てに積んだ IDB の `versionchange` の要求と service worker の client の要求も、読む相手が無い。同じ受け手が決める。」
- brand check の計画 (L3) → **伝える**: 「16 の表の kind は PR-0b から解放の後 InvalidStateError で、helper は `released_row_error`。interim の一覧にこれらの行は要らない。」
- `#11-cache-handle-identity-after-delete` (VM P4) → 変えない (下の Known limit)。
- `#11-cross-batch-wrapper-identity`、`#11-session-storage-cleared-per-turn`、`#11-idb-cross-tab-versionchange-vm` → 変えない。

**Known limit** (PR-0b が直さず、受け手が居るもの):

- listener が自分の target を捕まえると、閉じた connection・終わった取引とその行は GC で落ちない → `#11-listener-capturing-its-target-is-kept`。
- `Cache` の handle は名前で cache を引くので、`delete` の後に同じ名前で開き直すと新しい方の中身を読む → `#11-cache-handle-identity-after-delete`。
- wasm の中の `memory.grow` は、公開した `buffer` を detach しない → `#11-wasm-memory-grow-instruction-refresh`。

---

## §9. 棄却した案

- **bracket ごとの clear を残し、panic だけ直す。** 仕様に対する欠陥 (turn をまたいで使えない) が残る (D1)。
- **`Vm::bind` で別の文書を検出して clear する。** World の同一性は `WorldBinding` が持ち、別の World への bind は拒む (clear はしない)。
- **`unbind(teardown: bool)` の flag。** 決定を呼び出し元に移すだけ。
- **`CryptoKey` を entity + component にする。** D2 の 4 つの理由。
- **文書の終わりに clear せず、GC と VM の drop に任せる。** 古い VM が drop されるまで素材を持ち続け、開いた取引を巻き戻す時点が無くなる。
- **`ScriptHostBinding` を保存して bind のたびに張り直す。** 借用の型は保存できず、呼び出しごとの今の形で足りる (N3)。
- **表の種類ごとに PR を切る。** 同じ規則に 2 つの読みが残る (PM 1718)。**IDB の一部だけを移す。** 6 つは互いを指す (J5)。
- **entity を参照する表も PR-0b で動かす。** 同一性と dispatcher の寿命という別の軸で、C3 / C4 が持つ (D1 の表)。
- **backend の取引だけ bracket の終わりに巻き戻し続ける。** 仕様上生きている取引の書き込みを黙って捨てる (§2.7.1)。
- **解放の後を TypeError にする / brand の検査が行を見る** (draft 3 の D4)。brand の失敗 (implements しない) と解放 (表現が無い) を混ぜ、brand は slot だけという読みと両立しない (PM 3724)。**kind ごとに別の error を返す。** 同じ状態に 2 つの答え。
- **解放の後の `.expect` / 黙った既定値を残す** (production では届かないから)。同じ `Vm` の解放 → rebind は試験が届き、守る対象。
- **`unload` の take を全部 `destroy` の後に移す。** 解放が `sw_client_outgoing` を消すので、`unload` の handler が積んだ service worker の要求を失う。それを避けるには service worker の client の寿命を変える必要があり、別の軸が入る (D8)。
- **`destroy` が要求を返す形にする。** 読む相手が居るのは `unload` だけで、`destroy` の呼び手 (`git grep -n 'pipeline\.destroy()\|self\.destroy()' -- crates/shell/elidex-shell/src` = 9 行、試験と `unload` 自身を含む) に捨てる行を足すだけになる (D8)。
- **文書の終わりの削除は通知しない。** §5.3 step 6 に反し、今の main が送っている通知を失う (D8)。
- **worker の終わりにも PR-0b で解放を通す。** 仕様の向きは同じだが、今は共有の backend が worker に入らないので、足した呼び出しを消しても落ちる試験が production の形で書けない。入れる PR が呼び出しと試験を一緒に足す (D10、PM 3763)。
- **量を足さず、bracket の終わりに毎回 collect する。** 量を見ない collect は turn ごとの cost になり、長い bracket の中には効かない (D11)。
- **wasm の量を足さず受け手の slot に渡す。** bracket ごとに返っていた linear memory が GC まで残り、main より悪くなる。上限を同じ PR で置く (D11、C2 の先例)。
- **N2 を field の可視性か grep の事実で保つ。** 前者は閉じず、後者は review の慣行に頼る (D3-2)。

---

## §10. 確かめた事実と、まだ確かめていない事実

**自分で読んだもの** (79c1c18a9): `vm/lifecycle.rs` の全文、`vm/host/indexeddb/` の `mod.rs`・`schedule.rs`・`conn_queue.rs`・`factory.rs` の全文と `database.rs`・`txn.rs`・`dispatch.rs` の該当の関数、`vm/gc/prune.rs`・`roots.rs`・`keepalive.rs` の IDB / wasm / 鍵の所、`vm/wasm_payload.rs`、`vm/host/wasm/mod.rs`、`vm/host/cache/natives.rs` と `mod.rs` の該当の関数、`vm/host/crypto_key.rs` と `marshal/key.rs` の brand の検査、`vm/host/array_buffer.rs` の `array_buffer_detach`、`vm/vm_api.rs` の `install_idb_backend`、`vm/worker_thread.rs` の `run_worker_with_source`、engine の `teardown_document` と `Drop`、`shell/pipeline/document_end.rs` の全文と `unload` / `destroy` の呼び手、`shell/content/event_loop.rs` の `send_queued_for_others`、`WasmRuntime::new_memory`、C2 の計画 §1.4・§5、unbind の umbrella §2・§3a・§4・§5b。式と件数は本文に書いた。前提 PR の形は書き終えた差分を読んだ。

**実装の前に答えを出したもの** (同じ main で読んだ):

- **IDB の 6 種の wrapper で、行の挿入の前に script は走らない** (J1×J2)。作るのは 7 つの関数で、`create_request`・`create_transaction`・`create_upgrade_transaction`・`create_database_wrapper`・`alloc_index_handle`・`get_or_create_store_handle` は `alloc_object` の直後に行を入れる。`create_cursor` だけは間に `create_request` を呼ぶが、それも割り当てと挿入だけで、`async_execute` は行が入った後。行を入れる所はこの 7 つで全部 (`git grep -n 'idb_[a-z_]*_states.insert' -- vm/host/indexeddb` の 9 行から key range と record を除く)。
- **export していない memory と table の大きさは数えられる**: store の `ResourceLimiter` で (D11)。`WasmInstance` から export を数える形では、export していない分と wasm の中の増加が漏れる。
- **worker と service worker の thread の出口は 2 つずつ** (D10)。

**まだ確かめていないもの** (実装の前に scout に回す問い、または試験が答えるもの):

- **U7. frame の文書が他者宛てに積んだ物が親の側に届かないこと。** 受け手は `#11-storage-broadcast-per-document-recipient` (PM 4188)。PR-0b は、frame の `unload` の削除が親の `ContentToBrowser` に現れないことを S に 1 本 pin する。
- **U1. `structuredClone` が engine の試験の VM で使えるか** (K1・R2)。使えなければ worker への `postMessage` の clone に置き換える。
- **U2. app の navigation と frame の経路を network なしで通す既存の harness** (S-pin)。書けない経路があれば、その pin が欠けることを PM に返す。
- **U3. wasm の呼び出しが DOM の host 関数に届く module を試験で作れるか** (N3 を DOM の読み書きで直接見る追加)。作れなければ K6 で守る。
- **U4. 既存の試験のうち、`unbind` の後に 16 が空であること、または行の無い member の TypeError を期待するもの。** step 1 の後に `cargo test -p elidex-js --all-features` で確かめ、落ちた試験を「古い寿命 / 古い型の assert」か「回帰」かに 1 件ずつ分ける。
- **U6. `elidex-wpt` が IndexedDB と Cache の subset を宣言しているか。** 宣言していれば、PR-0b の前後で変わらないことを確かめる。
- **U9. 参照も listener も無い開いた connection が、GC まで後の upgrade を待たせること** (D9)。仕様どおりだが、閉じる時点は GC に依る。`blocked` を出す時に collect を試みるかは PR-0b では足さず、要るなら受け手を PM に問う。
- **U11. bench の harness (`bind_vm`) で bracket を 2 つ以上に分けられるか** (D12)。分けられなければ `with_bound_ctx` と同じ形を bench に足す。
