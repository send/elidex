# VM ES modules, PRs M1a-1 and M1a-2 — module source: early errors, scope, bytecode

Written 2026-12-30. Umbrella: `docs/plans/2026-12-vm-es-modules.md` (called U; its decisions are not argued again). The
code was read at 1e90d29c3, which has private names PR 1 and PR 2; M0 (7dc8faab6) was read as a diff. Both PRs are built
on top of all three. File names are relative to `crates/script/elidex-js/src` unless they start with `docs/`, `crates/`
or `.claude/`. No cargo command was run. What was not checked is in §9.

**Goal.** The source text of a module becomes a `CompiledModule`: two functions and a table of declarations, or a
SyntaxError. Nothing runs one yet: M1b makes the record, the environment and the run.

## §1. Scope
**Two PRs**, in this order. M1a is the name for both.

| | M1a-1: what is refused | M1a-2: what it compiles to |
|---|---|---|
| In | one reading of `async(`; the early errors of ECMA-262 §16.2.1.1, §16.2.2.1 (first rule) and §16.2.3.1; the 26 Module rows of `KNOWN_DEFECTS` that are not about import attributes; HasTLA, set by the parser | `compile_module` and `CompiledModule`; every top-level binding of a module as a module slot; `*default*`; the three ops that address a slot |
| Sections | §4.1, §4.2 | §4.3 to §4.7 |
| Scripts | 44 rows of the grammar table become right | no change |
| Right alone because | it only refuses or accepts source and changes no instruction | no module code can run (below) |

**Outside.** The environment, link, evaluation, imports at run time: M1b. Import attributes and the second rule of
§16.2.2.1: M6a. The refusal of a top-level `await` before any code: M1b (U §4.11); the TypeError that the compiler emits
there today stays until then. `import.meta`: M1c.

**Landing.** M0 and private names PR 2 → M1a-1 → M1a-2 → M1b. No page sees a difference from modules. Scripts change
with M1a-1 only: 44 forms that the grammar table lists as wrong become right, 35 of them refused and nine accepted
(§4.1, rules S, N, the calls of `async`, the comma after a rest, and rules 12, 13, 15 and 16 of §4.2). Other forms have no row yet and get
one, for example: `function f(a = new.target){}` is accepted (N), and a rest parameter that is not the last one of an arrow is refused (§4.2, 1).

**What the crate shows.** `CompiledModule` hands out nothing that can run. Its two functions are `pub(crate)`, and no
public function returns a `CompiledFunction` or a `CompiledScript` of a module. Public are the declarations, which are
data, and the text of `disassemble_module`. This is the final form: only the module record of M1b runs a body, and a
host needs the requests, the error and a handle of the record. So "after M1a no module code can run" (U §5) holds by
type. The arms of the three ops answer with an internal error all the same, for bytecode that is made by hand.
`compile_module` is `pub`, so the compile path needs no `allow`. The source text and the line starts join the struct in
M1b with their reader.

**test262.** Neither PR builds a runner. No file of the suite is in the tree, and a runner needs a harness, a pinned
copy of the suite and, for most module tests, a loader: `#11-vm-test262-runner`. Until then the grammar table and §6 are
the guard.

## §2. Coupled invariants
- **S1 one address.** A top-level binding of a module has one address, its module slot. It is never a frame local and
  never an upvalue.
- **S2 one position.** The index in the root scope's `bindings`, the index in the table's `slots` and the operand of the
  op are the same number. A name has one slot.
- **S3 two functions.** Each top-level function declaration is created by the instantiation function and by nothing
  else. Everything that is evaluated is in the body and nowhere else.
- **S4 no silent item.** A module item compiles to its Evaluation (§16.2.3.7), or the specification gives it none.
- **S5 refused first.** A source with an early error that §4.2 lists has no `CompiledModule`. The two forms of `await`
  in parameters that §9 names are the known exceptions.
- **S6 state at run time.** The compiler does not decide whether a slot is initialised or can be written. The op does.
- **S7 scripts as before.** A valid script compiles to the same instructions.
- **S8 one name.** A name is in the table once; slots, imports and exports have its index.

| Pair | Where they meet | How it holds |
|---|---|---|
| S1 × S3 | a function declared at the top uses another top-level name | the name is a slot, so the function captures nothing and can be made at link, before the body ran |
| S1 × S2 | `var a; var a` | the second `var` adds no binding at a Module root (§4.3), so positions have no gap and no twin |
| S1 × S7 | the predicate that takes root names out of the frame | it was true for a Global root and is now true for a Module root too; a script has no Module root |
| S2 × S4 | `export default 1` | `*default*` is a binding of the root like any other; without it the value has no slot |
| S2 × S5 | `export { a }` with no `a` | the table looks each local name up in the root; the early error makes sure that it is there |
| S3 × S4 | `export function f(){}`, `export default function(){}` | the body emits nothing for them; the instantiation function has them; the test counts each `Closure` once |
| S3 × S5 | `var f; function f(){}` | an early error, so a slot has never two makers |
| S5 × S2 | more than 65,536 top-level names | `module_index` gives an error of kind ResourceLimit before any code is made |
| S6 × S1 | a write to an import or a `const` | the op gets the value after the right side ran, so the order of §13.15.2 holds without a case in the compiler |
| S6 × S3 | the body reads `f` before its declaration | the slot was initialised by the other function; the body has no TDZ code at all |
| S5 × S7 | rules S and N and the reading of `async(` touch the parser of scripts | they only refuse or accept source; a source that was right gives the same tree |
| S8 × S4 | an exported import has many aliases | each entry has the index of one name, so the table grows with the source and not with their product |

