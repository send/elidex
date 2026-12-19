# VM P4 B(a) — Block、for、switch の字句スコープ

2026-12-19、f234e343a、PM 1908、#11-vm-compiler-skips-analyzed-scopes。
DOM lane の順: 1338 → D7 → call spread (1a、1b) → labelled block (L) → X1 → この PR → Slice E → X2 → 分岐幅 PR 1 → K。
tagged template は Slice E の後。loop の外の closure が一つの束縛を共有する修正 (a233042e5) は、このどれよりも先に着地する。

## §1. 保つ条件

文の解析で作った scope の中で、その文の名前を解決する。closure と本体の書き込み先を一致させる。
基点の crates/script/elidex-js/src/scope/visitor.rs:71–138 は Block、3 種類の for と
switch の CaseBlock を登録する。compiler/stmt.rs:520 は判別式後も親のままなので、
case 内の宣言が外側に書き込まれ、さらに内側の block も正しく選べない。

X1（`2026-12-vm-abrupt-exit-x1-region-stack.md` §2.4、e1edd716）が ScopeAnalysis の
文 NodeId と役割から scope index を引く表、Try 全体（本体、catch、finally）を担当する。
同じ span の区別、脱出時の名前解決、再開と closure の finally 例は X1 の T5、T16–T18 で検証する。
この PR では Try を変更しない。Try を §2 の with_scope に載せるのは E。この PR の時点では finally 本体はまだ複数回出る (X2 は後)。
どの複製も X1 の表の同じ index に入る。
switch の本体にある関数宣言は、この PR が入口で初期化する。その他の block (Block、try、catch、finally の本体) の
関数宣言の初期化は B(b) (#11-vm-block-declaration-instantiation) が持つ。switch だけを先に持つ理由は、比較と本体を
CaseBlock の scope に入れると、いま外側の同名の束縛に届いている読みが、初期化されない内側の slot に変わるため。
loop の外の upvalue 共有は a233042e5 で済んでいる。反復間の capture 分離 B(c) と、「間に loop が無い時だけ共有する」条件の
撤去は E に残す。
既存の handler の範囲、completion の優先順位、slot 割当、bytecode 形式は変えない。

## §2. 変更

- X1 の表に scope/visitor.rs で Block、for、for-in、for-of、switch の index を登録する。
  compiler/stmt.rs から stmt_loop.rs へも文の NodeId を渡し、同じ表を使う。
  ただし対象が func_scopes[fc.func_scope_idx].scope_indices に属することを with_scope の前提とする。
  expr_class.rs:473 の static block 用子 compiler は現状親の関数を借りている。この経路で別関数の
  index を選ばず既存の解決を維持する。static block は 2b で所有関数を修正後、class 本体は K で
  正しい入口を確定した後に適用する。どちらも B(a) の完了範囲に含めない。通常の文は
  span や兄弟の順序に依存せず、同じ文を複数回 compile できる。欠落時に親へ黙って戻さず CompileError とする。
- compiler/function.rs に、対象 index、入口で初期化する関数宣言の文の並び、処理を受ける with_scope (NEW) を置く。
  中の順は固定する: (1) current_scope_idx を保存して切り替える、(2) E が閉じる命令を出す位置 (この PR では空)、
  (3) 渡された並びの関数宣言を初期化する、(4) 処理、(5) Result の成否を問わず復元。
  (2) が (3) より前なので、(3) で作る関数は新しい束縛を捕捉する。上記5種の入口を集約し、find_child_block_scope を除く。
- 関数宣言の初期化は instantiate_functions (NEW、compiler/expr_function.rs) 一つで行う。compiler/mod.rs:105–144 と
  compiler/expr_function.rs:207–248 にある同じ loop をこの関数に移し、script、関数、with_scope の三か所から呼ぶ。
  文の並びの直下の関数宣言だけを順に compile し、Closure、SetLocal、Pop を出す。stack の増減はゼロで、
  switch の判別式が下に残っていてもよい。compiler/stmt.rs:31–39 の宣言の位置は何もしないまま残す。
- この PR では switch だけが、全 case と default の consequent を source 順につないだ並びを渡す。Block と 3 種類の for は
  空の並びを渡す。for の頭部の scope に関数宣言は無いので、for は B(b) の後も空のまま。B(b) は Block に本体の文の並びを渡し、
  E が with_scope に接続した後の try と finally の本体にも同じものを渡す。catch は引数を束縛した後
  (§14.15.2 step 5 の後の step 7) に本体の並びで instantiate_functions を呼ぶ。
  with_scope と instantiate_functions の形、switch の呼び出しは B(b) で変わらない。
- 対象 index が別の関数に属する経路 (上の static block) では、(1) の切替も (3) の初期化もしない。
  借りた関数の scope にある同名の束縛へ書かないため。
- switch の判別式だけを親で評価し、全 case の比較と本体を一つの with_scope に入れる。(3) は最初の比較より前に一度だけ走り、
  選ばれない case の関数も初期化される。let、const、class は初期化せず、TDZ のまま残す。
- loop の中の switch では、E までの間、前の回に作った closure が今の回の関数を読む。loop の中の let と同じ既知の欠陥で、
  E の (2) が閉じる。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §14.12.4 | 1–2 | discriminant | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.4 | 3–7,9 | shared CaseBlock and restore | with_scope | ✓ | yes |
| ECMA-262 §14.2.3 | 3.2 | functions of every case, before the first comparison | with_scope, instantiate_functions | CaseBlock only, other blocks are B(b) | yes |
| ECMA-262 §14.2.2 | 1–5,7 | block entry and restore | with_scope | scope only, functions of step 3 are B(b) | yes |
| ECMA-262 §14.12.2 | 4 | no default | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.2 | 5,9,11,15 | before and after default, fallthrough | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.3 | 2–4 | evaluate and compare selector | compile_stmt | ✓ | yes |
| ECMA-262 §14.7.4.2 | 1–6,15 | lexical for scope and restore | compile_for | lexical | yes |
| ECMA-262 §14.7.5.6 | 1–4 | for-in and for-of RHS visibility | compile_for_in / compile_for_of | sync | yes |

### §3.1 User-input touch audit

case 式、宣言の初期化、loop の RHS が同名の束縛を読む。index は解析結果だけから取る。
webref body ecma262 で sec-switch-statement-runtime-semantics-evaluation、sec-block-runtime-semantics-evaluation、
sec-blockdeclarationinstantiation、sec-runtime-semantics-catchclauseevaluation、
sec-runtime-semantics-caseblockevaluation、sec-runtime-semantics-caseclauseisselected、
sec-runtime-semantics-forloopevaluation、sec-runtime-semantics-forinofheadevaluation を照合。K=1、M=9。

## §4. 実装前の赤と対照

VM の関数内で次を実行し、修正前の実測を記録する。下読みの推測値は未確認。

- `let x=1; switch(x){case 1: let x=2;} return x` は 1。
  別 case の let を case 式から初期化前に読むと ReferenceError。入れ子の block と for からは内側の値を読む。
- `function f(g){switch(0){case 0: return typeof g; case 1: function g(){} }}` は f(()=>0) でも f(1) でも "function"。
  前者は現状も "function" だが外側の引数を読んだ値で、初期化なしに scope だけを切り替えると "undefined" になる。
  後者は現状 "number" になるはずの赤。
- `function f(g){switch(1){case typeof g==="function"?1:0: return "hit"; default: function g(){} return "miss"}} f(1)` は "hit"
  (比較式から読む)。`function f(g){switch(typeof g){case "number": return typeof g; case 1: function g(){} }} f(1)` は "function"
  (判別式だけが外側を読む)。`function f(){switch(0){case 0: let c=5; return g(); case 1: function g(){return c} }} f()` は 5。
  async と generator の関数宣言も同じ表で検査する。
- 対照: 通常の block の `{ return typeof g; function g(){} }` の結果はこの PR の前後で同じ ("undefined"、B(b) の既知の欠陥)。
  script と関数の直下の関数宣言は、instantiate_functions へ移す前後で bytecode が同じ。
- Rust で Block、3 種類の loop、switch の index と所有関数、正常時とエラー時の復帰を照合。
  表の欠落は CompileError。既存の別所有者の例と区別する。
- switch で各回の let c を増やす二つの closure の [1,1] は、同じ関数の外側の block に
  let c を置く緑の対照。外側なしは赤。別に外の番兵値が不変で内側の初期値を読めることも確認。
- `function f(){var localOnly; class C {static { {localOnly;} }} return 1} f()` は 1 のまま。
  static block 内 switch でも異なる関数の index を誤って使わず、case に関数宣言があっても外側の同名の束縛に書かない。
- **分岐の限界 (079ff5c3 の gate の IMP 2)**: 正しい scope の let を読むと TDZ の検査が付くので、
  いま compile できる関数が 16 bit の分岐の限界に達し得る (例: 一つの case に let x と x; を 5,000 文、およそ 35,000 byte)。
  分岐幅 PR 1 はこの PR より後なので、その間は限界を超えた関数が panic する。PM 2090 がこの代償を受け入れた
  (理由: 黙って誤る値のほうがはるかに多い)。case の関数宣言は、いままで compile されていなかった本体に加えて、入口に
  一つおよそ 7 byte (Closure、SetLocal、Pop) を足すので、同じ限界に数える。この PR は限界を変えず、既存の panic を隠さない。長距離の二つの試験
  (32 KiB 超の飛び先、64 KiB を超える finally 入口へ generator の .return(9) で入る形) は分岐幅 PR 1 の受入に移す。
- 1338 の後、
  `function f(){let x=0; switch(0){case 1: const x=2; x=3;} return x} f()` は 0。
  一致時のみ TypeError を捕捉。default 前後と fallthrough も検査。
