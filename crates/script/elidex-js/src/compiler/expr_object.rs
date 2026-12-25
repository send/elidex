//! Object literal and accessor (getter/setter) compilation.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::opcode::Op;
use crate::scope::ScopeAnalysis;

use super::expr::{compile_expr, compile_function_value, compile_property_key, FunctionCreation};
use super::function::FunctionCompiler;
use super::resolve::FunctionScope;
use super::CompileError;

/// Compile the value of an `Init` property.  A method-shorthand value
/// is created by DefineMethod (ECMA-262 §15.4.4) — or, for a generator /
/// async method, MethodDefinitionEvaluation (§15.4.5) — so it is a
/// [`FunctionCreation::Method`]; a `key: function(){}` value stays an
/// ordinary expression.
fn compile_property_value(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    property: &Property,
    value: NodeId<Expr>,
) -> Result<(), CompileError> {
    if property.flags.method() {
        compile_function_value(
            fc,
            prog,
            analysis,
            func_scopes,
            value,
            FunctionCreation::Method,
        )
    } else {
        compile_expr(fc, prog, analysis, func_scopes, value)
    }
}

/// Compile an object literal expression.
pub(super) fn compile_object_expr(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    properties: &[Property],
) -> Result<(), CompileError> {
    fc.emit(Op::CreateObject);
    for prop in properties {
        if prop.flags.is_spread() {
            // The spread expression is stored in `key` (as Computed(expr)),
            // not in `value` (which is None for spread properties).
            if let PropertyKey::Computed(expr_id) = &prop.key {
                compile_expr(fc, prog, analysis, func_scopes, *expr_id)?;
                fc.emit_u16(Op::SpreadObject, 0);
            }
            continue;
        }
        if prop.flags.is_proto_setter() {
            // §13.2.5.6 steps 5–7 evaluate without inferring a function name.
            let value = prop.value.ok_or_else(|| CompileError {
                kind: super::CompileErrorKind::Syntax,
                message: "missing prototype value".into(),
            })?;
            compile_expr(fc, prog, analysis, func_scopes, value)?;
            fc.emit(Op::SetLiteralPrototype);
            continue;
        }
        let name = compile_property_key(fc, prog, analysis, func_scopes, &prop.key)?;
        match prop.kind {
            PropertyKind::Init => {
                if let Some(value) = prop.value {
                    compile_property_value(fc, prog, analysis, func_scopes, prop, value)?;
                } else {
                    fc.emit(Op::PushUndefined);
                }
                if let Some(idx) = name {
                    fc.emit_u32(Op::DefineProperty, idx);
                } else {
                    fc.emit(Op::DefineComputedProperty);
                }
            }
            PropertyKind::Get | PropertyKind::Set => {
                let value = prop.value.ok_or_else(|| CompileError {
                    kind: super::CompileErrorKind::Syntax,
                    message: "missing accessor function".into(),
                })?;
                // §15.4.5 MethodDefinitionEvaluation never calls MakeConstructor.
                compile_function_value(
                    fc,
                    prog,
                    analysis,
                    func_scopes,
                    value,
                    FunctionCreation::Method,
                )?;
                let get = matches!(prop.kind, PropertyKind::Get);
                if let Some(idx) = name {
                    fc.emit_u32_u8(
                        if get {
                            Op::DefineGetter
                        } else {
                            Op::DefineSetter
                        },
                        idx,
                        1,
                    );
                } else {
                    fc.emit_u8(
                        if get {
                            Op::DefineComputedGetter
                        } else {
                            Op::DefineComputedSetter
                        },
                        1,
                    );
                }
            }
        }
    }
    Ok(())
}
