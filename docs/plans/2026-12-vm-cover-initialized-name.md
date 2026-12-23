# VM P4 — parser: `{x = 1}` は、object literal が式のまま残った時だけ誤り

2026-12-24、51a3f1f27 (main) の code を読んで書いた。path は、docs で始まるもの以外は crates/script/elidex-js/src 相対。cargo は動かしていない。仕様は `.claude/tools/webref` で引いた。
単独の PR で、3p (`docs/plans/2026-12-vm-parser-function-context.md`) より前に着く。木の形、compiler、VM は変えない。

**今の欠陥**: `parse_assignment_expression` (parser/expr.rs) が、残った `cover_init_span` を式の終わりで誤りにする。`=>`、`of`、`in`、外側の `=` を見る前なので、`({x = 1}) => x`、`({x = 1}, z) => x` (この 2 つは実測)、
`async ({x = 1}) => x`、`for ({x = 1} of a);`、`[{x = 1}] = a`、`({a: {x = 1}} = o)` が構文エラーになる。

**決めたこと**: 新しい仕組みは足さない。main の `duplicate_proto` (literal の node の番号 → `Span` の表) が、同じ §13.2.5.1 の重複 `__proto__` で既にこの問いを解いている。1 つの表に両方を持たせる。
1. `duplicate_proto` を `cover_errors: BTreeMap<u32, CoverErrors>` に改名する。`CoverErrors` (NEW、parser/mod.rs) は `duplicate_proto: Option<Span>` と `initialized_name: Option<Span>` の 2 欄。`parse_object_literal` (parser/object.rs) が、
   自分の literal の最初の `{x = 1}` を local に持ち、node を作った後に、どちらかがあれば 1 回入れる。重複 `__proto__` と同じ形。
2. `cover_init_span`、`parse_assignment_expression` の中の検査、`parse_infix` の `Eq` の枝で消す所を削除する。
3. 消すのは今ある 2 箇所だけ: `accept_cover_pattern` (代入の `=` と `for` の in / of の頭) と、`expr_to_pattern` の `Object` の枝 (arrow の引数)。どちらも行ごと消すので、2 つの誤りの扱いが分かれない。
4. 残ったものは `parse` の終わりの loop が報告する。1 つの literal につき各種類で最大 1 つ、node の番号の順 (内側と左が先)、同じ literal では `__proto__` が先。文言は今のまま。
5. **arrow の引数で pattern になれない形を誤りにする** (parser/pattern.rs、parser/arrow.rs)。`expr_to_pattern` を使うのは arrow の引数だけで、読んだ literal の行を全部消すので、直さないと今は誤りの `([({x = 1})]) => x` と
   `({...{x = 1}}) => x` が通るようになる。引数の要素は BindingElement (§14.3.3) で、括弧も member も無い。
   - `expr_to_pattern` の `Paren` と `Member` の枝を削る。どちらも既にある終わりの枝の「Invalid destructuring assignment target」になる。`expr_to_param` の `Paren` の誤りは、中が object / array の時だけでなく、いつも出す。
   - object の spread の枝: 結果が識別子でなければ、`parse_object_pattern` と同じ「Object rest element must be an identifier」の誤り (BindingRestProperty は `... BindingIdentifier`)。
   今は通る不正な `([({x})]) => x`、`([(x)]) => x`、`((x)) => x`、`({a: b.c}) => 1`、`([a.b]) => 1`、`({...{x}}) => x` も誤りになる (仕様どおり)。この 6 つも試験に入れる。

**arrow の引数の末尾の comma** (§13.2、`( Expression ,opt )`): `(a,) => a` と `async (a,) => a` を通す。comma を知るのは括弧を読む 2 箇所だけ (`parse_sequence(true)`、parser/expr.rs)。`=>` の無い `(a,)` と rest の後の comma は誤り。`async(a,)` は引数 1 個の呼び出し。
変異: `=>` 無しで comma を通す → `(a,);`。rest の後で通す → `(a, ...b,) => a`。

**同じ PR で直す、parser が拒んでいた正しい形**

| 形 | 仕様 | 直し (parser、lexer) |
|---|---|---|
| 識別子で始まる式文の comma (`a(), b()`) | §13.16、§14.5 | label は `:` の先読みで決め、他は式文 |
| 通常の文字の escape (`"\$"`) | §12.9.4 NonEscapeCharacter | その文字を値にする |
| `a.default / 2` | §12 の goal symbol | `.` / `?.` の後の予約語は名前 |
| `do;while(a)b()` | §12.10.1 | do-while の後の `;` は同じ行でも補う |
| `class C { static(){} }` | §15.7 | `(` `=` `;` `}` の前の `static` は名前 |
| `async => 1`、`for await (async of c)` | §15.3、§14.7.5 | `async x =>` 以外の `async` は識別子 |
| `yield*` の後の改行 | §14.4 | `yield*` は operand が必須 |
| `class C extends new B {}` | §15.7 | heritage は LeftHandSideExpression |

**式を pattern か代入の target にする所の全部** (code で確かめた)

