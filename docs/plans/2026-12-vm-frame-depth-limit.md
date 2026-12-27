# A limit on the depth of JS frames — guard PR-2 (`#11-vm-js-frame-depth-limit`)

**Status**: plan; it passed one independent review, whose findings rev 3 applies. No `/elidex-plan-review`. Lane: VM P4. Umbrella: `docs/plans/2026-11-vm-stack-safety-guard.md` (row PR-2;
its rulings are not re-opened). A terminal slice of it: one PR. Rev 3.

Paths without a crate are relative to `crates/script/elidex-js/src/`. Code was read at `2b14139a5`. "Measured" is §8 and
nothing else; every other "after" is a prediction until the tests show it.

## §0. Summary

- Today a call from JS to JS pushes a `CallFrame` on the heap and nothing bounds how many. PR-1 bounds the Rust stack, which
  such a call does not use.
- One function, `resource_limit::check_frame` (NEW), asks whether one more frame may be pushed. The three functions that push
  frames ask it before they change anything.
- It holds two limits: **2^16 = 65,536 frames** and **2^24 slots of the value stack**. Either one gives the error PR-1 has: kind
  `VmErrorKind::ResourceLimit`, a `RangeError` that script can catch.
- A call that makes a generator does not ask. A resume that runs the body does, so an async call at the limit rejects its promise.
- Before that, in commits of their own: a base constructor makes its `arguments` object before its fields are defined, so that no frame
  owns a list of arguments while script runs (D-10); an error of `Op::InitializeFields` becomes catchable (today it leaves `run()` past every
  handler), and the consumers that treat this error unlike other throws, against the spec, stop doing so (D-9).

## §1. Scope

In: the above; the tests of §6; the comments and plan lines that become false (§7).
This is the interpreter's own state. It touches no entity, no ScriptSession operation and nothing in `vm/host/`.

Out, with the owner:

| Not here | Why | Owner |
|---|---|---|
| Rust-stack depth | bounded by PR-1's check, which stays as it is | `#11-vm-call-depth-guard` |
| Proper tail calls | §5 | `#11-vm-proper-tail-calls` |
| Running time: an endless loop, a handler that calls again at the limit (D-6), a microtask that chains itself (§5) | time, not memory; one mechanism for the three | `#11-script-running-time-unbounded` |
| The interim JSON encoding of `history` state and worker messages | D-9, the rows that stay | `#11-history-state-structured-serialize-fidelity` |
| `finally` of an async function whose later resume fails | the same outcome as for PR-1's error | `#11-vm-async-resume-failure-skips-finally` |
| Memory that script allocates as objects | reachable without any recursion; a rest array or an `arguments` object is such an object | none; not a stack |

## §2. Coupled invariants

- **I-1 Bound.** The memory of `VmInner::frames` and `VmInner::stack` has a bound that does not depend on the script.
- **I-2 Coverage.** Every production push of a frame that stays has asked.
- **I-3 State.** A refused push leaves the VM as the spec leaves it when the call throws there; no frame of a dead call remains.
- **I-4 Catchable.** The error is thrown at the push. Handlers between it and the entry frame see it, and every algorithm on
  the way takes the branch that the spec has for a throw (D-9).
- **I-5 Channel.** An async call rejects; it does not throw synchronously.
- **I-6 Cost.** At most 1.02 in instructions on a loop of plain calls, of `next()`, of `new`, and of `new` with a field.
- **I-7 One limit.** The same numbers in debug and release, and a test that reaches each.

