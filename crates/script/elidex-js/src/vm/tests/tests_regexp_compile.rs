use super::eval_bool;

#[test]
fn invalid_patterns_throw_syntax_error() {
    for expr in [
        "/a{2,1}/",
        "'a'.match('[')",
        "'a'.search('[')",
        "'a'.match({toString(){return '['}})",
        "'a'.search({toString(){return '['}})",
    ] {
        assert!(
            eval_bool(&format!(
                "try {{ {expr}; false }} catch (e) {{ e.name === 'SyntaxError' }}"
            )),
            "{expr}"
        );
    }
}

#[test]
fn coercion_precedes_compilation() {
    assert!(eval_bool(
        r"
        const token = {};
        const o = {toString(){throw token}};
        let caught = 0;
        try { 'x'.match(o) } catch(e) { if (e === token) caught++ }
        try { 'x'.search(o) } catch(e) { if (e === token) caught++ }
        caught === 2
    "
    ));
}

#[test]
fn pattern_code_units_survive_compilation() {
    assert!(eval_bool(
        r"
        '\ud800'.search('\ud800') === 0 && '\ufffd'.match('\ud800') === null &&
        'ab'.search(undefined) === 0 && 'ab'.match()[0] === ''
    "
    ));
}

#[cfg(feature = "engine")]
#[test]
fn clone_copies_matcher_and_resets_last_index() {
    assert!(eval_bool(
        r"
        const r = /ab/gi;
        r.lastIndex = 3;
        Object.defineProperty(r, 'source', {get(){throw 1}});
        Object.defineProperty(r, 'flags', {get(){throw 2}});
        const pair = structuredClone([r, r]);
        pair[0] === pair[1] && pair[0] !== r && pair[0].test('AB') &&
        pair[1].lastIndex === 2 && r.lastIndex === 3
    "
    ));
}

#[test]
fn pattern_and_subject_use_the_same_units() {
    assert!(eval_bool(
        r"
        !/^.$/.test('😀') && /^.$/u.test('😀') &&
        !/^[😀]$/.test('😀') && /^[😀]$/u.test('😀') &&
        /^😀$/.test('😀') && /^😀$/u.test('😀') &&
        /^.$/.test('\ud800') && /^.$/u.test('\ud800') &&
        '😀'.search('^.$') === -1 && '😀'.match('😀')[0] === '😀'
    "
    ));
}

#[test]
fn group_limit_is_catchable_and_script_continues() {
    let over = crate::regexp::MAX_REGEXP_DEPTH as usize + 1;
    let pattern = format!("{}x{}", "(".repeat(over), ")".repeat(over));
    for expr in [
        format!("/{pattern}/"),
        format!("'x'.search('{pattern}')"),
        format!("'x'.match('{pattern}')"),
    ] {
        assert!(eval_bool(&format!(
            "let caught = false; try {{ {expr} }} catch(e) {{ caught = e.name === 'RangeError' }} caught && /y/.test('y')"
        )));
    }
    let shallow = format!("{}x{}", "(".repeat(100), ")".repeat(100));
    assert!(eval_bool(&format!("'x'.search('{shallow}') === 0")));
}
