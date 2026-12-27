# LegacySemantics PR-2 — the strictness determination

**Status**: reviewed by `/elidex-plan-review`, and implemented in the branch that holds this file. Lane: VM P4. Umbrella: `docs/plans/2026-12-vm-legacy-semantics.md` (accepted).
It decides what this PR does (§4 D-4, §6); this plan decides how. A terminal slice: one PR.

Paths without a crate are relative to `crates/script/elidex-js/src/`. Code was read at `0604bf195`, the fixtures of PR-1
at `ed2b33fba` (not landed). Nothing was built or run: each "after" below is a prediction until the tests show it.

## §0. Summary

- The parser puts each body that can have a Directive Prologue into a `CodeBody` (NEW). Its only constructor reads the
  prologue from the source text, so nobody can state the mark. `has_use_strict` goes.
- Scope analysis gives a Script root the strictness of its own directive, and an arrow the strictness of its block body.
- One function answers "is this function strict, and may it be" for functions and for arrows.
- The two errors that read the scope's strictness stop reading it. `FunctionScope::is_strict` goes.
- Behaviour changes in the two places the umbrella names (D-4 rows 2 and 5) and nowhere else. No instruction changes.

## §1. Scope

In: the above; the tests of §5; the renewed dump headers; the comments that become false (§4 D-8).
This is language semantics inside the VM: no entity state, no ScriptSession operation, nothing in `vm/host/` but two tests
(umbrella §0, "Position").
Out: every use of the determination by the compiler (PR-3), and any relaxed syntax (umbrella D-5). §6 has the slots.
Depends on PR-1 (`compiler/bytecode_pins/` and the directive in the tests of strict behaviour).

## §2. Coupled invariants

The pairs of the umbrella's §2 that this PR touches. All others involve an axis (A2, A4, A5) that has no code yet or that
no line of this PR reaches.

| Pair | What this PR must hold |
|---|---|
| A1×A2 | Strictness is a fact of the scope of a site. The scopes of a class (heritage, keys, elements) are strict inside a non-strict function, although the function's flag says non-strict. PR-3 reads the scope. |
| A1×A3 | The determination reads the source and nothing else: no `cfg`, no policy. The code this PR adds is outside every feature. |
| A1×A6 | The accepted syntax does not follow the determination. The two scope errors that read it (R1, R2) become unconditional in the same commit that makes the root truthful; in any other order a script would be accepted that main refuses. |
| A1×A7 | A Script root by its directive, a Module root always strict, a handler by the directive of its own body. The wrapper around a handler is a Script without a directive. |

