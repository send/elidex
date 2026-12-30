# VM P4 K — class 自身の名前と static 要素の評価順、static field の this

2026-12-20、cd2a94317 の code を読んで書いた。PM 2157 / 2160: `2026-12-vm-analyzed-scope-entry.md` (以下 B(a)) の直後に着地する。
閉じるもの: 親表 `2026-07-vm-p4-slice-plan.md` の行 K と 2ac (2ac の `super` を除く)、行 A の (ii)
(`arguments` の早期エラー)、slot `#11-vm-class-name-binding-initialization-order`。
path は crates/script/elidex-js/src 相対。cargo は動かしていない。「実測」は ea97d955 の probe、ほかは code の読み。

**いまの症状** (実測)。`class C { static { C.x = 1 } }` と `class K { static RED = new K('red') }` は ReferenceError になる。
`class A { static y = this } A.y === A` は false になる。`static z = this.y` は TypeError になる。
読みだけで分かったこと: class の prototype object が二重に作られ、後の方の `constructor` と、constructor の `prototype` の属性が三つとも true になる。

## §1. 仕様の順

§15.7.14 の順は次のとおり。全要素の定義 (step 26、計算された key はここで 1 回だけ) → 名前の初期化 (28.a) → [[Fields]] (30) →
static private method (31) → static field と static block を source 順の 1 回の走査で実行 (32)。
compile_class (compiler/expr_class.rs) は、要素ごとに key と値を続けて出し、名前を最後に初期化する。

## §2. 変更

0. **prototype は 1 つだけにする** (PM 2175。ほかの変更より先の、独立した commit)。closure を作る命令 (vm/ops.rs の create_closure) が
   `prototype` と `constructor` を既に作っている (§10.2.5 MakeConstructor)。compile_class が続けて作る二つ目を消し、
   `extends` の付け替えは残った方に当てる。create_closure の `prototype` は関数用に writable なので、`is_class_ctor` の時は
   writable も false にする (§15.7.14 step 17)。`constructor` の属性はそのままで正しい (step 19)。
   `prototype` が書き換え不可、configurable でなくなるので、計算された key が `'prototype'` の
   static method と accessor も TypeError にする。そのために、計算された key の method と accessor の定義を 4 の検査付きの関数に通す。
   K が大きくなるなら、これを K の前の PR に分ける。
1. **走査を二つにする。** 1 回目は source 順に method と accessor を定義し、計算された field の key を評価する。次に名前を初期化する。
   2 回目は static field と static block を source 順に実行する。
   名前の初期化を 1 回目より前に置くと、`static [C] = 1` の ReferenceError (いまも緑) が壊れる。
2. **key の置き場は囲む関数の隠れ local。** heritage の値を持つ `super_slot` と同じ作り方をする。GC の根になり、key の中の `yield` / `await` も越える。
   評価した所で `Op::ToPropertyKey` (NEW、`[v -- key]`、make_property_key を呼ぶ) を 1 回通す。toString が 1 回だけ、定義の時に走る。
   instance field の key もここで評価する (いまは評価自体が無い)。K は値を捨て、次の PR が使う。
   **local の数は検査して足す。** 1 つの関数の local は u16 で数え、いまは越えると黙って折り返す (release) か panic する (debug)。
   `FunctionScope::reserve_slot` を、越えたら CompileError を返す形にし、local を足す所を全部ここに通す: 名前付きの束縛 (`add_local`)、
   `super_slot`、`yield*` の三つ、destructuring の一時、`for-of` の二つ、K の key。`next_local` は外から書けなくする。
   class の個別の上限では足りない: 33,000 個の計算された key を持つ class が 1 つの関数に二つあれば越える。index の幅は広げない (PM 2176)。
3. **static field の初期化式は、それ自身の関数にする。** `ScopeKind::FieldInitializer` (NEW) は strict で、関数と `var` の境界。
   static は 1 member に 1 scope (member.span)、instance は class に 1 scope (class.span、次の PR が使う)。
   本体は `PushThis; key; 式; DefineField; Pop; ReturnUndefined`。計算された key は引数で受け、add_param_placeholder で slot を取る。
   呼び出しは static block と同じ `Op::CallMethod` で、receiver は constructor。初期化式の無い field は関数を作らず、その場で定義する。
   `static #x = …` の腕も同じ関数を通す。値の置き場 (名前付きの普通の property) は親表の 5 まで変えない (終了: private fields の PR で private 要素になった)。
