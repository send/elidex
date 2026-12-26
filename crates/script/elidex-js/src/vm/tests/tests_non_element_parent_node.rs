//! DOM §4.2.4. NonElementParentNode uses the receiver's own descendants.
#![cfg(feature = "engine")]

use super::super::test_helpers::with_page;

#[test]
fn detached_fragment_uses_tree_order_and_ignores_empty_ids() {
    with_page(|vm| {
        vm.eval(r"
            var f=document.createDocumentFragment(), a=document.createElement('a'),
                b=document.createElement('b'), p=document.createElement('p');
            a.id=b.id='dup'; p.id=''; p.append(a); f.append(p,b);
            if(f.getElementById('dup')!==a || f.getElementById('')!==null) throw Error('first');
            f.prepend(b);
            if(f.getElementById({toString(){return 'dup'}})!==b) throw Error('reorder');
            el.append(f);
            if(f.getElementById('dup')!==null || document.getElementById('dup')!==b) throw Error('move');
            if(document.getElementById('')!==null || typeof p.getElementById!=='undefined') throw Error('id');
        ").unwrap();
    });
}

#[test]
fn shadow_root_excludes_host_and_nested_shadow_trees() {
    with_page(|vm| {
        vm.eval(r"
            el.id='host';
            var root=el.attachShadow({mode:'open'}), host=document.createElement('div'),
                inner=host.attachShadow({mode:'closed'}), a=document.createElement('a'),
                b=document.createElement('b');
            a.id=b.id='dup'; inner.append(a); root.append(host,b);
            if(root.getElementById('host')!==null || document.getElementById('dup')!==null) throw Error('outer');
            if(root.getElementById('dup')!==b || inner.getElementById('dup')!==a) throw Error('inner');
        ").unwrap();
    });
}

#[test]
fn fragment_checks_receiver_before_converting_the_required_id() {
    with_page(|vm| {
        vm.eval(
            r"
            var f=document.createDocumentFragment(), called=false, count=0;
            if(typeof f.getElementById!=='function') throw Error('missing');
            for(var bad of [el,document,{}]) {
                try { f.getElementById.call(bad,{toString(){called=true;return 'x'}}); }
                catch(e) { if(e instanceof TypeError) count++; }
            }
            try { f.getElementById(); } catch(e) { if(e instanceof TypeError) count++; }
            if(called || count!==4) throw Error('receiver');
        ",
        )
        .unwrap();
    });
}