## §3. Spec coverage map
| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §16.2.1.1 | all ten bullets; ModuleExportName | §4.2 has one row for each | parser, `add_binding`, `visit_export` | ✓ | yes |
| ECMA-262 §16.2.2.1 | first bullet | two imports of one name | `add_binding` | ✗ (M6a) | yes |
| ECMA-262 §16.2.3.1 | both bullets | a string; a reserved word; each with and without `as` | `parse_export_specifiers` | ✓ | yes |
| ECMA-262 §13.1.1 | the bullets on `eval`, `arguments`, `await` in a Module, and reserved words | binding, reference, label, shorthand, a parameter's default | `check_reserved_binding`, `check_shorthand_name` (NEW) | ✓ | yes |
| ECMA-262 §15.7.1 | ClassStaticBlockStatementList Contains `await` | an AwaitExpression, `for await` | `note_await` (NEW) | ✓ | yes |
| ECMA-262 §8.5.1 | ArrowFunction 1–3, ClassStaticBlock 1 | `new.target` through an arrow; not through a static block | `CodeContext::new_target` (NEW) | ✓ | yes |
| ECMA-262 §15.9 | CoverCallExpressionAndAsyncArrowHead | a call; an arrow, re-read when `=>` follows; the rest parameter last and without a default | `parse_async_arrow_or_call`, `reinterpret_as_arrow_params` | ✓ | yes |
| ECMA-262 §16.2.1.7.1 | 1–11 | errors; an exported import becomes indirect (10.a.ii); star; HasTLA | `compile_module` (NEW), `declarations` (NEW) | ✓ | yes |
| ECMA-262 §16.2.1.4 | all productions without a WithClause | first occurrence; a repeated request | `declarations` (NEW) | ✗ (M6a) | yes |
| ECMA-262 §16.2.1.3.1 | 1–8 | no attributes until M6a, so step 1 decides | the map from specifier to request | ✗ (M6a) | yes |
| ECMA-262 §16.2.2.2 | all | declaration with and without a clause | `declarations` (NEW) | ✓ | yes |
| ECMA-262 §16.2.2.3 | all productions | default, namespace, named, renamed | `declarations` (NEW) | ✓ | yes |
| ECMA-262 §16.2.3.4 | all productions | var, declaration, three defaults, named | `declarations` (NEW) | ✓ | yes |
| ECMA-262 §16.2.3.5 | all productions | `*`, `* as`, names with and without a module | `declarations` (NEW) | ✓ | yes |
| ECMA-262 §8.2.1 | ExportDeclaration and the unnamed declarations | `*default*` | `visit_export` | ✓ | no |
| ECMA-262 §8.2.3 | all | only `const` is constant; `*default*` is not | `SlotKind` (NEW) | ✓ | no |
| ECMA-262 §16.2.3.7 | six productions | declaration; default function; default class, named or not; default expression, anonymous function or not | `compile_export` (NEW) | ✓ | yes |
| ECMA-262 §16.2.1.14 | all | an import is empty | `compile_stmt` | ✓ | yes |
| ECMA-262 §16.2.1.7.3.1 | 24.a.iii | the function objects; the bindings are M1b's | `instantiation` (NEW) | ✗ (M1b) | yes |
| ECMA-262 §15.2.4 | both productions | the name `default` | `instantiation` (NEW) | ✓ | no |
| ECMA-262 §9.1.1.1.4 | 1–4 | first value of `let`, `const`, class, function, `*default*` | `Op::InitModuleVar` (NEW) emitted | ✗ (M1b runs it) | yes |
| ECMA-262 §9.1.1.1.5 | 3–5 | not initialised; mutable; immutable | `Op::SetModuleVar` (NEW) emitted | ✗ (M1b runs it) | yes |
| ECMA-262 §9.1.1.5.1 | 3–5 | indirect; not initialised; value | `Op::GetModuleVar` emitted | ✗ (M1b runs it) | yes |

**Breadth.** One specification, 23 rows. Most rows are productions of one table or one walk.

**Split decision.** Two PRs, §1. M1a-1 is the only part that changes what a script may say, so it is reviewed apart from
the 650 lines that do not. M1a-2 is one piece: ops, slots, `*default*` and the table have no order in which one is right
without the others.

### §3.1 User-input touch audit
The input is source text of any origin. (a) *Depth*: the parser stops at `MAX_NESTING_DEPTH`. An export declaration
holds a declaration, and that goes through `compile_stmt` and its `check_step`. Module items are a flat list; the three
new walks over them are loops, and names of patterns come from `Parser::collect_binding_names`, which has a stack of its
own and no recursion. So M1a adds no recursive function to the compiler. (b) *Counts*: slots are u16 with an error
above; requests and entries are bounded by the source size and by `MAX_LIST_ITEMS` per clause; a lookup of a request or
an import is a hash lookup, so the table is made in linear
time; a name is kept once (S8), so its size is linear too. (c) *Strings*: specifiers and names are kept as UTF-16
units, as `GlobalDeclarations` keeps names. An export name is well formed (§4.2); a specifier can have a lone surrogate.

## §4. Design
### §4.1 The defect rows
At the base there are **37 Module rows** in `parser/grammar_tests/defects.rs`. Eleven are the whole group `16.2.2w` of
`modules.rs`, valid forms with `with`; they stay for M6a. **26 go**, by seven rules. A partner row is valid, or new and
valid (marked +); it must stay accepted.

| Rule | Rows that go | Site | Partner |
|---|---|---|---|
| **A** `export default` takes any AssignmentExpression that does not start with a function or class (§16.2.3) | 3: `export default async () => 1`; `… async x => x`; `… async (x) => x` | `parse_export_default` | `export default async`; `… async(1)`; `… async\nfunction f(){}` |
| **B** a top-level function of a module is lexical (§8.2.6, §16.2.1.1 bullet 2) | 1: `var f; function f(){}` | `add_binding` | + `var f; { function f(){} }`; + `function g(){ var f; function f(){} }` |
| **C** a ModuleExportName string is well formed (§16.2.1.1) | 1: `import {"\uD800" as a} from "a"` | `parse_module_export_name` | + `import {"\uD83D\uDE00" as a} from "a"` |
| **D** a local name of `export { }` is an IdentifierReference (§16.2.3.1) | 6: `export { "x" as y }`; `export {if}`; `{await}`; `{yield}`; `{let}`; `{static}` | `parse_export_specifiers` | `export {if} from "a"`; `var a; export {a as if}`; `export {"a b" as c} from "a"` |
| **E** an exported name is declared (§16.2.1.1 bullet 4) | 2: `export {b}`; `export {a as b}` | the end of the scope walk | `export {a}; var a`; + `export {a}; import {a} from "b"`; + `{ var a } export {a}` |
| **F** an imported name is a BindingIdentifier (§13.1.1, §16.2.2) | 9: `import {default} from "a"`; `{if}`; `import await …`; `import eval …`; `import arguments …`; `import * as await …`; `import {await} …`; `{x as await}`; `{x as eval}` | `parse_imported_binding` (NEW), `check_shorthand_name` (NEW) | `import {if as a} from "a"`; `import {default as a} from "a"`; `import {as as as} from "a"` |
| **G** `await` is no identifier in a module, and no static block contains it (§13.1.1, §15.7.1) | 4: `x = {await}`; `function f(){ var await }`; `function f(){ x = await }`; `class C { static { await 1 } }` | §4.2, items 8–10 | + `x = {await: 1}`; + `function f(a = async () => await 1){}`; + `var {await: a} = b`; + `a.await`; + `class C { static { x = async () => await 1 } }` |

