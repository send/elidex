# S2: custom element reactions run before the method returns

- Draft 4, 2026-12-23. Owner: L3. VM P4 reviewed the engine side of draft 1; its points are worked in. Draft 3 adds the second place of the exit (§2 item 4b), and draft 4 the third (item 4c), both found when the code was read again. Part of `2026-12-script-element-umbrella.md` (§5, §6 row S2).
- Closes `#11-ce-reactions-method-scope-drain`, `#11-ce-element-queue-grouping` and `#11-ce-lifecycle-callbacks-read-once-at-define` (§2 item 7, added after the code gate).
- Its prerequisites have landed: S1 (#1091) and the stack guard's PR-1a (#1079), which covers recursion through natives. It should land before VM P4's microtask PR 2 and before R-JS-3, which rewrites `invoke_upgrade`.
- Base for code cites: `34937f76f`; §2 item 4b was read at `742501bef`, item 4c and the callers of R5 at `2b436600b`. Everything here was read, not run.

## §1. The defect

`el.setAttribute("x", 1)` on a custom element should run `attributeChangedCallback` before it returns. In elidex it runs when the whole script has ended: `flush_ce_reactions` is called at the end of `eval`,
after a timer, and when the engine settles a turn. `define()` is the one exception. Because `eval` runs the microtasks first, a `MutationObserver` even hears of the change before the element does.
And an element that is adopted before its upgrade ran loses its `adoptedCallback` altogether.

The reactions of all elements also sit in one flat list. HTML gives each element its own queue, and runs one element's queue to the end before the next element's.

## §2. The design

**Two things, as in HTML: each element's reactions, and a stack of queues of elements.**

1. **An element's reactions live on the element**: a field `reactions: VecDeque<CustomElementReaction>` of `CustomElementState`. Only elements that have this component ever get a reaction. A component of its own would move the
   element to another archetype at every enqueue and back. `scrub_entity_reactions` goes away: a failed upgrade clears the field.
2. **The stack is one `Vec<Entity>`**, beside its length as an atomic number (`ElementQueues`, in `elidex-custom-elements`). A native notes the length when it is entered. What lies above that mark at its exit is its queue.
   Nothing is pushed or popped for a native that queues nothing. What lies below every mark is HTML's backup queue. The type has three functions: add an element, read the length, take what lies above a mark.
   It replaces `ce_reaction_queue` in `HostData`. It is no entity's fact, so it is not a component.
3. **One function runs reactions**: `invoke_reactions_above(mark)`. It takes the elements above the mark, and for each one removes and runs reactions from the front until its queue is empty. It repeats while the stack is above the mark.
   It runs no microtasks.
4. **The exit** is in the native arm of `call_dispatch_rooted`, after `gc_enabled` and `active_bound_key` are restored. It compares the length with the mark and returns if they are equal. Otherwise it roots the value or the thrown
   value in a stack scope, calls 3, and returns the result unchanged. An error from a callback is reported as today and never replaces the result.
   **4b. Three writes don't go through a native.** `el.dataset.x = v`, `delete el.dataset.x` and `select.options[i] = o` are operations of the bytecode on an object with a named or indexed setter. They reach the DOM through
   `dataset::try_set`, `dataset::try_delete` and `legacy_own::set_option`. HTML gives these setters and the deleter `[CEReactions]` too. So the exit is one function, `leave_element_queue(mark, kept)`, and these three
   functions call it like the native arm does. It sits in them and not in the bytecode operations, because `Object.defineProperty(el.dataset, …)` reaches the same setter from a native. The other objects with named or indexed
   writes don't touch the DOM (`Storage`), or have no setter. A host object that gets such a setter later has to call the exit; the comment at the function says so.
   **4c. An exported WebAssembly function** has its own arm in `call_dispatch_rooted`, not the native one. Its module can write to the DOM through elidex's own imports (`set_attribute`, `append_child` and others in
   `elidex-wasm-runtime`, `host/funcs.rs`), which call the DOM handlers without a native. So this arm calls the same exit. The session and the DOM are lent to the module while it runs, so no page code can run between two imports:
   the reactions of all of them run when the exported function returns. A module's start function runs inside a native or a task, which have their exit or checkpoint.
