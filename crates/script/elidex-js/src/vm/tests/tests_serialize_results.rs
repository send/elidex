//! `structuredClone` results over one value per kind, fixed before the
//! serializer is replaced. The changed results are in
//! `tests_serialize_changes.rs`; the other cases of the algorithm are in
//! `tests_structured_clone.rs` and `tests_error_data.rs`.

#![cfg(feature = "engine")]

use super::super::host::serialized_value::{structured_clone, test_seam::clone_through_bytes};
use super::super::value::JsValue;
use super::super::{NativeFn, Vm};
use super::tests_indexeddb_common::with_vm;
use super::tests_stack_guard::on_thread;

/// Which clone `structuredClone` runs. It goes away with the first of them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Path {
    Today,
    /// Through a record.
    Record,
    /// Through a record that is taken to its string-table form, to bytes and back.
    Bytes,
}

impl Path {
    pub(super) const ALL: &'static [Path] = &[Path::Today, Path::Record, Path::Bytes];
    pub(super) const TODAY: &'static [Path] = &[Path::Today];

    pub(super) fn install(self, vm: &mut Vm) {
        let clone: NativeFn = match self {
            Path::Today => return,
            Path::Record => |ctx, _, args| structured_clone(ctx.vm, args[0]),
            Path::Bytes => |ctx, _, args| clone_through_bytes(ctx.vm, args[0]),
        };
        let clone = vm.inner.create_native_function("structuredClone", clone);
        vm.set_global("structuredClone", JsValue::Object(clone));
    }
}

pub(super) enum Expect {
    /// The result before and after the serializer is replaced.
    Same(&'static str),
    /// A result the replacement changes.
    Changes {
        today: &'static str,
        after: &'static str,
        why: &'static str,
    },
}

pub(super) use Expect::{Changes, Same};

impl Expect {
    pub(super) fn asserted(&self, path: Path) -> &'static str {
        match self {
            Same(expected) => expected,
            Changes { today, .. } if path == Path::Today => today,
            Changes { after, .. } => after,
        }
    }

    pub(super) fn note(&self) -> String {
        match self {
            Same(_) => String::new(),
            Changes { today, after, why } => {
                format!(" (changes from {today} to {after}: {why})")
            }
        }
    }
}

pub(super) struct Row {
    pub(super) name: &'static str,
    /// Statements that define `v`.
    pub(super) make: &'static str,
    /// An expression over `v` and the clone `c`; a promise is awaited.
    pub(super) check: &'static str,
    pub(super) expect: Expect,
}

pub(super) fn row(
    name: &'static str,
    make: &'static str,
    check: &'static str,
    expect: Expect,
) -> Row {
    Row {
        name,
        make,
        check,
        expect,
    }
}

pub(super) const PRELUDE: &str = r"
var out = 'not run';
function eq(b) { return b ? 'equal' : 'differs'; }
function own(o, k) { return Object.prototype.hasOwnProperty.call(o, k); }
function desc(o, k) {
    var d = Object.getOwnPropertyDescriptor(o, k);
    if (d === undefined) return 'not own';
    return 'own ' + (d.writable ? 'w' : '-') + (d.enumerable ? 'e' : '-')
        + (d.configurable ? 'c' : '-');
}
function nest(n, wrap, leaf) { var x = leaf; for (var i = 0; i < n; i++) x = wrap(x); return x; }
function inArray(x) { return [x]; }
// The levels of one-element Arrays, and what is inside them.
function unnest(x) {
    var n = 0;
    while (Array.isArray(x) && x.length === 1) { x = x[0]; n++; }
    return n + ' ' + String(x);
}
";

/// The string `out` once `source` and its tasks have run.
pub(super) fn run_out(vm: &mut Vm, source: &str) -> String {
    if let Err(error) = vm.eval(source) {
        return format!("script failed: {error:?}");
    }
    match vm.eval("String(out)") {
        Ok(JsValue::String(id)) => vm.get_string(id),
        other => format!("no out: {other:?}"),
    }
}

pub(super) fn clone_script(make: &str, check: &str) -> String {
    format!(
        "{PRELUDE}
         {make}
         var c, threw = false;
         try {{ c = structuredClone(v); }}
         catch (x) {{ threw = true; out = 'throws ' + x.name; }}
         if (!threw) {{
             Promise.resolve({check}).then(
                 (r) => {{ out = String(r); }}, (x) => {{ out = 'check rejected ' + x; }});
         }}"
    )
}

