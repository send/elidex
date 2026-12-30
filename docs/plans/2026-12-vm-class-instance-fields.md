# VM P4 2aa + 2ab — public instance field

2026-12-20 に cd2a94317 の code を読んで書き、2026-12-23 に K の head 641e2ca0d に合わせて改訂した (変えた所は §10)。PM 2157 / 2160: `2026-12-vm-class-name-and-static-elements.md` (以下 K) の直後、R-JS-2 と R-JS-3 の前に着地する。
**先に着地が要るもの**: K (PR 1155) だけ。ほかの二つの前提は main にある: Rust への再入ごとの stack の検査 (I6、b8149fe2f)、
frame を登録してから rest 引数の配列を確保する順 (I5、`push_js_call_frame`。合成の派生 constructor は必ず rest 引数を持つ)。
閉じるもの: 親表 `2026-07-vm-p4-slice-plan.md` の行 2aa と、行 2ab の public field の分。`#11-step9-class-extras` は private、`super` の分が残る。
path は断りが無ければ crates/script/elidex-js/src 相対。「実測」は ea97d955 か 641e2ca0d の直前 (4991af77c) の probe、ほかは code の読み。

**いまの症状** (実測)。`class A { x = 1 } new A().x` は、例外も警告も無く undefined になる。constructor の中、派生 class、arrow の field でも同じ。

## §1. 2a が求める測定: どの義務が独立に失敗するか

| 義務 | ほかが全部正しくても、これだけ失敗し得るか | この PR の時点 |
|---|---|---|
| (A) 記録。key は class の定義で 1 回だけ評価する | はい。constructor の本体に式を埋めると、値は正しく key は `new` のたびに走る | この PR |
| (B1) base の開始点 (§10.2.2 step 6.b) | はい。(B2) だけなら base の field が無い | この PR |
| (B2) 派生の開始点 (§13.3.7.1 step 12) | はい。(B1) だけなら派生の field が無い | この PR |
| (C) 初期化式の `this`、define、名前 | はい | K が作る。この PR は同じ scope の種別と `Op::DefineField` を使う |
| (D) custom element の upgrade の receiver | いいえ。下の理由で (B2) から従う | 試験だけ |

(D): upgrade は wrapper を receiver にして constructor を呼び、`HTMLElement` の constructor は同じ wrapper を返す
(vm/host/custom_elements/upgrade.rs、html_element.rs)。派生の開始点はその時の `this` に field を足すので、host 側に足す code は無い。

**結論: PR は 1 つ。** 独立に失敗するものは三つあるが、分けた PR はどれも単独で正しい状態にならない。
(A) だけでは script から見えない記録が残る。(B1) か (B2) の一方だけでは `class A { x = 1 } class B extends A { y = 2 }` の片方だけが黙って欠ける。
二つの開始点は同じ記録と同じ命令を使い、違うのは命令を出す位置だけである。独立に失敗する分は、§7 の試験を分けて見る。
2ab の残り (private method が先、という順) は private の作業に移る。

## §2. 結び付いた条件と、その交点

条件:
I1 key は定義の時に 1 回。I2 base は引数の評価より前、派生は `this` が決まった直後に、それぞれ 1 回。I3 初期化式の `this` は作っている object。
I4 own property の定義で、setter は走らず、失敗は例外。I5 記録と途中の値を collector が見る。I6 開始点の命令は Rust の再帰を足さない。既にある再帰 (`super()` の `construct_synchronous`) は main の stack の検査が止める。I7 例外が constructor の外へ正しく抜ける。

