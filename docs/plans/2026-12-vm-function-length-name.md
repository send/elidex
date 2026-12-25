# VM P4 — script の関数が自分の `length` と `name` を持つ

2026-12-24、51a3f1f27 の code を読んで書いた。`#11-vm-ordinary-function-name-length` (umbrella、`2026-07-vm-p4-slot-ledger.md`) の導出で、terminal の子を 2 つ作る。
path は crates/script/elidex-js/src 相対。cargo は動かしていない。「実測」は既存の実行 file での結果、「読み」は code からの結論。
仕様の番号と step は `.claude/tools/webref` (`aoid` / `body`) で引いた。

| 子 | slot | 1 行 | 順 |
|---|---|---|---|
| PR 1 | `#11-vm-closure-own-length-and-name` (NEW) | closure を作る時に own の `length` と `name` を定義する。名前は自分で持つもの、無ければ空文字列 | `#11-vm-update-expression-tonumeric` の PR より前 |
| PR 2 | `#11-vm-named-evaluation-and-method-names` (NEW) | method の名前と NamedEvaluation (§8.4.5) | PR 1 と分割代入の計画 (`2026-12-vm-destructuring-assignment.md`、branch vm-destructuring-assignment-plan) の D2b の後、`super` の計画の 3a より前 |

## §0. いまの状態 (実測)

- `function f(a,b){}` の own property は `prototype` だけ。`f.name` と `f.length` は undefined で、`'name' in f` も false
  (%Function.prototype% にも `name` と `length` が無い)。arrow は own property が 0 個。
- `f.bind()` だけは値を返す: `function f(a,b=0,...c){}` で length 3 (仕様は 1)、name "bound f"。`class A{constructor(a,b){}}` の `A.bind().name` は "bound " (仕様は "bound A")。
- class field の関数 (`static f = function(){}`) と getter / setter には `name` が付くが、順が `prototype,name` (仕様は `length,name,prototype`)。
- `Error.prototype.stack` は無い (`new Error('m').stack` は undefined)。関数の名前が本文に出るのは、`Function.prototype.toString` と
  `Class constructor A cannot be invoked without 'new'` の 2 つだけで、書かれた constructor の class では名前が抜ける。
- 組み込み関数は `name` だけを持つ (`Math.max.name` は 'max'、`Math.max.length` は 2 でなく undefined)。先に着く global `Function` だけは own の `length` 1 も持つ。`#11-vm-native-function-length-on-allocator` のもの。

## §1. 設計

触るのは VM の object と compiler だけ。entity の状態は無く、vm/host の code は変えない。

### §1.1 値の置き場は 1 つ

- **`f.name` と `f.length` の値の置き場は、関数 object の own property の slot だけ。** 根拠 (仕様): §10.2.9 step 7 と §10.2.10 step 2 は普通の data property を定義する。
- **`FunctionObject` の `name` の欄は消す。** property と別に変わる 2 つ目の置き場だった。`delete f.name` や再定義の後に値が残り、`bind` がそれを読む。
- `CompiledFunction` が持つのは、作る時に 1 回だけ読む**初めの値**で、作った後は変わらない。`length: u16` (NEW) と `name` (`param_count` は slot の数のまま)。
  `name` の型は `Option<String>` から `FunctionName` (NEW) に替える: `Source(Vec<u16>)` か `Interned(StringId)`。`register_function` が 1 回だけ `Interned` に替える
  (`Constant::Function` を `RegisteredFunction` に替えるのと同じ形)。UTF-8 では PR 2 の `{'\uD800': function(){}}` の名前を表せない。いまは作るたびに String を複製して intern している。
- **toString と class の TypeError は初めの値を読む** (`VmInner::initial_function_name` (NEW))。§20.2.3.5 の結果は `name` property に依らないので、property を読む案は採らない。
  実行時に名前を付けた関数は、toString の名前の所が空になる。PR 2 の後に残るのは計算 key と数値の key だけ。2 つの PR の間は getter / setter と class field の関数も空になるが、文言は VM-defined なので受け入れる。
- **toString の形** (PR 2): §20.2.3.5 step 4 は NativeFunction の構文を求める。script の関数は、初めの値が (`get ` / `set ` を除いて) IdentifierName の時だけ名前を出す。
  `'a-b'(){}`、`#m(){}`、単独の surrogate を含む名前は省く。検査は lexer/ident.rs の `is_identifier_name` (NEW、`is_id_start` と `is_id_continue` を使う)。bound function も名前を出さない。いまの `function bound f()` は同じ関数にある step 4 に対する欠陥で、同じ commit で直す。鎖を辿らないので深さの上限も要らない。組み込み関数は変えない (step 3 は [[InitialName]] を出すことを求める)。
- **`bind`**: `target_function_length_name` を §20.2.3.2 step 4〜9 のとおりに書き直し、`internal_function_length` と `internal_function_name_u16` は消す。
  own の `length` が無い時 (step 5 は HasOwnProperty。継承した値は読まない) と Number でない時は 0、`Get(target, "name")` が String でない時は空文字列。`delete f.name` の後は "bound "。
  いまの ToNumber / ToString への変換は仕様に対する欠陥で、同じ関数なので一緒に直す。

