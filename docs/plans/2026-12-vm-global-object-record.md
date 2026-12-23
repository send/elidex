# GDI-1a — global object を global の値の唯一の置き場にする

**状態**: 実装前 (2026-12-24)。基準は origin/main `0cea50198`。担当は VM P4。
**親**: umbrella `docs/plans/2026-12-vm-script-global-declaration-instantiation.md` の D-1 と D-8。
後続の順は、読みの cache (§9)、1b-W (Window の名前)、GDI-2 (`var` と関数宣言)、GDI-3 (`let` / `const` / `class`)、1b-R (左辺を先に解決する)。
**前提**: `VmInner` が番号で持つ object を全部 GC の root にする小さい PR (branch `vm-gc-roots-host-objects`) が先に着地していること。
この memo だけで 1a を実装できる。後続の計画は `docs/plans/2026-12-vm-script-gdi-children.md` にある。

## §0. 今の欠陥と、この PR の結果

組み込みと host の値の大半は `VmInner::globals: HashMap<StringId, JsValue>` にあり、global object の property ではない。
このため次が誤る (2026-12-24 に手元の binary で実行して確かめた)。

- `'fetch' in window`、`hasOwnProperty('Array')` が false。`Object.getOwnPropertyDescriptor` が undefined を返す。
- `undefined = 1`、`NaN = 1` が成功し、値が変わる。`delete globalThis.Array` の後も `Array` が読める。
- `Object.keys(globalThis)` に `setTimeout` が出ない。

engine 版の Window では 161 個の名前が map だけにある (source 中の文字列 1,745 個を候補に、識別子として読めて `in` が false の名前を数えた、verified 2026-12-24)。自分の property は `crypto` と `customElements` の 2 つだけである。

**結果**: map を消す。global object の property が唯一の置き場になり、attribute は仕様どおりになる。
**含めない物**: Window の属性の accessor 化 (1b-W と `#11-webidl-global-interface-members-own`)、読みの cache (1a の直後の別 PR)。
**1a の限界**: top-level の `var` と関数宣言は、仕様では global object の property になるが、GDI-2 までは今と同じく frame の local のままである。

## §1. 決定

| # | 決定 | 根拠の段と理由 | 採らない案 |
|---|---|---|---|
| E-1 | 値は global object の property だけに置く。map、写しの書き込み、map への fallback、map の GC root を消す | 仕様: SetDefaultGlobalBindings が global object に property を定義する。原則: 一つの問題に一つの方法 | map を読みの cache として残す (8 か所の写しを永久に保つことになる) |
| E-2 | 置き場は既存の `PropertyDictionary` (`vm/value/dictionary.rs`)。global object は最初から `PropertyStorage::dictionary()` で作る | 原則: 既存の抽象で足りる。新しい型は作らない | shape で始める (名前ごとに layout の表を複製し、起動が名前の数の 2 乗になる。登録中は遷移の上限も無い) |
| E-3 | `PropertyDictionary::positions` を `hashbrown::HashMap` に替える | 測定が条件 (§5)。hashbrown は既に直接の依存で、`vm/array_store.rs` が同じ使い方をしている。key は intern 済みの番号で、page の文字列そのものではない | global 専用の索引を足す (2 つ目の表になる) |
| E-4 | 読み・書き・`typeof` は `vm/global_env.rs` (NEW) の 3 関数にする。命令の腕は 1 回の呼び出しだけにする | 原則: Global Environment Record の操作を 1 か所に置き、GDI-3 が宣言の記録を同じ関数へ足す | `vm/dispatch.rs` の中で書き換える |
| E-5 | global object 自身の property は `define_global_property` (NEW) 1 つで定義する。引数は名前、`PropertyValue` (data でも accessor でもよい)、attribute で、attribute は必ず渡す | 仕様: attribute は種類ごとに決まる (§4)。既定値を持たせると誤りが黙って通る | 種類ごとの関数、既定値付きの関数 |
| E-6 | 1a では inline cache も値の cache も作らない。読みの cache は直後の別 PR | §5 の見積もりでは不要。限界を超えたら止めて報告する | — |
| E-7 | scope の interface の member (操作 7 つと共有の属性) は `define_scope_member` (NEW、引数は同じ) で定義する。置き場は `scope_member_holder` (NEW) 1 つが答える: Window は global object、worker と service worker は scope の prototype (§1.2) | 仕様: Web IDL §3.8 の 12 は、[Global] の付いた interface 自身の member だけを global object に置く。`WorkerGlobalScope` には [Global] が無い | 全部を global object に置く (GDI-2 の `var fetch` が worker で誤る) |

**直後の cache の PR が頼ってよい物**: `PropertyDictionary` の entry の**位置**と、配置の**版の番号**だけである。値は決して覚えず、当たった時も毎回 `entries[位置]` から読む。
版を上げるのは `insert`、`remove` (消した後の詰め直しは entry を動かす)、`reconfigure_property` の 3 つで、`get_mut` を通る値だけの書き込みは上げない。
storage を丸ごと替える所は配列だけにあり (`vm/natives_object/integrity.rs`、`vm/array_length.rs`)、global object では起きない。prototype の上の名前は、global object の版 (自分に無いことの証拠) に加えて、prototype の番号とその shape (dictionary なら版) も照合する。
1a はこの性質を保つ: `get_mut` で attribute や種類を変える呼び手を、`reconfigure_property` のほかに作らない。

