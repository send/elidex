#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use super::super::test_helpers::eval_str;
use super::tests_range::{bind, setup};

#[test]
fn e2_e5_find_first_and_replace_all() {
    let (mut vm, mut session, mut dom, doc) = setup();
    // SAFETY: the bound world lives through evaluation and is unbound here.
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    let result = eval_str(
        &mut vm,
        r"
        var p=document.createElement('p');
        document.appendChild(p);
        for (var i=0;i<10001;i++) p.prepend(document.createComment(''));
        var a=document.createElement('i'); a.id='first'; p.prepend(a);
        var found=document.getElementById('first')===a;
        p.innerHTML='<b></b>';
        String(found)+':'+p.childNodes.length;
    ",
    );
    vm.unbind();
    assert_eq!(result, "true:1");
}
