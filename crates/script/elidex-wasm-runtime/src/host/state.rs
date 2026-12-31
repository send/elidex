//! Host state stored in the wasmtime `Store`.
//!
//! Uses the same bind/unbind raw pointer pattern as `HostData` in elidex-js.
//! Pointers are valid only during `WasmInstance::call_export()`.

use std::sync::Arc;

use crate::ScriptHostBinding;
use elidex_dom_api::registry::{CssomHandlerRegistry, DomHandlerRegistry};
use elidex_ecs::{EcsDom, Entity};
use elidex_script_session::SessionCore;
use wasmtime::{Engine, ResourceLimiter, Store};

/// User data stored in `wasmtime::Store<HostState>`.
///
/// Raw pointers to `SessionCore` and `EcsDom` are set via `bind()` before
/// a Wasm export call and cleared via `unbind()` after.
pub struct HostState {
    session_ptr: *mut SessionCore,
    dom_ptr: *mut EcsDom,
    effects: Option<std::ptr::NonNull<dyn elidex_script_session::DomOperationEffects>>,
    document_entity: Option<Entity>,
    pub(crate) dom_registry: Arc<DomHandlerRegistry>,
    #[allow(dead_code)] // Will be used for CSSOM host functions in a future milestone.
    pub(crate) cssom_registry: Arc<CssomHandlerRegistry>,
    growth: GrowthCounter,
}

/// The bytes by which the linear memories and tables of a store have grown since
/// they were last taken. It permits every growth. A growth that fails after it is
/// permitted stays counted (VM-defined).
///
/// wasmtime tells it of each creation (`current` = 0) and growth, also of a memory
/// that no export names and of one that grows from within wasm. Only shared
/// memories do not come here.
#[derive(Default)]
struct GrowthCounter {
    bytes: usize,
}

impl GrowthCounter {
    fn add(&mut self, bytes: usize) {
        self.bytes = self.bytes.saturating_add(bytes);
    }
}

impl ResourceLimiter for GrowthCounter {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.add(desired.saturating_sub(current));
        Ok(true)
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let entries = desired.saturating_sub(current);
        self.add(entries.saturating_mul(size_of::<*const ()>()));
        Ok(true)
    }
}

// Raw pointers (`*mut T`) are `!Send` and `!Sync` in Rust by default, so
// `HostState` inherits `!Send + !Sync` from its `session_ptr` / `dom_ptr`
// fields — no `unsafe impl` needed.  wasmtime::Store does not require
// `T: Send` for sync-API usage.
// REGRESSION GUARD: if the raw pointer fields are ever replaced with `Send`
// types, add an explicit `PhantomData<*const ()>` to preserve the invariant.

impl HostState {
    /// Create a new unbound host state.
    pub fn new(
        dom_registry: Arc<DomHandlerRegistry>,
        cssom_registry: Arc<CssomHandlerRegistry>,
    ) -> Self {
        Self {
            session_ptr: std::ptr::null_mut(),
            dom_ptr: std::ptr::null_mut(),
            effects: None,
            document_entity: None,
            dom_registry,
            cssom_registry,
            growth: GrowthCounter::default(),
        }
    }

    /// A store with `self` as its data, which counts the growth of its memories
    /// and tables.
    pub(crate) fn into_store(self, engine: &Engine) -> Store<Self> {
        let mut store = Store::new(engine, self);
        store.limiter(|state| &mut state.growth);
        store
    }

    /// The bytes counted since the last call.
    pub(crate) fn take_grown_bytes(&mut self) -> usize {
        std::mem::take(&mut self.growth.bytes)
    }

    /// Bind the host state to live `SessionCore` and `EcsDom` references.
    #[allow(unsafe_code)]
    pub fn bind(&mut self, session: &mut SessionCore, dom: &mut EcsDom, document: Entity) {
        assert!(
            self.session_ptr.is_null(),
            "HostState::bind() called while already bound"
        );
        self.session_ptr = std::ptr::from_mut(session);
        self.dom_ptr = std::ptr::from_mut(dom);
        self.document_entity = Some(document);
    }

    /// Clear the pointers after the call completes.
    pub fn unbind(&mut self) {
        self.session_ptr = std::ptr::null_mut();
        self.dom_ptr = std::ptr::null_mut();
        self.effects = None;
        self.document_entity = None;
    }

    /// Returns `true` if the host state is currently bound.
    #[cfg(test)]
    pub fn is_bound(&self) -> bool {
        !self.session_ptr.is_null()
    }

