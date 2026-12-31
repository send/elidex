//! Every object that script can reach from a global object, and an instance of
//! every interface, says what it is: its kind is not `Ordinary`, and
//! `structuredClone` refuses it or gives an object of the same kind.
//!
//! The census starts from two lists that nobody writes for it: the properties of
//! the global object in each kind of realm, and `PlatformInterface::ALL`. A name
//! without a recipe fails.

#![cfg(feature = "engine")]

mod recipes;

use std::collections::BTreeSet;
use std::rc::Rc;

use elidex_net::broker::NetworkHandle;
use elidex_net::CredentialsMode;
use elidex_plugin::PlatformInterface;
use url::Url;

use super::super::host::platform_object::{platform_body, PlatformBody};
use super::super::value::{JsValue, ObjectId, ObjectKind};
use super::super::{GlobalScopeKind, Vm};
use super::tests_service_worker_client;
use super::tests_worker::{eval_str_on, with_worker_vm, WORKER_URL};
use recipes::{Recipe, ECMASCRIPT, INTERFACES, NAMESPACES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Realm {
    Window,
    DedicatedWorker,
    ServiceWorker,
}

const REALMS: [Realm; 3] = [Realm::Window, Realm::DedicatedWorker, Realm::ServiceWorker];

/// A new kind of scope does not compile before it has a realm here.
fn realm_of(scope: &GlobalScopeKind) -> Realm {
    match scope {
        GlobalScopeKind::Window => Realm::Window,
        GlobalScopeKind::DedicatedWorker { .. } => Realm::DedicatedWorker,
        GlobalScopeKind::ServiceWorker { .. } => Realm::ServiceWorker,
    }
}

/// Run `f` in a bound realm with a network that never answers and with [`WALK`].
pub(super) fn in_realm(realm: Realm, f: impl FnOnce(&mut Vm)) {
    let run = |vm: &mut Vm| {
        assert_eq!(realm_of(&vm.inner.global_scope_kind), realm);
        vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(Vec::new())));
        vm.eval(WALK).expect("the walk compiles");
        f(vm);
    };
    match realm {
        Realm::Window => tests_service_worker_client::with_vm(run),
        Realm::DedicatedWorker => with_worker_vm("", WORKER_URL, true, run),
        Realm::ServiceWorker => with_service_worker_vm(run),
    }
}

