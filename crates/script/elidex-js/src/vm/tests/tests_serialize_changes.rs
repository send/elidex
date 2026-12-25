//! One row for each result that replacing the serializer changes (the plan
//! `docs/plans/2026-12-serialized-value-and-idb-storage.md` §5.3, "Changed
//! results of S2a-1"), and the rows beside them that stay. The value without
//! end is read, never run.

#![cfg(feature = "engine")]

use super::super::natives_json::MAX_JSON_DEPTH;
use super::tests_indexeddb_common::with_vm;
use super::tests_serialize_results::{
    clone_script, row, run_out, run_rows, Changes, Expect, Path, Same, PRELUDE,
};
use super::tests_stack_guard::on_thread;

const STACK: usize = 8 * 1024 * 1024;

fn post_script(make: &str, check: &str) -> String {
    format!(
        "{PRELUDE}
         {make}
         window.addEventListener('message', (e) => {{ var c = e.data; out = String({check}); }});
         try {{ window.postMessage(v, '*'); }} catch (x) {{ out = 'throws ' + x.name; }}"
    )
}

#[test]
fn nesting_deeper_than_the_native_stack() {
    const NO_RECURSION: &str = "§4.5: the serializer has an explicit work stack";
    on_thread(STACK, || {
        let rows = || {
            [
                row(
                    "200,000 levels",
                    "var v = nest(200000, inArray, 1);",
                    "eq(unnest(c) === '200000 1')",
                    Changes {
                        today: "throws RangeError",
                        after: "equal",
                        why: NO_RECURSION,
                    },
                ),
                row(
                    "200,000 levels around a function",
                    "var v = nest(200000, inArray, function () {});",
                    "'cloned'",
                    Changes {
                        today: "throws RangeError",
                        after: "throws DataCloneError",
                        why: NO_RECURSION,
                    },
                ),
            ]
        };
        run_rows(&rows(), clone_script, Path::ALL);
        // `postMessage` and the writes of IndexedDB run today's clone until the
        // switch.
        run_rows(&rows(), post_script, Path::TODAY);
    });
}

#[test]
fn the_properties_of_a_cloned_error() {
    const MESSAGE: &str = "§2.7.7 steps 22.10-22.11";
    const NAME: &str = "§2.7.7 step 22 defines no `name`";
    run_rows(
        &[
            row(
                "attributes of message",
                "var v = new Error(); Object.defineProperty(v, 'message', \
                     {value: 'm', writable: false, enumerable: true, configurable: false});",
                "desc(c, 'message')",
                Changes {
                    today: "own -e-",
                    after: "own w-c",
                    why: MESSAGE,
                },
            ),
            row(
                "own name that is none of the seven",
                "var v = new Error('m'); v.name = 'CompileError';",
                "c.name",
                Changes {
                    today: "CompileError",
                    after: "Error",
                    why: "§2.7.4 step 18.2",
                },
            ),
            row(
                "enumerable own name among the six",
                "var v = new TypeError(); Object.defineProperty(v, 'name', \
                     {value: 'TypeError', writable: true, enumerable: true, configurable: true});",
                "'keys [' + Object.keys(c).join() + '], ' + desc(c, 'name')",
                Changes {
                    today: "keys [name], own wec",
                    after: "keys [], own w-c",
                    why: NAME,
                },
            ),
            row(
                "frozen own name among the six",
                "var v = Object.freeze(new TypeError());",
                "desc(c, 'name')",
                Changes {
                    today: "own ---",
                    after: "own w-c",
                    why: NAME,
                },
            ),
            row(
                "own name Error",
                "var v = new Error();",
                "desc(c, 'name')",
                Changes {
                    today: "own w-c",
                    after: "not own",
                    why: NAME,
                },
            ),
            row(
                "inherited name among the six",
                "class G extends TypeError { get name() { return 'TypeError'; } } \
                 var v = new G(); delete v.name;",
                "c.name",
                Changes {
                    today: "Error",
                    after: "TypeError",
                    why: "§2.7.4 steps 18.1-18.2",
                },
            ),
            row(
                "accessor name among the six",
                "var v = new Error(); Object.defineProperty(v, 'name', \
                     {get: () => 'TypeError', configurable: true});",
                "c.name",
                Changes {
                    today: "Error",
                    after: "TypeError",
                    why: "§2.7.4 steps 18.1-18.2",
                },
            ),
        ],
        clone_script,
        Path::ALL,
    );
}