| 組 | 交わる所 | どう満たすか |
|---|---|---|
| I1 × I5 | key は class の評価より長く生きる | constructor の `FunctionObject` に置く (§4.1) |
| I1 × loop の中の class | upvalue は frame が終わるまで local を直接見る | key を捕捉せず、記録から引数で渡す (§4.2) |
| I1 × K の走査 | instance の key は K の 1 回目で評価済み | 隠れ local から記録へ移す。static の走査より前 (§15.7.14 step 30 < 32) |
| I2 × I3 | 派生では `super()` の前後で `this` の object が替わる | 命令が実行の時に `this` を読む (§4.3) |
| I2 × constructor の返り値 | 別の object を返すと結果が替わる | 返り値を見ない。field は開始点の `this` に付く |
| I2 × arrow / `try` の中の `super()` | 開始点が constructor の直下とは限らない | `super()` の式の直後に毎回命令を出す |
| I3 × I4 | 親が凍った object や setter を持つ object を返す | `Op::DefineField` (K) が TypeError を出す。setter は見ない |
| I4 × 配列 | 添字と `length` の property は storage に無い | `define_own_property_or_throw` (K) が main の `array_index::own_property` で読む。この PR が足すのは `length` だけ (§4.4) |
| I5 × I2 | 初期化の途中で collection が走る | receiver、関数、key は呼び出しの前から VM の stack にある。命令より前の rest 配列の確保は、frame の登録が先 (main にある) |
| I6 × I2 | 派生の鎖の段ごとに初期化が走る | 命令が普通の関数 frame を積む。`run()` を入れ子にしない |
| I6 × 親の初期化式 | `class A { x = new B } class B extends A {}` は、`super()` の中の `run()` が戻る前に次の `new B` を始める。Rust の stack を段ごとに使う | 命令では避けられない。main の検査が RangeError にする (E6) |
| I7 × I2 | base の開始点は constructor の frame の中にある | 命令は offset 0 で、handler はまだ無い。step 6.c と同じに抜ける |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §15.7.14 | 26, 30 | instance fields in source order, recorded before static elements run | compile_class, `Op::SetInstanceElements` (NEW) | public fields | yes |
| ECMA-262 §15.7.14 | 14.a | default constructors, base and derived, initialize | synthesize_default_class_ctor | ✓ | yes |
| ECMA-262 §15.7.10 | 1–4 | key once, initializer present or empty | K's first pass, the initializer function | ✓, home object of 2.f is the `super` work | yes |
| ECMA-262 §10.2.2 | 6.b–6.c, 8 | base: before parameters and body, abrupt exit | `Op::InitializeFields` (NEW) at offset 0 | ✓ | yes |
| ECMA-262 §10.2.2 | 12–17 | returned object is not the one that got the fields | unchanged | ✓ | yes |
| ECMA-262 §13.3.7.1 | 9–13 | derived: after `this` is settled; the value of `super()` is kept | `Op::InitializeFields` after SuperCall and SuperCallSpread | ✓, step 9's second-call error is R-JS-3 | yes |
| ECMA-262 §7.3.33 | 3–4 | fields in order, stop at the first throw | the initializer function | public, steps 1–2 are the private work | yes |
| ECMA-262 §7.3.32 | 3, 4, 6 | call with the receiver, empty initializer, define | the initializer function, `Op::DefineField` | public, step 5 is the private work | yes |
| ECMA-262 §7.3.6 | 1–3 | new, replace, reject | K's define_own_property_or_throw, unchanged | ordinary and Array | yes |
| HTML §3.2.3 | 12–16 | the wrapper under upgrade is the receiver, returned at 16 | unchanged, tests only | ✓ | yes |
| HTML §4.13.5 | 11 | a throwing field fails the upgrade | unchanged, tests only | ✓ | yes |

幅: 9 個の節。多くは 1 つの命令と 1 つの関数に落ちる。1 PR にする根拠は §1。

### §3.1 User-input touch audit

script が決めるのは key、初期化式、親の constructor の返す object、`super()` の位置と回数。key は K の `Op::ToPropertyKey` を通った文字列か symbol だけが
記録に入る。親の返す object は信用せず、`Op::DefineField` の検査を通す。命令の数、引数の数、slot は compile の時に決まる。

## §4. 設計

### §4.1 記録

`FunctionObject` に `instance_elements: Option<Box<InstanceElements>>` を足す。

```rust
pub(crate) struct InstanceElements {
    pub(crate) initializer: ObjectId,
    pub(crate) computed_keys: Box<[PropertyKey]>,
}
```

仕様の [[Fields]] に当たる。固定の名前と式は initializer の bytecode にあるので、実行の時に決まる物だけを持つ。
gc/trace.rs の `ObjectKind::Function` の腕が `initializer` を辿る。文字列と symbol は回収されない。
`FunctionObject` を組み立てる所は 2 つ (vm/ops.rs と vm/gc/tests.rs。`git grep -n 'FunctionObject {' -- crates/script/elidex-js/src/vm`)。

