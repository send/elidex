# VM P4 B(a) — Block、for、switch、try の字句スコープ

2026-12-20、f234e343a、PM 1908、#11-vm-compiler-skips-analyzed-scopes。VM P4 の lane が実装する。

**いまページに見える症状** (a04371f5 で実測、§4)。`switch` の本体か `finally` の本体に書いた let、const、`for (let …)` は、
入れ子の block や loop の中でも、使うと ReferenceError になる。外側に同じ名前の変数があれば、例外なしにその値を書き換える。
`switch (k) { case 1: const y = 5; return y; }` のような普通の code が当たるので、1338 の直後、他の全部より先に入れる。

順: 1338 → この PR (Try を含む、VM P4) → D7 → iterator drain → X1 (label への jump を含む) → L の parser の部分 → call spread →
Slice E → X2 → 分岐幅 PR 1 → K。tagged template は Slice E の後。E は DOM lane が持つ。
D7 の直しはこの PR に入る (§2) ので、D7 の段に残る実装は無い。
loop の外の closure が一つの束縛を共有する修正 (a233042e5、branch の head は 6cf2ed9b4) は、この PR より先に単独で着地する。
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
- switch の本体にある関数宣言と、関数の本体 (script、関数、arrow) の直下の関数宣言の初期化。
- class の計算された key を解析が訪ねること (X1 の D7)。

