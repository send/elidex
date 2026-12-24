//! Source check: every field of `VmInner` and `HostData` that holds an
//! `ObjectId` or a `JsValue`, directly or inside another type, is read by the
//! collector's mark phase, or is listed in [`UNTRACED`] with the reason.
//!
//! The check reads source text.  It sees that the mark phase names a field, not
//! what it does with it, and it cannot see ids held in a type of another crate
//! or stored as a plain integer.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// Why the mark phase does not read a field.
#[derive(Clone, Copy)]
enum Why {
    /// A weak table: `gc/prune.rs` drops the rows of collected objects.
    Pruned(&'static str),
    Other(&'static str),
}
use Why::{Other, Pruned};

/// Fields the mark phase does not read, as `(struct, field, reason)`.
const UNTRACED: &[(&str, &str, Why)] = &[
    (
        "VmInner",
        "generator_yielded",
        Other("held from Op::Yield to the take in resume_generator, with no allocation between"),
    ),
    (
        "VmInner",
        "outstanding_rejections",
        Other("weak set, filtered in collect_garbage before the sweep"),
    ),
    (
        "VmInner",
        "named_node_map_states",
        Pruned("key is the wrapper"),
    ),
    ("VmInner", "attr_states", Pruned("key is the wrapper")),
    (
        "VmInner",
        "dom_exception_states",
        Pruned("key is the wrapper"),
    ),
    ("VmInner", "crypto_key_states", Pruned("key is the wrapper")),
    ("VmInner", "dom_rect_states", Pruned("key is the wrapper")),
    (
        "VmInner",
        "abort_listener_back_refs",
        Pruned("value is the signal"),
    ),
    (
        "VmInner",
        "vm_event_listeners",
        Pruned("key is the target; callbacks are in listener_store"),
    ),
    (
        "VmInner",
        "before_unload_return_values",
        Pruned("key is the event"),
    ),
    ("VmInner", "headers_states", Pruned("key is the wrapper")),
    ("VmInner", "body_data", Pruned("key is the wrapper")),
    ("VmInner", "disturbed", Pruned("member is the wrapper")),
    (
        "VmInner",
        "detached_buffers",
        Pruned("member is the buffer"),
    ),
    (
        "VmInner",
        "wasm_module_storage",
        Pruned("key is the wrapper"),
    ),
    (
        "VmInner",
        "wasm_table_storage",
        Pruned("key is the wrapper"),
    ),
    (
        "VmInner",
        "wasm_global_storage",
        Pruned("key is the wrapper"),
    ),
    ("VmInner", "blob_data", Pruned("key is the wrapper")),
    ("VmInner", "file_data", Pruned("key is the wrapper")),
    (
        "VmInner",
        "text_decoder_states",
        Pruned("key is the wrapper"),
    ),
    (
        "VmInner",
        "url_search_params_states",
        Pruned("key is the wrapper"),
    ),
    (
        "VmInner",
        "live_collection_states",
        Pruned("key is the wrapper"),
    ),
    (
        "VmInner",
        "idb_key_range_states",
        Pruned("key is the wrapper"),
    ),
    (
        "VmInner",
        "cache_handle_states",
        Pruned("key is the wrapper"),
    ),
    ("VmInner", "client_states", Pruned("key is the wrapper")),
    (
        "VmInner",
        "sw_registration_states",
        Pruned("key is the wrapper"),
    ),
    (
        "VmInner",
        "service_worker_states",
        Pruned("key is the wrapper"),
    ),
    (
        "VmInner",
        "fetch_abort_observers",
        Pruned("key is the signal"),
    ),
    (
        "VmInner",
        "fetch_signal_back_refs",
        Pruned("value is the signal"),
    ),
    (
        "HostData",
        "ws_conn_to_object",
        Pruned("value is the socket, kept by the keepalive arm"),
    ),
    (
        "HostData",
        "sse_conn_to_object",
        Pruned("value is the source, kept by the keepalive arm"),
    ),
    (
        "HostData",
        "ce_constructor_to_id",
        Other("reverse index of ce_constructors, which gc_root_object_ids reads"),
    ),
];

fn source_dir() -> PathBuf {
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR")
        .expect("the test runner sets CARGO_MANIFEST_DIR at run time");
    PathBuf::from(manifest).join("src")
}

fn strip_line_comments(source: &str) -> String {
    source
        .lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .collect::<Vec<_>>()
        .join("\n")
}

fn read_source(relative: &str) -> String {
    let path = source_dir().join(relative);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    strip_line_comments(&text)
}

/// Identifiers (and numbers) and single punctuation characters.
fn tokens(source: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut word = None;
    for (at, c) in source.char_indices() {
        if c.is_alphanumeric() || c == '_' {
            word.get_or_insert(at);
            continue;
        }
        if let Some(start) = word.take() {
            out.push(&source[start..at]);
        }
        if !c.is_whitespace() {
            out.push(&source[at..at + c.len_utf8()]);
        }
    }
    if let Some(start) = word {
        out.push(&source[start..]);
    }
    out
}

/// Index of the token closing the bracket opened just before `from`.
fn closing(tokens: &[&str], from: usize, open: &str, close: &str) -> usize {
    let mut depth = 1;
    for (at, &token) in tokens.iter().enumerate().skip(from) {
        if token == open {
            depth += 1;
        } else if token == close {
            depth -= 1;
            if depth == 0 {
                return at;
            }
        }
    }
    panic!("unclosed `{open}`");
}

/// Every `struct`, `enum` and `type` definition in `tokens`, as name and body.
fn definitions<'a>(tokens: &[&'a str]) -> Vec<(&'a str, Vec<&'a str>)> {
    let mut out = Vec::new();
    for at in 0..tokens.len().saturating_sub(2) {
        let keyword = tokens[at];
        let name = tokens[at + 1];
        if !matches!(keyword, "struct" | "enum" | "type")
            || !name.starts_with(|c: char| c.is_ascii_uppercase())
        {
            continue;
        }
        let mut next = at + 2;
        if tokens[next] == "<" {
            next = closing(tokens, next + 1, "<", ">") + 1;
        }
        let end = match (keyword, tokens[next]) {
            ("type", "=") => (next..tokens.len())
                .find(|&i| tokens[i] == ";")
                .expect("type alias end"),
            (_, "{") => closing(tokens, next + 1, "{", "}"),
            (_, "(") => closing(tokens, next + 1, "(", ")"),
            _ => continue,
        };
        out.push((name, tokens[next + 1..end].to_vec()));
    }
    out
}

