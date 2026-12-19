# VM P4 B(a)、B(b) — 字句スコープの入口と、入口での関数宣言の初期化

2026-12-20、f234e343a、PM 1908、#11-vm-compiler-skips-analyzed-scopes と
#11-vm-block-declaration-instantiation を閉じ、#11-step9-class-extras の static block の関数の scope (2b の前半) を引き取る。
VM P4 の lane が実装する。

**いまページに見える症状** (a04371f5 で実測、§4)。`switch` の本体か `finally` の本体に書いた let、const、`for (let …)` は、
入れ子の block や loop の中でも、使うと ReferenceError になる。外側に同じ名前の変数があれば、例外なしにその値を書き換える。
arrow の本体と、`if (…) { … }` を含む全部の block に書いた関数宣言は、呼ぶと TypeError (not a function) になる。
`switch (k) { case 1: const y = 5; return y; }` のような普通の code が当たるので、1338 の直後、他の全部より先に入れる。

順: 1338 → この PR (Try、D7、B(b) を含む、VM P4) → iterator drain → X1 (label への jump を含む) → L の parser の部分 → call spread →
Slice E → X2 → 分岐幅 PR 1。K と class の field はこの PR の直後 (PM 2160)。tagged template は Slice E の後。E は DOM lane が持つ。
loop の外の closure が一つの束縛を共有する修正 (branch vm-share-captured-bindings) は、この PR より先に単独で着地する。
1338 (branch dom-js-const-store、`2026-12-vm-const-store.md`) が着地するまでは、その branch を base にする。いまは plan だけがある。
1338 が先なのは、正しい scope を見ると compiler が const を見つけ、1338 の前は実行されない代入でも関数全体を拒むため。

## §1. 保つ条件

文の解析で作った scope の中で、その文の名前を解決する。closure と本体の書き込み先を一致させる。
以下の path は crates/script/elidex-js/src 相対。
基点の scope/visitor.rs:71–174 は Block、3 種類の for、switch の CaseBlock、try の三つの部分を登録する。
compiler/stmt.rs:520 は判別式後も親のまま、finally の各複製も親か脱出元の index のまま compile する。
そのため宣言が外側に書き込まれるか global への代入になり、さらに内側の block も親の子として見つからない。
try と finally は兄弟で span が同じなので、span や兄弟の順序では区別できない。

この PR は次を持つ。

- 文の NodeId と部分から scope index を引く表、全部の形の入口 (Block、3 種類の for、switch、try 本体、catch、finally の全複製)。
- 全部の scope の関数宣言を、その scope に入る時に初期化すること: Block、try 本体、catch 本体 (引数を束縛した後)、
  finally の全複製、switch の全 case、関数の本体 (script、関数、arrow、class の static block)。
- static block の子 compiler が、自分の関数の scope で名前を引き、自分の scope で finish すること。
- class の計算された key を解析が訪ねること (X1 の D7)。

loop の外の upvalue 共有は先行の branch で済んでいる。反復間の capture 分離 B(c) と、「間に loop が無い時だけ共有する」条件の
撤去は E に残す。handler の範囲、脱出の順 (X1)、completion の優先順位、bytecode 形式は変えない。
finally 本体はまだ複数回出る (X2 が一つにする)。slot の割当規則も変えない。

### §1.1 X1 から引き取るもの

DOM lane はこの節から X1 (`2026-12-vm-abrupt-exit-x1-region-stack.md`、e1edd716) を直す。この plan branch では X1 を編集しない。

| X1 の場所 | この PR が引き取る | X1 に残る |
|---|---|---|
| §1 の欠陥の表 | **D4**、**D4b**、**D7** の行と、表の下の D7 の段落。三つともこの PR で閉じる | D1、D1b、D2、D2b、D3、D5、D6 |
| §2 の region の表 | Finalizer の「one finalizer entry」= この PR の compile_finalizer。region が持つのは Try の NodeId だけで足りる | region stack と walk。finally_stack と emit_pending_finally_bodies を region に置き換え、walk から compile_finalizer を呼ぶ |
| §2.4 | 全部: 表、Try の三つの部分、compile_finalizer、欠落時の CompileError、計算された key、1338 が先の理由、catch 節。static block の例外は無くなる (§2) | 「Split with the scope-entry plan」をこの節への参照に替え、static block の例外の文を消す |
| §3 | §14.2.2 の行、§14.15.2 の 2 行 (M は 14 から 11) | 残りの行 |
| §4 の試験 | T5、T16、T17、T18、T19 の全部 | T1–T4、T6–T15 |
| §4 の「一度は赤を見る」表 | finalizer の scope を外側から取る行 (T5)、finally_ip をずらす行 (T16)、key を訪ねない行 (T19) | 残りの行。X1 の後も T5、T16–T19 は緑のまま |
| §6 | commit 2 (D7) の全部、commit 3 の「The table and the finalizer entry」、scope/mod.rs と scope/visitor.rs、旧名の検索の find_child_catch_scope | commit 1、3 の残り、4 |

