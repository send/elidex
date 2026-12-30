//! Registration of compiled code and storage for captured variables.

use crate::bytecode::compiled::{CompiledFunction, Constant, FunctionName};
use crate::vm::value::{FuncId, StringId, UpvalueId};
use crate::vm::{frame, VmInner};

impl VmInner {
    /// Register a compiled function and every function nested in it, returning
    /// its `FuncId`.  Each function's code is registered once, here: evaluating
    /// a function expression makes a closure over the registered code and
    /// copies none of it.
    ///
    /// The inline caches live in the code, so closures of the same code share
    /// them.  Every cached fact is guarded by what it depends on (the
    /// receiver's layout, the prototype's identity and layout, the callee
    /// object's identity), never by which closure is running.
    pub(in crate::vm) fn register_function(&mut self, func: CompiledFunction) -> FuncId {
        let first = self.compiled_functions.len();
        self.compiled_functions.push(func);
        let mut parent = first;
        while parent < self.compiled_functions.len() {
            let name = &mut self.compiled_functions[parent].name;
            if let FunctionName::Source(units) = name {
                *name = FunctionName::Interned(self.strings.intern_utf16(units));
            }
            for index in 0..self.compiled_functions[parent].constants.len() {
                let id = FuncId(self.compiled_functions.len() as u32);
                let constant = &mut self.compiled_functions[parent].constants[index];
                if !matches!(constant, Constant::Function(_)) {
                    continue;
                }
                if let Constant::Function(nested) =
                    std::mem::replace(constant, Constant::RegisteredFunction(id))
                {
                    self.compiled_functions.push(*nested);
                }
            }
            parent += 1;
        }
        FuncId(first as u32)
    }

    /// The `name` the function objects of `id` are created with, which the
    /// class call error shows too.
    #[inline]
    pub(crate) fn initial_function_name(&self, id: FuncId) -> StringId {
        match self.get_compiled(id).name {
            FunctionName::Interned(name) => name,
            FunctionName::Source(_) => unreachable!("register_function interns every name"),
        }
    }

    /// Get a reference to a compiled function.
    #[inline]
    pub(crate) fn get_compiled(&self, id: FuncId) -> &CompiledFunction {
        &self.compiled_functions[id.0 as usize]
    }

    // -- Upvalues ------------------------------------------------------------

    /// Allocate an upvalue, returning its `UpvalueId`.
    pub(crate) fn alloc_upvalue(&mut self, uv: frame::Upvalue) -> UpvalueId {
        if let Some(idx) = self.free_upvalues.pop() {
            self.upvalues[idx as usize] = uv;
            UpvalueId(idx)
        } else {
            let id = UpvalueId(self.upvalues.len() as u32);
            self.upvalues.push(uv);
            id
        }
    }
}
