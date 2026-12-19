# Slice E — 反復ごとの束縛と同じ束縛を参照する closure

VM P4 下読み用、2026-12-19、3504ad0a。実装前に plan-review 必須。
対象は #11-vm-per-iteration-loop-environment。#11-vm-upvalue-identity-dedup は loop の外について先行の単独 PR が閉じる (PM 2096)。
PM 395 の測定 (620758a9) と PM 421 の再裁定を採用する。以下の測定値は引継ぎであり、この版での実測は未了。

## §0. 親計画への差分案

2026-07-vm-p4-slice-plan.md §5 E の kind を **terminal** とする。Ea と Eb は 1 PR 内の発行箇所。
静的な scope と slot の割当を変えずに、動的な capture の同一性だけを変えられる。
同じ slot を保って Open を切るので、コピーと新しい初期化の差は発行後に現在値を使うかどうかに現れる。
scope の個数と slot の個数は独立した不変条件にならない。Block 入口を含む。共有は先行 (§1)。
親表 Ea の「C が作る record」条件は閉じた cell の ID と現在の ID を検査する条件に置換する。
Eb の const 再代入は先行 1338 の受入に移す。E の陰性対照は var と代入左辺、陽性は const の各反復の値。
slot-ledger.md の同 ID の pointer から測定待ちと kind の複写を除き、E の行へ向ける。
B(a) は #11-vm-compiler-skips-analyzed-scopes の単独 PR を先に着地。B(c) は E、B(b) は B に残す。C の表現変更後にも下の JS 試験を残す。
親表と pointer の変更を同じ plan branch で VM P4 に渡す。

### §0.5 根拠

2026-12-19 に `.claude/tools/webref body ecma262` で照合した anchor は
sec-runtime-semantics-forloopevaluation、sec-forbodyevaluation、sec-createperiterationenvironment、
sec-runtime-semantics-forinofheadevaluation、sec-runtime-semantics-forin-div-ofbodyevaluation-lhs-stmt-iterator-lhskind-labelset、
sec-block-runtime-semantics-evaluation、sec-switch-statement-runtime-semantics-evaluation、
sec-try-statement-runtime-semantics-evaluation、sec-runtime-semantics-catchclauseevaluation、sec-runtime-semantics-classdefinitionevaluation。step は webref の多段番号で表記。

## §1. 一つの cell を共有する期間

以下の path は crates/script/elidex-js/src 相対。

- **共有は済んでいる** (VM P4 の単独 PR、branch vm-share-captured-bindings、PM 2096)。create_closure は、束縛の scope と関数の
  間に loop が無い時だけ (UpvalueDesc::once_per_frame (NEW))、現 frame の Open の cell を open_upvalue (NEW) で探して再利用する。
  loop の中の束縛は、反復の間に cell を閉じるものが無いので closure ごとの cell のまま残る。
  **E に残る仕事は、各入口で閉じることと、この条件を外すこと**。条件と、それだけのためにある once_per_frame、
  Scope::in_loop (NEW)、ScopeState::visit_loop (NEW) と loop_depths を E の同じ PR で消し、仕組みを一つにする。
  閉じる発行を全部置く前に条件を外すと PM 421 の後退 (while 本体の y が 1 から 3) が出る。
  tests_upvalue_identity.rs の counters_of_different_iterations_stay_apart がその番をする。
- CloseLocal (NEW) は u16 local slot を取り、評価 stack の増減はゼロ。現 frame で該当する Open があれば、
  vm/ops.rs:608 の close_upvalues にその ID だけを渡し、現在の値を閉じた後に frame の追跡から外す。
  検索は capture と同じ関数を共有。ID が無い場合は割当も値変更もない。以前の closure の参照は残す。
  閉じた ID を新たな capture に使わない。全 arena の走査、反復ごとの map、closure ごとの値コピーを避ける。