    /// Access `SessionCore` and `EcsDom` for the duration of a closure.
    ///
    /// # Panics
    ///
    /// Panics if the host state is not bound.
    #[allow(unsafe_code)]
    pub fn with<R>(&mut self, f: impl FnOnce(&mut SessionCore, &mut EcsDom) -> R) -> R {
        assert!(
            !self.session_ptr.is_null(),
            "HostState::with() called while unbound"
        );
        // SAFETY: `session_ptr` and `dom_ptr` are set by `bind()` from valid
        // `&mut` references and cleared by `unbind()` immediately after the call.
        // The null check above guarantees we are within a bind/unbind bracket.
        // Single-threaded access is enforced by wasmtime's `Store` ownership.
        unsafe {
            let session = &mut *self.session_ptr;
            let dom = &mut *self.dom_ptr;
            f(session, dom)
        }
    }

    /// Run an effect with the bound observer registry.
    #[allow(unsafe_code)]
    fn with_effects(
        &mut self,
        f: impl FnOnce(
            &mut SessionCore,
            &mut EcsDom,
            &mut dyn elidex_script_session::DomOperationEffects,
        ),
    ) {
        if let Some(mut effects) = self.effects {
            self.with(|session, dom| {
                // SAFETY: UnbindGuard borrows the sink exclusively alongside
                // session and dom, and clears its pointer on every exit.
                let sink = unsafe { effects.as_mut() };
                f(session, dom, sink);
            });
        }
    }

    /// A later import can move the target to a different observed subtree.
    pub(crate) fn before_mutation(&mut self) {
        self.with_effects(|session, dom, sink| {
            session.finish_replacement(dom, sink);
        });
    }

    pub(crate) fn match_effects(&mut self) {
        self.with_effects(|session, dom, sink| {
            for record in &session.take_notify_records() {
                session.commit_record(dom, sink, record);
            }
        });
    }

    /// Returns the document root entity.
    ///
    /// # Panics
    ///
    /// Panics if the host state is not bound.
    pub fn document_entity(&self) -> Entity {
        self.document_entity
            .expect("HostState::document_entity() called while unbound")
    }
}

/// RAII guard binding `HostState` raw pointers to live references for the
/// duration of a single Wasm call. Constructed via `UnbindGuard::new`, which
/// calls `HostState::bind`; `Drop` invokes `HostState::unbind` so the
/// invariant holds on `Ok`, `Err`, and panic paths.
///
/// Owns `&mut Store<HostState>` so the call-site can re-borrow it through
/// `store()` for the wasm function dispatch without conflicting with the
/// `data_mut()` borrow used at construction.
pub(crate) struct UnbindGuard<'a> {
    store: &'a mut Store<HostState>,
}

impl<'a> UnbindGuard<'a> {
    pub(crate) fn new(store: &'a mut Store<HostState>, bridge: ScriptHostBinding<'a>) -> Self {
        store
            .data_mut()
            .bind(bridge.session, bridge.dom, bridge.document);
        store.data_mut().effects = bridge.effects.map(std::ptr::NonNull::from);
        Self { store }
    }

    pub(crate) fn store(&mut self) -> &mut Store<HostState> {
        self.store
    }
}