5. **The checkpoint stays for the backup queue**: `flush_ce_reactions` becomes 3 with mark 0, then `drain_microtasks` if a reaction ran. Its callers don't change. `define()` loses its own call; it gets the exit like every other native.
6. **`customElements.upgrade(root)` queues like everybody else.** Today it runs each constructor inside the method, and the callbacks that follow wait for the checkpoint. In HTML it queues an upgrade reaction for each candidate, and they run at the exit.

7. **`define()` reads the lifecycle callbacks once and keeps them** (HTML §4.13.4 `define` steps 14.1–14.5). HTML queues nothing for a callback that the definition doesn't have (§4.13.7 *enqueue a custom element callback reaction*, step 4).
   With a queue per element this shows: an empty reaction would give its element a place before others (E6b). So the queueing has to know which callbacks exist, and that is settled at `define()`. The definition in `elidex-custom-elements`
   holds which callbacks are not null, and `enqueue_reaction` asks it. The functions are `ObjectId`s, so they stay in `HostData`, in one entry with the constructor (`CeConstructor`), and the collector keeps them.
   A value that is neither `undefined` nor callable makes `define()` throw a TypeError. `observedAttributes` is read only if there is an `attributeChangedCallback`.
   These reads can run page code, so *element definition is running* comes with them: a `define()` inside a getter throws a NotSupportedError.

### Invariants, and where they cross

- **R1** A reaction that a native, a write of item 4b, or an exported WebAssembly function queued has run when that call or write is over, whether it returns or throws.
- **R2** An inner native never runs a queue that only the outer one holds elements in.
- **R3** An element with a pending reaction is on the stack, or in the share that an exit has taken and is running.
- **R4** No microtask runs at an exit.
- **R5** No object is lost because of a collection at an exit.

| Pair | Where they meet |
|---|---|
| R5 × Rust callers | Page code can now run, with the collector on, in a call whose callee is known to be a native. A Rust caller may have relied on "nothing is collected here". The callers are listed below the table, because a missed root shows no error |
| R1 × R2 | Both the outer and the inner native queue on the same element. It is on the stack twice. The inner exit runs all its reactions, oldest first; the outer one finds an empty queue. This is HTML's result |
| R1 × R5 | A native may return, or throw, a new object that nobody else holds. Both kinds are rooted before the first callback |
| R5 × nesting | An inner native can run with the collector off, for the sake of the outer one's unrooted values. The exit restores the state it found and turns nothing on |
| R1 × upgrade | `finalize_success` queues on the element whose upgrade is running. The loop over that element's queue sees it. The second entry on the stack finds nothing |
| R3 × failed upgrade | The field is cleared and the element stays on the stack. An empty queue is no error |
| R3 × unbind | `unbind` empties the stack, and with it the queue of every element on it. By R3 no other element has one |
| R3 × despawn | The reactions go with the element. The run skips an entity that no longer exists |
| R3 × cloning | A clone gets no reactions. `elidex-dom-api`'s clone builds a fresh `CustomElementState`, so the new field starts empty; a test pins it |
| R4 × the checkpoint | Today's flush runs microtasks after every wave. Only the checkpoint keeps that |

