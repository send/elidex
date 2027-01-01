//! `structuredClone` results over one value per kind. The results that the record
//! changed are in `tests_serialize_changes.rs`; the other cases of the algorithm
//! are in `tests_structured_clone.rs` and `tests_error_data.rs`.

#![cfg(feature = "engine")]

use super::super::host::serialized_value::test_seam::clone_through_bytes;
use super::super::value::JsValue;
use super::super::Vm;
use super::tests_indexeddb_common::with_vm;
use super::tests_stack_guard::on_thread;

/// What `structuredClone` runs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Path {
    /// The function of the page.
    Product,
    /// Through a record that is taken to its string-table form, to bytes and back.
    Bytes,
}

impl Path {
    pub(super) const ALL: &'static [Path] = &[Path::Product, Path::Bytes];
    pub(super) const PRODUCT: &'static [Path] = &[Path::Product];

    pub(super) fn install(self, vm: &mut Vm) {
        if self == Path::Bytes {
            let clone = vm
                .inner
                .create_native_function("structuredClone", |ctx, _, args| {
                    clone_through_bytes(ctx.vm, args[0])
                });
            vm.set_global("structuredClone", JsValue::Object(clone));
        }
    }
}

pub(super) struct Row {
    pub(super) name: &'static str,
    /// Statements that define `v`.
    pub(super) make: &'static str,
    /// An expression over `v` and the clone `c`; a promise is awaited.
    pub(super) check: &'static str,
    pub(super) expect: &'static str,
}

