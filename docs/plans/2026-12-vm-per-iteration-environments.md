# Slice E — 反復ごとの束縛と、入口ごとに新しい束縛

2026-12-23、main 02ab20e23 の code と照合。plan-review は d7921e007 で PASS (PM 2809、MIN 2 件はこの版で反映)。path は crates/script/elidex-js/src 相対。
対象は #11-vm-per-iteration-loop-environment と、#11-vm-upvalue-identity-dedup の残り (loop の中)。loop の外は #1067 が閉じた。
持ち主は VM P4。X2 を待たない。E の後は `super` の property、private field、残りの順で、X2 は E の後の空きに入れる (PM 2801)。
#1179 (instance field、照合した head は ae243a616) は E の実装より先に着地する。試験の「いま」の値は試験の記録か code の読みで、この版では実行していない。

## §0. 親計画との対応

2026-07-vm-p4-slice-plan.md §5 の行 E は **terminal**。Ea (for の頭部) と Eb (for-in / for-of / for await の頭部) は E の 1 PR の中の発行箇所。
静的な scope と slot の割当は変えない。変えるのは、同じ slot を次の束縛が使う前に、前の束縛の cell を切り離すことだけ。
行 C が後で表現を変えても、§4 の JS の試験は残す。

### §0.5 根拠

2026-12-23 に `.claude/tools/webref body ecma262` で本文を読んだ anchor。step は webref の多段番号で書く。
sec-runtime-semantics-forloopevaluation、sec-forbodyevaluation、sec-createperiterationenvironment、
sec-runtime-semantics-forinofheadevaluation、sec-runtime-semantics-forin-div-ofbodyevaluation-lhs-stmt-iterator-lhskind-labelset、
sec-block-runtime-semantics-evaluation、sec-blockdeclarationinstantiation、sec-switch-statement-runtime-semantics-evaluation、
sec-try-statement-runtime-semantics-evaluation、sec-runtime-semantics-catchclauseevaluation、sec-runtime-semantics-classdefinitionevaluation。

## §1. 一つの cell を共有する期間

**いま**。create_closure (vm/ops.rs) は、UpvalueDesc::one_binding が真の capture で作った cell を CallFrame::shared_upvalues (slot で引く表) に置き、
後の closure はそこから同じ cell を使う。one_binding を偽にする条件は create_upvalue_chain (compiler/resolve.rs) に二つある。

- 束縛の scope と関数の間に loop がある (Scope::in_loop)。反復の間に cell を閉じるものが無いため。**E が外すのはこれだけ**。
- 引数の並びに入れ子の scope があり、本体が引数の名前をもう一度宣言する (Scope::body_redeclares)。一つの slot が仕様の二つの束縛を表すため。
  **E は触らない**。受け手は #11-vm-parameter-environment-instantiation。

**命令は二つ**。どちらも operand は u16 の local slot、評価 stack の増減はゼロ、throw しない。

- CloseLocal: shared_upvalues のその slot に cell があれば、現在の値で閉じ、frame の追跡から外す。無ければ何もしない。値と TDZ は変えない。
- FreshLocal: CloseLocal と同じ処理の後、その slot を未初期化に戻す。cell が無くても TDZ は戻す。値は変えない。初期化の時に既存の InitLocal が解除する。

処理は VmInner の一つの関数 close_local (vm/ops.rs の close_upvalues の隣) に置き、両命令が呼ぶ。
frame が開いている cell を追う場所は二つあり、**一つの cell は片方にだけ入る**: closure が共有する cell (one_binding が真) は shared_upvalues の
その slot に、共有しない cell は local_upvalue_ids に。close_local は slot から直接引いて None にし、その ID だけを close_upvalues に渡すので、探す仕事は無い。
切り離した cell は closure だけが持ち、GC が ID を回収して VmInner::free_upvalues から再利用しても、frame に古い ID は残らない。
frame が開いている cell の全部を要る所 (frame の終わりの三つの経路、op_yield_suspend、mark_frame) は両方を回る。mark_frame 以外は
CallFrame の一つの関数から受け取り、mark_frame は field を分解して両方に印を付ける。
TDZ を立てるのは CallFrame::set_tdz (vm/frame.rs)。clear_tdz と対称に、inline の語と overflow の両方を扱う。

