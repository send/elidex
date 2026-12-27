//! HTML §4.10.4 — the labels NodeList belongs to the control.
#![cfg(feature = "engine")]

use super::super::test_helpers::with_page;

fn hidden_round_trip(setup: &str, hide: &str) {
    with_page(|vm| {
        vm.eval(setup).unwrap();
        vm.eval("var held = i.labels; var before = held.length;")
            .unwrap();
        vm.eval(hide).unwrap();
        vm.eval(
            r"
            if (held.length !== 0 || i.labels !== null) throw Error('hidden');
            i.type = 'text';
            if (before !== 1 || held[0] !== l || held.length !== 1 || i.labels !== held)
                throw Error('restored');
        ",
        )
        .unwrap();
    });
}

const CREATED: &str = "var l=document.createElement('label'),i=document.createElement('input');l.append(i);el.append(l);";

#[test]
fn labels_type_attribute() {
    hidden_round_trip(CREATED, "i.setAttribute('type','hidden')");
}

#[test]
fn labels_type_idl() {
    hidden_round_trip(CREATED, "i.type='hidden'");
}

#[test]
fn labels_type_after_clone() {
    hidden_round_trip(
        "el.innerHTML='<label><input></label>';var l=el.firstChild.cloneNode(true),i=l.firstChild;",
        "i.type='hidden'",
    );
}

#[test]
fn labels_type_after_inner_html() {
    hidden_round_trip(
        "el.innerHTML='<label><input></label>';var l=el.firstChild,i=l.firstChild;",
        "i.setAttribute('type','hidden')",
    );
}

#[test]
fn labels_are_live_node_lists_on_all_seven_interfaces() {
    with_page(|vm| {
        vm.eval(r"
            for (var tag of ['button','input','meter','output','progress','select','textarea']) {
                var control=document.createElement(tag), list=control.labels;
                if (list !== control.labels || list.length !== 0 || typeof list.item !== 'function'
                    || typeof list.namedItem !== 'undefined') throw Error(tag+' list');
                var l=document.createElement('label');
                l.append(control);
                if (list.length !== 1 || list.item(0) !== l || list[0] !== l) throw Error(tag+' root');
                control.remove();
                if (list.length !== 0 || list.item(0) !== null) throw Error(tag+' detached');
            }
        ").unwrap();
    });
}

#[test]
fn labels_track_ids_order_and_tree_boundaries() {
    with_page(|vm| {
        vm.eval(
            r"
            el.innerHTML='<label for=x></label><label><input id=x></label><label for=x></label>';
            var a=el.firstChild,b=a.nextSibling,c=el.lastChild,i=b.firstChild,list=i.labels;
            if (list.length!==3 || list[0]!==a || list[1]!==b || list[2]!==c) throw Error('order');
            i.id='y';
            if (list.length!==1 || list[0]!==b) throw Error('id');
            c.htmlFor='y';
            if (list.length!==2 || list[1]!==c) throw Error('for');
            var block=document.createElement('span');block.id='y';el.prepend(block);
            if (list.length!==1 || list[0]!==b) throw Error('first match');
            block.remove(); el.prepend(c);
            if (list[0]!==c || list[1]!==b) throw Error('reorder');
            var host=document.createElement('div');el.append(host);
            var shadow=host.attachShadow({mode:'open'});shadow.append(b);
            if (list.length!==1 || list[0]!==b) throw Error('shadow');
            shadow.append(c);
            if (list.length!==2 || list[1]!==c) throw Error('shadow association');
        ",
        )
        .unwrap();
        vm.inner.collect_garbage();
        vm.eval("if(i.labels!==list) throw Error('identity')")
            .unwrap();
    });
}

#[test]
fn labels_expando_survives_gc_with_only_the_control_held() {
    with_page(|vm| {
        vm.eval("var i=document.createElement('input'); i.labels.marker=42; undefined;")
            .unwrap();
        vm.inner.collect_garbage();
        vm.eval("if(i.labels.marker!==42) throw Error('lost marker');")
            .unwrap();
    });
}

#[test]
fn labels_ignore_foreign_namesakes() {
    with_page(|vm| {
        vm.eval(
            r"
            el.innerHTML='<svg><label for=x></label></svg><input id=x>';
            if(el.lastChild.labels.length!==0) throw Error('foreign label');
        ",
        )
        .unwrap();
    });
}

#[test]
fn labels_skip_foreign_inputs_when_looking_for_a_descendant() {
    with_page(|vm| {
        vm.eval(
            r"
            el.innerHTML='<label><svg><input/></svg><input></label>';
            var l=el.firstChild,i=l.lastChild;
            if(l.control!==i || i.labels[0]!==l) throw Error('foreign input');
        ",
        )
        .unwrap();
    });
}
