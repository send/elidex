//! Arithmetic, comparison, bitwise, and unary operator semantics.
//!
//! Extracted from `coerce.rs` to keep that module focused on type coercions.

use super::coerce::{f64_to_int32, f64_to_uint32, to_boolean, to_number, trim_js};
use super::value::{BigIntId, JsValue, VmError};
use super::VmInner;
use num_bigint::BigInt as BigIntValue;
use num_bigint::Sign;

// ---------------------------------------------------------------------------
// Numeric conversion
// ---------------------------------------------------------------------------

/// ToNumeric (ECMA-262 §7.1.3): the result is a Number or a BigInt.
#[inline]
pub(crate) fn to_numeric(vm: &mut VmInner, val: JsValue) -> Result<JsValue, VmError> {
    if let JsValue::Number(_) = val {
        return Ok(val);
    }
    let primitive = vm.to_primitive(val, "number")?;
    if let JsValue::BigInt(_) = primitive {
        return Ok(primitive);
    }
    Ok(JsValue::Number(to_number(vm, primitive)?))
}

/// StringToBigInt (ECMA-262 §7.1.16): `None` where the string is not a
/// StringIntegerLiteral (§7.1.16.1). That grammar has a sign for decimal digits
/// only, and no numeric separators.
pub(crate) fn string_to_bigint(string: &str) -> Option<BigIntValue> {
    let text = trim_js(string);
    if text.is_empty() {
        return Some(BigIntValue::default());
    }
    let (negative, radix, digits) = match text.as_bytes() {
        [b'0', b'x' | b'X', ..] => (false, 16, &text[2..]),
        [b'0', b'o' | b'O', ..] => (false, 8, &text[2..]),
        [b'0', b'b' | b'B', ..] => (false, 2, &text[2..]),
        [b'-', ..] => (true, 10, &text[1..]),
        [b'+', ..] => (false, 10, &text[1..]),
        _ => (false, 10, text),
    };
    // The num-bigint parser also takes `_` and a leading `+`.
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    let value = BigIntValue::parse_bytes(digits.as_bytes(), radix)?;
    Some(if negative { -value } else { value })
}

/// The two operands of a numeric operator, of one type.
pub(crate) enum NumericOperands {
    Numbers(f64, f64),
    BigInts(BigIntId, BigIntId),
}

/// ApplyStringOrNumericBinaryOperator (§13.15.3) steps 3–5: ToNumeric of the
/// left operand, then of the right one, then a TypeError if the types differ.
#[inline]
pub(crate) fn to_numeric_operands(
    vm: &mut VmInner,
    lhs: JsValue,
    rhs: JsValue,
) -> Result<NumericOperands, VmError> {
    if let (JsValue::Number(a), JsValue::Number(b)) = (lhs, rhs) {
        return Ok(NumericOperands::Numbers(a, b));
    }
    let lhs = to_numeric(vm, lhs)?;
    let rhs = to_numeric(vm, rhs)?;
    match (lhs, rhs) {
        (JsValue::Number(a), JsValue::Number(b)) => Ok(NumericOperands::Numbers(a, b)),
        (JsValue::BigInt(a), JsValue::BigInt(b)) => Ok(NumericOperands::BigInts(a, b)),
        _ => Err(VmError::type_error(
            "Cannot mix BigInt and other types, use explicit conversions",
        )),
    }
}

// ---------------------------------------------------------------------------
// Arithmetic operators
// ---------------------------------------------------------------------------

/// Binary numeric operator (-, *, /, %, **).
pub(crate) fn op_numeric_binary(
    vm: &mut VmInner,
    lhs: JsValue,
    rhs: JsValue,
    op: NumericBinaryOp,
) -> Result<JsValue, VmError> {
    let (a, b) = match to_numeric_operands(vm, lhs, rhs)? {
        NumericOperands::Numbers(a, b) => (a, b),
        NumericOperands::BigInts(a, b) => return bigint_binary(vm, a, b, op),
    };
    let result = match op {
        NumericBinaryOp::Sub => a - b,
        NumericBinaryOp::Mul => a * b,
        NumericBinaryOp::Div => a / b,
        NumericBinaryOp::Rem => a % b,
        NumericBinaryOp::Exp => {
            // ECMA-262 §6.1.6.1.3: deviations from IEEE 754 pow
            if b.is_nan() || (a.abs() == 1.0 && b.is_infinite()) {
                f64::NAN
            } else {
                a.powf(b)
            }
        }
    };
    Ok(JsValue::Number(result))
}

