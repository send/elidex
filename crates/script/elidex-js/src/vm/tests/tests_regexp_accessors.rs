use super::eval_bool;

#[test]
fn descriptors_and_receivers() {
    assert!(eval_bool(
        r"
        const re = /ab/ymigs, proto = Object.getPrototypeOf(re);
        const names = ['hasIndices','global','ignoreCase','multiline','dotAll','unicode','unicodeSets','sticky','source','flags'];
        names.every(k => {
            const d = Object.getOwnPropertyDescriptor(proto, k);
            if (re.hasOwnProperty(k) || !d || d.enumerable || !d.configurable ||
                d.set !== undefined || d.get.length !== 0 || d.get.name !== 'get ' + k) return false;
            try { d.get.call(0); return false } catch (e) { if (!(e instanceof TypeError)) return false }
            if (k === 'flags') return proto.flags === '';
            try { d.get.call({}); return false } catch (e) { if (!(e instanceof TypeError)) return false }
            return proto[k] === (k === 'source' ? '(?:)' : undefined);
        }) && re.flags === 'gimsy' && re.source === 'ab' &&
        re.toString() === '/ab/gimsy' && re.hasOwnProperty('lastIndex')
    "
    ));
}

#[test]
fn flags_observe_order_and_exceptions() {
    assert!(eval_bool(
        r"
        const get = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(/a/), 'flags').get;
        const obj = {};
        let log = '';
        const names = ['hasIndices','global','ignoreCase','multiline','dotAll','unicode','unicodeSets','sticky'];
        names.forEach((k,i) => Object.defineProperty(obj,k,{configurable:true,get(){log += i; return i+1}}));
        const flags = get.call(obj);
        Object.defineProperty(obj, 'multiline', {get(){throw 17}});
        try { get.call(obj); false } catch(e) { e === 17 && flags === 'dgimsuvy' && log === '01234567012' }
    "
    ));
}

#[test]
fn replacement_rechecks_overrides() {
    for holder in ["r", "Object.getPrototypeOf(r)"] {
        for (key, value, want) in [
            ("flags", "''", "xa"),
            ("global", "false", "xa"),
            ("exec", "() => null", "aa"),
            ("unicode", "false", "xx"),
        ] {
            assert!(
                eval_bool(&format!(
                    r"
                const r = /a/g;
                let reads = 0;
                Object.defineProperty({holder}, '{key}', {{get() {{ reads++; return {value} }} }});
                'aa'.replace(r,'x') === '{want}' && reads === 1
            "
                )),
                "{holder} {key}"
            );
        }
    }
}

#[test]
fn replace_all_reads_flags_twice() {
    assert!(eval_bool(
        r"
        const r = /a/g;
        let reads = 0;
        Object.defineProperty(Object.getPrototypeOf(r), 'global', {get(){ return ++reads === 1 }});
        'aa'.replaceAll(r,'x') === 'xa' && reads === 2
    "
    ));
}

#[cfg(feature = "engine")]
#[test]
fn clone_has_only_last_index_as_own_property() {
    assert!(eval_bool(
        r"
        const re = /ab/ig;
        re.lastIndex = 4;
        const copy = structuredClone(re);
        copy.lastIndex === 0 && copy.flags === 'gi' && copy.source === 'ab' &&
        !copy.hasOwnProperty('source') && !copy.hasOwnProperty('flags')
    "
    ));
}

#[test]
fn replacement_rechecks_same_shape_writes() {
    for holder in ["r", "Object.getPrototypeOf(r)"] {
        assert!(eval_bool(&format!(
            r"
            const r = /a/g;
            {holder}.exec = () => null;
            'aa'.replace(r,'x') === 'aa'
        "
        )));
        for key in [
            "hasIndices",
            "ignoreCase",
            "multiline",
            "dotAll",
            "unicodeSets",
            "sticky",
        ] {
            assert!(eval_bool(&format!(
                r"
                const r = /a/g;
                Object.defineProperty({holder}, '{key}', {{get() {{ throw 29 }}, configurable:true}});
                try {{ 'aa'.replace(r,'x'); false }} catch (e) {{ e === 29 }}
            "
            )));
        }
    }
}

#[test]
fn generic_to_string_converts_source_before_reading_flags() {
    assert!(eval_bool(
        r"
        const show = /a/.toString;
        let log = '';
        const o = {get source(){log+='s'; return {toString(){log+='t'; return 'a'}}},
                   get flags(){log+='f'; return 'i'}};
        show.call(o) === '/a/i' && log === 'stf' && /[/]/.source === '[/]' && /\//.source === '\\/'
    "
    ));
}

#[test]
fn flags_rechecks_own_and_inherited_getters() {
    for holder in ["r", "Object.getPrototypeOf(r)"] {
        assert!(eval_bool(&format!(
            r"
            const r = /a/ymigs;
            const before = r.flags;
            let reads = 0;
            Object.defineProperty({holder}, 'global', {{get() {{ reads++; return false }}, configurable:true}});
            Object.defineProperty({holder}, 'unicode', {{get() {{ reads++; return true }}, configurable:true}});
            before === 'gimsy' && r.flags === 'imsuy' && reads === 2
        "
        )));
    }
}
