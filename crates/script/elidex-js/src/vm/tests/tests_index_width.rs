//! Function-wide indices must survive a single maximum-size argument list.
use super::eval_bool;

#[test]
fn packed_arguments_can_contain_more_than_u16_max_call_sites() {
    let src = format!(
        "function g(){{return 1}} function f(){{return arguments.length}} f(g(g()),{}g())===65535;",
        "g(),".repeat(65_533)
    );
    assert!(eval_bool(&src));
}

#[test]
fn last_packed_argument_uses_its_own_constant() {
    let src = format!(
        "function run(f){{f(3n,4n);return f({}2n)}} run(function(){{return arguments[arguments.length-1]}})===2n;",
        "1n,".repeat(65_534)
    );
    assert!(eval_bool(&src));
}

#[test]
fn property_cache_index_and_following_instruction_stay_aligned() {
    let src = format!("let o={{x:1,y:2}}; {}o.y+1===3;", "o.x;".repeat(65_536));
    assert!(eval_bool(&src));
}

#[test]
fn template_piece_count_includes_both_quasis_and_values() {
    let src = format!("`{}x`.length===32769;", "${1}".repeat(32_768));
    assert!(eval_bool(&src));
}

#[test]
fn high_call_site_uses_its_own_cache_slot() {
    let mut vm = super::Vm::new();
    vm.eval(&format!("function g(){{}}{}", "g();".repeat(65_537)))
        .unwrap();
    let slots = vm
        .inner
        .compiled_functions
        .iter()
        .find(|f| f.call_ic_slots.len() == 65_537)
        .unwrap();
    assert!(slots.call_ic_slots[65_536].is_some());
}

#[test]
fn ordinary_and_rest_parameters_share_the_source_limit() {
    use crate::compiler::{compile_script, CompileErrorKind};
    use crate::vm::CompileOptions;
    use std::fmt::Write;
    let mut params = String::new();
    for i in 0..65_535 {
        write!(params, "p{i},").unwrap();
    }
    for tail in ["z", "...z"] {
        let source = format!("function f({params}{tail}){{}}");
        let err = compile_script(&source, CompileOptions::not_installed()).unwrap_err();
        assert_eq!(err.kind, CompileErrorKind::Syntax);
        assert!(err.message.contains("Too many parameters"), "{err}");
    }
}

pub(super) fn too_many_locals() -> String {
    use std::fmt::Write;
    let mut source = String::from("{ ");
    for prefix in ["a", "b"] {
        source.push_str("let ");
        for i in 0..32_768 {
            let end = if i == 32_767 { ';' } else { ',' };
            write!(source, "{prefix}{i}{end}").unwrap();
        }
    }
    source.push_str(" }");
    source
}

#[test]
fn local_limit_preserves_the_compiler_diagnostic() {
    let mut vm = super::Vm::new();
    let error = vm.eval(&too_many_locals()).unwrap_err();
    assert!(error.is_resource_limit());
    assert_eq!(&*error.message, "local slot count exceeds bytecode limit");
    assert!(error.to_string().starts_with("RangeError"));
}