One more, inside A1: the mark and the statements it speaks about must not come apart. `CodeBody` holds both, gives no
mutable access, and computes the mark when it is made (D-1).

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §11.2.1 Directive Prologues and the Use Strict Directive | — | extent: the initial ExpressionStatements that are one StringLiteral token; ends at the first other statement | `CodeBody::new` (NEW) | ✓ | yes |
| ECMA-262 §11.2.1 Directive Prologues and the Use Strict Directive | — | semicolon written or inserted | `parse_expression_statement` (unchanged) | ✓ | yes |
| ECMA-262 §11.2.1 Directive Prologues and the Use Strict Directive | — | exact code points in both quote kinds, no EscapeSequence, no LineContinuation | `CodeBody::new` (NEW) over the source text | ✓ | yes |
| ECMA-262 §11.2.2 Strict Mode Code | — | global code: by its directive | `scope::analyze` root | ✓ | yes |
| ECMA-262 §11.2.2 Strict Mode Code | — | module code: always | `scope::analyze` root | ✓ | yes |
| ECMA-262 §11.2.2 Strict Mode Code | — | all parts of a class | `visit_class` (unchanged) | ✓ | yes |
| ECMA-262 §11.2.2 Strict Mode Code | — | function code: contained in strict code, or its own directive; arrows included | `function_strictness` (NEW), from `visit_function` and the arrow arm of `visit_expr` | ✗ (eval and the constructors: no entry, slots of the umbrella §5) | yes |
| ECMA-262 §15.2.1 Static Semantics: Early Errors | — | function: directive with non-simple parameters | `function_strictness` (NEW) | ✓ | yes |
| ECMA-262 §15.4.1 Static Semantics: Early Errors | — | the same for a method and a setter | `function_strictness` (NEW) | ✓ | yes |
| ECMA-262 §15.5.1 Static Semantics: Early Errors | — | the same for generators | `function_strictness` (NEW) | ✓ | yes |
| ECMA-262 §15.6.1 Static Semantics: Early Errors | — | the same for async generators | `function_strictness` (NEW) | ✓ | yes |
| ECMA-262 §15.8.1 Static Semantics: Early Errors | — | the same for async functions | `function_strictness` (NEW) | ✓ | yes |
| ECMA-262 §15.3.1 Static Semantics: Early Errors | — | the same for an arrow (missing on main) | `function_strictness` (NEW) | ✓ | yes |
| ECMA-262 §15.9.1 Static Semantics: Early Errors | — | the same for an async arrow (missing on main) | `function_strictness` (NEW) | ✓ | yes |
| ECMA-262 §15.1.3 Static Semantics: IsSimpleParameterList | 1 | pattern, initializer, rest: false; else true | `has_non_simple_params`, over the parameters instead of a `Function` | ✓ | yes |
| ECMA-262 §13.1.1 Static Semantics: Early Errors | — | `eval` / `arguments` as a binding in strict code | `ScopeState::add_binding` (R1), refused in all code | ✗ (non-strict code should accept: `#11-vm-legacy-identifier-forms`) | yes |
| ECMA-262 §15.2.1 Static Semantics: Early Errors | — | duplicate parameters if the parameters are strict (UniqueFormalParameters); the same rule in §15.5.1, §15.6.1, §15.8.1 | `ScopeState::add_binding` (R2), refused in all code | ✗ (non-strict code should accept a simple list: `#11-vm-legacy-identifier-forms`) | yes |
| WHATWG HTML §8.1.8.1 Event handlers | get the current value of the event handler, step 3.9 | OrdinaryFunctionCreate takes strictness from the parsed body (ECMA-262 §10.2.3 step 7) | `handler_script`, `compile_function_expression` (unchanged) | ✓ | yes |

**Breadth**: K=2 specs, M=18 entries (verified 2026-12-27, preflight) → single PR.

### §3.1 User-input touch audit

- `CodeBody::new` indexes the source by the span of a string token that the lexer made, through a checked slice.
- Adjacent existing code: none gets more input than on main. Sources that are newly accepted (D-4 row 2) reach the
  compiler with nothing the compiler does not already see (`function f(a = 1) { "x" }`).

## §4. Design decisions

### D-1 The mark of the directive

**Where it lives.**

| Option | Lens |
|---|---|
| **A** `CodeBody` (NEW, `ast.rs`): the statements and the mark, private, as the type of `Program::body`, `Function::body` and the content of `ArrowBody::Block` | Ideal over pragmatic: only a body that can have a prologue has a mark, so an arrow with an expression body, a static block or a plain block cannot carry one. One issue, one way: one type for all kinds. **Chosen.** |
| B A `bool` field on `Program`, `Function` and `ArrowFunction` | Three fields that anyone in the crate can set, and an arrow with an expression body could say "strict". Rejected. |
| C A side set in `Program`, keyed by body | A second place for a fact of the node. Rejected. |
| D A flag on `Literal::String` or on the token, and the search stays in the scope analysis | Every string of a program carries a fact that a prologue alone needs, and the token gets a field for one reader. Rejected. |

**How it is computed.** `CodeBody::new` (NEW, crate-private) takes the statements, the two arenas and the source bytes. It takes
no mark. It walks the statements from the first and stops at the first that is not `StmtKind::Expression` of an
`ExprKind::Literal(Literal::String(_))`. For each it compares the source text at the literal's span with `"use strict"` and
with `'use strict'`, quotes included. A match sets the mark.

Why that is exact:

- *The text of the token.* A StringLiteral token carries only its cooked atom (`TokenKind::StringLiteral(Atom)`): the
  lexer does not record that an escape occurred. Its span covers the whole token, quotes included (`Lexer::next_token`),
  and `alloc_literal` gives that span to the expression. Equal text leaves no room for an EscapeSequence or a
  LineContinuation. The lexer needs one accessor for its bytes, `Lexer::source` (NEW), and no new token data.