### §1.2 作る時の property と shape

- `create_closure` は slot を最初から埋めて object を作る。順は `length`、`name`、`prototype` (§10.2.3 step 22 → §15.2.5 step 6 → step 7)。
  prototype object を先に作って stack に積み (GC の根)、関数を作り、最後に `constructor` を書く。
- **shape は起動時に作る固定の id** で、`ROOT_SHAPE` と同じく vm/shape.rs の定数にする。`install_function_shapes` (NEW) が `register_globals` の前に
  `shape_add_transition` で root から作り、id が定数と同じことを assert する。`VmInner` に欄は増えない。

| 定数 (NEW) | 並び | 使う関数 |
|---|---|---|
| `CLOSURE_SHAPE` | length, name | arrow、async arrow |
| `CLOSURE_WITH_PROTOTYPE_SHAPE` | length, name, prototype (writable) | function、generator、async、method |
| `CLASS_SHAPE` | length, name, prototype (writable でない) | class |
| `PROTOTYPE_OBJECT_SHAPE` | constructor | generator 以外の prototype object |

- shape と string は GC の対象外 (vm/gc/mod.rs の冒頭) で、値は Number と String なので、trace に足すものは無い。`name` は**全部の関数に必ず作る**。§15.2.5 step 1 と §15.3.4 step 1 は、名前が無ければ空文字列を SetFunctionName に渡す。無名の class も同じ (§15.7.16)。
- method と async の関数が own の `prototype` を持つのは仕様違反だが、`#11-vm-non-constructor-own-prototype` のもの。直る時は使う定数を `CLOSURE_SHAPE` に替える。

### §1.3 class、async、generator、engine が作る関数

- 書かれた constructor も class の束縛の名前を持つ (§15.7.14 step 15.d)。合成の constructor の `length` は、派生でも 0 (step 14.b。`param_count` は 1)。
  名前は constructor を作った時に付くので、`static { this.name }` から見える。`static name(){}`、`static get name()`、`static name = 1` は
  configurable な property の再定義で通り、並びの位置は変わらない。`static length = 3` も同じ。
- 組み立ては 1 箇所: `ObjectKind::Function(` で object を作るのは `create_closure` だけ (ほかは vm/gc/tests.rs の literal)、呼ぶのは `Op::Closure` だけ
  (verified 2026-12-24 via `/usr/bin/grep -rn 'ObjectKind::Function(\|create_closure' src`)。field の初期化の関数と static block も同じ道を通るが、script はその関数を得られない。
- event handler の content attribute (`lazy_compile_handler`) は関数式を compile するので、length 1 と own の name "" を持つ。HTML の "get the current value of the
  event handler" step 3.9 は OrdinaryFunctionCreate だけで、仕様では own の `name` が無い。`#11-inline-event-handler-not-constructor` に足す。
  仕様の `length` は Window の onerror だけ 5、ほかは 1 (HTML §8.1.8.1 の同じ step)。引数を 5 つにするのは `#11-event-handler-attribute-edge-cases` の facet 2。
- global の `Function` は先に着く別の PR (branch vm-function-global) が足す。%Function.prototype% に増える own は `constructor` だけで、`name` と `length` は無いまま。
  source からの作成は TypeError のままで、この計画の道を通る関数は増えない。作成は `#11-vm-function-constructor-global` のもの。

### §1.4 実行時に付ける名前 (PR 1)

`Op::SetFunctionName`、`DefineGetter` / `DefineSetter` とその計算 key の版は、`set_function_name` で後から名前を付ける。PR 1 の後は `name` が既にあるので、
`define_shaped_property` のままでは同じ key の slot が 2 つできる (`shape_add_transition` は debug の時だけ止める)。`write_own_property` に替え、値だけを書き換える。
作る命令とこの命令の間で script は動かないので、途中の空文字列は見えない。並びも `length,name,prototype` になる。

### §1.5 PR 2: 名前の決め方

