//! CSS Text 3 §8.1 through CSSOM and the next style pass.
use super::test_support::{build_test_content_state, eval};

#[test]
fn text_indent_cssom_round_trip() {
    let (mut state, _browser) =
        build_test_content_state("<!doctype html><div id=x></div>", "div{font-size:20px}");
    eval(
        &mut state.pipeline,
        r"
        var x=document.getElementById('x');
        if (!CSS.supports('text-indent','each-line 1em hanging') ||
            CSS.supports('text-indent','hanging hanging 1em')) throw Error('grammar');
        x.style.setProperty('text-indent','each-line 1em hanging');
        if (x.style.getPropertyValue('text-indent') !== '1em hanging each-line') throw Error('specified');
    ",
    );
    state.page_changed();
    eval(
        &mut state.pipeline,
        r"
        if (getComputedStyle(x).getPropertyValue('text-indent') !== '20px hanging each-line') throw Error('computed');
    ",
    );
}