- *A parenthesised string* is `ExprKind::Paren`. A string that starts a longer expression is a member, a call, a binary, a
  sequence. So the one shape above is "consists entirely of a StringLiteral token".
- *ASI.* The statement is already formed when the walk sees it. `'use strict'` before a new line and `+ 1` is a binary
  expression, before a new line and a name it is a directive.
- *A missing semicolon* or an unterminated string is a parse error, and no analysis follows one in `compile_script_if`.

**Who calls it.** `Parser::parse` for the program, and `Parser::parse_function_body` (NEW), which is `parse_block_body` plus
`CodeBody::new`. The three places that parse a function's block call the latter: `parse_function_inner`,
`parse_method_function`, and the block arm of `parse_arrow_body`. Blocks, `try` parts and static blocks keep `parse_block_body`.

**Reading it.** `CodeBody::contains_use_strict` (NEW), after FunctionBodyContainsUseStrict (§15.2.2), ConciseBodyContainsUseStrict (§15.3.2) and
AsyncConciseBodyContainsUseStrict (§15.9.2), all three named in its doc, and the statements through
`Deref` to `[NodeId<Stmt>]`, without `DerefMut`. Existing readers then stay as they are, except the `for` loops of
`scope::analyze`, `visit_function` and the arrow arm, and the `as_slice` call in `compile_function_expression`. No code outside
the crate names the AST (0 hits, verified 2026-12-27 via `git grep -nP 'elidex_js::(ast|scope|parse_|analyze|compiler|Program|Scope|bytecode)'`
without the crate itself; control: `elidex_js::` alone hits 16 files).

**`has_use_strict` is deleted.** Its one caller is `visit_function`; besides that, `visitor.rs` imports it and two comments name
it (verified 2026-12-27 via `git grep -nw has_use_strict`; control: `git grep -nw add_binding` hits).

A syntax slice will need the mark while the prologue is being parsed, because a directive also judges the string before
it (§12.9.4.1, note 2). Today the lexer refuses those escapes in all code, so the mark of the finished body is enough; how the
lexer gets the determination is open by the umbrella's D-5.

### D-2 Every kind of body

"By own mark" means: strict if the code around is strict or the body's mark is set. The mark is always read in
`function_strictness`, except for the two roots.

| Kind | Holds a mark | Parameters and body | Its own name |
|---|---|---|---|
| Script | `Program::body` | root: the mark | — |
| Module | `Program::body` (computed, not read) | root: strict | — |
| Function declaration | `Function::body` | by own mark | refused as `eval` / `arguments` in all code (D-4) |
| Function expression | `Function::body` | by own mark | the same; its name scope keeps the strictness of the code around |
| Generator, async function, async generator | `Function::body` | by own mark | as the two rows above |
| Method, getter, setter, generator and async methods, in an object literal | `Function::body` | by own mark | no binding |
| The same in a class, and a constructor | `Function::body` | strict: the class scope is | no binding |
| Default constructor of a class | no source | strict: `synthesize_default_class_ctor` sets the flag | — |
| Arrow and async arrow, block body | `ArrowBody::Block` | by own mark (on main: only the code around) | — |
| Arrow and async arrow, expression body | cannot | as the code around | — |
| Class static block | cannot (`Vec` of statements) | strict | — |
| Class field initializer | cannot (an expression) | strict | — |

Two notes. A directive needs simple parameters, and a simple list holds no code; so the strictness of the parameters shows
only in their names, which are refused in all code. And §11.2 counts a function's name to its function code; the name
scope does not follow that, which is umbrella D-4 row 9: nothing reads it until the syntax slice judges the name.

### D-3 One function for the strictness of a function

`function_strictness` (NEW, `scope/visitor.rs`) takes the parameters, the body if it is a `CodeBody`, and the span. It reports
the early error if the mark is set and `has_non_simple_params` holds, and returns "code around strict, or mark set".
`visit_function` and the arrow arm call it before they push the scope, so the error comes at the same point and with the same
span as on main for a function, and with the arrow's span for an arrow. The message stays; it says "function", which an
arrow is too. `has_non_simple_params` takes `&[Param]`.

