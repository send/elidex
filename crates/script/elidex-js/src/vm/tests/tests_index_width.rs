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