### §1.1 消す物と替える物

map に触れる行は 118 行、74 file である (`git grep -n -P '\.globals\b' -- crates/script/elidex-js/src`、verified 2026-12-24)。

| 種類 | 場所 | 1a での扱い |
|---|---|---|
| 識別子の読み (3) | `vm/dispatch.rs` の `Op::GetGlobal`、`Op::SetGlobal`、`Op::TypeOfGlobal` | `vm/global_env.rs` の関数を呼ぶ |
| member の読みの fallback (1) | `vm/ops_property.rs` の `get_property_val` | 消す |
| 写しの書き込み (8) | `ic_set_prop` (`vm/dispatch_ic.rs`)、`op_define_property` と `op_spread_object` (`vm/dispatch_objects.rs`)、`try_delete_property` と `set_property_val` (`vm/ops_property.rs`)、`write_own_property` の 2 行と `create_data_property` (`vm/shape_ops.rs`) | 消す。`SetOutcome` も写しのためだけにあるので消し、`ordinary_set` は `Result<(), VmError>` を返す |
| GC (2) | `vm/gc/roots.rs` の `GcRoots::globals` とその loop、`vm/gc/collect.rs` の literal | 消す。`global_object` は既に root である |
| Rust API (2) | `vm/vm_api.rs` の `Vm::set_global_checked`、`Vm::get_global` | §3.2 |
| bind 時の書き込み (1) | `vm/host/globals.rs` の `install_document_global` | §3.3 |
| 登録の insert (79) | `vm/globals.rs`、`vm/globals_install.rs`、`vm/globals_async.rs`、`vm/globals_errors.rs`、`vm/globals_fundamentals.rs`、`vm/globals_primitives.rs`、`vm/host/` | §4 の表に従い `define_global_property` か `define_scope_member` を呼ぶ |
| 登録直後の読み返し (6) と comment (1) | `vm/host/` の `array_buffer.rs`、`event_source.rs`、`events_misc.rs`、`file_reader.rs`、`indexeddb/register.rs`、`websocket.rs` | `install_ctor` と `register_descendant` が作った constructor の `ObjectId` を返し、それを使う |
| map に触れる試験 (15) | `vm/gc/tests.rs` 4、`vm/tests/` の `tests_abort.rs` 2、`tests_abort_signal_option.rs` 1、`tests_crypto/crypto_key.rs` 5、`tests_symbol_iter/instanceof.rs` 1、`tests_wasm.rs` 2 | helper と property の削除に替える。`instanceof.rs` は global object だけを数える |
| map を名前や comment で説明する試験 | `tests_core_eval.rs` の `eval_global_object_property_lookup_falls_back_to_globals` と `eval_global_object_set_property_syncs_to_globals`、`tests_promise.rs` の冒頭 | 名前と comment を直す。期待値はそのまま |
| `Function` の PR (branch `vm-function-global`) の試験 | `tests_function_global.rs` の `global_binding_is_writable_and_not_enumerable` と `losing_the_global_keeps_the_constructor` | 仕様どおりの形に直す: 自分の property の attribute が W、¬E、C であること、`delete globalThis.Function` が本当に消すこと |

field の宣言 (`vm/mod.rs`) と初期化 (`vm/init.rs`) も消す。map を説明する comment は `git grep -n -i 'globals' -- crates/script/elidex-js/src` で探し、全部書き直す
(`vm/globals.rs` の「mirrored」、`define_own_property_or_throw` の doc、`vm/host/worker_scope.rs`、`vm/host/events.rs` の `install_ctor` など)。`vm/dispatch.rs` の「§8.1.1.2.5」は移さない (今の番号は §9.1.1.2.5)。
`tests_webapi_gate.rs` の `EventTarget`、`Node` などが無いことの試験は、`in` が property を見るので強くなる。変更は要らない。

### §1.2 worker の scope の member

今は、`queueMicrotask`、timer の 4 つ、`crypto` の登録が、scope の prototype を作る所 (`register_globals` の後半の `match`) より前にある。
登録の順は変えず、**prototype の object だけを先に作る**。

- `register_globals` は global object を作った直後に `alloc_scope_prototype` (NEW、`vm/host/worker_scope.rs`) を呼ぶ。空の object を作り、番号を
  `worker_scope_prototype` (dedicated) か `service_worker_scope_prototype` (service) に入れる。Window では何もしない。
- `register_worker_global_scope_prototype` と `register_service_worker_global_scope_prototype` は、新しく作る代わりにその object を使い、[[Prototype]] と今の member を足す。
  global object につなぐ行は今の所に残る。
- `scope_member_holder` は種類を見て 3 つのどれかを返す (`engine` の無い build では global object)。登録の間は GC が動かないので、つながる前に回収されない (§5)。
- `register_scope_function` (NEW) は `register_global_function` と同じ形で `define_scope_member` へ行き、操作 7 つが使う (どちらも attribute を引数で受ける)。両方の worker で重なる `self` と `isSecureContext` の登録は 1 つの関数にまとめる。

prototype は今と同じく shape で持つ。どちらの worker も、仕様の 2 段の prototype (`WorkerGlobalScope.prototype` と、その下の interface の prototype) を 1 つの object で表している。1a はこれを変えない。

## §2. 不変条件と、その組