| Pair | Intersection |
|---|---|
| I-1×I-2 | The bound holds only between two questions. What one frame or one native adds after its question is outside the limit: §4 D-2 gives the size of that rest. What a frame owns outside `stack` is bounded per frame or per slot (D-2, the table), and for the list of arguments only because of D-10. |
| I-1×I-3 | A refusal frees nothing by itself; the unwind does. `handle_exception` and `unwind_to` truncate `stack` to the depth of the handler or of the entry. |
| I-1×I-4 | A handler at the limit runs in a frame that is already there. It needs no reserve (D-6), so the bound has no second value. |
| I-1×I-5 | An async call at the limit still makes its coroutine: a heap object, not a frame. The frame that `push_js_call_frame` pushes for it is popped in the same function, so `frames` can hold one more for that time. |
| I-1×I-6 | Two loads and two compares of lengths that the push reads anyway. A budget in bytes would need a sum kept per frame (D-1). |
| I-1×I-7 | The frame limit is reached by a real script in both profiles. The slot limit takes 256 MiB, so its cells lower it (D-7). |
| I-2×I-3 | The question stands before the first change of `stack` or `frames`, and before the generator's state becomes `Running` (D-3). |
| I-2×I-4 | A caller of a push function that hands the error on with `?` out of `run()` breaks I-4. There is one: `Op::InitializeFields` (D-5). The others are `Op::Call*`, `Op::New*` and `Op::SuperCall*`, which go through `throw_error`, and Rust callers under `with_call_mode`. `Op::AsyncIteratorReturn` lets the error out of `run()` on purpose; D-9 ends that. |
| I-2×I-5 | `push_js_call_frame` and `call_internal` do not ask for a generator or async function. `resume_generator` asks for both, and only where it resumes. So the question is asked once per frame that stays, and in the function whose failure rejects. |
| I-2×I-6 | No question in `with_call_mode`: it also guards natives, which push no frame. |
| I-2×I-7 | The test seam counts and fails questions, so a cell can fail each push of a body in turn (D-7). |
| I-3×I-4 | On the inline path the callee and its arguments are still on `stack` when the error is thrown. `throw_error` removes them: a handler truncates to its `stack_depth`, a popped frame to its `cleanup_base`. |
| I-3×I-5 | `resume_generator` asks before it takes the suspended frame, so a refused generator is still suspended. A `return` or `throw` before the start needs no frame: it completes the generator without a question. The driver rejects the promise and does not resume it again. |
| I-3×I-6 | The question reads two lengths and changes nothing. |
| I-3×I-7 | A debug build also checks the balance of both stacks in `with_call_mode`. |
| I-4×I-5 | A synchronous `try` around an async call catches nothing at the limit; `await` or `.catch` sees the error. The adapter of a sync iterator in `for await` rejects its promise too (D-9). |
| I-4×I-6 | Building the error is out of line and cold. |
| I-4×I-7 | The error is the same for both limits, so a script cannot tell them apart. The numbers are not visible to script and may change. |
| I-5×I-6 | A resume asks twice: PR-1's check at the entry and this one. An operation on a generator that resumes nothing asks the first only. |
| I-5×I-7 | An async function that calls itself takes Rust stack at each level, so PR-1's check ends that recursion first. The cell for I-5 comes to the limit by plain calls and makes the async call there. |
| I-6×I-7 | The numbers are constants. No field of the VM is read; the override exists under `cfg(test)` only. |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §9.4 Execution Contexts | — | the execution context stack; the text gives it no bound | `check_frame` (NEW) | ✓ | yes |
| ECMA-262 §10.2.1.1 PrepareForOrdinaryCall | 12 | the push of the callee's context | `push_js_call_frame`, `call_internal` | ✓ | yes |
| ECMA-262 §10.2.1 [[Call]] | 4 | a class constructor throws its TypeError; it pushes no frame here, so it does not ask | `push_js_call_frame`, `call_internal` (unchanged) | ✓ | yes |
| ECMA-262 §10.2.2 [[Construct]] | 3–4 | the object is made, then the context is pushed: a refusal comes after the getter of `prototype` ran | `do_new`, `construct_synchronous` (unchanged) | ✓ | yes |
| ECMA-262 §10.2.2 [[Construct]] | 6.b, 8 | the fields are defined, then the body's declarations are instantiated; the exchange with the next row cannot be seen (D-10) | `compile_nested_function` (D-10) | ✓ | yes |
| ECMA-262 §10.2.11 FunctionDeclarationInstantiation | 22 | the `arguments` object of strict code: unmapped, from the list of arguments | `compile_nested_function` (D-10); `op_create_arguments` (unchanged) | ✓ | yes |
| ECMA-262 §15.7.1 Static Semantics: Early Errors | FieldDefinition | `arguments` in an Initializer is a Syntax Error | `visit_expr` of `scope/visitor.rs` (unchanged) | ✓ | yes |
| ECMA-262 §10.2.2 [[Construct]] | 6.c | an abrupt InitializeInstanceElements of a base class leaves the constructor | `Op::InitializeFields` | ✓ | yes |
| ECMA-262 §13.3.7.1 Runtime Semantics: Evaluation | SuperCall 12 | the same of a derived class: thrown at `super()`, so a `try` around it catches | `Op::InitializeFields` | ✓ | yes |
| ECMA-262 §15.5.2 Runtime Semantics: EvaluateGeneratorBody | — | making a generator does not run the FunctionBody (step 1, the parameters: D-4) | `create_coroutine` (unchanged; does not ask) | ✓ | yes |
| ECMA-262 §27.8.3.2 GeneratorValidate | 6 | a running generator: TypeError, no question | `resume_generator` | ✓ | yes |
| ECMA-262 §27.8.3.3 GeneratorResume | 2, 5–6 | completed: a done result, no question. Else the state changes and the generator's context goes back on the stack: the question stands before step 5 | `resume_generator` | ✓ | yes |
| ECMA-262 §27.8.3.4 GeneratorResumeAbrupt | 2–3, 6–7 | not started: completed without running the body; completed: the completion itself; neither asks. Suspended at a `yield`: as GeneratorResume 5–6 | `resume_generator` (D-3) | ✓ | yes |
| ECMA-262 §27.10.5.2 AsyncBlockStart | 1.h | a throw completion rejects the promise | `drive_async_coroutine` (unchanged) | ✓ | yes |
| ECMA-262 §14.15.3 Runtime Semantics: Evaluation | — | `catch` and `finally` run for this error as for any throw | `route_abrupt` (unchanged) | ✓ | yes |
| ECMA-262 §7.4.11 IteratorClose | 5 | the incoming throw against an error of `return()` | `iter_close` (D-9) | ✓ | yes |
| ECMA-262 §7.4.15 AsyncIteratorClose | 5–6 | the same in `for await` | `Op::AsyncIteratorReturn` (D-9) | ✓ | yes |
| ECMA-262 §27.1.5.2.1 %AsyncFromSyncIteratorPrototype%.next ( [ value ] ) | 7 | an abrupt step rejects the promise made in step 3 | `adapter` (D-9) | ✓ | yes |
| ECMA-262 §27.1.5.2.2 %AsyncFromSyncIteratorPrototype%.return ( [ value ] ) | 7, 11 | the same | `adapter` (D-9) | ✓ | yes |
| ECMA-262 §27.1.5.2.3 %AsyncFromSyncIteratorPrototype%.throw ( [ value ] ) | 7, 8.d, 11 | the same | `adapter` (D-9) | ✓ | yes |
| ECMA-262 §27.1.5.4 AsyncFromSyncIteratorContinuation | 3, 5, 8 | the same | `adapter` (D-9) | ✓ | yes |
| ECMA-262 §27.5.2.1 NewPromiseReactionJob | 1.h.i | an abrupt handler calls the [[Reject]] of the reaction's capability | `run_reaction` (D-9) | ✓ | yes |
| ECMA-262 §15.10.3 PrepareForTailCall | — | the caller's resources are released or reused | not implemented; tail frames count (§5) | ✗ (`#11-vm-proper-tail-calls`) | yes |
| ECMA-262 §17 Error Handling and Language Extensions | — | the list of permitted deviations has no resource limit | `check_frame` (NEW): a limit of elidex | ✓ | yes |
| WHATWG HTML §8.1.8.1 Event handlers | *get the current value* 3.7 | a body that does not parse, and only that, is reported and gives null | `lazy_compile_handler` (unchanged, D-9) | ✓ | yes |
| WHATWG HTML §7.2.5 The History interface | *shared history push/replace state steps* 3 | rethrow | `structured_serialize_for_storage` (unchanged, D-9) | ✗ (`#11-history-state-structured-serialize-fidelity`) | yes |
| WHATWG HTML §7.4.6.2 Updating the document | *restore the history object state* 2 | catch, the state is null | `structured_deserialize` (unchanged, D-9) | ✗ (`#11-history-state-structured-serialize-fidelity`) | yes |
| WHATWG HTML §9.4.4 Message ports | *message port post message steps* 5 | rethrow | `serialize_message` (unchanged, D-9) | ✗ (`#11-history-state-structured-serialize-fidelity`) | yes |
| WHATWG HTML §8.1.4.5 Killing scripts | — | a user agent may limit the resources of a script, memory included | `check_frame` (NEW) | ✓ | yes |

