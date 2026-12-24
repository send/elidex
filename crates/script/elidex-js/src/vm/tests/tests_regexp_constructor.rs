use super::super::{value::JsValue, Vm};
use super::eval_bool;

#[test]
fn constructor_and_species_descriptors() {
    assert!(eval_bool(
        r"
        const R = RegExp, p = R.prototype;
        const desc = Object.getOwnPropertyDescriptor;
        const fixed = desc(R,'prototype'), ctor = desc(p,'constructor');
        const len = desc(R,'length'), species = desc(R, Symbol.species);
        const r = new R(), index = desc(r,'lastIndex');
        R.name === 'RegExp' && len.value === 2 && len.configurable && !len.writable && !len.enumerable &&
        fixed.value === p && !fixed.configurable && !fixed.enumerable && !fixed.writable &&
        ctor.value === R && ctor.writable && ctor.configurable && !ctor.enumerable &&
        /x/.constructor === R && R[Symbol.species] === R && species.get.call(p) === p &&
        species.configurable && !species.enumerable && species.set === undefined &&
        r instanceof R && r.source === '(?:)' && r.flags === '' &&
        index.value === 0 && index.writable && !index.configurable && !index.enumerable
        "
    ));
}

#[test]
fn call_identity_and_internal_copy() {
    assert!(eval_bool(
        r"
        const R = RegExp, r = /x/ig;
        globalThis.RegExp = null;
        r.lastIndex = 2;
        for (const k of ['source','flags']) Object.defineProperty(r,k,{get(){throw 1}});
        const same = R(r) === r && R(r,undefined) === r;
        const copy = new R(r), explicit = R(r,'');
        r.constructor = null;
        const other = R(r);
        r[Symbol.match] = false;
        Object.defineProperty(r,'constructor',{get(){throw 2}});
        const real = R(r);
        same && copy !== r && copy.lastIndex === 0 && r.lastIndex === 2 &&
        copy.source === 'x' && copy.flags === 'gi' && copy.exec('X')[0] === 'X' &&
        explicit !== r && explicit.flags === '' && other !== r &&
        real !== r && real.source === 'x' && real.flags === 'gi'
        "
    ));
}

#[test]
fn regexp_like_reads_then_converts() {
    assert!(eval_bool(
        r"
        let log = '';
        const obj = {
            get [Symbol.match](){log += 'm'; return true},
            get constructor(){log += 'c'; return null},
            get source(){log += 's'; return {toString(){log += 'p'; return 'a'}}},
            get flags(){log += 'f'; return {toString(){log += 'g'; return 'yi'}}}
        };
        const r = RegExp(obj);
        const first = log === 'mcsfpg' && r.flags === 'iy' && r.test('A');
        log = '';
        const copy = new RegExp(obj);
        const second = log === 'msfpg' && copy.source === 'a';
        log = '';
        first && second && RegExp(obj,'g').flags === 'g' && log === 'msp' &&
        RegExp({[Symbol.match]:true,constructor:RegExp, get source(){throw 1}}) !== undefined
        "
    ));
}

#[test]
fn abrupt_completion_stops_at_first_throw() {
    assert!(eval_bool(
        r"
        const token = {};
        function thrown(f){try{ f() }catch(e){return e === token} return false}
        thrown(()=>RegExp({get [Symbol.match](){throw token}})) &&
        thrown(()=>RegExp({[Symbol.match]:true,get constructor(){throw token},get source(){throw 1}})) &&
        thrown(()=>new RegExp({[Symbol.match]:true,get source(){throw token},get flags(){throw 1}})) &&
        thrown(()=>RegExp({[Symbol.match]:true,source:{toString(){throw 1}},get flags(){throw token}})) &&
        thrown(()=>RegExp({toString(){throw token}}, {toString(){throw 1}})) &&
        thrown(()=>RegExp('[', {toString(){throw token}}))
        "
    ));
}

#[test]
fn flags_and_pattern_syntax() {
    assert!(eval_bool(
        r"
        function syntax(f){try{ f() }catch(e){return e.name === 'SyntaxError'} return false}
        ['xx','gg','uv','vu','v','é','\uD800','z'].every(f=>syntax(()=>new RegExp('x', f))) &&
        syntax(()=>new RegExp(/x/v)) && syntax(()=>RegExp('[')) &&
        new RegExp(/x/v,'i').test('X') && RegExp('a/b\n','ymigsud').flags === 'dgimsuy' &&
        RegExp('a/b\n').source === 'a\\/b\\n'
        "
    ));
}

