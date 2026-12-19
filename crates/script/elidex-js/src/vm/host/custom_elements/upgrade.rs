//! Custom element prototype-chain upgrade — VM-side glue around the
//! engine-indep state machine in [`elidex_custom_elements::upgrade`](elidex_custom_elements)
//! (HTML §4.13.5 "upgrade an element").
//!
//! HTML §4.13.7 “invoke custom element reactions” catches and reports
//! upgrade exceptions. The VM callers of `invoke_upgrade` log errors to
//! stderr (`#11-html-report-an-exception`). Both the reaction drain and
//! the synchronous `customElements.upgrade(root)` walk continue after
//! a failed candidate.

#![cfg(feature = "engine")]

use std::sync::{Arc, Mutex, PoisonError};

use elidex_custom_elements::{ConstructionStackEntry, CustomElementRegistry, UpgradeResolution};
use elidex_ecs::Entity;

use super::super::super::value::{JsValue, NativeContext, VmError};

/// RAII guard that pushes a construction-stack entry on
/// construction and pops it on `Drop` — including on panic-unwind.
///
/// The pop runs through Drop rather than as an explicit imperative
/// block so a panic anywhere inside `construct_synchronous` (user
/// constructor, GC, debug_assert) does NOT leave a stale `Element`
/// entry that would poison subsequent upgrades of the same
/// definition name. The HTMLElement constructor's upgrade branch
/// also replaces the top with an `AlreadyConstructed` marker
/// (\[C1\] §3.2.3 step 15) before this guard drops, so the popped
/// entry can be either the marker (normal path) or the original
/// `Element` (failure path before the user-ctor body reached
/// `super()`). The debug-assert below distinguishes only "popped
/// something" from "popped nothing"; an empty stack would surface
/// missing push/pop balance (a programming error in the
/// caller-callee contract).
struct ConstructionStackGuard {
    registry: Arc<Mutex<CustomElementRegistry>>,
    name: String,
}

impl ConstructionStackGuard {
    fn push(registry: Arc<Mutex<CustomElementRegistry>>, name: String, entity: Entity) -> Self {
        {
            // Poison-tolerant lock, matching the `Drop` branch below:
            // the CE registry is per-VM and single-threaded so any
            // poison flag is from our own prior unwinding scope, not a
            // cross-thread data-race signal. Refusing to push under
            // poison would defeat the guard (no entry to pop later)
            // and leave a re-entrant `catch_unwind` embedder stuck.
            // One-issue-one-way with `Drop` — D-17b R10 G10-2.
            let mut reg = registry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            reg.push_construction_stack(&name, entity);
        }
        Self { registry, name }
    }
}

impl Drop for ConstructionStackGuard {
    fn drop(&mut self) {
        // `Mutex::lock` returns `Err` if the mutex is poisoned, i.e.
        // a prior holder panicked. The CE registry is per-VM and
        // single-threaded, so the only realistic poison source is a
        // panic inside one of our own lock scopes — exactly the
        // scenario this guard exists to recover from (running the pop
        // during unwind so a subsequent upgrade of the same definition
        // does not see a stale entry). `unwrap_or_else(|e|
        // e.into_inner())` consumes the `PoisonError` and recovers the
        // underlying guard, letting the pop run regardless of poison
        // state. The recovered data is still consistent: only the CE
        // registry's interior is observed, and the registry is local
        // to this VM, so no cross-VM invariant rides on the poison
        // flag.
        let mut reg = self.registry.lock().unwrap_or_else(PoisonError::into_inner);
        let popped = reg.pop_construction_stack(&self.name);
        debug_assert!(
            matches!(
                popped,
                Some(
                    ConstructionStackEntry::AlreadyConstructed
                        | ConstructionStackEntry::Element(_)
                )
            ),
            "ConstructionStackGuard pop returned {popped:?} (expected Element or AlreadyConstructed) \
             for definition '{}'",
            self.name
        );
    }
}

/// Phase 1 resolution outcome — bridges the registry-lock scope
/// (where `prepare_upgrade` + `lookup_by_constructor` run) and the
/// post-lock scope (where `ctx`-borrowing helpers like
/// `finalize_failure_shim` can run). Local to `invoke_upgrade`.
enum Phase1Outcome {
    Skip,
    Proceed(u64, Vec<elidex_plugin::DomString>, String),
    LookupFailed,
}