4. **`Op::DefineField` に中身を入れる** (いまは誰も出さない stub)。`[obj key value -- obj]`、operand なし、CreateDataPropertyOrThrow (§7.3.6)。
   この操作は tree に無い。`upsert_data_property` は、拡張できない object を黙って飛ばし、configurable でない property を黙って書き換える。
   `native_object_define_property` の後半 (検査、`globals` への反映、書き込み) を `VmInner::define_own_property_or_throw` (NEW) に移し、
   両方から呼ぶ。`globals` へは、全部の検査が通った後に反映する。いまは拡張できるかの検査より先なので、拒否された property が
   global の名前の読み取りから見える (`Object.defineProperty` でも起きる)。`#11-vm-create-data-property-canonical` (JSON の reviver) が後で使うのも同じ関数。
5. **無名関数の名前。** §10.2.1.3 の Initializer は NamedEvaluation を行う。`Op::SetFunctionName` (NEW、`[key fn -- key fn]`、§10.2.9) が
   own property `name` (writable と enumerable は false、configurable は true) と `FunctionObject.name` を設定する。
   初期化式が構文上の無名の関数か arrow なら、式の直後に出す。**無名の class では、constructor を作った直後に compile_class の中で出す**
   (§15.7.14 の step 14.b と 15.d。要素の評価より前)。field の初期化では key が stack のすぐ下にあるので、compile_class には
   「key が下にある」ことだけを渡す。これで static の要素から `this.name` が見え、`static name(){}` は後から上書きし、
   `static { delete this.name }` で消した名前は戻らない。
   NamedEvaluation のほかの場所 (変数、object literal など) は `#11-vm-ordinary-function-name-length` のままで、この op を再利用できる。
6. **`arguments` は早期エラー** (§15.7.1、§15.7.9)。scope/visitor.rs の走査で FieldInitializer を StaticBlock と同じに扱う。
   static / instance、public / private の全部に効く。中の arrow も対象、中の普通の関数と method は対象外。計算された key も対象外。
7. **parser**。field の三か所の `parse_optional_initializer` を 1 つの helper に替える。`with_function_context` で入り、in_method を立て、
   `await` / `yield` の扱いは外側のまま渡す。結果として初期化式の `super()` は早期エラー (§15.7.1) になり、`new.target` は通って undefined になる。
   `super.x` は通るが、値は後の `super` の作業のもの。
8. **初期化式の直下の `yield` / `await`**。文法は受け入れる (`FieldDefinition[?Yield, ?Await]`) が、評価するのは generator でも async でもない関数。
   class を評価した時に `Op::ThrowTypeError` (1338 が入れる命令) で捕捉できる TypeError にする。この挙動は VM-defined と comment に書く (PM 2172)。
   いま static field では囲む関数の中で動くので、ここは後退になる。parse の方針は行 A の (iii) のまま。

## §3. 受け入れる差

- `{ class C { static x = y } let y = 1 }` は、いま ReferenceError、K の後は undefined。B(a) の static block と同じ
  `#11-vm-upvalue-tdz-check` の差で、記録する試験を置く。
- loop の 2 周目の key が class 名を読むと 1 周目の初期化が残って見える。いまと同じで、`#11-vm-per-iteration-loop-environment` が持つ。
- key の object の @@toPrimitive が symbol を返す形は、いまと同じく誤って TypeError になる。`Op::ToPropertyKey` は make_property_key を呼ぶだけなので、
  `#11-vm-topropertykey-symbol-from-toprimitive` がその関数を直せば一緒に直る。先に待つ必要は無い。

## §4. 試験

赤 = いま失敗、緑 = 回帰の対照。(実) は probe で実行済み、ほかは読み。

