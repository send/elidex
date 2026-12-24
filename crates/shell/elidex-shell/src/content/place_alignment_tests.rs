use super::test_support::{build_test_content_state, eval};

#[test]
fn place_cssom_reads_both_axes() {
    let (mut state, _browser) = build_test_content_state("<!doctype html><div id=x></div>", "");
    eval(
        &mut state.pipeline,
        r"
        var x = document.getElementById('x');
        var s = x.style;
        function check(actual, expected) {
            if (actual !== expected) throw Error(actual + ' expected ' + expected);
        }
        s.placeItems = 'center';
        check(s.alignItems,'center');
        check(s.justifyItems,'center');
        check(s.placeItems,'center');
        s.justifyItems = 'end';
        check(s.placeItems,'center end');
        s.placeContent = 'last baseline';
        check(s.justifyContent,'start');
        check(s.placeContent,'last baseline');
        s.setProperty('place-self','start end','important');
        check(s.placeSelf,'start end');
        check(s.getPropertyPriority('justify-self'),'important');
        s.alignSelf = 'center';
        check(s.placeSelf,'');
        s.placeItems = 'initial';
        check(s.placeItems,'initial');
        s.removeProperty('place-items');
        check(s.alignItems,'');
        check(s.justifyItems,'');
    ",
    );
}