- FreshLocal (NEW) は u16 slot、stack 増減ゼロ。fresh 入口で閉じる処理の後、
  CallFrame::clear_tdz と対称に inline / overflow の該当 bit を立てる。Open が無くても実行し、
  値には触れない。初期化時に既存 InitLocal が解除する。copy-forward は CloseLocal だけを発行。
  両命令とも
  bytecode/opcode.rs の Wide より前に置き、operand_size は 2、reads_this_environment は読まない側。
  vm/dispatch.rs の local 操作と同じデコードを使う。slot 境界、opcode roundtrip、分岐 offset、
  bytecode walker と disassembler の全 match を確認。既存のフレーム終了と例外巻き戻しは残りの ID を閉じる。
- vm/natives_generator.rs:54–65,271–279 は suspend 時のリストを resume に使う。反復で閉じた ID は
  再開対象にしない。現在の binding は suspend 中の書き込みを再開時に復帰する。vm/gc/mod.rs:230 の
  frame root から除いた過去の cell が、保持中の closure 経由で GC を越えることを強制 GC で検証する。

### §1.1 捕捉される local の集合

FunctionCompiler::finish で自分の constant pool にある全 Constant::Function の直接の子を調べる。
各子の upvalues で is_local が真の descriptor の index を集合に加え、CompiledFunction ごとに
一つの bitset にする。子は親より先に finish する。孫だけが読む場合も中間の子の descriptor に
local 起点が現れる。create_closure が使う同じデータから決めるので、別の名前解決や frame ごとの
集合の割当は不要。resolve_identifier と create_upvalue_chain は変更しない。

対象の入口には捕捉の有無を問わず命令を出す。needs_tdz の fresh な入口には FreshLocal、
copy-forward と単純な catch 引数には CloseLocal。両命令は cell を閉じる一つの関数を共用する。
その関数は bit がない slot では local_upvalue_ids を検索せず cell に触れない。bit があれば
現在の Open を検索し、閉じた ID を追跡から外す。各 slot の Open は高々一つ。FreshLocal は
検索を省略した場合も TDZ を復元し、CloseLocal は値も TDZ も変えない。local slot は増やさない。
vm/dispatch.rs は基点1119行。実装着手時の行数を測り、処理本体を既存の core helper に置いて非増加を守る。

## §2. 発行地点と結合条件

scope/visitor.rs:79–124 の loop ごとの Block と compiler/resolve.rs:27–53,229 以下の
(scope_idx, name) を再利用。analysis の binding 順で該当 child scope **自身**の locals を参照する。
外側への名前探索、HashMap の列挙順、iterator 用の匿名 temp への発行は禁止。重複 slot は一度だけ。
分解束縛は全 bound names を初期化の前にまとめて扱い、個々の store の直前で切らない。

| 地点 | 旧 cell に対する操作 | 次の slot の扱い |
|---|---|---|
| compiler/stmt_loop.rs:227 の lexical for 入口 | 外側の反復から再入する前に let と const を閉じる | 宣言の前に未初期化へ戻す |
| init 完了直後、test の back edge より前 | let だけ閉じる | 初期値を維持。最初の test と body は共有 |
| :286 の continue patch の直後、update の前 | let だけ閉じる | 現在値を維持。update と次の test / body は共有。update 省略でも発行 |
| :36,72 の lexical in/of の RHS 前 | 前回の入口の cell を閉じる | HeadEvaluation 用の未初期化束縛 |
| Next 成功後、compile_forin_left_binding の前 | let / const の全 head slot を閉じる | 旧値を使わず今回の key/value で初期化。done、next の throw では実行しない |
| compiler/stmt.rs:135 の Block 入口 | その block に属する lexical slot だけ閉じる | 最初の宣言より前。var、関数引数、外側への代入は同じ cell |
| switch 判別式の後、最初の case 比較前 | CaseBlock 全体で一度閉じる | 未初期化。fallthrough で切らない |
| try 本体、finally 本体の入口 (X2 までは複製ごと) | B(a) の with_scope ごとにその Block を閉じる | 各入口で未初期化 |
| catch の引数初期化前 | 単純な CatchParam と本体の捕捉を閉じる | 引数は needs_tdz=false で CloseLocal 後 SetLocal。本体の lexical は FreshLocal 後 InitLocal。引数なしなら本体のみ |
| compiler/expr_class.rs の compile_class 入口 | 内側の class 名の slot だけを閉じる | heritage より前に未初期化へ戻し、既存の内側の InitLocal と同じ index を使う。匿名なら不要 |

