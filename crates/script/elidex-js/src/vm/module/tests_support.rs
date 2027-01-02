//! A VM with modules of given sources and a loader that knows them by name.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::super::coroutine_types::PromiseStatus;
use super::super::value::{JsValue, ObjectId, ObjectKind, VmError};
use super::super::Vm;
use super::graph::{Evaluated, EvaluationError, ModuleStatus};
use super::{
    ImportMetaProperty, LoadAnswer, LoadErrorKind, LoadFailure, LoadState, LoadToken, ModuleId,
    ModuleLoader, ModuleRecord, ParsedModule, Referrer,
};
use crate::bytecode::module::ModuleRequest;

/// How the loader answers the requests for one specifier.
#[derive(Clone, Copy)]
pub(super) enum Mode {
    Now(ModuleId),
    Later,
    /// With a new TypeError whose message is [`REFUSED`].
    Refuse,
    RefuseWith(JsValue),
}

pub(super) const REFUSED: &str = "refused by the test";

pub(super) fn new_error() -> LoadFailure {
    LoadFailure::New {
        kind: LoadErrorKind::TypeError,
        message: REFUSED.to_owned(),
    }
}

#[derive(Clone)]
pub(super) struct Call {
    pub(super) referrer: ModuleId,
    pub(super) specifier: String,
    pub(super) load_state: Option<LoadState>,
    pub(super) token: LoadToken,
}

#[derive(Default)]
struct TestLoader {
    modes: RefCell<HashMap<String, Mode>>,
    calls: RefCell<Vec<Call>>,
    /// What [`ModuleLoader::import_meta_properties`] names for a module.
    meta: RefCell<HashMap<ModuleId, Vec<ImportMetaProperty>>>,
    meta_calls: RefCell<Vec<ModuleId>>,
}

impl ModuleLoader for TestLoader {
    fn import_meta_properties(&self, module: ModuleId) -> Vec<ImportMetaProperty> {
        self.meta_calls.borrow_mut().push(module);
        self.meta.borrow().get(&module).cloned().unwrap_or_default()
    }

    fn load_imported_module(
        &self,
        referrer: Referrer,
        request: &ModuleRequest,
        load_state: Option<LoadState>,
        token: LoadToken,
    ) -> LoadAnswer {
        let Referrer::Module(referrer) = referrer;
        let specifier = String::from_utf16(&request.specifier).expect("a test specifier");
        let mode = self.modes.borrow()[&specifier];
        self.calls.borrow_mut().push(Call {
            referrer,
            specifier,
            load_state,
            token,
        });
        match mode {
            Mode::Now(module) => LoadAnswer::Now(Ok(module)),
            Mode::Later => LoadAnswer::Later,
            Mode::Refuse => LoadAnswer::Now(Err(new_error())),
            Mode::RefuseWith(value) => LoadAnswer::Now(Err(LoadFailure::Value(value))),
        }
    }
}

/// The specifier of a module is its name.
pub(super) struct Graph {
    pub(super) vm: Vm,
    loader: Rc<TestLoader>,
    ids: HashMap<String, ModuleId>,
    owned: HashMap<String, ParsedModule>,
    /// How many of the calls [`Self::answer_all`] has answered.
    answered: usize,
}

impl Graph {
    /// Every request is answered at once, until [`Self::set`] says otherwise.
    pub(super) fn new<N: AsRef<str>, S: AsRef<str>>(sources: &[(N, S)]) -> Self {
        let loader = Rc::new(TestLoader::default());
        let mut vm = Vm::new();
        vm.set_module_loader(loader.clone());
        let mut graph = Self {
            vm,
            loader,
            ids: HashMap::new(),
            owned: HashMap::new(),
            answered: 0,
        };
        for (name, source) in sources {
            graph.parse(name.as_ref(), source.as_ref());
        }
        graph
    }

    /// The graph of `root`, linked.
    #[track_caller]
    pub(super) fn linked<N: AsRef<str>, S: AsRef<str>>(sources: &[(N, S)], root: &str) -> Self {
        let mut graph = Self::new(sources);
        graph.load(root);
        graph.link(root).unwrap();
        graph
    }

    /// The graph of `root`, linked, in a VM with a global function `log`, which
    /// [`Self::logged`] reads.
    #[track_caller]
    pub(super) fn ready<N: AsRef<str>, S: AsRef<str>>(sources: &[(N, S)], root: &str) -> Self {
        let mut graph = Self::linked(sources, root);
        let log = "var out = []; function log(value) { out.push(String(value)) }";
        graph.vm.eval(log).unwrap();
        graph
    }

    /// [`Self::ready`], and evaluated without an error.
    #[track_caller]
    pub(super) fn evaluated<N: AsRef<str>, S: AsRef<str>>(sources: &[(N, S)], root: &str) -> Self {
        let mut graph = Self::ready(sources, root);
        let promise = graph.evaluate(root);
        graph.assert_fulfilled(promise);
        graph
    }

    pub(super) fn parse(&mut self, name: &str, source: &str) {
        let module = self.vm.parse_module(source).expect("a module that parses");
        self.set(name, Mode::Now(module.id()));
        self.ids.insert(name.to_owned(), module.id());
        self.owned.insert(name.to_owned(), module);
    }

    /// The properties that the loader names for the `import.meta` of a module.
    pub(super) fn set_meta(&self, name: &str, properties: Vec<ImportMetaProperty>) {
        let module = self.id(name);
        self.loader.meta.borrow_mut().insert(module, properties);
    }

    /// The modules whose `import.meta` properties the loader was asked for.
    pub(super) fn meta_calls(&self) -> Vec<ModuleId> {
        self.loader.meta_calls.borrow().clone()
    }