**R5, the Rust callers** (read at S1's head, again at `2b436600b`; read once more if the call paths change before the code). A callback under a native runs with the collector off if it was off when the native was entered, and `gc_enabled` is set back on nowhere else. So only a caller that itself runs with the collector on can lose something. Those are the bytecode operations and the engine's own turns (listeners, timers, reactions, tasks). Nearly all of them call a function the page chose. It may be a script function, which can collect today, so they must root already. These know that the callee is a native, or may be handed one that queues:

| Caller | What it holds across the call | Safe because |
|---|---|---|
| `ic_call`, `ic_call_method` | the callee, read again by `populate_call_ic` | `call_dispatch` keeps it on the stack until the exit is over; nothing allocates after that |
| `do_new`, native path | the new instance | it is `this`, on the stack as above; the result is pushed at once |
| `construct_synchronous`, native path | the instance | during the call it is `this`, on the stack as above. Around the call: from `super()`, the frame's this-environment holds it (`FrameThisEnv::for_construct`, or the environment cell for an arrow), and the collector follows both; for `new` from Rust, the function's own stack scope holds the one it allocated |
| `host/custom_elements/upgrade.rs`, over `construct_synchronous` | the wrapper of the element | during the call it is `this`; afterwards only its id is compared, and nothing is allocated before that. Before the call, creating the wrapper can collect, so the prototype that a getter returned is rooted there (E13c) |
| `natives_promise_capability`, over `construct_synchronous` | the constructor and the executor | both are in its stack scope; it pushes the result at once |

The writes of item 4b are entered with the collector on, from `SetElem`, `SetProp`, `DeleteProp` and `DeleteElem`. These have taken the object and the value off the stack, and push the value again afterwards. So these three
exits keep the object and the value, besides what was thrown. The conversion of the value to a string runs page code before the exit and has the same gap today; that belongs to `#11-vm-operand-rooting-by-construction`.

For a native, the exit must therefore run inside the stack scope of `call_dispatch`, and the result must stay rooted until the last callback has returned.

### What changes with the recursion

Today a callback that causes the next callback makes a new wave, and after 16 waves the rest waits. With the exit the second callback runs inside the first one, as in HTML. Endless mutual recursion must end in the engine's call depth check, like any other
recursion through a native. That check is on main (#1079). Every callback goes through `with_call_mode`, where the check sits, and a callback that is
refused is reported like one that threw. Its reaction is already off the queue, so nothing runs it later. The cap of 16 goes away. At mark 0 a wave can only come from a reaction that ran, and the callback's own natives have already emptied theirs.

### Operations without `[CEReactions]`

HTML gives a queue only to operations with `[CEReactions]`. In elidex every native gets the exit. That makes a difference only for a native that queues a reaction itself and does not have the attribute. `requestSubmit` and `focus` queue nothing, and `parseFromString` parses with the dispatcher taken out.
When `attachShadow` reuses a declarative root, it moves the disconnection reactions to the backup element queue before the native exits (HTML §4.13.7). Methods such as `forEach` or `call` only run other natives, which have their own exit.
Whoever adds such an operation has to add the distinction, and the comment at the exit says so.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.13.7 Custom element reactions | `[CEReactions]` 1–6 | value; exception | the native arm of `call_dispatch_rooted` | ✓ | yes |
| WHATWG HTML §3.2.6.6 Embedding custom non-visible data with the data-* attributes | `DOMStringMap` | setter; deleter | `dataset::try_set`, `dataset::try_delete` | ✓ | yes |
| WHATWG HTML §2.6.4.3 The HTMLOptionsCollection interface | `HTMLOptionsCollection` | indexed setter | `legacy_own::set_option` | ✓ | yes |
| WHATWG HTML §4.13.7 Custom element reactions | `[CEReactions]` 1–6 | value; exception | the WebAssembly arm of `call_dispatch_rooted`, once for the whole call (item 4c) | elidex's own imports; no HTML text covers them | yes |
| WHATWG HTML §4.13.7 Custom element reactions | enqueue an element on the appropriate element queue 2, 3 | stack empty; not empty | `ElementQueues` | 2.4 (a microtask) is today's checkpoint | yes |
| WHATWG HTML §4.13.7 Custom element reactions | invoke custom element reactions 1.1–1.3 | upgrade; callback | `invoke_reactions_above` | ✓ | yes |
| WHATWG HTML §4.13.5 Upgrades | upgrade an element, step 11's clean-up | exception empties the element's queue | `finalize_failure` | the rest is unchanged | yes |
| WHATWG HTML §4.13.4 The CustomElementRegistry interface | `upgrade(root)` | each candidate is queued | `lookup.rs` | ✓ | yes |
| WHATWG HTML §4.13.7 Custom element reactions | enqueue a custom element callback reaction 4, 5.2 | callback null; attribute not observed | `enqueue_reaction`; `classify_attribute_change` | step 3 is `connectedMoveCallback` (§8) | yes |
| WHATWG HTML §4.13.4 The CustomElementRegistry interface | `define` 8, 9, 14.1–14.5 | already running; undefined; callable; neither; an exception clears the flag | `define.rs` | 14.6–14.13 (`disabledFeatures`, `formAssociated`) are not here; `formAssociated` is `#11-element-internals` | yes |
| WHATWG HTML §4.13.4 The CustomElementRegistry interface | `define` 18 | candidates are upgraded at the exit | `define.rs` | ✓ | yes |

**Breadth**: K=1, M=11. Single PR.

## §4. Cost

Every native call pays for two reads of one atomic number and one comparison. No lock, no allocation, no component lookup. Two checks:

- A test counts locks and takes for a native that changes nothing, inside an outer native that has something queued: zero.
- A loop of ten million calls of a cheap native, before and after, in release mode. The PR reports both numbers.

## §5. Cells

| Cell | Input | Expected | Today |
|---|---|---|---|
| E1 | `x.setAttribute("a", 1)`, then a read in the next statement | `attributeChangedCallback` has run | red |
| E2 | the same for `append`, `remove`, `replaceChildren`, `innerHTML`, `adoptNode`, `cloneNode` of a defined element, `classList.add`, `style.setProperty` | each has run at the next statement | red |
| E2b | `x.dataset.a = 1`, `x.dataset["a"] = 1`, `delete x.dataset.a`, `Object.defineProperty(x.dataset, "a", …)`, and `select.options[0] = o` with an `option` that contains a custom element (`define` rejects `extends`) | each has run at the next statement | red |
| E2c | an exported WebAssembly function that calls the import `set_attribute` on `x`; one that then traps | the callback has run at the next statement; the caller of the second gets the trap's error | red |
| E3 | E1 with a `MutationObserver` on `x` | the callback, then the observer | red |
| E4 | `Promise.resolve().then(log)`, then `setAttribute`, then a log | callback, log, promise | red |
| E5 | E4 with `define()` of a name that the page already uses | constructor, log, promise | red |
| E5b | `customElements.upgrade(root)` with two elements in the root, both with an observed attribute | constructor and callback of the first, then of the second, all before it returns | red |
| E6 | `insertNode` moves connected `x` and `y` | x.disconnected, x.connected, y.disconnected, y.connected | red |
| E6b | `insertNode` moves `x`, which has only a `connectedCallback`, and `y`, which has only a `disconnectedCallback` | y.disconnected, x.connected | guard: the flat list has this order; red with an empty reaction in `x`'s queue |
| E6c | a change of an attribute that is not observed; a removal of, and an attribute change on, an element that has only an `adoptedCallback`; then its adoption | nothing is queued by the first three; the adoption runs | red |
| E7 | the existing `t7_variant_replace_child_adopts_before_removing_old_child` | HTML's order; the test changes | red |
| E8 | `x`'s callback sets an attribute of `y` while `y` has a reaction pending in the outer native | `y`'s older reaction, then the new one, then the rest of `x`'s callback | red |
| E9 | a method that queues a reaction and then throws; the callback throws as well | both run; the caller gets the method's own error object | red |
| E10 | E1 inside `forEach` and inside `f.call()` | the callback runs at the inner exit | red |
| E11 | `innerHTML` creates an element of a defined name, then it is adopted by another document in the same script | constructed, then `adoptedCallback` with both documents | red: it is lost |
| E12 | a constructor that throws, with an attribute reaction pending (both queued from Rust: a script can no longer leave them pending) | no callback runs later | guard |
| E13 | a method returns, or throws, a new object, with a collection forced at every allocation from the method's entry to its caller | the object arrives whole | guard |
| E13b | `v = (x.dataset.a = {toString() {…}})`, where only the expression holds the object, with a collection forced at every allocation of the callback | `v` is the object | guard |
| E13c | a bound constructor whose `prototype` getter returns a new object, an element from the parser, `define`, with a collection forced at every allocation | before `super()` the element's prototype is that object | red without the root in `upgrade.rs` |
| E13d | a callback deleted from the prototype after `define`, with a collection forced at every allocation before it runs | it runs | red |
| E13e | `define()` of a constructor whose getters, for the callbacks and for `prototype`, return new objects, and ask for a collection each | none runs before `define()` is over, and all four callbacks run later | guard |
| E14 | E13, where an outer native runs with the collector off | the collector stays off | guard |
| E15 | `connectedCallback` that appends another element of the same class, endlessly | a `RangeError` in the callback, no abort, nothing left on the stack, and the page goes on (that it is reported goes to stderr and is not checked) | red: it is cut off after 16 waves |
| E15b | a native that itself fails because the call depth is reached, with a reaction queued | the caller gets the native's error; the refused callback is only reported | red |
| E16 | Rust sets `open` on an observed element outside any native, as the shell does | the callback runs at the next checkpoint | guard |
| E17 | a script batch ends with a reaction pending; unbind, bind | no callback, and the element has no old reaction | guard |

Mutants: no exit on the error path → E9. A flat list → E6, E7, E8. The drain left in 3 → E4. `define()` keeps its flush with the drain → E5. No rooting → E13, E13b; none of the prototype → E13c. No exit in one of the three writes of item 4b → E2b, one part each. No exit in the WebAssembly arm → E2c. Collector switched on → E14. Unbind clears only the stack → E17.

## §6. Existing tests

Two tests of `define()` change with item 7. A callback that is a number now makes `define()` throw, and a class needs an `attributeChangedCallback` before its `observedAttributes` are read.

Tests that read a log in a second `eval` don't notice the change. Those that read it in the same script, or that expect `[]` before the script ends, change to HTML's order; the PR lists each with its old and new value. Files with custom element tests:
`tests_custom_elements*`, `tests_insertion_adoption.rs`, `tests_clone_created.rs`, `tests_create_element_options.rs`, `tests_mutation_observer/attr_node.rs`, `tests_dom_parser.rs`, `tests_template_owner_document.rs`, `tests_engine_s1a.rs`.

## §7. VM P4's answers

1. The native arm of `call_dispatch_rooted` stays the one place for calls to natives (items 4b and 4c were found later). GDI-1a/1b don't touch it, and R-JS-3 still goes through it. All callers run inside `with_call_mode`, so the stack never looks empty at the exit (R4).
2. The stack limit is on main: the guard's PR-1a, #1079.
3. One function that S3 extends is the right cut. The checkpoint program does not use this exit. Its PR 2 changes `flush_ce_reactions` to one clean-up per batch, which fits §2 item 5, and leaves `define()` to S2 if S2 lands first (E5).
4. S1 and the guard have landed, so S2 can go.
5. The WebAssembly arm calls the exit in the native arm's order: `gc_enabled` back first, then the exit with the result rooted, inside the stack scope of `call_dispatch`. No objection to items 4b and 4c (2026-12-23).

## §8. Not here

- Microtasks that a nested listener dispatch runs too early: the checkpoint program.
- The order of enqueues in an upgrade: `#11-ce-upgrade-reaction-enqueue-order`. Reporting exceptions at the global: `#11-html-report-an-exception`.
- `connectedMoveCallback`: `moveBefore` doesn't exist.