/// Split a struct body into `(field, type)`.
fn fields<'a>(body: &[&'a str]) -> Vec<(&'a str, Vec<&'a str>)> {
    let mut parts = vec![Vec::new()];
    let mut depth = 0i32;
    let mut at = 0;
    while at < body.len() {
        let token = body[at];
        if token == "#" && body.get(at + 1) == Some(&"[") {
            at = closing(body, at + 2, "[", "]") + 1;
            continue;
        }
        match token {
            "<" | "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            ">" if at == 0 || body[at - 1] != "-" => depth -= 1,
            _ => {}
        }
        if token == "," && depth == 0 {
            parts.push(Vec::new());
        } else {
            parts.last_mut().expect("one part").push(token);
        }
        at += 1;
    }
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut name = 0;
            if part[name] == "pub" {
                name += 1;
                if part[name] == "(" {
                    name = closing(&part, name + 1, "(", ")") + 1;
                }
            }
            assert_eq!(part.get(name + 1), Some(&":"), "not a field: {part:?}");
            (part[name], part[name + 2..].to_vec())
        })
        .collect()
}

/// The sources of the runtime types: the VM and the bytecode it runs.
fn type_sources() -> Vec<String> {
    let mut pending = vec![source_dir().join("vm"), source_dir().join("bytecode")];
    let mut out = vec![read_source("engine.rs")];
    while let Some(path) = pending.pop() {
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        if name.starts_with("tests") {
            continue;
        }
        if path.is_dir() {
            for entry in std::fs::read_dir(&path).expect("source directory") {
                pending.push(entry.expect("directory entry").path());
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).expect("source file");
            out.push(strip_line_comments(&text));
        }
    }
    out
}