    pub(super) fn set(&self, name: &str, mode: Mode) {
        self.loader.modes.borrow_mut().insert(name.to_owned(), mode);
    }

    pub(super) fn all_later(&self) {
        for mode in self.loader.modes.borrow_mut().values_mut() {
            *mode = Mode::Later;
        }
    }

    pub(super) fn id(&self, name: &str) -> ModuleId {
        self.ids[name]
    }

    /// Start a load.  Its promise stays on the stack of the VM as a root.
    pub(super) fn load(&mut self, name: &str) -> ObjectId {
        let promise = self
            .vm
            .load_requested_modules(self.id(name), Some(LoadState(7)));
        self.vm.inner.stack.push(JsValue::Object(promise));
        promise
    }

    pub(super) fn link(&mut self, name: &str) -> Result<(), VmError> {
        self.vm.link_module(self.id(name))
    }

    /// The promise is kept by the record that Evaluate gives it to.
    pub(super) fn evaluate(&mut self, name: &str) -> ObjectId {
        self.vm.evaluate_module(self.id(name))
    }

    /// What the function `log` was given, with commas between.  Runs the queued jobs
    /// after it has read.
    pub(super) fn logged(&mut self) -> String {
        let JsValue::String(text) = self.vm.eval("out.join()").unwrap() else {
            panic!("not a string")
        };
        self.vm.get_string(text)
    }

    /// The error that the record of a module keeps.
    #[track_caller]
    pub(super) fn kept_error(&self, name: &str) -> EvaluationError {
        let status = self.status(name);
        let ModuleStatus::Evaluated(Evaluated::Failed(error)) = status else {
            panic!("{name} has not failed: {status:?}")
        };
        error
    }

    /// The value of the top-level name `binding` of a module.
    pub(super) fn read(&self, name: &str, binding: &str) -> Result<JsValue, VmError> {
        let record = self.record(name).unwrap();
        let strings = &self.vm.inner.strings;
        let position = record
            .slots
            .iter()
            .position(|slot| strings.get_utf8(record.names[slot.name as usize]) == binding)
            .expect("a top-level name");
        let module = self.id(name);
        self.vm.inner.get_module_var(module, position as u16)
    }

    /// Call the top-level function `function` of a module.
    #[track_caller]
    pub(super) fn call(&mut self, name: &str, function: &str, args: &[JsValue]) -> JsValue {
        let JsValue::Object(function) = self.read(name, function).unwrap() else {
            panic!("{function} is not a function")
        };
        self.vm
            .inner
            .call(function, JsValue::Undefined, args)
            .unwrap()
    }

    pub(super) fn calls(&self) -> Vec<Call> {
        self.loader.calls.borrow().clone()
    }

    /// The calls as `referrer>specifier`.
    pub(super) fn log(&self) -> Vec<String> {
        let name = |id| self.ids.iter().find(|(_, &known)| known == id).unwrap().0;
        self.calls()
            .iter()
            .map(|call| format!("{}>{}", name(call.referrer), call.specifier))
            .collect()
    }

    /// Answer call number `call` with the module of that name.
    pub(super) fn answer(&mut self, call: usize) {
        let Call {
            specifier, token, ..
        } = self.loader.calls.borrow()[call].clone();
        let module = self.id(&specifier);
        self.vm.finish_loading_imported_module(token, Ok(module));
    }

    pub(super) fn refuse(&mut self, call: usize, failure: LoadFailure) {
        let token = self.loader.calls.borrow()[call].token;
        self.vm.finish_loading_imported_module(token, Err(failure));
    }

    /// Answer the calls in their order, with those that the answers cause.
    /// `before_each` runs before each answer.
    pub(super) fn answer_all(&mut self, mut before_each: impl FnMut(&mut Vm)) {
        while self.answered < self.loader.calls.borrow().len() {
            before_each(&mut self.vm);
            self.answer(self.answered);
            self.answered += 1;
        }
    }

    pub(super) fn release(&mut self, name: &str) {
        let module = self.owned.remove(name).expect("not released yet");
        self.vm.release_module(module);
    }

    pub(super) fn collect(&mut self) {
        self.vm.inner.collect_garbage();
    }

    /// `None` if the record of the module has been collected.
    pub(super) fn record(&self, name: &str) -> Option<&ModuleRecord> {
        self.vm.inner.modules.records[self.id(name).0 as usize].as_deref()
    }

    pub(super) fn is_there(&self, name: &str) -> bool {
        self.record(name).is_some()
    }

    pub(super) fn status(&self, name: &str) -> ModuleStatus {
        self.record(name).unwrap().status.get()
    }

    pub(super) fn loaded(&self, name: &str) -> &[Option<ModuleId>] {
        &self.record(name).unwrap().loaded
    }

    pub(super) fn promise(&self, promise: ObjectId) -> (PromiseStatus, JsValue) {
        match &self.vm.inner.get_object(promise).kind {
            ObjectKind::Promise(state) => (state.status, state.result),
            _ => panic!("not a promise"),
        }
    }

    #[track_caller]
    pub(super) fn assert_fulfilled(&self, promise: ObjectId) {
        let (status, value) = self.promise(promise);
        assert_eq!(status, PromiseStatus::Fulfilled);
        assert_eq!(value, JsValue::Undefined);
    }

    #[track_caller]
    pub(super) fn assert_pending(&self, promise: ObjectId) {
        assert_eq!(self.promise(promise).0, PromiseStatus::Pending);
    }

    /// The value that `promise` is rejected with.
    #[track_caller]
    pub(super) fn reason(&self, promise: ObjectId) -> JsValue {
        let (status, value) = self.promise(promise);
        assert_eq!(status, PromiseStatus::Rejected);
        value
    }
}
