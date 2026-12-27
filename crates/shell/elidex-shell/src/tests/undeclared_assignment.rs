//! A page script that is not strict assigns to a name that nothing declares
//! (ECMA-262 §6.2.5.6 PutValue step 2) and calls what it made from a timer.
use super::*;

/// The class of `body` after the page's script and its timer.
fn class_after(declaration: &str) -> Option<String> {
    let mut result = build_pipeline_interactive(
        &format!(
            "<body id=b><script>\
             {declaration}show={{done:false,go:function(){{if(!show.done){{show.done=true;\
             document.body.className+=' ready'}}}}}};setTimeout(show.go,0)\
             </script></body>"
        ),
        "",
    );
    result.drain_timers();
    let body = find_by_id(&result, "body", "b").expect("should find body#b");
    let attributes = result
        .dom
        .world()
        .get::<&elidex_ecs::Attributes>(body)
        .unwrap();
    attributes
        .get("class")
        .and_then(|v| v.as_scalar())
        .map(str::to_owned)
}

#[test]
fn an_undeclared_assignment_lets_the_script_go_on() {
    assert_eq!(class_after("").as_deref(), Some(" ready"));
}

#[test]
fn a_var_of_the_name_does_the_same() {
    assert_eq!(class_after("var ").as_deref(), Some(" ready"));
}