Four changes reach scripts, because their site is shared:
- **The comma after a rest** (§4.2, 1): `[...a,] = b` and `({...a,} = b)` are refused (§13.15.5,
  ArrayAssignmentPattern, ObjectAssignmentPattern). It ends **2 Script rows**.
- **The calls of `async`** (rule A stands on them, §4.2, 1): `x = async(...f())` and `x = async(...a,)` are accepted.
  It ends **2 Script rows**.
- **S** *shorthand*: `{ if }` as an object literal property is an IdentifierReference, and in a binding pattern a
  SingleNameBinding. The parser keeps a key only, so a keyword is taken for a name there. `check_shorthand_name` is the
  one check for an import specifier, a literal and a pattern. It ends **18 Script rows**: `x = { … }` with `yield`,
  `let`, `static`, `if`, `this`, `class`, `true`, `null`; `var { … } = o` with `yield`, `let`, `if`, `new`;
  `function f({ class }){}`; `const {let} = a`; `{ yield }` in the two generators; and `({this} = a)` and
  `({if} = a)`, which are read as literals first. The two other rows of that group go with the next change.
- **N** `new.target` (§16.2.1.1 bullet 6): at the top of a module `() => new.target` is accepted today and has no row.
  The parser asks "in a function?", and an arrow says yes. The context gets a flag of its own (§4.2). It ends **2 Script
  rows**: `() => new.target` is refused and `class C { static { new.target } }` is accepted.

Every other Script row stays with `#11-vm-parser-early-error-completeness`, except those that end by the value of the
context (§4.2, 8, 12 and 15) and `new super()` (16). `await` as a word depends on `[Await]`, so its rows end only where the parser reads a function's
parameters and name in their own context.

### §4.2 Early errors: where each is, and why
The **parser** has what one token or one clause decides. The **scope analysis** has what needs every declaration of the
module: a name can be exported before it is declared.

| Rule | Place | In M1a |
|---|---|---|
| §16.2.1.1 1: LexicallyDeclaredNames, no duplicates | `add_binding` | there today |
| 2: lexical against var | `add_binding`, `declare_var` | rule B |
| 3: ExportedNames, no duplicates | `check_duplicate_export` | there today |
| 4: ExportedBindings are declared | after the walk (NEW) | rule E |
| 6: NewTarget | parser | rule N |
| 5: `super`; 7, 8, 9: labels, `break`, `continue`; 10: private names | parser, in both goals | there today; no second check |
| ModuleExportName, well formed | parser | rule C |
| §16.2.2.1 1: BoundNames, no duplicates | `add_binding` (`Import` conflicts with all) | there today |
| §16.2.3.1 1, 2 | parser | rule D |

**Parser changes.**
1. **One reading of `async(`**, the first commit. The parentheses are read as Arguments, and they are re-read as
   parameters only if `=>` follows on the same line (§15.9). The branch of `parse_async_arrow_or_call` that takes a
   first `...` for a rest parameter goes. `parse_sequence_with` gets a `CoverList` (NEW) in place of `before_paren`:
   `None`, `Parens`, `Arguments`. With `Arguments` the first item can be a `...` too. A call maps each `Spread` item to
   `Argument::Spread`, also when it is the only one. `reinterpret_as_arrow_params` then has to refuse what the removed
   branch refused by its form: a rest parameter that is not the last one (§15.1, FormalParameters), and one with a
   default (BindingRestElement has no Initializer). Both checks are in that function, so they hold for both kinds of
   arrow. `x = (a, ...b, c) => 1` is accepted today.
   *Inside a literal* a comma may follow a spread, and in a pattern nothing may (§14.3.3; §13.15.5). The tree does not
   keep that comma, so `Parser::spread_commas` (NEW) does: a map from the literal's node to the span of the first comma
   after a spread in it, filled by `parse_array_literal` and `parse_object_literal`, empty for a source without one.
   `refuse_spread_comma(id)` (NEW) takes the entry out and reports it. The two places where a literal becomes a pattern
   call it: `expr_to_pattern` for arrows and `accept_cover_pattern` for assignments, whose early return then asks both
   maps. A literal that stays an expression is never asked.