**B(b) との境** (#11-vm-block-declaration-instantiation)。通常の Block、try 本体、catch 本体、finally 本体の関数宣言の初期化は、
Try の scope がこの PR に入っても B(b) が持つ。この PR の後も、その関数は block の中で undefined のまま。
switch だけを先に持つ理由は、比較と本体を CaseBlock の scope に入れると、いま外側の同名の束縛に届いている読みが、
初期化されない内側の slot に変わるため。同じ変化は finally でも起き、この PR では残る: finally の直下に関数宣言があり、
外側に同名の束縛があると、finally の中の読みが外側の値から undefined に変わる (仕様では内側の関数)。B(b) がここを閉じる。

loop の外の upvalue 共有は a233042e5 で済んでいる。反復間の capture 分離 B(c) と、「間に loop が無い時だけ共有する」条件の
撤去は E に残す。handler の範囲、脱出の順 (X1)、completion の優先順位、bytecode 形式は変えない。
finally 本体はまだ複数回出る (X2 が一つにする)。slot の割当規則も変えない。

### §1.1 X1 から引き取るもの

DOM lane はこの節から X1 (`2026-12-vm-abrupt-exit-x1-region-stack.md`、e1edd716) を直す。この plan branch では X1 を編集しない。

| X1 の場所 | この PR が引き取る | X1 に残る |
|---|---|---|
| §1 の欠陥の表 | **D4**、**D4b**、**D7** の行と、表の下の D7 の段落。三つともこの PR で閉じる | D1、D1b、D2、D2b、D3、D5、D6 |
| §2 の region の表 | Finalizer の「one finalizer entry」= この PR の compile_finalizer。region が持つのは Try の NodeId だけで足りる | region stack と walk。finally_stack と emit_pending_finally_bodies を region に置き換え、walk から compile_finalizer を呼ぶ |
| §2.4 | 全部: 表、Try の三つの部分、compile_finalizer、欠落時の CompileError、計算された key、static block の例外、1338 が先の理由、catch 節 | 「Split with the scope-entry plan」をこの節への参照に替える |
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
key を訪ねない限りこの script 全体が拒まれる。代入の分割 pattern も解析は訪ねないが、compiler は中の式を出さずに
未対応の例外を出す (compiler/expr_assign.rs:272) ので欠落は起きない。

**with_scope (NEW、compiler/function.rs)**。文の NodeId、部分、入口で初期化する関数宣言の文の並び、処理を受ける。
中の順は固定する。

1. 表を引き、current_scope_idx を保存して切り替える。表に無ければ CompileError とし、親へ黙って戻さない。
2. E が閉じる命令を出す位置 (この PR では空)。
3. 渡された並びの関数宣言を初期化する。2 の後なので、ここで作る関数は新しい束縛を捕捉する。
4. 処理。
5. Result の成否を問わず index を復元する。

- **別の関数に属する index**。static block の子 compiler (compiler/expr_class.rs:473) は、現状親の関数を借りている。
  表の index が func_scopes[fc.func_scope_idx].scope_indices に無ければ、1 の切替も 3 の初期化もせず、入った時の index のまま
  処理だけを行う。既存の解決を維持し、借りた関数の同名の束縛へ書かない。これは「index はあるが別の関数のもの」の例外で、
  欠落とは別。static block は 2b が所有関数を、class 本体は K が入口を直した後に適用し、この PR の完了範囲に含めない。
  static block の直下の関数宣言の初期化も 2b に残る。
- 全部の入口を with_scope に集め、find_child_block_scope と find_child_catch_scope を両方消す。
  終わった時、fc.current_scope_idx への代入は with_scope の中だけに残る。

**switch**。判別式だけを親で評価し、全 case の比較と本体を一つの with_scope に入れる。全 case と default の consequent を
source 順につないだ並びを渡すので、3 は最初の比較より前に一度だけ走り、選ばれない case の関数も初期化される。
let、const、class は初期化せず、TDZ のまま残す。
loop の中の switch では、E までの間、前の回に作った closure が今の回の関数を読む。loop の中の let と同じ既知の欠陥で、E の 2 が閉じる。

**Try**。try 本体と catch は with_scope を直接呼ぶ。catch は PushException、引数の SetLocal、Pop を処理の中に置く。
引数なしと識別子の引数だけを扱い、分割引数は row 0bc に残る。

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

- 関数の本体は compile_body (NEW、同 file) 一つで compile する。instantiate_functions、文の並び、末尾の ReturnUndefined の順で、
  いま script、compile_nested_function、arrow の block 本体に同じ形が三つある。呼び出し側は引数と arguments の準備だけを持つ。
  instantiate_functions を呼ぶのは compile_body と with_scope の二か所になる。
- **arrow**: compile_arrow_function には初期化の loop が無く、`() => { return g(); function g(){} }` の g は undefined のまま。
  compile_body を通すと直る。式だけの本体は変わらない。
- この PR で並びを渡すのは switch だけ。Block、try 本体、catch、finally は空の並びを渡す。3 種類の for の頭部の scope に
  関数宣言は無いので、for は B(b) の後も空のまま。B(b) は Block、try 本体、finally に本体の文の並びを渡し、
  catch は引数を束縛した後 (§14.15.2 step 5 の後の step 7) に本体の並びで instantiate_functions を呼ぶ。
  with_scope と instantiate_functions の形、switch の呼び出しは B(b) で変わらない。

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §14.12.4 | 1–2 | discriminant | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.4 | 3–7,9 | shared CaseBlock and restore | with_scope | ✓ | yes |
| ECMA-262 §14.2.3 | 3.2 | functions of every case, before the first comparison | with_scope, instantiate_functions | CaseBlock only, other blocks are B(b) | yes |
| ECMA-262 §14.2.2 | 1–5,7 | entry and restore of a block, a try body, every finalizer copy | with_scope, compile_finalizer | scope only, functions of step 3 are B(b) | yes |
| ECMA-262 §14.12.2 | 4 | no default | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.2 | 5,9,11,15 | before and after default, fallthrough | compile_stmt | ✓ | yes |
| ECMA-262 §14.12.3 | 2–4 | evaluate and compare selector | compile_stmt | ✓ | yes |
| ECMA-262 §14.7.4.2 | 1–6,15 | lexical for scope and restore | compile_for | lexical | yes |
| ECMA-262 §14.7.5.6 | 1–4 | for-in and for-of RHS visibility | compile_for_in / compile_for_of | sync | yes |
| ECMA-262 §14.15.2 | 1–5,7–9 | identifier parameter and body in the catch scope | with_scope | patterns and step 6 are row 0bc | yes |
| ECMA-262 §14.15.2 | 1 | catch without parameter | with_scope | ✓ | yes |
| ECMA-262 §14.15.3 | 1–6 | the scope of the finalizer on every way into it | compile_finalizer | scope only, how often and in which order is X1 | yes |
| ECMA-262 §10.2.11 | 37 | functions of a function body, arrows included | compile_body, instantiate_functions | static blocks are 2b | yes |

### §3.1 User-input touch audit

case 式、宣言の初期化、loop の RHS、finally の本体が同名の束縛を読む。index は解析結果だけから取る。
webref body ecma262 で sec-switch-statement-runtime-semantics-evaluation、sec-block-runtime-semantics-evaluation、
sec-blockdeclarationinstantiation、sec-runtime-semantics-catchclauseevaluation、sec-try-statement-runtime-semantics-evaluation、
sec-runtime-semantics-caseblockevaluation、sec-runtime-semantics-caseclauseisselected、
sec-runtime-semantics-forloopevaluation、sec-runtime-semantics-forinofheadevaluation、sec-functiondeclarationinstantiation を照合。
K=1、M=13。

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
  (前後で同じ) でも見る。`catch (x)` と外側の x は、外側が不変。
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
  try と finally の index は別。表の欠落は CompileError で、別所有者の例外と区別する。
- **T19** (D7): `class C { [(() => 'k')()]() {} }` が動き method が k を持つ。key だけで使う arguments が届く。
  static block の中の key の arguments は早期エラー。key の中の class の static block に try / finally、block、for、switch を置いた
  上の例が compile でき、static の field の key でも同じ。この static block の例はいま compile できるので、退行の対照でもある。
- `function f(){var localOnly; class C {static { {localOnly;} }} return 1} f()` は 1 のまま。
  static block 内の switch と finally でも異なる関数の index を誤って使わず、case に関数宣言があっても外側の同名の束縛に書かない。

**関数の本体**

- `(() => { return g(); function g(){ return 1 } })()` は 1。現状: **code の読みでは TypeError、実行待ち**。
  async arrow、引数を捕捉する関数、引数と同名の関数、callback の arrow でも見る。式だけの本体は bytecode が同じ。
- 対照: 通常の block、try、catch、finally の `{ return typeof g; function g(){} }` (外側に g なし) の結果は "undefined"。B(b) の既知の欠陥で、この PR の
  受入にも退行にも数えない。script と関数の直下の関数宣言は、compile_body へ移す前後で bytecode が同じ。

**分岐の限界 (079ff5c3 の gate の IMP 2)**。正しい scope の let を読むと TDZ の検査が付くので、
いま compile できる関数が 16 bit の分岐の限界に達し得る (例: 一つの case に let x と x; を 5,000 文、およそ 35,000 byte)。
finally では複製ごとに増える。分岐幅 PR 1 はこの PR より後なので、その間は限界を超えた関数が panic する。
PM 2090 がこの代償を B(a) について受け入れた (理由: 黙って誤る値のほうがはるかに多い)。
case と arrow の関数宣言は、いままで compile されていなかった本体に加えて、入口に
一つおよそ 7 byte (Closure、SetLocal、Pop) を足すので、同じ限界に数える。この PR は限界を変えず、既存の panic を隠さない。長距離の二つの試験
(32 KiB 超の飛び先、64 KiB を超える finally 入口へ generator の .return(9) で入る形) は分岐幅 PR 1 の受入に移す。

## §5. 実装の commit の順

どの commit でも、一つの文の中で宣言と読みが別の scope を見る状態を作らない。そのため switch と finally の切替を、
Block と loop を表へ移すより先に置く (親の index が正しければ、span の検索は内側の block を正しく見つける)。
Block と loop を先に表へ移すと、switch の中の block だけが CaseBlock を見て、case の宣言はまだ外側に書かれる。

| # | 内容 | 振る舞い | file |
|---|---|---|---|
| 1 | §4 の赤と対照。赤の出力は PR の本文に置く | 変えない | vm/tests/ の新しい file、vm/tests/mod.rs |
| 2 | 計算された key を訪ねる (D7、T19 の JS の部分) | 変わる | scope/visitor.rs、scope/tests.rs |
| 3 | 表 stmt_scopes を全部の形で埋める。compiler はまだ読まない | 同じ | scope/mod.rs、scope/visitor.rs、scope/tests.rs |
| 4 | instantiate_functions と compile_body。script と関数だけ移す | bytecode が同じ | compiler/mod.rs、compiler/expr_function.rs |
| 5 | arrow の block 本体を compile_body に通す | 変わる | compiler/expr_function.rs |
| 6 | with_scope と switch、case の関数宣言 | 変わる | compiler/function.rs、compiler/stmt.rs |
| 7 | Try の三つの部分、compile_finalizer、finally_stack の要素。find_child_catch_scope を消す | 変わる | compiler/function.rs、compiler/stmt.rs |
| 8 | Block と 3 種類の for を with_scope に移し、find_child_block_scope を消す | bytecode が同じ | compiler/stmt.rs、compiler/stmt_loop.rs |

7 は 2 と 3 の後でなければならない (表の欠落が CompileError になるため)。6 も同じ。
共有の修正 (6cf2ed9b4) も scope/mod.rs と scope/visitor.rs の loop を変えるので、その着地後の main から始める。

**行数**。compiler/stmt.rs は 708 行。二つの検索関数、保存と復元、finalizer の 4 か所の loop が消え、compile_finalizer と
with_scope の呼び出しが増える。差はおよそ数十行以内の見込みで、1,000 行を超えない。compiler/function.rs は 504 行、
scope/visitor.rs は 675 行、compiler/expr_function.rs は 336 行で、どれも超えない。先行の分割は要らない。

host、DOM、ECS には触れない。解析と compiler の内部だけを変える。
