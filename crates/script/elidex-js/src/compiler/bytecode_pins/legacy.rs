//! The pins of a build with LegacySemantics, compiled with it installed.

use super::{check, compare, compiled, entries, entry, non_strict_sources, strict_sources};
use super::{CompileOptions, CompiledFunction, Constant, Source};
use crate::bytecode::opcode::Op;

/// Strict code is the same whatever is installed. This test never renews
/// `strict.txt`.
#[test]
fn strict_bytecode_does_not_depend_on_the_options() {
    let sources = strict_sources();
    let installed = |s| entry(s, CompileOptions::installed());
    let actual: Vec<_> = sources.iter().map(|s| (&s.name, installed(s))).collect();
    compare("strict.txt", include_str!("strict.txt"), &actual);
}

/// The bytecode of `func` and of the functions in it.
fn functions<'a>(func: &'a CompiledFunction, out: &mut Vec<&'a [u8]>) {
    out.push(&func.bytecode);
    for constant in &func.constants {
        if let Constant::Function(nested) = constant {
            functions(nested, out);
        }
    }
}

/// The only bytes that installing LegacySemantics changes are those of the
/// store instruction.
fn only_the_store_differs(source: &Source) {
    let core = compiled(source, CompileOptions::not_installed());
    let legacy = compiled(source, CompileOptions::installed());
    let (mut before, mut after) = (Vec::new(), Vec::new());
    functions(&core.top_level, &mut before);
    functions(&legacy.top_level, &mut after);
    assert_eq!(before.len(), after.len(), "{}", source.name);
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(before.len(), after.len(), "{}", source.name);
        for (&old, &new) in before.iter().zip(*after) {
            if old != new {
                assert_eq!(
                    (old, new),
                    (Op::SetGlobalRef.to_byte(), Op::LegacySetGlobalRef.to_byte()),
                    "{}",
                    source.name
                );
            }
        }
    }
}

/// Each entry is as in `non_strict.txt`, or it is in `non_strict_legacy.txt`
/// and is as there.
#[test]
fn legacy_semantics_changes_the_pinned_sites_only() {
    let core = include_str!("non_strict.txt").replace("\r\n", "\n");
    let core = entries(&core);
    let sources = non_strict_sources();
    let mut changed = Vec::new();
    for source in &sources {
        let actual = entry(source, CompileOptions::installed());
        if core
            .iter()
            .any(|&(name, was)| name == source.name && was == actual)
        {
            continue;
        }
        only_the_store_differs(source);
        changed.push((&source.name, actual));
    }
    check(
        "non_strict_legacy.txt",
        include_str!("non_strict_legacy.txt"),
        &changed,
    );
}