impl Drop for UnbindGuard<'_> {
    fn drop(&mut self) {
        self.store.data_mut().unbind();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        HeapType, ImportObject, RefType, WasmError, WasmInstance, WasmMemoryDescriptor, WasmRef,
        WasmRuntime, WasmTableDescriptor, WasmValue,
    };
    use elidex_dom_api::registry::{create_cssom_registry, create_dom_registry};

    fn make_registries() -> (Arc<DomHandlerRegistry>, Arc<CssomHandlerRegistry>) {
        (
            Arc::new(create_dom_registry()),
            Arc::new(create_cssom_registry()),
        )
    }

    #[test]
    fn new_is_unbound() {
        let (dom_r, cssom_r) = make_registries();
        let state = HostState::new(dom_r, cssom_r);
        assert!(!state.is_bound());
    }

    #[test]
    fn bind_and_unbind() {
        let (dom_r, cssom_r) = make_registries();
        let mut state = HostState::new(dom_r, cssom_r);
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();

        state.bind(&mut session, &mut dom, doc);
        assert!(state.is_bound());
        assert_eq!(state.document_entity(), doc);

        state.unbind();
        assert!(!state.is_bound());
    }

    #[test]
    fn with_accesses_session_and_dom() {
        let (dom_r, cssom_r) = make_registries();
        let mut state = HostState::new(dom_r, cssom_r);
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();

        state.bind(&mut session, &mut dom, doc);
        state.with(|_session, dom| {
            let _e = dom.create_element_ownerless_fixture("div", elidex_ecs::Attributes::default());
        });
        state.unbind();
    }

    #[test]
    #[should_panic(expected = "unbound")]
    fn with_panics_when_unbound() {
        let (dom_r, cssom_r) = make_registries();
        let mut state = HostState::new(dom_r, cssom_r);
        state.with(|_, _| {});
    }

    const PAGE: usize = 65536;
    const ENTRY: usize = size_of::<usize>();

    fn instance(wat_src: &str) -> WasmInstance {
        let runtime = WasmRuntime::new().unwrap();
        let module = runtime.compile(&wat::parse_str(wat_src).unwrap()).unwrap();
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        runtime
            .instantiate(
                &module,
                &ImportObject::default(),
                ScriptHostBinding {
                    effects: None,
                    session: &mut SessionCore::new(),
                    dom: &mut dom,
                    document,
                },
            )
            .unwrap()
    }

    fn call(instance: &WasmInstance, name: &str) -> Result<Vec<WasmValue>, WasmError> {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let bridge = ScriptHostBinding {
            effects: None,
            session: &mut SessionCore::new(),
            dom: &mut dom,
            document,
        };
        instance.get_func(name).unwrap().call(&[], bridge)
    }

    #[test]
    fn growth_of_constructed_memories_and_tables_is_taken_once() {
        let runtime = WasmRuntime::new().unwrap();
        let mut memory = runtime
            .new_memory(WasmMemoryDescriptor {
                initial: 2,
                maximum: None,
            })
            .unwrap();
        assert_eq!(memory.take_grown_bytes(), 2 * PAGE);
        assert_eq!(memory.take_grown_bytes(), 0);
        memory.grow(3).unwrap();
        assert_eq!(memory.take_grown_bytes(), 3 * PAGE);
        assert_eq!(memory.take_grown_bytes(), 0);

        let element = RefType {
            nullable: true,
            heap: HeapType::Func,
        };
        let descriptor = WasmTableDescriptor {
            element,
            initial: 10,
            maximum: None,
        };
        let null = || WasmRef::Null(HeapType::Func);
        let mut table = runtime.new_table(descriptor, null()).unwrap();
        assert_eq!(table.take_grown_bytes(), 10 * ENTRY);
        assert_eq!(table.take_grown_bytes(), 0);
        table.grow(5, null()).unwrap();
        assert_eq!(table.take_grown_bytes(), 5 * ENTRY);
        assert_eq!(table.take_grown_bytes(), 0);
    }

    /// Neither the memory nor the table is exported, and the start function makes
    /// the memory larger.
    #[test]
    fn growth_of_an_instance_includes_what_it_does_not_export() {
        let instance = instance(
            r"(module (memory 1) (table 10 funcref)
                (func $start (drop (memory.grow (i32.const 2))))
                (start $start))",
        );
        assert_eq!(instance.take_grown_bytes(), 3 * PAGE + 10 * ENTRY);
        assert_eq!(instance.take_grown_bytes(), 0);
    }

    /// Every handle of the store takes from the same count.
    #[test]
    fn growth_in_a_call_is_counted_also_when_it_traps() {
        let instance = instance(
            r#"(module (memory (export "m") 1)
                (func (export "grow") (drop (memory.grow (i32.const 2))))
                (func (export "trap") (drop (memory.grow (i32.const 4))) unreachable))"#,
        );
        let memory = instance.get_memory("m").unwrap();
        assert_eq!(memory.take_grown_bytes(), PAGE);
        assert_eq!(instance.take_grown_bytes(), 0);
        call(&instance, "grow").unwrap();
        assert_eq!(
            instance.get_func("grow").unwrap().take_grown_bytes(),
            2 * PAGE
        );
        call(&instance, "trap").unwrap_err();
        assert_eq!(instance.take_grown_bytes(), 4 * PAGE);
        assert_eq!(memory.take_grown_bytes(), 0);
    }

    #[test]
    fn a_module_retains_its_source_and_its_image() {
        let source = wat::parse_str("(module (func (export \"f\")))").unwrap();
        let module = WasmRuntime::new().unwrap().compile(&source).unwrap();
        let image = module.inner.image_range();
        let image = image.end.addr() - image.start.addr();
        assert!(image > 0);
        assert_eq!(module.retained_bytes(), source.len() + image);
    }
}