The error stays in scope analysis, where its sibling is. The parser could report it at the end of the body, but that would
turn a scope error of main into a parse error for every kind of function, for no gain.

### D-4 The errors that do not depend on strictness

On main the condition of R1 and R2 is always true: the root is pushed with `true`, and every other scope is pushed with
`true` or with the strictness around it (the calls of `push_scope`, `push_expression_scope` and `push_stmt_scope`). Removing a
condition that is always true changes no result. Row by row:

| Error | Reads strictness on main | After | A script without a directive |
|---|---|---|---|
| `add_binding`: `eval` / `arguments` as let, const, class, parameter, function (R1) | current scope | no | same error |
| `add_binding`: Import, Let, Const, Class against any binding | no | no | same |
| `add_binding`: Var against a lexical one or an import | no | no | same |
| `add_binding`: Function against a lexical one, a catch parameter, an import; another function in a block or a module | no | no | same |
| `add_binding`: Param against an import | no | no | same |
| `add_binding`: Param against a Param (R2) | target scope | no | same error |
| `add_binding`: CatchParam against an import; Implicit never | no | no | same |
| `add_binding`: a lexical name after a `var` that passed through; `declare_var`: the other order | no | no | same |
| Duplicate export name; `arguments` in a static block or a field | no | no | same |
| Directive with non-simple parameters | no, only the directive | the mark | changed as the umbrella names it: rows 2 and 5 |
| Every error of the lexer and the parser | no: neither has the fact (`ParseContext` has no such field) | no | same |

*None is lost.* The parser reports duplicate parameters of every list itself (`check_duplicate_params`, called for formal and
arrow parameters) and `eval` / `arguments` where it reads a binding name. Two readers make no such
check, and R1 alone refuses what they read: the shorthand arm of `parse_object_pattern` (`let {eval} = o`,
`function f({arguments}) {}`, `catch ({eval})`), and `expr_to_pattern` with the rest of an arrow's list (`([eval]) => 1`,
`(a, ...eval) => 1`). So R1 must stay for non-strict scripts, and each form gets a pin.
`var {eval} = o` is refused by neither, a defect for strict code that this PR leaves to `#11-vm-parser-early-error-completeness`.
*None is doubled.* `compile_script_if` returns after a parse error, before the analysis, and no error gets a second reporter.

Row 9 of umbrella D-4 stays: `function eval() { "use strict" }` is refused by the parser for its name in all code.
The words "in strict mode" of the messages stay. For a script without a directive the refusal is VM-defined.

### D-5 What reads strictness after the change

The complete list, from `git grep -nw is_strict -- crates` (2026-12-27; 0 hits under `vm/`, 0 in other crates; control:
`bytecode/disasm.rs` hits):

| Reader | What it does with it |
|---|---|
| `ScopeState::is_strict`, in `push_stmt_scope`, `visit_function_expression`, `function_strictness` (NEW) | passes it on to an inner scope |
| `compile`, `compile_nested_function`, `compile_arrow_function`, `compile_static_block` | copy the root scope's into `FunctionCompiler::new` |
| `FunctionCompiler::finish` | copies it into `CompiledFunction::is_strict` |
| `disassemble_function` | prints `, strict` in the header |

`compile_field_initializer` and `synthesize_default_class_ctor` write a constant `true`, which is right for class code.
`FunctionScope::is_strict` has no reader and is deleted with the second argument of its `new` (3 calls, verified 2026-12-27 via
`git grep -n 'FunctionScope::new'`: one in `build_function_scopes`, two in tests).
So no emitted instruction, no run-time behaviour and no error depends on it. The mark has one more reader, the error of D-3. The
`Debug` text of the types shows the field; a search found no code that compares that text.

`this` does not follow the flag either: `create_closure` chooses `ThisMode` by arrow or not (umbrella §5 row 14).

### D-6 The handler attribute

