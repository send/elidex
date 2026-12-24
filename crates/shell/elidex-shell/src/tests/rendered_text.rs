//! HTML §3.2.7 across the VM, DOM and screen layout.
use super::build_pipeline_interactive;

fn check(html: &str, css: &str, script: &str) {
    let mut page = build_pipeline_interactive(html, css);
    let result = page.eval_script(&format!(
        "var box=document.getElementById('box'); function eq(a,b){{if(a!==b) throw Error(a+' != '+b)}}\n{script}"
    ));
    assert!(result.error.is_none(), "{script}: {:?}", result.error);
}

#[test]
fn read_updates_styles_and_preserves_only_required_breaks() {
    check(
        "<div id=box><p>A</p><div></div><p>B<br><br>C</p><span>D</span></div>",
        "p,div{display:block}span{display:none}",
        r"
        eq(box.innerText,'A\n\nB\n\nC');
        box.style.display='none';
        eq(box.outerText,'ABCD');
        box.style.display='block';
        box.style.textTransform='lowercase';
        eq(box.outerText,'a\n\nb\n\nc');
        ",
    );
}

#[test]
fn soft_wrap_and_inline_read_use_the_surrounding_context() {
    check(
        "<div id=box>a<span> b </span>c</div>",
        "#box{width:2px}",
        r"
        eq(box.innerText,'a b c');
        eq(box.firstElementChild.innerText,' b ');
        box.style.width='300px';
        eq(box.outerText,'a b c');
        ",
    );
}

#[test]
fn inner_text_creates_owned_nodes_and_handles_crlf_as_one_break() {
    check(
        "<div id=box>old</div>",
        "",
        r"
        box.innerText='a\r\nb\rc\n\n';
        eq(box.innerHTML,'a<br>b<br>c<br><br>');
        eq(box.innerText,'a\nb\nc\n\n');
        eq(box.lastChild.ownerDocument,document);
        box.innerText='';
        eq(box.firstChild,null);
        box.innerText=null;
        eq(box.firstChild,null);
        box.innerText=undefined;
        eq(box.textContent,'undefined');
        box.innerText='\uD800';
        eq(box.textContent.charCodeAt(0),0xD800);
    ",
    );
}

#[test]
fn outer_text_merges_both_edges_in_order_and_retains_an_empty_text() {
    check(
        "<div id=box>L<i></i>R</div>",
        "",
        r"
        var left=box.firstChild, old=box.firstElementChild;
        old.outerText='M';
        eq(box.firstChild,left);
        eq(left.data,'LMR');
        eq(left.nextSibling,null);
        var name='';
        try { old.outerText='bad' } catch(e) { name=e.name }
        eq(name,'NoModificationAllowedError');
        box.innerHTML='<i></i>';
        box.firstChild.outerText=null;
        eq(box.firstChild.nodeType,3);
        eq(box.firstChild.data,'');
        box.innerHTML='<i></i>';
        box.firstChild.outerText=undefined;
        eq(box.textContent,'undefined');
        box.innerHTML='L<i></i>R';
        box.firstElementChild.outerText='a\nb';
        eq(box.innerHTML,'La<br>bR');
        eq(box.childNodes.length,3);
    ",
    );
}

#[test]
fn html_receiver_check_precedes_coercion() {
    check(
        "<div id=box></div><svg id=other></svg><math id=math></math>",
        "",
        r"
        var other=document.getElementById('other'), called=false;
        eq(other.innerText,undefined);
        eq(document.getElementById('math').outerText,undefined);
        var all=document.querySelectorAll('*');
        for(var i=0;i<all.length;i++){ void all[i].innerText; void all[i].outerText; }
        var descriptor=Object.getOwnPropertyDescriptor(HTMLElement.prototype,'innerText');
        var bad=false;
        try { descriptor.get.call(other) } catch(e) { bad=e instanceof TypeError }
        eq(bad,true);
        var setter=Object.getOwnPropertyDescriptor(HTMLElement.prototype,'outerText').set;
        var failed=false;
        try { setter.call(other,{toString(){called=true;return 'x'}}) }
        catch(e) { failed=e instanceof TypeError }
        eq(failed,true);
        eq(called,false);
    ",
    );
}

#[test]
fn known_deviation_inner_text_lone_surrogate() {
    // #11-inner-text-lone-surrogate. The inline collector currently
    // converts Text to scalar values before applying CSS transforms.
    check(
        "<div id=box></div>",
        "",
        r"
        box.textContent='\uD800';
        eq(box.innerText.charCodeAt(0),0xFFFD);
    ",
    );
}

#[test]
fn detached_inner_text_keeps_the_tail_after_ten_thousand_breaks() {
    check(
        "<div id=box></div>",
        "",
        r"
        var detached=document.createElement('div');
        detached.innerText='\n'.repeat(10000)+'Z';
        eq(detached.innerText,'Z');
        ",
    );
}

#[test]
fn known_deviation_outer_text_loses_first_merge_notification() {
    // #11-mutation-record-observers-resolved-late. DOM §4.3.2 requires
    // five records. The first merged Text has been detached at drain time.
    check(
        "<div id=box>L<i></i>R</div>",
        "",
        r"
        var o=new MutationObserver(()=>{});
        o.observe(box,{subtree:true,childList:true,characterData:true,characterDataOldValue:true});
        box.children[0].outerText='M';
        var records=o.takeRecords();
        eq(records.length,4);
        eq(records[0].type,'childList');
        eq(records[1].type,'childList');
        eq(records[2].type,'characterData');
        eq(records[2].oldValue,'L');
        eq(records[3].type,'childList');
        eq(box.textContent,'LMR');
        ",
    );
}
