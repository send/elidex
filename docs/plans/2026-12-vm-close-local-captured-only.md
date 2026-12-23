# 捕捉される束縛だけに CloseLocal を出す
2026-12-24、cb6a84025 (Slice E、PR 1213、f618913e7 で着地) の code と照合。plan-review は 7d4aeeeb4 で REVISE (IMP 1、MIN 2)、この版で反映。path は crates/script/elidex-js/src 相対。cargo と試験は実行していない。
対象は `#11-vm-close-local-only-for-captured-slots`。1 PR。先行条件の PR 1213 は main にある。親は 2026-12-vm-per-iteration-environments.md (以下 E) の §4「性能」。

## §0. 決まっていること
E が形を決めた。捕捉の印は scope 解析が付ける。CloseLocal は印のある束縛にだけ出す。create_upvalue_chain は印の無い束縛の捕捉を CompileError にする。
FreshLocal は印の有無によらず残す。実行時の bitset は持たない (E §1.1)。JS から見える値は一つも変えない。

## §1. 捕捉の見つけ方 (決定)
**走査中は参照を記録し、走査が終わってから解決する。名前を探す関数は一つにし、解析と compiler の両方がそれを呼ぶ。**

1. scope/visitor.rs の visit_expr は、識別子ごとに (今の scope の index, 名前) を集合 `ScopeState::references` (NEW) に入れる。重複は一つになる。
   一番外の関数 (`scope_to_func` が 0) の中の参照は捕捉になり得ないので、記録しない。`arguments` の arm は別にあり、`at_error_limit` の検査の中にある。記録はその検査の外、両方の arm の前に置く。
2. `ScopeAnalysis::binding_scope` (NEW) は、名前と出発点の scope を受け、`Scope::binding_index` を見ながら `Scope::parent` をたどり、束縛を持つ scope の index を返す。
3. analyze (scope/mod.rs) は走査の後、記録した参照を 2 で解決する。束縛の scope の `scope_to_func` が参照元と違えば、捕捉の印を付ける。
4. compiler/resolve.rs の find_local_from_scope と resolve_identifier も 2 を呼ぶ。owner が同じなら Local、違えば function_roots の親をたどって関数の列を作り、create_upvalue_chain に渡す。
   いまの二つの loop (関数の中と、外側の関数ごと) は消す。import、global の扱いは変えない。

**同じ結果になる理由**。いまの resolver は FunctionScope の `locals` を (scope, 名前) で引く。build_function_scopes は、名前の無い placeholder を除く全部の束縛を
locals に入れ、`binding_index` も同じ束縛を持つ。関数の root の親は、その関数が書かれた場所の scope なので、二つの loop は一本の親の鎖と同じ順に見る。
これは GetIdentifierReference (ECMA-262 §9.1.2.1) の外向きの探索に当たる。
**食い違いが隠れない理由**。規則は一つなので、残る差は「どの参照を見たか」と「どの scope から探し始めたか」だけになる。
見落としは create_upvalue_chain の CompileError になる。付けすぎは CloseLocal が一つ増えるだけで、結果は正しい。付けすぎは §4 の一致の試験が見つける。

| 比べた案 | 採らない理由 |
|---|---|
| 走査中に印を付ける | `() => x; let x` や後ろの var で、参照の時点では束縛がまだ無い |
| scope を出る時に、未解決の参照を親へ渡す | 走査は一回で済むが、名前の探し方が二つ目になる |
| compiler が捕捉を見つけてから命令を消す | 源は一つだが、分岐、handler、source map を全部直すことになる。E の決定にも反する |
| 解析が参照ごとの解決結果を残し、compiler は引くだけ | shorthand や宣言の名前に式の ID が無く、表も参照の数だけ残る。得るものは探索一回分だけ |

### §1.1 印の置き場所と発行箇所
印は `Binding::captured` (NEW)。同じ scope に同名の束縛が複数ある時 (var の重複、引数と var) は slot が一つなので、`binding_index` が指す最初の束縛にだけ付ける。
読むのは `Scope::is_captured` (NEW) だけで、名前から同じ束縛を引く。実行時の構造には何も足さない。

