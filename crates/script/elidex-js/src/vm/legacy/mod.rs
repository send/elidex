//! What LegacySemantics owns in the VM: the bodies of its instructions, which
//! only the compiler's lowering emits. Code here calls the core functions and
//! holds no copy of them; no core path tests strictness to reach it.

mod global_store;
