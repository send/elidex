//! Bytecode disassembler for debugging and testing.

use std::fmt::{self, Write as _};

use super::compiled::{CompiledFunction, CompiledScript, Constant, FunctionName};
use super::control::{destination, handler_pc, word};
use super::module::CompiledModule;
use super::opcode::Op;

/// Disassemble a compiled script into a human-readable string.
#[must_use]
pub fn disassemble_script(script: &CompiledScript) -> String {
    let mut out = String::new();
    out.push_str("=== Script ===\n");
    disassemble_function(&script.top_level, "<script>", &mut out, 0);
    out
}

/// Disassemble the two functions of a compiled module, one after the other.
#[must_use]
pub fn disassemble_module(module: &CompiledModule) -> String {
    let mut out = String::new();
    out.push_str("=== Module ===\n");
    disassemble_function(&module.instantiation, "<instantiation>", &mut out, 0);
    out.push('\n');
    disassemble_function(&module.body, "<body>", &mut out, 0);
    out
}

/// Disassemble a single function.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]
fn disassemble_function(func: &CompiledFunction, name: &str, out: &mut String, indent: usize) {
    let prefix = " ".repeat(indent);
    let _ = writeln!(
        out,
        "{prefix}--- {name} (locals={}, params={}, upvalues={}{}{}{}) ---",
        func.local_count,
        func.param_count,
        func.upvalues.len(),
        if func.is_async { ", async" } else { "" },
        if func.is_generator { ", generator" } else { "" },
        if func.is_strict { ", strict" } else { "" },
    );

    let mut pc = 0usize;
    while pc < func.bytecode.len() {
        let byte = func.bytecode[pc];
        let Some(op) = Op::from_byte(byte) else {
            let _ = writeln!(out, "{prefix}  {pc:04}: <invalid 0x{byte:02x}>");
            pc += 1;
            continue;
        };

        let operand_size = op.operand_size();
        let mut operand_str = String::new();

        match operand_size {
            0 | 6..=7 | 10.. => {}
            1 => {
                if pc + 1 < func.bytecode.len() {
                    let val = func.bytecode[pc + 1];
                    if matches!(op, Op::PushI8) {
                        operand_str = format!(" {}", val as i8);
                    } else {
                        operand_str = format!(" {val}");
                    }
                }
            }
            2 => {
                if pc + 2 < func.bytecode.len() {
                    let val = read_u16(&func.bytecode, pc + 1);
                    operand_str = format!(" {val}");
                }
            }
            3 => {
                if pc + 4 <= func.bytecode.len() {
                    let slot = read_u16(&func.bytecode, pc + 1);
                    let flag = func.bytecode[pc + 3];
                    operand_str = format!(" {slot}, {flag}");
                }
            }
            5 => {
                if pc + 6 <= func.bytecode.len() {
                    if matches!(op, Op::Call | Op::CallMethod) {
                        let argc = func.bytecode[pc + 1];
                        let ic = word(&func.bytecode, pc + 2);
                        operand_str = format!(" argc={argc}, ic={ic}");
                    } else {
                        let name = word(&func.bytecode, pc + 1);
                        let flag = func.bytecode[pc + 5];
                        operand_str = format!(" {name}, {flag}");
                    }
                }
            }
            8 if op == Op::PushExceptionHandler => {
                if pc + 9 <= func.bytecode.len() {
                    let catch = handler_pc(word(&func.bytecode, pc + 1));
                    let finally = handler_pc(word(&func.bytecode, pc + 5));
                    operand_str = format!(" catch={catch:?}, finally={finally:?}");
                }
            }
            8 | 9 => {
                if pc + operand_size < func.bytecode.len() {
                    let name = word(&func.bytecode, pc + 1);
                    let ic = word(&func.bytecode, pc + 5);
                    operand_str = format!(" {name}, ic={ic}");
                    if operand_size == 9 {
                        let _ = write!(operand_str, ", {}", func.bytecode[pc + 9]);
                    }
                    if let Some(constant) = func.constants.get(name as usize) {
                        let _ = write!(operand_str, " ; {}", format_constant(constant));
                    }
                }
            }
            4 if matches!(
                op,
                Op::Jump
                    | Op::JumpIfTrue
                    | Op::JumpIfFalse
                    | Op::JumpIfNullish
                    | Op::JumpIfNotNullish
            ) =>
            {
                if pc + 5 <= func.bytecode.len() {
                    let offset = word(&func.bytecode, pc + 1).cast_signed();
                    if let Ok(end) = u32::try_from(pc + 5) {
                        let target = destination(end, offset);
                        operand_str = format!(" {offset} (-> {target})");
                    }
                }
            }
            4 => {
                if pc + 5 <= func.bytecode.len() {
                    let index = word(&func.bytecode, pc + 1);
                    operand_str = format!(" {index}");
                    if op != Op::TemplateConcat {
                        if let Some(constant) = func.constants.get(index as usize) {
                            let _ = write!(operand_str, " ; {}", format_constant(constant));
                        }
                    }
                }
            }
        }

        let _ = writeln!(out, "{prefix}  {pc:04}: {op:?}{operand_str}");
        pc += 1 + operand_size;
    }

    // Disassemble nested functions.
    for (i, constant) in func.constants.iter().enumerate() {
        if let Constant::Function(nested) = constant {
            let nested_name = match &nested.name {
                FunctionName::Source(units) if !units.is_empty() => String::from_utf16_lossy(units),
                _ => format!("<fn#{i}>"),
            };
            out.push('\n');
            disassemble_function(nested, &nested_name, out, indent + 2);
        }
    }
}