CloseLocal を出す所は次の二つ (`/usr/bin/grep -rn 'Op::CloseLocal' compiler`、試験の 1 行を除く)。

| 発行箇所 | 呼ばれる所 | 変更 |
|---|---|---|
| emit_scope_entry (compiler/function.rs) | in_scope、compile_forin_left_binding | Function と CatchParam は印のある時だけ。Let、Const、Class の FreshLocal はそのまま |
| emit_per_iteration_bindings (compiler/stmt_loop.rs) | compile_for の init の後と update の前 | Let のうち印のあるものだけ |

FreshLocal は中で close_local も呼ぶ。印の無い slot では cell が無いので何も起きない。create_closure、close_local、dispatch は変えない。

### §1.2 深さの上限と、誤りのある AST
**深さの上限には、正しい program でも届く。** visitor の enter_recursion (scope/mod.rs) は、MAX_NESTING_DEPTH (1024) を超えると誤りを出さずに偽を返す。
parser の数え方は visitor と違い、例えば parse_suffix_loop (parser/primary.rs) は `a.b.c…` や `f()()…` を入れ子に数えずに作る。visitor は左側へ再帰するので、1024 を超える鎖では左端に届かない。
何もしないと、code の読みではいま compile できる `() => y.a.a…a` が CompileError になる。後退なので避ける。

決定: enter_recursion が偽を返す時に、今の scope を `ScopeState::unseen` (NEW) に入れる。三つの呼び出し元 (文、式、pattern) が一か所で済む。visitor の歩き方、深さの数え方、上限は変えない。
走査の後、unseen の各 scope について、親の鎖の上にある**別の関数の**束縛全部に印を付ける。見なかった部分は、見える名前を全部使うとみなす。
その scope の関数の root (`function_roots`) の親から始めて外へたどり、処理済みの scope に出会ったら打ち切る。処理済みの scope から上は全部、別の関数の束縛として
印が付いているので、結果は同じ。各 scope を回るのは一度だけで、unseen が多くても仕事は束縛の数に比例する。
見なかった部分に関数、class、block があれば、compiler は scope を見つけられず、いまと同じ CompileError になる。だから出発点は記録した scope だけでよい。

**これは一時的な形で、受け手は `#11-vm-frontend-left-spine-iterative`。走査が全部の node に届くようになった時に、unseen とそれが付ける印を消す。** slot の今の文面は鎖の左側だけなので、残りの形 (括弧と列の入れ子など) もそこで扱うまでは消せない。
2026-11-vm-stack-safety-guard-pr1.md の W-8 は、上限の枝で NestingTooDeep を解析の誤りに入れる。そうなると compile_script_if が compile の前に止めるので、unseen は使われなくなる。W-8 が先に着地すれば、そこで消す。

**誤りのある AST**。compile_script_if は、parse か解析の誤りが一つでもあれば compile の前に止める。直接 compile を呼ぶのは試験だけ (`/usr/bin/grep -rnE 'compiler::compile\(' vm`) で、印と解決は同じ `binding_index` を見る。
Error の式と pattern は、visitor も compiler も名前を読まない。

### §1.3 時間とメモリ
- 時間: 参照ごとに集合への挿入が一回、親の探索は (scope, 名前) ごとに 1 回。compile されない関数 (同名の後の宣言に置き換わるもの) の分も含む。増える量は、その関数が置き換えられなかった時に compiler が払う探索と同じで、scope の深さは上限 1024 で止まる。約 1 MB の source の compile で測る。
- メモリ: 一件 16 byte と表の余り。件数は識別子の式の数以下で、式は Arena::MAX_NODES (16 Mi) が上限。集合は analyze の終わりに捨てる。残るのは束縛ごとの bool 一つ。
- 確認: 入れ子の関数を並べた約 1 MB の生成 source で、parse から compile までの命令数と最大メモリを変更前後で測る。命令数が 5% を超えて増えたら、着地の前に lane driver に報告する。