命令は bytecode/opcode.rs の Wide より前に置き、operand_size は 2、reads_this_environment は No。全 variant を並べる match はこの二つと
vm/dispatch.rs の run_with_delegate だけ (disassembler は operand_size で一般に読む)。

**同じ PR で消すもの** (main で照合済み)。

- scope/mod.rs: Scope::in_loop、ScopeState::loop_depths とその push / pop / 初期化、visit_loop。Scope の bool が三つに減るので
  clippy::struct_excessive_bools の allow も外す。
- scope/visitor.rs: while / do、for、for-in / for-of にある visit_loop の呼び出し。中身はそのまま残す。
- compiler/resolve.rs: create_upvalue_chain の `!source_scope.in_loop`。one_binding は `!source_scope.body_redeclares(name)` だけになる。
- 説明: create_closure の comment の loop の部分、one_binding の doc (compiler/resolve.rs の UpvalueInfo、bytecode/compiled.rs の UpvalueDesc。
  「frame の間ずっと一つ」から「入口が閉じるまで一つ」へ)、CallFrame::local_upvalue_ids の doc、tests_upvalue_identity.rs の冒頭。
  同じ file の「labelled block は compile できない」という comment も #1139 で古くなったので、その形の試験に替える。

**残すもの**: one_binding とその写し、shared_upvalues と local_upvalue_ids (入れる先が分かれる)、create_closure の分岐、body_redeclares と body_bindings_start、
試験 a_parameter_and_a_body_var_of_its_name_stay_apart。

閉じる発行を全部置く前に loop の条件を外すと、回の違う closure が一つの cell を共有する後退 (PM 421) が出る。
番をするのは tests_upvalue_identity.rs の counters_of_different_iterations_stay_apart。block の関数宣言を含まないので、
E はこの表に `let n = 0; while (n++ < 3) { function g(){} g = 0; r.push(() => ++g); }` を足す。

### §1.1 捕捉された local の集合は持たない (決定)

以前の案は、捕捉された slot の bitset を CompiledFunction に持たせ、bit が無い slot の検索を省くものだった。**持たない**。
捕捉されていない slot は shared_upvalues を slot で引くと None (多くは空の Vec) で終わり、bit の検査と同じ一回の読みで済む。
実行時に集合が減らせる仕事は無く、二つ目の情報源だけが増える。命令は捕捉の有無を問わず出す (発行の時点では、後の closure が捕捉するかを compiler は知らない)。
命令そのものを省く案は別で、§4 の性能の項の slot が受ける。

## §2. 発行地点と結合条件

### §2.1 同時に守る条件

A **同一性**: 一回の入口 (for の let は一回の反復) の束縛は一つの cell。別の回は別の cell。
B **初期化状態**: 入り直した let / const / class は未初期化から始まる。for の let の写しは初期化済みのまま値を継ぐ。
C **追跡と GC**: 開いた cell は必ず frame が追跡する。閉じて切り離した cell は frame のどの表にも無い。
D **中断**: yield / await の間に外から書いた値は、再開後の現在の束縛に入る。過去の束縛は再開で開き直されない。
E **経路**: scope に入る全ての道が入口の命令を通る。