No code changes here. `handler_script` puts the body in `(function name(event) {` … `})`. That program is one
statement, a parenthesised function, so its prologue is empty and its root becomes non-strict. `compile_function_expression` takes the
name off the function, so no name scope is made. The body is the function's `CodeBody`: a directive that opens the body makes
the handler strict, and nothing around it can. A directive after another statement of the body does not count.

What a page can see: only the two changes of D-4, inside a handler as in a script. A handler with
`(a = 1) => { "use strict" }` is now not parsable and is reported (HTML step 3.7). The wrapper's own code creates
the closure and returns it, and its flag is read by nobody (D-5).

### D-7 The fixtures

`strict.txt` does not change by one byte: every source starts with a directive, so every root is strict and passes it on.

`non_strict.txt` changes in header lines only. At `ed2b33fba` it has 418 headers in 233 sources, all with `, strict`. 396 lose it
and 22 keep it (counted 2026-12-27 with a script that reads `non_strict.txt` and applies D-2 by indentation; PR-1 may
still change the sources, then count again):

- 18 in the `class/` sources: every function but `<script>`. The header of a constructor shows `, strict`, written or default; so does
  that of a method, an accessor, a field initializer and a static block.
- 4 in the `nested/` sources: `f` of `function-only`, `o` and `i` of `outer-only`, `i` of `inner-only`.
- `class/heritage` and `class/computed-key` store to a global from the script's own code. Their `<script>` header loses the word
  although the site is strict: the header is per function (A1×A2). PR-3 must not take the header for the site.

The two files are renewed with the switch of PR-1; `git diff --stat` must then show `non_strict.txt` alone, and the removed and
added lines must be equal after `, strict` is taken out.

Eleven expected headers of a `<script>` lose the word too (verified 2026-12-27 via `git grep -n 'upvalues=0, strict)'`): ten in
`vm/tests/tests_member_reference.rs` (`BYTECODE`), one in `vm/tests/tests_catch_pattern.rs`
(`the_identifier_form_stores_the_value_and_nothing_else`). None of their sources has a directive.

### D-8 Comments that become false

Measured 2026-12-27 at the base: every comment of the crate with "strict", "sloppy" or "14.1.2" (`git grep -niP`), read one by one.
By symbol:

| Place | What is wrong | What it says after |
|---|---|---|
| `scope/mod.rs`, module text | strict mode is detected here | the strictness of each scope comes from the marks of the parser |
| `scope::analyze` | "all code is strict", §10.2.1, §14.1.2 | §11.2.2 for the two roots |
| `ScopeState::add_binding`, two comments | "in strict mode" | refused in all code, until `#11-vm-legacy-identifier-forms` |
| `ScopeState::add_param_placeholder` | "under all-strict code" | two placeholders would collide as duplicate parameters |
| `visit_function_expression` | "all code here is strict" | core runs all code with the strict store; a non-strict one is `#11-vm-legacy-function-name-binding-write` |
| `visit_function` | §14.1.2 | §15.2.1, and the others at `function_strictness` |
| `Parser::parse` | names `has_use_strict` | the comment goes |
| test `arrow_duplicate_param_error` in `parser/arrow.rs` | "arrow functions always strict" | an arrow's parameters are UniqueFormalParameters (§15.3) |
| `finish_delete` (`vm/dispatch_objects.rs`) | "All code is strict" | core runs all code with the strict instructions |
| `global_declaration_instantiation` (`vm/global_env.rs`) | core has no sloppy code | step 12 is `#11-vm-legacy-web-compat-forms` |
| `create_global_var_binding` (`vm/global_env.rs`) | "Core code is always strict" | the bindings of a non-strict eval are `#11-vm-legacy-sloppy-eval-declarations` |
| test `writes_to_the_name_throw_type_error` (`vm/tests/tests_function_expression_name.rs`) | "all code here is strict" | as `visit_function_expression` |
| test `arguments_is_one_binding_apart_from_the_parameters` (`vm/tests/tests_upvalue_identity.rs`) | "this engine is strict only" | `arguments` is unmapped in all code, until `#11-vm-legacy-mapped-arguments` |
| the `Object.prototype.toString` test with "strict-only VM" (`vm/tests/tests_object_constructor.rs`) | the same claim | an unmapped object has the slot too |
| tests `matches_is_readonly` (`vm/tests/tests_match_media.rs`) and the call-mode check of the error constructors (`vm/tests/tests_promise.rs`) | "elidex is strict-only"; "Strict mode is the top-level default" | core runs all code with the strict instructions |
| tests `primitive_this_stays_primitive_number` (`vm/tests/tests_m4_10_2.rs`), `call_with_primitive_this_stays_primitive` (`vm/tests/tests_function_prototype.rs`) | give strict mode as the reason; their functions have no directive | `this` is not coerced in any code, until `#11-vm-legacy-this-coercion` |