### §1.4 同じ PR で直す comment
crates/shell/elidex-shell/src/content_test_support.rs の log_listener_js の doc は、`for (const …)` の loop が反復で一つの束縛を共有すると書き、着地後に loop の本体へ戻すよう求めている。E の着地で事実でなくなるので、その理由と依頼を消す。
関数 listen は残す。使う所は四つで、loop の形が違い、一つは loop を使わない (content_focus_fixup_tests.rs の in_process_iframe_timer_disabled_runs_focus_fixup_with_idle_parent)。本体へ戻すと、同じ listener の本体を写すことになる。

## §2. 名前を解決する場所と visitor の対応
compiler が resolve_identifier を呼ぶのは 6 か所: compile_identifier_load、compile_identifier_store、compile_unary_expr (typeof)、compile_update_expr、instantiate_functions、
compile_stmt の ClassDeclaration (`/usr/bin/grep -rnE 'resolve_identifier\(' compiler`、定義と試験を除く)。構文ごとの対応は次のとおり (両方の match を読んで照合)。

| 構文 | compiler | visitor | 判定 |
|---|---|---|---|
| 読み、呼び出し、template、optional chain、spread | compile_identifier_load | Identifier の arm | 届く |
| 代入 (複合、論理も)、`x++`、typeof、`delete x.p` | store と load、compile_update_expr、compile_unary_expr | Assignment の Simple、Update、Unary | 届く。`delete x` は parser が拒む |
| shorthand `{x}`、object の spread、計算された key | compile_object_expr | parser が Identifier の式を値に置く。spread は key 側 | 届く |
| tagged template、動的 import | undefined を積むだけ | 訪れる | 印は余分 |
| 分解代入 `[x] = …`、for の頭部の分解代入 | 名前を解決せず TypeError を出す | 左辺は Simple(Array / Object) なので式として訪れる。AssignTarget::Pattern は**訪れない** | 届く (印は余分)。parser は Pattern の形を作らない |
| 宣言の名前 (let、const、var、引数、catch、block の関数、class) | store、instantiate_functions、bind_catch_parameter、class の slot の直接参照 | 束縛として登録し、参照には数えない | 自分の関数の束縛にしか当たらない |
| 宣言の pattern の default と計算された key | compile_destructure_pattern | visit_pattern_binding | 届く。catch の pattern は compiler がまだ扱わない (印は余分) |
| 引数の default。for の init、test、update。for-in / of / await の右辺 | 関数の root scope。頭部の scope | visit_params、visit_stmt が同じ scope で | 届く |
| class の heritage、計算された key、method | class の scope | visit_class、visit_class_body | 届く。内側の class 名も同じ |
| field の初期化式、static block | 専用の関数の scope | FieldInitializer、StaticBlock の scope | 届く。private の instance field は compile されない (印は余分) |
| arrow の中の `arguments` | 外側の関数の Implicit 束縛を upvalue で読む | **専用の arm で、参照としては何も残らない** | §1 の 1 で記録する |
| finalizer の複製 | 複製ごとに同じ scope から解決 | 一回訪れる | 届く |
| export の宣言と式 | ExportDeclaration は何も出さない | 宣言と式は訪れる。`export { x }` の x は**訪れない** | いまは到達しない。module を実装する slice が足す |
| 深さの上限より下 | 解決する | **訪れない** | §1.2 の unseen |
| 合成した名前 (superclass、iterator、既定の constructor)、with | slot か定数を直接使う。with は CompileError | 無し | 名前解決を通らない |

**direct eval は無い**。`eval` という global は登録されておらず (`/usr/bin/grep -rn '"eval"' .` に出るのは atom の登録と試験の message だけ)、`eval(…)` は普通の global の読みになる。
direct eval は呼び出し元の LexicalEnvironment から名前を探す (ECMA-262 §19.2.1.1 step 17.1)。入れる時は、その場所を unseen と同じ「見える名前を全部使う」として扱い、加えて自分の関数の束縛にも印を付ける。

### §2.1 同時に守る条件
A 印を見落とさない、B 反復ごとの cell (E の条件 A)、C 未初期化への戻し (E の条件 B)、D 受け入れる program を減らさない。