/// BigInt binary arithmetic.
fn bigint_binary(
    vm: &mut VmInner,
    ai: BigIntId,
    bi: BigIntId,
    op: NumericBinaryOp,
) -> Result<JsValue, VmError> {
    let a = vm.bigints.get(ai);
    let b = vm.bigints.get(bi);
    let result = match op {
        NumericBinaryOp::Sub => a - b,
        NumericBinaryOp::Mul => a * b,
        NumericBinaryOp::Div => {
            if b.sign() == Sign::NoSign {
                return Err(VmError::range_error("Division by zero"));
            }
            a / b
        }
        NumericBinaryOp::Rem => {
            if b.sign() == Sign::NoSign {
                return Err(VmError::range_error("Division by zero"));
            }
            a % b
        }
        NumericBinaryOp::Exp => {
            if b.sign() == Sign::Minus {
                return Err(VmError::range_error("Exponent must be positive for BigInt"));
            }
            let exp: u32 = b
                .try_into()
                .map_err(|_| VmError::range_error("BigInt exponent too large"))?;
            a.pow(exp)
        }
    };
    let id = vm.bigints.alloc(result);
    Ok(JsValue::BigInt(id))
}

/// Exact comparison of a BigInt against a Number (§6.1.6.2.14).
/// Returns `None` if the Number is NaN, otherwise the ordering.
pub(crate) fn compare_bigint_number(bi: &BigIntValue, n: f64) -> Option<std::cmp::Ordering> {
    use num_traits::FromPrimitive;
    use std::cmp::Ordering;

    if n.is_nan() {
        return None;
    }
    if n == f64::INFINITY {
        return Some(Ordering::Less);
    }
    if n == f64::NEG_INFINITY {
        return Some(Ordering::Greater);
    }

    let n_floor = n.floor();
    let n_bi = BigIntValue::from_f64(n_floor).unwrap();

    match bi.cmp(&n_bi) {
        Ordering::Less => Some(Ordering::Less),
        Ordering::Greater => Some(Ordering::Greater),
        Ordering::Equal => {
            if n == n_floor {
                Some(Ordering::Equal)
            } else {
                Some(Ordering::Less)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum NumericBinaryOp {
    Sub,
    Mul,
    Div,
    Rem,
    Exp,
}

// ---------------------------------------------------------------------------
// Comparison operators (ECMA-262 §7.2.12 IsLessThan)
// ---------------------------------------------------------------------------

/// IsLessThan(x, y, leftFirst) (§7.2.12). `Ok(None)` is its `undefined`.
pub(crate) fn abstract_relational(
    vm: &mut VmInner,
    x: JsValue,
    y: JsValue,
    left_first: bool,
) -> Result<Option<bool>, VmError> {
    if let (JsValue::Number(a), JsValue::Number(b)) = (x, y) {
        return Ok(number_less_than(a, b));
    }
    // Steps 1–2.
    let (px, py) = if left_first {
        let px = vm.to_primitive(x, "number")?;
        (px, vm.to_primitive(y, "number")?)
    } else {
        let py = vm.to_primitive(y, "number")?;
        (vm.to_primitive(x, "number")?, py)
    };
    match (px, py) {
        // Step 3: by code units.
        (JsValue::String(a), JsValue::String(b)) => {
            return Ok(Some(vm.strings.get(a) < vm.strings.get(b)));
        }
        // Steps 4–5.
        (JsValue::BigInt(a), JsValue::String(b)) => {
            let ny = string_to_bigint(&vm.strings.get_utf8(b));
            return Ok(ny.map(|ny| vm.bigints.get(a) < &ny));
        }
        (JsValue::String(a), JsValue::BigInt(b)) => {
            let nx = string_to_bigint(&vm.strings.get_utf8(a));
            return Ok(nx.map(|nx| &nx < vm.bigints.get(b)));
        }
        _ => {}
    }
    // Steps 7–15.
    let nx = to_numeric(vm, px)?;
    let ny = to_numeric(vm, py)?;
    Ok(match (nx, ny) {
        (JsValue::BigInt(a), JsValue::BigInt(b)) => Some(vm.bigints.get(a) < vm.bigints.get(b)),
        (JsValue::BigInt(a), _) => {
            let n = to_number(vm, ny)?;
            compare_bigint_number(vm.bigints.get(a), n).map(std::cmp::Ordering::is_lt)
        }
        (_, JsValue::BigInt(b)) => {
            let n = to_number(vm, nx)?;
            compare_bigint_number(vm.bigints.get(b), n).map(std::cmp::Ordering::is_gt)
        }
        _ => number_less_than(to_number(vm, nx)?, to_number(vm, ny)?),
    })
}

/// Number::lessThan (§6.1.6.1.12).
#[inline]
fn number_less_than(x: f64, y: f64) -> Option<bool> {
    if x.is_nan() || y.is_nan() {
        None
    } else {
        Some(x < y)
    }
}

// ---------------------------------------------------------------------------
// Bitwise operators
// ---------------------------------------------------------------------------

/// Bitwise binary operator.
pub(crate) fn op_bitwise(
    vm: &mut VmInner,
    lhs: JsValue,
    rhs: JsValue,
    op: BitwiseOp,
) -> Result<JsValue, VmError> {
    let (x, y) = match to_numeric_operands(vm, lhs, rhs)? {
        NumericOperands::Numbers(x, y) => (x, y),
        NumericOperands::BigInts(a, b) => return bigint_bitwise(vm, a, b, op),
    };
    let count = || f64_to_uint32(y) & 0x1f;
    Ok(match op {
        BitwiseOp::And => JsValue::Number(f64::from(f64_to_int32(x) & f64_to_int32(y))),
        BitwiseOp::Or => JsValue::Number(f64::from(f64_to_int32(x) | f64_to_int32(y))),
        BitwiseOp::Xor => JsValue::Number(f64::from(f64_to_int32(x) ^ f64_to_int32(y))),
        BitwiseOp::Shl => JsValue::Number(f64::from(f64_to_int32(x) << count())),
        BitwiseOp::Shr => JsValue::Number(f64::from(f64_to_int32(x) >> count())),
        BitwiseOp::UShr => JsValue::Number(f64::from(f64_to_uint32(x) >> count())),
    })
}

/// BigInt binary bitwise operators and shifts.
fn bigint_bitwise(
    vm: &mut VmInner,
    ai: BigIntId,
    bi: BigIntId,
    op: BitwiseOp,
) -> Result<JsValue, VmError> {
    let a = vm.bigints.get(ai);
    let b = vm.bigints.get(bi);
    let result = match op {
        BitwiseOp::And => a & b,
        BitwiseOp::Or => a | b,
        BitwiseOp::Xor => a ^ b,
        BitwiseOp::Shl => {
            let shift: i64 = b
                .try_into()
                .map_err(|_| VmError::range_error("BigInt shift amount too large"))?;
            if shift >= 0 {
                a.clone() << shift.cast_unsigned()
            } else {
                a.clone() >> (-shift).cast_unsigned()
            }
        }
        BitwiseOp::Shr => {
            let shift: i64 = b
                .try_into()
                .map_err(|_| VmError::range_error("BigInt shift amount too large"))?;
            if shift >= 0 {
                a.clone() >> shift.cast_unsigned()
            } else {
                a.clone() << (-shift).cast_unsigned()
            }
        }
        BitwiseOp::UShr => {
            return Err(VmError::type_error(
                "BigInt does not support unsigned right shift",
            ));
        }
    };
    let id = vm.bigints.alloc(result);
    Ok(JsValue::BigInt(id))
}

#[derive(Clone, Copy)]
pub(crate) enum BitwiseOp {
    And,
    Or,
    Xor,
    Shl,
    Shr,
    UShr,
}

// ---------------------------------------------------------------------------
// Unary operators
// ---------------------------------------------------------------------------

/// Unary `-` (negate).
pub(crate) fn op_neg(vm: &mut VmInner, val: JsValue) -> Result<JsValue, VmError> {
    let numeric = to_numeric(vm, val)?;
    if let JsValue::BigInt(id) = numeric {
        let v = -vm.bigints.get(id).clone();
        let new_id = vm.bigints.alloc(v);
        return Ok(JsValue::BigInt(new_id));
    }
    // A Number, which ToNumber returns as it is.
    Ok(JsValue::Number(-to_number(vm, numeric)?))
}

/// Unary `+` (ToNumber).
pub(crate) fn op_pos(vm: &mut VmInner, val: JsValue) -> Result<JsValue, VmError> {
    if matches!(val, JsValue::BigInt(_)) {
        return Err(VmError::type_error(
            "Cannot convert a BigInt value to a number",
        ));
    }
    Ok(JsValue::Number(to_number(vm, val)?))
}

/// Unary `!` (logical NOT).
pub(crate) fn op_not(vm: &VmInner, val: JsValue) -> JsValue {
    JsValue::Boolean(!to_boolean(vm, val))
}

/// Unary `~` (bitwise NOT).
pub(crate) fn op_bitnot(vm: &mut VmInner, val: JsValue) -> Result<JsValue, VmError> {
    let numeric = to_numeric(vm, val)?;
    if let JsValue::BigInt(id) = numeric {
        let v = !vm.bigints.get(id).clone();
        let new_id = vm.bigints.alloc(v);
        return Ok(JsValue::BigInt(new_id));
    }
    let number = to_number(vm, numeric)?;
    Ok(JsValue::Number(f64::from(!f64_to_int32(number))))
}

/// Unary `void` — always returns undefined.
pub(crate) fn op_void() -> JsValue {
    JsValue::Undefined
}