**Breadth**: K=2, M=29. **Split decision**: one PR (D-8), though the preflight recommends a split from M=20 on. Eleven rows come from D-9: seven
are the spec's side of four small branches that one commit removes, four are code that does not change. Three rows are the grounds of D-10, which
moves one block of the compiler.

**What the specs decide.** ECMA-262 is silent on a limit. HTML §8.1.4.5 permits one and names memory. It lists what the user
agent may then do: throw a QuotaExceededError, abort the script, ask the user, or slow the script down. A `RangeError` is not
on that list. The class was ruled for the whole program (umbrella §0.1) and is not re-opened here.

### §3.1 User-input touch audit

Script controls the depth, the number of locals, the nesting of `try`, the arguments of every call and what a field initializer does. The touched sites
take no other input. Pre-existing code next to them whose exposure changes: the callers of the push functions, which can now
get an error where they got none. They are the instructions of I-2×I-4 (`git grep -n 'push_js_call_frame(' -- crates`,
verified 2026-12-27: `dispatch_ic.rs` 470 / 479 / 512 / 528, `ops.rs` 750, `dispatch_class.rs` 336, `instance_elements.rs` 88).
`call_internal` and `resume_generator` could fail with this kind before (their entry check), so no new consumer of the kind appears.
The ones that ask for the kind are in the table of D-9.

## §4. Decisions

Fixed by the driver's brief: where the question stands, that memory is what is bounded, the error, one limit for both
profiles, `Op::InitializeFields` in this PR, the rejection of an async call, no design of tail calls, the number of frames, and that no
consumer keeps a special case against the spec (D-9). The rest is this plan's.

**D-1. Two limits: the number of frames and the length of the value stack.** A `CallFrame` is 224 B, and `stack` holds its
locals and operands at 16 B each (§8 M-1). A count alone leaves the locals open: up to 65,535 per frame, about 1 MiB. A length alone
leaves open what a frame owns outside `stack`, above all its exception handlers (D-2, the table).

| Lens | Two limits | One budget in bytes |
|---|---|---|
| Spec | silent | silent |
| Security by structure | each vector has its own bound | one number, but a frame's handlers grow after its push, so the sum is wrong unless `try` is charged too |
| Ideal over pragmatic | two numbers, each with a meaning | one number, with a running sum in every frame |
| Time | the count also bounds what one GC scans and one unwind pops | plain recursion could go to about a million frames in the same 256 MiB, where a collection scans them all (M-3: 2.8 s) |

No principle prefers the budget. Two limits.

**D-2. The numbers.** `MAX_STACK_SLOTS` (NEW) = 2^24. `MAX_JS_FRAMES` (NEW) = 2^16.

- *Slots.* 2^24 slots are 256 MiB. A native that calls back into JS can keep its values on `stack` meanwhile, so the limit also ends some work on
  large arrays. Three forms, read in the code: `sort` with a comparator holds one slot per element until it ends (`native_array_sort`);
  `Array.from` over an iterator one slot per result until it has them all, then copies them to the new array (`drain_iterator`); `Map.groupBy` one
  slot per item and one per distinct key, so two per item when all keys differ (`vm/natives_collections/group_by.rs`). A spread does not: it writes each
  value into its array at once (`op_array_spread`). 2^24 elements are 16 times what `sort` with a comparator took 1.2 s for (M-5), so a smaller
  limit would refuse work that a script can finish. `STRING_LEN_LIMIT` is 2^24 too.
- *Frames.* A plain recursion of 2^16 frames takes about 34 MiB more than an empty script (M-2). What a frame owns outside `stack` while script
  runs, by the fields of `CallFrame` (all others are plain values or handles):

  | Field | What it holds | Bound |
  |---|---|---|
  | `actual_args` | the arguments of the call, up to `MAX_CALL_ARGS` (65,536) values, 1 MiB | none is owned while script runs (D-10); one list at a time, from the push to `Op::CreateArguments` |
  | `exception_handlers` | one entry of 32 B per active `try`, `for`-`of` or array pattern | at most one per nesting level, so the parser's `MAX_NESTING_DEPTH` (1,024): 32 KiB per frame, 2 GiB for 2^16 frames |
  | `shared_upvalues` | 8 B per local slot, up to the highest one that closures share | below `local_count`; with the spare room of a growing `Vec` 16 B per local, so together no more than the slots: 256 MiB |
  | `tdz_overflow` | one bit per local after the 64th | together 2 MiB, by the slot limit |
  | `local_upvalue_ids` | 4 B for each capture of a parameter that the body declares again | none per frame: it grows with the closures that the frame makes, without any recursion. Each entry names a larger cell in the `upvalues` of `VmInner`, so this is memory that script allocates as objects (§1) |
  | `upvalue_ids` | the captured variables of the function | shared with the function object (`Arc`), so part of an object (§1) |

  So the largest list that a frame owns while script runs is that of its handlers, and 2^16 frames own at most about 2 GiB there, which is
  what one array may hold today (`DENSE_ARRAY_LEN_LIMIT`, 2^27 values). 2^17 would pass it.
  A limit of 10,000, as `MAX_BIND_CHAIN_DEPTH` has, would hold about 0.3 GiB there, but would end recursions of 10,000 to 65,536 that work
  today, and ECMA-262 limits no program; the spec ranks first.
