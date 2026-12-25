//! Today's clone beside the record, for the lines of
//! `docs/plans/2026-12-serialized-value-and-idb-storage.md` §4.7 and §5.1. It goes
//! away with `clone_value`.

#![allow(clippy::cast_precision_loss)]

use std::cell::Cell;
use std::hint::black_box;
use std::time::{Duration, Instant};

use super::super::super::value::{JsValue, ObjectKind, VmError};
use super::super::super::{Vm, VmInner};
use super::super::structured_clone::clone_value;
use super::structured_clone;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Form {
    Today,
    Record,
    /// `new RegExp(source, flags)` without the call: what the line of a RegExp is
    /// taken from.
    Compile,
    /// The first half of `Record`.
    Serialize,
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    /// 10 µs or more today: 1.05 times. Less: 0.10 µs more.
    BySize,
    /// `Form::Compile` and 0.10 µs.
    RegExp,
}

struct Shape {
    name: &'static str,
    /// Gives `v`. With `{n}` in it, it is run for each clone.
    source: &'static str,
    line: Line,
    /// Clones of one process that counts instructions.
    count: u32,
}

const fn shape(name: &'static str, count: u32, source: &'static str) -> Shape {
    Shape {
        name,
        source,
        line: Line::BySize,
        count,
    }
}

const SHAPES: [Shape; 19] = [
    shape(
        "array-100k",
        100,
        "var v = []; for (var i = 0; i < 100000; i++) { v.push(i); }",
    ),
    shape(
        "array-100k-holes",
        100,
        "var v = []; for (var i = 0; i < 100000; i++) { if (i % 10 !== 9) { v[i] = i; } }
         v.length = 100000;",
    ),
    shape(
        "strings-300",
        5000,
        "var v = {}; for (var i = 0; i < 300; i++) {
             v['property' + i] = ('value' + i + '-').padEnd(20 + i % 21, 'x');
         }",
    ),
    shape(
        "nested-1000",
        1000,
        "var v = {n: 0}; for (var i = 1; i < 1000; i++) { v = {n: v}; }",
    ),
    shape(
        "object-5",
        200_000,
        "var v = {a: 1, b: 'two', c: true, d: null, e: 5.5};",
    ),
    shape(
        "objects-10k",
        50,
        "var v = []; for (var i = 0; i < 10000; i++) { v.push({x: i, y: 'two'}); }",
    ),
    shape(
        "array-100k-object-first",
        100,
        "var v = [{}]; for (var i = 1; i < 100000; i++) { v.push(i); }",
    ),
    shape(
        "new-shape-5",
        20_000,
        "var v = Object.defineProperty({}, 'h{n}', {value: 0});
         v.a{n} = 1; v.b{n} = 'two'; v.c{n} = true; v.d{n} = null; v.e{n} = 5.5;",
    ),
    shape(
        "map-1000",
        2000,
        "var v = new Map(); for (var i = 0; i < 1000; i++) { v.set('key' + i, i); }",
    ),
    shape(
        "set-1000",
        2000,
        "var v = new Set(); for (var i = 0; i < 1000; i++) { v.add('entry' + i); }",
    ),
    shape("date", 200_000, "var v = new Date(86400000);"),
    shape(
        "type-error",
        200_000,
        "var v = new TypeError('message', {cause: 'cause'});",
    ),
    shape(
        "bigint-5",
        200_000,
        "var v = {a: 1n, b: -2n, c: 12345678901234567890n, d: 0n, e: 1n << 200n};",
    ),
    Shape {
        name: "regexp-10",
        source: "var v = /a(b|c)+d$/gi;",
        line: Line::RegExp,
        count: 100_000,
    },
    Shape {
        name: "regexp-1000",
        source: "var v = new RegExp('a(b|c)+d$'.repeat(111), 'gi');",
        line: Line::RegExp,
        count: 2000,
    },
    shape(
        "buffer-1mb",
        200,
        "var v = new Uint8Array(1048576).fill(7).buffer;",
    ),
    shape("uint8array-16", 200_000, "var v = new Uint8Array(16);"),
    shape("blob-1kb", 200_000, "var v = new Blob(['x'.repeat(1024)]);"),
    shape("blob-1mb", 200, "var v = new Blob(['x'.repeat(1048576)]);"),
];