| # | 形 | 期待 | いま |
|---|---|---|---|
| 1 | `class C { static { C.x = 1 } } C.x`、`static { r = typeof C }` (B(a) の記録する試験を書き換える) | 1、"function" | 赤 (実) |
| 2 | `class C { static self = C } C.self === C`、`class K { … static RED = new K('red') }` を top level と arrow で | true、'red' | 赤 (実、RED) |
| 3 | `class C { static [C] = 1 }` | ReferenceError | 緑 |
| 4 | `static y = this`、`static [k] = this`、`static z = this.y` | class、class、1 | 赤 (実、`[k]` 以外) |
| 5 | `let seen; class C { static #x = (seen = this, 1) } seen === C` | true | 赤 |
| 6 | `static f = () => this`、`const D = class { static s = new this }` | class、D の instance | 赤 (実、後者) |
| 7 | `static a = log(1); static { log(2) } static b = log(3)` | 1,2,3 | 緑 |
| 8 | `static [k('a')] = log(1); [k('b')] = 0; static [k('c')](){} static { log(2) }` | a,b,c,1,2 | 赤 |
| 9 | key の toString が数える object。static field と instance field | 各 1 回 | 赤 (instance は 0 回) |
| 10 | 親の static setter と同名の static field | setter は走らず own property | 緑 |
| 11 | `static a = Object.freeze(this); static b = 1` | TypeError | 赤 |
| 12 | `static f = () => {}`、`static [sym] = function(){}`、`static c = class {}` の `name` の descriptor | "f"、"[desc]"、"c" | 赤 |
| 13 | 初期化式と中の arrow の `arguments` (4 種の field) | SyntaxError | 赤 |
| 14 | `x = function(){ return arguments }`、`x = { m(){ return arguments } }` | 通る | 緑 |
| 15 | 派生 constructor の中の class の `static x = super()` | SyntaxError | 赤 |
| 16 | `static x = new.target` (top level) | undefined | 赤 |
| 17 | 2 番目の static field が例外 | 3 番目は走らず、外側の `catch` が受ける | 緑 |
| 18 | generator の中の `static [yield 1] = 2` | 再開後に key が効く | 緑 |
| 19 | 初期化式の中で強制 GC (`force_gc_before_next_alloc`) | key と constructor が生きる | 新規 |
| 20 | `Object.defineProperty` の既存の試験の全部 | 同じ | 緑 |
| 21 | `class C {}` の `C.prototype` と `C.prototype.constructor` の descriptor (合成と明示の constructor) | 三つとも false、true / false / true | 赤 |
| 21b | `C.prototype = {}`。対照は `function F(){}` の `F.prototype = {}` | TypeError、通る | 赤、緑 |
| 22 | `extends P`、`extends null` の `prototype` の [[Prototype]] と constructor の [[Prototype]] | P.prototype と P、null と %Function.prototype% | 緑 |
| 23 | 値が `'prototype'` の計算された key の static method、getter、setter、field | TypeError | 赤 |
| 24 | `static f = class { static seen = this.name }`、`static f = class { static { delete this.name } }`、`static f = class { static name(){} }` | seen は "f"、own の `name` は無い、method のまま | 赤 |
| 25 | `preventExtensions(globalThis)` の後、`Object.defineProperty(globalThis, 'q', …)` と、globalThis を `this` にした DefineField | TypeError。`typeof q` は "undefined" | 赤 |
| 26 | 1 つの関数に local 65,535 個、65,536 個。33,000 個の計算された key を持つ class 二つ | 通る、CompileError、CompileError | 赤 |
| 27 | `class C { static x = yield }` を generator の中で、`await` を async の中で | 捕捉できる TypeError | 緑 (いまは動く。意図した後退) |

`tests_this_environment.rs` の C1-14 は完了だけを見ている。期待を「値は class」に替える。

**変異**: 名前の初期化を 1 回目の前へ (3)。最後へ (1、2)。key を 2 回目で評価 (8)。static field と block を別々に走査 (7)。
receiver を囲む `this` に (4、5)。DefineField を Set に (10)。upsert に (11)。二つ目の prototype を戻す (21)。
class の名前を式の後に付ける (24)。`globals` を先に更新 (25)。local の検査を 1 か所だけ外す (26)。

## §5. file と commit

| commit | 内容 | file (いまの行数) |
|---|---|---|
| 1 | §4 の赤と対照 | vm/tests/tests_class_static_elements.rs (NEW)、vm/tests/mod.rs (223) |
| 2 | 検査付きの定義を取り出す。変わるのは `globals` の反映の順だけ | vm/natives_object/descriptor.rs (505)、vm/shape_ops.rs (621) |
| 3 | prototype を 1 つにし、計算された key の method と accessor を検査に通す | compiler/expr_class.rs、vm/ops.rs (949)、vm/dispatch_objects.rs |
| 4 | local の数の検査 | compiler/resolve.rs、expr_class.rs、expr_yield_star.rs、stmt_destructure.rs、stmt_loop.rs |
| 5 | parser の helper | parser/mod.rs (725)、parser/function.rs (596) |
| 6 | 新しい scope の種別、`arguments`、op 三つ、field の compile を別 file へ、二つの走査 | scope/mod.rs (431)、scope/visitor.rs (675)、compiler/resolve.rs (545)、bytecode/opcode.rs (742)、bytecode/disasm.rs (230)、vm/dispatch.rs (1119)、vm/dispatch_objects.rs (448)、compiler/expr_class.rs (657)、compiler/expr_class_field.rs (NEW) |

6 は分けない。解析だけが初期化式を別の関数と見ると、いま動く static field の中の arrow や class が compile できなくなる。
vm/dispatch.rs は命令の平らな表で、R-JS の plan §5 と同じ理由で分割しない。ほかは 1,000 行を超えない見込み。
