//! CSS Text 3 §8.1 through CSSOM and the next style pass.
use super::test_support::{build_test_content_state, eval};

#[test]
fn text_indent_cssom_round_trip() {
    let (mut state, _browser) = build_test_content_state(
        "<!doctype html><div id=x>Text</div>",
        "div{font-size:20px;font-family:Arial, Liberation Sans, DejaVu Sans, Noto Sans}",
    );
    let start = |p: &crate::PipelineResult| {
        p.display_list
            .grouped_items()
            .find_map(|(item, _)| match item {
                elidex_render::DisplayItem::Text { glyphs, .. } => {
                    glyphs.first().map(|g| g.position.x)
                }
                _ => None,
            })
            .expect("painted text")
    };
    let before = start(&state.pipeline);
    eval(
        &mut state.pipeline,
        r"
        var x=document.getElementById('x');
        if (!CSS.supports('text-indent','each-line 1em hanging') ||
            CSS.supports('text-indent','hanging hanging 1em')) throw Error('grammar');
        x.style.setProperty('text-indent','each-line 1em');
        if (x.style.getPropertyValue('text-indent') !== '1em each-line') throw Error('specified');
    ",
    );
    state.update_documents();
    assert!((start(&state.pipeline) - before - 20.).abs() < 0.01);
    eval(
        &mut state.pipeline,
        r"
        if (getComputedStyle(x).getPropertyValue('text-indent') !== '20px each-line') throw Error('computed');
    ",
    );
}