fn run(vm: &mut VmInner, input: JsValue, form: Form) -> Result<JsValue, VmError> {
    match form {
        Form::Today => clone_value(vm, input),
        Form::Record => structured_clone(vm, input),
        Form::Serialize => {
            black_box(super::serialize::serialize(vm, input)?);
            Ok(JsValue::Undefined)
        }
        Form::Compile => {
            let JsValue::Object(id) = input else {
                panic!("not a RegExp")
            };
            let ObjectKind::RegExp { pattern, flags, .. } = vm.get_object(id).kind else {
                panic!("not a RegExp")
            };
            let compiled = vm.compile_regexp(vm.strings.get(pattern), vm.strings.get(flags))?;
            Ok(vm.new_regexp(pattern, flags, compiled, vm.regexp_prototype))
        }
    }
}

impl Shape {
    fn forms(&self) -> &'static [Form] {
        match self.line {
            Line::BySize => &[Form::Today, Form::Record, Form::Serialize],
            Line::RegExp => &[Form::Today, Form::Record, Form::Compile, Form::Serialize],
        }
    }

    /// The values that `count` clones read. One value is read by all, unless the
    /// shape asks for a new one each time.
    fn inputs(&self, vm: &mut Vm, made: &mut u32, count: u32) -> Vec<JsValue> {
        let own = self.source.contains("{n}");
        vm.eval("var kept = [];").unwrap();
        let values = (0..if own { count } else { 1 })
            .map(|_| {
                *made += 1;
                let source = self.source.replace("{n}", &made.to_string());
                vm.eval(&format!("{source} kept.push(v);")).unwrap();
                vm.get_global("v").unwrap()
            })
            .collect();
        vm.inner.gc_enabled = false;
        values
    }
}

/// The time of `reps` clones, each rooted and then dropped. The collection that
/// frees them is outside the timed part.
fn sample(vm: &mut VmInner, inputs: &[JsValue], form: Form, reps: u32) -> Duration {
    let mut inputs = inputs.iter().cycle();
    let start = Instant::now();
    for _ in 0..reps {
        let input = *inputs.next().unwrap();
        let out = run(vm, input, form).unwrap();
        let mut kept = vm.push_stack_scope();
        kept.stack.push(out);
        black_box(&kept.stack);
    }
    let elapsed = start.elapsed();
    vm.collect_garbage();
    elapsed
}

const ROUNDS: usize = 21;
const WARM_UP: usize = 3;

fn sort_and_median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

#[test]
#[ignore = "speed measurement; run in a release build with --nocapture"]
fn clone_speed() {
    let mut blob_1kb = 0.0;
    for shape in &SHAPES {
        let forms = shape.forms();
        let mut vm = Vm::new();
        let mut made = 0;
        let own = shape.source.contains("{n}");
        let input = shape.inputs(&mut vm, &mut made, 1);
        vm.inner.collect_garbage();
        let mut reps = 1;
        while !own && sample(&mut vm.inner, &input, Form::Today, reps) < Duration::from_millis(1) {
            reps *= 2;
        }
        if own {
            reps = 500;
        }
        let mut times = vec![Vec::new(); forms.len()];
        for round in 0..WARM_UP + ROUNDS {
            // Rotates which form goes first.
            for step in 0..forms.len() {
                let i = (round + step) % forms.len();
                let inputs = if own {
                    let inputs = shape.inputs(&mut vm, &mut made, reps);
                    vm.inner.collect_garbage();
                    inputs
                } else {
                    input.clone()
                };
                let elapsed = sample(&mut vm.inner, &inputs, forms[i], reps);
                if round >= WARM_UP {
                    times[i].push(elapsed.as_nanos() as f64 / f64::from(reps));
                }
            }
        }
        let medians: Vec<f64> = times.iter_mut().map(|t| sort_and_median(t)).collect();
        let limit = match shape.line {
            Line::RegExp => medians[2] + 100.0,
            Line::BySize if medians[0] >= 10_000.0 => medians[0] * 1.05,
            Line::BySize => medians[0] + 100.0,
        };
        let limit = match shape.name {
            "blob-1mb" => blob_1kb + 100.0,
            _ => limit,
        };
        if shape.name == "blob-1kb" {
            blob_1kb = medians[1];
        }
        for ((form, t), median) in forms.iter().zip(&times).zip(&medians) {
            println!(
                "TIME {} | {form:?} | {median:.0} ns | {:.3} | {:+.0} ns | min {:.0} max {:.0} | reps {reps}",
                shape.name,
                median / medians[0],
                median - medians[0],
                t[0],
                t[t.len() - 1],
            );
        }
        let verdict = if medians[1] <= limit {
            "within"
        } else {
            "PAST"
        };
        println!(
            "LINE {} | {:.0} of {limit:.0} ns | {verdict}",
            shape.name, medians[1]
        );
    }
}