2. `parse_export_default`: `function`; `class`; `async` with `async_function_follows()` (made `pub(crate)`), then
   `parse_function_inner(true, async_start)` (the function's text starts at `async`); else `parse_assignment_expression` and `expect_semicolon`. The branch that
   builds the identifier `async` by hand goes. `continue_expression_from` has no other caller and goes too, with its
   mention in the comment of `parse_expr_bp_from`.
3. `parse_module_export_name`: the string arm reports an error if the units have a lone surrogate (§7.2.7). It covers
   the names of `import { … }`, `export { … }` and `export * as`. `char::decode_utf16` over `interner.get(atom)`
   answers.
4. `parse_export_specifiers` returns the span of the first local name that is a string or for which `is_reserved_word`
   (NEW) is true, in place of `has_string_local`, whether or not `as` follows. `parse_export_declaration` reports it
   when no `from` follows.
5. `is_reserved_word(name)`: `Keyword::from_reserved` knows the text, or the name is `await` and the goal is Module.
   `Keyword::from_reserved` has all words of §12.7.2 except `await`, and the strict words of §13.1.1.
6. `parse_imported_binding`: an identifier token, `check_reserved_binding`, advance; else the error "Expected
   identifier" and no specifier. It serves the default import, both `* as` forms and the name after `as`. After
   `import a,` only `*` or `{` can follow (§16.2.2, ImportClause): anything else is an error at that token. A specifier
   without `as` calls `check_shorthand_name(name, span)` and, if that passes, `check_reserved_binding`.
7. `check_shorthand_name(name, span)`: an error at `span` if `is_reserved_word`. Also called in the shorthand branches
   of `parse_object_literal` and `parse_object_pattern`. In a module the pattern then calls `check_reserved_binding`
   too, for `eval` and `arguments`; in a script that waits for `#11-vm-legacy-identifier-forms`, as a script need not be
   strict. `expr_to_pattern` needs nothing: its literal was checked when it was read.
8. **The context of the grammar is one value** (`parser/context.rs`, NEW). `CodeContext` holds the parameters
   `[Yield, Await, Return]`, the region that the early errors on `yield` and `await` look at (`Region`: the top level, a
   body, parameters, a static block), the use of `super` and whether `new.target` is allowed. `Parser::within(context, f)`
   is the only entry: it puts a whole value in place, reads the inside and restores the value around it. Labels, loops,
   `switch`es and `[~In]` end there too, except that an arrow whose body is an expression passes `[?In]` on (§15.3,
   §15.9). A reader asks one field and combines none.

   | Entry | `[Yield, Await, Return]` | Region | `super`, `new.target` |
   |---|---|---|---|
   | top of a script (§16.1) | ~, ~, ~ | top level | no, no |
   | top of a module (§16.2) | ~, +, ~ | top level | no, no |
   | body of a function or method; name of a function expression (§15.2, §15.4–§15.6, §15.8) | its kind, + | body | its kind, yes |
   | its parameters | its kind, ~ | parameters | its kind, yes |
   | body of an arrow (§15.3, §15.9) | ~, its kind, + | body | as around it |
   | name of an async arrow's only parameter (§15.9) | ?, +, ? | parameters | as around it |
   | field initializer (§15.7) | ?, ?, ~ | body | `super.x`, yes |
   | static block (§15.7) | ~, +, ~ | static block | `super.x`, yes |

   The name of a function declaration, a heritage and a computed key are no entry: they have the context around them. The
   parameters of an arrow in parentheses are 15. `[Return]` is in the value since the same entries decide it.
9. `check_reserved_binding` refuses `await` if the goal is Module or `[Await]` holds. Two places make an
   identifier without it. The identifier arm of `parse_primary` asks the same, when no `=>` follows, so `new await` is
   refused too. `parse_labelled_statement` asks for a module only: where `[Await]` holds, the word starts an expression.
10. `note_await(span)`, called by the `Await` arm of `parse_prefix` and by `parse_for_statement` for `for await`, asks
    the region. Parameters: the error of §15.8.1. A static block: the error of §15.7.1. The top level: it sets
    `Parser::has_top_level_await` (NEW). A body: nothing.
11. `parse_new_expression` reads `CodeContext::new_target` for `new.target`.
12. **The rows that end by "the value of the context"** (rule 8), and by nothing else in this PR: 16 Script rows, with those of 15.
    - `[Yield]` of a body inside parameters: `function* f(a = function*(){ yield }){}` is accepted.
    - `[Await]` of the function's own parameters or name: `async function f(){ (function(await){}) }` and
      `async function f(){ x = function await(){} }` are accepted; `(async function await(){})` and
      `x = async function await(){}` are refused.
    - `[Await]` where the word is an identifier: `class C { static { await } }` and `async function f(){ x = { await } }`
      are refused.
    - `super` of the function's own parameters (§15.4.1, §15.7.1): `class C { m(a = super.x){} }`,
      `x = { m(a = super.x){} }` and `class C extends B { constructor(a = super()){} }` are accepted.

    `context_tests.rs` (NEW) holds each boundary in each other one, times each word, in both goals; the expected values
    are computed from the table of rule 8.
13. `async` before a function, a method or an arrow is the word without an escape (§5.1.6.1): `is_raw_async(span)` (NEW). With an
    escape it is an identifier or a property name. Three Script rows end.
14. A rest element of an array has no initializer (§14.3.3). `expr_to_pattern` refuses it, so `(...[...a = 1])` stays
    valid as Arguments and is refused as parameters.
15. **The parameters of an arrow in parentheses** are read as an expression in the context around the arrow, and only the
    `=>` tells what they are. `ArrowHead` (NEW, `parser/context.rs`) keeps the first place of each thing that they must
    not have, and `check_arrow_head` reports it at the `=>`:
    - a YieldExpression or AwaitExpression that they contain (§15.3.1, §15.9.1), for both kinds of arrow;
    - for an async arrow, also an `await` that was read as a name, and any `yield`: `[~Yield, +Await]` has neither (§15.9).

    `within` ends what is kept, as Contains does not look into a function (§8.5.1). A field initializer passes the second
    kind on, since it has the grammar parameters around the class. As a call, `async(await)` stays valid in a script.
    One form would have to be read a second time, and is refused: in a script, `await` in a field initializer inside the
    parameters of an async arrow, with a token after it that continues a call as well as an operand (§9). Six Script rows
    end: `async await => 1` and `async (await) => 1`, each also after `x =`; and `x = (a = yield) => 1` and
    `x = (a = await 1) => 1` in a function that has the word.
16. `new super()` is refused, as `new import()` is: SuperCall is a CallExpression (§13.3). `new super.x()` stays valid. One
    Script row ends.

**Scope changes** (`scope/mod.rs`, `scope/visitor.rs`).
- `add_binding`: at a Module root a `Var` conflicts with a `Function` and a `Function` with a `Var`. A `var` in a nested
  block arrives there through `declare_var`, so it is covered.
- `ScopeState::exported_locals` (NEW): the names, with their spans, of each `export { … }` without `from`. After the
  last statement `analyze` reports each one that the root's `binding_index` does not have: "Export of undeclared name
  'b'", kind `UnexpectedToken`. The other exports declare what they export. A `var` cannot be in the part of an
  expression that the walk leaves out (`mark_unseen`), so no declared name is missed.

### §4.3 The root's bindings
- **`*default*`** (§8.2.1): `WellKnownAtoms::default_binding` (NEW), text `*default*`. No identifier has a `*`, so no
  source name is it, as with `instance_brand`. `visit_export` binds it: for an expression as `Let`, for an unnamed
  function as `Function`, for an unnamed class as `Class`. IsConstantDeclaration is false for all three (§8.2.3), and no
  source can write to it. A **named** default function or class has its own name as the only binding, and the entry
  `default` points at that (§16.2.3.4). The specification adds `*default*` to the BoundNames of such an export, but no
  step makes a binding for it: InitializeEnvironment 24 goes over the declarations, not the exports.
- **One slot for each name**: at a Module root, a `Var` for a name that is already a `Var` returns from `add_binding`
  without a new entry. It is the only repetition there that is no error. Other scopes keep their list as it is.

### §4.4 Every root binding is a module slot
`ScopeAnalysis::declares_globals` is replaced by `is_environment_root(scope)` (NEW): the kind is `Global` or `Module`.
`mark_captured` and `build_function_scopes` ask it, so such a binding is never captured and never gets a local.
`resolve_identifier` decides the location right after `binding_scope`, by the kind of the scope that it found: `Global`
gives `VarLocation::Global`, as today. `Module` gives `VarLocation::Module(module_index(position)?)`, with the position
from that scope's `binding_index`. Any other gives a local or an upvalue, as today. Step 3 of the function goes: a name
in the root is always found by step 1, so it is never reached.

| The code that uses the name | What it sees |
|---|---|
| module top level, a nested function or arrow, a class body, a method, a field initializer, a static block | `Module(position)` for a root name |
| a block or `switch` with a binding of the same name | its own local; the root name outside it |
| the head and body of `for (let i …)` | `i` is a local of the body function, one for each iteration, as today |
| the head of `for (var i …)`, `for (i of …)` | `Module`: the `var` is a root binding; the write is an assignment |
| inside `class C { … }`, the name `C` | the class body's own binding, a local or an upvalue (§15.7.14); outside, the root's slot |
| inside `function f(){}`, the name `f` | the root's slot |
| a name that nothing declares, `typeof` of one | `Global`, as today |

**TDZ.** The compiler emits no `CheckTdz` for a slot. The op checks at each read and write (M1b), so a captured name is
checked too.

### §4.5 The ops
| Op | Operand | Stack | Number | Meaning in M1b |
|---|---|---|---|---|
| `Op::GetModuleVar` | u16 position | `[ -- value]` | 142, as today | §9.1.1.5.1 |
| `Op::SetModuleVar` (NEW) | u16 position | `[value -- value]` | 163 | §9.1.1.1.5, strict |
| `Op::InitModuleVar` (NEW) | u16 position | `[value -- value]` | 164 | §9.1.1.1.4 |
| `Op::IncModuleVar`, `Op::DecModuleVar`, added by M1b | u16 position, u8 prefix flag | `[ -- value]` | 165, 166 | §13.4.2.1–§13.4.5.1 |

Both new ops go after `SetPrivateAccessor`. `LAST_CORE` becomes `InitModuleVar`, `LegacySetGlobalRef` becomes 165; the
const assertion beside it, `CORE` and `LEGACY` in `bytecode/opcode_numbers.rs` move with it. `operand_size` gives 2 and
`reads_this_environment` gives `No` for both. The disassembler prints a 2-byte operand as a number and needs no arm. The
three pin files hold no `LegacySetGlobalRef` byte outside `non_strict_legacy.txt`; that file is renewed for the byte
`a3` → `a5` and nothing else. If another core op lands first, all numbers move by one. With the two of M1b, `LAST_CORE` is
`DecModuleVar` and `LegacySetGlobalRef` is 167 (`a7`).

The three arms in `vm/dispatch.rs` are one arm: `return Err(VmError::internal("no module environment"))`. The value that
`GetModuleVar` pushes today goes.

**Emission** (`compiler/expr_assign.rs`, `compiler/expr_ops.rs`). The two `emit_unsupported` arms for `Module` go.

| Form | Code for a root name |
|---|---|
| read, `typeof` | `GetModuleVar` |
| `let`, `const`, class, `*default*`: the first value | `InitModuleVar` |
| `var x = v`, `x = v`, a pattern, a `for` head | `SetModuleVar` |
| `x += v`, `x &&= v` | `GetModuleVar`, the operation or jump of today, `SetModuleVar` |
| `++x`, `x++` | `IncModuleVar`, since M1b (`docs/plans/2026-12-vm-es-modules-m1b-records.md` §4.7) |

**Writes to an import or a `const`.** `rejects_write` stays false for `Module`: the compiler emits `SetModuleVar` for
them too, and the op throws (M1b: a ReferenceError if an own slot is not initialised, else a TypeError if it is
immutable, §9.1.1.1.5 steps 3 and 5). An import is initialised from the start (§9.1.1.5.5 step 3), so `x = v` on it is a
TypeError even while its target is not initialised, and `x += v` is a ReferenceError from the read (§9.1.1.5.1). M1b
tests that pair. So the right side runs first (§13.15.2 steps 1.d and 1.e), and
ToNumeric before the write of `x++` (§13.4.2.1 steps 3 and 6). A static TypeError would have to repeat the TDZ check,
and the kind would then be known in two places. `name_needs_reference` stays false for `Module`: no binding of a module
can go away between the left side and the write.

### §4.6 `compile_module` and its result
`compiler/module.rs` (NEW) has `pub fn compile_module(source: &str) -> Result<CompiledModule, CompileError>`. It takes
no options. Module code is strict (§11.2.2) and has no HTML-like comments (`HtmlLikeComments::of`), so nothing that a
realm installs applies; `Lowering::new` gets `CompileOptions::not_installed()`. The steps:
1. The test hook `compile_hook`, as `compile_script_if` calls it.
2. `parse_module` (loses `#[cfg(test)]` here, in M1a-2), then `analyze_scopes`. The two checks of `compile_script_if`
   that turn errors into a `CompileError` of kind Syntax become one helper, `refuse_errors` (NEW) in `compiler/mod.rs`,
   that both use.
3. `build_function_scopes`, the declarations, the instantiation function, the body.

`bytecode/module.rs` (NEW) has the result types. `slot` is a position, `request` an index into `requests`, and `NameId`
an index into `names`.

```rust
pub struct CompiledModule {
    pub(crate) body: CompiledFunction,
    pub(crate) instantiation: CompiledFunction,
    pub declarations: ModuleDeclarations,
}
pub type NameId = u32;
pub struct ModuleDeclarations {
    pub names: Vec<Vec<u16>>,              // each name once
    pub slots: Vec<SlotDeclaration>,       // { name: NameId, kind }; `ModuleSlot` is the run-time type of U §4.4
    pub requests: Vec<ModuleRequest>,      // { specifier: Vec<u16> }
    pub imports: Vec<ImportEntry>,         // { request, import_name: ImportName, slot }
    pub local_exports: Vec<LocalExport>,   // { slot, export_name: NameId }
    pub indirect_exports: Vec<IndirectExport>, // { request, import_name: ImportName, export_name: NameId }
    pub star_exports: Vec<u32>,            // request
    pub has_top_level_await: bool,
}
pub enum SlotKind { Var, Function, Let, Const, Class, Import }
pub enum ImportName { Name(NameId), Namespace }
```

**Names.** One map from atom to `NameId` while the table is made. Two names are the same if their ids are, and M1b makes
one string of the VM for each.

**Declarations.** Two loops over `program.body`, because an import can follow the export of its name.

1. *Requests and imports*, in source order. `import …` and `export … from` ask for the request of their specifier: a map
   from atom to index answers, or a new request is added (§16.2.1.4 step 3). An import adds its entries (§16.2.2.3).
2. *Exports*, in source order (§16.2.3.4, §16.2.3.5). With `from`: `export *` is a star; `* as n` is indirect with
   `Namespace`; a specifier is indirect with its first name. Without: the local name's slot decides. If its kind is
   `Import`, the entry is indirect with the request and name of that import (ParseModule step 10.a.ii), a namespace
   import included; else it is a local export. `export default` of an unnamed form uses the slot of `*default*`. The
   names of `export var`, `let` and `const` come from `collect_binding_names`, read from the end, which is source order.

**HasTLA** (ParseModule step 11) is a field of `Program`, `has_top_level_await` (NEW), copied from the parser in M1a-1;
`compile_module` puts it into the table. The
parser sees every token. The scope walk stops at a depth and the compiler compiles no tagged template, so neither can
answer. The flag is as `Contains` says (§8.5.1): a heritage and a computed key count, because they are read in the
context around the class; a function, an arrow, a method and a field initializer do not.

**The instantiation function.** A `FunctionCompiler` for scope 0. For each root item that is a function declaration, one
in `export`, or a default function: `compile_nested_function(…, FunctionCreation::Ordinary)`; `Op::Closure` with the
statement's span; `Op::InitModuleVar`; `Op::Pop`. For an unnamed one the name of the compiled function is set to
`default` (§15.2.4 step 3 of the second production) and the slot is that of `*default*`. Then `ReturnUndefined`. It is
finished with a new empty `FunctionScope` (`FunctionScope::new` becomes `pub(super)`), so it has no locals. A
`debug_assert` says that every function made here has no upvalues. It does not go through `instantiate_functions`: that
one keeps the last of several, and here a name has one.

**The body.** A second `FunctionCompiler` for scope 0: `compile_stmt` for each item, then `ReturnUndefined` if needed.
It does not call `compile_body`, whose first step makes the functions. It is finished with `func_scopes[0]`, which has
the locals of blocks, loops and class bodies. `PopCompletion` stays as in a script; ExecuteModule uses no value
(§16.2.1.7.3.2 step 3), and M1b drops it.

### §4.7 Module items in `compile_stmt`
`StmtKind::ImportDeclaration` gets an arm that emits nothing, with the reason (§16.2.1.14).
`StmtKind::ExportDeclaration` calls `compile_export` (NEW, in `compiler/module.rs`), a match without a wildcard:

| `ExportKind` | Code |
|---|---|
| `Named`, `AllFrom`, `NamespaceFrom` | none (§16.2.3.7, first production) |
| `Declaration(s)` | `compile_stmt(s)`; a function emits nothing there |
| `DefaultFunction` | none; it is a declaration |
| `DefaultClass(c)` | `compile_class_declaration` (NEW) |
| `Default(e)`, an anonymous function or class | `PushConst "default"`; the value named by the key below it; `PopUnder 1`; `InitModuleVar`; `Pop` |
| `Default(e)`, any other | the value; `InitModuleVar`; `Pop` |

- `compile_class_declaration` is the code of the `ClassDeclaration` arm, moved. With a name it is as today. Without one,
  which only a default export has, it is the anonymous row above with `*default*` as the binding. So a static element
  sees the name `default` (§15.7.15, ClassDefinitionEvaluation with `"default"`).
- "Named by the key below" exists: `compile_field_value` in `compiler/expr_class_field.rs` does it for a class field. It
  is renamed `compile_value_named_by_key` and made `pub(super)`, and `anonymous_definition` gets a `pub(super)` caller
  that answers yes or no. Parentheses are looked through (§8.4.5), so `export default (() => 1)` is named too.

## §5. Speed
A script compiles to the same instructions: `strict.txt` and `non_strict.txt` are unchanged, and `non_strict_legacy.txt`
differs in the one moved number. The parser does one comparison more for each identifier and one keyword lookup for each
shorthand property.

M1a cannot measure the cost of a slot. **M1b measures** these loops, as module code, each with one top-level name in a
slot:

| Loop | What it shows | Limit, time / instructions |
|---|---|---|
| `let s = 0; for (let i = 0; i < N; i++) s = s + i` | read and write of a slot | 1.7 / 1.8 of the same loop in a function |
| `let s = 0; for (let i = 0; i < N; i++) s = f(s)`, `f` a top-level function | a slot as callee | 1.5 / 1.5 of the same loop in a function |
| `var i; for (i = 0; i < N; i++) ;` | the update, one op in both since M1b | 1.0 of the same loop at the top of a script |
| a function that reads a top-level `const` in a loop | slot against upvalue | 1.1 / 1.1 of the same function with an upvalue |

The first two limits are those that GDI-3 had for a script's names (`docs/plans/2026-12-vm-script-gdi-children.md`).
Every one of the four is also at most the time of the same source as a script: a slot has a position in the instruction
and a global name needs a cache check. A block or loop binding stays a local and needs no limit.

## §6. Tests
M1a-1 has G1, G2 and A2's last cell (the parser's flag), and A1 on `Program`. The rest is M1a-2, in the new file
`compiler/module_tests.rs`, by `compile_module`, the table and `disassemble_module` (NEW, `bytecode/disasm.rs`:
the two functions one after the other). Expected values are from the specification. U's cells T2, T3, T4 and T4b are D2,
C1, G1 and D1.