pub(super) fn row(
    name: &'static str,
    make: &'static str,
    check: &'static str,
    expect: &'static str,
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
            let want = row.expect;
            if got != want {
                let name = row.name;
                bad.push(format!("{name}, {path:?}: got `{got}`, want `{want}`"));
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
                "eq(c !== v && c instanceof Date && c.getTime() === 86400000)", "equal"),
            row("undefined", "var v = undefined;", "eq(c === undefined)", "equal"),
            row("{a: undefined}", "var v = {a: undefined};",
                "eq(own(c, 'a') && c.a === undefined)", "equal"),
            row("NaN", "var v = NaN;", "eq(Number.isNaN(c))", "equal"),
            row("Infinity", "var v = Infinity;", "eq(c === Infinity)", "equal"),
            row("1e400", "var v = 1e400;", "eq(c === Infinity)", "equal"),
            row("BigInt", "var v = 123456789012345678901234567890n;",
                "eq(c === v)", "equal"),
            row("Object(1n)", "var v = Object(1n);",
                "eq(c !== v && typeof c === 'object' && c.valueOf() === 1n)", "equal"),
            row("ArrayBuffer", "var v = new Uint8Array([1, 2, 3]).buffer;",
                "eq(c !== v && c instanceof ArrayBuffer && new Uint8Array(c).join() === '1,2,3')",
                "equal"),
            row("Uint8Array", "var v = new Uint8Array([1, 2, 3]);",
                "eq(c !== v && c instanceof Uint8Array && c.join() === '1,2,3' \
                    && c.buffer !== v.buffer)", "equal"),
            row("DataView", "var v = new DataView(new Uint8Array([1, 2, 3]).buffer, 1);",
                "eq(c !== v && c instanceof DataView && c.byteOffset === 1 && c.byteLength === 2 \
                    && c.getUint8(0) === 2)", "equal"),
            row("Blob", "var v = new Blob(['hi'], {type: 'a/b'});",
                "c.text().then((t) => eq(c !== v && c instanceof Blob && t === 'hi' \
                    && c.size === 2 && c.type === 'a/b'))", "equal"),
            row("File", "var v = new File(['hi'], 'f.txt', {type: 'a/b', lastModified: 7});",
                "c.text().then((t) => eq(c !== v && Object.getPrototypeOf(c) === File.prototype \
                    && t === 'hi' && c.size === 2 && c.type === 'a/b' && c.name === 'f.txt' \
                    && c.lastModified === 7))", "equal"),
            row("File, one in two places", "var f = new File([], 'f'); var v = {a: f, b: f};",
                "eq(c.a !== f && c.a === c.b)", "equal"),
            row("File, name with a lone surrogate", "var v = new File([], 'a\\ud800');",
                "eq(v.name === 'a\\ufffd' && c.name === v.name)", "equal"),
            row("File, time of 2^63", "var v = new File([], 'f', {lastModified: 2 ** 63});",
                "eq(c.lastModified === -(2 ** 63))", "equal"),
            row("File, time of 2^64", "var v = new File([], 'f', {lastModified: 2 ** 64});",
                "eq(Object.is(c.lastModified, 0))", "equal"),
            row("RegExp", "var v = /a(b)/gi;",
                "eq(c !== v && c instanceof RegExp && c.source === 'a(b)' && c.flags === 'gi' \
                    && c.exec('xAB')[1] === 'B')", "equal"),
            row("Error", "var v = new RangeError('m');",
                "eq(c !== v && c instanceof RangeError && c.name === 'RangeError' \
                    && c.message === 'm')", "equal"),
            row("cycle", "var v = {}; v.self = v;", "eq(c !== v && c.self === c)", "equal"),
            row("Array with a property", "var v = [1]; v.k = 5;",
                "eq(Array.isArray(c) && c.length === 1 && c[0] === 1 && c.k === 5)",
                "equal"),
            row("Map", "var v = new Map([[{k: 1}, 2]]);",
                "eq(c instanceof Map && c.size === 1 && [...c.keys()][0].k === 1 \
                    && [...c.values()][0] === 2)", "equal"),
            row("Set", "var v = new Set([1, 'a']);",
                "eq(c instanceof Set && [...c].join() === '1,a')", "equal"),
            row("{m: Map}", "var v = {m: new Map([[1, 2]])};",
                "eq(c.m instanceof Map && c.m.get(1) === 2)", "equal"),
            row("-0", "var v = -0;", "eq(Object.is(c, -0))", "equal"),
            row("hole", "var v = [1, , 3];",
                "eq(c.length === 3 && !(1 in c) && c[2] === 3)", "equal"),
            row("trailing hole", "var v = [1, , ];",
                "eq(c.length === 2 && c[0] === 1 && !(1 in c))", "equal"),
            row("shared reference", "var s = {}; var v = {x: s, y: s};",
                "eq(c.x === c.y && c.x !== v.x)", "equal"),
            row("new String", "var v = new String('s');",
                "eq(c !== v && typeof c === 'object' && c instanceof String \
                    && c.valueOf() === 's')", "equal"),
            row("new Number", "var v = new Number(1.5);",
                "eq(c !== v && typeof c === 'object' && c instanceof Number \
                    && c.valueOf() === 1.5)", "equal"),
            row("new Boolean(false)", "var v = new Boolean(false);",
                "eq(c !== v && typeof c === 'object' && c instanceof Boolean \
                    && c.valueOf() === false)", "equal"),
            row("unpaired surrogate value", r"var v = 'a\uD800';",
                r"eq(c === 'a\uD800' && c.charCodeAt(1) === 0xD800)", "equal"),
            row("unpaired surrogate property name", r"var v = {'\uDC00': 1};",
                r"eq(Object.keys(c)[0] === '\uDC00' && c['\uDC00'] === 1)", "equal"),
            row("__proto__ key", "var v = JSON.parse('{\"__proto__\": 1}');",
                "eq(own(c, '__proto__') && c.__proto__ === 1 \
                    && Object.getPrototypeOf(c) === Object.prototype)", "equal"),
            row("class instance", "class K { constructor() { this.a = 1; } m() {} } \
                    var v = new K();",
                "eq(Object.getPrototypeOf(c) === Object.prototype && c.a === 1 && !('m' in c))",
                "equal"),
            row("getter", "var v = {get g() { return 7; }};",
                "eq(desc(c, 'g') === 'own wec' && c.g === 7)", "equal"),
            row("0.1", "var v = 0.1;", "eq(c === 0.1)", "equal"),
            row("control", "var v = {a: [1, 'x', null, true]};",
                "eq(c !== v && JSON.stringify(c) === JSON.stringify(v))", "equal"),
            row("NaN with other bits",
                "var v = new Float64Array(new Uint8Array([1, 0, 0, 0, 0, 0, 0xf8, 0xff]).buffer)[0];",
                "eq(Number.isNaN(c))", "equal"),
            row("0n", "var v = 0n;", "eq(c === 0n)", "equal"),
            row("Object(0n)", "var v = Object(0n);",
                "eq(c !== v && typeof c === 'object' && c.valueOf() === 0n)", "equal"),
        ],
        clone_script,
        Path::ALL,
    );
}