- **名付けるのは無名の定義だけ。** 名前付きの関数式は自分の名前を持つ (§15.2.5 の 2 つ目の production)。その名前の束縛 (関数を囲む scope の const) は、先に着く別の PR (branch vm-function-expression-own-name) が直す。
- **`InitialName` (NEW)** を compiler に置く: `Known(Vec<u16>)`、`KeyBelow(prefix)`、`Empty`。`compile_nested_function`、`compile_arrow_function`、`compile_class` が受け取り、`named_by_key_below` はこれに替わる。
- **`emit_closure` (NEW)** が定数を足し、`Op::Closure` を出し、`KeyBelow` の時だけ `Op::SetFunctionName` を続ける。`Op::Closure` を出す所は全部これを通す。
- **`compile_named_evaluation` (NEW)** は、`anonymous_definition` が真なら名前を渡して compile し、偽なら `compile_expr` を呼ぶ。`anonymous_definition` と一緒に compiler/named_evaluation.rs (NEW) に置く。
- **代入先は、括弧を剥がす前の式が識別子の時だけ名付ける** (`is_identifier_ref` (NEW)、§8.4.4 IsIdentifierRef)。`(s) = function(){}` と `[(s) = function(){}] = []` の名前は ""。分割代入の計画の `AssignRef` と `Opened` は括弧を剥がした後の形なので、それでは決めない。
- **`compile_declarators` (NEW、compiler/stmt.rs)** に宣言の並びの lowering を 1 つにまとめる。いまは `StmtKind::VariableDeclaration` の枝と、`compile_for` の `ForInit::Declaration` の枝に同じ写しがある。
- compile の時に分かる名前は命令を足さない: 識別子、文字列の key、`get x` / `set x`、`#x`、`get #x`。
  `op_define_accessor` の中の名前付けと、`compile_field_value` が `#x` を stack に積む手順は消える。
- 計算 key と数値・BigInt の key は `Op::SetFunctionName` を使う。operand に u8 の接頭辞 (無し / get / set) を足し、`op_define_computed_accessor` の中の名前付けは消す。
- **計算 key は値より先に変換する。** `compile_property_key` の `Computed` の枝が `Op::ToPropertyKey` を出す (§13.2.5.5 ComputedPropertyName step 3)。
  いまは `{[k]: v}` の `k` の toString が `v` の評価の後に走る (実測、仕様に対する欠陥)。名前を付けるにも変換済みの key が要る。
  `evaluate_field_key` は `compile_property_key` を呼ぶ形にし、自分の `ToPropertyKey` を消す。分割の pattern (compiler/stmt_destructure.rs) が自分で出す `ToPropertyKey` は数値の key の時だけ残す。どの key も変換は 1 回。

| 場所 | code | 仕様 |
|---|---|---|
| `let` / `const` / `var` の初期化。文と `for (…;;)` の頭 | `compile_declarators` (NEW) | §14.3.1.3、§14.3.2.1、§14.7.4.2 |
| `x = …`、`x &&= …`、`x \|\|= …`、`x ??= …` | `compile_assignment` と論理代入の終わり (`emit_logical_assign_tail`) | §13.15.2 |
| `{k: …}` (`__proto__: …` を除く) | `compile_property_value` | §13.2.5.6 step 5 |
| pattern の既定値。宣言 (`const {q = …}`、`const [q = …]`) と代入 (`({q = …} = o)`、`({k: q = …} = o)`、`[q = …] = a`)、`for` の頭の pattern | 分割代入の D2b の `compile_pattern_element` の段 3 (1 か所) | §14.3.3.3、§8.6.3、§13.15.5.3、§13.15.5.5、§13.15.5.6 |
| 引数の既定値 | `compile_param_prologue` | §8.6.3 |
| class field | `compile_field_value` (いまある) | §10.2.1.3 |

- **`export default`** は compile されない (`StmtKind::ExportDeclaration` は何も出さない) ので、名前 "default" は ES modules の umbrella (親表の行 M)。道は 3 つある:
  式は NamedEvaluation (§16.2.3.7) で `compile_named_evaluation` を呼ぶ。`function(){}` は §15.2.4 の 2 つ目の production の step 3、`class {}` は §15.7.15 の 2 つ目の production の step 2 で、どちらも宣言なので `InitialName` で "default" を渡す。

### §1.6 `super` の計画との接点

`docs/plans/2026-12-vm-super-properties.md` (branch vm-super-properties-plan) で `MakeMethod` の命令を足すのは 3a でなく 3c。3a は記録の [[FunctionObject]] だけで、`FunctionObject` の literal を持つ
vm/gc/tests.rs で PR 1 と重なる。3a も 3c も PR 2 の後の main から切る。3c は `emit_closure` の `Op::Closure` の直後に `MakeMethod` を出し、`SetFunctionName` はその後 (§15.4.5 の順)。
両方とも stack の並びを変えないので、`MakeMethod` の `d` は変わらない。
書かれた constructor の home object は、3c の計画では `install_closure_prototype` が書く。PR 1 がその中身を `create_closure` に移して prototype を先に作るので、3c は `FunctionObject` を作る所で prototype を渡す。3m の `peel_paren` は `anonymous_definition` の loop を置き換える。後に着く側が合わせる。

### §1.7 費用

- **bytes** (`PropertyValue` は 24 byte。同じ定義を rustc で測った。Vec の push は容量 4 から始まる):
  arrow は slot が 0 → 48 byte。function と要素の無い class は関数の slot が 96 → 72、prototype object が 96 → 24 で、合わせて 96 byte 減る。
  要素を足すと Vec の取り直しが 1 回要る: prototype method が 1 つあると prototype object の slot は 96 (いまと同じ)、static の要素が 1 つあると class の slot は 144 (いま 96)。`Object` の大きさは変わらない見込みで、PR に実測を書く。