/// Wasm code that a getter calls lengthens its memory after the buffer's bytes
/// were copied, and a view made then is longer than the copy.
#[test]
fn a_view_longer_than_the_bytes_copied_of_its_buffer() {
    run_rows(
        &[row(
            "view made after memory.grow in Wasm",
            // (memory 1) (export "m" memory) (export "g" (func (drop (memory.grow (i32.const 1)))))
            "var i = new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array([
                 0, 97, 115, 109, 1, 0, 0, 0, 1, 4, 1, 96, 0, 0, 3, 2, 1, 0, 5, 3, 1, 0, 1,
                 7, 9, 2, 1, 109, 2, 0, 1, 103, 0, 0, 10, 9, 1, 7, 0, 65, 1, 64, 0, 26, 11])));
             var b = i.exports.m.buffer;
             var v = [b, {get x() { i.exports.g(); return new Uint8Array(b); }}];",
            "c[0].byteLength + ' ' + c[1].x.length + ' ' + (c[1].x.buffer === c[0])",
            Changes {
                today: "65536 131072 true",
                after: "throws DataCloneError",
                why: "§2.7.4 step 15.1",
            },
        )],
        clone_script,
        Path::ALL,
    );
}

/// A record does not hold the matcher, so deserializing it compiles the source
/// again. The `RangeError` needs a record and the new deserializer; a clone
/// today copies the matcher.
#[test]
fn a_regexp_with_a_deeply_grouped_source() {
    run_rows(
        &[row(
            "100 groups",
            "var v = new RegExp('('.repeat(100) + 'a' + ')'.repeat(100));",
            "eq(c.source === v.source && c.exec('a').length === 101)",
            Same("equal"),
        )],
        clone_script,
        Path::ALL,
    );
}

#[derive(Clone, Copy)]
enum Write {
    Put,
    Add,
    /// `cursor.update` on the one record, which is this expression.
    Update(&'static str),
}

struct Stored {
    name: &'static str,
    /// The options of the object store.
    options: &'static str,
    /// Statements that define `v`.
    make: &'static str,
    write: Write,
    expect: Expect,
}

fn stored(
    name: &'static str,
    options: &'static str,
    make: &'static str,
    write: Write,
    expect: Expect,
) -> Stored {
    Stored {
        name,
        options,
        make,
        write,
        expect,
    }
}

fn write_script(row: &Stored) -> String {
    let Stored { options, make, .. } = row;
    let key = if options.contains("keyPath") {
        ""
    } else {
        ", 1"
    };
    let attempt = |call: String| {
        format!(
            "try {{
                 const r = {call};
                 r.onsuccess = () => {{ out = 'stored'; }};
                 r.onerror = (e) => {{ e.preventDefault(); out = 'request ' + r.error.name; }};
             }} catch (x) {{ out = x.name; }}"
        )
    };
    let body = match row.write {
        Write::Put => attempt(format!("s.put(v{key})")),
        Write::Add => attempt(format!("s.add(v{key})")),
        Write::Update(record) => format!(
            "s.put({record});
             const cursor = s.openCursor();
             cursor.onsuccess = () => {{ {} }};",
            attempt("cursor.result.update(v)".into())
        ),
    };
    format!(
        "{PRELUDE}
         {make}
         const open = indexedDB.open('db', 1);
         open.onupgradeneeded = () => {{ open.result.createObjectStore('s', {options}); }};
         open.onsuccess = () => {{
             const s = open.result.transaction('s', 'readwrite').objectStore('s');
             {body}
         }};"
    )
}

fn run_writes(rows: &[Stored]) {
    let mut bad = Vec::new();
    for row in rows {
        let got = with_vm(|vm| run_out(vm, &write_script(row)));
        let want = row.expect.asserted(Path::Today);
        if got != want {
            let note = row.expect.note();
            bad.push(format!("{}: got `{got}`, want `{want}`{note}", row.name));
        }
    }
    assert!(bad.is_empty(), "failed rows:\n{}", bad.join("\n"));
}

/// The three bands of `put` by depth: the cap of the JSON form, then the native
/// stack.
#[test]
fn put_by_depth() {
    on_thread(STACK, || {
        for (levels, want) in [
            (MAX_JSON_DEPTH, "stored"),
            (MAX_JSON_DEPTH + 1, "DataCloneError"),
            (200_000, "RangeError"),
        ] {
            let script = write_script(&stored(
                "",
                "{}",
                "var v = nest(LEVELS, inArray, 1);",
                Write::Put,
                Same(want),
            ))
            .replace("LEVELS", &levels.to_string());
            let got = with_vm(|vm| run_out(vm, &script));
            assert_eq!(got, want, "{levels} levels");
        }
    });
}