`Op::SetInstanceElements` (NEW、operand u16 = key の数、`[ctor key1..keyN init -- ctor]`) が設定する。名前の初期化の後、static の走査の前に出す。
`static a = new C()` が field 付きの object を作るのはこの位置だから。instance field の無い class では出さない。

記録は VM の object への handle を持つので、entity の component にはならない (CLAUDE.md の Side-store の例外 (a) の側)。表でなく constructor 自身に置くので、寿命の管理も要らない。

### §4.2 初期化の関数は class に 1 つ

K が class に 1 つ用意した FieldInitializer の scope (key は class の span、scope/visitor.rs の `visit_class_body`) から、
全部の public instance field を source 順に定義する 1 つの関数を作る。field ごとに `PushThis; key; 値; DefineField; Pop` が並び、最後が `ReturnUndefined`。
値の部分 (無名の関数と class の命名、初期化式の無い field の undefined) は K の `compile_field_initializer` から切り出して、static と同じ code を使う。

K の scope から変える点は二つ。
- いまは初期化式のある field が 1 つも無いと scope を作らない。`class C { y }` も `[k]` だけの class も関数が要るので、public instance field があれば作る。
- 計算された key の数だけ、先頭に引数の placeholder を置く (`add_param_placeholder`。static の field は同じやり方で 1 つ置いている)。式を訪ねる前に置く。

初期化式に直接書かれた `yield` / `await` は、K の `throw_if_suspending_in_field_initializer` が scope の種別で判定するので、同じ TypeError になる (VM-defined)。
違いは時で、static は class の評価、instance は `new` の時に出る。

(この PR の時点。private fields の PR で定義するようになり、P1 は緑。) private の instance field は定義しない。いまと同じく、初期化式は走らず `this.#x` は undefined のまま (実測)。
公開の名前で置くと `x` と `#x` が混ざるので、暫定の値は作らない。受け側は `#11-step9-class-extras` の private の作業。試験 P1 が記録する。

仕様は field ごとに関数を作るが、差は見えない。初期化式は自分の束縛を持たず、関数は script に渡らず、`this` は同じ object で、最初の例外で止まる。
1 つなら、途中の位置を覚える frame の状態も、命令の中の loop も要らない。`super` の作業が使う home object も、instance field では全部 prototype で同じ。

計算された key は引数で渡す。K の `evaluate_field_key` は instance の key をいま捨てているので、static と同じく隠れ local に残す。
slot の数は `reserve_slot` が、引数の数は `parameter_count` が、u16 を越える class を compile の時に拒否する。
key を捕捉してはいけない: upvalue は frame が終わるまで local の slot を直接見るので、loop で作った class の全部が最後の key を読む。

### §4.3 開始点は命令 1 つ

`Op::InitializeFields` (NEW、operand なし、`[ -- undefined]`、直後に `Pop`)。

1. `super_receiver(frame)` で constructor の関数 object と receiver を取得する。
2. 記録が無ければ undefined を積んで終わる。
3. あれば手順 1 の receiver、initializer、key を積み、`push_js_call_frame` を Call mode で呼ぶ。`Op::CallMethod` と同じ形の frame なので、
   返り値、例外、GC、`new.target` (undefined) は既存の経路のまま。

`reads_this_environment` は Reads にする。arrow の中の `super()` の後でも `this` を読むため。

出す位置は二つ。

- **base**: constructor の bytecode の offset 0。`var`、引数の既定値、`arguments` より前。ClassHeritage が無く、instance field がある class だけ。
  合成の base constructor にも出す。`extends null` は派生なので出さない。
- **派生**: `Op::SuperCall` と `Op::SuperCallSpread` の直後 (compiler/expr_member.rs)。`super()` の値は stack に残る。
  合成の派生 constructor は `GetLocal 0; SuperCallSpread; InitializeFields; Pop; Pop; ReturnUndefined`。
  field の有無は実行の時に見る。arrow の中の `super()` が compile の時に class を知らなくてよい。

arrow の中の `super()` は共有する this 環境から constructor と receiver を取得する。
constructor が arrow を返し、その後に呼び出されても、親の返した object に派生 class の field を定義する。

