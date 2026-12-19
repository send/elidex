# VM 1338 — const への書き込みを実行時に拒む

PM 1913、f234e343a。#11-vm-const-assignment-runtime-throw。PM 1935 の順で X1 の前に着地する。
親は 2026-07-vm-p4-slot-ledger.md の同 slot。以下のパスは crates/script/elidex-js/src 相対。

## §1. 書き込み時の判定

識別子の解決結果と用途 (初期化 / 代入) から compiler が書き込みを一度判定する。
local は現在 scope から見つけた LocalInfo.kind、upvalue は同じ解決が返した index の
UpvalueInfo.kind を使う。compiler/resolve.rs の create_upvalue_chain は中間関数にも source_kind を伝える。
global の同名探索を追加しない。import の代入は既存の別件。初期化は InitLocal と既存の格納を通す。
代入は local の CheckTdz を先に出し、const なら書き込みの位置で TypeError を投げて格納しない。
この PR の local TDZ 保証は初回の入口。再入時の未初期化復元は Slice E (1358)、
未初期化の upvalue は #11-vm-upvalue-tdz-check に残る。

## §2. 同じ PR で扱う経路

- compiler/expr_assign.rs の compile_identifier_store は Syntax の CompileError を除く。
  RHS 評価後に上の判定を使う。複合代入の演算、論理代入の短絡は書き込みより先。
- compiler/expr_ops.rs の prefix / postfix 更新は immutable の場合、IncLocal / DecLocal を出さず、
  読み出し、ToNumeric、増減を経た格納位置で同じ拒否を発行する。変換中の例外を優先する。
  既存の emit_update_sequence の Add は文字列連結にもなるため ToNumeric の代用にしない。
  可変の更新経路と戻り値は保持する。
- compiler/stmt_loop.rs の for-in/of の識別子左辺も共用。値を取得後、body の前に投げる。
  for-of の既存 handler を通し IteratorClose も観測。宣言の loop head は別に初期化する。
- compiler/stmt_destructure.rs の compile_pattern_store は現状4 caller がすべて宣言。
  初期化の用途を明示して同じ判定を通し、初期化を拒まない。未接続の分割代入をつなぐのは 0bc の子。
  local / upvalue 双方について判定を直接テストし、架空の JS 経路や未使用の分岐を増やさない。
- 既存の ThrowUnsupported は定数の文言を VmError::type_error にする。命令と読み手を
  ThrowTypeError に一般化し、既存の未実装構文の発行 helper と文言を維持する。
  vm/dispatch.rs の throw_error から catch / finally に届かせる。opcode の幅と順番を保つ。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §9.1.1.1.5 | 3–5 | uninitialized, mutable, immutable | compile_identifier_store | lexical | yes |
| ECMA-262 §13.15.2 | 1.5,9 | assignment and compound | compile_identifier_store | identifier | yes |
| ECMA-262 §13.15.2 | 6 | logical store or short circuit | compile_identifier_store | identifier | yes |
| ECMA-262 §13.4.2.1 | 2–6 | postfix increment | expr_ops.rs | identifier | yes |
| ECMA-262 §13.4.3.1 | 2–6 | postfix decrement | expr_ops.rs | identifier | yes |
| ECMA-262 §13.4.4.1 | 2–6 | prefix increment | expr_ops.rs | identifier | yes |
| ECMA-262 §13.4.5.1 | 2–6 | prefix decrement | expr_ops.rs | identifier | yes |
| ECMA-262 §14.7.5.7 | 8.7,8.9 | assignment head, abrupt close | compile_forin_left_binding | sync | yes |
| ECMA-262 §14.7.5.7 | 8.8 | lexical initialization | compile_pattern_store | sync | yes |

### §3.1 User-input touch audit

K=1、M=9。webref body ecma262 で上記各節を照合。RHS、変換、iterator が JS を呼べる。
実行されない store で関数全体を拒まず、先に起きた例外を置き換えない。

## §4. 実装前の赤と対照

- tests_core_eval.rs:603 の is_err を catch 内の e.name === "TypeError" と元値保持に替える。
  local、子と孫からの代入、複合・論理、前後の ++ / --、for-in/of の各経路で let と const を比較。
  内側の同名 let、分岐不成立、短絡で RHS 未実行、RHS の副作用一回と throw、変換中の throw を対照にする。
- 初回の初期化前の local への代入は e.name === "ReferenceError"。for (const x of [1]) の本体の x=2 は TypeError。
  外側の const を左辺にした for-of は本体0回、iterator.return 一回。空列では投げない。
- const [x]=[1] は 1。分割代入 [x]=[2] の TypeError 単独は証拠にしない。
  0bc の接続時に let では 2 になることと対で確認。未選択の switch case の回帰は B(a) で検査する。

- §7.1.3 step 2 の対照。宣言済みの log と `const x={ [Symbol.toPrimitive](h){log.push(h);return 1n} }; x++`
  で hint は number、変換は1回。変換部の単体試験でも BigInt を保持して増減できることを確認する。
  変換が固有の値を throw すればその値が優先する。ToNumber の BigInt 拒否による偽陽性を防ぐ。
- 型別 prototype と e.constructor === TypeError の照合は #11-vm-native-error-prototypes が受け持つ。
  この PR はその着地を待たない。return 時に展開した finally の throw で同じ finally が再実行される
  問題は #11-vm-finally-body-emitted-twice の範囲。二回の副作用を正解として固定しない。