- **I-1 置き場は 1 つ**: global の値は global object の property だけにある。
- **I-2 attribute**: どの名前も §4 の attribute で定義される。
- **I-3 識別子の意味**: 読みは HasProperty と Get、書きは HasProperty と Set (失敗は例外)、`typeof` は無い名前で `"undefined"`。prototype も見る。
- **I-4 速さ**: 自分の data property の読みは、hash の探索 1 回で終わる。
- **I-5 GC**: global object から辿れる物は生き、property を消せば回収できる。
- **I-6 bind**: 同じ文書の unbind と bind は、`document` 以外の global property に触れない。
- **I-7 どの global でも同じ道**: Window (`Vm::new`)、worker (`Vm::new_worker`)、service worker (`Vm::new_service_worker`)、iframe の文書 (`crates/shell/elidex-shell/src/pipeline.rs` が文書ごとに Window の VM を作る) は、どれも `register_globals` を通る (読んで確認)。
  attribute はどの global でも同じで、scope の member の置き場だけが違う (E-7)。

| 組 | 交わる所 | 行 |
|---|---|---|
| I-1 × I-2 | map に無かった attribute が、書き込みと削除の成否を決める | G1、G5、G6 |
| I-1 × I-3 | 識別子と member が同じ property を読む。写しがずれる余地が無い | G7、G8、G9 |
| I-1 × I-4、I-4 × I-7 | 読みは object を経由する。worker の scope の member は探索が 1 回増える | §5 |
| I-1 × I-5 | root が 2 つから 1 つになる。Rust が番号で持つ object は、global の名前に頼らず生きる | G14、G15、G19 |
| I-1 × I-6、I-2 × I-6 | `document` を property に書く。page が定義し直した `document` に当たり、その attribute は変えない | G12、G13 |
| I-1 × I-7 | iframe は別の VM を持つので、別の global object を持つ | G11 |
| I-2 × I-3 | 書けない property への代入は TypeError になる。setter は 1 回だけ呼ばれる | G5、G20 |
| I-2 × I-7 | 同じ名前は同じ attribute になる。worker では scope の member が prototype にある | G4、G10a、G10b |
| I-3 × I-7 | worker の `fetch = f` は global object に新しい property を作り、消すと元の関数が見える | G10c |
| I-3 × I-4、I-4 × I-5 | accessor と prototype の名前は速い道を外れる。読みは allocation をせず、getter を呼ぶ道だけが回収を起こす | G8、G9 |
| I-3 × I-6 | page が入れ替えた値は、bind の後もそのまま読める | G12 |
| I-2 × I-4、I-2 × I-5、I-3 × I-5、I-4 × I-6、I-5 × I-6、I-5 × I-7、I-6 × I-7 | 交わらない。attribute は速い道の後で読まない。GC と bind は値の種類や global の種類で分かれない (worker の bind は何も書かない) | — |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §9.3.3 SetDefaultGlobalBindings ( realmRecord ) | 2.a-c | 値の property / それ以外 | `define_global_property` | ✗ (`eval` は umbrella D-6、`Function` は `vm-function-global`。`Proxy`、`Reflect`、`WeakRef`、`EvalError` なども未登録で、1a は名前を足さない) | no |
| ECMA-262 §18 ECMAScript Standard Built-in Objects | — | 既定の { W, ¬E, C } | `PropertyAttrs::METHOD` | ✓ | no |
| ECMA-262 §19.1.4 undefined | — | { ¬W, ¬E, ¬C } (§19.1.2 と §19.1.3 も) | `PropertyAttrs::BUILTIN` | ✓ | no |
| ECMA-262 §9.1.1.2.1 HasBinding ( name ) | 2-3 | 有る / 無い (4-6 は `with` 用) | 3 関数の property の探索 | ✗ (`with` は compat) | yes |
| ECMA-262 §6.2.5.5 GetValue ( refRecord ) | 2、6 | 無い名前 → ReferenceError / 読む | `get_global_binding` (NEW) | ✗ (3 は member の読み) | yes |
| ECMA-262 §9.1.1.2.6 GetBindingValue ( name, strict ) | 2-4 | 解決の後に消えた名前 → ReferenceError (3.a は sloppy)。1a では解決と読みの間に script は走らない | `get_global_binding` | ✗ (3.a は compat) | yes |
| ECMA-262 §6.2.5.6 PutValue ( refRecord, value ) | 2.a、3.e、6 | 無い名前 → ReferenceError / member の失敗 → TypeError / 識別子 | `set_global_binding` (NEW)、`set_property_val` | ✗ (2.b-2.d は compat) | yes |
| ECMA-262 §9.1.1.2.5 SetMutableBinding ( name, value, strict ) | 2-4 | 無い → ReferenceError / Set | `set_global_binding` | ✓ | yes |
| ECMA-262 §7.3.4 Set ( obj, propertyKey, value, throw ) | 1-2 | false → TypeError | `set_property_val` | ✓ | yes |
| ECMA-262 §13.5.3.1 Runtime Semantics: Evaluation | 2.a、3 | 解決できない → `"undefined"` / GetValue (getter を呼び、例外は伝わる) | `typeof_global_binding` (NEW) | ✓ | yes |
| ECMA-262 §10.1.10.1 OrdinaryDelete ( obj, propertyKey ) | 2-4 | 無い / 消せる / 消せない | `try_delete_property` | ✓ | yes |
| ECMA-262 §13.5.1.2 Runtime Semantics: Evaluation | 4.f | `delete` が false → TypeError | `try_delete_property` の呼び手 | ✗ (3 は sloppy) | yes |
| ECMA-262 §10.1.11.1 OrdinaryOwnPropertyKeys ( obj ) | 2-4 | 名前は作った順 | `PropertyDictionary::iter` | ✓ | yes |
| Web IDL §3.8 Platform objects implementing interfaces | define the global property references 3.1.3, 4.3, 5 | interface / callback interface / namespace | `define_global_property` | ✗ (公開していない interface は対象外) | no |
| Web IDL §3.8 Platform objects implementing interfaces | internally create a new object 12.1、12.2 | [Global] の interface 自身の member / 継承した interface の member | `scope_member_holder` | ✗ (今 prototype にある物は §4 の末尾) | no |
| Web IDL §3.7.7 Operations | define the operations 1.4 | { W, E, C } | `PropertyAttrs::DATA` | ✗ (同上) | no |