/// Runs every row on every path, each in a VM of its own, and reports all that
/// differ.
pub(super) fn run_rows(rows: &[Row], script: fn(&str, &str) -> String, paths: &[Path]) {
    let mut bad = Vec::new();
    for row in rows {
        for &path in paths {
            let got = with_vm(|vm| {
                path.install(vm);
                run_out(vm, &script(row.make, row.check))
            });
            let want = row.expect.asserted(path);
            if got != want {
                let (name, note) = (row.name, row.expect.note());
                bad.push(format!(
                    "{name}, {path:?}: got `{got}`, want `{want}`{note}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "failed rows:\n{}", bad.join("\n"));
}

#[test]
fn values_that_are_equal_after_a_clone() {
    run_rows(
        &[
            row("Date", "var v = new Date(86400000);",
                "eq(c !== v && c instanceof Date && c.getTime() === 86400000)", Same("equal")),
            row("undefined", "var v = undefined;", "eq(c === undefined)", Same("equal")),
            row("{a: undefined}", "var v = {a: undefined};",
                "eq(own(c, 'a') && c.a === undefined)", Same("equal")),
            row("NaN", "var v = NaN;", "eq(Number.isNaN(c))", Same("equal")),
            row("Infinity", "var v = Infinity;", "eq(c === Infinity)", Same("equal")),
            row("1e400", "var v = 1e400;", "eq(c === Infinity)", Same("equal")),
            row("BigInt", "var v = 123456789012345678901234567890n;",
                "eq(c === v)", Same("equal")),
            row("Object(1n)", "var v = Object(1n);",
                "eq(c !== v && typeof c === 'object' && c.valueOf() === 1n)", Same("equal")),
            row("ArrayBuffer", "var v = new Uint8Array([1, 2, 3]).buffer;",
                "eq(c !== v && c instanceof ArrayBuffer && new Uint8Array(c).join() === '1,2,3')",
                Same("equal")),
            row("Uint8Array", "var v = new Uint8Array([1, 2, 3]);",
                "eq(c !== v && c instanceof Uint8Array && c.join() === '1,2,3' \
                    && c.buffer !== v.buffer)", Same("equal")),
            row("DataView", "var v = new DataView(new Uint8Array([1, 2, 3]).buffer, 1);",
                "eq(c !== v && c instanceof DataView && c.byteOffset === 1 && c.byteLength === 2 \
                    && c.getUint8(0) === 2)", Same("equal")),
            row("Blob", "var v = new Blob(['hi'], {type: 'a/b'});",
                "c.text().then((t) => eq(c !== v && c instanceof Blob && t === 'hi' \
                    && c.size === 2 && c.type === 'a/b'))", Same("equal")),
            row("RegExp", "var v = /a(b)/gi;",
                "eq(c !== v && c instanceof RegExp && c.source === 'a(b)' && c.flags === 'gi' \
                    && c.exec('xAB')[1] === 'B')", Same("equal")),
            row("Error", "var v = new RangeError('m');",
                "eq(c !== v && c instanceof RangeError && c.name === 'RangeError' \
                    && c.message === 'm')", Same("equal")),
            row("cycle", "var v = {}; v.self = v;", "eq(c !== v && c.self === c)", Same("equal")),
            row("Array with a property", "var v = [1]; v.k = 5;",
                "eq(Array.isArray(c) && c.length === 1 && c[0] === 1 && c.k === 5)",
                Same("equal")),
            row("Map", "var v = new Map([[{k: 1}, 2]]);",
                "eq(c instanceof Map && c.size === 1 && [...c.keys()][0].k === 1 \
                    && [...c.values()][0] === 2)", Same("equal")),
            row("Set", "var v = new Set([1, 'a']);",
                "eq(c instanceof Set && [...c].join() === '1,a')", Same("equal")),
            row("{m: Map}", "var v = {m: new Map([[1, 2]])};",
                "eq(c.m instanceof Map && c.m.get(1) === 2)", Same("equal")),
            row("-0", "var v = -0;", "eq(Object.is(c, -0))", Same("equal")),
            row("hole", "var v = [1, , 3];",
                "eq(c.length === 3 && !(1 in c) && c[2] === 3)", Same("equal")),
            row("trailing hole", "var v = [1, , ];",
                "eq(c.length === 2 && c[0] === 1 && !(1 in c))", Same("equal")),
            row("shared reference", "var s = {}; var v = {x: s, y: s};",
                "eq(c.x === c.y && c.x !== v.x)", Same("equal")),
            row("new String", "var v = new String('s');",
                "eq(c !== v && typeof c === 'object' && c instanceof String \
                    && c.valueOf() === 's')", Same("equal")),
            row("new Number", "var v = new Number(1.5);",
                "eq(c !== v && typeof c === 'object' && c instanceof Number \
                    && c.valueOf() === 1.5)", Same("equal")),
            row("new Boolean(false)", "var v = new Boolean(false);",
                "eq(c !== v && typeof c === 'object' && c instanceof Boolean \
                    && c.valueOf() === false)", Same("equal")),
            row("unpaired surrogate value", r"var v = 'a\uD800';",
                r"eq(c === 'a\uD800' && c.charCodeAt(1) === 0xD800)", Same("equal")),
            row("unpaired surrogate property name", r"var v = {'\uDC00': 1};",
                r"eq(Object.keys(c)[0] === '\uDC00' && c['\uDC00'] === 1)", Same("equal")),
            row("__proto__ key", "var v = JSON.parse('{\"__proto__\": 1}');",
                "eq(own(c, '__proto__') && c.__proto__ === 1 \
                    && Object.getPrototypeOf(c) === Object.prototype)", Same("equal")),
            row("class instance", "class K { constructor() { this.a = 1; } m() {} } \
                    var v = new K();",
                "eq(Object.getPrototypeOf(c) === Object.prototype && c.a === 1 && !('m' in c))",
                Same("equal")),
            row("getter", "var v = {get g() { return 7; }};",
                "eq(desc(c, 'g') === 'own wec' && c.g === 7)", Same("equal")),
            row("0.1", "var v = 0.1;", "eq(c === 0.1)", Same("equal")),
            row("control", "var v = {a: [1, 'x', null, true]};",
                "eq(c !== v && JSON.stringify(c) === JSON.stringify(v))", Same("equal")),
            row("NaN with other bits",
                "var v = new Float64Array(new Uint8Array([1, 0, 0, 0, 0, 0, 0xf8, 0xff]).buffer)[0];",
                "eq(Number.isNaN(c))", Same("equal")),
            row("0n", "var v = 0n;", "eq(c === 0n)", Same("equal")),
            row("Object(0n)", "var v = Object(0n);",
                "eq(c !== v && typeof c === 'object' && c.valueOf() === 0n)", Same("equal")),
        ],
        clone_script,
        Path::ALL,
    );
}

#[test]
fn platform_objects_and_refused_values() {
    let shape = "(Object.getPrototypeOf(c) === Object.prototype ? 'plain object' : 'other')";
    run_rows(
        &[
            row(
                "DOMException",
                "var v = new DOMException('m', 'DataError');",
                shape,
                Same("plain object"),
            ),
            row(
                "DOMRect",
                "var v = new DOMRect(1, 2, 3, 4);",
                shape,
                Same("plain object"),
            ),
            row(
                "ImageData",
                "var v = new ImageData(2, 2);",
                shape,
                Same("plain object"),
            ),
            row(
                "File",
                "var v = new File(['a'], 'f');",
                "'cloned'",
                Same("throws DataCloneError"),
            ),
            row(
                "function",
                "var v = function () {};",
                "'cloned'",
                Same("throws DataCloneError"),
            ),
        ],
        clone_script,
        Path::ALL,
    );
}

/// The levels run on a thread of one size, so that the result does not depend
/// on the test runner.
#[test]
fn values_of_some_depth() {
    on_thread(8 * 1024 * 1024, || {
        run_rows(
            &[
                row(
                    "200 levels",
                    "var v = nest(200, inArray, 1);",
                    "eq(unnest(c) === '200 1')",
                    Same("equal"),
                ),
                row(
                    "2,000 levels",
                    "var v = nest(2000, inArray, 1);",
                    "eq(unnest(c) === '2000 1')",
                    Changes {
                        today: "throws RangeError",
                        after: "equal",
                        why: "§4.5: the serializer has an explicit work stack",
                    },
                ),
            ],
            clone_script,
            Path::ALL,
        );
    });
}