| 所 | 行が消えるか |
|---|---|
| `=` の左、`for` の in / of の頭 | `accept_cover_pattern`。array の要素と rest、object の値を下る。計算 key、object の spread、`Member`、`Paren` には下らないので、その中の行は残る |
| 自分の `=` を持つ要素 (`[{x = 1} = {}] = a`) | その `=` で消えている。右辺は見ない |
| 複合・論理の代入、`++` / `--` | 消さない (pattern を許さない。§13.15.1) |
| arrow の引数 (`expr_to_param`、`expr_to_pattern`) | `expr_to_pattern`。既定値、計算 key、`Member` の中は見ない |
| `var` などの宣言、関数の引数、`(...rest) =>`、`async (...rest) =>`、catch | 始めから `parse_binding_pattern_direct` で読むので literal の行ができない。既定値の中の literal は式なので残る |

**報告が終わりになることの影響**: parse の途中で `errors` を読むのは `error_at` の上限 (`MAX_ERRORS`) だけで、結果を読む側 (`compile_script_if` など) は `parse` の後に空かを見る。文法の誤りがあれば先に並ぶ。`aborted` を立てる 4 箇所はどれも先に誤りを
1 つ積む (`recover_to_statement_start` は、ただ 1 つの呼び出し元の `parse_switch_statement` が積む) ので、終わりの loop を飛ばしても誤りのまま。parser は読み直しをしないので、同じ literal の行が 2 つできることも無い。

## §1. Spec coverage map

parser/expr_tests_validation.rs に 2 つの表の試験を書く (「正しい」は誤り 0 件、「誤り」は文言も見る)。実行は vm/tests/tests_destructuring_param.rs に 1 つ: `(({x = 1}) => x)({})` → 1、`(({a: {x = 1}}) => x)({a: {}})` → 1、
`(({f = ({y = 2}) => y}) => f({}))({})` → 2。代入と `for` の頭の分割は compiler が未対応 (`#11-vm-assignment-target-completeness`) なので parse だけを見る。

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §15.3.1 Static Semantics: Early Errors | must cover ArrowFormalParameters | 正しい: `({x = 1}) => x`、`({x = 1}, z) => x`、`({a: {x = 1}}) => x`、`([{x = 1}]) => x`、`(...[{x = 1}]) => x`、`({f = ({y = 2}) => y}) => f`。誤り: `([({x = 1})]) => x`、`({...{x = 1}}) => x`、`({a: ({x = 1}).y}) => 1` | `expr_to_pattern` | ✓ | yes |
| ECMA-262 §15.9.1 Static Semantics: Early Errors | must cover AsyncArrowHead | 正しい: `async ({x = 1}) => x`。誤り: `async({x = 1})` | 同上 | ✓ | yes |
| ECMA-262 §13.15.1 Static Semantics: Early Errors | must cover AssignmentPattern | 正しい: `({x = 1} = o)`、`[{x = 1}] = a`、`[...[{x = 1}]] = a`。誤り: `({x = 1}) = o`、`({x = 1} += 1)` | `accept_cover_pattern` | ✓ | yes |
| ECMA-262 §13.15.5.1 Static Semantics: Early Errors | 入れ子の target | 正しい: `({a: {x = 1}} = o)`、`[{x = 1} = {}] = a`。誤り: `({a: ({x = 1}).y} = o)`、`({a: ({x = 1})} = o)`、`({...{x = 1}} = o)`、`({a: b = {x = 1}} = o)`、`({[{x = 1}]: b} = o)` | 同上 | ✓ (literal の行の分) | yes |
| ECMA-262 §14.7.5.1 Static Semantics: Early Errors | must cover AssignmentPattern | 正しい: `for ({x = 1} of a);`、`for ({x = 1} in a);`、`for ([{x = 1}] of a);`。誤り: `for ({x = 1};;);`、`for (({x = 1}) of a);`、`for (b of {x = 1});` | 同上 (parser/control_flow.rs) | ✓ | yes |
| ECMA-262 §13.2.5.1 Static Semantics: Early Errors | CoverInitializedName | 誤り (各 1 件): `({x = 1})`、`({x = 1, y = 2})`、`f({x = 1})`、`({x = 1}).y`、`({x = 1}) + 1`、`let {a = {x = 1}} = o`、`(a = {x = 1}) => a`。`[{x = 1}, {y = 2}]` は 2 件。`({x = 1, __proto__: a, __proto__: b})` は 2 件、`= o` を付ければ 0 件 | `parse_object_literal`、`parse` の終わり | ✓ (この 2 項) | yes |

今ある `cover_init_name_*` と `proto_setter_*` の試験はそのまま通る。変異: `accept_cover_pattern` を `for` の頭で呼ばない → `for` の行。`Paren` の枝を戻す / spread の誤りを抜く → §15.3.1 の誤りの行。`Paren` に下る → `({a: ({x = 1})} = o)`。

**file**: parser の mod.rs、object.rs、pattern.rs、arrow.rs、expr.rs、expr_tests_validation.rs と vm/tests/tests_destructuring_param.rs。どれも 1000 行未満。**終端**: 誤りを入れる所 1 つ、消す所 2 つ、報告する所 1 つで、上の表が消す側の枝の全部。