#[test]
fn utf16_and_unicode_patterns() {
    assert!(eval_bool(
        r"
        const s = '\uD83D\uDE00', lone = '\uD83D', cls = '^[' + s + ']$';
        !RegExp('^.$').test(s) && RegExp('^.$','u').test(s) &&
        !RegExp(cls).test(s) && RegExp(cls,'u').test(s) &&
        RegExp(cls).test(lone) && !RegExp(cls,'u').test(lone) &&
        ['', 'u'].every(f => RegExp(lone,f).exec(lone)[0] === lone)
        "
    ));
}

#[test]
fn subclass_and_alternate_target_order() {
    assert!(eval_bool(
        r"
        class R extends RegExp {constructor(){super('ab','i')}}
        const r = new R();
        r instanceof R && r instanceof RegExp && r.test('AB')
        "
    ));
    let mut vm = Vm::new();
    let JsValue::Object(ctor) = vm.eval("RegExp").unwrap() else {
        panic!()
    };
    let JsValue::Object(target) = vm
        .eval("globalThis.log = ''; ({get prototype(){log += 't'; return 42}})")
        .unwrap()
    else {
        panic!()
    };
    let pattern = vm.eval(
        "({get [Symbol.match](){log += 'm'; return false}, toString(){log += 'p'; return 'x'}})"
    ).unwrap();
    let flags = vm.eval("({toString(){log += 'f'; return 'i'}})").unwrap();
    let JsValue::Object(out) = vm
        .inner
        .call_construct_native(ctor, JsValue::Undefined, &[pattern, flags], target)
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(
        vm.inner.get_object(out).prototype,
        vm.inner.regexp_prototype
    );
    assert_eq!(vm.eval("log === 'mtpf'").unwrap(), JsValue::Boolean(true));
}

#[test]
fn constructor_uses_core_pattern_grammar() {
    assert!(eval_bool(
        r"
        try { RegExp('\\01').test('\x01'); false }
        catch (e) { e.name === 'SyntaxError' }
        "
    ));
}

#[test]
fn constructor_rejects_legacy_escapes_but_allows_core_forms() {
    assert!(eval_bool(
        r"
        function rejected(p) {
            try { new RegExp(p) } catch (e) { return e.name === 'SyntaxError' }
            return false
        }
        ['[\\01]', '\\8', '(x)\\2', '\\a', '\\c1'].every(rejected) &&
        RegExp('\\0').test('\x00') && RegExp('(x)\\1').test('xx') &&
        RegExp('\\\\01').test('\\01') && RegExp('\uD800').test('\uD800')
        "
    ));
}

#[test]
fn core_validation_preserves_utf16_and_escape_boundaries() {
    assert!(eval_bool(
        r"
        const lone = '\uD800', next = '\uD801';
        const r = RegExp('[' + lone + '-' + next + ']');
        let caught = false;
        try { RegExp(lone + '\\01') } catch(e) { caught = e.name === 'SyntaxError' }
        caught && r.test(lone) && r.test(next) && !r.test('\uFFFD') &&
        RegExp('\\uD800').test(lone) && RegExp('\\$').test('$') &&
        RegExp('(?i:abc)').test('ABC') && RegExp('(?<a>x)\\k<a>').test('xx')
        "
    ));
}

#[test]
fn legacy_pattern_forms_are_not_core_syntax() {
    assert!(eval_bool(
        r"
        ['a{b}', '}', ']', '(?=x)?', '[\\8]', '[\\a]'].every(pattern => {
            try { RegExp(pattern) } catch(e) { return e.name === 'SyntaxError' }
            return false
        })
        "
    ));
}

#[test]
fn non_unicode_group_names_decode_surrogate_pairs() {
    assert!(eval_bool(
        r"
        const name = '\u{1D49C}';
        const p = '(?<' + name + '>x)\\k<' + name + '>';
        const re = new RegExp(p);
        re.source === p && re.test('xx') && !re.test('xy') &&
        new RegExp('(?<a' + name + '>x)\\k<a' + name + '>').test('xx') &&
        new RegExp('^\\' + name + '$').test(name) &&
        new RegExp('(?<=a)' + name).test('a' + name)
        "
    ));
}

#[test]
fn dynamic_core_grammar_boundaries() {
    for pattern in [
        r"(?<a>x)|(?<a>y)",
        r"\k<a>(?<a>x)",
        r"[\w-]",
        r"\-",
        r"[\-]",
        r"(?i-s:x)",
        r"(?<=a)b",
        r"\cA",
        r"\x41",
    ] {
        assert!(
            eval_bool(&format!("new RegExp({pattern:?}) instanceof RegExp")),
            "{pattern}"
        );
    }
    for pattern in [r"[\w-a]", r"\_", r"\u{41}", "a{2,1}", "(?<a>x)(?<a>y)"] {
        assert!(
            eval_bool(&format!(
                "try {{ new RegExp({pattern:?}); false }} catch(e) {{ e.name === 'SyntaxError' }}"
            )),
            "{pattern}"
        );
    }
}
