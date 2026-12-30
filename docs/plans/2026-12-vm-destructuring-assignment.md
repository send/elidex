# VM P4 行 0bc — 分割代入 (`[a, b] = [b, a]`、`({x} = o)`、`for (o.x of c)`)

2026-12-24、51a3f1f27 (main) の code を読んで書いた。path は、docs と `.claude` で始まるもの以外は crates/script/elidex-js/src 相対。cargo は動かしていない。
「実測」は main より少し古い実行 file (`__proto__` を扱う #1221 が無い) で確かめたこと、「読み」は code から導いたこと。仕様は `.claude/tools/webref` で今日引き、step は a/i/1 の書き方で書く。
親: `2026-07-vm-p4-slice-plan.md` の行 0bc (umbrella)。この文書は、代入の pattern に要る分だけ、その末端の子を導く。slot は `#11-vm-assignment-target-completeness`。

**子と順**: 3m (`2026-12-vm-super-properties.md` §1.5) → **D1** → **D2a** → **D2b** → 関数の `length` / `name` の計画の PR 2。D1、D2a、D2b は続けて出し、間に GDI の PR 以外を挟まない。
code gate は D2b で 1 回だけ。D1 と D2a は PM が差分を読む。D1 より先に、`catch` の引数の PR (branch vm-catch-pattern-parameter) も着く。

| 子 | 1 行 | 技術の前提 | 節 |
|---|---|---|---|
| D1 | 単純な target への書きを 1 つにする。代入・複合・論理と、`for` の in / of / await の頭の member と括弧 | 3m | §1.1 |
| D2a | 宣言の pattern の lowering を 1 つに書き直す。VM の命令と、宣言に残る欠陥 K1〜K3 | operand stack の試験 (#1224、着地済み) | §1.2〜§1.4 |
| D2b | 代入の木を同じ lowering に通す。式と `for` の頭の分割代入 | D1、D2a、`2026-12-vm-cover-initialized-name.md` の PR (`[{x = 1}] = a` が今は構文エラー) | §1.2〜§1.5 |

**D1 が使う 3m の部品は main にある** (compiler/expr_member.rs): `peel_paren`、`compile_member_key`、`compile_member_ref`、`MemberRef` (`emit_get` を含む)。D1 の着手までに main は他にも変わった: global の名前への代入は reference を持ち (`emit_reference_for_store` が `StoreVia` を返し、論理代入の置き場に `GlobalRef` がある)、pattern の `catch` と文法の表 (parser/grammar_tests) も入った。以下の §0 は 51a3f1f27 の記録。

## §0. いまの状態

- `compile_assignment` (compiler/expr_assign.rs) は `ExprKind::Array` / `ExprKind::Object` の target を「未対応」の TypeError にする (実測)。parser は `AssignTarget::Simple` だけを作り、`AssignTarget::Pattern` を作る所は無い (読み)。
- `compile_forin_left_binding` (compiler/stmt_loop.rs) は識別子でない頭を全部同じ TypeError にする。`(a) = 5` と `(o.x) = 5` も同じ (実測)。
- `for (eval of c)`、`for (arguments in o)` が通る (実測)。`for` の頭の 2 つの検査 (parser/control_flow.rs) は `is_valid_assign_target` だけを呼び、`eval` / `arguments` も見る `validate_assign_target` を呼ばない。
- 宣言の形は `compile_destructure_pattern` (compiler/stmt_destructure.rs) が動かす。行 0bc の「使い切らない iterator を閉じない」は直っている (実測: 正常な終わり、既定値の throw、使い切った後、generator の `return()`)。iterator record が `done` を持ち、要素は例外 handler の中で動く。rest の `Op::IteratorRest` も最後まで読み、閉じない (実測)。
- 宣言の形に残る欠陥 (実測):

| # | 形 | 今 | 仕様 | 直す所 |
|---|---|---|---|---|
| K1 | `const {} = null`、`let {...r} = null` | 何も起きない | TypeError (§8.6.2 `BindingPattern : ObjectBindingPattern` step 1) | D2a |
| K2 | `let {[f()]: y} = null` | `f` が走ってから TypeError | `f` より先に TypeError (同上) | D2a |
| K3 | `let [,] = it` | `next` の結果の `value` を読む | `done` だけを読む (§13.15.5.5 の Elision は IteratorStep) | D2a |
| K4 | `catch ({x})`、`catch ([a])` | 名前が undefined のまま | 初期化する (§14.15.2 step 5) | branch vm-catch-pattern-parameter の PR。以後はほかの呼ぶ側と同じく `compile_destructure_pattern` を通る |

## §1. 設計

**ECS**: 状態は frame の operand と local、既にある iterator record (heap の object) だけで、entity ごとの状態も表も作らない。DOM の object への書きは普通の代入と同じ `Op::SetProp` / `Op::SetElem` を通るので、script と ECS の境界は変わらない。

### §1.1 D1: 単純な target への書きは 1 つ

3m-S の書きの半分をここへ移す。3m-S が ToNumeric を待つのは更新 (`++` / `--`) だけで、代入は待たない。

| 部品 | 形 | 中身 |
|---|---|---|
| `MemberRef::emit_get_keep` (NEW)、`MemberRef::emit_set` (NEW)、`MemberRef::ref_slots` (NEW) | 3m-S の設計のまま | `Op::GetElemRef` か `Dup; GetProp`、`Op::SetElem` か `Op::SetProp`、2 か 1 |
| `AssignRef` (NEW、compiler/expr_assign.rs) | `Name { atom, via: StoreVia }` / `Member(MemberRef)` | 評価した代入先。`LogicalStore` を置き換える。`ref_slots` (0、global の reference は 1、member はその数)、`load_keep` (古い値を読み、reference は残す) |
| `compile_assign_ref` (NEW) | `[ -- ref...]`、`Option<AssignRef>` を返す | `peel_paren` の後、識別子は `emit_reference_for_store` を通り (global の名前は reference を積む)、member は `unsupported_member_target` を見てから `compile_member_ref`。`None` は「未対応を投げる命令を出した」 |
| `AssignRef::store` (NEW) | `[ref... value -- value]` | `compile_store_via` (NEW、`Store::Assign`) か `emit_set`。`compile_store_via` は名前の store と global の reference への store を選ぶ唯一の所で、`var` の宣言 (stmt.rs、stmt_destructure.rs) も呼ぶ |

- 呼ぶ側は `compile_assignment` (`=`、複合、論理) と `compile_forin_left_binding`。`compile_member_assignment` は消える。
- `for` の頭は値を先に得て、target を反復ごとに評価する (§14.7.5.7 step 8.g.ii.1)。member の時だけ値を隠れ local に置く: `SetLocal v; Pop; ref; GetLocal v; store; Pop`。識別子の頭は今のまま、pattern の頭は D2b まで「未対応」のまま。
- **頭の検査**: parser/control_flow.rs の 2 か所は `validate_assign_target` を呼ぶ。検査は `=` と頭で 1 つになり、`eval` / `arguments` は括弧を通しても構文エラー (§14.7.5.1、§8.6.4)。
- `this.#p` は今と同じ「未対応」の TypeError。`#11-vm-class-private-fields` が `emit_set` の `Private` の枝を書けば、代入・頭・pattern が同時に動く。`super.x` も同じで、3d が枝を足す。 (更新: field は private fields の PR で動く。private setter は private methods の PR で動く。setter の無い private の名前への書きは、仕様どおり TypeError。)
- **3m-S に残るもの**: `compile_update_expr` を `MemberRef` に載せることと、更新の括弧付きの target。更新の融合命令 (`Op::IncProp` など) は読みと書きで 1 命令なので、`Op::SetProp` / `Op::SetElem` を出す所は D1 の後 `emit_set` だけになる。行 0bb からは `(x) = 1`、`(x) += 1`、`(x) ??= 1` を外す (`(x)++` と `typeof (missingName)` は残る)。

### §1.2 木は 2 つ、lowering は 1 つ (D2a、D2b)

宣言は `Pattern`、代入は式のまま。木を開く部品は compiler/pattern_node.rs、命令を出す部品は compiler/stmt_destructure.rs。scope 解析は代入の target を式として辿り、捕捉の記録もそこで取る (branch vm-close-local-captured-only) ので、代入を `Pattern` に作り直さない。

| 子 | 部品 (全部 NEW) | 中身 |
|---|---|---|
| D2a | `compile_pattern` | `[value -- ]`。`Array` と `Object` の 2 つの枝だけ。D2b からは開いた木 (`Opened`) を受ける |
| D2a | `compile_pattern_element` | §1.3 の段を書く唯一の所。配列の要素、配列の rest、property、object の rest の 4 つが呼び、値の出し方だけを渡す |
| D2b | `PatternNode` | `Binding(NodeId<Pattern>, VarKind)` / `Assign(NodeId<Expr>)`。要素の入力がこれに替わる。`split_default` が既定値を外す |
| D2b | `PatternNode::open` | 1 段だけ開いて `Opened` を返す。`Opened` は `Name { atom, span, store }` / `Member(NodeId<Expr>)` / `Array { elements, rest }` / `Object { properties, rest }`。不正な木はここで compile エラー (§1.5) |
| D2b | `HeldTarget` | 段 1 で評価した target。`AssignRef` と、その operand を置いた隠れ local。宣言の global の名前と代入の全部の target が同じ形を使う |

- D2a: `compile_destructure_pattern` は入口として残り、呼ぶ側 (宣言、引数、`for` の頭、catch) は変わらない。既定値の 2 つの写し (`ArrayPatternElement` の `default` と `PatternKind::Assign`) は 1 つになる。代入の木はまだ「未対応」のまま。
- D2b: `AssignTarget` は 1 種類しか残らないので型ごと消し、`ExprKind::Assignment` の `left` は `NodeId<Expr>` にする。`PatternKind::Expression` も消す (cover の PR の後は誤りの時しか作られない)。
- **括弧の有無を落とさない**: `Opened` と `AssignRef` の `Name` は括弧を剥がした後の形なので、`compile_pattern_element` の段 3 は開く前の `PatternNode` を、`compile_assignment` は元の `left` を手元に残す。関数の `name` の PR はそれを見て、括弧の無い識別子だけ名付ける (`[(s) = function(){}] = []` の名前は "")。

### §1.3 1 つの要素の順序

§13.15.5.5 / §13.15.5.6 の AssignmentElement をそのまま 4 段にする。宣言の側 (§8.6.3、§14.3.3.1〜§14.3.3.3) は段 1 が何も出さないだけで、残りは同じ。

段 1: target が pattern でなければ評価する。member は base と key (key はまだ変換しない。§13.3.3 step 3)、global の名前は `Op::ResolveGlobal` の reference、ほかの名前は何も出さない。積んだ operand は 1 つずつ隠れ local に移すので、stack は段 1 の前に戻る。段 2: 値を得る (iterator の 1 歩、残り全部、property の読み、残りの写し)。
段 3: 値が undefined なら既定値。段 4: 入れ子の pattern なら `compile_pattern`、ほかは operand を値の下に戻して `AssignRef::store`。最後に値を捨てる。
`rec` は iterator record、`src` は分ける値。段 2 の命令は target の種類によらず同じ。

| 所 | 段 2 |
|---|---|
| 配列の要素 | `[rec]` `IteratorNext; Pop` → `[rec v]` |
| 配列の rest | `[rec]` `IteratorRest` → `[rec a]` |
| hole | `[rec]` `IteratorSkip` → `[rec]` |
| 固定の名前 | `[src]` `Dup;` 段 1 `GetProp` → `[src v]` |
| 計算 key | `[src]` `Dup; key; ToPropertyKey;` 段 1 `GetElem` → `[src v]` |
| object の rest | `[src]` `Dup; CreateObject; Swap; 除く key; SpreadObject` → `[src o]` |

| operand の数 | 段 1 の後 | 段 4 で戻す |
|---|---|---|
| 0 (global でない名前) | — | — |
| 1 (global の名前、`o.x`) | `SetLocal t; Pop` | `GetLocal t; Swap` |
| 2 (`o[k]`) | `SetLocal key; Pop; SetLocal base; Pop` | `SetLocal v; Pop; GetLocal base; GetLocal key; GetLocal v` |

- **key の変換**: 分ける側の計算 key は、評価したその場で変換する (§13.2.5.5 `ComputedPropertyName` step 3)。target の側の key は書く時 (§6.2.5.6 step 3.c)。「固定の名前」は `compile_property_key` が定数を返す識別子と文字列の key。数値と BigInt の key (`{0: a}`) は「計算 key」の行を通る。
- **隠れ local**: operand の slot は target 1 つごとに取り、ほかの要素とも、入れ子や key の中の pattern とも共有しない。変換した key の slot は計算 key 1 つに 1 つで、object の rest がある時だけ取り、rest の「除く key」がそれを読む。
  slot は frame の一部なので generator の中断を越えて残り、関数が終わるか次に同じ所を通るまで最後の値を持つ。番号は u16 で、足りなければ `reserve_slot` が `ResourceLimit` の compile エラーにする。
- **未対応の member** (`this.#p`、`super.x`): `compile_assign_ref` が throw を出しているので、段 2 が使うはずの写しと key を捨てる命令だけを出し、段 2 以降は出さない。
- **式の値は右辺** (D2b): 右辺を compile して `Dup`、`compile_pattern` が写しを消費する。`for` の頭は `Dup` しない。
- **深い operand を読む命令は足さない**。隠れ local は宣言の global の名前、`for`-of の record、for-await の値、object の rest の key で既に使っている方法で、generator の中断でも frame ごと残る。

### §1.4 閉じ方と VM の命令 (D2a)

配列の枝: `GetIterator; PushExceptionHandler; 要素と rest; PopExceptionHandler; emit_iterator_cleanup; IteratorClose`。`[]` は handler を出さない。
rest も handler の中に入れる。rest の target の評価が throw した時は `done` が false なので閉じ、読み始めた後は `done` なので閉じない。印は record だけが持ち、compiler は「閉じるか」を判断しない。

| 命令 | stack | 変更 |
|---|---|---|
| `Op::IteratorRest` | `[record -- record array]` | record を残し、読む前に `done` にする。§13.15.5.5 の AssignmentRestElement step 4 は正常でも throw でも `[[Done]]` を true にして終わる。VM の上限の誤りは `collect_remaining` が自分で閉じるので、二重に閉じない |
| `Op::IteratorSkip` (NEW) | `[record -- record]` | IteratorStep (§7.4.9)。`done` なら何もしない。使い切った時と、`next` の throw・object でない結果・`done` の getter の throw では `done` にする。`value` は読まない |
| `Op::RequireObjectCoercible` (NEW) | `[value -- value]` | null と undefined で TypeError |

- `done` の検査と印付けは `op_iterator_next` と共有する: `step_record` (NEW、vm/dispatch_iter.rs) が「`value` を読むか」を引数に取り、2 つの命令はこれを呼ぶだけ。その中の 1 歩も 1 つで、`iter_next_with_method` (vm/ops.rs) の本体を同じ引数を取る `iter_step_with_method` (NEW) に移す。`iter_next_with_method` のほかの呼び出し元は変わらない。
- `Op::RequireObjectCoercible` を省くのは、最初の property が固定の名前で、その target が段 1 で何も出さない時だけ (global でない名前か、入れ子の pattern)。宣言と代入で同じ規則なので、script の `var {x} = o` には付く (検査は §13.15.5.2 と §8.6.2 の step 1 で、target より先)。省く形では最初の `GetProp` が同じ TypeError を投げるので、`let {x} = o` の命令は変わらない。
- 使う所の無い命令 `Op::DestructureProp`、`Op::DestructureElem`、`Op::ObjectRest`、`Op::DefaultIfUndefined` は消す。

### §1.5 不正な木が compiler に来た時 (D2b)

parser は `=` の左の一番外しか見ないので、中の不正な target は compiler まで来る (実測)。compile される code の中の物には `PatternNode::open` が `CompileErrorKind::Syntax` を返し、script 全体が走らない (早期エラーと同じ見え方)。今の実行時の TypeError からの変更。
compile されない code の中の物は拒まれない: 後の同名の宣言に置き換わる関数 (`function f(){ [1] = [] } function f(){} 42`) と、未対応の target の既定値 (`class C { #p; m(){ [this.#p = ([1] = [])] = [] } } 42`) は、どちらも 42 になる (仕様に対する欠陥、受け手は `#11-vm-parser-early-error-completeness`)。

| 誤り | 仕様 |
|---|---|
| 識別子・member・pattern のどれでもない式 (呼び出し、`[a?.b]`、`[1]` など)、`eval` と `arguments`、括弧付きの pattern `[({a})]`、`=` 以外の代入や括弧付きの代入 `[(a = 1)]` | §13.15.5.1、§8.6.4 |
| object の rest が pattern (`{...{a}}`) | §13.15.5.1 |
| 最後でない rest、既定値の付いた rest、method・getter・setter・private 名の property、`PatternKind::Error` (今は黙って値を捨てる) | §13.15.5 の文法 |

- **正しい形**: 識別子と member の括弧 (`[(a)]`、`[...(a)]`、`({...(o.x)} = src)`)、`__proto__` の重複 (`open` は literal の prototype の印を見ない)。
- **compiler から見えないもの**: parser が印を残さない形で、正しい形と同じに動く。最後の comma (`[...a,]`、`{...r,}`)、落とした接頭辞 (`{get a: b}`、`{async a: b}`、`{*a: b}`、`{get a}`)、予約語 (`{if}`)。受け手は `#11-vm-parser-early-error-completeness` で、これらはその証拠になる。

## §2. 同時に守ること

- **I1 順序**: §1.3 の 4 段。**I2 閉じ方**: `done` でない record だけを 1 回閉じ、元の throw を保つ。**I3 stack**: 式は値を 1 つだけ残し、handler が戻す深さは自分の `[… rec]`。
- **I4 GC**: script が走る間に要る値は operand stack か隠れ local にある。**I5 一つの形**: iterator の手順と member の書きは 1 か所。**I6 束縛**: 書く先の slot、捕捉、TDZ は式の代入と同じ。

| 組 | 交点 | 組 | 交点 |
|---|---|---|---|
| I1×I2 | target の評価は 1 歩より前でも handler の中。`[f().x] = it` の `f` が throw すれば閉じ、`next` が throw すれば閉じない | I2×I6 | `const` への書きと、入れ子の先の誤りも「要素の中の throw」で、特別扱いは無い |
| I1×I3 | base と key は評価の間だけ record の上に載り、すぐ隠れ local に移る。throw なら handler が `[… rec]` まで切り、正常なら段 4 で値の下に戻して `emit_set` が消費する | I3×I4 | generator は operand、local、handler を一緒に保存し、handler の深さは frame 相対になる (vm/natives_generator.rs)。`[o[yield]] = it` の再開後も同じ形。`[f().x = yield] = it` の base は local として残る |
| I1×I4 | base と key は `next()` や getter の間、隠れ local にある。frame の一部なので根になる | I3×I5 | 4 つの所が target によらず同じ `[… 1 段分 v]` で終わるので、釣り合いは 1 か所で決まる |
| I1×I5 | 段を書くのは `compile_pattern_element` だけ。宣言は段 1 が空になるだけで順序が変わらない | I3×I6 | 隠れ local は名前を持たず、捕捉も `CloseLocal` もされない |
| I1×I6 | `const` と TDZ の誤りは値を得た後の段 4 で出る。識別子の解決 (ResolveBinding) は、local・捕捉・lexical の束縛では観測されない。global の名前では観測される (下) | I4×I5 | `Op::SetElem` と `Op::SetProp` は、object の key の変換と setter の間、object・key・値を stack に置く (`set_element`、`call_dispatch`)。根の無いのは特別な値の変換だけで、普通の代入と同じ窓 (§3.1) |
| I2×I3 | 正常な閉じは自分の handler を外した後。閉じの throw は外側の pattern か loop の handler へ行き、そこで外側を閉じる | I4×I6 | 捕捉した束縛への書きは upvalue 経由で、値は `Pop` まで stack にある |
| I2×I4 | 閉じる間、record は `op_iterator_close` が stack に残し、元の throw は `IteratorCloseThrow` の下にある | I5×I6 | 識別子の書きは宣言も代入も `compile_store_via`。違いは `Store` と `StoreVia` だけ |
| I2×I5 | 閉じる命令は配列の枝の終わりと `emit_iterator_cleanup` だけ。rest 用の別の道は無い |  |  |

**global の名前**: 段 1 が `Op::ResolveGlobal` で解決し、reference を隠れ local に置いて `Op::SetGlobalRef` で書く。`next()`、getter、既定値の中で現れた名前は、解決の時に無かったので ReferenceError になる (§13.15.5.5 AssignmentElement step 1.a、§6.2.5.6 step 2.a)。
配列の pattern なら iterator を 1 回閉じる。解決は script を走らせないので、`Op::RequireObjectCoercible` との前後は観測できない。解決と書きの間に現れた `let` の扱いは `set_global_binding` が決め、pattern に別の道は無い。
**try / finally と body の終わり**: pattern の中に文は無いので、`break` や `return` がこの handler を越えることは無く、`Region` は足さない。越えるのは throw と generator の `return()` だけで、後者は `emit_iterator_cleanup` の `EndFinally` が外の finally へ渡す。body の終わりに frame に local 以外が残らない、という debug assertion (#1224) はそのまま成り立つ。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §13.15.2 Runtime Semantics: Evaluation | `=` 1–6 | 識別子、member、括弧 (D1)。pattern、値は右辺 (D2b) | `compile_assignment` | ✓ (1.c の名前は別 PR) | yes |
| ECMA-262 §13.2.9.2 Runtime Semantics: Evaluation | ParenthesizedExpression 1 | Reference を保つ | `compile_assign_ref` (NEW) (D1) | ✓ | yes |
| ECMA-262 §6.2.5.6 PutValue | 2.a、3、6 | 未宣言、member、束縛 | `AssignRef::store` (NEW) (D1) | private は別 slot、global の解決の時点は 1b-R | yes |
| ECMA-262 §13.3.3 EvaluatePropertyAccessWithExpressionKey | 1–4 | key の変換は書きの時 | `compile_assign_ref` (NEW) (D1) | ✓ | yes |
| ECMA-262 §14.7.5.1 Static Semantics: Early Errors | 頭の LeftHandSideExpression の 2 項 | `eval` / `arguments`、括弧 (D1)。中の pattern (D2b) | parser/control_flow.rs の 2 か所 | ✓ | yes |
| ECMA-262 §8.6.4 Static Semantics: AssignmentTargetType | invalid を返す production | 識別子、括弧、optional chain、呼び出し、literal | `validate_assign_target` (D1)、`PatternNode::open` (NEW) (D2b) | ✓ | yes |
| ECMA-262 §14.7.5.7 ForIn/OfBodyEvaluation | 8.e、8.g.i、8.g.ii、8.i | 空、pattern の頭 (D2b)、単純な頭 (D1)、throw の時の閉じ (in / of / await) | `compile_forin_left_binding` | ✓ | yes |
| ECMA-262 §7.4.15 AsyncIteratorClose | 3–8 | `for await` の頭の throw (§14.7.5.7 step 8.i.v) | for-await の cleanup (変えない) | ✓ | yes |
| ECMA-262 §13.15.5.2 Runtime Semantics: DestructuringAssignmentEvaluation | object の 4 つと配列の 5 つの production | object: step 1、空、property、rest、両方。配列: `[]`、hole、rest、要素、混合 | `compile_pattern` (NEW)、`Op::RequireObjectCoercible` (NEW) (D2a の形を D2b が使う) | ✓ | yes |
| ECMA-262 §13.15.5.3 Runtime Semantics: PropertyDestructuringAssignmentEvaluation | 3 production (列、`{x}`、`{k: t}`) | `{x}`、`{x = d}`、`{k: t}`、左から順 | 同上 (D2b) | ✓ (名前は別 PR) | yes |
| ECMA-262 §13.2.5.5 Runtime Semantics: Evaluation | ComputedPropertyName 1–3 | 分ける側の計算 key。target より先に変換 | `compile_pattern` (NEW) (D2a) | ✓ | yes |
| ECMA-262 §13.15.5.4 Runtime Semantics: RestDestructuringAssignmentEvaluation | 1–4 | target が先、写しが後 | `compile_pattern_element` (NEW) (D2b) | primitive の写しは別 slot | yes |
| ECMA-262 §13.15.5.5 Runtime Semantics: IteratorDestructuringAssignmentEvaluation | 要素の列の 4 production、Elision の 2 production、AssignmentElement 1–6、AssignmentRestElement 1–7 | member、pattern、既定値、`done` の後、hole、rest | 同上、`Op::IteratorSkip` (NEW)、`Op::IteratorRest` (Elision は D2a から) | ✓ | yes |
| ECMA-262 §13.15.5.6 Runtime Semantics: KeyedDestructuringAssignmentEvaluation | 1–6 | target → GetV → 既定値 → 書き | `compile_pattern_element` (NEW) (D2b) | ✓ | yes |
| ECMA-262 §8.6.2 Runtime Semantics: BindingInitialization | BindingPattern の 2 production | 宣言、引数、catch (K1、K2) | `compile_pattern` (NEW) (D2a) | ✓ | yes |
| ECMA-262 §8.6.3 Runtime Semantics: IteratorBindingInitialization | 要素、Elision、rest | K3、識別子と入れ子 | 同上 (D2a) | ✓ | yes |
| ECMA-262 §14.3.3.1 Runtime Semantics: PropertyBindingInitialization | 3 production | 列、`{x}`、`{k: t}` | 同上 (D2a) | ✓ | yes |
| ECMA-262 §14.3.3.2 Runtime Semantics: RestBindingInitialization | 1–5 | 除く key | `compile_pattern_element` (NEW) (D2a) | primitive の写しは別 slot | yes |
| ECMA-262 §14.3.3.3 Runtime Semantics: KeyedBindingInitialization | 2 production | 既定値、入れ子 | 同上 (D2a) | ✓ (名前は別 PR) | yes |
| ECMA-262 §7.4.9 IteratorStep | 1–6 | 使い切り、throw、続き | `step_record` (NEW) (D2a) | ✓ | yes |
| ECMA-262 §7.4.11 IteratorClose | 3–8 | 正常、throw、`return` が無い | `Op::IteratorClose`、`emit_iterator_cleanup` (変えない) | ✓ | yes |
| ECMA-262 §13.15.5.1 Static Semantics: Early Errors | 3 production、4 項 | §1.5 の一覧 | `PatternNode::open` (NEW) (D2b) | parser が落とす形は §1.5 の slot | yes |

**Breadth**: K=1、M=22。**Split decision**: 3 つの PR に分ける。D1 は VM を触らず、D2a は宣言の木だけで閉じ、D2b は VM を触らずに 2 つを合わせる。

### §3.1 User-input touch audit
新しい 2 命令と `Op::IteratorRest` に来る値は script のもの。record は compiler だけが作り、script からは届かない。operand の根が無い窓は、値そのものの変換が script を走らせる特別な書きだけに残る: typed array の要素の `valueOf`、配列の `.length`、`dataset` / `Storage`、primitive の base と object の key。普通の代入と同じ窓で、受け手は `#11-vm-operand-rooting-by-construction`。

## §4. 試験

`it(…)` は `iter`、`next`、`ret` を記録する iterator、`t('a')` は `a` を記録して setter `x` が `a=値` を記録する object を返す。`k` は変換で `K` を記録して `x` になる key。値が合うことに加えて記録の全体を比べる。「赤」はその PR の base で落ちるもの。
**D1** (vm/tests/tests_assignment_targets.rs、NEW)

| # | 中身と期待 | 仕様 | 今 |
|---|---|---|---|
| A1 | `(a) = 5`、`((o.x)) = 5`、`(o[k]) += 1`、`(a) ??= 1`、`(o.x) \|\|= 1` が書く。key の `toString` は 1 回。`(o[k]) = f()` は `f` が `K` より先 | §13.2.9.2、§13.15.2 | 赤 |
| A2 | `for (o.x of [1, 2])`、`for (o[k] in {a: 1})`、`for ((a) of c)`、`for await (o.x of c)` の最後の値は 2、`"a"`、最後の値。generator の `for (o[yield] of c)` は再開後の key に書く | §14.7.5.7 step 8.g.ii | 赤 |
| A3 | `for (t('a')[k] of it(1, 2))`: `iter,next,a,K,a=1,next,a,K,a=2,next`。空の iterator なら target を評価しない | 同 8.f、8.g.ii.1。空は 8.e | 赤 |
| A4 | A3 で base か setter が throw: `ret` 1 回、元の誤り。for-in は閉じない。for-await は閉じの await を待ち、`return()` が reject しても元の誤り | 同 8.i、§7.4.11、§7.4.15 step 4.d・5 | 赤 |
| A5 | 括弧の無い代入・複合・論理の命令の列が base と同じ (論理は property の cache の番号だけ違ってよい)。`for (this.#p of c)`、`for (super.x of c)` は今の「未対応」の文言 (`#p` の field は private fields の PR から、setter は private methods の PR から動く)。空なら投げない | — | 対照 |
| A6 | `for (eval of c)`、`for ((eval) of c)`、`for (arguments in o)`、`for await (eval of c)` は構文エラー | §14.7.5.1、§8.6.4 | 赤 |

**D2a** (vm/tests/tests_destructuring_declaration.rs、NEW。どの行も宣言と引数の両方の形)

| # | 中身と期待 | 仕様 | 今 |
|---|---|---|---|
| P1 | null と undefined を `{}`、`{...r}`、`{[f()]: a}`、`{0: a}` に分ける: TypeError、`f` は走らない。`catch ({})` も。`{}` と `1` を `{}` に分けるのは通る | §8.6.2、§13.2.5.5 | 赤 |
| P2 | hole は `done` だけを読む: `[,]`、`[a, , b]`、`[, ...r]`、`[a, , ...r]`。`[a,]` は `next` 1 回、`[a,,]` は 2 回 | §13.15.5.5 Elision | 赤 |
| P3 | 空の iterator に `[,]` と `[,,a]`、`it()` に `[a, , b]`: `iter,next` だけ。hole の `next` の throw、`done` の throw、object でない結果: `ret` 0 回 | §7.4.9、§13.15.5.2 | 対照 |
| P4 | 閉じ方: `[a]`、`[]` は `ret` 1 回、使い切りと `[...r]` は 0 回。`return` が undefined / null なら何もしない。その getter の throw は正常な閉じなら出て、throw の閉じなら捨てる。要素の既定値の throw は 1 回、`[...[a = f()]]` の `f` の throw は 0 回。入れ子は内側、外側の順 | §7.4.11、§8.6.3 | 対照 |
| P5 | generator の `[a = yield 1]` と `[...[a = yield 1]]` で `return(9)`、`throw(e)`: 前者は `ret` 1 回、後者は 0 回 | §7.4.11 | 対照 |
| P6 | `let {[k1]: a, [k2]: b, c: d, ...r} = src`: `r` に 3 つとも無く、key の変換は 1 回ずつ | §14.3.3.1、§14.3.3.2 | 対照 |
| P7 | 割り当てごとに GC を走らせ、`[, {x: [y = f()]}, ...[z]]` を新しい object だけで分ける | — | 対照 |
| B1 | `let [a, b] = c`、`let {x, y: {z = 1}} = o`、同じ形の引数の命令の列が base と同じ | — | 対照 |

**D2b** (NEW: V1、V2、V4、H は vm/tests/tests_destructuring_assignment.rs、V3、V3b、R、E は vm/tests/tests_destructuring_refusal.rs、O、C、G は vm/tests/tests_destructuring_order.rs)

| # | 中身と期待 | 仕様 | 今 |
|---|---|---|---|
| V1 | 交換 `[a, b] = [b, a]`。`let`、`var`、global、捕捉した変数、`o.x`、`o[k]`、`(a)`、入れ子、hole、`[...o.x] = a`、`[...(a)] = b`、`({...(o.x)} = src)`、`[...[a, b]] = c`、`({a: {b: [c]}} = o)`、`({0: a, 'b c': b, __proto__: p} = o)`、`({__proto__: a, '__proto__': b} = o)` の値。既定値は undefined で使い、null と 0 では評価もしない | §13.15.5.5、§13.15.5.6 | 赤 |
| V2 | 式の値は右辺と同じ object。`[a] = [b] = c`、`x = ({a} = o)`、arrow の本体 `() => [a] = b`、`[` の中と `=` の後の改行 | §13.15.2 step 6 | 赤 |
| V3 | `const` への書きは TypeError、TDZ と未宣言は ReferenceError、どれも `ret` 1 回。rest の `[...c] = it` は `c` が `const` でも未宣言でも `ret` 0 回。`next()`、getter、既定値、rest の写しが作った名前は未宣言のまま。`[this.#p] = a` は「未対応」で `ret` 1 回 (`#p` の field は private fields の PR から、setter は private methods の PR から動く) | §6.2.5.6 | 赤 |
| V3b | `#11-vm-const-assignment-runtime-throw` (#1072 で close) から受け取った組。代入 `[x] = [2]`、`({a: x} = {a: 2})`、`[...x] = [2]` を、`x` と同じ関数の中と、`x` を捕まえた closure の中 (1 段と 2 段) で書く。`const x = 1` なら TypeError で `x` は 1 のまま、`let x = 1` なら throw せず `x` は順に 2、2、`[2]`。今は `let` でも「未対応」の TypeError なので、`const` の行だけでは緑になってしまう。必ず `let` と組にする | §9.1.1.1.5 SetMutableBinding step 5 | `let` の行が赤 |
| V4 | `({[j]: o.x, [k]: o.y, a: o.z, ...r} = src)`: `r` に 3 つとも無い。`[[o.x], o.y] = [[1], 2]`、`({a: {b: o.x}, c: o.y} = src)`、`[o[([q.x] = i2, 'k')], o.z] = i1` の値。400 個の member の target (入れ子を含む) を、普通の関数と、最後の値で中断する generator で書く | §13.15.5.3〜§13.15.5.6 | 赤 |
| R1 | `({} = null)`、`({...r} = undefined)`、`({[f()]: a} = null)`、`({x: t('a').x} = null)`、`[t('a').x] = null`: TypeError、`f` も `t` も走らない。`({} = {})` と `({} = 1)` は通る (今の「未対応」の TypeError で緑にならないための組) | §13.15.5.2 step 1 | 赤 |
| O1 | `[t('a').x, t('b')[k]] = it(1, 2)`: `iter,a,next,a=1,b,next,K,b=2,ret`。右辺はこの全部より先 | §13.15.5.5 AssignmentElement | 赤 |
| O2 | `({[p]: t('a').x = d()} = src)`: `P,a,get,d,a=…` (`P` は key の変換) | §13.2.5.5、§13.15.5.6 | 赤 |
| O3 | `[...t('a').x] = it(1)`: `iter,a,next,next,a=1`、`ret` 無し。`({m, ...t('r').x} = src)`: `get m,r,get n,r=…` | §13.15.5.5、§13.15.5.4 | 赤 |
| O4 | P2 と P3 の代入の形。`[null.x] = it(1)` と `[null[k]] = it(1)`: `iter,next,ret` の後に TypeError、`K` は無い | §13.15.5.5 Elision、§6.2.5.6 step 3.a | 赤 |
| C1 | P4 の正常な形の代入。`return` の結果が object でなければ TypeError | §13.15.5.2、§7.4.11 | 赤 |
| C2 | base、key、key の変換、既定値、setter、入れ子の getter の throw: `ret` 1 回、元の誤り。`return()` の throw と、`return` の getter の throw は捨てる | §7.4.11 step 5 | 赤 |
| C3 | `next`、`done`、`value` の throw と object でない結果: `ret` 0 回。rest の途中の throw と、読み切った後の setter の throw も 0 回。rest の base の throw は 1 回、ただし `[a, ...f().x] = it()` のように先に使い切っていれば 0 回 | §7.4.10、§13.15.5.5 | 赤 |
| C4 | 入れ子 `[[a]] = outer`: 内側、外側の順に閉じる。内側の閉じの誤りは外側を閉じてから出る | §13.15.5.2 | 赤 |
| C5 | `it` は `it(1, undefined)`。`function* g() { [o[yield 1], b = yield 2] = it }`: 続ける、どちらの yield でも `return(9)` (`ret` 1 回、結果は 9 と done。閉じの誤りが勝つ) と `throw(e)` (`ret` 1 回、元の誤り)。async 関数の `await` も | §7.4.11 | 赤 |
| C6 | `try` / `finally` の中と finally の本体の中: `ret` が `finally` より先。catch して 1000 回回しても隣の値が動かない | §14.15.3 | 赤 |
| H1 | `for ([a, b] of m)`、`for ({x} of c)`、`for ({x = 1} of c)`、`for ([c] in {xy: 1})`、`for await ([a] of c)`。頭の中の throw は pattern の iterator、loop の iterator の順に閉じる | §14.7.5.7 step 8.g.i、8.i | 赤 |
| H2 | `for (let i = 0; i < 3; [i] = [i + 1]) fs.push(() => i)` は 0,1,2 | §14.7.4.3、§14.7.4.4 | 赤 |
| E1 | §1.5 の表の各形 (`[o?.x] = a`、`({a: o?.x} = b)`、`[...o?.x] = a`、頭の `for ([eval] of c)` を含む): compile エラーで、前の文も走らない。呼ばれない関数の中でも同じ | §13.15.5.1、§8.6.4、§13.15.5 | 赤 |
| S1 | vm/tests/tests_operand_stack.rs の `EVERY_KIND` に配列、object、rest、member、入れ子、既定値、空の pattern の代入を足す | — | 赤 |
| G1 | 割り当てごとに GC を走らせ、stack だけが持つ base、object の key、`next()` の新しい object を、member、rest、入れ子、既定値、`for` の頭で使う。setter と object の key の変換も入れる (§3.1 の 4 つだけ入れない)。`[f().x = yield 1] = it` の中断の間にも GC を走らせる | — | 赤 |

**変異 → 殺す行**
- **D1**: `for` の頭で target を値より先に / loop の外で評価する → A3。括弧を 1 重だけ剥がす、`compile_assign_ref` が key を先に変換する → A1。頭の検査を `is_valid_assign_target` に戻す → A6。
- **D2a**: `IteratorSkip` が `done` を見ない / 使い切りや throw で `done` にしない → P3。hole で `value` を読む → P2。`RequireObjectCoercible` を空の時だけ出す / 全く出さない → P1。`IteratorRest` が `done` にしない → P4、P5。終わりの `IteratorClose` を抜く / 常に `return` を呼ぶ → P4。cleanup の `return` 側を抜く → P5。`p` を pattern に 1 つにする → P6。
- **D2b**: 段 1 と 2 を入れ替える (配列、property、2 つの rest) → O1、O2、O3。rest を handler の外に出す → C3 の rest の base。target の評価を handler の外に出す → C2。2 つの slot を逆の順に戻す → V1。slot を要素の間や入れ子で共有する → V4。右辺の `Dup` を抜く → S1、V2。member の target で除く key を記録しない → V4。`RequireObjectCoercible` を key だけで省く → R1 (global の名前では観測できない、§2)。`const` へ書く → V3、V3b。§1.5 の検査を 1 つずつ抜く → E1。

**今ある試験の変更** (書いていない場合は残す)

| 試験 | D1 | D2a | D2b |
|---|---|---|---|
| vm/tests/tests_member_compound_assign.rs の `unlowerable_assignment_targets_throw_rather_than_silently_doing_nothing` | `(x) += 1`、`(x) = 2`、`(a[0]) += 1` は A1 へ。呼ばれない関数の `(x) += 1` は `super.x = 1` に替える | — | `[a,b] = [b,a]`、`({x:o.p} = {x:1})` は V1 へ。`super` の 2 つは残る |
| 同 file の `forin_of_heads_share_the_assignment_admissibility_gate` | `o.p` (in / of) と `o[k]` の頭は A2 へ。呼ばれない関数の `o.p` の頭は `this.#x` に替える | — | `[a,b]` の頭は H1 へ。`this.#x` と `super.x` は残る |
| vm/tests/tests_branch_width.rs の `measure` | — | `Op::DefaultIfUndefined` の枝を消す | — |
| vm/tests/tests_global_lexical.rs の `a_constant_cannot_be_written` | — | — | `[c] = [2]` は iterator を閉じてから投げ直した誤りになり、文言の頭に `Uncaught` が付く。`try` で受けて `e.name` を見る形にし、元の並びには `({ c } = { c: 2 })` を入れる |
| compiler/resolve.rs の `the_marked_bindings_are_the_captured_ones` (branch vm-close-local-captured-only) | — | — | doc comment の「compile しない形」から分割代入を外し、`let y, k, z; (() => { [y, z[k]] = []; ({[k]: y = z} = {}); })` を足す |
| parser/grammar_tests/defects.rs の `KNOWN_DEFECTS` (branch vm-grammar-table、先に着いていれば) | `for (eval of a) ;` を消す | — | §1.5 の誤りの行 (`eval` / `arguments`、optional chain、頭の pattern を含む) を消す。parser が落とす形の行は残る |

**速さ**: `for` の 100 万回の loop で命令数を base と head で測る。命令の列が同じ形の比は 1 の見込み。
- D1: `o.x = i`、`o[k] += 1`、`for (x of arr)` が 1.02 以内。D2a: `let [a, b] = arr`、`f([1, 2])` (`f` は `[a, b]` を引数に取る)、handler の中に rest が入る `let [a, ...r] = arr` が 1.02 以内。
- D2b: base に無い形なので head の中で比べる。`[a, b] = [b, a]` は `let [c, d] = [b, a]; a = c; b = d` の 1.02 以内。配列の入れ替え `[a, b] = [b, a]` を loop で回した時の、`const t = a; a = b; b = t` との比と実時間も測る。こちらに限界は置かず、値を PR に書く。

## §5. PR と file

| PR | file (今の行数) |
|---|---|
| D1 | compiler/expr_assign.rs (596)、compiler/expr_member.rs (198、3m で増える)、compiler/stmt_loop.rs (409)、parser/control_flow.rs (512)、vm/tests/mod.rs (262)、vm/tests/tests_member_compound_assign.rs (605)、vm/tests/tests_assignment_targets.rs (NEW、約 280) |
| D2a | compiler/stmt_destructure.rs (182 → 約 230)、bytecode/opcode.rs (808)、bytecode/disasm.rs (290)、vm/dispatch.rs (1187)、vm/dispatch_iter.rs (423)、vm/ops.rs (936)、vm/tests/mod.rs、vm/tests/tests_branch_width.rs (161)、vm/tests/tests_destructuring_declaration.rs (NEW、約 300) |
| D2b | compiler/stmt_destructure.rs (→ 約 400)、compiler/pattern_node.rs (NEW、約 220)、compiler/mod.rs、compiler/expr_assign.rs、compiler/stmt_loop.rs、compiler/resolve.rs (試験だけ)、ast.rs (757)、parser の expr.rs (704)、object.rs (366)、pattern.rs (510)、arrow.rs (486)、function.rs (638)、parser/grammar_tests/defects.rs、scope/visitor.rs (792)、vm/tests/mod.rs、vm/tests/tests_member_compound_assign.rs、vm/tests/tests_operand_stack.rs、vm/tests/tests_core_eval.rs、vm/tests/tests_global_reference.rs、試験 3 つ (NEW、各 400 以下) |

1000 行を越えるのは vm/dispatch.rs だけ。PR #1339 (2026-12-25 の時点で open) が 5 つの枝を外へ移し、約 1,060 行になる。D2a は枝を 2 つ足して 4 つ消す。vm/ops.rs は約 10 行増で越えない。
**分け方の理由**: 合否の決まり方が違う。D1 は「括弧の無い形の命令の列が同じ」、D2a は「宣言の形が仕様どおりで、よくある形の命令の列が同じ」、D2b は新しい振る舞いの順序。代入の木には今 lowering が無いので、D2a の後に古い手順で動く木は残らず、どの PR の後も main は正しい。

## §6. 行 0bc の証拠の行き先

| 証拠 | 行き先 |
|---|---|
| 分割代入、pattern の `for` の頭、`AssignTarget::Pattern`。`for (obj.p in …)` | D2b。後の 1 つは D1 |
| `IteratorClose` の 3 つの方向 (正常、throw、使い切り) | 宣言は着地済みで、D2a が P3〜P5 で固定する。代入は D2b の C1〜C3 |
| `Op::IteratorRest` の直し、`next` の回数と中身 | 読み切ることは着地済み。record を残すことは D2a。`ArraySpread` との共通化はしない: 共有する 1 歩は既に `iter_next_with_method` で、違うのは溜める先と上限の誤りだけ |
| `const {} = null`、`({} = undefined)` と組の `({} = {})`。行 Pa への辺 | D2a (P1) と D2b (R1)。辺は満たされている (`CloseCompletion` が着地済み、vm/dispatch_iter.rs) |
| operand の根への辺 | どの子も待たない。setter と object の key の変換は今も根がある。§3.1 の 4 つだけが `#11-vm-operand-rooting-by-construction` |
| `catch ({x})` / `catch ([a])` (K4) | branch vm-catch-pattern-parameter の PR (D1 より先) |
| 既定値の無名関数の名前。primitive からの object の rest (`({...r} = 'ab')`) | `2026-12-vm-function-length-name.md` の PR 2。`#11-vm-object-spread-source-coercion` (closed, #1480) |
| 書く前に現れた global の名前 | D2b が 1b-R の命令 (`Op::ResolveGlobal` / `Op::SetGlobalRef`) を段 1 と段 4 で使う (§2) |
| parser が落とす不正な形 | `#11-vm-parser-early-error-completeness` (§1.5) |
| 捕捉した変数の TDZ、private の書き、`super` の書き、import した束縛、括弧付きの更新 (`(x)++`) | `#11-vm-upvalue-tdz-check`、`#11-vm-class-private-fields`、3d、残る 2 つは `#11-vm-assignment-target-completeness` (更新は行 0bb) |

**一緒に直す文書**: 親表の行 0bc (子の一覧) と 0bb、`2026-07-vm-p4-slot-ledger.md` の `#11-vm-assignment-target-completeness`、`2026-12-vm-super-properties.md` の 3m-S (書きの半分が D1 へ) と 3d (`for` の頭と pattern は `emit_set` の枝だけで動く)、`2026-12-vm-function-length-name.md` の「D2」(D2b になる)、`unsupported_member_target` の doc comment。