- *What is outside.* The question is asked before the push. So `stack` can pass the limit by one frame, by the arguments of one call
  (`MAX_CALL_ARGS`), and by what one native collects before it next calls JS (bounded by `DENSE_ARRAY_LEN_LIMIT`, as today). The one frame is its locals
  (`local_count`, a `u16`) and its operands. `local_count` does not bound the operands: a template literal, for one, keeps all its parts on `stack` until it
  joins them, so their number follows the length of the source. The next question counts them, whichever call or resume asks it.
- `stack` and `frames` grow by doubling, so their capacity can be twice what they hold, and they keep it after the unwind, as they do today.

**D-3. Where the question stands.** `resource_limit::check_frame(frames, slots)` (NEW), beside `check_entry`, `#[inline]`, its error `#[cold]`.
It takes the two lengths before the push and refuses when `frames >= MAX_JS_FRAMES` or `slots >= MAX_STACK_SLOTS`.

| Function | Place | Changed before it |
|---|---|---|
| `VmInner::push_js_call_frame` | after the class-constructor test, before `actual_args` is copied; not for a generator or async function | nothing in the function |
| `call_internal` (same type) | after the class-constructor test, before `stack` is resized; not for a generator or async function | nothing in the function |
| `VmInner::resume_generator` | only where the generator is resumed: in the last arm of the `match` on state and completion, directly before the state becomes `Running` and the frame is taken | nothing |

`resume_generator` in full. The two lengths are read before the generator is borrowed. CP-2, PR-1's check, stays the first statement, for every row.

| State | Completion | Result | Question |
|---|---|---|---|
| completed | `next(v)` | `undefined`, done | no |
| completed | `return(v)` | `v`, done | no |
| completed | `throw(e)` | throws `e` | no |
| running | any | TypeError | no |
| not started | `return(v)` | NEW arm: the state becomes `Completed`, the suspended frame is dropped; `v`, done | no |
| not started | `throw(e)` | NEW arm: the same, then throws `e` | no |
| not started | `next(v)`, and the first step of an async function | the body runs | **yes** |
| suspended at `yield`, `yield*` or `await` | any | the frame goes back, also when no handler of it takes the `return` or `throw` | **yes** |

*Spec*: §27.8.3.2 step 6, §27.8.3.3 step 2 and §27.8.3.4 steps 2 and 3 end before any context is pushed. A question there would turn a result that the
spec fixes into a `RangeError`. For a generator that has not started it would do more: a refused `return` or `throw` would leave it suspended, and a later `next()`
would run a body that the spec has ended. The two NEW arms make the order of the spec visible in the code; today those cases push the frame and pop it.
Nothing is lost with the dropped frame: it never ran, so it has no open cell and no handler. A frame of an async function never reaches them, since its
first step is a `next`. CP-2 can still refuse any row when the Rust stack is short, as before this PR.

*Known limit: natives.* A call from native to native asks for no slots. What natives hold on `stack` is bounded by PR-1's depth check and by
`DENSE_ARRAY_LEN_LIMIT`, not by the slot limit, so I-1 is exact for calls of JS functions only. A question in `with_call_mode` would close that. It
would cost a compare on each native call and would lower the largest array that a native can collect from a native iterator from 2^27 to 2^24.

**D-4. Making a generator does not count.** The call leaves a heap object and no frame.
*Spec*: §15.5.2 does not run the FunctionBody; its context returns to the stack in GeneratorResume step 6. (Its step 1 binds the parameters in the
call. elidex does that at the first resume, a known defect: `#11-vm-generator-parameters-bound-at-first-next`. The question then stands before it.) *Security*: nothing on either stack remains to bound.
*One issue, one way*: the resume is the one place that asks for a coroutine. All agree. The list of arguments of such a call waits in the generator, an object.
The same rule gives the async result of the brief: the call makes its promise, the resume fails, `drive_async_coroutine` rejects.

**D-5. `Op::InitializeFields` throws like every other call.** `dispatch.rs:912` hands an error on with `?`. Its comment
says an error there breaks a VM invariant; with a limit that is false. On a prototype that has the limit and not this change
(M-6), `class A { x = new A }` gives, depending on whether the frame refused is the constructor's or the initializer's:

| | constructor's frame refused | initializer's frame refused |
|---|---|---|
| `try { new A } catch` | caught | **not caught** |
| `new A` in an async function | rejected | **`InternalError` in the caller**: the constructor's frame stays and the loop goes on in it |

The change routes the error through `throw_error`, as the arms of `Op::CallMethod` and `Op::New` do. With it all four are right (M-6).
*Spec*: §10.2.2 step 6.c and §13.3.7.1 SuperCall step 12 hand on a throw completion. No principle speaks for the old form.

**D-6. No reserve at the limit.** A call from `catch`, `finally` or an iterator's `return()` in the deepest frame fails like any other call. The
error then goes one frame up, where there is room for one call, and so on.

- *Spec*: §14.15.3 runs the handler and takes its completion; it gives handlers no room of their own.
- *Security*: a reserve is a second, higher limit that a handler can recurse into. It would need a limit too.
- *Ideal over pragmatic*: one rule for every call.
- *Not needed by the VM*: building the error pushes no JS frame, and the unwind is a loop.

All agree. A handler that calls again can still make the *number* of calls very large while the depth stays at the limit (M-7). No frame limit that
leaves room for real programs changes that, and a reserve would not either. It is running time, not memory, of the same kind as an endless loop, which nothing in
the VM ends today. HTML §8.1.4.5 names time limits as a separate resource. Owner: `#11-script-running-time-unbounded`.

**D-7. The test seam.** Two parts, both `cfg(test)`, in the module that has `inject` and `count`:

- `CheckKind::Frame` (NEW) and `InjectAt::Frame` (NEW): fail or count the n-th question. A cell can thus refuse each push of a body in turn, both
  parities of D-5 included, at no depth.
- `with_slot_limit` (NEW): a lower slot limit on this thread while a closure runs. The real one takes 256 MiB. The frame limit needs none: a
  recursion of 50,000 is in the suite today.

A field per VM was the other option. It would be production state that no production code writes, read on each call.

**D-8. One PR, four commits.** With the limits, plain recursion reaches D-5 and most of D-9; without them only PR-1's check does. D-10 comes first: the
bound of D-2 is false without it.

1. D-10 and its cells (§6 part 1).
2. `check_frame` with the test seam only (it always passes in production), its three call sites, the two NEW arms of `resume_generator`, D-5, and the cells
   of part 2.
3. D-9 and its cells (part 3).
4. The two limits, the cells of part 4, the replaced test, the plan lines of §7.

Two touched files have more than 1,000 lines, and each is a single unit: `vm/dispatch.rs` (1,041), one instruction loop, of which two arms
change, and `vm/object_kind.rs` (1,726), one enum with its docs, which loses one field.

**D-9. The error is a throw like any other: a consumer asks for the kind only where the spec asks a question that the kind answers.** The table has
every production site that asks whether an error is the resource limit and then treats it apart, in every crate:
`git grep -nw -e is_resource_limit -e ResourceLimit -- crates`, tests taken out by hand, verified 2026-12-27. The same search finds the constructors
of the kind and its definition (the control), and nothing outside `elidex-js`.

"Reached" means: by plain recursion, once the frame limit exists. Where it says yes, a method or getter of the script that recurses without end is enough.

| Site | The spec's branch | Reached | Verdict |
|---|---|---|---|
| `vm/dispatch_iter.rs` `iter_close`: the error of `return()` replaces the throw under way | ECMA-262 §7.4.11 step 5: the throw under way goes on, whatever `return()` did | yes | **remove**, commit 3 |
| `vm/dispatch.rs`, arm of `Op::AsyncIteratorReturn`: the error leaves `run()` past the function's handlers | §7.4.15 step 5: as above. Step 6: without a throw under way, the error is thrown where the loop stands | yes | **remove**, commit 3 |
| `vm/async_iter.rs` `adapter`: the error is thrown to the caller of `next`, `return` or `throw` | §27.1.5.2.1 step 7, §27.1.5.2.2 steps 7 and 11, §27.1.5.2.3 steps 7, 8.d and 11, §27.1.5.4 steps 3, 5 and 8: IfAbruptRejectPromise. The promise exists since step 3 | yes | **remove**, commit 3 |
| `vm/natives_promise_reaction.rs` `run_reaction`: an element function of `Promise.all` and its siblings fails, and the child promise has a constructor from the script (`Symbol.species`): the combinator's promise is rejected, the child is not | §27.5.2.1 step 1.h.i: the child's [[Reject]] is called | no: the element functions are native, and `finish_resolution` turns an error of a `then` getter into a rejection. PR-1's check reaches it | **remove**, commit 3, with the field `combinator` of `ObjectKind::PromiseCapability`, its trace in `vm/gc/trace.rs` and the third parameter of `capability`, which nothing else reads |
| `vm/host/event_handler_attrs.rs` `lazy_compile_handler`: the error is handed on; other compile errors are reported and give null | HTML §8.1.8.1, *get the current value of the event handler*, step 3.7: null is for a body that is not parsable or has an early error. ECMA-262 §17: no other error may be treated as an early error | no: it asks a compile error, and compiling pushes no frame. A refused frame of the compiled script goes the same way through `?` | **keep**: the kind is the answer to step 3.7's question |
| `vm/host/structured_serialize.rs` `structured_serialize_for_storage`: the error is thrown; other errors give no state | HTML §7.2.5, *shared history push/replace state steps*, step 3: rethrow any exception | yes | **keep**: for the direct refusal this arm is the spec's branch. What is against the spec is the arm for the others, part of the interim JSON encoding. Out: `#11-history-state-structured-serialize-fidelity` |
| `vm/host/worker_scope.rs` `serialize_message`: the error and script throws are thrown; other errors become DataCloneError | HTML §9.4.4, *message port post message steps*, step 5: rethrow any exception | yes | **keep**, for the same reason. Out: the same slot |
| `vm/host/structured_serialize.rs` `structured_deserialize`: the error is thrown by `pushState`; other errors give null | HTML §7.4.6.2, *restore the history object state*, step 2: catch it, the state is null | no: `parse_json_str` runs no script and asks for no stack. Only a test hook makes the error there | **remove, but not here**: the spec ends this throw, no limit of this PR reaches it, and the slot replaces the function. Out: the same slot |

Three more hits convert a kind and give no other outcome than an error: `From<CompileError> for VmError` and `js_error_class` (`vm/error.rs`),
and `compile_regexp` (`vm/regexp_compile.rs`). They stay.

The two rows on `history` and `postMessage` speak of the direct refusal: the error that no handler has met. A `finally` on the way, or a `catch` that throws
it again, turns it into an ordinary thrown value (`Op::EndFinally` calls `throw_value`), as it does with every VM error. `serialize_message` throws that too.
`structured_serialize_for_storage` swallows it like any script throw: `pushState({ get x() { try { f() } finally {} } }, "")` with the frame of `f` refused stores no state and does
not throw, where step 3 rethrows. That is the existing defect of the slot, not a new one; its text gets this example.