- **時間**: function は transition の hash 引きと String の複製が無くなるので、増えない見込み。要素のある class は取り直しの分と差し引きになるので測る。**arrow は malloc が 1 回増える。** いまの arrow の loop は 1 周約 154 ns、うち作る分は約 61 ns、
  48 byte の確保と解放は約 30 ns (負荷のある機械での粗い値)。そのままでは 1.05 を越える見込みが高い。
- そこで PR 1 の独立した commit で `create_closure` の確保を減らす: 捕捉が無い時は `Arc::default()` を使い (std が空の slice を共有し、確保しない。いまは約 38 ns の確保 1 回)、捕捉がある時は `upvalues` の複製と中間の Vec を無くす (確保 2 回)。
  この commit だけの値と全体の値を両方 PR に書く。**上限**: §5 の loop がどれも main の 1.05 倍以内。越えたら着地させずに止め、改めた計画を出す。

### §1.8 page から見える変化

- `f.length` と `f.name` が値を返す。引数の数で分岐する code が正しい方に入る。`class B extends A` で `A` に `static name` があると、`B.name` は継承した値から "B" に変わる。
- `f.name = 'x'` と `f.length = 1` は、いまは普通の property を作って通るが (実測)、TypeError になる (§10.2.9、§10.2.10。core は strict だけ)。仕様どおりなので受け入れる。`static name` と `Object.defineProperty` は通る。
- 変わらないもの: `for-in`、`Object.keys`、spread (enumerable でない)。structured clone は関数を拒否したまま。inline cache は受け手の shape で守られ、値は slot から読む。
- `delete f.name` の後の `f.name` は undefined のまま (仕様は %Function.prototype% の ""、§20.2.3)。`#11-vm-builtin-prototype-static-sweep` のもの。
- `static #name` と `static #length` は、private の値を `#` 無しの普通の property に置くので own の `name` / `length` を上書きする。いまも `C.name` に漏れている (実測)。親表の行 5 が直す。

## §2. 不変条件と交点

I1 並びと属性。I2 値の置き場は 1 つ。I3 名前は script が動く前に付く。I4 GC と共有する shape。I5 費用。