| the module text of `parser/grammar_tests.rs` | "in strict code" | the script rows have no directive: "invalid" is what the VM refuses in all code |
| `BindingKind::Implicit` (`scope/mod.rs`) | "strict-mode `eval`/`arguments` restriction" | the restriction holds in all code |
| tests `typed_array_from_iterator_receives_source_as_this` (`vm/tests/tests_typed_array_static.rs`), `a_binding_named_arguments_is_refused` (`vm/tests/tests_arguments_in_parameters.rs`), `delete_prop_string_length_throws` (`vm/tests/tests_m4_11.rs`), `media_query_list_event_defaults_and_readonly` (`vm/tests/tests_match_media.rs`), `var_top_with_an_initializer_throws` (`vm/tests/tests_script_evaluation.rs`); and "strict-only Arguments" in `vm/natives_symbol.rs` | strict code is the reason for a source without a directive | the reason that the row of its kind above gives |

The rule: a comment is corrected if it gives strict code as the reason for what a source without a directive does. The implementation
reads the hits of the search again by this rule, because the list was made by reading.
Not in the umbrella's list: the module text, `add_binding`, the arrow test, and the rows from `tests_upvalue_identity.rs` on. The comments name slots, so commit 2 waits until the ledger has them (umbrella §9; the PM registers).
Only comments change in these tests, no source and no expectation. The comments in the lexer, the parser, `token.rs` and
`StmtKind::With` that say "always strict" speak of the accepted syntax and stay. So do those that
name the "strict-only baseline" of design §14.1. The crate text of `lib.rs` is PR-3's.
The "strict-mode-only" comments of `tests_screen.rs` and `tests_visual_viewport.rs` are corrected by PR-1.

## §5. Tests

New file `scope/strictness_tests.rs`, a child module of `scope` (`scope/tests.rs` has 924 lines). Its helper returns the
strictness of each function root in the order of the walk, the script first (`ScopeAnalysis::function_roots`). On main each entry is
`T`. A row that shows no change on main would pass there; it is among the pins.

### Red first

| # | Source | Main | After |
|---|---|---|---|
| 1 | `x = 1` | T | F |
| 2 | `'use\x20strict'`; `'use str\` + new line + `ict'` | T | F |
| 3 | `('use strict')`; `'use strict' + 1`; `'use strict'` + new line + `.length`; `'use strict', 1` | T | F |
| 4 | `x; 'use strict'`; `{ 'use strict' }`; `; 'use strict'` | T | F |
| 5 | `function f() { 'a'; "b"; 'use strict' }` | T T | F T |
| 6 | `() => { 'use strict' }` and `async () => { "use strict" }` | T T | F T |
| 7 | `() => 'use strict'` | T T | F F |
| 8 | `function f() { 'use strict'; function g() {} } function h() {}` | T T T T | F T T F |
| 9 | each other kind of D-2 (expression, generator, async, async generator, method, getter, setter) with a directive, and without | T T | F T, and F F |
| 10 | `function f() { class C extends (() => 1) { [(() => 2)()]() {} } }` | T T T T T | F F T T T |
| 11 | `class C { static { (() => 1)() } a = () => 2 }` | T T T T T | F T T T T |
| 12 | `(a = 1) => { "use strict" }`, and with `(...a)`, `({a})`, `async (a = 1)` | accepted | scope error, one |
| 13 | `function f(a = 1) { 'use\x20strict' }`, and with a line continuation; a method of the same shape | scope error | accepted, F F |
| 14 | a handler body `'use strict'; x` through `handler_script`: wrapper, handler | T T | F T |
| 15 | a handler body `x; 'use strict'`: wrapper, handler | T T | F F |

