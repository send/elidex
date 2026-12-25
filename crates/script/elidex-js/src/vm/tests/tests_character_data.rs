//! `CharacterData.prototype` tests — `data` / `length` accessors and
//! the `appendData` / `insertData` / `deleteData` / `replaceData` /
//! `substringData` methods, plus the prototype-chain invariant
//! that Text and Comment inherit these members.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::{bind_vm, eval_num, eval_str};
use super::super::value::JsValue;
use super::super::Vm;

fn setup() -> (Vm, SessionCore, EcsDom, elidex_ecs::Entity) {
    let vm = Vm::new();
    let session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    (vm, session, dom, doc)
}

// ---------------------------------------------------------------------------
// Accessors
// ---------------------------------------------------------------------------

#[test]
fn text_data_get_and_set() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('hello');")
        .unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "hello");
    vm.eval("t.data = 'updated';").unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "updated");
    vm.unbind();
}

#[test]
fn text_data_set_null_yields_empty_string() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.t = document.createTextNode('x');\n\
         t.data = null;",
    )
    .unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "");
    vm.unbind();
}

#[test]
fn comment_data_get_and_set() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.c = document.createComment('foo');")
        .unwrap();
    assert_eq!(eval_str(&mut vm, "c.data;"), "foo");
    vm.eval("c.data = 'bar';").unwrap();
    assert_eq!(eval_str(&mut vm, "c.data;"), "bar");
    vm.unbind();
}

#[test]
fn text_length_ascii() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('abcde');")
        .unwrap();
    assert_eq!(eval_num(&mut vm, "t.length;"), 5.0);
    vm.unbind();
}

#[test]
fn text_length_counts_utf16_code_units_for_emoji() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // 🎉 (U+1F389) encodes as a surrogate pair (2 UTF-16 units) per
    // spec; JS String `'🎉'.length === 2` — CharacterData.length must
    // match.
    vm.eval("globalThis.t = document.createTextNode('\\uD83C\\uDF89');")
        .unwrap();
    assert_eq!(eval_num(&mut vm, "t.length;"), 2.0);
    vm.unbind();
}

// ---------------------------------------------------------------------------
// Methods
// ---------------------------------------------------------------------------

#[test]
fn text_append_data() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('foo');")
        .unwrap();
    vm.eval("t.appendData('bar');").unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "foobar");
    vm.unbind();
}

#[test]
fn text_insert_data_at_offset() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('ab');")
        .unwrap();
    vm.eval("t.insertData(1, 'XYZ');").unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "aXYZb");
    vm.unbind();
}

#[test]
fn text_delete_data_removes_range() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('abcdef');")
        .unwrap();
    vm.eval("t.deleteData(1, 3);").unwrap(); // remove 'bcd'
    assert_eq!(eval_str(&mut vm, "t.data;"), "aef");
    vm.unbind();
}

#[test]
fn text_replace_data_substitutes() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('abcdef');")
        .unwrap();
    vm.eval("t.replaceData(1, 3, 'XY');").unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "aXYef");
    vm.unbind();
}

#[test]
fn text_substring_data_returns_slice() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('abcdef');")
        .unwrap();
    assert_eq!(eval_str(&mut vm, "t.substringData(1, 3);"), "bcd");
    vm.unbind();
}

// ---------------------------------------------------------------------------
// Edge cases
// ---------------------------------------------------------------------------

#[test]
fn text_insert_data_at_zero_is_prepend() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('z');")
        .unwrap();
    vm.eval("t.insertData(0, 'abc');").unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "abcz");
    vm.unbind();
}

#[test]
fn text_insert_data_at_length_is_append() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('abc');")
        .unwrap();
    vm.eval("t.insertData(3, 'XYZ');").unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "abcXYZ");
    vm.unbind();
}

#[test]
fn text_substring_data_preserves_high_surrogate() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('\\uD83C\\uDF89');")
        .unwrap();
    assert_eq!(
        eval_num(&mut vm, "t.substringData(0, 1).charCodeAt(0)"),
        55356.0
    );
    vm.unbind();
}

