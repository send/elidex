//! The number of each core instruction (`Op`).
//!
//! A core PR outside the LegacySemantics program that adds or removes a core
//! instruction renews the table, with the diff in its review; a PR of that
//! program never does (`docs/plans/2026-12-vm-legacy-semantics.md` §6).

use super::opcode::Op;

const CORE: &[(&str, u8)] = &[
    ("PushUndefined", 0),
    ("PushNull", 1),
    ("PushTrue", 2),
    ("PushFalse", 3),
    ("PushI8", 4),
    ("PushConst", 5),
    ("Dup", 6),
    ("Pop", 7),
    ("PopCompletion", 8),
    ("Swap", 9),
    ("PopUnder", 10),
    ("GetLocal", 11),
    ("SetLocal", 12),
    ("CheckTdz", 13),
    ("InitLocal", 14),
    ("GetUpvalue", 15),
    ("SetUpvalue", 16),
    ("GetGlobal", 17),
    ("SetGlobal", 18),
    ("ResolveGlobal", 19),
    ("SetGlobalRef", 20),
    ("InitializeGlobalBinding", 21),
    ("GlobalDeclarationInstantiation", 22),
    ("GetProp", 23),
    ("SetProp", 24),
    ("GetElem", 25),
    ("GetElemRef", 26),
    ("SetElem", 27),
    ("DeleteProp", 28),
    ("DeleteElem", 29),
    ("GetPrivate", 30),
    ("SetPrivate", 31),
    ("PrivateIn", 32),
    ("GetSuperProp", 33),
    ("SetSuperProp", 34),
    ("GetSuperElem", 35),
    ("Add", 36),
    ("Sub", 37),
    ("Mul", 38),
    ("Div", 39),
    ("Mod", 40),
    ("Exp", 41),
    ("BitAnd", 42),
    ("BitOr", 43),
    ("BitXor", 44),
    ("Shl", 45),
    ("Shr", 46),
    ("UShr", 47),
    ("Eq", 48),
    ("NotEq", 49),
    ("StrictEq", 50),
    ("StrictNotEq", 51),
    ("Lt", 52),
    ("LtEq", 53),
    ("Gt", 54),
    ("GtEq", 55),
    ("Instanceof", 56),
    ("In", 57),
    ("Neg", 58),
    ("Pos", 59),
    ("Not", 60),
    ("BitNot", 61),
    ("TypeOf", 62),
    ("TypeOfGlobal", 63),
    ("Void", 64),
    ("IncLocal", 65),
    ("DecLocal", 66),
    ("IncGlobal", 67),
    ("DecGlobal", 68),
    ("IncProp", 69),
    ("DecProp", 70),
    ("IncElem", 71),
    ("DecElem", 72),
    ("Jump", 73),
    ("JumpIfFalse", 74),
    ("JumpIfTrue", 75),
    ("JumpIfNullish", 76),
    ("JumpIfNotNullish", 77),
    ("Call", 78),
    ("CallMethod", 79),
    ("New", 80),
    ("CallSpread", 81),
    ("CallMethodSpread", 82),
    ("NewSpread", 83),
    ("Return", 84),
    ("ReturnUndefined", 85),
    ("PushThis", 86),
    ("Closure", 87),
    ("CreateObject", 88),
    ("DefineProperty", 89),
    ("DefineComputedProperty", 90),
    ("DefineComputedMethod", 91),
    ("DefineGetter", 92),
    ("DefineSetter", 93),
    ("DefineComputedGetter", 94),
    ("DefineComputedSetter", 95),
    ("ToPropertyKey", 96),
    ("SetFunctionName", 97),
    ("SpreadObject", 98),
    ("CreateArray", 99),
    ("ArrayPush", 100),
    ("ArraySpread", 101),
    ("ArrayHole", 102),
    ("TemplateConcat", 103),
    ("TaggedTemplate", 104),
    ("GetIterator", 105),
    ("YieldStar", 106),
    ("IteratorNext", 107),
    ("IteratorSkip", 108),
    ("RequireObjectCoercible", 109),
    ("IteratorClose", 110),
    ("IteratorCloseThrow", 111),
    ("GetAsyncIterator", 112),
    ("AsyncIteratorNext", 113),
    ("UnpackAsyncStep", 114),
    ("AsyncIteratorReturn", 115),
    ("CheckIteratorReturn", 116),
    ("IteratorRest", 117),
    ("PushExceptionHandler", 118),
    ("PopExceptionHandler", 119),
    ("Throw", 120),
    ("ThrowTypeError", 121),
    ("PushException", 122),
    ("BeginFinally", 123),
    ("EndFinally", 124),
    ("CreateClass", 125),
    ("DefineMethod", 126),
    ("DefineField", 127),
    ("SetInstanceElements", 128),
    ("InitializeFields", 129),
    ("SuperCall", 130),
    ("SuperCallSpread", 131),
    ("SetPrototype", 132),
    ("SetLiteralPrototype", 133),
    ("AssertConstructor", 134),
    ("CreateArguments", 135),
    ("Yield", 136),
    ("Await", 137),
    ("NewTarget", 138),
    ("ImportMeta", 139),
    ("DynamicImport", 140),
    ("Debugger", 141),
    ("GetModuleVar", 142),
    ("SwitchJump", 143),
    ("ForInIterator", 144),
    ("ForInNext", 145),
    ("IncrementNumeric", 146),
    ("DecrementNumeric", 147),
    ("CloseLocal", 148),
    ("FreshLocal", 149),
    ("Wide", 150),
    ("ToNumeric", 151),
    ("HoldException", 152),
    ("NewPrivateName", 153),
    ("DefinePrivateField", 154),
    ("GetPrivateRef", 155),
    ("IncPrivate", 156),
    ("DecPrivate", 157),
    ("SetInstanceBrand", 158),
    ("AddPrivateBrand", 159),
    ("CheckPrivateBrand", 160),
    ("CheckPrivateBrandRef", 161),
    ("SetPrivateAccessor", 162),
    ("SetModuleVar", 163),
    ("InitModuleVar", 164),
    ("IncModuleVar", 165),
    ("DecModuleVar", 166),
];

#[test]
fn core_instructions_keep_their_numbers() {
    for (i, &(name, byte)) in CORE.iter().enumerate() {
        assert_eq!(usize::from(byte), i, "the table has a gap at {name}");
        let op = Op::from_byte(byte);
        assert_eq!(
            op.map(|op| format!("{op:?}")).as_deref(),
            Some(name),
            "byte {byte}"
        );
        assert_eq!(op.map(Op::to_byte), Some(byte), "{name}");
    }
}

/// The instructions of LegacySemantics, which follow `CORE` in a build that has
/// them.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
const LEGACY: &[(&str, u8)] = &[("LegacySetGlobalRef", 167)];
#[cfg(not(all(feature = "engine", feature = "compat-webapi")))]
const LEGACY: &[(&str, u8)] = &[];

#[test]
fn only_legacy_instructions_follow_the_table() {
    for byte in CORE.len()..=usize::from(u8::MAX) {
        let byte = u8::try_from(byte).expect("the range ends at u8::MAX");
        let expected = LEGACY
            .get(usize::from(byte) - CORE.len())
            .map(|&(name, at)| {
                assert_eq!(at, byte, "{name}");
                name
            });
        let found = Op::from_byte(byte).map(|op| format!("{op:?}"));
        assert_eq!(found.as_deref(), expected, "byte {byte}");
    }
}