/// Whether `source` reads `.field`: not a method call, and not the filtering
/// of a weak set.
fn reads(source: &[&str], field: &str) -> bool {
    source.windows(2).enumerate().any(|(at, pair)| {
        pair == [".", field]
            && source.get(at + 2) != Some(&"(")
            && source.get(at + 2..at + 4) != Some(&[".", "retain"][..])
    })
}

#[test]
fn fields_holding_object_ids_are_traced() {
    let sources = type_sources();
    let tokenized: Vec<Vec<&str>> = sources.iter().map(|s| tokens(s)).collect();
    let defs: Vec<_> = tokenized.iter().flat_map(|t| definitions(t)).collect();

    // Names of the types that hold an id, to a fixed point.
    let mut carriers: HashSet<&str> = ["ObjectId", "JsValue"].into_iter().collect();
    loop {
        let found: Vec<&str> = defs
            .iter()
            .filter(|(name, body)| {
                !carriers.contains(name) && body.iter().any(|t| carriers.contains(t))
            })
            .map(|(name, _)| *name)
            .collect();
        if found.is_empty() {
            break;
        }
        carriers.extend(found);
    }

    let mut mark_files = vec![
        "vm/gc/collect.rs".to_owned(),
        "vm/gc/roots.rs".to_owned(),
        "vm/gc/keepalive.rs".to_owned(),
        "vm/gc/trace.rs".to_owned(),
    ];
    for entry in std::fs::read_dir(source_dir().join("vm/gc/trace")).expect("trace directory") {
        let name = entry.expect("directory entry").file_name();
        mark_files.push(format!("vm/gc/trace/{}", name.to_string_lossy()));
    }
    let mark: String = mark_files.iter().map(|f| read_source(f) + "\n").collect();
    let mark = tokens(&mark);
    let roots = read_source("vm/gc/collect.rs") + "\n" + &read_source("vm/gc/roots.rs");
    let roots = tokens(&roots);
    let host_roots = read_source("vm/host_data/engine_feature/object_roots.rs");
    let host_roots = tokens(&host_roots);
    let prune = read_source("vm/gc/prune.rs");
    let prune = tokens(&prune);

    let mut listed: HashMap<(&str, &str), Why> = UNTRACED
        .iter()
        .map(|&(owner, field, why)| ((owner, field), why))
        .collect();
    assert_eq!(listed.len(), UNTRACED.len(), "duplicate entry in UNTRACED");

    let mut failures = Vec::new();
    let mut single_ids = 0;
    let mut checked = HashMap::new();
    for owner in ["VmInner", "HostData"] {
        let (_, body) = defs
            .iter()
            .find(|(name, _)| *name == owner)
            .unwrap_or_else(|| panic!("struct {owner}"));
        for (field, ty) in fields(body) {
            if !ty.iter().any(|t| carriers.contains(t)) {
                continue;
            }
            *checked.entry(owner).or_insert(0) += 1;
            // A cached `ObjectId` (or an array of them) on the VM is a root,
            // read by name in the root set itself.
            let single = matches!(
                ty.as_slice(),
                ["Option", "<", .., "ObjectId", ">"] | ["[", "Option", "<", "ObjectId", ">", ..]
            );
            let traced = if owner == "HostData" {
                reads(&mark, field) || reads(&host_roots, field)
            } else if single {
                single_ids += 1;
                roots.windows(3).any(|w| w == ["self", ".", field])
            } else {
                reads(&mark, field)
            };
            match (traced, listed.remove(&(owner, field))) {
                (true, None) => {}
                (false, None) => failures.push(format!("{owner}::{field} is not traced")),
                (true, Some(_)) => failures.push(format!(
                    "{owner}::{field} is traced: remove it from UNTRACED"
                )),
                (false, Some(Pruned(reason))) => {
                    assert!(!reason.is_empty());
                    if !prune.windows(2).any(|w| w == [".", field]) {
                        failures.push(format!("{owner}::{field} is not pruned"));
                    }
                }
                (false, Some(Other(reason))) => assert!(!reason.is_empty()),
            }
        }
    }
    for (owner, field) in listed.into_keys() {
        failures.push(format!(
            "UNTRACED names {owner}::{field}, which is not a field holding an id"
        ));
    }
    failures.sort();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(single_ids >= 200, "only {single_ids} cached ids found");
    assert!(checked["HostData"] >= 15, "HostData: {checked:?}");
}