**Breadth**: K=2, M=16。
**Split decision**: 1 PR。交わる軸は 7 つだが、umbrella の下の 1 切れであり、置き場の切り替えは途中で止められない。commit で分ける (§8)。

### §3.1 User-input touch audit

「yes」の行は page の script から来る。入力は、名前、page が定義した accessor、`delete`、`Object.freeze`、`Object.preventExtensions` である。getter と setter は任意の script を走らせるので、呼ぶ前に `PropertyDictionary` への参照を手放す。値は `Copy` なので写して持つ。

### §3.2 Rust API

使うのは `crates/script/elidex-js` の中 (試験、`vm/test_helpers.rs`、`benches/dom_collection.rs`) だけで、shell は使わない (2026-12-24 に grep で確認)。

- `Vm::set_global` と `Vm::set_global_checked` は `define_global_property` を `PropertyAttrs::DATA` で呼び、前の data の値を返す。
- `Vm::get_global` は自分の data property の値を返す。accessor と無い名前は `None`。getter は呼ばない。
- 拡張できない object に新しい名前は足せない (`insert_named_property` は見ないので、`define_global_property` が見て何もしない)。今の map は受け付ける。該当する試験があれば、その試験を直す。

### §3.3 bind と unbind

**今 (読んで確認)**: `Vm::bind`、`bind_worker`、`unbind`、`teardown_document` は map も global object の property も消さない。`Vm::bind` だけが `document` を map に書き、worker の bind は何も書かない。
**約束するのは同じ文書の時だけ**: 同じ文書への unbind と bind の後、script が足した、替えた、消した値はそのまま残る。
別の文書への bind でも値は残るが、これは embedder の API の今の事実であって約束ではない。仕様では新しい Document は新しい Window を持つ (HTML §7.5.1、最初の about:blank を除く)。shell は文書ごとに VM を作り、別の文書へ bind する道は試験だけにある (`crates/shell` を読んで確認)。

**1a の後の `install_document_global`**:

- 自分の data property `document` があれば、値だけをその場で替える。attribute は変えない。
- 無い時と accessor の時は、`define_global_property` を `DATA` で呼ぶ。拡張できない object から消されていた時だけ、足せない。
- 今と違うのは次の 3 点。page が `document` を代入で替えるか accessor にした時、今は識別子だけが次の bind で戻るが、`window.document` でも戻る。
  `delete globalThis.document` の後は、次の bind で property が key の順の最後に戻る。
- **仕様からの逸脱**: configurable でない `document` も bind で書き換わる。ECMA-262 §6.1.7.3 はこれを許さない。もとは Window の `Object.freeze(globalThis)` が成功することにある (仕様では HTML §7.2.3.4 の [[PreventExtensions]] が false を返し、`freeze` が TypeError を投げる)。
  そちらは umbrella の R-3 のままで、1a は実装しない。1b-W が `document` を accessor にし、この書き込みを消す。

## §4. 名前と attribute

W は writable、E は enumerable、C は configurable。「置き場」の「全部」は全部の種類の global object、「scope」は `scope_member_holder` の答え (§1.2)。

