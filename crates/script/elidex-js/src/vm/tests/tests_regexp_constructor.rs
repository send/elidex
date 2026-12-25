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

fn core_vm() -> Vm {
    #[cfg(feature = "engine")]
    let vm = Vm::new_with_mode(elidex_plugin::EngineMode::BrowserCore);
    #[cfg(not(feature = "engine"))]
    let vm = Vm::new();
    vm
}

fn check_core(script: &str) {
    assert_eq!(
        core_vm().eval(script).unwrap(),
        JsValue::Boolean(true),
        "{script}"
    );
}

#[test]
fn annex_b_policy_applies_to_every_regexp_entry() {
    // §22.2.1 and B.1.2. Run the same source against both policies.
    for (pattern, text) in [
        (r"\01", r"\x01"),
        ("]", "]"),
        (r"\_", "_"),
        ("a{b}", "a{b}"),
    ] {
        for expr in [
            format!(r"/{pattern}/.test('{text}')"),
            format!("new RegExp({pattern:?}).test('{text}')"),
            format!("'{text}'.match({pattern:?}) !== null"),
            format!("'{text}'.search({pattern:?}) === 0"),
        ] {
            check_core(&format!(
                "try {{ {expr}; false }} catch(e) {{ e.name === 'SyntaxError' }}"
            ));
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            {
                let mut vm = Vm::new_with_mode(elidex_plugin::EngineMode::BrowserCompat);
                assert_eq!(vm.eval(&expr).unwrap(), JsValue::Boolean(true), "{expr}");
            }
        }
    }
}

#[test]
fn constructor_uses_core_pattern_grammar() {
    check_core(
        r"
        try { RegExp('\\01').test('\x01'); false }
        catch (e) { e.name === 'SyntaxError' }
        ",
    );
}

#[test]
fn constructor_rejects_legacy_escapes_but_allows_core_forms() {
    check_core(
        r"
        function rejected(p) {
            try { new RegExp(p) } catch (e) { return e.name === 'SyntaxError' }
            return false
        }
        ['[\\01]', '\\8', '(x)\\2', '\\a', '\\c1'].every(rejected) &&
        RegExp('\\0').test('\x00') && RegExp('(x)\\1').test('xx') &&
        RegExp('\\\\01').test('\\01') && RegExp('\uD800').test('\uD800')
        ",
    );
}

#[test]
fn core_validation_preserves_utf16_and_escape_boundaries() {
    check_core(
        r"
        const lone = '\uD800', next = '\uD801';
        const r = RegExp('[' + lone + '-' + next + ']');
        let caught = false;
        try { RegExp(lone + '\\01') } catch(e) { caught = e.name === 'SyntaxError' }
        caught && r.test(lone) && r.test(next) && !r.test('\uFFFD') &&
        RegExp('\\uD800').test(lone) && RegExp('\\$').test('$') &&
        RegExp('(?i:abc)').test('ABC') && RegExp('(?<a>x)\\k<a>').test('xx')
        ",
    );
}

#[test]
fn legacy_pattern_forms_are_not_core_syntax() {
    check_core(
        r"
        ['a{b}', '}', ']', '(?=x)?', '[\\8]', '[\\a]'].every(pattern => {
            try { RegExp(pattern) } catch(e) { return e.name === 'SyntaxError' }
            return false
        })
        ",
    );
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
        check_core(&format!("new RegExp({pattern:?}) instanceof RegExp"));
    }
    for pattern in [r"[\w-a]", r"\_", r"\u{41}", "a{2,1}", "(?<a>x)(?<a>y)"] {
        check_core(&format!(
            "try {{ new RegExp({pattern:?}); false }} catch(e) {{ e.name === 'SyntaxError' }}"
        ));
    }
}

#[test]
fn escaped_surrogate_pairs_in_group_names() {
    // ECMA-262 §22.2.1 uses +UnicodeMode for escapes in names even without /u.
    let script = r"
        RegExp('(?<\\uD835\\uDC9C>x)\\k<\\u{1D49C}>').test('xx') &&
        /(?<a\u{1D49C}>x)\k<a\uD835\uDC9C>/.test('xx') &&
        'x'.search('(?<\\uD835\\uDC9C>x)') === 0
    ";
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    assert!(eval_bool(script));
    check_core(script);
}

#[test]
fn core_grammar_identity_property() {
    check_core(
        r"try { RegExp(String.fromCharCode(92, 0x037A)); false } catch(e) { e.name === 'SyntaxError' }",
    );
}

#[test]
fn core_grammar_zero_padding() {
    check_core(r"RegExp('(?<\\u{0000061}>x)\\k<a>').test('xx')");
}

#[test]
fn core_grammar_flat_names_scale() {
    use std::fmt::Write;
    // Copying all prior names takes seconds here. A clock threshold would depend on host load.
    let mut pattern = String::new();
    for i in 0..30_000 {
        write!(pattern, "(?<g{i}>x)").unwrap();
    }
    let units = pattern.encode_utf16().collect::<Vec<_>>();
    assert!(crate::regexp::validate_non_unicode(&units).is_ok());
}

#[test]
fn regexp_bounds_beyond_ast_width() {
    let mut vm = core_vm();
    for script in [
        "/a{0,4294967296}/.test('')",
        "''.search('a{0,4294967296}') === 0",
        "''.match('a{0,4294967296}') !== null",
        "!RegExp('a{4294967296}').test('a')",
        "!RegExp('a{4294967296,}').test('a')",
        "RegExp('a{0,4294967296}', 'u').test('')",
        "RegExp('a{0004294967296,4294967296}?').source === 'a{0004294967296,4294967296}?'",
        "RegExp('a{0,18446744073709551616}').test('')",
    ] {
        assert_eq!(vm.eval(script).unwrap(), JsValue::Boolean(true), "{script}");
    }
    for invalid in [
        "a{4294967297,4294967296}",
        "a{18446744073709551617,00018446744073709551616}",
    ] {
        check_core(&format!(
            "try {{ RegExp('{invalid}'); false }} catch(e) {{ e.name === 'SyntaxError' }}"
        ));
    }
}

#[test]
fn regexp_core_flag_combinations() {
    let mut vm = core_vm();
    // §22.2.3.3 steps 10–14. Every subset without u or v uses code units.
    for mask in 0..64 {
        let flags: String = "dgimsy"
            .chars()
            .enumerate()
            .filter_map(|(i, c)| (mask & (1 << i) != 0).then_some(c))
            .collect();
        let script = format!(
            r"
            /a{{0,4294967296}}/{flags}.test('') &&
            RegExp('\\x61{{0,4294967296}}', '{flags}').test('')
        "
        );
        assert_eq!(vm.eval(&script).unwrap(), JsValue::Boolean(true), "{flags}");
    }
}

#[test]
fn regexp_long_flat_patterns() {
    let text = "x".repeat(65_537);
    check_core(&format!("/{text}/.source.length === 65537"));
    check_core(&format!("RegExp('[{text}]').test('x')"));
}

#[test]
fn regexp_long_capture_name() {
    let name = "x".repeat(1025);
    check_core(&format!(r"/(?<{name}>x)\k<{name}>/.test('xx')"));
}