#[test]
fn writes_of_a_value_deeper_than_the_native_stack() {
    const MAPS: &str = "var v = nest(200000, (x) => new Map([[0, x]]), 1);";
    const NO_ID: &str = "var v = {d: nest(200000, inArray, 1)};";
    const BAD_ID: &str = "var v = {id: {}, d: nest(200000, inArray, 1)};";
    const OTHER_ID: &str = "var v = {id: 2, d: nest(200000, inArray, 1)};";
    const BY_ID: &str = "{keyPath: 'id'}";
    fn refused_by_json() -> Expect {
        Changes {
            today: "RangeError",
            after: "DataCloneError",
            why: "§5.3: the clone succeeds and the JSON form refuses the kind",
        }
    }
    fn refused_by_key() -> Expect {
        Changes {
            today: "RangeError",
            after: "DataError",
            why: "§5.3: the key check follows the clone and precedes the JSON refusal",
        }
    }
    on_thread(STACK, || {
        run_writes(&[
            stored(
                "put of 200,000 Maps",
                "{}",
                MAPS,
                Write::Put,
                refused_by_json(),
            ),
            stored(
                "add of 200,000 Maps",
                "{}",
                MAPS,
                Write::Add,
                refused_by_json(),
            ),
            stored(
                "update to 200,000 Maps",
                "{}",
                MAPS,
                Write::Update("1, 1"),
                refused_by_json(),
            ),
            stored(
                "put without the key",
                BY_ID,
                NO_ID,
                Write::Put,
                refused_by_key(),
            ),
            stored(
                "add without the key",
                BY_ID,
                NO_ID,
                Write::Add,
                refused_by_key(),
            ),
            stored(
                "put with an invalid key",
                BY_ID,
                BAD_ID,
                Write::Put,
                refused_by_key(),
            ),
            stored(
                "add with an invalid key",
                BY_ID,
                BAD_ID,
                Write::Add,
                refused_by_key(),
            ),
            stored(
                "update without the key",
                BY_ID,
                NO_ID,
                Write::Update("{id: 1}"),
                refused_by_key(),
            ),
            stored(
                "update with another key",
                BY_ID,
                OTHER_ID,
                Write::Update("{id: 1}"),
                refused_by_key(),
            ),
        ]);
    });
}

const BY_NAME: &str = "{keyPath: 'name'}";
const GENERATED: &str = "{keyPath: 'name', autoIncrement: true}";

#[test]
fn an_error_that_loses_its_own_name_under_the_key_path() {
    const OWN: &str = "var v = new Error('m'); v.name = 'CompileError';";
    fn loses_its_name() -> Expect {
        Changes {
            today: "DataCloneError",
            after: "DataError",
            why: "§5.3: the clone has no own `name`, and step 11 precedes the JSON refusal",
        }
    }
    let own_record = Write::Update("{name: 'CompileError'}");
    run_writes(&[
        stored("put, own name", BY_NAME, OWN, Write::Put, loses_its_name()),
        stored("add, own name", BY_NAME, OWN, Write::Add, loses_its_name()),
        stored(
            "update, own name",
            BY_NAME,
            OWN,
            own_record,
            loses_its_name(),
        ),
        stored(
            "put, own name at the end of the path",
            "{keyPath: 'w.name'}",
            "var e = new Error('m'); e.name = 'CompileError'; var v = {w: e};",
            Write::Put,
            loses_its_name(),
        ),
        stored(
            "put, own name, generator",
            GENERATED,
            OWN,
            Write::Put,
            Same("DataCloneError"),
        ),
        stored(
            "add, own name, generator",
            GENERATED,
            OWN,
            Write::Add,
            Same("DataCloneError"),
        ),
    ]);
}

#[test]
fn an_error_that_gains_a_name_under_the_key_path() {
    const INHERITED: &str = "class G extends TypeError { get name() { return 'TypeError'; } } \
                             var v = new G(); delete v.name;";
    const ACCESSOR: &str = "var v = new Error(); Object.defineProperty(v, 'name', \
                                {get: () => 'TypeError', configurable: true});";
    fn gains_a_name() -> Expect {
        Changes {
            today: "DataError",
            after: "DataCloneError",
            why: "§5.3: the key is found and the value refused",
        }
    }
    let six_record = Write::Update("{name: 'TypeError'}");
    run_writes(&[
        stored(
            "put, inherited name",
            BY_NAME,
            INHERITED,
            Write::Put,
            gains_a_name(),
        ),
        stored(
            "add, inherited name",
            BY_NAME,
            INHERITED,
            Write::Add,
            gains_a_name(),
        ),
        stored(
            "update, inherited name",
            BY_NAME,
            INHERITED,
            six_record,
            gains_a_name(),
        ),
        stored(
            "put, accessor name",
            BY_NAME,
            ACCESSOR,
            Write::Put,
            gains_a_name(),
        ),
        stored(
            "add, accessor name",
            BY_NAME,
            ACCESSOR,
            Write::Add,
            gains_a_name(),
        ),
        stored(
            "update, accessor name",
            BY_NAME,
            ACCESSOR,
            six_record,
            gains_a_name(),
        ),
        stored(
            "put, inherited name, generator",
            GENERATED,
            INHERITED,
            Write::Put,
            Same("DataCloneError"),
        ),
        stored(
            "add, accessor name, generator",
            GENERATED,
            ACCESSOR,
            Write::Add,
            Same("DataCloneError"),
        ),
    ]);
}