| 種類 | 名前 | 置き場 | attribute | 仕様 |
|---|---|---|---|---|
| 値の property | `undefined`、`NaN`、`Infinity` | 全部 | { ¬W, ¬E, ¬C } `BUILTIN` | ECMA-262 §19.1.4、§19.1.3、§19.1.2 |
| 値の property | `globalThis` | 全部 | { W, ¬E, C } `METHOD` | ECMA-262 §19.1.1 |
| 関数 | `parseInt`、`parseFloat`、`isNaN`、`isFinite`、`encodeURI`、`encodeURIComponent`、`decodeURI`、`decodeURIComponent` | 全部 | `METHOD` | ECMA-262 §19.2、§18 |
| constructor と `Math`、`JSON` | `Array`、`Object`、`Promise`、`Symbol`、エラーの 7 つ、`Map` など全部 | 全部 | `METHOD` | ECMA-262 §19.3、§19.4、§18 |
| interface object | `Event`、`HTMLElement`、`Request`、`URL`、`IDBFactory` など全部。`install_ctor` と `register_descendant` を通る物も含む | 全部 | `METHOD` | Web IDL §3.8、3.1.3 |
| callback interface / namespace の object | `NodeFilter` / `console`、`CSS`、`WebAssembly` | 全部 | `METHOD` | Web IDL §3.8、4.3 / 5 |
| operation | `setTimeout`、`setInterval`、`clearTimeout`、`clearInterval`、`queueMicrotask`、`structuredClone` (HTML §8.2)、`fetch` (Fetch §5.6) | scope | { W, E, C } `DATA` | Web IDL §3.7.7、1.4 |
| 属性、共有 | `performance` (High Resolution Time §9.1)、`indexedDB` (Indexed Database §4.3)、`caches` (Service Workers §5.3.1) | scope | `DATA`、仮の形 | Web IDL §3.7.6 は accessor を求める |
| 属性、共有 | `crypto` (Web Cryptography §10) | scope | { ¬W, E, C } `WEBIDL_RO`、仮の形 | 同上 |
| 属性、worker | `self`、`location`、`navigator` (HTML §10.2.1.1)、`isSecureContext` (HTML §8.2) | scope | `DATA`、仮の形 | 同上 |
| 属性、Window | `window`、`location`、`history`、`navigator`、`document` (bind 時) (HTML §7.2.2) | global object | `DATA`、仮の形 | 同上 |
| 属性、Window | `customElements` (HTML §7.2.2) | global object | `WEBIDL_RO`、仮の形 | 同上 |
| 属性、worker の片方だけ | `name` (dedicated、HTML §10.2.1.2) / `clients` (service、Service Workers §4.1.1) | global object | `DATA`、仮の形 | 同上 |
| 試験の build だけ | `__a1LegacyProbe` / `__a1LegacyAccessorProbe` | 全部 | `DATA` / { E, C } の accessor | 無し (今の gate のまま) |

`__a1LegacyAccessorProbe` は `install_ro_accessors` という道そのものの試験なので、その道のまま残す。global object に `define_shaped_property` を helper の外で使うのはこの 1 つだけにする。

**仮の形と仕様の差** (IDL を webref で確認)。各 site に受け手の名前を 1 行で書く。「members-own」は `#11-webidl-global-interface-members-own`。

| 名前 | 代入 | `delete` と定義し直し | 受け手 |
|---|---|---|---|
| `performance`、dedicated worker の `name` ([Replaceable]) | 成功が仕様どおり | 差は無い | members-own |
| `window`、`document` ([LegacyUnforgeable]) | 仕様は TypeError、今と 1a は成功 | 仕様は { ¬C } なので両方失敗、今と 1a は成功 | 1b-W |
| Window の `location` ([LegacyUnforgeable]、[PutForwards=href]) | 仕様は `href` へ渡す、今と 1a は値が替わる | 同上 | 1b-W |
| `history`、`navigator`、`indexedDB`、`caches`、`clients`、worker の `self`、`location`、`isSecureContext` | 仕様は TypeError、今と 1a は成功 | 差は無い | members-own |
| `crypto`、`customElements` | TypeError で仕様どおり | 差は無い | members-own |

**露出**: Web IDL §3.8 が並べるのは、その global に露出した名前だけである。今の worker には [Exposed=Window] の `Range`、`Selection`、`NodeFilter`、`MutationObserver` などがある。1a は名前を足しも引きもしない。受け手は `#11-worker-scope-exposes-window-only-interfaces` で、G4 の worker の一覧ではその名前に印を付ける。

**今 prototype にあり、1a が変えない物** (受け手は 1b-W か members-own):

- `Window.prototype`: `postMessage`、`scrollTo`、`innerWidth`、`self`、`top`、`name`、`on…` など。仕様では global object 自身に置く。
- worker の scope の prototype: `importScripts` は置き場が正しく、`postMessage`、`close`、`skipWaiting` は global object 自身が正しい。4 つとも `METHOD` だが、仕様は { W, E, C }。
- `EventTarget.prototype` の `addEventListener` などは仕様どおりの場所にある。Window の named property (id や name による読み) は今も実装が無く、足す時は prototype 側に置く。

## §5. 読みの手順と速さ

**今の `Op::GetGlobal`**: 定数表から名前の番号を取る → map を SipHash で 1 回引く → 値を stack に積む。無ければ global object と prototype を順に引き、getter を呼ぶか ReferenceError を投げる。

**1a の後**: 定数表から名前の番号を取る → `objects[global_object]` → `positions` を 1 回引く → `entries[位置]` → data なら値を積む。自分の property でない時と accessor の時だけ、inline しない別の関数へ行く。そこで `coerce::get_property` と `resolve_property` を使い、無ければ ReferenceError を投げる。
hash の探索は 1 回のままで、増えるのは 4 回ほどの load と 2 つの分岐である。map を見る 2 つ目の道は無い。`Op::SetGlobal` は HasProperty の後に `set_property_val` を呼ぶ。今より map の insert が 1 回減る。

**受け入れ条件**: 次の 7 つの loop のどれも、時間と命令数の両方で直前の main の 1.05 倍以下。超えたら止めて報告する。cache を足して通すことはしない。
どの loop も全部の種類の global object が自分で持つ名前だけを読むので、§1.2 は条件に影響しない。

今の命令数 (150 万周を 2 回、2026-12-24、旧 main の binary): `Math.PI` の読みは 5,410M で、5% は 1 周 90 命令に当たる。`isNaN(i)` の呼び出しは 7,184M で、同じく 120 命令。
残りの 5 つ (配列の和、行列、空の loop、`let` の object、`let` の本体) は実装の前に取る。