#[allow(unsafe_code)]
fn with_service_worker_vm(f: impl FnOnce(&mut Vm)) {
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new_service_worker(
        Url::parse("https://example.com/").unwrap(),
        Url::parse("https://example.com/sw.js").unwrap(),
        true,
        CredentialsMode::SameOrigin,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    // SAFETY: `session` and `dom` outlive `vm`, which is dropped first.
    unsafe { super::tests_worker::bind_worker_vm(&mut vm, &mut session, &mut dom, doc) };
    f(&mut vm);
    drop(vm);
}

/// `census.constructors` and `census.values` are lists of `[path, object]`. A
/// function with an object `prototype` is a constructor. The first level is what
/// the properties of the global object and of its prototypes hold or return; the
/// second is what the own properties of a value of the first hold and what the
/// accessors on it and on its prototype chain return.
const WALK: &str = r"
let census = {
    constructors: [], values: [], threw: [], seen: new Set([globalThis]),
    isObject: (v) => (typeof v === 'object' && v !== null) || typeof v === 'function',
    isConstructor: (v) => {
        if (typeof v !== 'function') return false;
        const d = Object.getOwnPropertyDescriptor(v, 'prototype');
        return d !== undefined && census.isObject(d.value);
    },
    keys: (o) => Object.getOwnPropertyNames(o).concat(Object.getOwnPropertySymbols(o)),
    read: (path, holder, receiver, accessorsOnly, found) => {
        for (const key of census.keys(holder)) {
            if (key === 'prototype' && typeof holder === 'function') continue;
            const d = Object.getOwnPropertyDescriptor(holder, key);
            const name = path + String(key);
            let v;
            if (d.get !== undefined) {
                try { v = d.get.call(receiver); } catch (e) { census.threw.push(name); continue; }
            } else if (accessorsOnly) {
                continue;
            } else {
                v = d.value;
            }
            if (census.isObject(v)) found.push([name, v]);
        }
    },
    take: (found, next) => {
        for (const entry of found) {
            const v = entry[1], known = census.seen.has(v);
            census.seen.add(v);
            if (census.isConstructor(v)) {
                // Each global name of a constructor is listed. `C[Symbol.species]`
                // is `C` again.
                if (!known || !entry[0].includes('.')) census.constructors.push(entry);
            } else if (!known) {
                census.values.push(entry);
            }
            if (!known) next.push(entry);
        }
    },
    walk: () => {
        const roots = [Object.prototype, Function.prototype];
        let found = [], first = [];
        for (let o = globalThis; o !== null && !roots.includes(o); o = Object.getPrototypeOf(o)) {
            census.read('', o, globalThis, false, found);
        }
        census.take(found, first);
        for (const [path, v] of first) {
            found = [];
            census.read(path + '.', v, v, false, found);
            for (let o = Object.getPrototypeOf(v); o !== null && !roots.includes(o); o = Object.getPrototypeOf(o)) {
                census.read(path + '.', o, v, true, found);
            }
            census.take(found, []);
        }
    },
    instance: undefined, clone: undefined, made: 0,
    done: (v) => { if (census.instance === undefined) census.instance = v; },
    cloned: () => {
        census.clone = undefined;
        try { census.clone = structuredClone(census.instance); } catch (e) { return e.name; }
        return 'cloned';
    },
};
";

/// The object that `source` evaluates to.
fn object(vm: &mut Vm, source: &str) -> Option<ObjectId> {
    match vm.eval(source) {
        Ok(JsValue::Object(id)) => Some(id),
        _ => None,
    }
}

/// Make `census.instance` by `recipe`: `Ok(None)` where it has none in this realm.
fn instance(vm: &mut Vm, realm: Realm, recipe: Recipe) -> Result<Option<ObjectId>, String> {
    vm.eval("census.instance = undefined; census.made += 1;")
        .unwrap();
    let result = match recipe {
        Recipe::NoInstance(_) => return Ok(None),
        Recipe::Window(_) | Recipe::Engine(Realm::Window, _) if realm != Realm::Window => {
            return Ok(None);
        }
        Recipe::Any(source) | Recipe::Window(source) => {
            vm.eval(&format!("census.instance = ({source});"))
        }
        Recipe::Later(source) => vm.eval(&format!("{{ const done = census.done; {source} }}")),
        Recipe::Engine(_, make) => {
            make(vm);
            Ok(JsValue::Undefined)
        }
    };
    if let Err(error) = result {
        return Err(vm.inner.exception_text(&error));
    }
    object(vm, "census.instance")
        .map(Some)
        .ok_or_else(|| "the recipe gave no object".to_owned())
}

/// Whether two objects are of one kind, and of one interface where the kind names
/// it.
fn same_kind(a: &ObjectKind, b: &ObjectKind) -> bool {
    match (a, b) {
        (ObjectKind::PlatformObject(a), ObjectKind::PlatformObject(b)) => a.brand() == b.brand(),
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// What is wrong with the clone of `census.instance`, which is `id`.
fn wrong_clone(vm: &mut Vm, id: ObjectId) -> Option<String> {
    match eval_str_on(vm, "census.cloned()").as_str() {
        "DataCloneError" => None,
        "cloned" => {
            let clone = object(vm, "census.clone").expect("the clone of an object is one");
            let (from, to) = (vm.inner.get_object(id), vm.inner.get_object(clone));
            (!same_kind(&from.kind, &to.kind)).then(|| "its clone is of another kind".to_owned())
        }
        error => Some(format!("its clone threw {error}")),
    }
}

fn is_ordinary(vm: &Vm, id: ObjectId) -> bool {
    matches!(vm.inner.get_object(id).kind, ObjectKind::Ordinary)
}

/// The constructors of ECMA-262 and the error classes of `WebAssembly`.
#[cfg(feature = "compat-webapi")]
pub(super) fn ecmascript_names() -> impl Iterator<Item = &'static str> {
    ECMASCRIPT.iter().map(|(name, _)| *name)
}

/// The names of the interfaces, and of ECMA-262, that the lists have.
fn recipe_of(name: &str) -> Option<Recipe> {
    let mut lists = INTERFACES.iter().chain(ECMASCRIPT);
    lists.find(|(listed, _)| *listed == name).map(|row| row.1)
}

#[derive(Default)]
struct Census {
    failures: Vec<String>,
    met: BTreeSet<String>,
    recipes: usize,
    no_instance: usize,
}

impl Census {
    fn constructors(&mut self, vm: &mut Vm, realm: Realm) {
        for index in 0..count(vm, "constructors") {
            let name = eval_str_on(vm, &format!("census.constructors[{index}][0]"));
            self.met.insert(name.clone());
            let Some(recipe) = recipe_of(&name) else {
                self.fail(realm, &name, "has no recipe");
                continue;
            };
            let id = match instance(vm, realm, recipe) {
                Ok(Some(id)) => id,
                Ok(None) => {
                    self.no_instance += 1;
                    continue;
                }
                Err(error) => {
                    self.fail(realm, &name, &error);
                    continue;
                }
            };
            self.recipes += 1;
            let is_instance =
                format!("String(census.instance instanceof census.constructors[{index}][1])");
            if eval_str_on(vm, &is_instance) != "true" {
                self.fail(
                    realm,
                    &name,
                    "the recipe gave an object of another interface",
                );
            }
            if is_ordinary(vm, id) && name != "Object" {
                self.fail(realm, &name, "an instance is Ordinary");
            }
            if let Some(wrong) = wrong_clone(vm, id) {
                self.fail(realm, &name, &wrong);
            }
        }
    }

    fn values(&mut self, vm: &mut Vm, realm: Realm) {
        for index in 0..count(vm, "values") {
            let path = eval_str_on(vm, &format!("census.values[{index}][0]"));
            let source = format!("census.instance = census.values[{index}][1]");
            let id = object(vm, &source).expect("the walk takes objects");
            if NAMESPACES.contains(&path.as_str()) {
                self.met.insert(path);
                continue;
            }
            if is_ordinary(vm, id) {
                self.fail(realm, &path, "the value is Ordinary");
            }
            if let Some(wrong) = wrong_clone(vm, id) {
                self.fail(realm, &path, &wrong);
            }
        }
    }

    fn fail(&mut self, realm: Realm, name: &str, what: &str) {
        self.failures.push(format!("{realm:?}: {name}: {what}"));
    }
}

fn count(vm: &mut Vm, list: &str) -> usize {
    let count = eval_str_on(vm, &format!("String(census.{list}.length)"));
    count.parse().unwrap()
}

#[test]
fn platform_object_census() {
    let mut census = Census::default();
    for realm in REALMS {
        in_realm(realm, |vm| {
            vm.eval("census.walk();").expect("the walk runs");
            println!(
                "{realm:?}: {} constructors, {} values, getters that threw: {}",
                count(vm, "constructors"),
                count(vm, "values"),
                eval_str_on(vm, "census.threw.join(' ')"),
            );
            census.constructors(vm, realm);
            census.values(vm, realm);
        });
    }
    let listed = INTERFACES.iter().chain(ECMASCRIPT).map(|row| row.0);
    for name in listed.chain(NAMESPACES.iter().copied()) {
        if !census.met.contains(name) {
            let failure = format!("{name}: listed, and in no realm");
            census.failures.push(failure);
        }
    }
    println!(
        "{} recipes, {} NoInstance entries",
        census.recipes, census.no_instance
    );
    assert!(
        census.failures.is_empty(),
        "{} failures:\n{}",
        census.failures.len(),
        census.failures.join("\n")
    );
}

/// The kinds that a walk asks about their own names are `TypedArray` and the
/// kinds with virtual names, over every object that the census makes.
#[test]
fn the_kinds_with_names_outside_storage() {
    let mut census = Census::default();
    let mut kinds = Vec::new();
    for realm in REALMS {
        in_realm(realm, |vm| {
            vm.eval("census.walk();").expect("the walk runs");
            census.constructors(vm, realm);
            census.values(vm, realm);
            for object in vm.inner.objects.iter().flatten() {
                let kind = &object.kind;
                let either =
                    matches!(kind, ObjectKind::TypedArray { .. }) || kind.has_virtual_names();
                assert_eq!(kind.answers_names_outside_storage(), either);
                let kind = std::mem::discriminant(kind);
                if !kinds.contains(&(kind, either)) {
                    kinds.push((kind, either));
                }
            }
        });
    }
    let asked = kinds.iter().filter(|(_, asked)| *asked).count();
    println!("{} kinds, {asked} with names outside storage", kinds.len());
    assert!(asked > 1 && asked < kinds.len());
}

#[test]
fn the_serializable_platform_interfaces() {
    let serializable: Vec<_> = PlatformInterface::ALL
        .iter()
        .filter(|&&interface| platform_body(interface).steps().is_some())
        .map(|interface| interface.name())
        .collect();
    assert_eq!(
        serializable,
        ["DOMException", "DOMRect", "DOMRectReadOnly", "ImageData"]
    );
}

/// What `platform_body` says of an interface is so of an instance.
#[test]
fn every_platform_interface_is_what_platform_body_says() {
    let mut failures = Vec::new();
    let (mut recipes, mut no_instance) = (0, 0);
    for &interface in PlatformInterface::ALL {
        let (realm, recipe) = recipes::of_interface(interface);
        in_realm(realm, |vm| {
            let wrong = match (instance(vm, realm, recipe), platform_body(interface)) {
                (Ok(None), PlatformBody::Abstract | PlatformBody::OwnKind(_)) => {
                    no_instance += 1;
                    return;
                }
                (Ok(None), PlatformBody::Generic(_)) => Some("has no instance".to_owned()),
                (Ok(Some(id)), body) => {
                    recipes += 1;
                    wrong_instance(vm, id, interface, &body)
                }
                (Err(error), _) => Some(error),
            };
            if let Some(wrong) = wrong {
                failures.push(format!("{}: {wrong}", interface.name()));
            }
        });
    }
    println!("{recipes} recipes, {no_instance} NoInstance entries");
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn wrong_instance(
    vm: &mut Vm,
    id: ObjectId,
    interface: PlatformInterface,
    body: &PlatformBody,
) -> Option<String> {
    let named = vm.inner.platform_interface(id);
    let (is_named, serializable) = match body {
        PlatformBody::Abstract => return Some("unexpected direct instance".to_owned()),
        PlatformBody::Generic(steps) => (named == Some(interface), steps.is_some()),
        PlatformBody::OwnKind(steps) => (named.is_none(), steps.is_some()),
    };
    if !is_named {
        return Some("an instance has another kind".to_owned());
    }
    let cloned = eval_str_on(vm, "census.cloned()");
    let expected = if serializable {
        "cloned"
    } else {
        "DataCloneError"
    };
    if cloned != expected {
        return Some(format!("structuredClone: {cloned}, not {expected}"));
    }
    if let Some(wrong) = wrong_clone(vm, id) {
        return Some(wrong);
    }
    let is_error = eval_str_on(vm, "String(Error.isError(census.instance))") == "true";
    (is_error != (interface == PlatformInterface::DOMException))
        .then(|| format!("Error.isError: {is_error}"))
}

/// The own properties of `census.instance`, by each way that enumerates them.
const VIEW: &str = r"
(() => {
    const o = census.instance, names = [];
    for (const name in o) names.push(name);
    return [names.join(), Object.keys(o).join(), Object.getOwnPropertyNames(o).join(),
        Object.keys({ ...o }).join(), JSON.stringify(o)].join('\n');
})()";

/// The kind changes nothing that script can enumerate: the same object answers
/// alike when it is `Ordinary`.
#[test]
fn a_platform_object_enumerates_as_an_ordinary_object() {
    for &interface in PlatformInterface::ALL {
        let (realm, recipe) = recipes::of_interface(interface);
        in_realm(realm, |vm| {
            let Some(id) = instance(vm, realm, recipe).unwrap() else {
                return;
            };
            let view = eval_str_on(vm, VIEW);
            println!("{}\n{view}", interface.name());
            vm.inner.get_object_mut(id).kind = ObjectKind::Ordinary;
            assert_eq!(view, eval_str_on(vm, VIEW), "{}", interface.name());
        });
    }
}
mod document_fragment_interface;
mod event_target;
mod node_interface;
mod shadow_root_interface;