- A × B: 印の無い束縛には cell が作られない。作ろうとすれば CompileError。A × C: 印は FreshLocal の発行に関わらない。
- A × D: 上限より下は unseen で印を付ける。新しい誤りは出さない。
- B × C: 印のある let は、入口で FreshLocal、for の写しで CloseLocal。B × D と C × D: 印の付けすぎは E の命令列に戻るだけで、FreshLocal の数は E と同じ。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §9.1.2.1 | 1–5 | found here, found outside, unresolvable | binding_scope, resolve_identifier | ✓ | yes |
| ECMA-262 §14.7.4.3 | 2, 3.5 | before the first test, before the update | emit_per_iteration_bindings | ✓ | yes |
| ECMA-262 §14.7.4.4 | 1.5 | captured, not captured | emit_per_iteration_bindings | ✓ | yes |
| ECMA-262 §14.7.5.7 | 8.8.3–8.8.5 | lexical head (FreshLocal unchanged) | compile_forin_left_binding | ✓ | yes |
| ECMA-262 §14.2.3 | 3.1–3.2 | function captured or not, let / const / class unchanged | emit_scope_entry | ✓ | yes |
| ECMA-262 §14.15.2 | 2–5 | catch parameter captured or not | emit_scope_entry | identifier only | yes |
| ECMA-262 §10.2.11 | 22 | `arguments` read by an arrow | visit_expr, create_upvalue_chain | ✓ | yes |

**Breadth** K=1、M=7。1 PR。

### §3.1 User-input touch audit
新しい opcode も native も無い。source の形だけが印を決める。捕捉の組み合わせで決まる失敗は CompileError だけで、実行時の検査は増えない。

## §4. 試験
**いま失敗し、後で通る** (tests_captured_bindings.rs (NEW)、vm/tests/)。命令の列から CloseLocal と FreshLocal の slot を読む。
- `for (let i=0;i<2;i++) { let x=i; }`、`{ function g(){} }`、`try{}catch(e){}` に CloseLocal が無い。FreshLocal の slot は E と同じ。
- 頭部が `let i=0, j=0` で i だけを捕捉する loop では、CloseLocal は i の slot が二つだけで、j の slot には出ない。同名の兄弟の block は、捕捉された側だけに出る。
- `((i) => i)(0)` のように内側の束縛が隠す名前では、外側の i に印が付かない。
- 直す既存の試験: compiler/function.rs の functions_are_initialized_after_the_binding_of_the_caller。g は捕捉されないので、先頭の CloseLocal の 3 byte が消える。
- 印の無い束縛を捕捉すると CompileError になる (解析の後で印を消してから compile する)。
- 一致 (compiler/resolve.rs の試験): §2 の表の、印が余分にならない構文では、印の集合と、compile 後の upvalue_map にある (scope, 名前) の集合が等しい。
  除く形がもう一つある: 同じ名前の関数宣言が複数ある時、compile されるのは最後だけなので、先の本体の参照は余分な印になる (`let x; function f(){return x} function f(){}`)。
- 打ち切り: 同じ祖先を持つ unseen が多数ある時、unseen の処理が回る scope の数は unseen の数と祖先の数の和で抑えられる (積にならない)。

**構文ごと**。§2 の「届く」の行ごとに一つ、loop の中の let y をその構文だけで捕捉し、二回の値が分かれることを見る。E の試験にある形は再利用する。
- 読み、代入、`y += 1`、`y ??= 1`、`y++`、typeof、`delete y.p`、`{y}`、`{...y}`、`{[y]: 1}`、template、`y?.p`、`f(...y)`。
- 分割束縛の default と計算された key、引数の default。for の init、test、update。for-in / of / await の右辺にある closure。class の heritage、計算された key、method、内側の class 名、instance と static の field、static block。
- 参照が宣言より前: `r.push(() => y); let y = i;`。孫の関数だけの捕捉。finally の複製の中の捕捉。block の関数宣言と catch の引数。
- `arguments` を arrow から読む形は、捕捉が compile でき、呼び出しごとに一つ。
- 深い鎖: `const y = {n: i}; y.a = y; r.push(() => y.a…a.n)` を 1100 段で [0,1]。64 MiB の stack の thread で走らせる (functions_in_a_chain_deeper_than_the_limit と同じ形)。