### §4.4 配列の添字と `length`

`class A extends Array { 0 = 'a' }` の添字は storage でなく `elements` にある。前の版は、読み取りと書き込みを 1 つにまとめる変更をここに置いていた。
読み取りは main の `array_index::own_property` に済んでいて、`Object.defineProperty`、K の `define_own_property_or_throw`、
`Object.getOwnPropertyDescriptor` の三つが使う。凍った配列の要素の属性も、そこで正しく出る。
`length` だけは `own_property` が返さない。`Object.defineProperty` は手前で `array_set_length` に回すが、`Op::DefineField` は通らない。
そこで `define_own_property_or_throw` の先頭でも `array_set_length` に回す (§10.4.2.1 step 1)。この PR が shape_ops.rs に書くのはこれだけ。
配列の書き込みの持ち主を 1 つにするのは CS の layout の計画の段 4 の仕事で、この PR は並ぶ経路を作らない。

実測 (4991af77c。`Object.defineProperty` に完全な descriptor を渡す。`length` のほかは `Op::DefineField` と同じ `define_own_property_or_throw` に着く):

| 形 | 結果 |
|---|---|
| `[]` の `0` に 'a'、続けて 'b' | length 1。`a[0]`、`a['0']`、descriptor の値が毎回一致 |
| `[]` の `length` に 1 | TypeError |
| `Object.freeze([0])` の `0` | TypeError |
| `preventExtensions([])` の `0` / `preventExtensions([0])` の `0` | TypeError / 通る |
| accessor の添字を data に替える | `a[0]` と `a['0']` が一致 |
| strict の `arguments` の `0` | `a[0]`、`a['0']`、descriptor の値が一致 |
| `new Uint8Array(1)` の `0` に 257、`1` に 0 | **仕様と違う**: 0 のまま、例外なし (§10.4.5.4) |
| `new String('a')` の `0` | **仕様と違う**: 例外なし (§10.4.3.2) |

下の二つと `dataset` は範囲外で、`#11-vm-create-data-property-canonical` が持つ (PM 2176、例は §9)。

### §4.5 後の PR が変えるもの

- **R-JS-2**: 三段の継承で親が別の object を返す場合 (C-4) は、#1180 で中間の constructor が `super()` の結果を返すようになった。D9 で両方の field の付く先を検証する。`extends null` の合成 constructor は派生になり、`new` が TypeError になる。
- **R-JS-3**: 命令は `bind_this` の後にあるので、位置も中身も変えない。二度目の `super()` は `bind_this` が先に例外を出し、field は二度走らない。
  それまでは二度走る (いまは二度目の `super()` 自体が通る)。
  同 plan が置く予定の Rust の関数 initialize_instance_elements と二つの呼び出しは要らなくなる。contract の E-10 と同 plan の §4.3.1、§4.3.3、
  DoD の grep を、この PR でこの命令を指すように直す (PM 2172。E-10 の所に「PM 2172 で文を改めた」と書く)。
- **private**: 同じ記録と同じ開始点を使う。field の名前は引数でなく捕捉で渡し、PrivateFieldAdd (§7.3.27) の定義の命令を足す
  (`2026-12-vm-class-private-names-pr1-fields.md`)。private method の分は記録に brand を足し、field の前に付ける (§7.3.33 step 1–2、
  private names の PR 2)。private method だけの class のために `initializer` は無くてもよくなる。

## §5. file

| file | いまの行数 | 変更 |
|---|---|---|
| compiler/expr_class.rs | 565 | key と記録を出す、base の開始点の指示 |
| compiler/expr_class_field.rs | 298 | instance の初期化関数、値の部分の共有、key を隠れ local に残す |
| compiler/expr_function.rs | 374 | constructor の offset 0 の命令 |
| compiler/expr_member.rs | 189 | `super()` の直後の命令 |
| scope/visitor.rs | 777 | instance の scope を作る条件と、key の placeholder |
| bytecode/opcode.rs、bytecode/disasm.rs | 763、289 | op 二つ |
| vm/instance_elements.rs (NEW) | — | 記録の型、二つの op の本体 |
| vm/value.rs | 932 | `FunctionObject` の field 1 つ。型は上の新しい file に置き、1,000 行を超えさせない |
| vm/ops.rs | 984 | 組み立ての 1 行 |
| vm/shape_ops.rs | — | `define_own_property_or_throw` が配列の `length` を `array_set_length` に回す |
| vm/dispatch.rs、vm/gc/trace.rs | 1182、890 | 腕を足す。dispatch.rs は平らな表なので分割しない (R-JS の plan §5 と同じ) |
| vm/gc/tests.rs | 657 | 組み立ての 1 行 |
| vm/tests/tests_class_instance_fields.rs (NEW)、vm/tests/tests_class_fields_gc.rs (NEW)、vm/tests/tests_custom_elements.rs | — | §7 |