/// Format a constant for display.
fn format_constant(c: &Constant) -> String {
    match c {
        Constant::Number(n) => format!("{n}"),
        Constant::Wtf16(v) => format!("\"{}\"", String::from_utf16_lossy(v)),
        Constant::BigInt(s) => format!("{s}n"),
        Constant::Function(_) | Constant::RegisteredFunction(_) => "<function>".to_string(),
        Constant::RegExp { pattern, flags } => format!("/{pattern}/{flags}"),
        Constant::TemplateObject { .. } => "<template>".to_string(),
        Constant::GlobalDeclarations(declarations) => {
            let list = |names: &[Vec<u16>]| {
                let names: Vec<_> = names.iter().map(|n| String::from_utf16_lossy(n)).collect();
                names.join(", ")
            };
            let lexical: Vec<_> = declarations
                .lexical
                .iter()
                .map(|(name, constant)| {
                    let kind = if *constant { "const " } else { "" };
                    format!("{kind}{}", String::from_utf16_lossy(name))
                })
                .collect();
            format!(
                "functions: [{}], vars: [{}], lexical: [{}]",
                list(&declarations.functions),
                list(&declarations.vars),
                lexical.join(", ")
            )
        }
    }
}

/// Read a little-endian u16 from bytecode at the given offset.
fn read_u16(bytecode: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytecode[offset], bytecode[offset + 1]])
}

