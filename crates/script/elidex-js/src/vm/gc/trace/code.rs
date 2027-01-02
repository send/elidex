//! Trace the kinds that hold code or a frame: functions, `this` environments
//! and generators.

use super::super::super::coroutine_types::{GeneratorState, SuspendedFrame};
use super::super::super::frame::{ThisEnvironment, Upvalue};
use super::super::super::value::{FunctionObject, ObjectId};
use super::super::modules::ModuleMarker;
use super::{mark_frame, mark_object, mark_upvalue, mark_value};

pub(super) fn function(
    fo: &FunctionObject,
    upvalues: &[Upvalue],
    uv_marks: &mut [u64],
    obj_marks: &mut [u64],
    modules: &mut ModuleMarker<'_>,
    work: &mut Vec<u32>,
) {
    modules.mark_function(fo.func_id);
    for &uv_id in fo.upvalue_ids.iter() {
        mark_upvalue(uv_id, upvalues, uv_marks, obj_marks, work);
    }
    if let Some(env) = fo.this_env {
        mark_object(env.object_id(), obj_marks, work);
    }
    if let Some(elements) = &fo.instance_elements {
        for id in [elements.brand, elements.initializer].into_iter().flatten() {
            mark_object(id, obj_marks, work);
        }
    }
}

pub(super) fn this_environment(
    record: &ThisEnvironment,
    constructor: Option<(ObjectId, ObjectId)>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some((home, target)) = constructor {
        mark_object(home, obj_marks, work);
        mark_object(target, obj_marks, work);
    }
    if let Some(v) = record.traced_value() {
        mark_value(v, obj_marks, work);
    }
}

pub(super) fn generator(
    state: &GeneratorState,
    upvalues: &[Upvalue],
    uv_marks: &mut [u64],
    obj_marks: &mut [u64],
    modules: &mut ModuleMarker<'_>,
    work: &mut Vec<u32>,
) {
    if let Some(wrapper) = state.wrapper {
        mark_object(wrapper, obj_marks, work);
    }
    if let Some(susp) = &state.suspended {
        // The frame's handles go through the one enumeration;
        // the stack slice and the open-upvalue slots are
        // `SuspendedFrame`'s own (a subset of the cells the
        // frame tracks; marked by D-2's rule).
        let SuspendedFrame {
            frame,
            stack_slice,
            upvalue_slots,
        } = susp;
        mark_frame(frame, upvalues, uv_marks, obj_marks, modules, work);
        for &v in stack_slice {
            mark_value(v, obj_marks, work);
        }
        for &(uv_id, _slot) in upvalue_slots {
            mark_upvalue(uv_id, upvalues, uv_marks, obj_marks, work);
        }
    }
}