| 組 | 交点 |
|---|---|
| I1 × I2 | 後からの名前付けは値の書き換えで、slot を足さない (§1.4) |
| I1 × I3 | 計算 key の関数も作る時に `name` の slot を持つ。後から足すと `prototype` の後ろに並ぶ |
| I1 × I4 | 属性は shape が持つ。1 つの関数を再定義すると、その関数だけが別の shape に移る |
| I1 × I5、I4 × I5 | 並びは VM に 1 組の shape にあるので、作る時に transition を引かず、closure ごとに shape は増えない |
| I2 × I3 | class は constructor を作った直後に書く。最後に書くと `static name` や `delete this.name` を壊す |
| I2 × I4 | shape は並びだけで値を持たない。同じ code の closure 2 つの値は独立 |
| I2 × I5 | 読む所はいつも slot なので、inline cache は関数にもそのまま効き、読む側に検査を足さない |
| I3 × I4 | prototype object は関数の確保の間 stack に居る。名前付けの間、関数と key は stack に居る |
| I3 × I5 | compile の時に分かる名前は命令 0。実行時の命令は計算 key と数値の key だけ |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §10.2.3 OrdinaryFunctionCreate | 21–22 | — | `create_closure` (PR 1) | ✓ | no |
| ECMA-262 §15.1.5 ExpectedArgumentCount | 全 production | 空、rest だけ、既定値の前まで、rest の前まで、setter、arrow (括弧の有無) | `compile_nested_function`、`compile_arrow_function` (PR 1) | ✓ | no |
| ECMA-262 §10.2.10 SetFunctionLength | 2 | — | `create_closure` (PR 1) | ✓ | no |
| ECMA-262 §10.2.9 SetFunctionName | 2、3、5、7 | Symbol (description の有無)、Private Name、接頭辞、String | `create_closure` (PR 1)、`set_function_name` (PR 1、PR 2)、`InitialName` (PR 2) | ✓ | yes (計算 key) |
| ECMA-262 §15.2.4 InstantiateOrdinaryFunctionDeclaration | 4 | 名前付き (無名は行 M) | `create_closure` (PR 1) | ✓ | no |
| ECMA-262 §15.5.3 InstantiateGeneratorDeclaration | 4 | 同上 | 同上 (PR 1) | ✓ | no |
| ECMA-262 §15.6.3 InstantiateAsyncGeneratorDeclaration | 4 | 同上 | 同上 (PR 1) | ✓ | no |
| ECMA-262 §15.8.2 InstantiateAsyncFunctionDeclaration | 4 | 同上 | 同上 (PR 1) | ✓ | no |
| ECMA-262 §15.2.5 InstantiateOrdinaryFunctionExpression | 1、6、9 | 無名、名前付き | `create_closure` (PR 1)、名前を渡す (PR 2) | ✓ | no |
| ECMA-262 §15.3.4 InstantiateArrowFunctionExpression | 1、6 | 名前なし、あり | 同上 (PR 1、PR 2) | ✓ | no |
| ECMA-262 §15.9.4 InstantiateAsyncArrowFunctionExpression | 1、7 と 8 | 引数 1 つ、括弧付きの引数 | 同上 (PR 1、PR 2) | ✓ | no |
| ECMA-262 §15.5.4 InstantiateGeneratorFunctionExpression | 1、6、8、9 | 無名、名前付き | 同上 (PR 1、PR 2) | ✓ | no |
| ECMA-262 §15.6.4 InstantiateAsyncGeneratorFunctionExpression | 1、6、8、9 | 無名、名前付き | 同上 (PR 1、PR 2) | ✓ | no |
| ECMA-262 §15.8.3 InstantiateAsyncFunctionExpression | 1、6、9 | 無名、名前付き | 同上 (PR 1、PR 2) | ✓ | no |
| ECMA-262 §15.7.14 ClassDefinitionEvaluation | 14.b、15.d | 合成の constructor (length 0)、書かれた constructor | `compile_class_in_scope` (PR 1、PR 2) | ✓ | no |
| ECMA-262 §15.7.15 BindingClassDeclarationEvaluation | 3 | 名前付き (無名は行 M) | 同上 (PR 1) | ✓ | no |
| ECMA-262 §15.7.16 Runtime Semantics: Evaluation | ClassExpression 2、3 | 無名は ""、名前付き | 同上 (PR 1) | ✓ | no |
| ECMA-262 §20.2.3.2 Function.prototype.bind | 4–9 | own の length が無い (継承はある)、Number でない、±∞、name が String でない | `target_function_length_name` (PR 1) | ✓ | yes |
| ECMA-262 §20.2.3.5 Function.prototype.toString | 3、4 | IdentifierName、`get` / `set`、ほか、bound、組み込み | `native_function_to_string` (PR 1、PR 2) | ✓ | no |
| ECMA-262 §15.4.4 DefineMethod | 1 | key は関数を作る前に変換する | `compile_property_key` (PR 2) | ✓ | yes (計算 key) |
| ECMA-262 §15.4.5 MethodDefinitionEvaluation | 2、get 8、set 7、ほか 7 | method、get、set、generator、async、async generator | `compile_property_value`、`emit_class_method_define`、`PrivateMethod` の枝 (PR 2) | ✓ | yes (計算 key) |
| ECMA-262 §8.4.5 NamedEvaluation | 全 production | 括弧、function 4 種、arrow 2 種、class | `compile_named_evaluation` (NEW) (PR 2) | ✓ | no |
| ECMA-262 §8.4.4 IsIdentifierRef | 全 production | 識別子だけ。括弧付きは偽 | `is_identifier_ref` (NEW) (PR 2) | ✓ | no |
| ECMA-262 §10.2.1.3 EvaluateBody | Initializer 3.a | class field | `compile_field_value` (PR 2) | ✓ | yes (計算 key) |
| ECMA-262 §13.2.5.5 Runtime Semantics: Evaluation | ComputedPropertyName 3 | object、class、pattern の key | `compile_property_key` (PR 2) | ✓ | yes |
| ECMA-262 §13.2.5.6 PropertyDefinitionEvaluation | 3、5 | `__proto__: v` は名付けない。`['__proto__']: v` は名付ける | `compile_property_value` (PR 2) | ✓ | yes |
| ECMA-262 §13.15.2 Runtime Semantics: Evaluation | 1.c、論理形の 4 | 識別子だけ。括弧付き、member、`+=` などは名付けない | compiler/expr_assign.rs (PR 2) | ✓ | no |
| ECMA-262 §13.15.5.3 PropertyDestructuringAssignmentEvaluation | 4.a | `{q = …}` | D2b の `compile_pattern_element` (PR 2) | ✓ | no |
| ECMA-262 §13.15.5.5 IteratorDestructuringAssignmentEvaluation | 4.a | 識別子だけ | 同上 (PR 2) | ✓ | no |
| ECMA-262 §13.15.5.6 KeyedDestructuringAssignmentEvaluation | 3.a | 識別子だけ。名前は key でなく代入先 | 同上 (PR 2) | ✓ | no |
| ECMA-262 §14.3.1.3 BindingEvaluation | 3 | — | `compile_declarators` (NEW) (PR 2) | ✓ | no |
| ECMA-262 §14.3.2.1 Runtime Semantics: Evaluation | VariableDeclaration 3 | — | 同上 (PR 2) | ✓ | no |
| ECMA-262 §14.7.4.2 ForLoopEvaluation | `var` の 1、`let` / `const` の 7 | — | `compile_for` から同上 (PR 2) | ✓ | no |
| ECMA-262 §14.3.3.3 KeyedBindingInitialization | 4.a | 名前 1 つの時だけ。pattern の既定値は名付けない | D2b の `compile_pattern_element` (PR 2) | ✓ | no |
| ECMA-262 §8.6.3 IteratorBindingInitialization | 5.a | 同上。引数の既定値も | 同上、compiler/expr_function.rs (PR 2) | ✓ | no |

