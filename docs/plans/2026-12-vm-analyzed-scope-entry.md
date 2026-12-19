# VM P4 B(a) — Block、for、switch の字句スコープ

2026-12-19、f234e343a、PM 1908、#11-vm-compiler-skips-analyzed-scopes。
PM 2090 の順 (PM 1946 の順を置き換える): 1338 → D7 → X1 → この PR → Slice E → X2 → 分岐幅 PR 1 → K。

## §1. 保つ条件

文の解析で作った scope の中で、その文の名前を解決する。closure と本体の書き込み先を一致させる。
基点の crates/script/elidex-js/src/scope/visitor.rs:71–138 は Block、3 種類の for と
switch の CaseBlock を登録する。compiler/stmt.rs:520 は判別式後も親のままなので、
case 内の宣言が外側に書き込まれ、さらに内側の block も正しく選べない。

X1（`2026-12-vm-abrupt-exit-x1-region-stack.md` §2.4、e1edd716）が ScopeAnalysis の
文 NodeId と役割から scope index を引く表、Try 全体（本体、catch、finally）を担当する。
同じ span の区別、脱出時の名前解決、再開と closure の finally 例は X1 の T5、T16–T18 で検証する。
この PR では Try を変更しない。この PR の時点では finally 本体はまだ複数回出る (X2 は後)。
どの複製も X1 の表の同じ index に入る。
宣言の初期化 B(b)、反復間の capture 分離 B(c) と upvalue 共有はそれぞれ B と E に残す。
既存の handler の範囲、completion の優先順位、slot 割当、bytecode 形式は変えない。

## §2. 変更

- X1 の表に scope/visitor.rs で Block、for、for-in、for-of、switch の index を登録する。
  compiler/stmt.rs から stmt_loop.rs へも文の NodeId を渡し、同じ表を使う。
  ただし対象が func_scopes[fc.func_scope_idx].scope_indices に属することを with_scope の前提とする。
  expr_class.rs:473 の static block 用子 compiler は現状親の関数を借りている。この経路で別関数の
  index を選ばず既存の解決を維持する。static block は 2b で所有関数を修正後、class 本体は K で
  正しい入口を確定した後に適用する。どちらも B(a) の完了範囲に含めない。通常の文は
  span や兄弟の順序に依存せず、同じ文を複数回 compile できる。欠落時に親へ黙って戻さず CompileError とする。
- compiler/function.rs に対象 index と処理を受ける with_scope (NEW) を置く。current_scope_idx を保存、
  切替、処理、Result の成否を問わず復元。上記5種の入口を集約し、
  find_child_block_scope を除く。E はここで入口命令を発行できる。
- switch の判別式だけを親で評価し、全 case の比較と本体を一つの scope に入れる。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §14.12.4 | 1–2 | discriminant | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.4 | 3–7,9 | shared CaseBlock and restore | with_scope | ✓ | yes |
| ECMA-262 §14.2.2 | 1–5,7 | block entry and restore | with_scope | ✓ | yes |
| ECMA-262 §14.12.2 | 4 | no default | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.2 | 5,9,11,15 | before and after default, fallthrough | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.3 | 2–4 | evaluate and compare selector | compile_stmt | ✓ | yes |
| ECMA-262 §14.7.4.2 | 1–6,15 | lexical for scope and restore | compile_for | lexical | yes |
| ECMA-262 §14.7.5.6 | 1–4 | for-in and for-of RHS visibility | compile_for_in / compile_for_of | sync | yes |

### §3.1 User-input touch audit

case 式、宣言の初期化、loop の RHS が同名の束縛を読む。index は解析結果だけから取る。
webref body ecma262 で sec-switch-statement-runtime-semantics-evaluation、sec-block-runtime-semantics-evaluation、
sec-runtime-semantics-caseblockevaluation、sec-runtime-semantics-caseclauseisselected、
sec-runtime-semantics-forloopevaluation、sec-runtime-semantics-forinofheadevaluation を照合。K=1、M=8。

## §4. 実装前の赤と対照

VM の関数内で次を実行し、修正前の実測を記録する。下読みの推測値は未確認。

- `let x=1; switch(x){case 1: let x=2;} return x` は 1。
  別 case の let を case 式から初期化前に読むと ReferenceError。入れ子の block と for からは内側の値を読む。
- Rust で Block、3 種類の loop、switch の index と所有関数、正常時とエラー時の復帰を照合。
  表の欠落は CompileError。既存の別所有者の例と区別する。
- switch で各回の let c を増やす二つの closure の [1,1] は、同じ関数の外側の block に
  let c を置く緑の対照。外側なしは赤。別に外の番兵値が不変で内側の初期値を読めることも確認。
- `function f(){var localOnly; class C {static { {localOnly;} }} return 1} f()` は 1 のまま。
  static block 内 switch でも異なる関数の index を誤って使わない。
- **分岐の限界 (新しい順で開き直した点、079ff5c3 の gate の IMP 2)**: 正しい scope の let を読むと TDZ の検査が付くので、
  いま compile できる関数が 16 bit の分岐の限界に達し得る (例: 一つの case に let x と x; を 5,000 文、およそ 35,000 byte)。
  分岐幅 PR 1 はこの PR より後なので、その間は限界を超えた関数が panic する。PM 2090 がこの代償を受け入れた
  (理由: 黙って誤る値のほうがはるかに多い)。この PR は限界を変えず、既存の panic を隠さない。長距離の二つの試験
  (32 KiB 超の飛び先、64 KiB を超える finally 入口へ generator の .return(9) で入る形) は分岐幅 PR 1 の受入に移す。
- 1338 の後、
  `function f(){let x=0; switch(0){case 1: const x=2; x=3;} return x} f()` は 0。
  一致時のみ TypeError を捕捉。default 前後と fallthrough も検査。