- **D4** (脱出元の scope で finalizer を compile する) は、emit_pending_finally_bodies が compile_finalizer を呼ぶので閉じる。
  region stack は要らない。どの finalizer を、どの順で、どの handler を残して出すかは変わらず、D3 と D5 は X1 まで残る。
- **D4b** (通常と rethrow の複製が外側の scope で compile される) も同じ関数で閉じる。
- **D7** は §2 の理由でこの PR に要る。直しは visitor の一か所だけで、三つの症状が同時に閉じる。

## §2. 変更

**表**。ScopeAnalysis に (NodeId<Stmt>、部分) から scope index を引く表 stmt_scopes (NEW) を置く。部分 ScopePart (NEW) は
Body (Block、3 種類の for、switch)、TryBlock、Catch、Finalizer。scope/visitor.rs が push_scope の時に登録する。
index は span や兄弟の順序に依存せず、同じ文を複数回 compile できる。

**解析の欠け (D7)**。visit_class_body に、計算された key を持つ全 member (method と field、static も非 static も) の key を、
member の関数や値より前に class の scope で訪ねさせる。この PR に要る理由: 関数と arrow が key の中にあれば、
いまも「no function scope found」の CompileError になる。しかし key の中の class の static block は、関数の scope を引かずに
文を直接 compile する (compiler/expr_class.rs:466–487) ので、
`class C { [(class { static { try {} finally {} } }, 'k')]() {} }` はいま compile できる。表の欠落を CompileError にすると、
key を訪ねない限りこの script 全体が拒まれる。static block が自分の scope を引く時も同じ。
解析の深さの上限 (1024) を超えた後に深さの数が戻らない欠陥も、この PR で直す。parser は `1+1+…` を入れ子と数えないので、
長い式の後の文は全部、解析されないままになる。表の欠落を CompileError にすると、その後に block が一つあるだけで script 全体が拒まれる。
上限より深い所を解析しないことは変えない (stack guard の PR-1 の W-8 が持つ)。
実測 (2026-12-20、1,100 項と 5,000 項で同じ): 修正前は、式の後の関数が CompileError で script ごと拒まれ、block の let は ReferenceError に
なるか、外側の同名の変数を書き換えた。この PR の scope の表だけを入れると、block も CompileError になる。修正後はどれも正しい値。
1,000 項では前後とも正しい。
代入の分割 pattern も解析は訪ねないが、compiler は中の式を出さずに
未対応の例外を出す (compiler/expr_assign.rs:272) ので欠落は起きない。

**with_scope (NEW、compiler/function.rs)**。文の NodeId、部分、呼び出し側の束縛 (catch の引数だけ)、
入口で初期化する関数宣言の文の並び、処理を受ける。
中の順は固定する。

1. 表を引き、current_scope_idx を保存して切り替える。表に無ければ CompileError とし、親へ黙って戻さない。
2. E が閉じる命令を出す位置 (この PR では空)。
3. 呼び出し側の束縛。catch だけが使い、PushException、引数の SetLocal、Pop を出す。他は空。
4. 渡された並びの関数宣言を初期化する。2 の後なので、ここで作る関数は新しい束縛を捕捉する。
5. 処理。
6. Result の成否を問わず index を復元する。

- 表の index が func_scopes[fc.func_scope_idx].scope_indices に無ければ、これも CompileError とする。
  static block が自分の関数の scope を持つ (下) ので、別の関数の index を引く入口は残らず、例外を置かない。
- 全部の入口を with_scope に集め、find_child_block_scope と find_child_catch_scope を両方消す。
  終わった時、fc.current_scope_idx への代入は with_scope の中だけに残る。