**Breadth**: 仕様は 1 つ、35 行。PR 1 だけが 10 行、PR 2 だけが 16 行、両方が 9 行で、2 つの PR に分ける。宣言と式の 10 種の関数は同じ `create_closure` を、pattern の既定値の 5 行は同じ 1 か所を通るので、これ以上は分けない。
**User-input touch audit**: `Op::SetFunctionName` の key は変換済みで script は動かない。`Op::ToPropertyKey` は利用者の toString を呼び、key は stack に居る。`bind` は `length` と `name` の getter の例外を伝える (いまと同じ)。

## §4. 試験

赤 = いま失敗、対 = 回帰の対照。`desc` は 4 つの属性を全部見る (writable false、enumerable false、configurable true)。

**PR 1** — vm/tests/tests_function_own_properties.rs (NEW)

| # | 形 | 期待 | 仕様 | いま |
|---|---|---|---|---|
| A1 | `function f(a, b = 0, ...c){}`、`function g(a, ...r){}`、`function h(...r){}`、`({a}, [b]) => 1`、`(a = 1, b) => 1` の `length` の desc | 1、1、0、2、0 | §15.1.5、§10.2.10 | 赤 |
| A1b | setter `x(v)`、setter `x(v = 1)`、getter、`x => 1`、`async x => 1`、`({a = 1}) => 1`、`({a} = {}) => 1` の `length` の desc | 1、0、0、1、1、1、0 | §15.1.5 | 赤 |
| A2 | `function f(){}`、`(function g(){})`、`class C{}`、`class D{constructor(a, b){}}` の `name` の desc、`D.length`。generator、async、async generator の宣言と名前付きの式 | "f"、"g"、"C"、"D"、2。自分の名前 | §10.2.9、§15.7.14、§15.5.3〜§15.8.3 | 赤 |
| A3 | `(function(){})`、`(() => 1)`、`(class {})`、`(async () => 1)` の own の `name` の desc | "" | §15.2.5、§15.3.4、§15.7.16 | 赤 |
| A4 | `getOwnPropertyNames`: function、generator、class / arrow、async arrow | `length,name,prototype` / `length,name` | §10.2.3、§15.5.4 | 赤 |
| A5 | `class B extends A{}` (合成) の `length` | 0 | §15.7.14 step 14.b | 赤 |
| A6 | `static name(){}`、`static get name(){}`、`static name = 1`、`static length = 3`: 値と並び | 定義した値、`length,name,prototype` | §15.7.14 | 赤 (並び) |
| A7 | `class C{ static { this.q = this.name } }` の `q`、`static { delete this.name }` の後の own の `name` | "C"、無い | §15.7.14 | 赤、対 |
| A8 | `static f = function(){}` と getter の関数の並び。`({get x(){}})` は GC の下でも同じ (下の注、k = 2、3) | `length,name,prototype` | §10.2.9 | 赤 |
| A9 | `f.name = 'x'`、`f.length = 1`、`defineProperty` の後の値、`delete` の後の own の有無 | TypeError、TypeError、新しい値、無い | §10.2.9 | 赤 (前 2 つ) |
| A10 | `f.bind(null, 1)` の length (A1 の `f`)、`delete f.name`、`delete f.length`、name が 42、length が '5' と Symbol | 0、"bound "、0、"bound "、0、0 | §20.2.3.2 | 赤 |
| A10b | `class A{constructor(a, b){}} class B extends A{}` で `delete B.length`、`delete B.name` の後の `B.bind()` の length と name。length が -Infinity | 0 (継承した 2 でない)、"bound A"、0 | §20.2.3.2 step 5、6、8 | 赤 |
| A11 | 同じ code の closure 2 つ。片方だけ再定義 | もう片方は元のまま | §10.2.9 | 赤 |
| A12 | `Object.keys(f)`、`{...f}`。関数を 1 つ作る間に GC し `f.prototype.constructor === f` (下の注、k = 1、2) | 空、true | §10.2.9、§10.2.5 | 対 |
| A13 | `class A{constructor(){}} A()` の文言 | `Class constructor A cannot be …` | VM-defined | 赤 |

**GC の注**: 作る関数を `Vm::call` で呼び、その前に `arm_gc_at_alloc(k)` で k 番目の確保に GC を置き、後で `armed_gc_fired` を確かめる。危ないのは、prototype object が stack にだけ居る 2 番目の確保 (関数の object)。

書き換える既存の試験: `bind_length_coerces_string_length_via_to_number`、`bind_length_symbol_propagates_type_error` (vm/tests/tests_function_prototype.rs)、`bind_name_coerces_non_string_via_to_string`
(vm/tests/tests_string_complement.rs) は仕様と違う値を期待している。`proto_value_skips_named_evaluation` (vm/tests/tests_object_complement/proto_setter.rs) は undefined も許しているので "" だけにする。
vm/tests/tests_class_static_elements.rs の `static f = (0, () => {})` は期待を "" にし、comment を直す。