/// Invoke the upgrade algorithm on `entity` per HTML §4.13.5.
///
/// Returns:
/// - `Ok(())` on a successful upgrade (state transitions to
///   `CEState::Custom`), with `attributeChangedCallback` /
///   `connectedCallback` reactions appended to the queue for the
///   element's existing observed attributes + connectedness.
/// - `Err(VmError)` on a constructor throw. The caller logs the error.
///
/// The state machine itself (resolve definition → enter Precustomized
/// → mark Custom/Failed → enqueue Connected/AttributeChanged) lives in
/// the engine-indep crate; this function only sequences the
/// engine-bound steps (constructor.prototype Object validation,
/// element-wrapper allocation, `ctx.vm.call`) between
/// [`elidex_custom_elements::prepare_upgrade`] /
/// [`enter_constructor`](elidex_custom_elements::enter_constructor) /
/// [`finalize_success`](elidex_custom_elements::finalize_success) /
/// [`finalize_failure`](elidex_custom_elements::finalize_failure).
#[allow(clippy::too_many_lines)] // 5-phase orchestration (resolve / validate / pre-publish / construct / finalize)
pub(crate) fn invoke_upgrade(ctx: &mut NativeContext<'_>, entity: Entity) -> Result<(), VmError> {
    let Some(host) = ctx.host_if_bound() else {
        return Ok(());
    };

    // Phase 1: resolve via engine-indep prepare_upgrade (early-returns
    // on Custom/Failed/no-def). The re-check is intentional
    // defense-in-depth over the define()-time
    // `collect_upgrade_candidates` filter: state can legitimately
    // change between enqueue and flush via other reaction sources.
    // Drops the registry lock before any VM
    // re-borrow. `Phase1Outcome` (above) escapes the registry-lock
    // scope BEFORE we call `finalize_failure_shim` (R12 G12-1) — the
    // shim acquires its own host borrow via `ctx`, which conflicts
    // with `host`/`registry` still being live in this block.
    let phase1 = {
        let registry = host
            .ce_registry
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match elidex_custom_elements::prepare_upgrade(host.dom_shared(), &registry, entity) {
            UpgradeResolution::Skip => Phase1Outcome::Skip,
            UpgradeResolution::Proceed {
                constructor_id,
                observed_attributes,
            } => {
                // Definition name needed for the construction-stack
                // push/peek/replace plumbing (D-17b §6 + \[C4\] step 6).
                // Resolve via reverse lookup so we don't grow
                // `UpgradeResolution` with this engine-bound detail.
                match registry.lookup_by_constructor(constructor_id) {
                    Some(def) => Phase1Outcome::Proceed(
                        constructor_id,
                        observed_attributes,
                        def.name.clone(),
                    ),
                    None => Phase1Outcome::LookupFailed,
                }
            }
        }
    };
    let (constructor_id, observed_attributes, definition_name) = match phase1 {
        Phase1Outcome::Skip => return Ok(()),
        Phase1Outcome::Proceed(cid, observed, name) => (cid, observed, name),
        Phase1Outcome::LookupFailed => {
            // `prepare_upgrade` already resolved the definition, so a
            // None here means the registry was mutated concurrently —
            // surface as VmError::internal AND mark the entity Failed
            // so a re-enqueue loop cannot form (D-17b R12 G12-1).
            // Without the Failed transition, the entity would stay in
            // CEState::Undefined and re-eligible for upgrade →
            // reaction-queue churn bounded only by
            // MAX_CE_DRAIN_ITERATIONS.
            finalize_failure_shim(ctx, entity);
            return Err(VmError::internal(
                "invoke_upgrade: lookup_by_constructor returned None after \
                 prepare_upgrade succeeded — registry invariant violated",
            ));
        }
    };
    let Some(constructor) = host.ce_constructors.get(&constructor_id).copied() else {
        // Invariant violation: registry's `prepare_upgrade` resolved
        // the definition by `constructor_id`, but the host-side
        // `ce_constructors` map (which stores the per-VM JS ObjectId
        // for that id) has no entry. The two maps must move in
        // lockstep (define.rs:121 populate, `Vm::teardown_document`
        // document-lifetime clear). A
        // missing host entry means a teardown / GC race or a missed
        // rollback — mark the entity Failed so it does NOT re-enqueue
        // indefinitely (D-17b R16 G16-1, mirrors R12 G12-1 for the
        // analogous Phase 1 lookup failure).
        finalize_failure_shim(ctx, entity);
        return Err(VmError::internal(
            "invoke_upgrade: host.ce_constructors missing entry for constructor_id \
             resolved by prepare_upgrade — registry/host invariant violated",
        ));
    };

    // Phase 2: the VM checks `constructor.prototype` before construction
    // for the early wrapper update in Phase 3 (D-17b §6). HTML §4.13.5
    // has no such preliminary check. The HTML element constructor reads
    // `NewTarget.prototype` during construction (HTML §3.2.3 step 10).
    let proto_key = super::super::super::value::PropertyKey::String(ctx.vm.well_known.prototype);
    let proto_id = match ctx.vm.get_property_value(constructor, proto_key) {
        Ok(JsValue::Object(id)) => id,
        Ok(_) => {
            finalize_failure_shim(ctx, entity);
            return Err(VmError::type_error(
                "Custom element upgrade failed: constructor.prototype must be an object.",
            ));
        }
        Err(err) => {
            finalize_failure_shim(ctx, entity);
            return Err(err);
        }
    };

    // Phase 3: resolve / pre-publish the element wrapper.
    //
    // (\[C1\] §3.2.3 step 14 + D-17b §6 pre-publication invariant) —
    // splice the wrapper's `[[Prototype]]` to `constructor.prototype`
    // BEFORE pushing the construction stack so any synchronous
    // observer between this point and the HTMLElement ctor's
    // matching write inside the user-ctor body (cached-wrapper
    // lookup, document.querySelector, construction-stack peek) sees
    // the prototype selected by the Phase 2 read. The constructor can
    // observe a different value when it reads the property again.
    let wrapper_id = ctx.vm.create_element_wrapper(entity);
    super::html_element::set_wrapper_prototype(ctx.vm, wrapper_id, proto_id);

    // Phase 4: the VM enters Precustomized before pushing. HTML §4.13.5
    // pushes at step 6 and sets the state at step 11.2.
    {
        let dom = ctx.host().dom();
        elidex_custom_elements::enter_constructor(dom, entity);
    }
    // Push the construction-stack entry (\[C2\] field + \[C4\] §4.13.5
    // step 6) inside an RAII guard so the matching pop fires on
    // Drop regardless of how this scope exits — `Ok(())`, early
    // `Err`, or a downstream panic. Without the guard, a panic
    // unwinding past the explicit pop block (e.g. a debug_assert
    // tripping inside `construct_synchronous` or the GC trace)
    // would leave a stale `Element` entry that poisons subsequent
    // upgrades of the same definition name.
    let _stack_guard = {
        let host = ctx.host();
        ConstructionStackGuard::push(
            std::sync::Arc::clone(&host.ce_registry),
            definition_name.clone(),
            entity,
        )
    };
    // Construct-mode invocation (\[C11\] [[Construct]]) — drives
    // construct_synchronous so the HTMLElement ctor's upgrade branch
    // sees `new_target = constructor` (the originally-invoked CE
    // class) baked into the frame's `CallMode::Construct` +
    // `is_construct() == true` on the `NativeContext`. Routed via
    // the Stage 3 helper (single SoT for JS-side + native-side
    // construct dispatch), whose admission applies IsConstructor with
    // the `New` entry: "upgrade an element" (HTML §4.13.5) step 11.3
    // "constructing C" is WebIDL "construct a callback function"
    // (§3.12), whose step 3 is IsConstructor(F).
    let result = ctx.vm.construct_synchronous(
        JsValue::Object(constructor),
        super::super::super::construct_admission::ConstructEntry::New,
        JsValue::Object(wrapper_id),
        &[],
        super::super::super::value::CallMode::Construct {
            new_target: constructor,
        },
        Some(wrapper_id),
    );
    // The guard stays in scope through result handling. Its Drop pops
    // the entry on scope exit, including early returns. HTML §4.13.5
    // step 11 specifies an unconditional pop before exception cleanup.
    match result {
        Ok(value) => {
            // HTML §4.13.5 step 11.4 throws TypeError if the construction
            // result fails SameValue with the element. Step 11 exception
            // cleanup leaves the state precustomized (step 11.2). The VM
            // marks it Failed (`#11-ce-upgrade-returned-object-typeerror`)
            // and returns NotSupportedError (R-JS). Compare the result after
            // `construct_synchronous` applies constructor return substitution.
            if matches!(value, JsValue::Object(id) if id != wrapper_id) {
                finalize_failure_shim(ctx, entity);
                let not_supported = ctx.vm.well_known.dom_exc_not_supported_error;
                return Err(VmError::dom_exception(
                    not_supported,
                    "Failed to upgrade custom element: constructor returned a \
                     different object than the element being upgraded.",
                ));
            }
            let host = ctx.host();
            // Clone the queue Arc BEFORE the `&mut EcsDom` re-borrow —
            // the Arc is a disjoint owned field of HostData, so the
            // MutexGuard projected from the clone shares no aliasing
            // with the `dom()` re-borrow.
            let queue_arc = std::sync::Arc::clone(&host.ce_reaction_queue);
            let dom = host.dom();
            let mut queue = queue_arc.lock().unwrap_or_else(PoisonError::into_inner);
            elidex_custom_elements::finalize_success(dom, &mut queue, entity, &observed_attributes);
        }
        Err(err) => {
            finalize_failure_shim(ctx, entity);
            return Err(err);
        }
    }

    Ok(())
}