| 組 | 交点での仕組み |
|---|---|
| A × B | 閉じる処理は一つ。TDZ を戻すかどうかだけが命令の違いで、BindingKind で決まる |
| A × C | create_closure が引く表と閉じる時に外す表が同じ shared_upvalues |
| A × D | 切り離した ID は frame のどちらの一覧にも無いので、op_yield_suspend の upvalue_slots に入らず、resume_generator は開き直さない |
| A × E | body の複製は同じ scope と slot を使うので、複製ごとに入口の命令が付く。同じ scope が一つの frame で同時に二重に有効になることは無い |
| B × C | cell が無くても FreshLocal は TDZ を戻す |
| B × D | TDZ の bit は frame ごと保存される。入口の途中に yield / await は無い |
| B × E | 命令は最初の宣言、関数の初期化、catch の引数、class の constructor と heritage のどれよりも前 |
| C × D | 止まった frame の root は mark_frame と upvalue_slots。どちらにも切り離した cell は無い |
| C × E | throw、return、break で命令を通らずに抜けた cell は追跡に残り、次の入口か frame の終わりで閉じる |
| D × E | 再開は scope の途中に戻るので命令を通らず、同じ束縛が続く。注入された return / throw は handler へ飛び、入口を通る |

### §2.2 scope に入る処理を一つにする (決定)

