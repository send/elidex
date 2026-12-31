//! The scripts and modules that the VM has registered, the script that is
//! active, and the script that an exception was thrown by.

use std::sync::Arc;

use super::module::ModuleId;
use super::value::{FuncId, JsValue, ObjectId, ObjectKind, StringId, VmError};
use super::VmInner;
use crate::bytecode::compiled::{CompiledFunction, CompiledScript};

/// One registered source, of a script or a module.  Its functions have
/// consecutive ids, so the rows are in id order; a script without code (it does
/// not parse) has the `first` of the row after it.
pub(crate) struct ScriptRecord {
    first: FuncId,
    /// Kept for `Function.prototype.toString`, so only if the code has a
    /// function of its own.
    source: Option<Arc<str>>,
    kind: ScriptKind,
}

#[derive(Clone, Copy)]
pub(super) enum ScriptKind {
    /// A classic script and its muted errors boolean (HTML §8.1.4.1).
    Classic {
        muted_errors: bool,
    },
    Module(ModuleId),
    /// Code whose `[[ScriptOrModule]]` is null: an event handler content
    /// attribute (HTML *get the current value of the event handler* 3.11).
    #[cfg_attr(not(feature = "engine"), allow(dead_code))]
    NoScript,
}

/// A classic script or a module: a row of the script table whose kind is not
/// `NoScript`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScriptId(u32);

/// The script beside an exception or a job, in four bytes: not set, no script,
/// or a script.  VM-defined: the width bounds a VM to `u32::MAX - 1` scripts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThrowScript(u32);

impl ThrowScript {
    pub(crate) const UNSET: Self = Self(u32::MAX);
    const NO_SCRIPT: Self = Self(u32::MAX - 1);

    /// The script, if one is set.
    pub(super) fn get(self) -> Option<ScriptId> {
        (self != Self::UNSET && self != Self::NO_SCRIPT).then_some(ScriptId(self.0))
    }
}

impl From<Option<ScriptId>> for ThrowScript {
    fn from(script: Option<ScriptId>) -> Self {
        script.map_or(Self::NO_SCRIPT, |ScriptId(row)| Self(row))
    }
}

impl VmInner {
    /// Add the row of a script whose code is registered next.
    fn open_script(&mut self, kind: ScriptKind) -> ScriptId {
        let row = self.scripts.len() as u32;
        self.scripts.push(ScriptRecord {
            first: FuncId(self.compiled_functions.len() as u32),
            source: None,
            kind,
        });
        ScriptId(row)
    }

    /// Register the code of the last row, returning the `FuncId` of its top
    /// level.
    fn register_code(&mut self, script: CompiledScript) -> FuncId {
        let top_level = self.register_function(script.top_level);
        let row = self.scripts.last_mut().expect("the row of the script");
        debug_assert_eq!(row.first, top_level);
        if self.compiled_functions.len() > top_level.0 as usize + 1 {
            row.source = Some(script.source);
        }
        top_level
    }

    /// Add the row of a module and register its code, returning the row and the
    /// `FuncId`s of the instantiation function and of the body.
    pub(super) fn register_module_code(
        &mut self,
        module: ModuleId,
        instantiation: CompiledFunction,
        body: CompiledFunction,
        source: Arc<str>,
    ) -> (ScriptId, FuncId, FuncId) {
        let script = self.open_script(ScriptKind::Module(module));
        let instantiation = self.register_function(instantiation);
        let body = self.register_function(body);
        let code = &mut self.compiled_functions[instantiation.0 as usize..];
        for function in &mut *code {
            function.module = Some(module);
        }
        if code.len() > 2 {
            self.scripts[script.0 as usize].source = Some(source);
        }
        (script, instantiation, body)
    }

    /// Add a script of `kind` that is already compiled.
    pub(super) fn register_script(&mut self, script: CompiledScript, kind: ScriptKind) -> FuncId {
        self.open_script(kind);
        self.register_code(script)
    }

    /// HTML *run a classic script* as far as evaluating it goes: no microtask
    /// checkpoint and no report.  The script has its row also when `source`
    /// does not parse, and is then the script of that error, as of a limit that
    /// refuses it before it has a frame.
    pub(crate) fn evaluate_classic_script(
        &mut self,
        source: &str,
        muted_errors: bool,
    ) -> Result<JsValue, VmError> {
        self.evaluate_classic_script_if(source, muted_errors, |_| true)
    }

    /// HTML §8.1.4.3 separates creating a classic script from running it.
    pub(super) fn evaluate_classic_script_if(
        &mut self,
        source: &str,
        muted_errors: bool,
        should_run: impl FnOnce(&Self) -> bool,
    ) -> Result<JsValue, VmError> {
        let script = self.open_script(ScriptKind::Classic { muted_errors });
        // The compile channel's kind is kept: a resource limit is not a parse
        // error (HTML §8.1.4.3 *create a classic script* steps 10-11; ECMA-262
        // §17 paragraph 3).
        crate::compiler::compile_script(source, self.compile_options())
            .map_err(VmError::from)
            .and_then(|code| {
                let top_level = self.register_code(code);
                if should_run(self) {
                    self.run_top_level(top_level)
                } else {
                    Ok(JsValue::Undefined)
                }
            })
            .map_err(|error| error.or_script(Some(script)))
    }

    fn script_row(&self, id: FuncId) -> usize {
        self.scripts.partition_point(|row| row.first.0 <= id.0) - 1
    }