/// Thin shim that locks the per-VM reaction queue + calls into the
/// engine-indep [`elidex_custom_elements::finalize_failure`] helper
/// (mark Failed + scrub pending reactions).
fn finalize_failure_shim(ctx: &mut NativeContext<'_>, entity: Entity) {
    let host = ctx.host();
    let queue_arc = std::sync::Arc::clone(&host.ce_reaction_queue);
    let dom = host.dom();
    let mut queue = queue_arc.lock().unwrap_or_else(PoisonError::into_inner);
    elidex_custom_elements::finalize_failure(dom, &mut queue, entity);
}

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, AssertUnwindSafe};

    use elidex_custom_elements::CustomElementDefinition;
    use elidex_ecs::EcsDom;

    use super::*;

    #[test]
    fn construction_stack_guard_pops_under_poisoned_mutex() {
        // Regression for `ConstructionStackGuard::drop` previously
        // early-returning on `Mutex::lock()` poison — the exact
        // panic-inside-our-own-lock-scope case the guard exists to
        // recover from would skip the pop, leaving a stale entry that
        // would corrupt a subsequent upgrade of the same definition.
        let registry = Arc::new(Mutex::new(CustomElementRegistry::new()));
        let def = CustomElementDefinition::new("test-el".to_string(), 1, Vec::new(), None);
        registry.lock().unwrap().define(def).unwrap();

        let mut dom = EcsDom::new();
        let entity =
            dom.create_element_ownerless_fixture("test-el", elidex_ecs::Attributes::default());

        // Push BEFORE poisoning — this test pre-dates the R10 G10-2
        // push-side poison tolerance; for the post-poison push case
        // see `construction_stack_guard_push_under_poisoned_mutex`
        // below.
        let guard =
            ConstructionStackGuard::push(Arc::clone(&registry), "test-el".to_string(), entity);

        // Poison via panic-while-holding-lock under `catch_unwind`.
        // `MutexGuard::drop` during the unwind flips the poison flag,
        // mirroring the production-relevant case where a `debug_assert!`
        // panic inside a guarded scope poisons the per-VM registry.
        let r_clone = Arc::clone(&registry);
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _g = r_clone.lock().unwrap();
            panic!("intentional poison for ConstructionStackGuard regression test");
        }));
        assert!(
            registry.is_poisoned(),
            "registry mutex should be poisoned after panic-while-holding"
        );

        // Drop the guard. The Drop impl MUST run pop despite poison.
        drop(guard);

        let reg = registry.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(
            reg.peek_construction_stack("test-el").is_none(),
            "ConstructionStackGuard::drop must pop even when mutex is poisoned"
        );
    }

    #[test]
    fn construction_stack_guard_push_under_poisoned_mutex() {
        // R10 G10-2 regression: `push` previously used `.expect()` on
        // the lock and panicked on poison, while `Drop` had recovery
        // via `unwrap_or_else(PoisonError::into_inner)`. Asymmetric —
        // an embedder's `catch_unwind` recovering from a CE-ctor
        // panic would leave the mutex poisoned, then the next
        // upgrade attempt's `push` would re-panic instead of running.
        // After G10-2 both ends recover; this test exercises the push
        // side specifically.
        let registry = Arc::new(Mutex::new(CustomElementRegistry::new()));
        let def = CustomElementDefinition::new("test-el".to_string(), 1, Vec::new(), None);
        registry.lock().unwrap().define(def).unwrap();

        // Poison FIRST (no prior guard outstanding).
        let r_clone = Arc::clone(&registry);
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _g = r_clone.lock().unwrap();
            panic!("intentional poison before push");
        }));
        assert!(registry.is_poisoned(), "registry mutex should be poisoned");

        let mut dom = EcsDom::new();
        let entity =
            dom.create_element_ownerless_fixture("test-el", elidex_ecs::Attributes::default());

        // `push` MUST recover from poison (no panic) and successfully
        // record the entry. Drop then pops it.
        let guard =
            ConstructionStackGuard::push(Arc::clone(&registry), "test-el".to_string(), entity);
        {
            let reg = registry.lock().unwrap_or_else(PoisonError::into_inner);
            assert_eq!(
                reg.peek_construction_stack("test-el"),
                Some(&ConstructionStackEntry::Element(entity)),
                "push must record the entry even under poisoned mutex"
            );
        }
        drop(guard);
        let reg = registry.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(
            reg.peek_construction_stack("test-el").is_none(),
            "guard drop must pop the post-poison push"
        );
    }
}
