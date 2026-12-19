# Slice E — 反復ごとの束縛と同じ束縛を参照する closure

VM P4 下読み用、2026-12-19、3504ad0a。実装前に plan-review 必須。
対象は #11-vm-per-iteration-loop-environment と #11-vm-upvalue-identity-dedup。
PM 395 の測定 (620758a9) と PM 421 の再裁定を採用する。以下の測定値は引継ぎであり、この版での実測は未了。

## §0. 親計画への差分案

2026-07-vm-p4-slice-plan.md §5 E の kind を **terminal** とする。Ea と Eb は 1 PR 内の発行箇所。
静的な scope と slot の割当を変えずに、動的な capture の同一性だけを変えられる。
同じ slot を保って Open を切るので、コピーと新しい初期化の差は発行後に現在値を使うかどうかに現れる。
scope の個数と slot の個数は独立した不変条件にならない。F1 と Block 入口を同時に含む。
親表 Ea の「C が作る record」条件は閉じた cell の ID と現在の ID を検査する条件に置換する。
Eb の const 再代入は後続 1338 の受入に移す。E の陰性対照は var と代入左辺、陽性は const の各反復の値。
slot-ledger.md の同 ID の pointer から測定待ちと kind の複写を除き、E の行へ向ける。
B の Block のうち capture 分離だけを E に移す。C の表現変更後にも下の JS 試験を残す。
下読み後、親表と pointer の変更を同じ plan branch に入れて VM-P4 umbrella checker を通す。

### §0.5 根拠

2026-12-19 に `.claude/tools/webref body ecma262` で照合した anchor は
sec-runtime-semantics-forloopevaluation、sec-forbodyevaluation、sec-createperiterationenvironment、
sec-runtime-semantics-forinofheadevaluation、sec-runtime-semantics-forin-div-ofbodyevaluation-lhs-stmt-iterator-lhskind-labelset、
sec-block-runtime-semantics-evaluation。step は webref の多段番号で表記。

## §1. 一つの cell を共有する期間

以下の path は crates/script/elidex-js/src 相対。

- vm/ops.rs:825–867 create_closure の local descriptor は、現在 frame の local_upvalue_ids だけを検索し、
  Open の frame_base と slot がともに一致する ID を再利用する。無い場合だけ割り当てて一度登録する。
  親の upvalue 経由なら既存の ID を転送する。F1 branch 67895e619 の差分を現行コードへ移植し、
  tests_upvalue_identity.rs の 9 試験も移す。F1 単独では while 本体の y が 1 から 3 に後退したため単独で出さない。
- CloseLocal (NEW) は u16 local slot を取り、評価 stack の増減はゼロ。現 frame で該当する Open があれば、
  vm/ops.rs:608 の close_upvalues にその ID だけを渡し、現在の値を閉じた後に frame の追跡から外す。
  検索は capture と同じ関数を共有。ID が無い場合は割当も値変更もない。以前の closure の参照は残す。
  閉じた ID を新たな capture に使わない。全 arena の走査、反復ごとの map、closure ごとの値コピーを避ける。
- bytecode/opcode.rs の Wide より前に置き、operand_size は 2、reads_this_environment は読まない側。
  vm/dispatch.rs の local 操作と同じデコードを使う。slot 境界、opcode roundtrip、分岐 offset、
  bytecode walker と disassembler の全 match を確認。既存のフレーム終了と例外巻き戻しは残りの ID を閉じる。
- vm/natives_generator.rs:54–65,271–279 は suspend 時のリストを resume に使う。反復で閉じた ID は
  再開対象にしない。現在の binding は suspend 中の書き込みを再開時に復帰する。vm/gc/mod.rs:230 の
  frame root から除いた過去の cell が、保持中の closure 経由で GC を越えることを強制 GC で検証する。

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
| compiler/stmt.rs:135 の Block 入口 | その block に属する lexical slot だけ閉じる | 最初の宣言より前。var、引数、外側への代入は同じ cell |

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
| ECMA-262 §14.2.2 | 2–4 | enter lexical block | compile_stmt | see §5 | yes |

**Breadth** K=1、M=11。対象は既存 compiler が扱う構文。同期反復を対象にし、未実装の構文を追加しない。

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

## §5. VM P4 下読みで確定する境界

1. scope/visitor.rs:125–170 は switch、try、finally、catch も登録する。compiler/stmt.rs:317,421 は
   try と catch で scope を切り替えるが、:520 の switch と :674 の finally 複製経路は同じ形ではない。
   try と finally は同じ span で、:635 の最初の一致では区別できない。各回の capture を base と F1 で測り、
   現在正しい例を壊す場合は着地前にその入口も扱う。finally_stack は現在文の列だけを保持する。
   入口の特定に scope 対応の変更が必要な場合は B / C の担当と境界を再判定する。
2. vm/ops.rs:635 の read_upvalue は値のみを読み、Closed に未初期化フラグが無い。
   RHS で捕捉した `for (let x of (save=()=>x,[1]))` の save は初回 store 後も ReferenceError が必要。
   旧値を閉じるだけでは解決しない。TDZ を運ぶ表現を E に含めるか C の既存範囲かを確認し、
   例外を undefined で代用しない。これを含めた試験の disposition が決まるまで実装に進まない。