**mutation** (最終 head で一度。矢印の右が落ちるべき試験)
- Identifier の記録を消す → 構文ごとの読み。`arguments` の記録を消す → arrow の `arguments`。unseen を消す → 深い鎖。
- 走査中に解決する → 参照が宣言より前。印を無条件に付ける → 命令の列、一致。create_upvalue_chain の検査を消す → 印を消す単体試験。
- emit_scope_entry の Function の条件を外す → `{ function g(){} }` の命令の列。CatchParam の条件を外す → `try{}catch(e){}` の命令の列。unseen の打ち切りを外す → 打ち切りの試験。
- emit_per_iteration_bindings の条件を外す → 頭部の j。条件を逆にする → E の for_let_has_a_binding_per_iteration。FreshLocal も印で絞る → E の block_bindings_are_uninitialized_on_every_entry。

**測定**。E と同じ入力で、仕事をする loop 三つ (array-sum、object-let、matrix) と empty、body-let、capture。release、E の前の main と E の head とこの PR を交互に 11 回以上。
命令数と時間の中央値とばらつきを PR に書く。capture は E の head から悪くならないことを見る。§1.3 の compile の測定も同じ条件で行う。

## §5. object の loop は 1.05 を切るか

**見積もりでは切る。約 1.036。** 未測定で、PR 1213 の測定 (n=21、命令数の中央値、入力は二回実行) からの計算。

- empty は反復ごとに CloseLocal が一つ増え、差は 339.9 M / 4 M 回 = 85 命令。body-let と object-let は、頭部の i の CloseLocal と本体の let の FreshLocal が一つずつ増え、
  差はどちらも約 184 命令 (552.0 M / 3 M 回、220.8 M / 1.2 M 回)。引くと FreshLocal は約 99 命令。二つの入力で同じ値になる。
- array-sum をこの二つの値から計算すると 1.034 で、測定と合う。

| 入力 | PR 1213 | 残る命令 (反復ごと) | この PR の見積もり |
|---|---|---|---|
| object-let | 1.067 | FreshLocal 一つ | 1.036 |
| array-sum、matrix、empty | 1.034、1.025、1.088 | 内側の loop に無し | 1.000、1.001、1.000 |
| body-let | 1.089 | FreshLocal 一つ | 1.048 |

object の loop では、FreshLocal が 136 命令を超えない限り 1.05 に収まる。body-let は余裕がほとんど無い。
本体に短い let が二つ以上ある loop は、FreshLocal だけで 1.05 を超え得る。E の判定の対象は仕事をする loop 三つなので、body-let は合否に使わない。

**PM への問い (決定ではない)**。FreshLocal の分も減らすか。最も小さい正しい形は次の条件で、三つとも満たす束縛には FreshLocal を出さない。

1. 印が無い。
2. 宣言が switch の CaseBlock の直下に無い (case を飛び越えると、宣言を通らずに後ろの参照へ行ける)。
3. その束縛への参照が全部、source の上で宣言の初期化の終わりより後にある。for-in / of / await の頭部では、右辺と頭部の pattern の中に参照が無い。

TDZ の bit を読むのは CheckTdz だけ (`/usr/bin/grep -rn 'is_in_tdz' vm`)。同じ scope の一回の入口の中で宣言より前へ戻る jump は無いので、条件を満たせば CheckTdz は必ず InitLocal の後に走る。
解析は参照の位置も記録することになる。この PR には入れない。測定で object の loop が 1.05 を超えた時、または body-let の形も基準に入れる時に要る。

## §6. 範囲外
- 上限にある二つの欠陥。どちらもこの PR の前からあり、変えない。
  鎖の左端に関数がある形 (`(() => o)().a…a`) は scope が見つからず CompileError になる。受け手は `#11-vm-frontend-left-spine-iterative`。
  上限より深い pattern の束縛は、黙って登録されない。受け手は W-8。visit_pattern_binding も同じ enter_recursion を通るので、明示の NestingTooDeep になる。
- 捕捉した束縛の TDZ は `#11-vm-upvalue-tdz-check`、引数と本体の環境は `#11-vm-parameter-environment-instantiation`。