**PR 2** — vm/tests/tests_named_evaluation.rs (NEW)。全部 desc で見る。

| # | 形 | 期待 | 仕様 | いま |
|---|---|---|---|---|
| B1 | `const f = () => {}`、`let g = function(){}`、`var h = class {}`、`const k = (async () => 1)`。`for (let f = () => {};;)` と `for (var g = function(){};;)` の頭 | "f"、"g"、"h"、"k"。"f"、"g" | §14.3.1.3、§14.3.2.1、§14.7.4.2、§8.4.5 | 赤 |
| B2 | `s = function(){}`、`s &&= …`、`s \|\|= …`、`s ??= …` | "s" | §13.15.2 | 赤 |
| B3 | `({m: function(){}}).m`、`({m(){}}).m`、`({1(){}})[1]`、`({'\uD800': () => 1})` | "m"、"m"、"1"、U+D800 の 1 単位 | §13.2.5.6、§15.4.5 | 赤 |
| B3b | `class C { m(){} static s(){} 1(){} }` と、object と class の generator、async、async generator の method | "m"、"s"、"1"、key | §15.4.5 | 赤 |
| B4 | `const {q = () => {}} = {}`、`const [q = () => {}] = []`、`(q = () => {}) => q`。`const {q: r = () => {}} = {}` | "q"。"r" | §14.3.3.3、§8.6.3 | 赤 |
| B4b | `({q = () => {}} = {})`、`[q = () => {}] = []`、`({k: q = () => {}} = {})`、`for ([q = () => {}] of [[]])` | "q" | §13.15.5.3、§13.15.5.5、§13.15.5.6 | 赤 |
| B5 | `{[Symbol.iterator](){}}`、`{[Symbol()](){}}`、`{[Symbol('')](){}}`、`{get [Symbol()](){}}`、`{['x']: () => 1}`、`{['__proto__']: function(){}}`、class の計算 key の method | "[Symbol.iterator]"、""、"[]"、"get "、"x"、"__proto__"、key | §10.2.9 step 2、§13.2.5.6 step 3 | 赤 |
| B6 | object と class の getter と setter (名前、計算 key、数値の key) | "get x"、"set x"、"get 1" | §15.4.5 | 対 |
| B7 | `static #m(){}`、`static get #g(){}` の関数の名前 (bytecode の `CompiledFunction` を見る) | "#m"、"get #g" | §10.2.9 step 3 | 赤 |
| B8 | 名付けない形: `(0, () => {})`、`o.p = () => {}`、`{__proto__: function(){}}`、`const {q: {name: n} = function(){}} = {}` の `n`、`const f = function g(){}` | ""、""、""、""、"g" | §8.4.3、§13.15.2、§13.2.5.6、§14.3.3.3 | 赤 (値は PR 1 の後は緑) |
| B8b | 括弧付きと member の代入先: `(s) = function(){}`、`[(s) = function(){}] = []`、`({k: (s) = function(){}} = {})`、`[o.p = function(){}] = []` | "" | §8.4.4、§13.15.2、§13.15.5.5、§13.15.5.6 | 赤 (D2b と PR 1 の後は緑) |
| B9 | `const f = class { static { seen = this.name } }`、`const f = class { static name(){} }` | "f"、method のまま | §15.7.14 | 赤、対 |
| B10 | `{[k]: v}`、`{[k](){}}` で key の toString と値の評価を記録 | `k,v`。toString は 1 回 | §13.2.5.5 | 赤 (`v,k`) |
| B11 | `const f = () => {}` と `{m(){}}` の bytecode | `SetFunctionName` が無い | §1.5 | 対 |
| B12 | toString: `'a-b'(){}`、`'\uD800'(){}`、getter `x`、`f.bind()`、`f.bind().bind()` | `function () { [native code] }`。getter だけ `function get x() { [native code] }` | §20.2.3.5 step 4 | 赤 (bind)、対 (getter は PR 1 の後は赤) |

PR 2 が書き換える既存の試験: `tostring_double_bound` (vm/tests/tests_function_prototype.rs) は名前の無い形を期待する。`function_tostring_chain_depth_cap` (vm/tests/tests_string_complement.rs) は RangeError でなく同じ文字列を期待する。