増える load と分岐は 5% の枠より小さい見込みだが、まだ**測っていない**。E-3 の hash の差し替えは切り替えの後の commit 3 で、有りと無しを測る (§8)。それで `Math.PI` の loop の命令数が減らなければ、差し替えは捨てる。限界の判定は、残した形の最後の commit で行う。

測り方: lane の file bench (同じ file を 1 つの VM で 2 回走らせる) を main と branch で release build し、交互に 11 回ずつ走らせて中央値を比べる。命令数は `/usr/bin/time -l`。toolchain の版を同じ command で出す。

**条件に入れないが、PR に書く数字** (loop は同じ回数)。識別子では、script が足した名前への書き込み `zz = i` (今 7,308M、map の insert が消える分だけ減る見込み) と、
prototype の data の読み `s += zz` (今 7,342M、変わらない見込み)。自分の data の `s += zz` は今 5,815M なので、差は 1 読みにつき約 510 命令である。
worker の `setTimeout` や `fetch` は prototype へ移るので、その識別子の読みは最大でこの差だけ遅くなる。Window の読みは変わらない。

global object への member の読みは、今の inline cache が使えなくなる。**`window.x`、`globalThis.x`、`window.f()` の形は、global を消した頁だけでなく全部の頁で遅くなる**。PR の本文にこの形を書く。
global object から property を 1 つ消すと今の main でも dictionary になるので、1a の後の形を今の binary で測れる。

| 読み (150 万周を 2 回) | 今 | dictionary の時 | 比 |
|---|---|---|---|
| `globalThis.x` (script が足した値) | 4,705M | 6,466M | 1.37 |
| `globalThis.innerWidth` (prototype の accessor) | 5,548M | 7,915M | 1.43 |
| `globalThis.addEventListener` | 9,874M | 8,740M | 0.89 |
| `globalThis.fetch` (今は map への fallback) | 10,800M | 一番上の行と同じ道になる | 約 0.6 (推定) |

これらと worker の scope の member の受け手は、直後の cache の PR である (§9)。その条件は `globalThis.x` と `window.innerWidth` が **1a の前の** 1.05 倍以下であること。

**起動**: engine 版の VM を 1 つ作って空の script を走らせると 45.5M 命令、常駐 9.2MB である (process の起動を含む、2026-12-24)。Window の登録は最大 200 個ほどの insert で、global object の shape を作らない。
空の script の file bench を main と branch で 11 回ずつ走らせ、命令数と時間が 1.05 倍以下であることを条件にする。常駐量も PR に書く (増分の見積もりは VM 1 つにつき 10KB 以下)。

**GC**: 登録の間は `gc_enabled` が false なので、作った function が root に付く前に回収されることは無い (`vm/init.rs` の `new_with_scope` を読んで確認)。
この順は変えない。登録の後の `define_global_property` は、値を呼び手が既に root に持っている時だけ呼ぶ。

## §6. 試験

置き場は `vm/tests/tests_global_object_record.rs` (NEW)。別に書いた行だけ他の file に置く。
「赤」は今失敗する行、「対照」は今も通る行。色は印の無い行を手元の binary で実行して確かめた。† は読んで決めた。