*Grounds.* Spec: the steps above; ECMA-262 has one kind of throw completion. One issue, one way: one rule for all errors. The P0 plan decided the same
for every subject (its D-P0-4: the spec's exception branch). Its C-3, the error surfaces, speaks for the removed branches; the spec ranks first.

*What is lost.* A limit error of `return()` is not reported when another throw is under way; the script sees that throw. In the species case the error
goes to the child's reject function and to nothing else (§27.5.2.1 step 1.h.i). What the combinator's promise then does follows from its other inputs:

- With one input it stays pending (`all`: §27.5.4.1.2 step 5.e.vi does not run, so the count never reaches 0; `race`: its [[Resolve]] was not called).
- `Promise.race` with a second input that settles: it settles with that one (§27.5.4.5.1 step 1.d hands the same two functions to every input).
- `Promise.all` with another input that rejects: it rejects with that reason (step 5.k hands [[Reject]] to every input).
- If the child's reject function throws, the error is reported, as for every reaction job (`run_reaction`).

`fail_reaction_owner` stays for reactions whose derived promise elidex does not make (P0a-1 D-16): there is no child to reject.

After it, `iter_close` answers `Ok` for every close under a throw, and `close_on_throw` always returns the error it was given.

**D-10. A base constructor makes its `arguments` object before its fields are defined.** While script runs, no frame owns the list `actual_args`.
Today `compile_nested_function` emits `Op::InitializeFields` before `Op::CreateArguments`, so a field initializer runs while the constructor's frame owns up to
1 MiB that neither limit counts. With `class A { x = new B(); constructor() { arguments } }`, where `B` is `A` bound to 65,535 values, each pair of
frames would own such a list. The new order in the function:

1. `initialize_var_slots`
2. if `arguments` is used: `CreateArguments`, `SetLocal`, `InitLocal`, `Pop`
3. for a base class with fields: `InitializeFields`, `Pop`
4. the parameter prologue, then the body

*Why script cannot tell.* The spec defines the fields in §10.2.2 step 6.b and makes the object in step 8 (§10.2.11 step 22). The two can be exchanged:

- What the object is made of is fixed. The list of arguments is a copy from the push, and no initializer can reach it. A change to an object in the list is
  seen through the same reference in both orders.
- `op_create_arguments` looks nothing up. The prototype is the realm's %Object.prototype% (a field of the VM), `length` is defined on the new object, no setter and no
  getter is asked. It also has no error, so the order of errors is the same: an initializer that throws still ends the call before any default is evaluated.
- An initializer cannot reach the object or its binding. `arguments` in an Initializer is an early error (§15.7.1), through arrows too; `visit_expr` in
  `scope/visitor.rs` refuses both. A nested ordinary function or method has an `arguments` of its own. The initializer's scope is a child of the class scope, not of the
  constructor's. The core has no `eval` global; when a direct eval comes, §19.2.1.1 step 12.h refuses `arguments` there.
- The object is in no list that script can read, and elidex has no `WeakRef` or `FinalizationRegistry` through which an earlier collection would show.

*Why `initialize_var_slots` may stand first.* It writes `undefined` to the slots of `var` and function names that are not parameters. The push has
already cleared these slots. It clears no TDZ bit, and no cell is open on the frame, since no closure of the constructor exists yet.

*Every other way from a push to the take.* Only `compile_nested_function` emits the op, and only when it sets `needs_arguments`, which alone makes a push copy the list.

| Way | Script before the take? |
|---|---|
| a derived constructor | no: its fields are defined after `super()`, which stands in the parameters or the body, both after the op |
| a synthesized default constructor | it has no list: `needs_arguments` is false |
| an arrow, a static block, a field initializer | the same; `arguments` in an arrow belongs to the function around it |
| a generator or async function | no: `create_coroutine` runs no script and moves the frame into the generator, so the list is part of an object. The first resume starts at the first op |
| a rest parameter | no: the push makes the array; it can collect garbage and runs no script |
| an exception handler | none can be active before the op |

*What this does not bound.* The `arguments` objects stay reachable from the frames, so the script above still holds one per level. That is memory
that a script allocates as objects (§1), as with one array per level; the collector knows it as such, and no list of the interpreter is left outside the limits.

*Lenses.* Spec: a script cannot tell the two orders apart. Security by structure: the list has no owner to account for, so no third limit. One issue, one way: every
function takes its list first. The other option, to count the list as slots, would add a sum kept per frame (D-1). All agree.

## §5. Tail calls and microtasks

**Tail calls: a known deviation.** ECMA-262 §15.10.3 requires a tail position call to release or reuse the caller's
resources. The VM does neither, so tail frames count. `function f(n) { return n ? f(n - 1) : 0 } f(1e6)` runs today and gives a `RangeError`
after this PR. That is a deviation from the spec, recorded here and in `#11-vm-proper-tail-calls` (umbrella §0). When tail calls
release their frame, they stop counting without a change to the limit. Text for the slot:

> Since guard PR-2 a recursion in tail position ends in a `RangeError` at `MAX_JS_FRAMES` (2^16) frames, where ECMA-262 §15.10.3 requires
> constant resources. Before it, the recursion ran until memory ended. **Re-eval-date**: 2027-03-31.

**Microtasks: re-evaluated, not bounded by this PR.** A job that queues the next job returns before that one runs, so its frame is gone;
`frames` and `stack` are as low at the millionth job as at the first, and neither limit sees anything. `drain_queue_pass` runs until the queue is
empty, and HTML §8.1.7.3 "perform a microtask checkpoint" says the same, so the loop itself is what the spec asks for. What is missing is a limit on
running time, which HTML §8.1.4.5 permits. An endless loop and the handlers of D-6 need the same mechanism, so one slot takes the three:
`#11-script-running-time-unbounded` (owner VM P4). `#11-vm-microtask-self-chaining-unbounded` closes into it. **Re-eval-date**: 2027-03-31.

## §6. Tests

New file `vm/tests/tests_resource_limit/frame.rs` (NEW), except where another is named. The number of a refused question is a literal in the test, with
a comment that lists the questions before it; the cell also asserts that the count of the whole body is the literal it expects. No number comes from a
count of the implementation. Question 1 is always the script's own frame. Definitions are evaluated before the body, in a script of their own.

Part 1, the list of arguments (D-10), in `vm/tests/tests_arguments_in_parameters.rs`:

| Cell | Asserts |
|---|---|
| the emitted order | `class C { x = 1; constructor(a = 2) { var v; arguments } }`: in the code of `C`, `CreateArguments` stands before `InitializeFields`, and that before the first `GetLocal` |
| no frame owns a list | a native `owners()` counts the frames whose `actual_args` is set. It gives 0 in a field initializer of a class whose constructor uses `arguments`; in one that is reached through the field `x = new B()` of another such class; in a field of a class derived from it; in a default parameter; in the body of a generator and of an async function |
| the values | `class C { a = 1; b = this.a + 1; constructor(p, q = arguments.length, ...r) { var v; this.out = [arguments.length, arguments[0], q, r.length, v, this.b].join() } }`: `new C(7, undefined, 8, 9).out` is `"4,7,4,2,,2"` |
| the order of effects | a field initializer runs before a default parameter; when it throws 5, the default is not evaluated and the caller catches 5 |

No source in `compiler/bytecode_pins` has both ops in a base constructor: in each file `InitializeFields` stands in a written derived constructor, a default derived one and
a default base one only (grep verified 2026-12-27). So the pins do not change, and commit 1 does not renew them; a difference there is a mistake. If a source with both
has come in by then, commit 1 renews the pins (`ELIDEX_RENEW_BYTECODE_PINS=1`).

Part 2, with the injected refusal:

| Cell | Asserts |
|---|---|
| every push is catchable | the bodies of the next table. Each question after the first is refused in turn: `catch` sees a `RangeError` with the known message, `finally` ran, both stacks are back at their depth, and the same body then runs clean |
| the second round at one call site | `for (let i = 0; i < 2; i++) f()` and the same with `o.m()`: question 3 is refused, where the call site's cache already holds the callee: caught, and `f` ran once |
| a field initializer, both parities | `new A` with a field that constructs `A`, refused at the constructor's frame (question 4) and at the initializer's (question 3): caught by the script |
| the same for a derived class | a `try` around `super()` catches it |
| the same in an async function | the promise is rejected, the caller goes on in its own frame |
| an async call | as `af()` and as `af.call()`, question 2 refused: no synchronous throw; the promise is rejected with a `RangeError` |
| making a generator | asks nothing; `next()` refused leaves the generator suspended, and the following `next()` gives the first value |
| a refusal after a `yield` | `function* g() { yield 1; yield 2 }`: three calls in one script: the first `next()` gives 1, the second (question 3) is refused, the third gives 2 |
| what resumes nothing does not ask | question 2 is armed and does not fire: `next()`, `return(7)` and `throw(5)` of a completed generator (done, 7 done, throws 5); `next()` of a running one, called in its own body, with question 3 armed (TypeError); `return(7)` and `throw(5)` of one that has not started. After each of the last two, `next()` is done and the body never ran |

| Body | Questions |
|---|---|
| `f()`; `o.m()`; `f(...[1])`; `new F()`; getter `o.x`; setter `o.x = 1`; `[1].forEach(f)`; `it.next()` | 2 each |
| `new A()` with `class B { constructor() {} } class A extends B {}` | 3 |
| `new A()` with `class A { x = 1 }` | 3 |
| `for (const x of it) break`, where `[Symbol.iterator]`, `next` and `return` of `it` are functions and `return` is read through a getter | 5: the fourth is the getter |

Part 3, the consumers of D-9:

| Cell | Asserts |
|---|---|
| `for await`, a throw under way | `for_await_close_distinguishes_resource_limit_from_script_range_error` (`sink.rs`) pins the old rule. It becomes `for_await_close_keeps_the_throw_over_any_error_of_return` (NEW): for both of its bodies, the call with `limit` as `return` rejects with 5, as the one with a script `RangeError` does |
| a getter named `return` | the getter refused: `for`-`of` whose body throws 5 gives 5; with `break` it gives the `RangeError` (§7.4.11 steps 3, 5 and 6) |
| `for await`, `break` | `return()` fails with the limit error: a `try` around the loop in the same function catches the `RangeError`, and its `finally` runs |
| the sync close | `return()` fails with the limit error: `for`-`of` whose body throws 5, a destructuring whose target throws 5, and `Array.from` whose callback throws 5 all give 5; `for`-`of` with `break` gives the `RangeError` |
| the adapter | called from Rust on the adapter object: `next`, `return` and `throw` with the inner method refused, and `next` with the getters of `done` and `value` refused, return a promise that is rejected with a `RangeError` |
| a child from `Symbol.species` | the refusal is injected at `Entry(Call)`, since element functions are native and push no frame. `Promise.all` and `Promise.race` over one input, its element function refused: the child's reject function gets the `RangeError` once, and the combinator's promise is pending |
| the same with a second input | `Promise.race([p1, p2])`, `p1`'s function refused, `p2` fulfilled with 2: the result is fulfilled with 2. `Promise.all([p1, p2])`, `p1`'s refused, `p2` rejected with 7: the result is rejected with 7. The child of `p1` gets the `RangeError` in both |
| the same, the child's reject function throws | exactly one report (`count_reports`); the combinator's promise is pending |
| the rows that stay | `rl_push_state_resource_limit_throws_no_entry` and `rl_worker_post_message_resource_limit_is_range_error` (`html.rs`) get a case with the getter's own frame refused, with no handler in the getter: the direct refusal. The case with a `finally` belongs to the slot (D-9) |

Part 4, with the limits:

| Cell | Asserts |
|---|---|
| the exact frame limit | in `tests_stack_guard.rs`, in place of `recursion_without_a_native_is_not_limited`: `f(MAX_JS_FRAMES - 2)` returns (the script's frame and `f(0)` count), one more is a `RangeError`, and the VM goes on |
| the slot limit | under `with_slot_limit`: frames with many locals end in the error far below the frame limit; `sort` with a comparator over more values than the limit does too; without a callback it does not |
| the comparison | `check_frame(MAX_JS_FRAMES - 1, 0)` and `check_frame(0, MAX_STACK_SLOTS - 1)` pass, one more of either is refused. Under `with_slot_limit(L)`, with `stack` filled from Rust so that the question sees L − 1 and then L slots: `push_js_call_frame`, `call_internal` and `resume_generator` each pass at L − 1 and refuse at L. After the refusal the generator is still suspended |
| what resumes nothing, at the real limit | plain calls to the last frame, and there the six operations of part 2: each gives the result of the spec, and the plain call beside it is refused |
| an async call at the real limit | plain calls to the last frame, then the async call: rejected |
| handlers at the limit | a call in `catch` of the deepest frame fails, the same call one frame up succeeds |

`deep_construction_through_super_is_a_range_error` and the depth cells of `tests_m4_11.rs` (1,000 and less) stay as they are.

Each of these changes must turn a cell red: the order of D-10 taken back; the question removed at each of the three places; the question passed over when the call site's
cache holds the callee; the question asked for an async callee in `push_js_call_frame`, and in `call_internal`; the question in `resume_generator`
moved behind the take, and moved up to CP-2; either NEW arm of `resume_generator` removed; `slots` ignored on a resume; `>` in place of `>=` for either limit; D-5 taken
back; each of the four branches that D-9 removes put back; either arm of the two serializers that D-9 keeps dropped; either limit dropped from `check_frame`.

**Speed.** Bound: 1.02 in instructions retired for each script, release, features `engine,compat-webapi`, the PR's head against its base, median of 5 runs with
the two builds in turn (`/usr/bin/time -l`). Measured once, on the final head. A figure above the bound goes to the driver before anything is changed for it.

```js
// call
function f(a) { return a; } (function () { let s = 0; for (let i = 0; i < 3000000; i++) { s = f(i); } return s; })();
// next()
function* g() { while (true) { yield 1; } } (function () { const it = g(); let s = 0; for (let i = 0; i < 3000000; i++) { s = it.next().value; } return s; })();
// new
function C() {} (function () { let s; for (let i = 0; i < 3000000; i++) { s = new C(); } return typeof s; })();
// new, with a field
class D { x = 1; } (function () { let s; for (let i = 0; i < 3000000; i++) { s = new D(); } return s.x; })();
```

The prototype gave 1.0036 for calls and 1.0028 for generator steps (M-4); the two forms of `new` were not measured.

## §7. Text that becomes false

In the code (commit in which it does): the doc of the field `actual_args` of `CallFrame`, the doc of `FunctionCreation::ClassConstructor`, "starts by defining the fields", and
the comment at the emission in `compile_nested_function`, which give the old order (1); the comment above `Op::InitializeFields` and the doc of
`op_initialize_fields` (2); the doc of `resume_generator` and its comments on the early exits (2); the comment of
`generator_return_on_never_started_skips_body_entirely` in `tests_generator.rs`, which names the old path (2); the header of `resource_limit.rs`, "the one check site of the
four VM entries", and its rule that a cell derives `n` from a dry run, which the cells of §6 do not follow (2); the doc of `push_js_call_frame`, which names one reason
for an `Err` (2); the comments at the four branches that D-9 removes, which go with them, and the doc of `close_on_throw` (3); the doc of `VmErrorKind::ResourceLimit`
and of `STACK_EXHAUSTED_MSG`, which name a stack probe only (4).

In the plans, corrected with this plan: the umbrella's PR-2 row, its sentence on a mapping of `StackExhausted` that does not exist, and the dates of two
slots, and the owner of the self-chaining Promise; P0 §0.2, which put this check inside `check_entry`. At landing: `#11-vm-js-frame-depth-limit` and
`#11-vm-microtask-self-chaining-unbounded` close, `#11-script-running-time-unbounded` is registered, `#11-vm-proper-tail-calls` gets the text of §5, and
`#11-history-state-structured-serialize-fidelity` the two notes of D-9.

## §8. Measurements

Base `2b14139a5`, rustc 1.99.1, macOS arm64, release, one run under the machine-wide lock on 2026-12-27. A child was to be stopped at 6 GB or
60 s; none was. "Prototype" is the base with D-3 and the numbers of D-2; "with the route" adds D-5. The sources are measurement
code in a scratch directory (`run.sh`, `measure.py`, `patch.py`, `js/`) and are not kept in the repository. Memory is the maximum resident size, times are wall clock with a
resolution of about 0.05 s.

- **M-1 Sizes** (`size_of`): `CallFrame` 224 B, `HandlerEntry` 32 B, `JsValue` 16 B.
- **M-2 Plain recursion**, base, `1 + f(n - 1)`: depth 0 10 MiB; 10,000 14 MiB; 2^16 44 MiB; 2^18 100 MiB; 2^20 412 MiB.
- **M-3 The same with two dropped objects per level**: 2^16 45 MiB, under 0.05 s; 2^18 0.23 s; 2^20 2.8 s. The time grows faster than the depth,
  since each collection scans every frame.
- **M-4 Speed**, prototype against base: calls 1.0036, method calls 1.0033, `forEach` 1.0024, generator steps 1.0028.
- **M-5 Large frames and arrays**, base: 16,000 frames of 1,000 locals (2^24 slots) 263 MiB, 0.2 s. Frames that own 400 handlers each: 10,000 frames
  234 MiB, 2^16 frames 1,462 MiB. `sort` with a comparator: 2^18 elements 0.31 s, 2^20 1.22 s (filling the array included).
- **M-6 `InitializeFields`**: the table of D-5, on the prototype; with the route all four cases are caught or rejected with a `RangeError`.
- **M-7 A handler that calls again**, base: depth 18 0.08 s, depth 20 0.19 s, both with 10 MiB. The number of calls doubles with each level.
- **M-8 At the limit**, prototype: an endless recursion ends in a caught `RangeError` after 0.05 s with 26 MiB; with 1,000 locals per frame after
  16,744 levels, 0.19 s, 278 MiB.

Not measured: debug builds, Linux and Windows. The limits are counts, so they do not depend on the platform.
