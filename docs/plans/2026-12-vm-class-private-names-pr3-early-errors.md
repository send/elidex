# Private names PR 3: the remaining early errors

**Status**: Draft 2, 2026-12-30, after the independent plan review (five changes of detail, applied; no second review). Terminal PR under `docs/plans/2026-12-vm-class-private-names.md` (U), after its PR 1 and PR 2.
File names are relative to `crates/script/elidex-js/src`. The code was read on the branch of PR 1 at `2a31a11d8`; nothing was run.

## §1. What changes

| Form | Before | After |
|---|---|---|
| `delete o.#x`, `delete f().#x`, `delete o?.#x`, `delete o?.a.#x` with a declared `#x` | gives true, nothing is deleted | SyntaxError |
| each of them in one or more parentheses | accepted | SyntaxError |
| `#x` as a key: `{#a: 1}`, `{#a}`, `{#a(){}}`, `{get #a(){}}`; in a pattern `let {#a: b} = c`, `({#a: b} = c)`, a parameter | some accepted as the string key `"#a"` | SyntaxError |

`delete (a, o.#x)`, `delete o.#x.y`, `delete o.#x()` and `delete o.#x[0]` stay valid: the derived operand is another production.

**Not here: `delete (a)`.** §13.5.1.1 applies to strict code only. A name in parentheses is an error in strict code and valid in
non-strict code, where it runs today. The parser does not know yet which of the two it reads, so refusing the form here would stop
a valid script. `delete a` and `delete (a)` are decided together, with the strictness, by `#11-vm-legacy-delete-identifier`. The two
rows of `KNOWN_DEFECTS` stay and name it. The private forms have no such question: a declared private name is in a class body, and
class code is strict (§11.2.2).

## §2. Design

- **Delete.** The `Keyword::Delete` arm of the prefix parser (`parser/expr.rs`) gives its operand to `check_private_delete` (NEW),
  after today's identifier check, which does not change. It follows `ExprKind::Paren` in a loop, as `check_eval_arguments_target`
  does, then reports a member with a private property, and an optional chain whose **last** part is a private member.
- **Keys.** The AST has a class member's private name in kinds of its own (`ClassMemberKind::PrivateMethod` and `ClassMemberKind::PrivateField`), so
  `PropertyKey::PrivateIdentifier` is only ever made for an object literal or a pattern, where it has no meaning. The variant is
  deleted with its arm in `parse_property_key`, the only producer; the token then meets the function's error arm. The arms in `constant_key` and
  `compiler/pattern_node.rs` go with it.
- **Compiler.** `emit_delete` of `MemberRef`, for `Private`, cannot be reached from a program that parsed. It returns a `CompileError`,
  not a value, so a hole in the parser would be loud.

Rejected: a check in the scope analysis (the parser has the operand at hand, and an error there stops every function of the program,
run or not); a key check at each caller of
`parse_property_key` (the variant would stay, with arms that nothing reaches).

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §13.5.1.1 Static Semantics: Early Errors | first rule | the identifier: not here (above); `MemberExpression . PrivateIdentifier`; `CallExpression . PrivateIdentifier`; `?. PrivateIdentifier`; `OptionalChain . PrivateIdentifier` | `check_private_delete` | ✗ (identifier: `#11-vm-legacy-delete-identifier`) | no |
| ECMA-262 §13.5.1.1 Static Semantics: Early Errors | second rule | parentheses, recursively, for the private forms | the same | ✗ (the same) | no |
| ECMA-262 §13.2.5 Object Initializer | PropertyName | derives no PrivateIdentifier | `parse_property_key` | ✓ | no |
| ECMA-262 §13.2.5.1 Static Semantics: Early Errors | MethodDefinition, second rule | a method, getter or setter with a private name | the same | ✓ | no |
| ECMA-262 §14.3.3 Destructuring Binding Patterns | BindingProperty | derives no PrivateIdentifier | `parse_property_key` from `parser/pattern.rs` | ✓ | no |
| ECMA-262 §13.15.5 Destructuring Assignment | AssignmentProperty | derives no PrivateIdentifier; read as an object literal first | `parse_property_key` from `parser/object.rs` | ✓ | no |

**Breadth**: K=1, M=6 → single PR.

## §4. Tests

- **Parser errors are tested as parser errors.** The grammar tables accept an error of the parser or of the compiler, so the compiler's
  own refusal (§2) would hide a hole. One test in `parser/` reads `parse_script(..).errors` for each invalid form below, inside a class
  that declares the name, in a method that is never called, a field initializer and a static block; and for each valid form, no error.
- Invalid: `delete this.#x`, `delete f().#x`, `delete o?.#x`, `delete o?.a.#x`, and each in one and in two pairs of parentheses;
  `x = {#a: 1}`, `x = {#a}`, `x = {#a(){}}`, `x = {get #a(){}}`, `let {#a: b} = c`, `({#a: b} = c)`, `function f({#a: b}){}`.
- Valid: the four of §1, `delete o?.#x.y`, `delete (a.b)`, `x = {"#a": 1}`, `({"#a": b} = c)`.
- `KNOWN_DEFECTS`: five rows go (`{#a: 1}`, `{#a(){}}`, three `delete` rows of a private member). `delete (a)` and `delete ((a))` stay.
- Existing tests that change, all because they fix today's result:

| Test | Change |
|---|---|
| `kept_for_pr_3`, the three `delete` rows of `stack_balance` (`vm/tests/tests_class_private_fields.rs`) | deleted |
| `vm/tests/tests_member_reference.rs`: the three `delete` rows of private members in the result table, the three in the stack table, `delete_of_a_private_member_keeps_its_lowering` | deleted |
| `vm/tests/tests_destructuring_refusal.rs`: `({#p: a} = b)` in the list of forms that the parser must accept | moves to the new parser test |
| PR 2's N26 `delete_is_kept_for_pr_3` | deleted |

- Mutants: parentheses not followed → `delete ((this.#x))`; any part of the chain tested, not the last → `delete o?.#x.y`; the first part
  tested only → `delete o?.a.#x`; the key's arm put back → `x = {#a: 1}`.

Speed: no run-time path changes; one line in the PR text. Estimate: 45 lines of code, 70 of tests, less what is deleted.

## §5. Documents and slots

- Slice plan row 0ba: its part on `delete` of a private member and on `#x` as an object key is done here. Its prefix spread is not this
  PR's. U §6 has the same row. The comment on `compile_delete` keeps `delete (x)` only.
- `#11-vm-class-private-fields` closes with this PR, because PR 1 and PR 2 have landed the reads and writes.
- `#11-vm-legacy-delete-identifier`: one line is added, that it also decides the forms in parentheses, in strict code (an error) and
  in non-strict code (valid).
- `#11-vm-parser-early-error-completeness` has no row of its own for these forms, so nothing changes there.
