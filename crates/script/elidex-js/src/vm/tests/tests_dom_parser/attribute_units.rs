use super::{assert_true, bound_vm};

#[test]
fn recovered_attribute_creation_is_survives_removal_and_clone() {
    let (mut vm, _session, _dom) = bound_vm();
    assert_true(
        &mut vm,
        r#"
        function retained(value) {
            var host = document.createElement('div');
            host.innerHTML = '<button is="' + value + '"></button>';
            var el = host.firstChild;
            el.setAttribute('is', 'changed');
            if (el.outerHTML !== '<button is="changed"></button>') return false;
            el.removeAttribute('is');
            var copy = el.cloneNode(false);
            var expected = '<button is="' + value + '"></button>';
            return !el.hasAttribute('is') && !copy.hasAttribute('is') &&
                   el.outerHTML === expected && copy.outerHTML === expected;
        }
        var div = document.createElement('div');
        div.innerHTML = '<button></button><button is="x-\uD800&quot;&amp;"></button>';
        var absent = div.firstChild, quoted = div.lastChild;
        absent.setAttribute('is', 'later');
        absent.removeAttribute('is');
        quoted.removeAttribute('is');
        var escaped = '<button is="x-\uD800&quot;&amp;"></button>';
        absent.outerHTML === '<button></button>' && absent.cloneNode(false).outerHTML === absent.outerHTML &&
        quoted.outerHTML === escaped && quoted.cloneNode(false).outerHTML === escaped &&
        retained('x-\uFFFD') && retained('') && retained('x-\uD800') && retained('x-\uDC00');
    "#,
    );
    vm.unbind();
}

#[test]
fn recovered_attribute_inner_html_keeps_both_names_and_values() {
    let (mut vm, _session, _dom) = bound_vm();
    assert_true(
        &mut vm,
        r"
        var host = document.createElement('div');
        host.innerHTML = '<i a\uD800=1 a\uFFFD=2 title=\uDC00></i>';
        var el = host.firstChild;
        el.getAttribute('a\uD800') === '1' && el.getAttribute('a\uFFFD') === '2' &&
            el.getAttribute('title') === '\uDC00';
    ",
    );
    vm.unbind();
}

#[test]
fn recovered_attribute_markup_receivers_and_round_trip() {
    let (mut vm, _session, _dom) = bound_vm();
    assert_true(
        &mut vm,
        r"
        var h = 'a\uD800', r = 'a\uFFFD', l = 'a\uDC00';
        var source = '<i a\uFFFD=1 a\uDC00=2 A\uD800=\uDC00 a\uD800=4></i>';
        function values(el) {
            return el.getAttribute(r) === '1' && el.getAttribute(l) === '2' &&
                   el.getAttribute(h) === '\uDC00' && el.attributes.length === 3;
        }
        function check(root) {
            var el = root.querySelector('i'), names = el.getAttributeNames();
            var copy = document.createElement('div');
            copy.innerHTML = el.outerHTML;
            return names[0] === r && names[1] === l && names[2] === h &&
                   values(el) && values(el.cloneNode(false)) && values(copy.firstChild);
        }
        function exercise() {
            var div = document.createElement('div');
            div.setHTMLUnsafe(source);
            if (!check(div)) return false;
            var old = div.firstChild;
            old.outerHTML = source;
            if (old === div.firstChild || !check(div)) return false;
            var shadow = div.attachShadow({mode:'open'});
            shadow.innerHTML = source;
            if (!check(shadow)) return false;
            shadow.setHTMLUnsafe(source);
            if (!check(shadow)) return false;
            return check(new DOMParser().parseFromString('<body>' + source + '</body>', 'text/html'));
        }
        exercise();
    ",
    );
    vm.unbind();
}

#[test]
fn recovered_attribute_identity_and_mutation_order() {
    let (mut vm, _session, _dom) = bound_vm();
    assert_true(
        &mut vm,
        r"
        var host = document.createElement('div'), h = 'a\uD800', r = 'a\uFFFD';
        host.innerHTML = '<b></b>';
        var old = host.firstChild;
        var obs = new MutationObserver(function(){});
        obs.observe(host, {childList:true, subtree:true, attributes:true, attributeOldValue:true});
        host.innerHTML = '<i a\uD800=\uDC00 a\uFFFD=\uD800></i>';
        var el = host.firstChild, held = el.getAttributeNode(h), first = obs.takeRecords();
        el.setAttribute(h, 'updated');
        var ordered = el.getAttributeNames()[0] === h && held === el.attributes.item(0);
        el.removeAttribute(r);
        var edits = obs.takeRecords();
        first.length === 1 && first[0].type === 'childList' && first[0].target === host &&
        first[0].removedNodes[0] === old && first[0].addedNodes[0] === el &&
        ordered && held === el.getAttributeNode(h) && held.value === 'updated' &&
        edits.length === 2 && edits[0].attributeName === h && edits[0].oldValue === '\uDC00' &&
        edits[1].attributeName === r && edits[1].oldValue === '\uD800' && !el.hasAttribute(r);
    ",
    );
    vm.unbind();
}
