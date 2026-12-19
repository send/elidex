# VM P4 B(a) — switch と finally の字句スコープ

2026-12-19、f234e343a、PM 1908、#11-vm-compiler-skips-analyzed-scopes。Slice E の前に単独で着地する。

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
| ECMA-262 §14.15.2 | 1–8 | parameter and body, optional binding | compile_stmt | ✓ | yes |
| ECMA-262 §14.15.3 | 1–2 | try finally, normal and abrupt | compile_stmt | ✓ | yes |
| ECMA-262 §14.15.3 | 1–4 | try catch finally, normal and abrupt | emit_pending_finally_bodies | ✓ | yes |

### §3.1 User-input touch audit

case 式、catch 引数、finally の JS が同名の束縛を参照できる。index は解析結果だけから取る。
webref body ecma262 で sec-switch-statement-runtime-semantics-evaluation、sec-block-runtime-semantics-evaluation、
sec-runtime-semantics-catchclauseevaluation、sec-try-statement-runtime-semantics-evaluation を照合。K=1、M=6。

## §4. 実装前の赤と対照

VM の関数内で次を実行し、修正前の実測を記録する。下読みの推測値は未確認。

- `let x=1; switch(x){case 1: let x=2;} return x` と `let x=1; try{} finally{let x=2} return x` はともに 1。
  別 case の let を case 式から初期化前に読むと ReferenceError。入れ子の block と for からは内側の値を読む。
- `let x=1,r; function f(){try{let x=2;return}finally{r=x}} f(); return r` は 1。
  同一関数内でも外側の x を読み、catch 引数が x の場合も 1。break、continue、例外の再送出、
  catch からの再 throw、二重 finally で順序と読み先を検査する。
- 同じ span の try と finally に別の x を置き、各本体と保存した closure の読みを照合。
  Rust 側でも index の相違、同じ finally の複製間の一致、親への復帰を検査する。
  switch と finally で各回の let c を増やす二つの closure の [1,1] は E でも維持する対照。
