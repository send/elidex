//! The bytecode of a list of sources, pinned as text.
//!
//! `strict.txt` holds sources that are strict by the specification: each
//! starts with a Use Strict Directive (ECMA-262 §11.2.1), so every function
//! in its dump is strict code. `non_strict.txt` holds the same constructs
//! without the directive, and the `nested/` sources, in which a directive
//! makes one function of the source strict and not the others.
//!
//! `non_strict_legacy.txt` holds, of the sources of `non_strict.txt`, the
//! entries that differ when LegacySemantics is installed (`legacy.rs`); the
//! other two files are the code with nothing installed.
//!
//! `non_strict.txt` has strict code too: the functions that a `nested/`
//! directive covers, and the code of the classes in the `class/` sources and in
//! `class-in-function` (§11.2.2).
//!
//! Each entry is the source, the text of `disassemble_script` and the bytes of
//! every function, in the order the disassembler prints them. A function is
//! placed by the constant-pool indices that lead to it from the script.
//!
//! # Renewal
//!
//! `strict.txt` and `non_strict.txt` are compared in every build row,
//! `non_strict_legacy.txt` only with `engine` and `compat-webapi`.
//! `ELIDEX_RENEW_BYTECODE_PINS=1` writes the files of the build, and the tests
//! then fail. Who may renew what (`docs/plans/2026-12-vm-legacy-semantics.md`):
//! a core PR outside the LegacySemantics program that changes what the compiler
//! emits renews the files that change, with the diff in its review. A PR of
//! that program adds entries for new sources to `strict.txt` and
//! `non_strict.txt`, in a commit of its own, and changes none of them; in
//! `non_strict_legacy.txt` it changes only the sites it switches on, and none
//! in strict code.
//!
//! CI runs the tests with all features. The rows without `compat-webapi` are
//! run by hand for each PR of the program.

#[cfg(all(feature = "engine", feature = "compat-webapi"))]
mod legacy;
mod sources;

use std::fmt::Write as _;

use crate::bytecode::compiled::{CompiledFunction, CompiledScript, Constant, FunctionName};
use crate::bytecode::disasm::disassemble_script;
use crate::compiler::compile_script;
use crate::vm::CompileOptions;

use sources::{non_strict_sources, strict_sources, Source, DIRECTIVE};

const RENEW: &str = "ELIDEX_RENEW_BYTECODE_PINS";
const ENTRY: &str = "##### ";

/// One line of bytes per function, `func` first.
fn bytes_of(func: &CompiledFunction, place: &str, out: &mut String) {
    let _ = write!(out, "{place}:");
    for byte in &func.bytecode {
        let _ = write!(out, " {byte:02x}");
    }
    out.push('\n');
    for (i, constant) in func.constants.iter().enumerate() {
        if let Constant::Function(nested) = constant {
            let name = match &nested.name {
                FunctionName::Source(units) => String::from_utf16_lossy(units),
                FunctionName::Interned(_) => unreachable!("no VM has registered this code"),
            };
            bytes_of(nested, &format!("{place}/{i}:{name}"), out);
        }
    }
}

fn compiled(source: &Source, options: CompileOptions) -> CompiledScript {
    compile_script(&source.text, options)
        .unwrap_or_else(|e| panic!("{} does not compile: {e}", source.name))
}

fn entry(source: &Source, options: CompileOptions) -> String {
    let script = compiled(source, options);
    let mut out = format!(
        "{ENTRY}{}\n----- source\n{}\n----- disassembly\n{}----- bytes\n",
        source.name,
        source.text,
        disassemble_script(&script),
    );
    bytes_of(&script.top_level, "<script>", &mut out);
    out.push('\n');
    out
}

/// The entries of a pinned text, by name.
fn entries(text: &str) -> Vec<(&str, &str)> {
    let starts: Vec<usize> = text
        .match_indices(ENTRY)
        .map(|(at, _)| at)
        .filter(|&at| at == 0 || text.as_bytes()[at - 1] == b'\n')
        .collect();
    let ends = starts.iter().skip(1).copied().chain([text.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|(&start, end)| {
            let entry = &text[start..end];
            let name = entry.lines().next().unwrap_or_default();
            (&name[ENTRY.len()..], entry)
        })
        .collect()
}

/// The first line in which two texts differ.
fn first_difference(pinned: &str, actual: &str) -> String {
    let (mut old, mut new) = (pinned.lines(), actual.lines());
    loop {
        match (old.next(), new.next()) {
            (None, None) => return "the line endings differ".to_string(),
            (a, b) if a == b => {}
            (a, b) => return format!("pinned {a:?}, compiled {b:?}"),
        }
    }
}

/// The entries of `sources` compiled with nothing installed.
fn core_entries(sources: &[Source]) -> Vec<(&String, String)> {
    let core = |s| entry(s, CompileOptions::not_installed());
    sources.iter().map(|s| (&s.name, core(s))).collect()
}

/// Write `file` anew if the renewal asks for it, else compare.
fn check(file: &str, pinned: &str, actual: &[(&String, String)]) {
    if std::env::var(RENEW).is_ok_and(|v| v == "1") {
        let crate_dir = std::env::var_os("CARGO_MANIFEST_DIR")
            .expect("cargo / nextest set CARGO_MANIFEST_DIR at run time");
        let path = std::path::Path::new(&crate_dir)
            .join("src/compiler/bytecode_pins")
            .join(file);
        let whole: String = actual.iter().map(|(_, text)| text.as_str()).collect();
        std::fs::write(&path, whole).expect("write the pinned text");
        panic!("{RENEW}=1 renewed {file}: run again without it");
    }
    compare(file, pinned, actual);
}

/// Fail unless the entries of `pinned` are those of `actual`.
fn compare(file: &str, pinned: &str, actual: &[(&String, String)]) {
    let whole: String = actual.iter().map(|(_, text)| text.as_str()).collect();
    // A checkout may convert the line endings.
    let pinned = pinned.replace("\r\n", "\n");
    if pinned == whole {
        return;
    }
    let old = entries(&pinned);
    let mut report = String::new();
    for (name, text) in actual {
        match old.iter().find(|(n, _)| n == name) {
            None => {
                let _ = writeln!(report, "{name}: not in the file");
            }
            Some((_, was)) if was != text => {
                let _ = writeln!(report, "{name}: {}", first_difference(was, text));
            }
            Some(_) => {}
        }
    }
    for (name, _) in &old {
        if !actual.iter().any(|(n, _)| n.as_str() == *name) {
            let _ = writeln!(report, "{name}: pinned, but not among the compiled entries");
        }
    }
    panic!("{file} differs from what the compiler emits:\n{report}");
}

#[test]
fn strict_bytecode_is_as_pinned() {
    let sources = strict_sources();
    check(
        "strict.txt",
        include_str!("strict.txt"),
        &core_entries(&sources),
    );
}

#[test]
fn non_strict_bytecode_is_as_pinned() {
    check(
        "non_strict.txt",
        include_str!("non_strict.txt"),
        &core_entries(&non_strict_sources()),
    );
}

#[test]
fn each_corpus_is_what_it_says() {
    let strict = strict_sources();
    let non_strict = non_strict_sources();
    for source in &strict {
        assert!(source.text.starts_with(DIRECTIVE), "{}", source.name);
    }
    for source in &non_strict {
        assert_eq!(
            source.text.contains("use strict"),
            source.name.starts_with("nested/"),
            "{}",
            source.name
        );
    }
    for corpus in [&strict, &non_strict] {
        let mut names: Vec<_> = corpus.iter().map(|s| &s.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), corpus.len(), "a name is used twice");
    }
}
