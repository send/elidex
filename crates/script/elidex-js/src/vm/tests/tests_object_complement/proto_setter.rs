//! Object initializers, ECMA-262 §§13.2.5.1 and 13.2.5.6.
use super::eval_bool;
use crate::compiler::{compile_script, CompileErrorKind};

#[test]
fn identifier_and_string_set_the_prototype_without_an_own_property() {
    for key in ["__proto__", "'__proto__'", r#""__pro\u0074o__""#] {
        assert!(
            eval_bool(&format!(
                "const p={{x:1}}, o={{{key}:p}};
             Object.getPrototypeOf(o)===p && o.x===1 &&
             Object.getOwnPropertyDescriptor(o,'__proto__')===undefined"
            )),
            "{key}"
        );
    }
}

#[test]
fn null_clears_the_prototype() {
    assert!(eval_bool(
        "const o={__proto__:null};
         Object.getPrototypeOf(o)===null && !('__proto__' in o)"
    ));
}

#[test]
fn primitive_defines_nothing_and_preserves_order() {
    assert!(eval_bool(
        "let n=0; const o={a:++n,__proto__:++n,b:++n};
         o.a===1 && o.b===3 && Object.getPrototypeOf(o)===Object.prototype &&
         Object.getOwnPropertyDescriptor(o,'__proto__')===undefined"
    ));
}

#[test]
fn proto_value_skips_named_evaluation() {
    // The ordinary-function name slot owns creation of the name property.
    // Compare with an anonymous value outside any naming context.
    let src = "const p=Object.getPrototypeOf({__proto__:function(){}});
               typeof p==='function' && p.name===(function(){}).name &&
               (p.name===undefined || p.name==='')";
    let script = compile_script(src).unwrap();
    let output = crate::bytecode::disasm::disassemble_script(&script);
    assert!(output.contains("SetLiteralPrototype"));
    assert!(!output.contains("SetFunctionName"));
    assert!(eval_bool(src));
}

#[test]
fn other_productions_define_own_properties() {
    for entry in [
        "['__proto__']:p",
        "__proto__",
        "__proto__(){}",
        "get __proto__(){return p}",
        "set __proto__(x){}",
        "...{['__proto__']:p}",
    ] {
        assert!(
            eval_bool(&format!(
                "const p={{}}, __proto__=p, o={{{entry}}};
             Object.getPrototypeOf(o)===Object.prototype &&
             Object.getOwnPropertyDescriptor(o,'__proto__')!==undefined"
            )),
            "{entry}"
        );
    }
}

#[test]
fn computed_and_spread_keys_coexist_with_literal_prototype() {
    assert!(eval_bool(
        "const p={}, a={__proto__:p,['__proto__']:1}, b={...a,__proto__:p};
         Object.getPrototypeOf(a)===p && Object.getPrototypeOf(b)===p &&
         a.__proto__===1 && b.__proto__===1"
    ));
}

#[test]
fn duplicate_static_setters_are_early_errors() {
    let err = compile_script("({__proto__:1,'__proto__':2})").unwrap_err();
    assert_eq!(err.kind, CompileErrorKind::Syntax);
    assert!(eval_bool("({__proto__:1,['__proto__']:2}).__proto__===2"));
}

#[test]
fn json_and_binding_patterns_use_ordinary_properties() {
    assert!(eval_bool(
        r#"const o=JSON.parse('{"__proto__":42}'); const {__proto__:q}=o;
           q===42 && Object.getPrototypeOf(o)===Object.prototype &&
           Object.getOwnPropertyDescriptor(o,'__proto__').value===42"#
    ));
}
