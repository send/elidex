//! Fixed-width control-flow operands. Function length is checked before
//! execution, so a real instruction always has a PC below u32::MAX.

pub(crate) const NO_HANDLER: u32 = u32::MAX;

pub(crate) fn handler_pc(raw: u32) -> Option<u32> {
    (raw != NO_HANDLER).then_some(raw)
}

/// Branch offsets are relative to the end of the instruction. Arithmetic
/// modulo 2^32 covers the full PC space on both 32- and 64-bit hosts.
pub(crate) fn displacement(end: u32, target: u32) -> i32 {
    target.wrapping_sub(end).cast_signed()
}

pub(crate) fn destination(end: u32, offset: i32) -> u32 {
    end.wrapping_add_signed(offset)
}

pub(crate) fn word(code: &[u8], start: usize) -> u32 {
    u32::from_le_bytes([
        code[start],
        code[start + 1],
        code[start + 2],
        code[start + 3],
    ])
}
