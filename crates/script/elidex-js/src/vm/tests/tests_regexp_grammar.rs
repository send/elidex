//! ECMA-262 §22.2.1 productions, then §22.2.1.1 early errors in spec order.
//! Columns: rule, regexp/ handler, flags (- = none), valid, invalid,
//! BrowserCompat literal acceptance on b0607b27f (one bit per example).
//! Handlers describe the syntax parser. At runtime only non-Unicode core
//! invokes it. regress checks Unicode properties, modifiers and range order.
//! The count limit cannot be materialized in a VM test. The Pattern-count
//! row uses a missing closing parenthesis, with the limit tested separately.
use super::super::{value::JsValue, Vm};

const CASES: &str = r###"
Pattern parse_disjunction - (a) (a 10
Disjunction parse_disjunction_inner - a|b a|+ 10
Alternative parse_alternative - a||b a|* 10
Term parse_term - a+ +a 10
Assertion parse_lookaround - ^\b(?=a)(?!b)(?<=c)(?<!d)\B$ (?=a)? 11
Quantifier parse_quantifier - a*?b+?c?? a** 10
QuantifierPrefix try_parse_braced_quantifier - a{2}b{1,}c{1,3} a{2,1} 10
Atom parse_atom - (?:.)(a) (?a) 10
RegularExpressionModifiers parse_group - (?im-s:a) (?i-i:a) 10
RegularExpressionModifier parse_group - (?s:.) (?g:.) 10
SyntaxCharacter parse_atom - \]\}\{ ] 11
PatternCharacter parse_atom - x a{ 11
AtomEscape parse_escape - (a)\1 \2 11
CharacterEscape parse_escape_kind - \cA\0\x41 \c1 11
ControlEscape parse_escape_kind - \f\n\r\t\v \F 11
GroupSpecifier parse_group - (?<a>x) (?<>x) 10
GroupName parse_group_name_raw - (?<a>x)\k<a> (?<a>x)\k<> 10
RegExpIdentifierName parse_group_name_raw - (?<$a_0>x) (?<0a>x) 10
RegExpIdentifierStart parse_group_name_raw - (?<ͺ>x) (?<->x) 10
RegExpIdentifierPart parse_group_name_raw - (?<aͺ>x) (?<a->x) 10
RegExpUnicodeEscapeSequence parse_unicode_escape_value - (?<\u{0000061}>x) (?<\u{110000}>x) 10
UnicodeLeadSurrogate validate_non_unicode - (?<𝒜>x) (?<😀>x) 00
UnicodeTrailSurrogate validate_non_unicode - (?<a𝒜>x) (?<a😀>x) 00
HexLeadSurrogate parse_group_name_unicode_escape - (?<\uD835\uDC9C>x) (?<\uD835>x) 10
HexTrailSurrogate parse_group_name_unicode_escape - (?<\uD835\uDC9C>x) (?<\uDC9C>x) 10
HexNonSurrogate parse_unicode_escape_value - \u0041 \u004 11
IdentityEscape parse_escape_kind - \$ \ͺ 11
DecimalEscape validate_backreferences - (x)\1 (x)\2 11
CharacterClassEscape parse_escape_kind - \d\D\s\S\w\W \p 11
UnicodePropertyValueExpression parse_unicode_property u \p{gc=Lu} \p{gc=ZZ} 10
UnicodePropertyName parse_unicode_property u \p{Script=Latin} \p{Unknown=Latin} 10
UnicodePropertyNameCharacters parse_unicode_property u \p{Script_Extensions=Latin} \p{Script-Extensions=Latin} 10
UnicodePropertyValue parse_unicode_property u \P{sc=Latn} \p{sc=} 10
LoneUnicodePropertyNameOrValue unicode_property::validate u \p{Letter} \p{NotAProperty} 10
UnicodePropertyValueCharacters parse_unicode_property u \p{Uppercase_Letter} \p{Uppercase-Letter} 10
UnicodePropertyValueCharacter parse_unicode_property u \p{sc=Latin} \p{sc=Latin!} 10
UnicodePropertyNameCharacter parse_unicode_property u \p{General_Category=L} \p{General1=L} 10
CharacterClass parse_char_class - [^a] [a-\w] 11
ClassContents parse_char_class_inner - [] [b-a] 10
NonemptyClassRanges parse_char_class_inner - [a-z] [\d-z] 11
NonemptyClassRangesNoDash parse_char_class_inner - [0a-z] [0a-\w] 11
ClassAtom parse_class_atom - [-a] [z-a] 10
ClassAtomNoDash parse_class_atom - [a\]] [\a] 11
ClassEscape parse_class_escape_prefix u [\b\-\d] [\c1] 10
ClassSetExpression parse_class_set_expression v [ab] [a&&b--c] 10
ClassUnion parse_class_set_expression v [a-z0] [a&&] 11
ClassIntersection parse_class_set_expression v [a&&b&&c] [a&&&b] 11
ClassSubtraction parse_class_set_expression v [a--b--c] [a---b] 00
ClassSetRange parse_class_set_expression v [a-z] [z-a] 10
ClassSetOperand parse_v_class_atom v [[a]&&\d] [[a]&&] 11
NestedClass parse_v_class_atom v [[^a]--[b]] [[a]--] 11
ClassStringDisjunction parse_string_alternative v [\q{ab}] [\q{x] 11
ClassStringDisjunctionContents parse_string_alternative v [\q{a|bc}] [\q{a|b] 11
ClassString parse_string_alternative v [\q{|x}] [\q{(}] 11
NonEmptyClassString parse_string_alternative v [\q{xy}] [\q{a-}] 11
ClassSetCharacter parse_v_class_atom v [\b\&] [!!] 11
ClassSetReservedDoublePunctuator parse_v_class_atom v [!] [##] 11
ClassSetSyntaxCharacter parse_v_class_atom v [\(] [(] 11
ClassSetReservedPunctuator parse_v_class_atom v [\!] [\a] 11
EE-Pattern-count parse_group - (a)(b) ( 10
EE-Pattern-names parse_disjunction_inner - (?<a>x)|(?<a>y) (?<a>x)(?<a>y) 10
EE-QuantifierPrefix-order try_parse_braced_quantifier - a{1,2} a{2,1} 10
EE-Atom-repeat parse_group - (?i:x) (?ii:x) 10
EE-Atom-empty parse_group - (?-i:x) (?-:x) 10
EE-Atom-left parse_group - (?i-s:x) (?ii-s:x) 10
EE-Atom-right parse_group - (?i-s:x) (?i-ss:x) 10
EE-Atom-overlap parse_group - (?i-m:x) (?i-i:x) 10
EE-AtomEscape-name validate_backreferences - (?<a>x)\k<a> (?<a>x)\k<b> 10
EE-AtomEscape-number validate_backreferences - \1(x) \2(x) 11
EE-NonemptyClassRanges-class parse_char_class_inner - [a-z] [\d-z] 11
EE-NonemptyClassRanges-order parse_char_class_inner - [a-z] [z-a] 10
EE-NonemptyClassRangesNoDash-class parse_char_class_inner - [0a-z] [0a-\d] 11
EE-NonemptyClassRangesNoDash-order parse_char_class_inner - [0a-z] [0z-a] 10
EE-RegExpIdentifierStart-escape parse_group_name_raw - (?<\u0061>x) (?<\u0030>x) 10
EE-RegExpIdentifierStart-pair parse_group_name_raw - (?<𝒜>x) (?<😀>x) 00
EE-RegExpIdentifierPart-escape parse_group_name_raw - (?<a\u0030>x) (?<a\u002D>x) 10
EE-RegExpIdentifierPart-pair parse_group_name_raw - (?<a𝒜>x) (?<a😀>x) 00
EE-Property-name unicode_property::validate u \p{gc=L} \p{foo=L} 10
EE-Property-value unicode_property::validate u \p{sc=Latin} \p{sc=Letter} 10
EE-Property-lone unicode_property::validate u \p{ASCII} \p{Latin} 10
EE-Property-strings unicode_property::validate u \p{Emoji} \p{Basic_Emoji} 10
EE-CharacterClassEscape-strings parse_escape v \p{Basic_Emoji} \P{Basic_Emoji} 11
EE-CharacterClass-strings parse_class_set_expression v [^\q{a}] [^\q{ab}] 11
EE-NestedClass-strings parse_v_class_atom v [[^\q{a}]] [[^\q{ab}]] 11
EE-ClassSetRange-order parse_class_set_expression v [a-b] [b-a] 10
"###;

fn accepts(vm: &mut Vm, expr: &str) -> bool {
    let source = format!(
        "try {{ {expr}; true }} catch(e) {{ if(e.name !== 'SyntaxError') throw e; false }}"
    );
    match vm.eval(&source) {
        Ok(JsValue::Boolean(value)) => value,
        other => panic!("{expr}: {other:?}"),
    }
}

#[test]
fn regexp_grammar_table() {
    #[cfg(feature = "engine")]
    let mut core = Vm::new_with_mode(elidex_plugin::EngineMode::BrowserCore);
    #[cfg(not(feature = "engine"))]
    let mut core = Vm::new();
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    let mut compat = Vm::new_with_mode(elidex_plugin::EngineMode::BrowserCompat);
    let mut failures = Vec::new();
    assert_eq!(CASES.trim().lines().count(), 59 + 26);
    for row in CASES.trim().lines() {
        let fields: Vec<_> = row.split_whitespace().collect();
        let [rule, _, flags, good, bad, baseline] = fields[..] else {
            panic!("{row}")
        };
        let flags = if flags == "-" { "" } else { flags };
        for (index, pattern) in [good, bad].into_iter().enumerate() {
            if pattern.contains(['𝒜', '😀']) {
                let units: Vec<_> = pattern.encode_utf16().collect();
                assert_eq!(
                    crate::regexp::validate_non_unicode(&units).is_ok(),
                    index == 0,
                    "{rule}"
                );
            }
            let main = baseline.as_bytes()[index] == b'1';
            let literal = format!("/{pattern}/{flags}");
            let constructor = format!("RegExp({pattern:?}, '{flags}')");
            for (expr, call) in [(&literal, false), (&constructor, true)] {
                // #11-vm-regexp-v-flag-dropped: constructors reject v and
                // literals retain the existing decoder. Raw supplementary
                // names are rejected by regress (#11-regexp-group-name-outside-bmp-rejected).
                let expected = if flags == "v" {
                    !call && main
                } else {
                    index == 0 && !pattern.contains('𝒜')
                };
                if accepts(&mut core, expr) != expected {
                    failures.push(format!("{rule} core {expr} expected {expected}"));
                }
                #[cfg(all(feature = "engine", feature = "compat-webapi"))]
                if accepts(&mut compat, expr) != (main && !(call && flags == "v")) {
                    failures.push(format!("{rule} compat {expr} main {main}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