break、return、throw は update を通らない。continue は既存の finally 実行を経て上記の対象へ飛ぶ。
for-of の IteratorClose、close_flag と例外 handler の順序は維持する。次の scope 入口まで再利用されない
slot はそこで初めて切れる。関数が先に終われば pop が閉じる。copy-forward では TDZ を再設定しない。
fresh な入口の TDZ は既存の vm/frame.rs:407–452 の inline と overflow 双方を考慮する。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §14.7.4.2 | 4 | var and expression, empty list | compile_for | ✓ | yes |
| ECMA-262 §14.7.4.2 | 2–5,9,12 | lexical init, let list vs const empty | compile_for | ✓ | yes |
| ECMA-262 §14.7.4.3 | 2 | before first test | compile_for | ✓ | yes |
| ECMA-262 §14.7.4.3 | 3.1–3.3 | failed test or abrupt exit | compile_for | ✓ | yes |
| ECMA-262 §14.7.4.3 | 3.5–3.6 | fallthrough or continue, optional update | compile_for | ✓ | yes |
| ECMA-262 §14.7.4.4 | 1.5,2 | copy binding value or empty list | CloseLocal | ✓ | yes |
| ECMA-262 §14.7.5.6 | 2 | temporary head bindings or none | compile_for_in / compile_for_of | ✓ | yes |
| ECMA-262 §14.7.5.7 | 8.1–8.6 | done, throw, next value | iterator dispatch | sync | yes |
| ECMA-262 §14.7.5.7 | 8.7 | var and assignment | compile_forin_left_binding | ✓ | yes |
| ECMA-262 §14.7.5.7 | 8.8.3–8.8.7 | lexical fresh environment, pattern and identifier | compile_forin_left_binding | sync | yes |
| ECMA-262 §14.2.2 | 2–4 | enter lexical block | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.4 | 3–7 | CaseBlock | with_scope | ✓ | yes |
| ECMA-262 §14.15.3 | 1–4 | try and shared finalizer | with_scope | ✓ | yes |
| ECMA-262 §14.15.2 | 1 | catch without binding | with_scope | ✓ | yes |
| ECMA-262 §14.15.2 | 2–7 | catch parameter and body | with_scope | identifier only | yes |
| ECMA-262 §15.7.14 | 2–3,28 | named and anonymous class | compile_class | ✓ | yes |

**Breadth** K=1、M=16。対象は既存 compiler が扱う構文。同期反復を対象にし、未実装の構文を追加しない。

### §3.1 User-input touch audit

JS の条件、update、default initializer、iterator.next、finally が closure を保存・実行できる。
切替前に書き込まれた値を閉じ、切替後の書き込みが以前の cell を変えないことを観測する。
新 opcode は compiler が発行し、slot operand は JS 値から作らない。

## §4. 実装前に固定する赤と対照

- 同一関数で x=0 の reader と writer を返し、return 後に writer が増やすと reader は 1。
  別呼出し、別 slot、同じ番号の caller / callee、孫 closure を対照にする。
- `for(let i=0;i<2;i++)` の二つの reader は [0,1]。var と外側への代入なら [2,2]。
  同じ反復内に writer も置き、終了後に最初の値に 10 を足すと [10,1]。Rust でも同じ回は同じ ID、
  別の回は別 ID を検査。二回目の capture 前に最初の closure を呼んでも 0。
- init で作った reader が 0、body で i を 1 にした後の reader が 1、update で作り i++ 後の reader が 2。
  update 無しの continue、break、throw、外側で同じ loop に再入する const も別セルで観測。
