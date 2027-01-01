//! The environment of a module (ECMA-262 §9.1.1.5 Module Environment Records):
//! how Link makes it, and what the instructions on a module slot do.

use super::super::global_env::{BindingRefusal, DeclarativeBinding};
use super::super::value::{JsValue, VmError};
use super::super::VmInner;
use super::namespace::NamespaceTarget;
use super::{broken, ModuleId, ModuleRecord, Modules, Resolution};
use crate::bytecode::module::{ImportName, NameId, SlotDeclaration, SlotKind};

/// The bindings of a module, by their positions.
pub(in crate::vm) struct ModuleEnvironment {
    pub(in crate::vm) slots: Box<[ModuleSlot]>,
}

pub(in crate::vm) enum ModuleSlot {
    Own(DeclarativeBinding),
    /// An import: the binding of another module, which is an own slot there.
    Indirect {
        module: ModuleId,
        slot: u16,
    },
}

impl ModuleEnvironment {
    /// The environment with a binding for each declaration.  A `var` has its value,
    /// `undefined`, from the start (ECMA-262 §16.2.1.7.3.1 step 21); an import is
    /// not bound to its target yet.
    fn new(declarations: &[SlotDeclaration]) -> Self {
        let slot = |declaration: &SlotDeclaration| {
            let mutable = !matches!(declaration.kind, SlotKind::Const | SlotKind::Import);
            let mut binding = DeclarativeBinding::uninitialized(mutable);
            if declaration.kind == SlotKind::Var {
                binding.initialize(JsValue::Undefined);
            }
            ModuleSlot::Own(binding)
        };
        Self {
            slots: declarations.iter().map(slot).collect(),
        }
    }
}

const NO_ENVIRONMENT: &str = "the module of a running function has an environment";

impl Modules {
    /// The slot at `position` in the environment of `module`, if it has one.
    #[inline]
    fn slot(&self, module: ModuleId, position: u16) -> Option<&ModuleSlot> {
        let environment = self.record(module).environment.as_ref()?;
        Some(&environment.slots[position as usize])
    }

    #[inline]
    fn slot_mut(&mut self, module: ModuleId, position: u16) -> Option<&mut ModuleSlot> {
        let environment = self.record_mut(module).environment.as_mut()?;
        Some(&mut environment.slots[position as usize])
    }
}

// ── Link ───────────────────────────────────────────────────────────

impl VmInner {
    /// ECMA-262 §16.2.1.7.3.1 InitializeEnvironment.
    pub(super) fn initialize_module_environment(&mut self, id: ModuleId) -> Result<(), VmError> {
        // Step 1.
        for index in 0..self.modules.record(id).indirect_exports.len() {
            let record = self.modules.record(id);
            let export = record.indirect_exports[index];
            // `export * as` resolves to its module (§16.2.1.7.2.2 step 6.a.iii).
            let ImportName::Name(name) = export.import_name else {
                continue;
            };
            let export_name = record.names[export.export_name as usize];
            let wanted = (export.request, name);
            let found = self.resolve_export(id, export_name)?;
            self.expect_binding(id, wanted, found)?;
        }
        // Steps 5 and 6, with the bindings of steps 21 and 24: no code runs before
        // they would be made.
        let record = self.modules.record_mut(id);
        record.environment = Some(ModuleEnvironment::new(&record.slots));
        // Step 7.
        for index in 0..self.modules.record(id).imports.len() {
            let record = self.modules.record(id);
            let import = record.imports[index];
            let imported = self.modules.imported_module(id, import.request)?;
            let target = match import.import_name {
                // Step 7.b.
                ImportName::Namespace => NamespaceTarget::Namespace(imported),
                ImportName::Name(name) => {
                    let import_name = self.modules.record(id).names[name as usize];
                    let found = self.resolve_export(imported, import_name)?;
                    self.expect_binding(id, (import.request, name), found)?
                }
            };
            match target {
                // Step 7.c.
                NamespaceTarget::Binding { module, slot } => {
                    if let Some(own) = self.modules.slot_mut(id, import.slot) {
                        *own = ModuleSlot::Indirect { module, slot };
                    }
                }
                // Steps 7.b.iii and 7.c.iv.  The slot of an import is an
                // immutable binding without a value until now.
                NamespaceTarget::Namespace(module) => {
                    let namespace = self.get_module_namespace(module)?;
                    self.init_module_var(id, import.slot, JsValue::Object(namespace))?;
                }
            }
        }
        // Step 24.a.iii.
        self.run_module_function(self.modules.record(id).instantiation)
    }

    /// What ResolveExport found, if it is a binding or a namespace.  `wanted` is
    /// what `referrer` asks for: a request and an import name.  The messages are
    /// VM-defined.
    fn expect_binding(
        &self,
        referrer: ModuleId,
        wanted: (u32, NameId),
        found: Resolution,
    ) -> Result<NamespaceTarget, VmError> {
        let problem = match found {
            Resolution::Binding { module, slot } => {
                return Ok(NamespaceTarget::Binding { module, slot });
            }
            Resolution::Namespace(module) => return Ok(NamespaceTarget::Namespace(module)),
            Resolution::Null => "has no export",
            Resolution::Ambiguous => "has more than one export",
        };
        let record = self.modules.record(referrer);
        let specifier = String::from_utf16_lossy(&record.requests[wanted.0 as usize].specifier);
        let name = self.strings.get_utf8(record.names[wanted.1 as usize]);
        Err(VmError::syntax_error(format!(
            "module '{specifier}' {problem} '{name}'"
        )))
    }
}

// ── The instructions on a slot ─────────────────────────────────────

