use crate::vm::{value::JsValue, Vm};

#[test]
fn call_spread_layout_preserves_holes_and_does_not_allocate_in_vm() {
    let mut vm = Vm::new();
    let inner = &mut vm.inner;
    let id = inner.create_array_object(vec![JsValue::Empty, JsValue::Number(3.0)]);
    inner.stack.push(JsValue::Object(id));
    inner.force_gc_before_next_alloc = true;
    assert_eq!(inner.lay_out_call_args().unwrap(), 2);
    assert!(inner.force_gc_before_next_alloc);
    assert_eq!(inner.pop().unwrap(), JsValue::Number(3.0));
    assert_eq!(inner.pop().unwrap(), JsValue::Undefined);
    inner.stack.push(JsValue::Null);
    assert!(inner.lay_out_call_args().is_err());
    assert!(super::super::ops::checked_arg_count(usize::MAX, 1).is_err());
}
