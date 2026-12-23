# 9da child 2 · Promise capabilities, subclassing and species

## §1. Baseline

#1175 at 5f463db76, all features, fresh Vm per script and a second evaluation after the checkpoint. 2783-capability.rs and 2783-capability.log reproduce 12 failures in 15 cases. Inherited resolve and reject lose the subclass. The species getter is absent, a throwing species is skipped and a custom target never receives the handler result. Both catch overrides fail. Plain object receiver on an identity miss, double executor call and invalid callback pair fail to throw. Both static custom callbacks are skipped. Preserve the three controls (direct new P, null species and object receiver identity hit). Move these to VM tests before implementation. Sources in 9da-webref.log and 2783-webref.log. Paths relative to crates/script/elidex-js/src/vm.

## §2. One capability contract across three axes

- A · Construct. Share the new-expression allocation decision in ops.rs with the synchronous entry in dispatch_class.rs. Use admit_construct and construct_synchronous for actual C, including bound target and derived classes. Avoid a second prototype Get and preserve the effective newTarget through explicit and default super. For native Promise check construct mode and callable executor before observable prototype lookup, fall back to intrinsic Promise.prototype for a nonobject prototype. Test Promise called without new, invalid executor, explicit super, bound C, throwing construct and a constructor returning an unrelated object.
- B · Capture. NewPromiseCapability checks IsConstructor. Pass a nonconstructible built-in executor (length 2, empty name) to Construct. Use a traced callable in object_kind.rs and interpreter_call.rs with two initially undefined JS values. Throw on entry if either is already nonundefined. A call with two undefined values permits a retry. Validate both callables only after construction. Escapes must survive either success or throw. Include callability, construct admission, structured clone exclusion and GC tracing. Specialize the intrinsic constructor only when equivalent, retaining the current compact intrinsic target.
- C · Observe. Static resolve checks object receiver first. On a branded input Get constructor once and compare with the receiver before testing constructibility. Only misses construct. Static reject always constructs. Call the selected callback synchronously with undefined receiver, propagate throws and return the constructed object. Keep await and async-from-sync on the intrinsic. Install the configurable, nonenumerable getter get [Symbol.species] returning this with no setter in globals_async.rs. Reuse the common SpeciesConstructor steps from host/typed_array_static.rs where possible, keeping typed-array checks local.
- A × C · Public then checks brand before Get constructor. Undefined constructor defaults, other primitives throw. Get species with ctor as receiver. Nullish defaults, other nonconstructors throw. Build the capability before then_impl_internal touches handled state or reaction lists. Test getter order, reentrant settlement, thrown setup leaving the source unhandled, global replacement and species override. Generic catch invokes the current then once with original receiver, undefined and the unfiltered argument. Return its result or propagate its error.
- B × C · Extend ReactionTarget in coroutine_types.rs for arbitrary result plus callbacks. In run_reaction, normal completion (including absent fulfillment handler) calls resolve, abrupt completion (including absent rejection handler) calls reject. A throwing callback exits the job abruptly without calling its sibling. Keep internal owners separate. Trace pending, FIFO and active targets via gc/mod.rs, gc/trace.rs and gc/roots.rs. Force collection inside construction, between calls, after escape, after enqueue and in handler and callback. Test pending and settled sources, strict this, missing handlers, handler throw and a callback that throws.
- A × B × C · In natives_promise_combinator.rs, subscribe must respect public then even when the function is intrinsic. Share capability setup for this branch including a second observable constructor Get after PromiseResolve. Only elide work proved unobservable for the intrinsic case. Test all four with counting getters, throwing species, a custom capability observing the discarded result and forced collection. Preserve per-item order and the remaining-count guard. Internal await and stream subscriptions never consult species.

### Review decisions

1. First commit independently fixes ECMA-262 §10.2.2 steps 12–17. One frame exit handles direct and synchronous JS constructors before teardown. Objects win, a base falls back to its receiver, derived primitives except undefined throw TypeError. For undefined read the live binding after super or throw ReferenceError if missing, including returns through finally.
2. Root the input promise and both generated steps unconditionally through registration, temporary species through construction, executor through validation, and returned object through callback execution. Force collection even with automatic GC disabled.
3. Route PromiseResolve and subscribe errors through close_on_throw for all four methods. Preserve the original throw on close failure. Test return counts, species throws, throwing constructor, next failure and exhaustion.
4. Internal owners retain resource-limit rejection and post-settlement reporting. Only public capabilities use the new target. Preserve the sink tests for all and race.
5. After observable Gets only C === %Promise% permits intrinsic construction. Skipping Gets requires a direct ordinary promise without shadowing, live intrinsic constructor and then, and the original species getter. Recheck after then lookup. Test a getter that replaces species and returns the original then.
6. Include executor completion through constructor step 12.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §10.2.2 | 12–17 | constructor return | construct_synchronous | ✓ | yes |
| ECMA-262 §27.5.4.1 | 8 | close abrupt item work | close_on_throw | ✓ | yes |
| ECMA-262 §27.5.4.2 | 8 | close abrupt item work | close_on_throw | ✓ | yes |
| ECMA-262 §27.5.4.3 | 8 | close abrupt item work | close_on_throw | ✓ | yes |
| ECMA-262 §27.5.4.5 | 8 | close abrupt item work | close_on_throw | ✓ | yes |
| ECMA-262 §27.5.3.1 | 1–12 | newTarget, executor, prototype, preserve first settlement on throw | native_promise_constructor | ✓ | yes |
| ECMA-262 §27.5.1.5 | 1–9 | construct, capture, validate | construct_synchronous | ✓ | yes |
| ECMA-262 §27.5.4.7 | 1–3 | receiver check | native_promise_resolve | ✓ | yes |
| ECMA-262 §27.5.4.7.1 | 1–4 | identity or capability | native_promise_resolve | ✓ | yes |
| ECMA-262 §27.5.4.6 | 1–4 | construct and call | native_promise_reject | ✓ | yes |
| ECMA-262 §27.5.4.10 | 1 | return receiver | globals_async.rs | ✓ | yes |
| ECMA-262 §7.3.22 | 1–7 | inherited getter, fallback or throw | native_promise_prototype_then | ✓ | yes |
| ECMA-262 §27.5.5.4 | 1–5 | brand and species | native_promise_prototype_then | ✓ | yes |
| ECMA-262 §27.5.5.4.1 | registration | setup before subscription | then_impl_internal | ✓ | yes |
| ECMA-262 §27.5.2.1 | 1 | handler and callback completion | run_reaction | ✓ | yes |
| ECMA-262 §27.5.5.1 | 1–2 | observable Invoke | native_promise_prototype_catch | ✓ | yes |

## §4. Gates and boundary

Repeat the #1175 release harnesses against 5f463db76, 15 alternating pairs and A/A, checked native await 100k and Promise.all 10k × 10, median elapsed ratio ≤1.05, borderline retired instructions ≤1.02. Run elidex-js tests, Clippy both configurations, docs, fmt, trip wires and ratchet. Keep 9da open for finally cleanup, checkpoint reporting, try and withResolvers. Only the generic combinator receiver remains in 9db. No changes to host checkpoint policy.