| 行 | 内容と期待値 | 仕様 | 今 |
|---|---|---|---|
| G1 | `undefined`、`NaN`、`Infinity` の descriptor が { ¬W, ¬E, ¬C }。`globalThis` が { W, ¬E, C } | ECMA-262 §19.1 | 赤 |
| G2 | `Array`、`Math`、`parseInt`、`Event`、`NodeFilter`、`console` が自分の property で { W, ¬E, C } | ECMA-262 §18、Web IDL §3.8 | 赤 |
| G3 | `Object.keys(globalThis)` と `for…in` に operation の 7 つが全部出る。同じ試験で、G2 の名前と `undefined` は出ない | Web IDL §3.7.7、ECMA-262 §18 | 赤 |
| G4 | §4 の表を写した一覧を Window、dedicated worker、service worker ごとに持ち、global object と scope の prototype の全部の名前と attribute を調べる。余りも不足も失敗。露出の誤りと、今 prototype にあって変えない物には印を付ける | §4 の各行 | 赤 † |
| G5 | `undefined = 1`、`NaN = 1`、`globalThis.Infinity = 1` が TypeError で、値は変わらない。`Object.defineProperty(globalThis, 'fetch', {writable: false})` の後も `fetch` は元の関数で、`fetch = 1` は TypeError | ECMA-262 §9.1.1.2.5、§7.3.4、§6.2.5.6 step 3.e | 赤 |
| G6 | `delete globalThis.fetch` が true。その後 `fetch` は ReferenceError、`typeof fetch` は `"undefined"`、`'fetch' in globalThis` は false。`delete globalThis.undefined` は TypeError | ECMA-262 §10.1.10.1、§6.2.5.5 step 2、§13.5.3.1、§13.5.1.2 step 4.f | 赤 |
| G7 | `globalThis.fetch = f` の後、`fetch()` が f を呼ぶ。`fetch = g` の後、`globalThis.fetch === g` | ECMA-262 §9.1.1.2.6 | 対照 |
| G8 | `fetch` を accessor に定義し直すと、識別子の読みごとに getter が呼ばれ、`this` は global object。getter の中で GC を起こしても、自分の名前を消しても続く。`typeof` も getter を呼び、getter の例外は伝わる | ECMA-262 §9.1.1.2.6 step 4、§13.5.3.1 step 3 | 対照 |
| G9 | 無い名前の読みと書きは ReferenceError、`typeof` は `"undefined"`。`toString` と `innerWidth` は prototype から読める。`closed = true` は TypeError ([Replaceable] でない `readonly`) | ECMA-262 §9.1.1.2.1、§6.2.5.5 step 2、§6.2.5.6 step 2.a、§9.1.1.2.5 | 対照 |
| G10a | dedicated と service worker で `Event`、`parseInt` は自分の property で G2 と同じ。`name` (dedicated)、`clients` (service) も自分の property で { W, E, C }。`window` と `document` は無い。`vm/tests/tests_worker.rs` の `with_worker_vm` と `Vm::new_service_worker` を使う | Web IDL §3.8 | 赤 † |
| G10b | 同じ 2 つで `'fetch' in self` は true、`self.hasOwnProperty('fetch')` は false。`Object.getPrototypeOf(self)` の descriptor が { W, E, C }。`Object.keys(self)` に操作の 7 つと共有の属性は出ず、`for…in` には出る | Web IDL §3.8 の 12、§3.7.7 | 赤 † |
| G10c | 同じ 2 つで `delete self.fetch` は true、`fetch` は元の関数のまま。`fetch = f` の後、`self` 自身に { W, E, C } の property ができて `fetch()` は f を呼び、`delete self.fetch` で元の関数に戻る。`crypto = 1` は TypeError | ECMA-262 §10.1.10.1、§9.1.1.2.5 | 赤 † |
| G11 | iframe の文書の script が `'fetch' in self` と descriptor を調べ、結果を属性に書く。親で `delete window.fetch` をしても子の `fetch` は残る。`crates/shell/elidex-shell/src/content/iframe/lifecycle.rs` の試験に足す | Web IDL §3.8 | 赤 † |
| G12 | bind → 名前を足す、`fetch` を替える、`isNaN` を消す → unbind → 同じ文書に bind。3 つとも script が残した形のまま。`vm/tests/tests_document_global.rs` | §3.3 (VM の約束) | 赤 † (消した名前だけ。残りは対照) |
| G13 | page が `document` を { W, ¬E, C } の data に定義し直し、unbind → 別の文書に bind。`window.document` は新しい文書で、¬E のまま。page が accessor にした時は { W, E, C } の data に戻り、新しい文書を指す | §3.3 (VM の振る舞い) | 赤 † |
| G14 | GC の後も `Array`、`parseInt`、script が足した object が読める。`vm/gc/tests.rs` | — | 対照 † |
| G15 | global の property だけが指す object は、`delete` の後の GC で回収される | — | 対照 † |
| G16 | `let q1 = 1; const q2 = 2` の後、`'q1' in globalThis` と `'q2' in globalThis` は false | ECMA-262 §9.1.1.4.2、§9.1.1.4.3 | 対照 |
| G17 | `Vm::set_global("h", 3)` の後 `h === 3` で { W, E, C }。`globalThis.k = 2` の後 `Vm::get_global("k")` は 2。accessor なら `None` で getter は呼ばれない | §3.2 (VM の約束) | 赤 † |
| G18 | 新しい VM の global object に名前を 10 個足しても `shapes.len()` が増えない | — | 赤 † |
| G19 | Window と 2 つの worker で、消せる global を全部消して GC した後も、`VmInner` の `Option<ObjectId>` の欄が指す object は全部生きている。欄の一覧は前提の PR の試験の物を使う。`vm/gc/tests.rs` | — | 対照 † |
| G20 | 自分の accessor へ `z = 3` と書くと、setter が 1 回だけ、global object を `this` にして呼ばれる。property は accessor のまま | ECMA-262 §9.1.1.2.5、§7.3.4 | 対照 |

top-level の `var` を property でないと固定する試験は書かない。GDI-2 が変えるからである。今の試験で、組み込みが property でないことを期待する物は grep では見つからなかった。`vm/tests/tests_symbol_iter/instanceof.rs` だけが両方の置き場を数える。

**わざと壊した版と、落ちる行**

| 壊し方 | 落ちる行 |
|---|---|
| `undefined` を `METHOD` で定義 / operation を `METHOD` で、constructor を `DATA` で定義 | G1、G5 / G3 |
| `get_global_binding` が無い名前に undefined を返す | G6、G9 |
| 速い道が accessor を data と読む、`typeof_global_binding` が getter を呼ばない | G8 |
| 遅い道が prototype を見ない / `set_global_binding` が HasProperty を飛ばす | G9 |
| `set_global_binding` が自分の property へ直接書く | G20 |
| `global_object` を root から外す / 前提の PR が足した root を 1 つ外す | G14 / G19 |
| `install_document_global` が毎回 `define_global_property` を呼ぶ / `bind` が他の property を登録し直す | G13 / G12 |
| global object を shape で始める | G18 |
| worker の登録だけ attribute を変える / `scope_member_holder` がいつも global object を返す | G4、G10a / G10b、G10c |

## §7. 進行中の作業との重なり

