# VM P4 B(a) — switch と finally の字句スコープ

2026-12-19、f234e343a、PM 1908、#11-vm-compiler-skips-analyzed-scopes。PM 1913 の順で分岐幅 PR 1 → 1338 → この PR → Slice E。

## §1. 保つ条件

文の解析で作った scope の中で、その文の名前を解決する。closure と本体の書き込み先を一致させる。
crates/script/elidex-js/src/scope/visitor.rs:125–170 は switch の判別式の後に Block を一つ、
try と finally に同じ span の別々の Block を作る。compiler/stmt.rs:520 は判別式後も親のまま、
:635 は最初の一致しか返せず、:674 は脱出元の scope で finally を複製する。
宣言の初期化 B(b)、反復間の capture 分離 B(c) と upvalue 共有はそれぞれ B と E に残す。
既存の handler の範囲、completion の優先順位、slot 割当、bytecode 形式は変えない。

## §2. 変更

- scope/visitor.rs で得た scope index を ScopeAnalysis に文の NodeId と役割
  (本体、catch、finally) で記録する。Block、3種類の for、switch、try 本体も同じ対応を使う。
  ただし対象が func_scopes[fc.func_scope_idx].scope_indices に属することを with_scope の前提とする。
  expr_class.rs:473 の static block 用子 compiler は現状親の関数を借りている。この経路で別関数の
  index を選ばず既存の解決を維持する。static block は 2b で所有関数を修正後、class 本体は K で
  正しい入口を確定した後に適用する。どちらも B(a) の完了範囲に含めない。通常の文は
  span や兄弟の順序に依存せず、同じ文を複数回 compile できる。欠落時に親へ黙って戻さず CompileError とする。
- compiler/function.rs に対象 index と処理を受ける with_scope (NEW) を置く。current_scope_idx を保存、
  切替、処理、Result の成否を問わず復元。stmt.rs と stmt_loop.rs の切替を集約し、
  find_child_block_scope を除く。E はここで入口命令を発行できる。
- switch の判別式だけを親で評価し、全 case の比較と本体を一つの scope に入れる。
  try、catch (引数の初期化を含む)、finally は互いに兄弟。finally_stack に文列と解析済み index を保持し、
  通常と再 throw の複製 (catch 有無の両方)、emit_pending_finally_bodies の return / break / continue
  がすべて同じ入口を使う。入れ子では内側から処理し、自分を除いた stack と脱出元 scope を復元する。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §14.12.4 | 1–2 | discriminant | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.4 | 3–7,9 | shared CaseBlock and restore | with_scope | ✓ | yes |
| ECMA-262 §14.2.2 | 1–5,7 | block entry and restore | with_scope | ✓ | yes |
| ECMA-262 §14.12.2 | 4 | no default | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.2 | 5,9,11,15 | before and after default, fallthrough | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.3 | 2–4 | evaluate and compare selector | compile_stmt | ✓ | yes |
| ECMA-262 §14.15.2 | 1 | catch without parameter | compile_stmt | ✓ | yes |
| ECMA-262 §14.15.2 | 1–5 | initialize parameter | compile_stmt | identifier | yes |
| ECMA-262 §14.15.2 | 6 | abrupt initialization | compile_stmt | pattern excluded | yes |
| ECMA-262 §14.15.2 | 7–8 | body and restore | with_scope | identifier | yes |
| ECMA-262 §14.15.3 | 1–3 | catch only | compile_stmt | ✓ | yes |
| ECMA-262 §14.15.3 | 1–2 | try finally, normal and abrupt | compile_stmt | ✓ | yes |
| ECMA-262 §14.15.3 | 1–4 | try catch finally, normal and abrupt | emit_pending_finally_bodies | ✓ | yes |

### §3.1 User-input touch audit

case 式、catch 引数、finally の JS が同名の束縛を参照できる。index は解析結果だけから取る。
webref body ecma262 で sec-switch-statement-runtime-semantics-evaluation、sec-block-runtime-semantics-evaluation、
sec-runtime-semantics-catchclauseevaluation、sec-try-statement-runtime-semantics-evaluation を照合。
sec-runtime-semantics-caseblockevaluation と sec-runtime-semantics-caseclauseisselected も照合。K=1、M=13。
解析は catch 引数と本体を一つにまとめる。stmt.rs:429–444 は識別子のみ。分割引数の既定値と
その初期化の異常復帰はこの PR で保証しない。

## §4. 実装前の赤と対照

VM の関数内で次を実行し、修正前の実測を記録する。下読みの推測値は未確認。

- `let x=1; switch(x){case 1: let x=2;} return x` と `let x=1; try{} finally{let x=2} return x` はともに 1。
  別 case の let を case 式から初期化前に読むと ReferenceError。入れ子の block と for からは内側の値を読む。
- `let x=1,r; function f(){try{let x=2;return}finally{r=x}} f(); return r` は 1。
  同一関数内でも外側の x を読み、catch 引数が x の場合も 1。break、continue、例外の再送出、
  catch からの再 throw、二重 finally で順序と読み先を検査する。
- 同じ span の try と finally に別の x を置き、各本体と保存した closure の読みを照合。
  Rust 側でも index の相違、同じ finally の複製間の一致、親への復帰を検査する。
  switch と finally で各回の let c を増やす二つの closure の [1,1] は、同じ関数の外側の block に
  let c を置く緑の対照。外側なしは赤。別に外の番兵値が不変で内側の初期値を読めることも確認。
- `function f(){var localOnly; class C {static { {localOnly;} }} return 1} f()` は 1 のまま。
  static block 内 switch / finally でも異なる関数の index を誤って使わない。
- 先行する #11-vm-bytecode-operand-range PR 1 の後、switch の case に let x と x; を5000文置き、
  32 KiB 超の飛び先と 64 KiB 以後の finally 複製を検査。1338 の後、
  `function f(){let x=0; switch(0){case 1: const x=2; x=3;} return x} f()` は 0。
  一致時のみ TypeError を捕捉。finally 内の if(false) でも拒否しない。default 前後と fallthrough も検査。
- `function* g(){let x=1;try{yield 0}finally{let x=2;yield x}return x}` は通常再開で 2 の後に 1、
  最初の yield から .return(9) なら 2 の後に 9、.throw(e) なら 2 の後に同じ e。
  async は await 成功・拒否で finally 内外の値を検査。catch の yield から .return する場合の
  finally_ip 欠落 (stmt.rs:514、natives_generator.rs:315) は既存の別問題で、名前解決の証拠にしない。
