//! ECMA-262 §§22.1.3.19–20. Case IDs refer to the String replacement plan §1.3.
use super::eval_string;

#[test]
fn f01() {
    assert_eq!(eval_string("'a'.replace('a',()=> 'z')"), "z");
}

#[test]
fn f02() {
    assert_eq!(
        eval_string("'abc'.replace('b',(m,p,s)=>'['+m+':'+p+':'+s+']')"),
        "a[b:1:abc]c"
    );
}

#[test]
fn f03() {
    assert_eq!(
        eval_string("'a'.replace('a',function(){return typeof this})"),
        "undefined"
    );
}

#[test]
fn f04() {
    assert_eq!(eval_string("'a'.replace('a',()=>42)"), "42");
}

#[test]
fn f05() {
    assert_eq!(
        eval_string("'a'.replace('a',()=>({toString(){return 'T'}}))"),
        "T"
    );
}

#[test]
fn f06() {
    assert_eq!(eval_string("'a'.replace('a',()=>undefined)"), "undefined");
}

#[test]
fn f07() {
    assert_eq!(
        eval_string("let n=0,s='abc'.replace('x',()=>++n); n+':'+s"),
        "0:abc"
    );
}

#[test]
fn f08() {
    assert_eq!(eval_string("'ab'.replace('',(m,p)=>'['+p+']')"), "[0]ab");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f09() {
    assert_eq!(
        eval_string("'abc'.replace(/b/,(m,p,s)=>'['+m+':'+p+':'+s+']')"),
        "a[b:1:abc]c"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f10() {
    assert_eq!(
        eval_string("let t='',s='abab'.replace(/b/g,(m,p)=>{t+=p;return 'X'});t+':'+s"),
        "13:aXaX"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f11() {
    assert_eq!(
        eval_string("'x12y'.replace(/(1)(2)/,(m,a,b,p,s)=>m+':'+a+':'+b+':'+p+':'+s)"),
        "x12:1:2:1:x12yy"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f12() {
    assert_eq!(
        eval_string("'ab'.replace(/a(x)?/,(m,c,p,s)=>m+c+p+s)"),
        "aundefined0abb"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f13() {
    assert_eq!(eval_string("'x12y'.replace(/(?<a>1)(?<b>2)/,function(m,a,b,p,s,g){return typeof g+','+g.a+','+g.b+','+arguments.length})"), "xobject,1,2,6y");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f14() {
    assert_eq!(
        eval_string(
            "'x12y'.replace(/(1)(2)/,function(){return arguments.length+':'+typeof arguments[4]})"
        ),
        "x5:stringy"
    );
}

#[test]
fn f15() {
    assert_eq!(
        eval_string("let n=0,s='abc'.replace(/x/,()=>++n); n+':'+s"),
        "0:abc"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f16() {
    assert_eq!(
        eval_string("'a'.replace(/a/,function(){return typeof this})"),
        "undefined"
    );
}

#[test]
fn f17() {
    assert_eq!(eval_string("let v='';try{'a'.replace('a',()=>{throw new RangeError('boom')})}catch(e){v=e.name+':'+e.message} v"), "RangeError:boom");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f18() {
    assert_eq!(eval_string("let n=0,v='';try{'aaa'.replace(/a/g,()=>{if(++n===2)throw new RangeError('boom')})}catch(e){v=e.name+':'+e.message} n+':'+v"), "2:RangeError:boom");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f19() {
    assert_eq!(
        eval_string("'abc'.replace(/b/,()=> 'xby'.replace('b','B'))"),
        "axByc"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f20() {
    assert_eq!(
        eval_string(
            "let r=/b/g,n=0,s='abab'.replace(r,()=>{r.lastIndex=0;n++;return 'X'});n+':'+s"
        ),
        "2:aXaX"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f21() {
    assert_eq!(
        eval_string("let r=/b/g,s='abab'.replace(r,()=> 'bb'.replace(r,'c'));s+':'+r.lastIndex"),
        "accacc:0"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn f22() {
    assert_eq!(
        eval_string(
            "let t=[],s='aXbXc'.replace(/X/g,(m,p,x)=>{t.push(x);return '-'});t.join(',')+':'+s"
        ),
        "aXbXc,aXbXc:a-b-c"
    );
}

#[test]
fn r01() {
    assert_eq!(
        eval_string("'abab'.replaceAll('b',(m,p,s)=>'['+m+':'+p+':'+s+']')"),
        "a[b:1:abab]a[b:3:abab]"
    );
}

#[test]
fn r02() {
    assert_eq!(
        eval_string("let n=0,s='abc'.replaceAll('x',()=>++n);n+':'+s"),
        "0:abc"
    );
}

#[test]
fn r03() {
    assert_eq!(
        eval_string("'ab'.replaceAll('',(m,p)=>'['+p+']')"),
        "[0]a[1]b[2]"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-builtin-prototype-static-sweep item 1"]
fn r04() {
    assert_eq!(eval_string("'abab'.replaceAll(/b/g,'X')"), "aXaX");
}

#[test]
#[ignore = "known deviation: #11-vm-builtin-prototype-static-sweep item 1"]
fn r05() {
    assert_eq!(
        eval_string("'abab'.replaceAll(/b/g,(m,p)=>'['+p+']')"),
        "a[1]a[3]"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-builtin-prototype-static-sweep item 1"]
fn r06() {
    assert_eq!(
        eval_string("let v='';try{'abab'.replaceAll(/b/,'X')}catch(e){v=e.name} v"),
        "TypeError"
    );
}

#[test]
fn r07() {
    assert_eq!(
        eval_string("'a'.replaceAll('a',function(){return typeof this})"),
        "undefined"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn r08() {
    assert_eq!(
        eval_string("'x1y2'.replaceAll(/(?<d>[12])/g,(m,d,p,s,g)=>'<'+g.d+'>')"),
        "x<1>y<2>"
    );
}

#[test]
fn r09() {
    assert_eq!(eval_string("let v='';try{'aa'.replaceAll('a',()=>{throw new RangeError('boom')})}catch(e){v=e.name+':'+e.message} v"), "RangeError:boom");
}

#[test]
fn r10() {
    assert_eq!(eval_string("'abab'.replaceAll('b','[$&]')"), "a[b]a[b]");
}

#[test]
fn r11() {
    assert_eq!(
        eval_string("'aaaa'.replaceAll('aa',(m,p)=>'['+p+']')"),
        "[0][2]"
    );
}

#[test]
fn g01() {
    assert_eq!(eval_string("'abc'.replace('b','[$&]')"), "a[b]c");
}

#[test]
fn g02() {
    assert_eq!(eval_string("'abc'.replace('b','[$`]')"), "a[a]c");
}

#[test]
fn g03() {
    assert_eq!(eval_string(r#"'abc'.replace('b',"[$']")"#), "a[c]c");
}

#[test]
fn g04() {
    assert_eq!(eval_string("'abc'.replace('b','[$$]')"), "a[$]c");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn g05() {
    assert_eq!(eval_string("'x12y'.replace(/(1)(2)/,'$2$1')"), "x21y");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn g06() {
    assert_eq!(
        eval_string("'x12y'.replace(/(?<a>1)(?<b>2)/,'$<b>$<a>')"),
        "x21y"
    );
}

#[test]
fn g07() {
    assert_eq!(eval_string("'abc'.replace('b','$1')"), "a$1c");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn g08() {
    assert_eq!(eval_string("'ab'.replace(/(a)/,'$10')"), "a0b");
}

#[test]
fn g09() {
    assert_eq!(eval_string("'abc'.replace(/b/,'$<x>')"), "a$<x>c");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn g10() {
    assert_eq!(eval_string("'abab'.replace(/b/g,'[$&]')"), "a[b]a[b]");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn g11() {
    assert_eq!(eval_string("'abc'.replace(/(b)/,'$0:$01:$9')"), "a$0:b:$9c");
}

#[test]
fn g12() {
    assert_eq!(eval_string("'abc'.replace('b','$')"), "a$c");
}

#[test]
fn s01() {
    assert_eq!(
        eval_string("let v='';try{'a'.replace('a',class {})}catch(e){v=e.name} v"),
        "TypeError"
    );
}

#[test]
fn s02() {
    assert_eq!(
        eval_string(
            "let v='';try{'a'.replace('a',String.prototype.toUpperCase)}catch(e){v=e.name} v"
        ),
        "TypeError"
    );
}

#[test]
fn s03() {
    assert_eq!(
        eval_string("'a'.replace('a',(function(){return this}).bind('B'))"),
        "B"
    );
}

#[test]
fn s04() {
    assert_eq!(eval_string("'ab'.replace('a',()=>'$&')"), "$&b");
}

#[test]
fn s05() {
    assert_eq!(
        eval_string("let f=()=> 'z';f.toString=()=> 'T';'a'.replace('a',f)"),
        "z"
    );
}

#[test]
fn s06() {
    assert_eq!(eval_string("let t='';'a'.replaceAll({toString(){t+='s';return 'b'}},{toString(){t+='r';return 'x'}});t"), "sr");
}

#[test]
fn s07() {
    assert_eq!(eval_string("'a'.replace('a',(m,p)=>typeof p)"), "number");
}

#[test]
fn s08() {
    assert_eq!(eval_string("'ab'.replaceAll('','[$`]')"), "[]a[a]b[ab]");
}

#[test]
fn s09() {
    assert_eq!(
        eval_string(r#"'abab'.replaceAll('b',"[$`:$']")"#),
        "a[a:ab]a[aba:]"
    );
}

#[test]
fn s10() {
    assert_eq!(eval_string("let n=0,v='';try{'aaa'.replaceAll('a',()=>{if(++n===2)throw new RangeError()})}catch(e){v=e.name} n+':'+v"), "2:RangeError");
}

#[test]
fn s11() {
    assert_eq!(
        eval_string("'a'.replace('a',function(){return arguments.length})"),
        "3"
    );
}

#[test]
fn s12() {
    assert_eq!(
        eval_string("'aaXaa'.replace('X',m=>m.replace('X','[$&]'))"),
        "aa[X]aa"
    );
}

#[test]
fn s13() {
    assert_eq!(
        eval_string("let t='';'a'.replace('b',{toString(){t+='r';return 'x'}});t"),
        "r"
    );
}

#[test]
fn s14() {
    assert_eq!(
        eval_string(
            "String.prototype.replace.call({toString(){return 'ab'}},'ab',(m,p,s)=>typeof s+':'+s)"
        ),
        "string:ab"
    );
}

#[test]
fn s15() {
    assert_eq!(eval_string("'a'.replace('a',Math.max)"), "NaN");
}

#[test]
fn s16() {
    assert_eq!(eval_string("let t='',f=()=> 'z';f.toString=()=>{t+='t';return 'T'};let s='a'.replaceAll('a',f);t+':'+s"), ":z");
}

#[test]
fn s17() {
    assert_eq!(eval_string("let t='',n=0,s='aa'.replaceAll('a',()=>{let i=++n;t+='c'+i;return {toString(){t+='t'+i;return i}}});t+':'+s"), "c1t1c2t2:12");
}

#[test]
fn s18() {
    assert_eq!(
        eval_string("'abc'.replace('b',()=> 'xby'.replace('b','B'))"),
        "axByc"
    );
}

#[test]
fn s19() {
    assert_eq!(eval_string("'abc'.replace('b','$<x>')"), "a$<x>c");
}

#[test]
fn s20() {
    assert_eq!(eval_string("'abc'.replace('b','$01$10$00')"), "a$01$10$00c");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-constructor-and-flags (8d)"]
fn o01() {
    assert_eq!(eval_string("typeof Symbol.replace"), "symbol");
}

#[test]
fn o02() {
    assert_eq!(eval_string("let t='';'a'.replace({toString(){t+='s';return 'a'}},{toString(){t+='r';return 'x'}});t"), "sr");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn o07() {
    assert_eq!(
        eval_string("String('😀'.replace(/(?:)/gu,'-').length)"),
        "4"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-constructor-and-flags (8b String-side GetMethod child)"]
fn o08() {
    assert_eq!(
        eval_string("'abc'.replace({[Symbol.replace](s,r){return 'custom:'+s+':'+r}},'z')"),
        "custom:abc:z"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn o10() {
    assert_eq!(
        eval_string("'ab'.replace(/(?:)/g,(m,p)=>'['+p+']')"),
        "[0]a[1]b[2]"
    );
}

#[test]
fn o11() {
    assert_eq!(eval_string("let t='',s='a'.replace({toString(){t+='s';return 'a'}},()=>{t+='f';return 'z'});t+':'+s"), "sf:z");
}

#[test]
fn o12() {
    assert_eq!(
        eval_string("String.prototype.replace.call(12312,'2',(m,p,s)=>typeof s+s)"),
        "1string12312312"
    );
}

#[test]
fn h01() {
    assert_eq!(eval_string("'ab'.replace(/(?:)/g,'-')"), "-a-b-");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-replace"]
fn h02() {
    assert_eq!(
        eval_string("String('😀'.replace(/(?:)/gu,'-').length)"),
        "4"
    );
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-symbol-match"]
fn h03() {
    assert_eq!(eval_string("String('😀'.match(/(?:)/gu).length)"), "2");
}

#[test]
fn h05() {
    assert_eq!(eval_string("'ab'.replace(/x*/g,'-')"), "-a-b-");
}

#[test]
#[ignore = "known deviation: #11-vm-regexp-builtin-exec-last-index-read"]
fn x02() {
    assert_eq!(
        eval_string("let t='',r=/a/;r.lastIndex={valueOf(){t+='v';return 0}};r.exec('a');t"),
        "v"
    );
}

#[test]
fn empty_end() {
    assert_eq!(eval_string("''.replaceAll('','-')"), "-");
}

#[test]
fn utf16() {
    assert_eq!(eval_string("'😀a'.replace('a',(m,p)=>p)"), "😀2");
}

#[test]
fn lone_units() {
    assert_eq!(
        eval_string("String('😀'.replaceAll('',':')===':\\uD83D:\\uDE00:')"),
        "true"
    );
}

#[test]
fn single_unit_literal_replacement() {
    assert_eq!(eval_string("'aaa'.replace('a','$')"), "$aa");
    assert_eq!(eval_string("'aaa'.replaceAll('a','$')"), "$$$");
    assert_eq!(eval_string("'aba'.replaceAll('a','a')"), "aba");
}