/// Display implementation for `CompiledScript`.
impl fmt::Display for CompiledScript {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&disassemble_script(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytecode::compiled::CompiledFunction;
    use crate::bytecode::source_map::SourceMap;

    fn simple_function(bytecode: Vec<u8>, constants: Vec<Constant>) -> CompiledFunction {
        CompiledFunction {
            bytecode,
            constants,
            local_count: 0,
            param_count: 0,
            length: 0,
            upvalues: Vec::new(),
            source_map: SourceMap::new(),
            name: FunctionName::default(),
            module: None,
            span: crate::span::Span::empty(0),
            exception_handlers: Vec::new(),
            is_async: false,
            is_generator: false,
            is_arrow: false,
            is_strict: false,
            needs_arguments: false,
            has_rest_param: false,
            is_class_ctor: false,
            is_derived_ctor: false,
            has_construct: false,
            observes_this_environment: false,
            ic_slots: Vec::new(),
            call_ic_slots: Vec::new(),
        }
    }

    #[test]
    fn disasm_empty() {
        let script = CompiledScript {
            top_level: simple_function(vec![], vec![]),
            source: "".into(),
            line_starts: vec![0],
        };
        let output = disassemble_script(&script);
        assert!(output.contains("<script>"));
        assert!(output.contains("locals=0"));
    }

    #[test]
    fn disasm_push_const() {
        let script = CompiledScript {
            top_level: simple_function(
                vec![Op::PushConst as u8, 0, 0, 0, 0, Op::Return as u8],
                vec![Constant::Number(42.0)],
            ),
            source: "".into(),
            line_starts: vec![0],
        };
        let output = disassemble_script(&script);
        assert!(output.contains("PushConst"));
        assert!(output.contains("42"));
        assert!(output.contains("Return"));
    }

    #[test]
    fn index_width_decodes_mixed_operands_and_following_return() {
        let mut code = vec![Op::GetProp as u8];
        code.extend_from_slice(&65_536u32.to_le_bytes());
        code.extend_from_slice(&65_537u32.to_le_bytes());
        code.extend_from_slice(&[Op::CallMethod as u8, 3]);
        code.extend_from_slice(&65_538u32.to_le_bytes());
        code.push(Op::DefineGetter as u8);
        code.extend_from_slice(&65_539u32.to_le_bytes());
        code.extend_from_slice(&[1, Op::IncLocal as u8, 2, 0, 1, Op::GetGlobal as u8]);
        code.extend_from_slice(&65_540u32.to_le_bytes());
        code.extend_from_slice(&65_541u32.to_le_bytes());
        code.push(Op::SetGlobal as u8);
        code.extend_from_slice(&65_542u32.to_le_bytes());
        code.extend_from_slice(&65_543u32.to_le_bytes());
        code.push(Op::DecGlobal as u8);
        code.extend_from_slice(&65_544u32.to_le_bytes());
        code.extend_from_slice(&65_545u32.to_le_bytes());
        code.extend_from_slice(&[1, Op::Return as u8]);
        let script = CompiledScript {
            top_level: simple_function(code, vec![]),
            source: "".into(),
            line_starts: vec![0],
        };
        let output = disassemble_script(&script);
        for line in [
            "0000: GetProp 65536, ic=65537",
            "0009: CallMethod argc=3, ic=65538",
            "0015: DefineGetter 65539, 1",
            "0021: IncLocal 2, 1",
            "0025: GetGlobal 65540, ic=65541",
            "0034: SetGlobal 65542, ic=65543",
            "0043: DecGlobal 65544, ic=65545, 1",
            "0053: Return",
        ] {
            assert!(output.contains(line), "{output}");
        }
    }

    #[test]
    fn branch_width_handler_and_next_instruction() {
        let mut code = vec![Op::PushExceptionHandler as u8];
        code.extend_from_slice(&65_535u32.to_le_bytes());
        code.extend_from_slice(&u32::MAX.to_le_bytes());
        code.push(Op::JumpIfNullish as u8);
        code.extend_from_slice(&(-14i32).to_le_bytes());
        code.push(Op::Return as u8);
        let script = CompiledScript {
            top_level: simple_function(code, vec![]),
            source: "".into(),
            line_starts: vec![0],
        };
        let output = disassemble_script(&script);
        assert!(output.contains("catch=Some(65535), finally=None"));
        assert!(output.contains("0009: JumpIfNullish -14 (-> 0)"));
        assert!(output.contains("0014: Return"));
    }

    #[test]
    fn disasm_jump() {
        let script = CompiledScript {
            top_level: simple_function(vec![Op::Jump as u8, 1, 0, 0, 0, Op::Pop as u8], vec![]),
            source: "".into(),
            line_starts: vec![0],
        };
        let output = disassemble_script(&script);
        assert!(output.contains("Jump"));
        assert!(output.contains("-> 6"));
    }
}