    /// The source text of the function `id`, which is not what a script or a
    /// module itself compiles to, as a string value.
    pub(crate) fn intern_source_text(&mut self, id: FuncId) -> StringId {
        let span = self.get_compiled(id).span;
        let source = self.scripts[self.script_row(id)].source.as_ref();
        let source = source.expect("a script with functions keeps its source");
        self.strings
            .intern(&source[span.start as usize..span.end as usize])
    }

    /// The script or module that the code of `id` belongs to; `None` for the code
    /// of an event handler content attribute.
    pub(super) fn script_of_function(&self, id: FuncId) -> Option<ScriptId> {
        let row = self.script_row(id);
        let (module, has_script) = match self.scripts[row].kind {
            ScriptKind::Classic { .. } => (None, true),
            ScriptKind::Module(module) => (Some(module), true),
            ScriptKind::NoScript => (None, false),
        };
        debug_assert_eq!(self.get_compiled(id).module, module);
        has_script.then_some(ScriptId(row as u32))
    }

    /// ECMA-262 §9.4.1 *GetActiveScriptOrModule*: the script of the topmost
    /// frame that has one, else the one kept for the running job.  A built-in
    /// function pushes no frame, so inside it this is the script that called it.
    pub(crate) fn active_script(&self) -> Option<ScriptId> {
        self.frames
            .iter()
            .rev()
            .find_map(|frame| self.script_of_function(frame.func_id))
            .or(self.job_script)
    }

    /// The script of an exception (HTML *report an exception* 3): the one set
    /// at the throw.  An error without one was made with no page function above
    /// the caller, so it is the active script.
    pub(crate) fn script_of(&self, error: &VmError) -> Option<ScriptId> {
        if error.script == ThrowScript::UNSET {
            self.active_script()
        } else {
            error.script.get()
        }
    }

    /// Set the script of an exception that has none yet.
    pub(super) fn record_script(&self, error: &mut VmError) {
        error.script = self.script_of(error).into();
    }

    /// Whether the muted errors of `script` are true (HTML §8.1.4.1).
    pub(super) fn has_muted_errors(&self, script: Option<ScriptId>) -> bool {
        script.is_some_and(|ScriptId(row)| {
            matches!(
                self.scripts[row as usize].kind,
                ScriptKind::Classic { muted_errors: true }
            )
        })
    }

    /// HTML *HostMakeJobCallback* 2-4: the active script, for each callback of a
    /// job.  Nothing is kept for a function of a classic script: its own frame
    /// answers for as long as it runs.  A class constructor is refused before it
    /// has a frame, so it keeps the script as a built-in function does.
    pub(super) fn job_script_for<const N: usize>(
        &self,
        callbacks: [Option<ObjectId>; N],
    ) -> [ThrowScript; N] {
        let mut active = None;
        callbacks.map(|callback| {
            let Some(callback) = callback else {
                return ThrowScript::UNSET;
            };
            if let ObjectKind::Function(function) = &self.get_object(callback).kind {
                if !self.get_compiled(function.func_id).is_class_ctor
                    && self.script_of_function(function.func_id).is_some()
                {
                    return ThrowScript::UNSET;
                }
            }
            *active.get_or_insert_with(|| self.active_script().into())
        })
    }

    /// HTML *HostCallJobCallback* 4-6: call `callback` with `script`, which was
    /// kept for it, below it.  A failure gets its script before the kept one is
    /// taken away.
    pub(super) fn call_job_callback(
        &mut self,
        callback: ObjectId,
        this: JsValue,
        args: &[JsValue],
        script: ThrowScript,
    ) -> Result<JsValue, VmError> {
        struct Kept<'a>(&'a mut VmInner, Option<ScriptId>);
        impl Drop for Kept<'_> {
            fn drop(&mut self) {
                self.0.job_script = self.1;
            }
        }
        let outer = std::mem::replace(&mut self.job_script, script.get());
        let kept = Kept(self, outer);
        kept.0.call(callback, this, args).map_err(|mut error| {
            kept.0.record_script(&mut error);
            error
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ScriptKind;
    use crate::vm::value::JsValue;
    use crate::vm::Vm;

    fn text(vm: &mut Vm, source: &str) -> String {
        let JsValue::String(text) = vm.eval(source).unwrap() else {
            panic!("{source}")
        };
        vm.inner.strings.get_utf8(text)
    }

    /// Rows without a function, and one without code, between the others.
    #[test]
    fn a_function_finds_its_source_among_scripts_without_functions() {
        let mut vm = Vm::new();
        vm.eval("0").unwrap();
        vm.eval("function a() { return 1 }").unwrap();
        vm.eval("let let").unwrap_err();
        vm.eval("1").unwrap();
        vm.eval("/* longer */ function b() { return () => 2 }")
            .unwrap();
        vm.eval("let let").unwrap_err();
        let options = vm.inner.compile_options();
        let code = crate::compiler::compile_script("(function c() {})", options).unwrap();
        let id = vm.inner.register_script(code, ScriptKind::NoScript);
        let attribute = vm.inner.run_top_level(id).unwrap();
        vm.set_global("c", attribute);
        assert_eq!(text(&mut vm, "a.toString()"), "function a() { return 1 }");
        assert_eq!(text(&mut vm, "b().toString()"), "() => 2");
        assert_eq!(text(&mut vm, "c.toString()"), "function c() {}");
    }

    #[test]
    fn a_script_without_functions_keeps_no_source() {
        let mut vm = Vm::new();
        for _ in 0..100 {
            vm.eval("0").unwrap();
        }
        assert_eq!(vm.inner.scripts.len(), 100);
        assert!(vm.inner.scripts.iter().all(|row| row.source.is_none()));
    }
}