| # | Case | Expected | Ground |
|---|---|---|---|
| G1 | the grammar table; in M1a-2 each Module row goes through `compile_module` too | 26 + 44 rows leave `KNOWN_DEFECTS`; the new rows of §4.1 and below hold | §16.2.1.1, §16.2.2.1, §16.2.3.1, §13.1.1 |
| G2 | `parse_module(..).errors` of `var x; export {"x" as y}`, `export {if}`, `export {if as a}`, `var a; export {a, let}` | refused by the parser, so rule D is seen without rule E | §16.2.3.1 |
| D1 | `import {a} from "x"; import {b} from "y"; export {c} from "x"` | requests `x`, `y`; two imports, one indirect export; both `x` entries have request 0 | §16.2.1.4 step 3; ParseModule 3, 4, 10.c |
| D2 | `export const x = 1` | slot 0 is `x`, `Const`; one local export `x`; the body has `InitModuleVar 0` | §16.2.3.4; §16.2.3.7 |
| D3 | `export * from "b"; import "a"; export * as n from "b"; import "b"` | requests `b`, `a`; one star; one indirect with `Namespace` | §16.2.3.5 |
| D4 | `export {l as m}; import {i as l} from "x"` | no local export; indirect: request `x`, name `i`, exported as `m` | ParseModule 10.a.ii.3 |
| D5 | `import * as n from "x"; export {n}` | indirect with `Namespace` | the same; §16.2.2.3 |
| D6 | `import d, {e as f, "g h" as i} from "x"` | names `default`, `e`, `g h`; three `Import` slots | §16.2.2.3 |
| D7 | `export default function f(){}`; `… class C {}` | one slot, `f` or `C`; local export `default` with that slot; no `*default*` | §16.2.3.4 |
| D8 | `export default 1`; `… function(){}`; `… class {}` | one slot `*default*` of kind `Let`, `Function`, `Class` | §8.2.1; §8.2.3 |
| D9 | `var a; var a, b; { var a }` | slots `a`, `b` | InitializeEnvironment 21.a.i |
| D10 | `export let [a, {b, ...c}] = o` | exports `a`, `b`, `c`, in this order | §16.2.3.4 |
| D12 | `import {"long name" as x} from "y"; export {x as a, x as b, x as c}` | `names` has `long name` once and five items; the three entries have its id | S8 |
| D11 | the same specifier 1,000 times, and 1,000 different ones | 1 and 1,000 requests | §16.2.1.4 |
| A1 | `await a`; `for await (x of y) ;`; `class C extends (await a) {}`; `class C { [await a](){} }`; ``f`${await a}` `` | HasTLA true | ParseModule 11; §8.5.1 ClassTail |
| A2 | `async function f(){ await a }`; `x = async () => await a`; `class C { x = await a }`; `f(await a)()()…` with 2,000 calls (the parser's flag) | false, false, false, true | §8.5.1 |
| C1 | `let a; function f(){ return a }` | `f` has no upvalue; it reads `GetModuleVar 0` | U §4.4 |
| C2 | `let a; class C { m(){ return a } x = a; static { a } }`; an arrow in an arrow | `GetModuleVar 0` in each function; no upvalue | the same |
| C3 | `let a; { let a; f(a) } f(a)` | `GetLocal` inside, `GetModuleVar` outside | §9.1.2.1 |
| C4 | `for (let i = 0; i < 2; i++) f(() => i)`; `for (var i of a) ;` | `i` is a captured local; then `SetModuleVar` | §14.7.4.4 |
| C5 | `class C { static m(){ return C } } C` | an upvalue inside, a slot outside | §15.7.14 |
| C6 | `x = f(); x += f(); ++x; x++; x &&= f(); [x] = a` for `let x`, `const x`, an import `x` | the same code for all three; every write is `SetModuleVar`, after the `Call` of its right side, and the two updates are `IncModuleVar`; the jump of `&&=` goes past `SetModuleVar`; no `ThrowTypeError` | §13.15.2; §13.4.2.1 |
| C7 | `var x; var y = 1; let z` | nothing for `x`; `SetModuleVar` for `y`; `undefined` and `InitModuleVar` for `z` | §14.3.2.1; §14.3.1.2 |
| C8 | `typeof a; typeof b; let a` | `GetModuleVar`; `TypeOfGlobal` | §13.5.3 |
| I1 | `f(); function f(){} export function g(){} export default function(){}` | the instantiation has three `Closure` and three `InitModuleVar`, no local, no upvalue; the body has no `Closure`; the third name is `default` | InitializeEnvironment 24.a.iii; §15.2.4 |
| I2 | `{ function f(){} }` | nothing in the instantiation; the block makes `f` | §14.2.3 |
| E1 | `export default () => 1`; `… (function(){})`; `… class { static n = this.name }`; `… (class {})` | named by `SetFunctionName` with `default`, for a class before its elements; then `PopUnder 1`, `InitModuleVar`, `Pop`, in this order | §16.2.3.7; §8.4.5; §15.7.15 |
| F1 | `export function f(){ return () => 1 } class C { m(){} }` | both functions of the module and each nested one are strict | §11.2.2 |
| E2 | `export default a`; `… (function(){}).name`; `… (0, () => 1)` | no `SetFunctionName` | §8.4.3 |
| E3 | `export var a = 1, b; export class C {}` | the code of the declarations | §16.2.3.7 |
| L1 | 65,536 names, in several declarations; 65,537 | compiles; an error with `is_resource_limit()` | VM-defined |
| L2 | a source nested to the parser's limit, and `compile_step_hook` failing in a default class and an exported function | an error, no abort | VM-defined |
| R1 | a hand-made `CompiledScript` with each of the three ops | `VmErrorKind::InternalError` | §4.5 |

**New rows in `parser/grammar_tests/`.** Valid: the partners marked + in §4.1; `export default async(...f())` and
`export default async(...a,)`; `export {eval as b} from "a"`;
`function f(){ x = () => new.target }`; `function f(a = new.target){}`; `class C { static { x = () => new.target } }`.
Refused:
- in both goals: `x = (a, ...b, c) => 1`; `x = (a, ...b = 1) => 1`; `x = async (a, ...b, c) => 1`;
  `x = async (a, ...b = 1) => 1`; `x = async (...a = 1) => 1`; `x = async (...a, b) => 1`; `x = async (...a,) => 1`;
  `x = async (...[...a,]) => 1`; `x = async (...{...a, b}) => 1`; `x = ([...a,]) => 1`; `x = ({...a, b}) => 1`;
  `for ([...a,] of b) ;`; `x = async (...[eval]) => 1`; `x = async(...{a = 1})`
- their valid partners in both goals: `x = async(...[...a,])`; `x = async(...{...a, b})`; `x = async(...eval)`;
  `x = async(...a, b)`; `x = async(...f())`; `x = async(...a,)`; `function* g(){ async(...yield) }`;
  `async function f(){ async(...await a) }`; `x = async (...a) => 1`; `x = async (a, ...[b]) => 1`;
  `x = async (...{a}) => 1`; `x = [...a,]`; and in a Module `async(...await a)`
- `function f(){} var f`; `{ var f } function f(){}`; `export var f; function f(){}`
- `export {"\uD800" as a} from "b"`; `export * as "\uD800" from "b"`; `var a; export {a as "\uD800"}`
- `export {a}; { let a }`; `export {a}; function f(){ var a }`; `export {Array}`
- `import a, from "b"` (its partner `import a, {} from "a"` is in the table)
- `import a, {if} from "b"`; `import a, * as if from "b"`
- `function f(){ await: ; }`; `function f(){ var {await} = a }`; `function f(){ function await(){} }`;
  `x = () => await`; `function f(a = await 1){}`; `x = { m(a = await 1){} }`; `function f(a = class { b = await 1 }){}`;
  `x = {if}`; `var {if} = a`; `var {eval} = a`; `class C { static { for await (a of b) ; } }`
- `() => new.target`; `x = { a: () => new.target }`; `(a = new.target) => 1`

**Existing tests that change.** All but `defects.rs` with M1a-2. Four compile module source through `compile`, three of
them run it as a script. Module code cannot run yet, so they check what was compiled. M1b adds the run.

| File | Change |
|---|---|
| `vm/tests/tests_for_await.rs`, `unsupported_module_await_fails_before_evaluation` | `compile_module`; HasTLA is true and the body has `ThrowTypeError` before any `Call` |
| `vm/tests/tests_function_expression_name.rs`, `name_binds_in_a_module` | `compile_module`; `f` is an upvalue of itself, `g` a slot, the outer `f` a `TypeOfGlobal` |
| `vm/tests/tests_iteration_environment.rs`, `top_level_loops_of_a_module` | `compile_module`; `i` and `y` are renewed for each iteration, `r` is a slot |
| `vm/tests/tests_script_evaluation.rs`, `only_a_script_root_instantiates_globals` | `compile_module`; the op is in neither function |
| `parser/grammar_tests.rs` | `outcome` for a Module: `parse_module`, then `compile_module`; its header no longer says that there is no entry point |
| `parser/grammar_tests/defects.rs`; `bytecode/opcode_numbers.rs`, `non_strict_legacy.txt` | 50 rows go, with the comments of groups that end; §4.5 |
| `compiler/resolve.rs`, tests | one more: a Module root has no local, as the test for a script has |

| Mutation | Test that turns red |
|---|---|
| `is_environment_root` false for a Module / `Module` answered for an import only | C1, C2 / C1 |
| the second `var` adds a binding / requests keep a repeated specifier / are sorted | D9 / D1 / D3 |
| an exported import stays a local export / a namespace import does / exports are read in the first loop | D4 / D5 / D4 |
| `*default*` also for a named default / bound as `Const` | D7 / D8 |
| HasTLA from the scope walk / true for a field initializer; the parameters keep the region around them | A2; G1; the table of `context_tests.rs` |
| `compile_export` ignores a declaration / the body also makes the functions | D2, E3 / I1 |
| `let` initialised with `SetModuleVar` / `var` with `InitModuleVar` | D2, C7 / C7 |
| no `PopUnder` after a named default / the default class named after its elements | E1 |
| no check for an undeclared export / the check runs during the walk | G1 (`export {b}`) / G1 (`export {a}; var a`) |
| the reserved word is reported also with `from` / `new_target` not put back in an arrow | G1 |
| a static block does not refuse `await` / refuses it in an async arrow of its own | G1 |
| `spread_commas` not filled for an object / asked for an expression / not asked in `accept_cover_pattern` | G1 |
| no check that the rest is last / none for its default / a lone `Spread` stays an expression | G1 |
| a name for each alias | D12 |
| a static TypeError for a `const` slot / the arms push `undefined` | C6 / R1 |

## §7. Files and lines
| M1a-1 | Lines |
|---|---|
| `parser/mod.rs`, `parser/module.rs` | 54, 58 |
| `parser/primary.rs`, `parser/object.rs`, `parser/pattern.rs`, `parser/stmt.rs` | 14, 7, 20, 6 |
| `parser/expr.rs`, `parser/control_flow.rs`, `parser/arrow.rs`, `parser/function.rs` | 14, 3, 25, 6 |
| `ast.rs`, `scope/mod.rs`, `scope/visitor.rs` | 4, 30, 15 |
| **Sum without tests** | **256** |
| Tests: rows 65, the parser's flag 30 | 95 |

| M1a-2 | Lines |
|---|---|
| `atom.rs`, `scope/mod.rs`, `scope/visitor.rs` | 4, 20, 10 |
| `compiler/module.rs` (NEW) | 350 |
| `compiler/mod.rs`, `compiler/resolve.rs`, `compiler/stmt.rs` | 25, 15, 30 |
| `compiler/expr_assign.rs`, `compiler/expr_ops.rs`, `compiler/expr_class_field.rs` | 12, 25, 12 |
| `bytecode/module.rs` (NEW) | 105 |
| `bytecode/opcode.rs`, `bytecode/disasm.rs`, `bytecode/compiled.rs`, `bytecode/mod.rs` | 16, 12, 2, 4 |
| `vm/dispatch.rs`, `lib.rs` | 4, 5 |
| **Sum without tests** | **651** |
| Tests: `compiler/module_tests.rs` 430, changes in existing tests 90 | 520 |

**M1a-1 as written**: 726 added lines without tests, of which 577 code, 110 comments and 39 blank; 330 lines go. Counted
are the lines that `git diff -U0` adds in `crates/script/elidex-js/src`, without the files and modules of tests. The value
of the context (§4.2, 8 to 12 and 15) is about 370 of them.

Together 907 by the estimate (U estimated 800). A PR that grows past its sum by a fifth stops and is reported.

**Files over 1,000 lines.** `vm/dispatch.rs` (1,056) gets one arm in place of another; the opcode match is a flat case
table (U §8), so no split comes first. `scope/visitor.rs` (956) stays below. `compiler/function.rs` (986) is not
touched.

**Commits.** M1a-1: (1) one reading of `async(`, (2) the other parser rules with the rows that they end, (3) scope:
rules B and E, (4) documents. M1a-2: (1) `*default*` and one slot for each name, (2) the ops and their arms, (3) slots,
`compile_module`, the declarations, the changed tests, (4) documents.

## §8. Documents and comments due
The slot `#11-vm-parser-early-error-completeness` with M1a-1; everything else with M1a-2.
- `docs/plans/2026-07-vm-p4-slice-plan.md`: row M and the paragraph "Slice M preconditions": the no-op arm is gone, M1a
  did it, before `parse_module` gets a caller that runs code. Then run the VM P4 family checker (`CLAUDE.md`, Workflow).
- Comments: `lib.rs` on `parse_module` ("for tests: nothing loads one yet"); the header of `parser/grammar_tests.rs`;
  `bytecode/compiled.rs` ("A compiled script or module"); the doc of `declares_globals`, which moves to its successor
  and names §16.2.1.7.3.1 too; the doc of `build_function_scopes`; the doc of `compile` (scripts only);
  `Op::GetModuleVar`; "until `#11-vm-assignment-target-completeness`" in `compiler/expr_assign.rs` and
  `compiler/expr_ops.rs`, both places on an imported binding.

**Slots, as proposals.**

| Slot | Proposal |
|---|---|
| `#11-vm-parser-early-error-completeness` | the Module rows are done, except the eleven of M6a; the 24 Script rows of §4.1 and the 20 of §4.2, 12, 13, 15 and 16, leave it |
| `#11-vm-assignment-target-completeness` | the writes to an imported binding leave it: they compile here and throw in M1b |
| `#11-vm-test262-runner` | new; §1 |

## §9. Not checked
- Nothing was compiled, run or measured. The base has no commit that holds M0 and private names PR 2 together; the plan
  assumes that M0 adds no op, which its diff shows.
- That every valid Module row also compiles. A row that the compiler
  refuses is a finding for the driver, not a new `KNOWN_DEFECTS` row.
- **A known defect that stays**, with `#11-vm-parser-early-error-completeness` and a new row of the table:
  `async (a = class { x = await(1); }) => 0` in a script is valid and is refused. The text is read as Arguments first,
  where `await(1)` is a call. As parameters it has `[+Await]` (§15.9), which reaches the initializer (§15.7), so the same
  text is an AwaitExpression, and the parameters do not contain it (§8.5.1). The way to mend it is one mechanism that
  reads a range again in the context that is known at the `=>`.
- Whether a test outside those of §6 uses a shorthand that rule S refuses. The area names of test262 are from U.