| branch | 同じ関数に触れるか | 誰が合わせるか |
|---|---|---|
| `vm-function-global` (`Function` の登録) | `wire_constructor_global` を呼ぶだけで、その signature は変えない | 後から着地する側が G4 の一覧に `Function` を足す |
| `vm-member-reference-through-wrappers` (3m)、`vm-close-local-captured-only` | compiler、scope、試験だけ。重ならない | `vm/tests/mod.rs` の 1 行だけ |
| `vm-super-properties-plan` §1.5 の書き込み側 | `ordinary_set` と property の探索を後で変える。1a は `ordinary_set` の戻り値の型を変える | 後から着地する側 |
| `vm-function-length-name-plan` (固定の shape 番号) | 固定の番号は `register_globals` の前に作られる。1a が登録中に作る shape は worker の prototype の物だけで、番号は動かない。`write_own_property` は両方が編集する | 後から着地する側 |

## §8. file、大きさ、commit

行数は origin/main の `wc -l` (verified 2026-12-24)。

| file | 今 | 変更 |
|---|---|---|
| `vm/globals.rs` | 967 | 行の置き換えだけ。呼び出し 1 つ (`alloc_scope_prototype`) と attribute の引数が増え、重なる登録と map の comment が減る。1000 を超えたら `#11-vm-globals-registration-structure` の条件に当たる |
| `vm/dispatch.rs` | 1187 | 約 50 行減る。平らな命令の表なので分割しない |
| `vm/mod.rs`、`vm/gc/collect.rs` / `vm/ops_property.rs`、`vm/shape_ops.rs`、`vm/dispatch_ic.rs`、`vm/dispatch_objects.rs` | 2809、1444 / 681、925、384、468 | field と literal を消す / 減る。どれも分割の対象にしない |
| `vm/global_env.rs` (NEW) | — | 約 130 行 |
| `vm/host/` と `vm/globals*.rs` の登録、試験 | 60 file | 1 か所につき 1〜3 行。新しい試験の file は約 350 行、既存 8 file を直す |

**PR は 1 つ、commit は 3 つ**。

1. **動きを変えない commit**。`define_global_property` と `define_scope_member` を作り、中身はどちらもまだ map への insert にする。登録の全部を attribute 付きで通し、
   constructor の番号を返して読み返しを消す。scope の prototype の object を先に作る (§1.2)。`crypto` と `customElements` は 2 で移す。
   **示すこと**: 今の試験が 1 つも変えずに緑。attribute と置き場は §4 と突き合わせて読める。
2. **切り替え**。global object を dictionary で作り、2 つの helper の中身を property の定義に替え、§1.1 の残りを消す。§6 の試験を入れ、赤の行を commit 1 の上で走らせた記録を PR に書く。
   **示すこと**: §6 が全部緑、完了の条件の 0 件。hash は std のままなので、置き場を変えた分だけの速さが出る。
3. **hash の差し替え** (E-3)。**示すこと**: commit 2 と比べた §5 の命令数。減らなければこの commit を捨てる。動きは変わらず、§6 は緑のまま。

**独立の code review が特に要る所**

1. `get_global_binding` の 4 つの道 (自分の data、accessor、prototype、無い名前) と、getter を呼ぶ前に参照を手放すこと。`set_global_binding` の HasProperty の後の Set と、例外の種類。
2. commit 1 の attribute と、どちらの helper を呼ぶか。§4 との突き合わせ。誤っても動くので、試験以外では気付かない。
3. 写しの 8 か所を消した後の `ic_set_prop`、`op_define_property`、`op_spread_object`、`create_data_property`。
4. worker の prototype を先に作る順 (§1.2)。つなぐ前に global object の prototype を読む登録が無いこと。
5. `install_document_global` と、2 度目の bind。
6. hash の差し替えは、global object だけでなく dictionary になった全部の object に効く。

**完了の条件**: §6 が全部緑。§5 の条件が全部 1.05 以下。`git grep -n -P '\.globals\b' -- crates/script/elidex-js/src` が 0 件 (今は 118 件)。`git grep -n -w SetOutcome` が 0 件。`benches/dom_collection.rs` の前後の数字を PR に書く。

## §9. 台帳

| 行 | 扱い |
|---|---|
| `#11-vm-script-global-declaration-instantiation` | 狭まる。置き場の部分が済み、読みの cache、1b-W、GDI-2、GDI-3、1b-R が残る |
| `#11-vm-large-object-shape-growth` | 1a と関係なく、main の `PropertyDictionary` で既に満たされている。普通の object に 70,000 個足して読み返す script が通る (2026-12-24)。閉じる提案をする |
| `#11-vm-globals-registration-structure` | 条件に当たらない見込み。登録の段階も loop も足さず、`vm/globals.rs` は 1000 行以下 |
| `#11-webidl-global-interface-members-own` | そのまま。§4 で members-own と書いた物が、この行の一覧になる |
| `#11-worker-scope-exposes-window-only-interfaces` | そのまま。G4 の worker の一覧の印が、この行の一覧になる |
| 新しい行の案: `#11-vm-global-object-member-read-cache` | 読みの cache。global object の property の位置と版を覚え (§1)、`Op::GetGlobal` と、global object やその prototype にある名前の member の読みに使う。担当 VM P4。1a の直後、1b-W の前の独立の PR。条件は §5 の末尾。Re-eval-date 2027-01-31 |