// The bodies are not inlined: in the dispatch loop they would make every
// other instruction slower.
impl VmInner {
    #[inline(never)]
    pub(in crate::vm) fn op_get_module_var(&mut self, entry_depth: usize) -> Result<(), VmError> {
        let slot = self.read_u16_op();
        match self.get_module_var(self.running_module()?, slot) {
            Ok(value) => {
                self.stack.push(value);
                Ok(())
            }
            Err(error) => self.throw_error(error, entry_depth),
        }
    }

    #[inline(never)]
    pub(in crate::vm) fn op_set_module_var(&mut self, entry_depth: usize) -> Result<(), VmError> {
        let slot = self.read_u16_op();
        let value = self.peek()?;
        match self.set_module_var(self.running_module()?, slot, value) {
            Ok(()) => Ok(()),
            Err(error) => self.throw_error(error, entry_depth),
        }
    }

    #[inline(never)]
    pub(in crate::vm) fn op_init_module_var(&mut self) -> Result<(), VmError> {
        let slot = self.read_u16_op();
        let value = self.peek()?;
        self.init_module_var(self.running_module()?, slot, value)
    }

    #[inline(never)]
    pub(in crate::vm) fn op_update_module_var(
        &mut self,
        increment: bool,
        entry_depth: usize,
    ) -> Result<(), VmError> {
        let slot = self.read_u16_op();
        let prefix = self.read_u8_op() != 0;
        match self.update_module_var(self.running_module()?, slot, increment) {
            Ok((old, new)) => {
                self.stack.push(if prefix { new } else { old });
                Ok(())
            }
            Err(error) => self.throw_error(error, entry_depth),
        }
    }
}

impl VmInner {
    /// The module of the running function's code.
    #[inline]
    pub(super) fn running_module(&self) -> Result<ModuleId, VmError> {
        let module = self.frames.last().and_then(|frame| frame.module);
        module.ok_or_else(|| VmError::internal("the running function has no module"))
    }

    /// GetBindingValue (ECMA-262 §9.1.1.5.1).
    #[inline]
    pub(in crate::vm) fn get_module_var(
        &self,
        module: ModuleId,
        position: u16,
    ) -> Result<JsValue, VmError> {
        let value = match self.modules.slot(module, position) {
            Some(ModuleSlot::Own(binding)) => binding.get_value(),
            // Step 3.
            Some(&ModuleSlot::Indirect { module, slot }) => {
                return self.module_binding(module, slot);
            }
            None => return Err(broken(NO_ENVIRONMENT)),
        };
        value.map_err(|refusal| self.module_binding_refused(module, position, refusal))
    }

    /// GetBindingValue of the binding that `module` exports from its own slot
    /// `position`.  A module without an environment is a ReferenceError
    /// (§10.4.6.8 step 11), as is a binding without a value.
    #[inline]
    pub(in crate::vm) fn module_binding(
        &self,
        module: ModuleId,
        position: u16,
    ) -> Result<JsValue, VmError> {
        let value = match self.modules.slot(module, position) {
            Some(ModuleSlot::Own(binding)) => binding.get_value(),
            Some(ModuleSlot::Indirect { .. }) => {
                return Err(broken("an import names an own slot of its target"));
            }
            None => Err(BindingRefusal::Uninitialized),
        };
        value.map_err(|refusal| self.module_binding_refused(module, position, refusal))
    }

    /// SetMutableBinding (ECMA-262 §9.1.1.1.5).  An import is an initialized
    /// immutable binding (§9.1.1.5.5 step 3), whatever the state of its target.
    #[inline]
    pub(in crate::vm) fn set_module_var(
        &mut self,
        module: ModuleId,
        position: u16,
        value: JsValue,
    ) -> Result<(), VmError> {
        let written = match self.modules.slot_mut(module, position) {
            Some(ModuleSlot::Own(binding)) => binding.set_mutable(value),
            Some(ModuleSlot::Indirect { .. }) => Err(BindingRefusal::Immutable),
            None => return Err(broken(NO_ENVIRONMENT)),
        };
        written.map_err(|refusal| self.module_binding_refused(module, position, refusal))
    }

    /// `++` or `--` (ECMA-262 §13.4.2.1 to §13.4.5.1): the numeric value before it
    /// and the one that is stored.
    #[inline]
    fn update_module_var(
        &mut self,
        module: ModuleId,
        position: u16,
        increment: bool,
    ) -> Result<(JsValue, JsValue), VmError> {
        if let Some(ModuleSlot::Own(binding)) = self.modules.slot_mut(module, position) {
            if let Some((old, new)) = binding.step_number(increment) {
                return Ok((JsValue::Number(old), JsValue::Number(new)));
            }
        }
        let value = self.get_module_var(module, position)?;
        let (old, new) = self.update_numeric(value, increment)?;
        self.set_module_var(module, position, new)?;
        Ok((old, new))
    }

    /// InitializeBinding (ECMA-262 §9.1.1.1.4).
    pub(in crate::vm) fn init_module_var(
        &mut self,
        module: ModuleId,
        position: u16,
        value: JsValue,
    ) -> Result<(), VmError> {
        match self.modules.slot_mut(module, position) {
            Some(ModuleSlot::Own(binding)) => {
                binding.initialize(value);
                Ok(())
            }
            Some(ModuleSlot::Indirect { .. }) => Err(broken("an import has no declaration to run")),
            None => Err(broken(NO_ENVIRONMENT)),
        }
    }

    #[cold]
    #[inline(never)]
    fn module_binding_refused(
        &self,
        module: ModuleId,
        position: u16,
        refusal: BindingRefusal,
    ) -> VmError {
        let record: &ModuleRecord = self.modules.record(module);
        let name = record.slots[position as usize].name;
        self.binding_refused(refusal, record.names[name as usize])
    }
}
