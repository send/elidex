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
fn f09() {
    assert_eq!(
        eval_string("'abc'.replace(/b/,(m,p,s)=>'['+m+':'+p+':'+s+']')"),
        "a[b:1:abc]c"
    );
}

#[test]
fn f10() {
    assert_eq!(
        eval_string("let t='',s='abab'.replace(/b/g,(m,p)=>{t+=p;return 'X'});t+':'+s"),
        "13:aXaX"
    );
}

#[test]
fn f11() {
    assert_eq!(
        eval_string("'x12y'.replace(/(1)(2)/,(m,a,b,p,s)=>m+':'+a+':'+b+':'+p+':'+s)"),
        "x12:1:2:1:x12yy"
    );
}

#[test]
fn f12() {
    assert_eq!(
        eval_string("'ab'.replace(/a(x)?/,(m,c,p,s)=>m+c+p+s)"),
        "aundefined0abb"
    );
}

#[test]
fn f13() {
    assert_eq!(eval_string("'x12y'.replace(/(?<a>1)(?<b>2)/,function(m,a,b,p,s,g){return typeof g+','+g.a+','+g.b+','+arguments.length})"), "xobject,1,2,6y");
}

#[test]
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
fn f18() {
    assert_eq!(eval_string("let n=0,v='';try{'aaa'.replace(/a/g,()=>{if(++n===2)throw new RangeError('boom')})}catch(e){v=e.name+':'+e.message} n+':'+v"), "2:RangeError:boom");
}

#[test]
fn f19() {
    assert_eq!(
        eval_string("'abc'.replace(/b/,()=> 'xby'.replace('b','B'))"),
        "axByc"
    );
}

#[test]
fn f20() {
    assert_eq!(
        eval_string(
            "let r=/b/g,n=0,s='abab'.replace(r,()=>{r.lastIndex=0;n++;return 'X'});n+':'+s"
        ),
        "2:aXaX"
    );
}

#[test]
fn f21() {
    assert_eq!(
        eval_string("let r=/b/g,s='abab'.replace(r,()=> 'bb'.replace(r,'c'));s+':'+r.lastIndex"),
        "accacc:0"
    );
}

#[test]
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
fn r04() {
    assert_eq!(eval_string("'abab'.replaceAll(/b/g,'X')"), "aXaX");
}

#[test]
fn r05() {
    assert_eq!(
        eval_string("'abab'.replaceAll(/b/g,(m,p)=>'['+p+']')"),
        "a[1]a[3]"
    );
}

#[test]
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
fn g05() {
    assert_eq!(eval_string("'x12y'.replace(/(1)(2)/,'$2$1')"), "x21y");
}

#[test]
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
fn g08() {
    assert_eq!(eval_string("'ab'.replace(/(a)/,'$10')"), "a0b");
}

#[test]
fn g09() {
    assert_eq!(eval_string("'abc'.replace(/b/,'$<x>')"), "a$<x>c");
}

#[test]
fn g10() {
    assert_eq!(eval_string("'abab'.replace(/b/g,'[$&]')"), "a[b]a[b]");
}

#[test]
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
fn o01() {
    assert_eq!(eval_string("typeof Symbol.replace"), "symbol");
}

#[test]
fn o02() {
    assert_eq!(eval_string("let t='';'a'.replace({toString(){t+='s';return 'a'}},{toString(){t+='r';return 'x'}});t"), "sr");
}

#[test]
fn o07() {
    assert_eq!(
        eval_string("String('😀'.replace(/(?:)/gu,'-').length)"),
        "4"
    );
}

#[test]
fn o08() {
    assert_eq!(
        eval_string("'abc'.replace({[Symbol.replace](s,r){return 'custom:'+s+':'+r}},'z')"),
        "custom:abc:z"
    );
}

#[test]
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

#[test]
fn common_regexp_replacements() {
    for (src, expected) in [
        (
            "'menu-item-name'.replace(/-(.)/g, (_, c) => c.toUpperCase())",
            "menuItemName",
        ),
        (
            "'menuItemName'.replace(/([A-Z])/g, '-$1')",
            "menu-Item-Name",
        ),
        (r"'  hello  '.replace(/^\s+|\s+$/g, '')", "hello"),
        (
            r#"let map={'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'};'<"&>'.replace(/[&<>"]/g,c=>map[c])"#,
            "&lt;&quot;&amp;&gt;",
        ),
        (
            r"let o={id:5};'{id}:{unknown}'.replace(/\{(\w+)\}/g,(m,k)=>k in o ? o[k]:m)",
            "5:{unknown}",
        ),
    ] {
        assert_eq!(eval_string(src), expected, "{src}");
    }
}

#[test]
fn dispatch_before_receiver_conversion() {
    assert_eq!(
        eval_string(
            r"
        let t='', receiver={toString(){throw 1}};
        let o={get [Symbol.match](){t+='m';return true},
               get flags(){t+='f';return 'g'},
               get [Symbol.replace](){t+='r';return function(s,v){return t+':'+(this===o)+':'+(s===receiver)+v}}};
        String.prototype.replaceAll.call(receiver,o,'!')
    "
        ),
        "mfr:true:true!"
    );
    assert_eq!(
        eval_string(
            r"
        let t='', o={[Symbol.match]:true, flags:'i',get [Symbol.replace](){t+='r'}};
        try{'abc'.replaceAll(o,'z')}catch(e){t+=e.name} t
    "
        ),
        "TypeError"
    );
}