**switch**。判別式だけを親で評価し、全 case の比較と本体を一つの with_scope に入れる。全 case と default の consequent を
source 順につないだ並びを渡すので、4 は最初の比較より前に一度だけ走り、選ばれない case の関数も初期化される。
let、const、class は初期化せず、TDZ のまま残す。

**loop の中の関数宣言**。E までの間、loop の中のどの block でも、前の回に作った closure が今の回の関数を読む。
loop の中の let と同じ既知の欠陥 (#11-vm-per-iteration-loop-environment) で、E の 2 が閉じる。先行の共有の規則はここを悪化させない:
create_upvalue_chain は束縛の種別を見ず、束縛の scope の in_loop だけで one_binding を偽にする。loop の中の Block、switch、
Try の三つの部分の scope は push_scope の時に in_loop になるので、関数の束縛も共有されず、closure ごとの cell のまま。

**Try**。try 本体と catch は with_scope を直接呼ぶ。catch は引数の束縛を 3 に置くので、関数の初期化はその後になる
(§14.15.2 step 5 の後の step 7)。引数なしと識別子の引数だけを扱い、分割引数は row 0bc に残る。

- finally は compile_finalizer (NEW、compiler/stmt.rs) 一つで compile する。Try の文の NodeId を受け、AST から finalizer の文を取り、
  Finalizer の部分で with_scope に入る。通常の複製 (catch がある形と無い形)、二つの rethrow の複製、
  return / break / continue が脱出の途中に展開する複製の全部がこれを通る。
- fc.finally_stack は役割を変えず、要素を文の並びから Try の NodeId に替える。push と pop の位置、
  emit_pending_finally_bodies が内側から外側へ回る順、その間だけ stack を短くすることも変えない。
  展開した複製の後は、with_scope が脱出元の index に戻す。
- handler の finally_ip は compile_finalizer を呼ぶ前の pc のままなので、E が 2 に足す命令も generator の .return(v) で通る。

**関数宣言の初期化**。instantiate_functions (NEW、compiler/expr_function.rs) 一つで行う。compiler/mod.rs:105–144 と
compiler/expr_function.rs:207–248 にある同じ loop をここへ移す。文の並びの直下の関数宣言だけを順に compile し、
Closure、SetLocal (script では今と同じく SetGlobal もある)、Pop を出す。stack の増減はゼロで、switch の判別式が下に残っていてもよい。
compiler/stmt.rs:31–39 の宣言の位置は何もしないまま残す。

- var と関数の slot を undefined にする同じ loop も三つある (compiler/mod.rs:88–103、compiler/expr_function.rs の二か所)。
  initialize_var_slots (NEW、同 file) 一つにし、引数の処理の前という今の位置で呼ぶ。
- 関数の本体は compile_body (NEW、同 file) 一つで compile する。instantiate_functions、文の並び、末尾の ReturnUndefined の順で、
  いま script、compile_nested_function、arrow の block 本体に同じ形が三つある。呼び出し側は引数と arguments の準備だけを持つ。
  instantiate_functions を呼ぶのは compile_body と with_scope の二か所になる。
- **arrow**: compile_arrow_function には初期化の loop が無く、`() => { return g(); function g(){} }` の g は undefined のまま。
  compile_body を通すと直る。式だけの本体は変わらない。
- **static block**: 子 compiler (compiler/expr_class.rs:473–484) は、
  解析が static block を関数の境界としている (scope/visitor.rs:555) のに、
  囲む関数の二つの index で名前を引き、囲む関数の scope で finish する。この三つを自分のものに替える。
  find_func_scope_for_span が ScopeKind を引数に取り (NEW)、ScopeKind::StaticBlock と member.span で引く。見つからなければ CompileError。
  本体は initialize_var_slots と compile_body で compile する (§15.7.12 step 2–3)。
  **呼び出しは変えない**。いまも class の評価ごとに Op::Closure が新しい関数を作り、upvalue は囲む frame から取るので、
  finish が写す表が正しくなれば外側の変数はそのまま捕捉される。Op::CallMethod は constructor を receiver にして呼ぶので this は class のまま、
  普通の呼び出しなので new.target は undefined のまま。home object は frame にいまも無く、super の読み書きと一緒に 2b と super の子に残る。
  static block の中の `new.target` を parser が拒むこと (parser/primary.rs:468–478) も変えない。
- **static block から読む class 自身の名前** (`class C { static { C.x = 1 } }`) は、この PR の後も動かない。いまは必ず ReferenceError。
  後は内側の束縛を捕捉するが、compile_class がそれを初期化するのは全 member の後 (compiler/expr_class.rs:496–520) なので undefined が読める。
  順を直すのは親表の K。`this.x = 1` は動く。
- 並びは、Block、try 本体、catch、finally が本体の文、switch が全 case と default の consequent を渡す。
  3 種類の for の頭部の scope に関数宣言は無いので、for だけが空の並びを渡す。
- 関数の名前は block の scope にだけ束縛する。block の外へ写す処理 (§14.2.3 と §10.2.11 の Normative Optional の段) は
  strict の core に入れない。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §14.12.4 | 1–2 | discriminant | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.4 | 3–7,9 | shared CaseBlock and restore | with_scope | ✓ | yes |
| ECMA-262 §14.2.3 | 3.1–3.2 | bindings from the analysis, functions initialized at entry: Block, try, catch, finalizer copies, CaseBlock before the first comparison | with_scope, instantiate_functions | ✓ | yes |
| ECMA-262 §14.2.2 | 1–5,7 | entry and restore of a block, a try body, every finalizer copy | with_scope, compile_finalizer | ✓ | yes |
| ECMA-262 §14.12.2 | 4 | no default | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.2 | 5,9,11,15 | before and after default, fallthrough | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.3 | 2–4 | evaluate and compare selector | compile_stmt | ✓ | yes |
| ECMA-262 §14.7.4.2 | 1–6,15 | lexical for scope and restore | compile_for | lexical | yes |
| ECMA-262 §14.7.5.6 | 1–4 | for-in and for-of RHS visibility | compile_for_in / compile_for_of | sync | yes |
| ECMA-262 §14.15.2 | 1–5,7–9 | identifier parameter, then the functions and statements of the body | with_scope | ✓, patterns and step 6 are row 0bc | yes |
| ECMA-262 §14.15.2 | 1 | catch without parameter | with_scope | ✓ | yes |
| ECMA-262 §14.15.3 | 1–6 | the scope of the finalizer on every way into it | compile_finalizer | scope only, how often and in which order is X1 | yes |
| ECMA-262 §10.2.11 | 37 | functions of a function body, arrows included | compile_body, instantiate_functions | ✓ | yes |
| ECMA-262 §15.7.12 | 2–3 | functions and statements of a static block, no arguments | initialize_var_slots, compile_body | step 6 is not lowered anywhere | yes |

### §3.1 User-input touch audit

case 式、宣言の初期化、loop の RHS、finally の本体が同名の束縛を読む。index は解析結果だけから取る。
webref body ecma262 で sec-switch-statement-runtime-semantics-evaluation、sec-block-runtime-semantics-evaluation、
sec-blockdeclarationinstantiation、sec-runtime-semantics-catchclauseevaluation、sec-try-statement-runtime-semantics-evaluation、
sec-runtime-semantics-caseblockevaluation、sec-runtime-semantics-caseclauseisselected、
sec-runtime-semantics-forloopevaluation、sec-runtime-semantics-forinofheadevaluation、sec-functiondeclarationinstantiation、
sec-runtime-semantics-evaluateclassstaticblockbody を照合。
K=1、M=14。

## §4. 実装前の赤と対照

**実測** (a04371f5、1 回の実行)。4 行目は script の直下で、他は `(() => { … })()` の中で動かした。

| 本体 | 今の値 | 正しい値 |
|---|---|---|
| `switch (1) { case 1: const y = 5; return y; }` | ReferenceError (y is not defined) | 5 |
| `switch (1) { case 1: { const y = 5; return y; } }` | ReferenceError | 5 |
| `switch (1) { case 1: for (let i = 0; i < 2; i++) { if (i) return i; } }` | ReferenceError (i) | 1 |
| `let r; switch (1) { case 1: const y = 5; r = y; } r;` | ReferenceError | 5 |
| `switch (1) { case 1: const y = 5; return [1].map(() => y)[0]; }` | ReferenceError | 5 |
| `const y = 9; switch (1) { case 1: const y = 5; } return y` | 5 (外側を黙って書き換える) | 9 |
| `let r = 0; try { } finally { for (let i = 0; i < 3; i++) r += i; } return r` | ReferenceError (i) | 3 |
| `let r = 0; try { } catch (e) { } finally { const k = 4; r = k; } return r` | ReferenceError (k) | 4 |
| `const k = 9; try { } finally { const k = 4; } return k` | 4 (外側を黙って書き換える) | 9 |

緑の対照も同じ実行から取る: finally の中の `var k = 4; r = k` は 4、finally の中の `[1,2].forEach((v) => { const w = v; r += w; })` は 3、
catch 本体の `const k = 4; r = k` は 4、`const k = 9; try { const k = 4; } finally { return k; }` は 9。
以下で値の出所を書いていない「現状」は code の読みで、実装の最初の commit で実測に替える。

**switch**

- 別 case の let を case 式から初期化前に読むと ReferenceError。入れ子の block と for からは内側の値を読む。
- `function f(g){switch(0){case 0: return typeof g; case 1: function g(){} }}` は f(()=>0) でも f(1) でも "function"。
  前者は現状も "function" だが外側の引数を読んだ値で、初期化なしに scope だけを切り替えると "undefined" になる。
  後者は現状 "number" になるはずの赤。
- `function f(g){switch(1){case typeof g==="function"?1:0: return "hit"; default: function g(){} return "miss"}} f(1)` は "hit"
  (比較式から読む)。`function f(g){switch(typeof g){case "number": return typeof g; case 1: function g(){} }} f(1)` は "function"
  (判別式だけが外側を読む)。`function f(){switch(0){case 0: let c=5; return g(); case 1: function g(){return c} }} f()` は 5。
  async と generator の関数宣言も同じ表で検査する。
- switch で各回の let c を増やす二つの closure の [1,1] は、同じ関数の外側の block に
  let c を置く緑の対照。外側なしは赤。別に外の番兵値が不変で内側の初期値を読めることも確認。
- `function f(){let x=0; switch(0){case 1: const x=2; x=3;} return x} f()` は 0 (1338 が前提)。
  一致時のみ TypeError を捕捉。default 前後と fallthrough も検査。

**Try** (番号は X1 のもの、§1.1 で引き取る)

- **T5**: 外側、try 本体、catch の引数、finally のそれぞれに番兵の x を置き、finalizer から直接と closure で読み書きする。
  各々が自分の x だけを見る。finalizer へは正常終了、return、break、continue、throw で入り、二重の finalizer、static block の中
  でも見る。`catch (x)` と外側の x は、外側が不変。
  `let x = 0; try {} finally { const x = 2; if (false) x = 3 } return 1` は 1、代入が実行される形は TypeError (1338 が前提)。
  X1 の前なので、残った handler (D1)、throw する finalizer の二重実行 (D3)、try の中だけの jump (D5) を踏まない形にする:
  break と continue の対象は try の外の while か for、脱出で入る finalizer は throw せず、脱出の後に同じ frame で throw しない。
- **T16**: `function* g() { let x = 1; try { yield 0 } finally { let x = 2; yield x } return x }` を最初の yield から
  next()、.return(9)、.throw(e) で再開すると、2 の後に 1、9、e。async の形は try の中の await が成功と拒否の両方で、
  finalizer の中で 2、後で 1。catch の中からの .return は X2 のもの。
- **T17**: finalizer の let c を捕捉する closure を 2 回の実行で保存し、それぞれ増やすと [1,1]。try の前に置いた同じ block と比べる。
- **T18** (Rust): 下の表の試験の一部。一つの finalizer の全複製が同じ index で compile され、終わった後とエラーの後に元の index へ戻る。
  複製についての部分は X2 で終わる。

**表と解析** (Rust と JS)

- Block、3 種類の loop、switch、Try の三つの部分の index と所有関数、正常時とエラー時の復帰を照合。
  try と finally の index は別。表の欠落も、別の関数の index も CompileError。
- **T19** (D7): `class C { [(() => 'k')()]() {} }` が動き method が k を持つ。key だけで使う arguments が届く。
  static block の中の key の arguments は早期エラー。key の中の class の static block に try / finally、block、for、switch を置いた
  上の例が compile でき、static の field の key でも同じ。この static block の例はいま compile できるので、退行の対照でもある。

**static block** (現状は code の読み、* は親表の 2b の行の実測)

- `function f(){var localOnly; class C {static { {localOnly;} }} return 1} f()` は 1 のまま。localOnly は upvalue になる。
- 隔離: `function f() { var v = 'outer'; class C { static { var v = 'inner' } } return v }` は 'outer' のまま (*)。
  `let v = 1; class C { static { let v = 2; globalThis.out = v } }` の out は 2 で、外側の v は 1 のまま。
- 捕捉: `var out = ''; class C { static { out = 'ran' } } out` は "ran" (現状 "" *)。`let n = 0; class C { static { n = 1 } } n` は 1
  (現状 ReferenceError *)。`function g() { let x = 'outer'; let read; class C { static { let x = 'inner'; read = () => x } } return [x, read()] }` は
  ['outer', 'inner'] (現状 ReferenceError *)。二段の関数の外の変数も、static block の中の arrow から読み書きできる。
- 関数: 下の「関数の本体」の組を、直下と、中の Block、switch、try、catch、finally で試す。宣言より前の呼び出し、generator、async、
  外から見えないこと。`class C { static { globalThis.out = typeof g; function g(){} } }` の out は "function" (現状 "undefined")。
  case に関数宣言があっても外側の同名の束縛に書かない。
- this は class、中の arrow の this も class。入れ子の class の static block は自分の this を見る。
- loop の中の class: 各回の static block は自分の frame を持つので、`for (…) { class C { static { let c = 0; r.push(() => ++c) } } }` の
  二つの closure は [1,1]。同じ static block の中の二つの closure は c を共有する (先行の共有の規則で、static block は loop の深さを 0 から
  数え直す)。loop の中で static block の外にある let は、E までの間 closure ごとの cell のまま (#11-vm-per-iteration-loop-environment)。
- `arguments` の早期エラーは解析が出すので変わらない (直下と arrow の中は SyntaxError、中の普通の関数では使える)。`await` の早期エラーは
  親表の A の子のもの。module mode に入れない今は、この PR で届くようにはならない。
- **class 自身の名前** (K までの値を記録する試験): `class C { static { globalThis.out = typeof C } }` の out は仕様では "function"、
  この PR の後は "undefined"。K がこの期待値を替える。
- **初期化前の読み** (一つの後退を記録する試験、#11-vm-upvalue-tdz-check を名指す): `{ class C { static { x } } let x = 1 }` は仕様では
  ReferenceError。いまは囲む関数の let と class をいつ読んでも ReferenceError になるので、この形だけ偶然正しい。この PR の後は、普通の関数からの
  読みと同じく undefined が読める。

**関数の本体**

実測 (a04371f5、別の 1 回の実行)。

| 式 | 今の値 | 正しい値 |
|---|---|---|
| `(() => { function foo() { return 1; } return foo(); })()` | TypeError (not a function) | 1 |
| `(() => { return typeof foo; function foo() {} })()` | "undefined" | "function" |
| `(() => { async function foo() {} return typeof foo; })()` | "undefined" | "function" |
| `(() => { { function foo() { return 1; } return foo(); } })()` | TypeError (not a function) | 1 |
| `(function () { if (true) { function foo() { return 1; } return foo(); } })()` | TypeError (not a function) | 1 |

緑の対照も同じ実行から取る: 普通の関数、object の method、class の constructor の直下の関数宣言は呼べて 1。

次の各場所で同じ組を試す: Block、arrow の本体、try 本体、catch 本体、finally (全部の入り方)、switch、static block (上)。

- 宣言より前の呼び出しが動く。generator の宣言は next() が、async の宣言は Promise が返る。
- 場所の外では名前が見えない。外側に束縛が無ければ `typeof g` は "undefined"、外側に `g = 1` があれば 1 のまま。
- catch は引数を読む関数と、外側の同名の束縛。finally は `function f(g){ try {} finally { return typeof g; function g(){} } } f(1)` が "function"。
- arrow では async arrow、引数を捕捉する関数、引数と同名の関数、callback の arrow でも見る。式だけの本体は bytecode が同じ。
- **loop** (既知の欠陥を記録する試験、#11-vm-per-iteration-loop-environment を名指す):
  `(function(){ const r=[]; for (let i=0;i<2;i++) { function g(){ return i } r.push(() => g) } return r[0]() === r[1]() })()` は
  仕様では false、E までは true (code の読み)。E がこの期待値を false に替える。
- 対照: script と関数の直下の関数宣言は、compile_body へ移す前後で bytecode が同じ。

### §4.1 分岐の限界

この PR は bytecode を増やすので、いま compile できる関数が 16 bit の限界 (jump は ±32 KiB、handler の位置は 64 KiB) を超えて
compiler が panic し得る。分岐幅 PR 1 まではその状態が続く。PM はこの代償を、Try、arrow、block の関数宣言も含めて受け入れた
(PM 2090、PM 2151。理由: そのような関数は、もう少し大きければ今も panic する)。この PR は限界を変えず、既存の panic を隠さない。

増える分 (opcode の幅からの計算、実測ではない):

- 内側の let、const を読む文 `x;` は、外側の引数か var を読む今の 4 byte (GetLocal、PopCompletion) から、TDZ の検査 (CheckTdz) が付いて 7 byte。
- 関数宣言は、今は 0 byte で本体も compile されない。この PR の後は入口に 7 byte (Closure、SetLocal、Pop) と、本体の compile。
- finally ではどちらも複製の数だけ増える。脱出 (return、break、continue) ごとに複製が一つ増える。

**実装が出す測定**。main (この PR の base) で compile でき、この PR の後に panic する最小の生成例を探し、source の byte 数と、限界を超える区間の bytecode の
byte 数をこの節に書く。commit 1 が main で、最後の commit がこの PR で同じ生成器を動かす。生成器は三つの形を、大きさを変えて走査する。

| 形 | 最小になる見込みの理由 | main で通る最大 | PR で panic する最小 |
|---|---|---|---|
| (i) 入れ子の finally: `try{}finally{` を d 段重ね、最も内側に `let x=0;` と `x;` を m 個。x は引数にもある | 複製が段ごとに 2 倍になるので、source が最も短いと見込む | 10 段で m=10 (183 byte) | 10 段で m=7 (177 byte、handler の位置 65,607) |
| (ii) loop の中の一つの finally: `while(c){try{if(a)break; …}finally{let x=0;x;…}}`、break が k 個、`x;` が m 個 | 入れ子なしでは k と m の積で増える | k=27 で m=277 (902 byte) | k=27 で m=159 (666 byte、jump −32,802) |
| (iii) 一つの block: `if(c){function a0(){} …}` か、一つの case に `let x` と `x;` | 複製なし。7 byte × およそ 4,700 で 32 KiB | 関数 8,192 個 (走査の上限、限界に届かない)。case の読み 8,188 個 (16,419 byte) | 関数 4,682 個 (83,188 byte、jump 32,774)。case の読み 4,680 個 (9,403 byte、jump 32,773) |

実測は 2026-12-20、`scope_entry_branch_limits` を commit 1 (9b339f5a8) と 022f4b023 で走らせた。複製が無い時と k が 1 の時、
通る `x;` の数はおよそ 4/7 になる (case で 8,188 → 4,679、脱出 1 つの finally で 2,725 → 1,557)。4 byte の読みが 7 byte になる計算と合う。
main でも名前を正しく引けていた普通の block の let は、前から 7 byte なので変わらない。

(i) の形は人も道具もまず書かない。(ii) は、早い脱出が多く後始末の長い関数を bundler が一つにまとめた時の形に近い。
測った最小の例が、bundler が普通に出し得る形なら、分岐幅 PR 1 をこの PR の近くへ前倒しする。その判断は PM に上げる。
長距離の二つの試験 (32 KiB 超の飛び先、64 KiB を超える finally 入口へ generator の .return(9) で入る形) は分岐幅 PR 1 の受入に移す。

### §4.2 code gate の指摘と、残す限界

2026-12-20 の code gate (441d3381f) の後に、この PR で直すもの:

- 関数の本体、script、static block の直下に同じ名前の関数が二つあれば、最後の宣言だけを初期化する (§10.2.11 step 14、§16.1.7 step 8)。
  これまでは script 全体を拒んでいた。block と module の直下では、仕様どおり拒む (§8.2.6、§8.2.10)。
- 左に深い二項式は、左辺を loop でたどって解析する。深さの上限より奥の class や関数も scope を持つ。
- 入口の所有者の確認は、昇順の scope_indices を二分探索する。

残すもの:

- 既定値の式の closure が、引数と同名の本体の関数を見る (#11-vm-parameter-environment-instantiation)。
- 同じ scope に二度目に入る時、束縛が未初期化に戻らない (Slice E、#11-vm-per-iteration-loop-environment)。
- 捕捉した束縛を初期化前に読んでも例外にならない (#11-vm-upvalue-tdz-check)。
- catch の引数と、catch の直下の同名の関数の衝突を拒まない (DOM lane の parser の PR)。

## §5. 実装の commit の順

どの commit でも、いま正しい結果を誤りに変えず (例外は §4 の static block の初期化前の読みだけ)、一つの文の中で宣言と読みが別の scope を見る状態も作らない。順はこの二つで決まる。

- **block、try、catch の関数宣言 (6) を、static block (7)、switch (8)、finally (9) より前に置く**。最後に置くと途中で退行する。
  switch と finally の中の block は、いま span の検索で見つからず外側の scope のまま compile されるので、
  `function f(g){ switch(0){ case 0: { return typeof g; function g(){} } } } f(()=>0)` は外側の g を読んで "function" になる。
  8 が CaseBlock に入ると中の block も見つかり、初期化されない内側の g を読んで "undefined" に変わる。6 が先にあれば "function" のまま。
  finally の中の block、try、catch でも同じことが 9 で起き、static block の中の block では 7 で起きる。
- **static block の所有を直す 7 を、with_scope (8) より前に置く**。後に置くと、別の関数の index の例外を一度作って消すことになる。
- **finally の直下の関数宣言は 9 の中で渡す**。9 が finalizer の scope に入るのと同時でないと、同じ退行が直下の宣言で起きる。
- **switch と finally の切替 (8、9) を、Block と loop を表へ移す 10 より先に置く**。先に表へ移すと、switch の中の block だけが CaseBlock を
  見て、case の宣言はまだ外側に書かれる。8 と 9 の後なら、表への移行で bytecode は変わらない。

| # | 内容 | 振る舞い | file |
|---|---|---|---|
| 1 | §4 の赤と対照、§4.1 の生成器と main での測定。出力は PR の本文に置く | 変えない | vm/tests/ の新しい file、vm/tests/mod.rs |
| 2 | 計算された key を訪ねる (D7、T19 の JS の部分) | 変わる | scope/visitor.rs、scope/tests.rs |
| 3 | 表 stmt_scopes を全部の形で埋める。compiler はまだ読まない | 同じ | scope/mod.rs、scope/visitor.rs、scope/tests.rs |
| 4 | initialize_var_slots、instantiate_functions、compile_body。script と関数を移し、arrow は initialize_var_slots だけ | bytecode が同じ | compiler/mod.rs、compiler/expr_function.rs |
| 5 | arrow の block 本体を compile_body に通す | 変わる | compiler/expr_function.rs |
| 6 | Block、try 本体、catch が、今の入口のまま instantiate_functions を呼ぶ。span の検索で scope が見つからない時 (switch と finally の中、static block) は呼ばない | 変わる | compiler/stmt.rs |
| 7 | static block が自分の関数の scope を使い、compile_body を通る | 変わる | compiler/expr_class.rs、compiler/expr_function.rs |
| 8 | with_scope と switch、case の関数宣言 | 変わる | compiler/function.rs、compiler/stmt.rs |
| 9 | Try の三つの部分を with_scope に、compile_finalizer、finalizer の関数宣言、finally_stack の要素。find_child_catch_scope を消す | 変わる | compiler/stmt.rs |
| 10 | Block と 3 種類の for を with_scope に移し、find_child_block_scope を消す。§4.1 の PR での測定と、この memo の表への記入 | bytecode が同じ | compiler/stmt.rs、compiler/stmt_loop.rs、この memo |

7 は 2 の、8 と 9 は 2 と 3 の後でなければならない (表の欠落が CompileError になるため)。
先行の共有の修正 (branch vm-share-captured-bindings) も scope/mod.rs と scope/visitor.rs の loop を変えるので、その着地後の main から始める。

**行数**。compiler/stmt.rs は 708 行。二つの検索関数、保存と復元、finalizer の 4 か所の loop が消え、compile_finalizer と
with_scope の呼び出しが増える。差はおよそ数十行以内の見込みで、1,000 行を超えない。compiler/function.rs は 504 行、
scope/visitor.rs は 675 行、compiler/expr_class.rs は 657 行、compiler/expr_function.rs は 336 行で、どれも超えない。先行の分割は要らない。

host、DOM、ECS には触れない。解析と compiler の内部だけを変える。