## §6. commit の順

1. §7 の赤と対照。
2. 記録の型、GC、`Op::SetInstanceElements`、instance の初期化関数。Rust の試験 (G1、G2) で見る。script からはまだ見えない。
3. `Op::InitializeFields` と、base、派生、合成の constructor の開始点。1 つの commit にする。分けると片方だけ欠ける状態ができる。
4. custom element の試験と、E-10 と R-JS の plan の文書の変更。

## §7. 試験

赤 = いま失敗、緑 = 回帰の対照、記録 = 仕様と違う今の値を固定し、直す PR を名指す。(実) は probe で実行済み、ほかは読み。

**base**

| # | 形 | 期待 | いま |
|---|---|---|---|
| B1 | `class A { x = 1; y } new A`、`class A { y } new A` | x は 1、y は own で undefined。descriptor は三つとも true | 赤 (実、x) |
| B2 | `class A { x = 1; constructor(){ this.r = this.x } }` | r は 1 | 赤 (実) |
| B3 | `class A { x = 1; constructor(a = this.x){ this.a = a } }` | a は 1 | 赤 |
| B4 | `let seen; class A { x = (seen = this, 1); constructor(){ return {} } } const r = new A` | seen.x は 1、seen は r でない。r は x を持たない | 赤 |
| B5 | `class C { a = this.b; b = 1 }` | a は undefined、b は 1。own key の順は a, b | 赤 (b) |
| B6 | `f = () => this`、`g = function(){}`、`[sym] = () => {}` | f() は instance、name は "f"、"g"、"[desc]" | 赤 (実、f) |
| B7 | `class C { x = new.target }` | x は own property で、値は undefined | 赤 (top level は SyntaxError) |
| B8 | `class N { [log('k')] = log('x'); static [log('s')] = new N }` | log は k, s, x。`N.s` は own の k を持つ | 赤 |
| B9 | `class C { f = class { static seen = this.name } }`、`f = class { static { delete this.name } }` | seen は "f"、own の `name` は無い | 赤 |

**key**

| # | 形 | 期待 | いま |
|---|---|---|---|
| K1 | `let n = 0; class C { [++n] = 1 } new C; new C`。初期化式の無い `[++n]` だけの class も | n は 1、両方が "1" を持つ | 赤 |
| K2 | loop で `class { [k + i] = i }` を 3 つ作り、後で全部 `new` する | 各 class の key が違う | 赤 |
| K3 | 同じ loop の値の `i` | 0,1,2 | 記録。反復ごとの束縛 (Slice E、2026-12-vm-per-iteration-environments.md) で緑 |
| K4 | 300 個の計算された key | 全部ある | 赤 |

**派生**