/// The state that the steps of an interface write is in the clone, and nothing else
/// of the object. The rows of one interface's other values are in
/// `tests_serialize_platform.rs`.
#[test]
fn platform_objects_and_refused_values() {
    let mut rows = vec![
        row(
            "DOMException",
            "var v = new DOMException('m', 'NotFoundError');",
            "eq(c !== v && Object.getPrototypeOf(c) === DOMException.prototype \
                && Error.isError(c) && c.name === 'NotFoundError' && c.message === 'm' \
                && c.code === 8)",
            "equal",
        ),
        row(
            "DOMRect",
            "var v = new DOMRect(1, 2, 3, 4);",
            "eq(c !== v && Object.getPrototypeOf(c) === DOMRect.prototype \
                && [c.x, c.y, c.width, c.height].join() === '1,2,3,4')",
            "equal",
        ),
        row(
            "DOMRectReadOnly",
            "var v = new DOMRectReadOnly(1, 2, 3, 4);",
            "eq(c !== v && Object.getPrototypeOf(c) === DOMRectReadOnly.prototype \
                && [c.x, c.y, c.width, c.height].join() === '1,2,3,4')",
            "equal",
        ),
        row(
            "ImageData",
            "var v = new ImageData(2, 1); v.data.set([1, 2, 3, 4, 5, 6, 7, 8]);",
            "eq(c !== v && Object.getPrototypeOf(c) === ImageData.prototype \
                && c.width === 2 && c.height === 1 && c.data !== v.data \
                && c.data instanceof Uint8ClampedArray && c.data.join() === '1,2,3,4,5,6,7,8')",
            "equal",
        ),
    ];
    // The interfaces of `PlatformInterface` that are not serializable and that a page
    // reaches at once; the census has the others.
    for (name, make) in [
        (
            "ByteLengthQueuingStrategy",
            "var v = new ByteLengthQueuingStrategy({highWaterMark: 1});",
        ),
        (
            "CountQueuingStrategy",
            "var v = new CountQueuingStrategy({highWaterMark: 1});",
        ),
        (
            "FileList",
            "var i = document.createElement('input'); i.type = 'file'; var v = i.files;",
        ),
        ("History", "var v = history;"),
        ("Location", "var v = location;"),
        ("MimeTypeArray", "var v = navigator.mimeTypes;"),
        ("Navigator", "var v = navigator;"),
        ("Performance", "var v = performance;"),
        ("PluginArray", "var v = navigator.plugins;"),
        (
            "TextMetrics",
            "var v = document.createElement('canvas').getContext('2d').measureText('x');",
        ),
        ("function", "var v = function () {};"),
    ] {
        rows.push(row(name, make, "'cloned'", "throws DataCloneError"));
    }
    run_rows(&rows, clone_script, Path::ALL);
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
                    "equal",
                ),
                row(
                    "2,000 levels",
                    "var v = nest(2000, inArray, 1);",
                    "eq(unnest(c) === '2000 1')",
                    "equal",
                ),
            ],
            clone_script,
            Path::ALL,
        );
    });
}