いま fc.current_scope_idx を替える所は二つある: with_scope (compiler/function.rs) と compile_class (compiler/expr_class.rs、#1155)。
共通の in_scope (compiler/function.rs) を作り、両方がこれを呼ぶ。

1. scope がこの関数のものかを確かめる (いま with_scope にある検査)。関数の root scope でないことを debug_assert する。
2. current_scope_idx を替える。
3. emit_scope_entry で、**その scope 自身の束縛**に下の表の命令を出す。
4. 渡された compile を走らせ、成否によらず current_scope_idx を戻す。

with_scope は、文の scope を引いて in_scope を呼び、その中で bind、instantiate_functions、compile の順に走らせる (順はいまと同じ)。
compile_class は、class の scope を引いて in_scope を呼ぶ。class 名の slot は、constructor の Closure と heritage より前に一度だけ未初期化に戻る。
既存の内側の InitLocal はそのまま。匿名の class の scope は空なので何も出ない。FunctionCompiler::current_scope_idx の doc も in_scope に直す。

emit_scope_entry は Scope::bindings の順に、`locals` を (その scope の index, 名前) で引く。外側へ名前を探しに行かず、HashMap の順にも依らない。
reserve_slot で取った temp (iterator、for await の値、superclass、計算された key) は `locals` に無いので、対象になり得ない。

| BindingKind | 命令 | 理由 |
|---|---|---|
| Let、Const、Class | FreshLocal | 未初期化から始まる (FunctionScope::add_local の needs_tdz)。class の内側の名前は Const |
| Function | CloseLocal | 入口で新しい関数が入る。TDZ の検査は無い |
| CatchParam | CloseLocal | 直後の SetLocal が値を入れる |
| Var、Param、Implicit、Import | 出さない | 関数か module の root scope に属し、この入口には現れない (debug_assert) |

root scope の束縛 (関数の直下の関数宣言、引数、var、arguments、script と module の一番外の let) は frame ごとに一度だけ作られ、
FunctionCompiler::new が root の index で始まるので in_scope を通らない。static block と field の初期化式も自分の root scope を持つ関数。
script と module の一番外の loop は、関数の中の loop と同じ compile_stmt を通るので特別扱いは無い。JS から呼べる eval は無く、
host の Vm::eval は毎回新しい frame で script を走らせる。

### §2.3 loop の頭部

for 以外の loop では、頭部の束縛は反復ごとに新しい入口になる。for の let だけが値を写す。

| 地点 | 命令 | 意味 |
|---|---|---|
| compile_for、for-in / for-of / for await の scope の入口 (in_scope) | let / const に FreshLocal | loop に外から入り直す時。for は宣言の前、in / of は右辺の前に未初期化 |
| compile_for: init の後、loop_start の前 | その scope の Let に CloseLocal | 値を維持。init で作った closure は切れ、最初の test と body が一つを共有 |
| compile_for: patch_continues の直後、update の前 | その scope の Let に CloseLocal | 値を維持。update と次の test / body が一つを共有。update が無くても出す |
| compile_forin_left_binding の先頭 | emit_scope_entry をもう一度 | for-in / for-of / for await の三つが通る一つの場所。今回の値で初期化する前に、全部の頭部の slot を切る |

for の二か所は、頭部の宣言を見ずに現在の scope の Let を並べる。for の scope には頭部の束縛しか無く、const と var では空になる。
compile_forin_left_binding の先頭では値が stack の上にあるが、命令は stack に触れない。var と代入の頭部では scope が空なので何も出ない。
done と next の throw はこの場所に来ないので、終わった後は最後の反復の束縛が残る。
分解束縛は全部の名前を初期化の前にまとめて切る。個々の store の直前では切らない。

**for await** (compile_for_await、#1165)。1 回の順は、AsyncIteratorNext、Await、UnpackAsyncStep、値を temp に入れる、例外 handler を張る、
値を stack に戻す、compile_forin_left_binding、body。切るのは Await の後なので、next を待つ間に外から前の反復の束縛へ書いた値は、
前の cell に入ってから切り離される。頭部の束縛の途中の throw は handler に入り、emit_async_close を通る (順は変えない)。

### §2.4 scope に入り直す道の一覧

一つの frame で同じ scope に再び入る道と、入口の命令を通ることの確認。

| 道 | 確認 |
|---|---|
| loop の後ろ向きの jump | 飛び先は body の scope の外。body の Block は in_scope から入り直す。頭部の scope の中へ戻るものは §2.3 が受け持つ |
| continue (label 付きも) | patch_continues の飛び先。for は CloseLocal の前。for-in / for-of は次の Next、for await は handler を外してから次の Next |
| catch への throw | 飛び先 catch_offset は with_scope より前 |
| finally への normal と throw | #1163 から本体は一つ。BeginFinally の直後が両方の入口で、compile_finalizer の with_scope はその後 |
| finally への return / break / continue | leave_regions (compiler/exit.rs) が compile_finalizer を呼んで複製を作る。複製ごとに with_scope を通る |
| generator への `.return()` / `.throw()` | route_abrupt が handler の catch_ip か finally_ip へ飛ばす。上の二つの入口と同じ |
| yield / await からの普通の再開 | 同じ入口の途中に戻る。命令を通らないのが正しい |
| switch の case、fallthrough | CaseBlock 全体で一度、判別式の後、最初の比較の前に入る。case の間では切らない |
| iterator を閉じる handler (emit_iterator_cleanup、for await の失敗側) | 束縛の scope に入らない |

X2 が後で複製を減らす時も、残る本体ごとに入口の命令が一組付く。E と X2 の間に依存は無い。

### §2.5 file の大きさ

vm/dispatch.rs は 1183 行。**先に分割しない**: run_with_delegate の一つの match が大半を占める一枚岩で、E が足すのは処理本体を外に置く短い arm だけ。
vm/ops.rs は 906 行で、close_local を足しても 1000 行に届かない。新しい試験は vm/tests/ の tests_iteration_environment.rs に置く。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §14.7.4.2 | 4 | var and expression, empty list | compile_for | ✓ | yes |
| ECMA-262 §14.7.4.2 | 2–5,9,12 | lexical init, let list vs const empty | with_scope, compile_for | ✓ | yes |
| ECMA-262 §14.7.4.3 | 2 | before first test | compile_for | ✓ | yes |
| ECMA-262 §14.7.4.3 | 3.1–3.3 | failed test or abrupt exit | compile_for | ✓ | yes |
| ECMA-262 §14.7.4.3 | 3.5–3.6 | fallthrough or continue, optional update | compile_for | ✓ | yes |
| ECMA-262 §14.7.4.4 | 1.5,2 | copy binding value or empty list | CloseLocal | ✓ | yes |
| ECMA-262 §14.7.5.6 | 2–4 | temporary head bindings or none | with_scope | direct reads only, captured reads are #11-vm-upvalue-tdz-check | yes |
| ECMA-262 §14.7.5.7 | 8.1–8.6 | done, throw, next value, awaited step | compile_for_in, compile_for_of, compile_for_await (unchanged) | ✓ | yes |
| ECMA-262 §14.7.5.7 | 8.7 | var and assignment | compile_forin_left_binding | ✓ | yes |
| ECMA-262 §14.7.5.7 | 8.8.3–8.8.7 | lexical fresh environment, pattern and identifier | compile_forin_left_binding | ✓ | yes |
| ECMA-262 §14.7.5.7 | 8.9,8.13 | abrupt binding or body, sync and async close | emit_iterator_cleanup, emit_async_close (unchanged) | ✓ | yes |
| ECMA-262 §14.2.2 | 2–4 | enter lexical block | with_scope | ✓ | yes |
| ECMA-262 §14.2.3 | 3.1–3.2 | new binding for each declaration on each entry | emit_scope_entry, instantiate_functions | ✓ | yes |
| ECMA-262 §14.12.4 | 3–7 | CaseBlock | with_scope | ✓ | yes |
| ECMA-262 §14.15.3 | 1–4 | try with catch, try with finally | with_scope, compile_finalizer | ✓ | yes |
| ECMA-262 §14.15.3 | 1–6 | try with catch and finally, shared body and every copy | with_scope, compile_finalizer | ✓ | yes |
| ECMA-262 §14.15.2 | 1 | catch without binding | with_scope | ✓ | yes |
| ECMA-262 §14.15.2 | 2–7 | catch parameter and body | with_scope | identifier only | yes |
| ECMA-262 §15.7.14 | 2–3,8.1,28 | named and anonymous class, before the heritage | in_scope | ✓ | yes |

**Breadth** K=1、M=19。一つの機構 (入口で閉じる) を既にある入口に置くだけなので 1 PR。対象は既存の compiler が扱う構文で、新しい構文は足さない。

### §3.1 User-input touch audit

JS の条件、update、default initializer、iterator の next、finally、計算された key が closure を保存・実行できる。
切替前に書き込まれた値を閉じ、切替後の書き込みが以前の cell を変えないことを観測する。
新しい命令は compiler だけが発行し、slot の operand は JS の値から作らない。

## §4. 試験

着手時に、各試験の「いま」の値と、loop の条件だけを外した時の値を実測して書き残す。

**期待値を仕様の値へ替える既存の試験**

| 試験 | いま | E の後 |
|---|---|---|
| tests_closure_resolution.rs known_deviation_block_body_binding_per_entry (冒頭の説明も) | 7,7,7 | 5,6,7 |
| tests_scope_entry/functions.rs function_declared_in_a_loop | true | false |
| tests_scope_entry/static_block.rs loop_binding_captured_by_two_static_blocks | 1,1 | 1,2 |
| #1179 の tests_class_instance_fields.rs a_loop_variable_in_an_initializer_is_shared_today (改名も) | 3,3,3 | 0,1,2 |

2026-12-vm-class-instance-fields.md の K3 の行も同じ PR で直す。compiler/function.rs の functions_are_initialized_after_the_binding_of_the_caller は
bytecode を丸ごと比べるので、先頭に CloseLocal が付く。同じ file の every_copy_of_a_finalizer_uses_its_scope は、InitLocal に加えて FreshLocal の slot も
同じ数だけ出ることを見る。emit_scope_entry には、temp の slot と外側の slot が出ないことを見る単体試験を置く。

**for**

- `for(let i=0;i<2;i++)` の二つの reader は [0,1]。var と外側への代入なら [2,2]。同じ反復に writer も置き、終了後に最初の値に 10 を足すと [10,1]。
  Rust でも、同じ回は同じ ID、別の回は別 ID。二回目の capture の前に最初の closure を呼んでも 0。
- init で作った reader が 0、body で i を 1 にした後の reader が 1、update で i++ の後に作った reader が 2。
  update が無い continue、break、throw、外側から入り直す const の頭部も別の cell。
- `outer: for (let i=0;i<2;i++) for (;;) { r.push(()=>i); continue outer }` は [0,1]。
- `let u,t,b; for(let i=0;(t=()=>i,i<2);(u=()=>i,i++)){if(i===1){b=()=>i;i=7;break}} return [u(),t(),b()]` は [7,7,7]。
  const の頭部は同じ loop の中で同じ ID、外から入り直した時だけ別 ID。
- `let C; for (let i = 0; i < 1; i++) C = class { x = i }; new C().x` は 0 (#1179 の着地後)。

**for-in / for-of / for await**

- for-in の a,b は [a,b]、for-of の const 1,2 と分解 let [x] は [1,2]。var と代入は最後の値を共有。分解の途中で作った closure、continue、
  iterator.return の回数も見る。
- 右辺の直接の読み: `for (let n=0;n<2;n++) { for (const x of (n ? [x] : [1])); }` は 2 周目で ReferenceError。
- `for await (const x of [1,2]) r.push(()=>x)` は [1,2]。continue、break、分解の頭部も。
- for await の停止中の書き込み。頭部は `let x`、値は毎回 0、body は `r.push([()=>++x, ()=>x])` で、二回目の next を gate で止める。
  待つ間に r[0][0]() を 1 回呼んでから開けると、r[0][1]() は 1、r[1][1]() は 0。body の中の await でも、書き込みは今の反復の x に入る。

**入口ごと**

- while 本体の let y、同名の外側、二重 loop の内外、65 番以上の slot、yield の前後、強制 GC の前後。
  長い loop の後で frame が追う cell の数が反復の数に比例しない。回収された ID が再利用された後も、別の束縛の値が見えない。
- `while(n<2){ if(n) y; let y=1; n++ }` は 2 周目で ReferenceError。捕捉なしと overflow の slot でも。
  `for (let i=0;i<2;i++) { if(i) x=2; const x=1 }` の 2 周目の書き込みも ReferenceError (初期化済みの const への TypeError と区別する)。
- try の `let y=n; fs.push(()=>y++)` と、n の値を catch で受ける引数 y の同じ closure は、loop の後に順に呼ぶと [0,1]。
  外側の block に let c を置き、switch と finally の各入口でも `let c;` を置いて、各 closure が `c=(c||0)+1` を返すと [1,1]。
- class。二回の `fs.push(class A { static me(){ return A } })` で、両方の i に対し fs[i].me() === fs[i]。
  `for (let i=0;i<2;i++) { class C { static [(i && C, 'k')] = 1 } }` と `(class A extends (i && A, Object) {})` は 2 周目で ReferenceError。
- script の一番外と module の一番外の loop で、block の let と for の let を一つずつ (module は tests_for_await.rs と同じく parse_module と compile で作って走らせる)。
- 捕捉の形: 孫だけが捕捉する、同名の兄弟の block、static block。どれも同じ回は共有し、別の回は分かれる。
- arguments は呼び出しごとの束縛 (ECMA-262 §10.2.11 step 22)。`function f(){let a=[];for(let i=0;i<2;i++)a.push(()=>arguments);return a[0]()===a[1]()} f()` は true。
  反復ごとに関数を呼び直す形では、呼び出しごとに別の arguments になる。

**block の関数宣言**

- `function f(){ let a=[], n=0; while(n++<2){ function g(){} g=0; a.push([()=>++g, ()=>g]) } return a }` の結果 a で、a[0][0]() と a[1][0]() は [1,1]。
  a[0][0] だけを呼んだ時点では a[0][1]() が 1、a[1][1]() が 0。
  同じ本体を、通常の block、switch の case、try 本体、catch 本体、finally 本体に置き、値と ID の両方で見る。
- finally は `for(const w of [0,1]){ try { try { if(w) throw 0 } finally { function g(){} g=0; a.push(()=>++g) } } catch(e){} }` で、
  1 回目は normal、2 回目は throw で同じ本体に入り [1,1]。return、break、continue は、1 回目を normal、2 回目をその複製から入らせる。
  generator は try の中で yield し、1 回目は next で normal、2 回目は .return(9) で handler から同じ本体に入る。どれも [1,1]。
- どの場所でも g に代入しない形も置く。各回の `()=>g` は別の関数を、同じ回の二つは同じ関数を返す。
- 対照: `function f(){ let a=[]; function g(){} g=0; for(let i=0;i<2;i++) a.push(()=>++g); return a }` は順に呼ぶと [1,2]。

**停止中の書き込み (await と yield)**

- `for(let i=0;i<2;i++){ let y=0; r.push([()=>++y, ()=>y]); if(i===1){ await gate; out=[r[0][1](), r[1][1](), y] } }` を async 関数で動かし、
  2 周目の停止中に外から r[0][0]() を 2 回、r[1][0]() を 1 回呼んで再開する。out は [2,1,1]。過去の ID が再び開くと最初の値が変わる。
  `await gate` を `yield` に替えた generator でも同じ。
- y を object にし、初回の値を r[0] の closure だけが持つ状態で停止中に強制 GC し、再開後に読める。

**壊さないもの**

- `let n=0; for(let i=0;i<1;n++,i++){ try { continue } finally { break } } return n` は 0、finally を空にすると 1。catch から continue する形でも同じ。
- tests_upvalue_identity.rs、tests_for_await.rs、tests_scope_entry の残りは期待値を変えずに通る。

**性能**。二つを確かめる。

- **切り離しは捕捉の数に比例する**。k 個の束縛を宣言の順、または逆の順に捕捉する loop を、k を 2 倍ずつ変えて命令数で測る (壁時計の assertion は置かない)。
  探す仕事が無いことは、共有する cell が local_upvalue_ids に入らないことを見る試験が守る。
- **変更前後の差**。同じ release 条件で、変更前後を交互に 11 回以上、時間と命令数を測り、中央値とばらつきを PR に書く (PM 2683、PM 2930)。
  捕捉する loop、捕捉の無い空の `for (let i…)`、body に捕捉されない let がある loop と、仕事をする loop 三つ (配列の合計、body の let を通して
  object の property を読み書きする形、行列の積)。

捕捉の無い形は、`CloseLocal` を一つ読む分だけ遅くなる。その分を省くのは `#11-vm-close-local-only-for-captured-slots`
(Owner VM P4、Re-eval-date 2027-01-31、PM 2930)。仕事をする loop のどれかが 1.05 倍を超えたら、E の次の PR にする。形は決めてある。

- 捕捉される束縛の印は scope 解析が付け、CloseLocal は印のある束縛にだけ出す。
- create_upvalue_chain が印の無い束縛を捕捉しようとしたら CompileError にする。解析の見落としは、反復の間の黙った共有ではなく、必ず見える失敗になる。
- FreshLocal は TDZ に要るので、印の有無によらず残す。

## §5. 先行条件と残る欠陥

先行条件は #1179 だけで、ほかは main にある: #1072、#1086、#1067、#1101、#1106、#1139、#1112、#1130、#1094、#1155、#1163、#1165。
分岐は i32、例外 handler の位置は u32 (#1094) なので、入口の命令が増えても 16 bit の限界には当たらない。

E の後に残る、仕様に対する欠陥:

- **捕捉した束縛の TDZ** (#11-vm-upvalue-tdz-check)。GetUpvalue / SetUpvalue と閉じた cell に未初期化の状態が伝わらない。
  例: `for (let x of (save=()=>x,[1]))` の save() は反復後も ReferenceError になるべき (ECMA-262 §14.7.5.6 step 2)。class の heritage や
  static block の closure が初期化前に読む形も同じ。FreshLocal は値を変えないので、2 回目の入口では前の回の値が見えることがある。
  上の例の save() は main では 1、E の後は undefined になる (右辺で捕捉した cell を最初の代入の前に閉じるため)。どちらも仕様と違う。
  E の試験はこの読みの誤った値を期待値にしない。
- **catch の分割引数の初期化** (#11-vm-assignment-target-completeness、0bc の子)。
- **引数と本体の環境** (#11-vm-parameter-environment-instantiation)。body_redeclares の条件が残る理由。