#[test]
fn overridden_exec_is_looked_up_on_every_iteration() {
    assert_eq!(
        eval_string(
            r"
        let t='',r=/a/g;
        r.exec=function(){
            t+='a';this.exec=()=>{t+='b';return null};
            return {0:'x',index:1,length:1,groups:null}
        };
        'abc'.replace(r,(m,p,s,g)=>t+':'+g)
    "
        ),
        "aab:nullc"
    );
    assert_eq!(
        eval_string(
            r"
        let r=/a/,t='';r.exec=()=>1;
        try{'abc'.replace(r,'x')}catch(e){t=e.name} t
    "
        ),
        "TypeError"
    );
}

#[test]
fn prototype_exec_and_shared_result_are_live() {
    assert_eq!(
        eval_string(
            r"
        let r=/a/g,p=Object.getPrototypeOf(r),n=0,m={0:'x',length:1,index:0};
        p.exec=function(){if(n++===2)return null;m[0]=String(n);return m};
        let t='',s='ab'.replace(r,v=>{t+=v;return 'X'});t+':'+s
    "
        ),
        "22:Xb"
    );
}

#[test]
fn builtin_and_forwarding_exec_agree_on_reentry() {
    for setup in [
        "",
        "const exec=r.exec;r.exec=function(s){return exec.call(this,s)};",
    ] {
        let src = format!(
            "let r=/a/g,t='';{setup}
            let s='aba'.replace(r,()=>{{t+=r.lastIndex;return 'a'.replace(r,'X')}});
            t+':'+s+':'+r.lastIndex"
        );
        assert_eq!(eval_string(&src), "00:XbX:0");
    }
}

#[test]
fn groups_preserve_unmatched_names() {
    assert_eq!(
        eval_string(
            r"
        let g=/(?<a>a)?(?<b>b)/.exec('b').groups;
        String(Object.getPrototypeOf(g)===null)+':'+('a' in g)+':'+g.a+':'+g.b
    "
        ),
        "true:true:undefined:b"
    );
    assert_eq!(
        eval_string("'b'.replace(/(?<a>a)?(?<b>b)/,'$<a>[$<b>]')"),
        "[b]"
    );
}

#[test]
fn match_override_applies_to_plain_searches() {
    for method in ["includes", "startsWith", "endsWith"] {
        let src = format!(
            "let r=/b/,t='';try{{'b'.{method}(r)}}catch(e){{t=e.name}}
          r[Symbol.match]=false;t+':'+('/b/'.{method}(r))"
        );
        assert_eq!(eval_string(&src), "TypeError:true");
    }
}

#[test]
fn gate_output_limit_follows_global_reset() {
    assert_eq!(
        eval_string(
            r"
        let r=/x/g,t='';
        try{'x'.repeat(4097).replace(r,'a'.repeat(4096))}catch(e){t=e.name}
        t+':'+r.lastIndex
    "
        ),
        "RangeError:0"
    );
}

#[test]
fn gate_primitive_groups_expose_indexed_characters() {
    assert_eq!(
        eval_string(
            r"
        let r=/x/;r.exec=()=>({0:'x',length:1,index:0,groups:'ab'});
        'x'.replace(r,'$<0>')
    "
        ),
        "a"
    );
}

#[test]
fn gate_match_get_precedes_capture_allocation() {
    assert_eq!(
        eval_string(
            r"
        let r=/x/,t='';r.exec=()=>({length:134217729,get 0(){throw 42}});
        try{'x'.replace(r,'')}catch(e){t=String(e)} t
    "
        ),
        "42"
    );
}

#[test]
fn gate_builtin_exec_reuses_subject() {
    super::super::natives_regexp::SUBJECT_COPIES.set(0);
    assert_eq!(
        eval_string("let r=/x/g;r.tag=1;'x'.repeat(64).replace(r,'y')"),
        "y".repeat(64)
    );
    assert_eq!(super::super::natives_regexp::SUBJECT_COPIES.get(), 1);
}

#[test]
fn gate_unterminated_names_scan_suffix_once() {
    super::super::string_replace::NAME_SCANS.set(0);
    assert_eq!(
        eval_string("'x'.replace(/(?<a>x)/,'$<'.repeat(64)+'$&')"),
        "$<".repeat(64) + "x"
    );
    assert_eq!(super::super::string_replace::NAME_SCANS.get(), 1);
}

#[test]
fn only_object_searches_inherit_symbol_replace() {
    // ECMA-262 §§22.1.3.19 and 22.1.3.20, step 3 in each method.
    // GetMethod runs only when the search value is an Object.
    for method in ["replace", "replaceAll"] {
        let script = format!(
            r"
            const boxed = new String('x');
            String.prototype[Symbol.replace] = function () {{
                return this === boxed ? 'boxed' : 'wrong receiver';
            }};
            'axb'.{method}('x', '-') + ':' + 'axb'.{method}(boxed, '-')
        "
        );
        assert_eq!(eval_string(&script), "a-b:boxed", "{method}");
    }
}