#[test]
fn text_delete_data_offset_exceeds_length_throws() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let threw = vm
        .eval(
            "var t = document.createTextNode('abc');\n\
             var err = null;\n\
             try { t.deleteData(10, 1); } catch (e) { err = e; }\n\
             err !== null;",
        )
        .unwrap();
    assert!(matches!(threw, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn character_data_method_on_non_character_data_receiver_throws() {
    // `CharacterData.prototype.appendData` is reachable via Function
    // .call on a non-Text/Comment receiver — browsers throw TypeError
    // (the spec's WebIDL brand check).  No-op-silently is the
    // anti-pattern we want to avoid.
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let threw = vm
        .eval(
            "var el = document.createElement('p');\n\
             var t = document.createTextNode('x');\n\
             var err = null;\n\
             try { t.appendData.call(el, 'bar'); } catch (e) { err = e; }\n\
             err !== null;",
        )
        .unwrap();
    assert!(matches!(threw, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn character_data_data_getter_on_wrong_receiver_throws() {
    // WebIDL brand check: invoking the `data` getter on an Element
    // wrapper (via Function.call) must throw TypeError, not return
    // the empty string silently.
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let threw = vm
        .eval(
            "var el = document.createElement('p');\n\
             var desc = Object.getOwnPropertyDescriptor(\n\
                 Object.getPrototypeOf(Object.getPrototypeOf(document.createTextNode('x'))), 'data');\n\
             var err = null;\n\
             try { desc.get.call(el); } catch (e) { err = e; }\n\
             err !== null;",
        )
        .unwrap();
    assert!(matches!(threw, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn character_data_data_setter_on_wrong_receiver_throws() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let threw = vm
        .eval(
            "var el = document.createElement('p');\n\
             var desc = Object.getOwnPropertyDescriptor(\n\
                 Object.getPrototypeOf(Object.getPrototypeOf(document.createTextNode('x'))), 'data');\n\
             var err = null;\n\
             try { desc.set.call(el, 'oops'); } catch (e) { err = e; }\n\
             err !== null;",
        )
        .unwrap();
    assert!(matches!(threw, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn character_data_length_getter_on_wrong_receiver_throws() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let threw = vm
        .eval(
            "var el = document.createElement('p');\n\
             var desc = Object.getOwnPropertyDescriptor(\n\
                 Object.getPrototypeOf(Object.getPrototypeOf(document.createTextNode('x'))), 'length');\n\
             var err = null;\n\
             try { desc.get.call(el); } catch (e) { err = e; }\n\
             err !== null;",
        )
        .unwrap();
    assert!(matches!(threw, JsValue::Boolean(true)));
    vm.unbind();
}

// ---------------------------------------------------------------------------
// Prototype chain
// ---------------------------------------------------------------------------

#[test]
fn text_is_instance_of_character_data_prototype() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // getPrototypeOf(text) — after C5 the immediate parent is
    // CharacterData.prototype (C5.5 inserts Text.prototype in
    // between).  We check the `data` method is found, which exercises
    // the prototype chain without depending on prototype identity.
    let JsValue::Boolean(b) = vm
        .eval(
            "var t = document.createTextNode('x');\n\
             typeof t.appendData === 'function';",
        )
        .unwrap()
    else {
        panic!()
    };
    assert!(b);
    vm.unbind();
}

// ---------------------------------------------------------------------------
// Text.prototype.splitText (PR4e C5.5)
// ---------------------------------------------------------------------------

#[test]
fn text_split_text_validates_receiver_arity_and_bounds() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "var p = document.createElement('p'), t = document.createTextNode('ab');
        p.appendChild(t); var r = document.createRange(); r.setStart(t, 1); r.collapse(true);
        var counter = {calls:0, records:0}, offset = {valueOf(){counter.calls++;return 1;}};
        var mo = new MutationObserver(records => { counter.records += records.length; });
        mo.observe(p, {childList:true,characterData:true,subtree:true});
        globalThis.caught = function(f) { try { f(); } catch(e) { return e; } return null; };
        Object.assign(globalThis,{p,t,r,mo,counter,offset});",
    )
    .unwrap();
    for check in [
        "caught(()=>t.splitText.call({},offset)) instanceof TypeError && counter.calls === 0",
        "caught(()=>t.splitText()) instanceof TypeError",
        "[3,-1].every(n=>{var e=caught(()=>t.splitText(n));return e instanceof DOMException && e.name==='IndexSizeError';})",
        "p.childNodes.length===1 && p.firstChild===t && t.data==='ab' && r.startContainer===t && r.startOffset===1 && r.endContainer===t && r.endOffset===1",
        "counter.records===0 && mo.takeRecords().length===0",
        "(()=>{var empty=document.createTextNode(''), tail=empty.splitText(0); return empty!==tail && empty.data==='' && tail.data==='';})()",
        "[undefined,NaN,Infinity,-Infinity,-0,2**32].every(n=>document.createTextNode('ab').splitText(n).data==='ab')",
        "t.splitText(1.9,offset).data==='b' && counter.calls===0",
    ] {
        assert_eq!(vm.eval(check).unwrap(), JsValue::Boolean(true), "{check}");
    }
    vm.unbind();
}

#[test]
fn text_split_text_records_follow_reentrant_conversion() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(r"
        var a=document.createElement('a'), b=document.createElement('b');
        var t=document.createTextNode('\uD800A\uDC00'); a.appendChild(t);
        var o=new MutationObserver(function(){}), opts={childList:true,subtree:true,characterData:true,characterDataOldValue:true};
        o.observe(a,opts); o.observe(b,opts); Object.assign(globalThis,{a,b,t,o,opts});
        var tail=t.splitText({valueOf(){b.appendChild(t);return 1;}}), rec=o.takeRecords();
        rec.length===4 && rec[0].target===a && rec[0].removedNodes[0]===t &&
            rec[1].target===b && rec[1].addedNodes[0]===t &&
            rec[2].type==='childList' && rec[2].target===b && rec[2].addedNodes[0]===tail &&
            tail===t.nextSibling && tail.parentNode===b &&
            rec[3].type==='characterData' && rec[3].target===t &&
            rec[3].oldValue.length===3 && rec[3].oldValue.charCodeAt(0)===0xd800 &&
            rec[3].oldValue.charCodeAt(1)===65 && rec[3].oldValue.charCodeAt(2)===0xdc00
    ").unwrap();
    assert_eq!(result, JsValue::Boolean(true));
    let thrown = vm.eval("var token={}, caught;
        try {t.splitText({valueOf(){a.appendChild(t);throw token;}});}catch(e){caught=e;}
        var move=o.takeRecords();
        caught===token && t.parentNode===a && move.length===2 && move[0].removedNodes[0]===t && move[1].addedNodes[0]===t").unwrap();
    assert_eq!(thrown, JsValue::Boolean(true));
    let shortened = vm
        .eval(
            "var err; try { t.splitText({valueOf(){t.data='';return 1;}}); } catch(e){err=e;}
        var changes=o.takeRecords(); err instanceof DOMException && err.name==='IndexSizeError' &&
        t.data==='' && changes.length===1 && changes[0].type==='characterData'",
        )
        .unwrap();
    assert_eq!(shortened, JsValue::Boolean(true));
    let orphan = vm.eval(r"var detached=document.createTextNode('\uD800A\uDC00');
        o.observe(detached,opts); var suffix=detached.splitText(3); var changes=o.takeRecords();
        var old=changes[0].oldValue;
        changes.length===1 && changes[0].type==='characterData' && changes[0].target===detached &&
        old.length===3 && old.charCodeAt(0)===0xd800 && old.charCodeAt(1)===65 && old.charCodeAt(2)===0xdc00 &&
        suffix!==detached && suffix.data==='' && suffix.parentNode===null").unwrap();
    assert_eq!(orphan, JsValue::Boolean(true));
    vm.unbind();
}

#[test]
fn text_interface_whole_text_and_character_data() {
    let (mut vm, mut session, mut dom, doc) = setup();
    let cdata = dom.create_text_with_owner("B", dom.node_document_for_new_nodes(doc));
    let pi = dom.create_document_fragment_ownerless_fixture();
    dom.world_mut()
        .insert_one(pi, elidex_ecs::NodeKind::ProcessingInstruction)
        .unwrap();
    dom.world_mut()
        .insert_one(cdata, elidex_ecs::NodeKind::CdataSection)
        .unwrap();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let wrapper = vm.inner.create_element_wrapper(cdata);
    vm.set_global("cdata", JsValue::Object(wrapper));
    let pi_wrapper = vm.inner.create_element_wrapper(pi);
    vm.set_global("pi", JsValue::Object(pi_wrapper));
    let result = vm.eval(r"
        var p=document.createElement('div'), t=document.createTextNode('A'),
            tail=document.createTextNode('C'), empty=document.createTextNode('');
        globalThis.throwsType = f => { try { f(); } catch(e) { return e instanceof TypeError; } return false; };
        var proto=Object.getPrototypeOf(t), tag=Object.getOwnPropertyDescriptor(proto,Symbol.toStringTag);
        var prop=Object.getOwnPropertyDescriptor(proto,'wholeText');
        var detached=cdata.wholeText==='B';
        [t,cdata,empty,tail].forEach(n=>p.appendChild(n));
        var obs=new MutationObserver(function(){});
        obs.observe(p,{subtree:true,characterData:true,characterDataOldValue:true});
        detached && Object.prototype.toString.call(cdata)==='[object CDATASection]' &&
          tag.value==='Text' && !tag.writable && !tag.enumerable && tag.configurable &&
          prop.set===undefined && prop.get.call(t)==='ABC' &&
          [t,cdata,empty,tail].every(n=>n.wholeText==='ABC') &&
          throwsType(()=>prop.get.call(document.createComment('x'))) && obs.takeRecords().length===0
    ").unwrap();
    assert_eq!(result, JsValue::Boolean(true));
    let boundaries = vm.eval(r"
        var host=document.createElement('div'), left=document.createTextNode('A'), right=document.createTextNode('B');
        host.appendChild(left); var root=host.attachShadow({mode:'open'});
        var inside=document.createTextNode('shadow'), slot=document.createElement('slot');
        root.appendChild(inside); root.appendChild(slot); host.appendChild(right);
        var light=left.wholeText==='AB' && right.wholeText==='AB' && inside.wholeText==='shadow';
        var stops=[document.createComment('ignored'),document.createElement('i'),pi].every(barrier=>{
            host.insertBefore(barrier,right); var ok=left.wholeText==='A' && right.wholeText==='B';
            host.removeChild(barrier); return ok;
        });
        host.insertBefore(pi,right);
        var obs=new MutationObserver(function(){}); obs.observe(host,{childList:true,subtree:true,characterData:true});
        var missing=false; try { pi.appendData('z'); } catch(e) { missing=e.name==='InvalidStateError'; }
        light && stops && missing && pi.previousSibling===left && pi.nextSibling===right &&
          obs.takeRecords().length===0
    ").unwrap();
    assert_eq!(boundaries, JsValue::Boolean(true));
    let borrowed = vm
        .eval(
            r"
        var canvas=document.createElement('canvas'), context=canvas.getContext('2d');
        var receiverCheck=throwsType(()=>cdata.appendData.call(context,'x'));
        var head=document.createTextNode('\uD83D'), pair=document.createElement('p');
        cdata.data='\uDE00'; pair.appendChild(head); pair.appendChild(cdata);
        var joined=cdata.wholeText;
        cdata.data='B';
        context!==null && receiverCheck && joined.length===2 &&
          joined.charCodeAt(0)===0xd83d && joined.charCodeAt(1)===0xde00
    ",
        )
        .unwrap();
    assert_eq!(borrowed, JsValue::Boolean(true));
    let result = vm.eval(r"
        var count=0, offset={valueOf(){count++;return 0;}};
        var obs=new MutationObserver(function(){});
        obs.observe(cdata,{characterData:true,characterDataOldValue:true});
        var rejected=[()=>cdata.appendData(),()=>cdata.insertData(offset),
          ()=>cdata.deleteData(offset),()=>cdata.substringData(offset),
          ()=>cdata.replaceData(offset,1),()=>cdata.insertData.call({},offset,'x')].every(throwsType);
        var clean=obs.takeRecords().length===0 && count===0 && cdata.data==='B';
        cdata.appendData(undefined); cdata.insertData(undefined,'x');
        cdata.deleteData(0,undefined); cdata.replaceData(undefined,1,'y');
        var before=cdata.data, part=cdata.substringData(0,undefined), len=cdata.length;
        cdata.data=null;
        var rec=obs.takeRecords();
        rejected && clean && before==='yBundefined' && part==='' && len===11 && cdata.data==='' &&
          rec.length===5 && rec.every(r=>r.target===cdata && r.type==='characterData') &&
          rec.map(r=>r.oldValue).join('|')===['B','Bundefined','xBundefined','xBundefined',before].join('|')
    ").unwrap();
    assert_eq!(result, JsValue::Boolean(true));
    vm.unbind();
    let retained = vm.eval(r"
        var n=0, arg={valueOf(){n++;return 1;},toString(){n++;return 'x';}};
        cdata.data=arg;
        cdata.data==='' && cdata.length===0 && cdata.substringData(arg,arg)==='' &&
          cdata.appendData(arg)===undefined && cdata.insertData(arg,arg)===undefined &&
          cdata.deleteData(arg,arg)===undefined && cdata.replaceData(arg,arg,arg)===undefined && n===0
    ").unwrap();
    assert_eq!(retained, JsValue::Boolean(true));
}

#[test]
fn unbound_character_data_rejects_retained_element() {
    let (mut vm, mut session, mut dom, doc) = setup();
    let cdata = dom.create_text_with_owner("x", dom.node_document_for_new_nodes(doc));
    dom.world_mut()
        .insert_one(cdata, elidex_ecs::NodeKind::CdataSection)
        .unwrap();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let wrapper = vm.inner.create_element_wrapper(cdata);
    vm.set_global("cdata", JsValue::Object(wrapper));
    vm.eval("globalThis.div=document.createElement('div'); globalThis.read=cdata.substringData;")
        .unwrap();
    vm.unbind();
    assert_eq!(eval_str(&mut vm, "read.call(cdata,0,1)"), "");
    let rejected = vm
        .eval("var error; try {read.call(div,0,1);} catch(e){error=e;} error instanceof TypeError")
        .unwrap();
    assert_eq!(rejected, JsValue::Boolean(true));
}

#[test]
fn text_split_text_cdata_returns_fresh_text_in_same_document() {
    let (mut vm, mut session, mut dom, doc) = setup();
    let cdata = dom.create_text_with_owner("😀", dom.node_document_for_new_nodes(doc));
    dom.world_mut()
        .insert_one(cdata, elidex_ecs::NodeKind::CdataSection)
        .unwrap();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let wrapper = vm.inner.create_element_wrapper(cdata);
    vm.set_global("cdata", JsValue::Object(wrapper));
    let result = vm
        .eval(
            "var p=document.createElement('p'); p.appendChild(cdata); var tail=cdata.splitText(1);
        cdata.textContent.length===1 && cdata.textContent.charCodeAt(0)===0xd83d &&
        tail.data.length===1 && tail.data.charCodeAt(0)===0xde00 && tail!==cdata &&
        tail.nodeType===3 && tail.ownerDocument===cdata.ownerDocument && tail===p.childNodes[1]",
        )
        .unwrap();
    assert_eq!(result, JsValue::Boolean(true));
    vm.unbind();
}

#[test]
fn text_split_text_mid_offset_returns_tail() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.p = document.createElement('p');")
        .unwrap();
    vm.eval("globalThis.t = document.createTextNode('hello world');")
        .unwrap();
    vm.eval("p.appendChild(t);").unwrap();
    vm.eval("globalThis.rest = t.splitText(5);").unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "hello");
    assert_eq!(eval_str(&mut vm, "rest.data;"), " world");
    // New text inserted as next sibling of original.
    assert_eq!(eval_num(&mut vm, "p.childNodes.length;"), 2.0);
    vm.unbind();
}

#[test]
fn text_split_text_at_zero_leaves_original_empty() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('😀');")
        .unwrap();
    vm.eval("globalThis.r = t.splitText(0);").unwrap();
    assert_eq!(eval_str(&mut vm, "t.data;"), "");
    assert_eq!(eval_num(&mut vm, "r.data.length"), 2.0);
    assert_eq!(eval_num(&mut vm, "r.data.charCodeAt(0)"), 55357.0);
    assert_eq!(eval_num(&mut vm, "r.data.charCodeAt(1)"), 56832.0);
    vm.unbind();
}

#[test]
fn text_split_text_at_length_returns_empty() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.t = document.createTextNode('😀');")
        .unwrap();
    vm.eval("globalThis.r = t.splitText(2);").unwrap();
    assert_eq!(eval_num(&mut vm, "t.data.length"), 2.0);
    assert_eq!(eval_num(&mut vm, "t.data.charCodeAt(0)"), 55357.0);
    assert_eq!(eval_num(&mut vm, "t.data.charCodeAt(1)"), 56832.0);
    assert_eq!(eval_str(&mut vm, "r.data;"), "");
    vm.unbind();
}

#[test]
fn text_split_text_preserves_both_surrogates() {
    // Splitting a Text node at a UTF-16 offset that bisects a
    // surrogate pair is spec-valid and must not panic in debug.
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.p = document.createElement('p');\n\
         globalThis.t = document.createTextNode('\\uD83C\\uDF89');\n\
         p.appendChild(t);\n\
         globalThis.r = t.splitText(1);",
    )
    .unwrap();
    assert_eq!(eval_num(&mut vm, "t.data.charCodeAt(0)"), 55356.0);
    assert_eq!(eval_num(&mut vm, "r.data.charCodeAt(0)"), 57225.0);
    vm.unbind();
}

#[test]
fn text_substring_data_negative_offset_wraps_via_to_uint32() {
    // WebIDL `unsigned long` conversion = ToUint32 (mod 2^32).  A
    // negative offset becomes 0xFFFFFFFF, which exceeds the data
    // length and raises RangeError.  Pre-R4 this used a naive
    // `to_number` + negative-check that raised BEFORE reaching the
    // range comparison, differing observably from browsers.
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let threw = vm
        .eval(
            "var t = document.createTextNode('abc');\n\
             var err = null;\n\
             try { t.substringData(-1, 1); } catch (e) { err = e; }\n\
             err !== null;",
        )
        .unwrap();
    assert!(
        matches!(threw, JsValue::Boolean(true)),
        "substringData(-1, 1) must throw after ToUint32 wrapping"
    );
    vm.unbind();
}

#[test]
fn text_split_text_beyond_length_throws() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let threw = vm
        .eval(
            "var t = document.createTextNode('abc');\n\
             var err = null;\n\
             try { t.splitText(100); } catch (e) { err = e; }\n\
             err !== null;",
        )
        .unwrap();
    assert!(matches!(threw, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn comment_inherits_character_data_members() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let JsValue::Boolean(b) = vm
        .eval(
            "var c = document.createComment('x');\n\
             typeof c.appendData === 'function' && typeof c.substringData === 'function';",
        )
        .unwrap()
    else {
        panic!()
    };
    assert!(b);
    vm.unbind();
}

#[test]
fn character_data_keeps_units_through_clone_splice_and_observation() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(r"
        globalThis.t = document.createTextNode('');
        globalThis.saved = null;
        globalThis.callback = new MutationObserver(function(rs) { if (saved === null) globalThis.saved = rs; });
        callback.observe(t, {characterData: true, characterDataOldValue: true});
        globalThis.hidden = null;
        const maskedCallback = new MutationObserver(function(rs) { if (hidden === null) globalThis.hidden = rs; });
        maskedCallback.observe(t, {characterData: true});
        const observed = new MutationObserver(() => {});
        const masked = new MutationObserver(() => {});
        observed.observe(t, {characterDataOldValue: true});
        masked.observe(t, {characterData: true});
        t.data = '\uD800A\uDC00';
        const copy = t.cloneNode().data;
        t.deleteData(1, 1);
        const pair = t.data;
        t.insertData(1, 'B');
        const r = observed.takeRecords(), m = masked.takeRecords();
        copy.charCodeAt(0) === 0xD800 && copy.charCodeAt(1) === 65 && copy.charCodeAt(2) === 0xDC00 &&
        copy === '\uD800A\uDC00' && pair === '\uD800\uDC00' &&
        t.data === '\uD800B\uDC00' && t.substringData(0,1) === '\uD800' &&
        r.length === 3 && r[0].oldValue === '' && r[1].oldValue === copy &&
        r[2].oldValue === pair && m.length === 3 &&
        m[0].oldValue === null && m[1].oldValue === null && m[2].oldValue === null
    ").unwrap();
    assert!(matches!(result, JsValue::Boolean(true)));
    vm.eval("t.data = 'later';").unwrap();
    let result = vm
        .eval(
            r"saved.length === 3 && saved[0].oldValue === '' &&
        saved[1].oldValue === '\uD800A\uDC00' && saved[2].oldValue === '\uD800\uDC00' &&
        hidden.length === 3 && hidden[0].oldValue === null && hidden[1].oldValue === null &&
        hidden[2].oldValue === null",
        )
        .unwrap();
    assert!(matches!(result, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn character_data_element_siblings_are_live_and_skip_non_elements() {
    let (mut vm, mut session, mut dom, doc) = setup();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm
        .eval(
            r"
        var p = document.createElement('div'), a = document.createElement('a');
        var b = document.createElement('b'), t = document.createTextNode('t');
        var c = document.createComment('c'), proto = Object.getPrototypeOf(c);
        p.append(a, t, c, b);
        var before = t.previousElementSibling === a && c.previousElementSibling === a
            && t.nextElementSibling === b && c.nextElementSibling === b;
        a.remove();
        b.remove();
        before && t.previousElementSibling === null && c.nextElementSibling === null
           && ['previousElementSibling','nextElementSibling'].every(k => {
               var d = Object.getOwnPropertyDescriptor(proto, k);
               return typeof d.get === 'function' && d.set === undefined
                  && d.enumerable && d.configurable && !t.hasOwnProperty(k);
           });
    ",
        )
        .unwrap();
    assert_eq!(result, JsValue::Boolean(true));
    vm.unbind();
}
