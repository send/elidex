//! Tests of the code of a module.

use crate::bytecode::compiled::{CompiledFunction, CompiledScript};
use crate::bytecode::opcode::Op;
use crate::vm::value::VmErrorKind;
use crate::vm::Vm;

#[test]
fn an_instruction_on_a_module_slot_is_an_internal_error_without_a_module() {
    for op in [Op::GetModuleVar, Op::SetModuleVar, Op::InitModuleVar] {
        let mut top_level = CompiledFunction::new();
        top_level.bytecode = vec![op.to_byte(), 0, 0];
        let script = CompiledScript {
            top_level,
            source: "".into(),
            line_starts: vec![0],
        };
        let error = Vm::new().run_script(script).unwrap_err();
        assert!(
            matches!(error.kind, VmErrorKind::InternalError),
            "{op:?}: {error:?}"
        );
    }
}