thread_local! {
    static MESSAGES_BY_RECORD: Cell<bool> = const { Cell::new(false) };
}

/// Stands where `window.postMessage` calls `clone_value`.
pub(in super::super) fn message_clone(
    vm: &mut VmInner,
    input: JsValue,
) -> Result<JsValue, VmError> {
    if MESSAGES_BY_RECORD.get() {
        structured_clone(vm, input)
    } else {
        clone_value(vm, input)
    }
}

const MESSAGES: u32 = 10_000;

/// Runs `body` on a bound VM whose `send()` posts [`MESSAGES`] small objects to its
/// own window.
fn with_messages(body: impl FnOnce(&mut Vm)) {
    let mut vm = Vm::new();
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let document = dom.create_document_root();
    #[allow(unsafe_code)] // the binding every VM test uses
    unsafe {
        super::super::super::test_helpers::bind_vm(&mut vm, &mut session, &mut dom, document);
    }
    vm.eval(&format!(
        "globalThis.received = 0; globalThis.last = null;
         window.addEventListener('message', function (e) {{ received++; last = e.data; }});
         globalThis.small = {{a: 1, b: 'two', c: true, d: null, e: 5.5}};
         globalThis.send = function () {{
             received = 0;
             for (var i = 0; i < {MESSAGES}; i++) {{ window.postMessage(small, '*'); }}
         }};"
    ))
    .unwrap();
    body(&mut vm);
    vm.unbind();
}

/// One batch, from the first send to the last delivery: `eval` drains the tasks
/// before it returns.
fn send_batch(vm: &mut Vm, by_record: bool) -> Duration {
    MESSAGES_BY_RECORD.set(by_record);
    let start = Instant::now();
    vm.eval("send();").unwrap();
    let elapsed = start.elapsed();
    let arrived = vm
        .eval("received === 10000 && last !== small && Object.keys(last).join() === 'a,b,c,d,e';")
        .unwrap();
    assert!(matches!(arrived, JsValue::Boolean(true)), "{arrived:?}");
    elapsed
}

#[test]
#[ignore = "speed measurement; run in a release build with --nocapture"]
fn clone_speed_messages() {
    with_messages(|vm| {
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..WARM_UP + ROUNDS {
            for step in 0..2 {
                let i = (round + step) % 2;
                vm.inner.collect_garbage();
                let elapsed = send_batch(vm, i == 1);
                if round >= WARM_UP {
                    times[i].push(elapsed.as_nanos() as f64 / f64::from(MESSAGES));
                }
            }
        }
        let [today, record] = times.each_mut().map(|t| sort_and_median(t));
        for (form, median, t) in [("Today", today, &times[0]), ("Record", record, &times[1])] {
            println!(
                "TIME postMessage | {form} | {median:.0} ns | {:.3} | {:+.0} ns | min {:.0} max {:.0} | reps {MESSAGES}",
                median / today,
                median - today,
                t[0],
                t[ROUNDS - 1],
            );
        }
        let verdict = if record <= today * 1.05 {
            "within"
        } else {
            "PAST"
        };
        println!(
            "LINE postMessage | {record:.0} of {:.0} ns | {verdict}",
            today * 1.05
        );
    });
}

/// One form of one shape in a process of its own, for a counter of instructions.
/// `CLONE_SPEED_EMPTY=1` makes the values and clones none of them.
#[test]
#[ignore = "one process for each form and shape"]
fn clone_instructions() {
    let var = |name: &str| std::env::var(name).unwrap();
    let (name, form) = (var("CLONE_SPEED_SHAPE"), var("CLONE_SPEED_FORM"));
    let empty = var("CLONE_SPEED_EMPTY") == "1";
    let form = [Form::Today, Form::Record, Form::Compile, Form::Serialize]
        .into_iter()
        .find(|f| format!("{f:?}") == form)
        .unwrap();
    if name == "postMessage" {
        with_messages(|vm| {
            for _ in 0..if empty { 0 } else { 10 } {
                send_batch(vm, form == Form::Record);
            }
        });
        return;
    }
    let shape = SHAPES.iter().find(|shape| shape.name == name).unwrap();
    let mut vm = Vm::new();
    let inputs = shape.inputs(&mut vm, &mut 0, shape.count);
    if !empty {
        for &input in inputs.iter().cycle().take(shape.count as usize) {
            black_box(run(&mut vm.inner, input, form).unwrap());
        }
    }
    std::mem::forget(vm);
}