| # | 形 | 期待 | いま |
|---|---|---|---|
| D1 | `class A {} class B extends A { y = 2 }` (合成) | y は 2 | 赤 (実) |
| D2 | `class B extends A { y = 2; constructor(){ super(); this.z = this.y } }` | y と z は 2 | 赤 (実) |
| D3 | `class A { x = log('Ax'); constructor(){ log('A') } } class B extends A { y = (log('By'), this.x); constructor(){ super(); log('B') } }` | log は Ax, A, By, B がちょうど 1 回ずつ | 赤 |
| D4 | `class B extends A { x = log('x'); constructor(){ return {} } }` | log は空。返した object に x は無い | 緑 |
| D5 | `try { super() } finally { r = this.y }`、`super(...args)` | r は 2 | 赤 |
| D6 | `const s = super()` | s は this | 緑 |
| D7 | `(() => super())()` | 派生 class の field が初期化される | constructor 終了後の呼び出しと `this` を読む initializer も検証 |
| D8 | 親が別の object を返す (二段) | field は返された object に付く | 赤 |
| D9 | 同じ形の三段を `new` で | 親が返した object に b、c の順で付く | #1180 で緑 (C-4) |
| D10 | `class B extends null { x = log('x') }` | 仕様は TypeError | 記録 (R-JS-2)。いまの合成は base 用の本体だが、field の開始点は heritage で決めるので log は空 |
| D11 | 二度目の `super()` | 仕様は ReferenceError | 記録 (R-JS-3) |
| D12 | `class A {} class B extends A { x = 1; constructor(){ try { return super() } finally { this.y = this.x } } }` | y は 1 | 赤 |
| D13 | 親の constructor が例外。派生の初期化式は `log('x')` | log は空 | 緑 |

**define と例外**

| # | 形 | 期待 | いま |
|---|---|---|---|
| E1 | 親の prototype に setter と、writable でない同名の property | setter は走らず own property | 赤 |
| E2 | 親が凍った object を返す | TypeError | 赤 |
| E3 | 2 番目の初期化式が例外 | 3 番目は走らず、本体も走らず、`new` の外の `catch` が受ける。その後の `new` は動く | 赤 |
| E4 | 派生の初期化式が例外、`super()` は `try` の中 | constructor の中の `catch` が受ける | 赤 |
| E5 | `class A extends Array { 0 = 'a' }` | `a[0]` と `a['0']` は 'a'、length は 1。descriptor は値が 'a' で三つとも true。`Object.defineProperty(a, '0', { value: 'b' })` の後は、二つの読み方も descriptor も 'b' | 赤 |
| E6 | `let n = 100000; class A { x = --n ? new B : 0 } class B extends A {} new B` を `try` の中で。有限でない形も | RangeError を捕捉でき、その後の `new` は動く。process は落ちない | 赤 |
| E7 | `class A extends Array { length = 1 }` | TypeError | 赤 |
| E8 | 親が `preventExtensions([])` を返し、field は `0 = 1` | TypeError。`preventExtensions([0])` なら通る | 赤 |
| E9 | `class P { constructor(){ return Object.preventExtensions(globalThis) } } class D extends P { q = 7 }` | TypeError。`typeof q` は "undefined" | 赤 |

| E10 | 親が `Object.freeze([0])` を返し、field は `0 = 1` | TypeError (§10.4.2.1、§10.1.6.3) | 赤 |
| E11 | 親が `f(1)` を返す (`function f(v){ return arguments }`)、field は `0 = 9` | `d[0]` と `d['0']` は 9 (§10.4.4.6) | 赤 |
| E12 | generator の中の `class C { x = yield }` | class の評価は通り、`new C` が TypeError。generator は中断しない (VM-defined) | 赤 |

**private (記録)**

| # | 形 | 期待 | いま |
|---|---|---|---|
| P1 | `class A { #x = log('x'); y = 1; m(){ return this.#x } }` | 仕様は log が x、m() は初期化式の値 | 緑 (private fields の PR から)。それまでは log は空、m() は undefined、y は 1 |

**custom element**

| # | 形 | 期待 | いま |
|---|---|---|---|
| C1 | `class X extends HTMLElement { n = 1 }` を `new` と `createElement` で | n は 1 | 赤 |
| C2 | 先に parse した要素の upgrade | 同じ wrapper に n が付く。connectedCallback から見える | 赤 |
| C3 | 既に tree にある要素の upgrade の途中で初期化式が例外 (`x = (() => { throw 1 })()`) | upgrade は失敗し (§4.13.5 step 11、状態は failed か precustomized)、次の要素の upgrade は動く。値は実装の状態を見る試験で、仕様の値とは別に書く | 赤 |
| C4 | `title = 'x'` | own property。`title` 属性は変わらない | 赤 |

**GC (Rust)**