One more test reads `Scope::is_strict` of scopes that are no function root (A1×A2), in a script without a directive: the class
scope of `class C extends (x = B) {}` is T; a block in `function f() { 'use strict'; { let a } }` is T; the name scope of
`(function g() { 'use strict' })` is F, as on the row of D-2, and its function T.

Rows 14 and 15 stand beside `handler_script` in `vm/host/event_handler_attrs.rs`, because that function is private there.

`parser/grammar_tests/`: the row `(...a) => { "use strict" }` leaves `KNOWN_DEFECTS`, or `grammar_table` fails. The table gets the
other forms of row 12 as refused and row 13 as accepted, so both changes also go through `compile_script`.

### Kept behaviour: green before and after

| Pin | Why |
|---|---|
| `(function (a, a) {})`, `function f(a, a) {}`, `var eval`, `function eval() { "use strict" }`, `(function eval() { "use strict" })`: a parse error | umbrella list |
| `([eval]) => 1`, `(a, ...arguments) => 1`, `let {eval} = o`, `function f({arguments}) {}`, `try {} catch ({eval}) {}`: no parse error, one scope error | only R1 refuses them (D-4) |
| T for a directive after a BOM, after `#!x` and a new line, after `/* é */`, and before CRLF or U+2028 | the comparison is by a span in bytes |
| R2 alone: the analysis of `function f(a, a) {}` reports one duplicate | the parser hides it in `compile_script` |
| `'use strict'` and `"use strict"` as a script: T, also with a new line and a name after it, and with a comment before the semicolon | text and ASI |
| A module root: T, with and without a directive (`module_is_strict` has the second) | true on main already |
| `function f(a = 1) { 'use strict' }` and the three tests beside it in `scope/tests.rs` | D-3 keeps the error |
| `grammar_table`: its script rows are compiled without a directive, so each refused legacy form is a pin that a non-strict script is refused | A1×A6 |
| `strict.txt` byte-identical; the byte lines of `non_strict.txt` unchanged | R-4 of the umbrella |
| The own page of the umbrella still stops at the undeclared assignment | no behaviour is switched on |

The fixtures run by hand in the default and the `app` row too, as the umbrella asks of each PR; the counts go in the PR body.

### Size

No touched source file is over 1000 lines (`wc -l`, 2026-12-27): `scope/mod.rs` 649, `scope/visitor.rs` 807, `ast.rs` 748, `parser/mod.rs` 778,
`parser/function.rs` 637, `parser/arrow.rs` 522, `parser/object.rs` 374, `parser/stmt.rs` 268, `lexer/mod.rs` 583, `compiler/mod.rs` 378,
`compiler/resolve.rs` 614, `vm/host/event_handler_attrs.rs` 764, `vm/dispatch_objects.rs` 583, `vm/global_env.rs` 640. The fixture text is
a generated table. No split comes first.

Commits: (1) `CodeBody` and the parser, with the reader in `visit_function` moved to it: the acceptance of row 13 turns green here; (2) root, arrow, R1/R2, R5, with
the renewed headers and the comments. Each builds and passes its tests.

## §6. Not in this PR

| What | Receiver |
|---|---|
| `Lowering`, `CompileOptions`, the first difference that acts on the determination | PR-3 of the umbrella |
| Accepting `eval` / `arguments` and duplicate parameters in non-strict code, and judging a function's name by the function | `#11-vm-legacy-identifier-forms` |
| Octal escapes in a string before the directive | `#11-vm-legacy-octal-literals` |
| A silent write to a function expression's own name | `#11-vm-legacy-function-name-binding-write` |
| `this` of a non-strict function | `#11-vm-legacy-this-coercion` |
| The environments of a handler attribute | `#11-event-handler-attribute-edge-cases`, facet 1 |
| Strictness of eval code and of `Function(...)` bodies | `#11-vm-function-constructor-global` |

## §7. Not verified

Nothing was compiled or run. Predictions: the counts of D-7, every "after" of §5, that `([eval]) => 1` reaches the scope analysis
without a parse error, and that `Deref` leaves the other readers of a body unchanged.