- for-in の a,b は [a,b]、for-of の const 1,2 と分解 let [x] は [1,2]。var と代入は最後の値を共有。
  destructuring の途中で作った closure、continue、iterator.return の回数も含める。
- while 本体の let y、同名の外側、二重 loop の内外、65 番以上の slot、yield 前後、
  強制 GC 前後を検査。長い loop で同じ slot が frame の追跡リストに積み上がらないことも確認。

- `while(n<2){ if(n) y; let y=1; n++ }` は 2 周目で ReferenceError。捕捉なしと overflow でも検査する。
  `for (let i=0;i<2;i++) { if(i) x=2; const x=1 }` の再入時の書き込みも e.name === "ReferenceError"。
  1338 の初回の対照と組み合わせ、初期化済み const への TypeError と区別する。
- try の `let y=n; fs.push(()=>y++)` と catch(n の値を受ける引数 y) の同じ closure は
  ループ終了後に順に呼ぶと [0,1]。同じ関数の外側の block に let c を置き、switch と finally の各入口でも let c を置き、各 closure が
  `c=(c||0)+1` を返す場合は [1,1]。修正前と、条件だけを外した時の値を実測する。
- 二回の `fs.push(class A { static me(){ return A } })` で両方の i に対し fs[i].me() === fs[i]。

- 捕捉されない slot は cell に触らず、fresh の TDZ は正しく復元する。孫だけが捕捉する例、
  同名の兄弟、static block、arguments で各関数の集合が全ての直接の子の is_local index の和集合と
  一致することを Rust で検査する。親の upvalue の転送だけではその index を local に加えない。
- 捕捉の無い空の for (let i…) と捕捉する loop の2入力を固定し、同じ release 条件で変更前後の
  コンパイル済み関数の実行時間をウォームアップ後各11回計測する。中央値とばらつきを記録し、
  捕捉なしで明確な低下が再現した場合だけ命令削減を再検討する。
- `let u,t,b; for(let i=0;(t=()=>i,i<2);(u=()=>i,i++)){if(i===1){b=()=>i;i=7;break}} return [u(),t(),b()]`
  は [7,7,7] のまま。通常 for の const は同じ loop 内で同一 ID、外から再入した時だけ別 ID。

## §5. 先行条件と残る欠陥

PM 2090 の順 (PM 1921 の順を置き換える): 1338 → D7 → X1 → B(a) → E → X2 → 分岐と例外位置の 32 bit 化 → K。
B(a) の解析済み scope の入口を使う。E はその着地後に発行箇所を再照合する。
X2 が後なので、E の時点で finally 本体は複数回出る。入口の命令は with_scope が出すので複製ごとに一つ付き、
どの複製に入っても束縛は新しくなる。X2 は本体を一つにする時にこの命令を一つだけ残す。
入口の命令は捕捉の有無を問わず束縛ごとにおよそ 3 byte 増えるので、分岐幅 PR 1 までの間、16 bit の限界に達して
panic する関数がわずかに増える。PM 2090 がこの代償を受け入れた。E は限界を変えない。
ECMA-262 §14.7.5.6 step 2 の `for (let x of (save=()=>x,[1]))` で捕捉した RHS の x は
初期化されず、save() は反復後も ReferenceError になるべきだが、vm/ops.rs の read_upvalue と
Closed に TDZ が伝わらない。仕様に対する欠陥として残る。受け手は #11-vm-upvalue-tdz-check。
E はその表現を変更せず、誤った戻り値を期待値にしない。

catch の分割引数初期化は #11-vm-assignment-target-completeness (0bc の子) が受け持つ。
§15.7.14 steps 8.1,8.3 の heritage の名前解決は scope/visitor.rs:525 で外側のまま。
`let A=class {}; let C=class A extends (save=()=>A,A) {};` の直接読みは ReferenceError が必要。
先行 PR の着地時にこの解決を再照合する。E が分けるのは method が読む内側の名前の cell。
heritage の解決と static 初期化順は親表 K で追い、入口の FreshLocal で直ったとは扱わない。