| # | 形 | 期待 |
|---|---|---|
| G1 | 即時関数の中で class を作り、constructor だけを残して強制 GC | 記録が 1 つの key "1" と、呼べる initializer を持つ。その後の `new` も正しい |
| G2 | K1 の class を定義だけする | `new` の前に n は 1、key の数は 1 (2aa の受け入れ) |
| G3 | 初期化式の中の次の確保で強制 GC。1 番目の field は object、receiver の参照はほかに無い | 全 field が正しい |
| G4 | `class A {} class B extends A { x = 1 }` の `new B` の直前に次の確保で強制 GC。明示の base で rest 引数を持つ形も | `instanceof` は true、`Array.isArray` は false、x は 1 |
| G5 | 関数の中で、計算された key の値が class 自身を指す class を作って捨て、関数を抜けて強制 GC | constructor と initializer が一緒に消える (循環で残らない) |

`class N { next = new N }` は、constructor の本体で `new N` を呼ぶ形と同じく inline の frame を積み続ける。Rust の stack は使わない。上限は stack guard の作業のもの。

## §8. 変異と、棄却した案

| 変異 | 赤になる試験 |
|---|---|
| base の命令を引数の既定値の後へ | B3 |
| 派生の命令を出さない、合成の派生だけ出さない | D2、D1 |
| base の命令を派生にも出す | D4、D3 |
| 派生の命令を `super()` の前へ | D8 |
| key を捕捉にする | K2 |
| 記録の設定を static の走査の後へ | B8 |
| trace の腕を消す | G1 |
| DefineField を Set に | E1 |
| 初期化を返り値の object に当てる | B4 |
| instance の scope を、初期化式がある時だけ作る | K1 の `[++n]` だけの形、B1 の `y` だけの class |

| 棄却した案 | 理由 |
|---|---|
| Rust から呼ぶ (do_new、construct_synchronous、dispatch_super_inner) | 段ごとに `run()` が入れ子になり、`x = new Node()` が Rust の再帰になる。R-JS-3 が書き直す所に 2 つ足す |
| 式を constructor の本体に埋める | key が毎回走る。constructor の引数と `var` が初期化式から見える |
| field ごとに関数を 1 つ | 途中の位置の状態か Rust の loop が要る。見える差は無い |
| key を upvalue にする | K2 |
| 記録を VmInner の表に置く | 寿命と GC の管理が別に要る |
| base と派生を別の PR に | §1 |

## §9. 決まったことと、ほかの slot に渡す例

- E-10 と R-JS の plan の文は `Op::InitializeFields` を指す (PM 2172)。順 (base は `this` の束縛の後、派生は BindThisValue の後) は変わらない。
- `#11-vm-create-data-property-canonical` は K の共通の関数を使い、独自の [[DefineOwnProperty]] も持つ (PM 2172、2176)。渡す例
  (凍った配列、accessor の添字、strict の `arguments` は main で直ったので外し、E10、E11 にした)。
  `D` はどれも `class P { constructor(){ return o } } class D extends P { … }` の形:
  - TypedArray (§10.4.5.4): o は `new Uint8Array(1)`。`0 = 257` は 1、`1 = 0` は TypeError。
  - String の wrapper (§10.4.3.2): o は `new String('a')`、`0 = 'b'` は TypeError。
  - `dataset`: o は `e.dataset`、`x = 'new'` は `data-x` を書く。session の操作の境界を通す。
- closure を作るたびに関数の code が残る問題は、main で直っている (`register_function` は code を 1 回だけ登録する)。台帳に出す行は無い。

## §10. 2026-12-23 の改訂で変えたこと

設計 (記録、1 つの初期化関数、開始点の命令、PR が 1 つであること) は変えていない。

| 所 | 変更 | 理由 |
|---|---|---|
| 前提 | K だけにした | stack の検査と frame の登録の順は main にある |
| §4.4、§5、§6 | 配列の読み書きの変更を外した。`length` の 1 か所だけを書く | `array_index::own_property` が main にある。`length` は E7 が見つけた |
| §4.2 | scope を作る条件と、key の placeholder を書いた | K の実装は、初期化式のある field だけを数え、placeholder を置いていない |
| §4.2、P1 | private の instance field を定義しないことを明記した | 前の版は触れていなかった |
| §7 | E10、E11、E12、P1 を足した | 上の二つと、K の `yield` の扱い |
| §9 | 直った例と、code の保持の行を外した | main で直っている |
