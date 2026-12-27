//! A page script that is not strict assigns to a name that nothing declares
//! (ECMA-262 §6.2.5.6 PutValue step 2) and calls what it made from a timer,
//! which shows the text of the page.
use super::*;

/// A page whose text is at opacity 0 until `body` has the class `ready`.
fn page(body_class: &str, text: &str, script: &str) -> String {
    format!(
        "<!DOCTYPE html><html class=\"js-enabled\"><head><meta charset=\"utf-8\"><style>\
         body{{font-size:20px}}.loc{{color:rgb(200,0,1)}}.js-enabled .loc{{opacity:0}}\
         .ready .loc{{opacity:1}}</style></head><body id=b{body_class}><div>\
         <span class=\"loc\">{text}</span></div>{script}</body></html>"
    )
}

/// The pipeline of `html` once its timers have run and it is rendered again.
fn settled(html: &str) -> PipelineResult {
    let mut result = build_pipeline_interactive(html, "");
    result.drain_timers();
    re_render(&mut result);
    result
}

fn painted(result: &PipelineResult) -> String {
    format!("{:?}", result.display_list)
}

/// The script reaches its timer: the class and the text are in the DOM, and the
/// display list is that of the page written with the class.
fn shows_the_text(declaration: &str) {
    let result = settled(&page(
        "",
        "Harbor",
        &format!(
            "<script>{declaration}show={{done:false,go:function(){{if(!show.done){{show.done=true;\
             document.body.className+=' ready'}}}}}};setTimeout(show.go,0)</script>"
        ),
    ));

    let body = find_by_id(&result, "body", "b").expect("should find body#b");
    let class = result
        .dom
        .world()
        .get::<&elidex_ecs::Attributes>(body)
        .unwrap()
        .get("class")
        .and_then(|v| v.as_scalar())
        .map(str::to_owned);
    assert_eq!(class.as_deref(), Some(" ready"));
    let span = result.dom.query_by_tag("span")[0];
    assert_eq!(result.dom.child_text_content(span), "Harbor");

    let shown = painted(&settled(&page(" class=ready", "Harbor", "")));
    assert_eq!(painted(&result), shown);
    assert_ne!(painted(&result), painted(&settled(&page("", "Harbor", ""))));
    // The text is what the display list holds.
    assert_ne!(shown, painted(&settled(&page(" class=ready", "", ""))));
}

#[test]
fn an_undeclared_assignment_lets_the_script_go_on() {
    shows_the_text("");
}

#[test]
fn a_var_of_the_name_does_the_same() {
    shows_the_text("var ");
}