**変異と殺す行**: `length` に `param_count` (A1、A5)。既定値だけ見て rest を数える (A1 の `g`)。name を無名で省く (A3)。並びを入れ替え (A4)。属性を writable に (A9)。`set_function_name` を `define_shaped_property` に戻す (A8)。
bind の代わりの値を戻す (A10)。own の検査を Get に替える (A10b)。template に書き戻す (A11)。prototype object を積まない (A12)。class の名前を static 要素の後に付ける (B9)。論理代入を忘れる (B2)。`for` の頭を `compile_expr` に戻す (B1)。名前に代入先でなく key を使う (B4 の `r`、B4b の 3 つ目)。class の method を忘れる (B3b)。Symbol('') を "" にする (B5)。計算 key の `__proto__` を名付けない (B5)。括弧を剥がしてから識別子を見る (B8b)。IdentifierName の検査を外す、bound の名前を出す (B12)。
Symbol の括弧を落とす (B5)。接頭辞を落とす (B6)。`#` を落とす (B7)。カンマ式や member も名付ける (B8)。key の変換を元の位置へ (B10)。文字列の key を実行時の命令で (B11)。

## §5. file と測定

| PR | file (いまの行数) |
|---|---|
| 1 | vm/shape.rs (198)、vm/init.rs (898)、vm/ops.rs (936)、vm/shape_ops.rs (925)、vm/value.rs (934)、vm/natives_function.rs (288)、vm/interpreter_call.rs (670)、vm/dispatch_objects.rs (468)、vm/gc/tests.rs (674)、bytecode/compiled.rs (251)、bytecode/disasm.rs (290)、compiler/function.rs (904)、compiler/mod.rs (360)、compiler/expr_function.rs (390)、compiler/expr_class.rs (589)、vm/tests/tests_array_length.rs (537、`CompiledFunction` の `name` を読む)、§4 の試験の file、vm/tests/mod.rs (262) |
| 2 | compiler/named_evaluation.rs (NEW)、compiler/mod.rs、compiler/expr.rs (401)、compiler/expr_function.rs、compiler/expr_class.rs、compiler/expr_class_field.rs (381)、compiler/expr_object.rs (123)、compiler/expr_assign.rs (596)、compiler/stmt.rs (554)、compiler/stmt_loop.rs (409)、compiler/stmt_destructure.rs (182、D2b の後は約 400)、lexer/ident.rs (396)、vm/natives_function.rs、bytecode/opcode.rs (808)、bytecode/disasm.rs、vm/dispatch.rs (1187)、vm/dispatch_objects.rs、vm/tests/tests_named_evaluation.rs (NEW)、vm/tests/tests_function_prototype.rs (458)、vm/tests/tests_string_complement.rs (928)、vm/tests/mod.rs |

1,000 行を越えるのは vm/dispatch.rs だけ。命令の平らな表で、変わるのは operand を読む 1 行なので分割しない。vm/ops.rs は `create_closure` の中身を減らすので、越えない見込み。
PR 1 の commit: 赤の試験 → 確保を減らす (§1.7) → shape と property → bind。PR 2 の commit: `compile_declarators` にまとめる (命令は同じ) → 名前 → toString。文書: PR 1 が台帳の umbrella の行を子 2 つの行に替え、PR 2 が自分の行を閉じる。

**測定** (main と head を交互に 7 回、最小値の比。各 PR で): loop の中で `()=>1`、`()=>k` (捕捉あり)、`function(){}`、`function g(){}`、`class{}`、method 3 つの class、static の要素 1 つの class、`{m(){}}`、`{[k](){}}` (PR 2)。1 MB の source の compile と登録。
関数を多く作る普通の形も 1 行ずつ PR に書く: `array.map(x => x + 1)` を 100 万回、class を 1,000 個定義する script の登録と実行。
closure 1 つあたりの bytes (`size_of` と slot の容量)。closure を作る loop は全部 1.05 以内。計算 key の method は名前の組み立てが増えるので、越えたら着地の前に driver に上げる。compile の時間は値を書く。

**PR 1 の実装で違ったこと** (本文は 51a3f1f27 の code を読んで書いた):
- 関数と呼び出しの型は `vm/value.rs` が 1,000 行を越えたので、先の commit で `vm/function_types.rs` に移した。`FunctionObject` はそこにある。
- shape の slot を 1 回で埋めるのは `define_with_precomputed_shape` (vm/shape_ops.rs) で、engine feature の gate を外した。関数の object は空で作り、同じ所で埋める。
- 共有の属性 `PropertyAttrs::READONLY_CONFIGURABLE` を足し、shape、`set_function_name`、`bind` が使う。
- 書き換えた試験は §4 の一覧のほかに 1 つ: `known_deviation_no_name_property` (vm/tests/tests_function_expression_name.rs) は `name` が無いことを固定していたので、自分の名前を期待する形にした。

## §6. 台帳の証拠の行き先

- **PR 1**: own の `length` / `name` が無い、`f(a, b = 0, ...c)`、`g(a, ...r)`、`f.name` (A1、A2)。無名の own の "" (A3)。`bind` の代わりの値と `param_count` (A10、A1)。
- **PR 2**: `const f = () => {}`、`{m: function(){}}`、`const {q = …}`、`s = function(){}` (B1〜B4b)。Symbol の key と `get x` (B5、B6)。`#m` の名前 (B7)。`this.#m.name` を JS で読む試験は umbrella 5 の子。
