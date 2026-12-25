//! Web IDL §3.7.3 steps 12–14 and §3.7.6. Install attributes in declaration
//! order before operations, constants and the link to the constructor.
use crate::vm::event_state::{EventDetail, EventInterface, EventState, MouseExtra};
use crate::vm::host::events::{require_event_subclass_receiver, BrandCheckKind};
use crate::vm::shape::PropertyAttrs;
use crate::vm::value::{JsValue, NativeContext, ObjectId, ObjectKind, VmError};
use crate::vm::VmInner;

// Each list defines the native getters and their installation order together.
// The declaring brand is independent of the receiver's prototype chain.
macro_rules! attributes {
    ($install:ident, $brand:ident, $interface:literal, $state:ident, { $($key:ident => $value:expr),+ $(,)? }) => {
        pub(in crate::vm::host) fn $install(vm: &mut VmInner, proto: ObjectId) {
            $(
                fn $key(ctx: &mut NativeContext<'_>, this: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
                    let id = require_event_subclass_receiver(
                        ctx, this, EventInterface::$brand, $interface,
                        || ctx.get_utf8(ctx.vm.well_known.$key), BrandCheckKind::Attribute("read"),
                    )?;
                    let ObjectKind::Event { state: $state, .. } = &ctx.vm.get_object(id).kind else {
                        unreachable!("validated event")
                    };
                    Ok($value)
                }
            )+
            $(
                vm.install_accessor_pair(proto, vm.well_known.$key, $key, None, PropertyAttrs::WEBIDL_RO_ACCESSOR);
            )+
        }
    };
}

fn related(state: &EventState) -> JsValue {
    state
        .related
        .object()
        .map_or(JsValue::Null, JsValue::Object)
}

fn mouse(state: &EventState) -> &elidex_plugin::MouseEventInit {
    &state.mouse.as_ref().expect("MouseEvent data").base
}

fn pointer(state: &EventState) -> &elidex_plugin::PointerEventData<crate::vm::value::StringId> {
    let MouseExtra::Pointer(data) = &state.mouse.as_ref().expect("MouseEvent data").extra else {
        unreachable!("PointerEvent data")
    };
    data
}

fn wheel(state: &EventState) -> &elidex_plugin::WheelEventInit {
    let MouseExtra::Wheel(data) = &state.mouse.as_ref().expect("MouseEvent data").extra else {
        unreachable!("WheelEvent data")
    };
    data
}

// UI Events §3 and DOM §2.4 declare distinct detail attributes.
attributes!(install_ui, UI, "UIEvent", s, {
    view => s.view,
    detail => match s.detail {
        EventDetail::Ui(data) => JsValue::Number(f64::from(data.detail)),
        _ => unreachable!("validated UIEvent"),
    },
});

attributes!(install_focus, Focus, "FocusEvent", s, {
    related_target => related(s),
});

// Pointer Events 4 MouseEvent and Pointer Lock 2 partial MouseEvent.
attributes!(install_mouse, Mouse, "MouseEvent", s, {
    screen_x => JsValue::Number(mouse(s).screen_x),
    screen_y => JsValue::Number(mouse(s).screen_y),
    client_x => JsValue::Number(mouse(s).client_x),
    client_y => JsValue::Number(mouse(s).client_y),
    ctrl_key => JsValue::Boolean(mouse(s).ctrl_key),
    shift_key => JsValue::Boolean(mouse(s).shift_key),
    alt_key => JsValue::Boolean(mouse(s).alt_key),
    meta_key => JsValue::Boolean(mouse(s).meta_key),
    button => JsValue::Number(f64::from(mouse(s).button)),
    buttons => JsValue::Number(f64::from(mouse(s).buttons)),
    related_target => related(s),
    movement_x => JsValue::Number(f64::from(mouse(s).movement_x)),
    movement_y => JsValue::Number(f64::from(mouse(s).movement_y)),
});

attributes!(install_pointer, Pointer, "PointerEvent", s, {
    pointer_id => JsValue::Number(pointer(s).pointer_id),
    width => JsValue::Number(pointer(s).width),
    height => JsValue::Number(pointer(s).height),
    pressure => JsValue::Number(pointer(s).pressure),
    tangential_pressure => JsValue::Number(pointer(s).tangential_pressure),
    tilt_x => JsValue::Number(pointer(s).tilt_x),
    tilt_y => JsValue::Number(pointer(s).tilt_y),
    twist => JsValue::Number(pointer(s).twist),
    altitude_angle => JsValue::Number(pointer(s).altitude_angle),
    azimuth_angle => JsValue::Number(pointer(s).azimuth_angle),
    pointer_type => JsValue::String(pointer(s).pointer_type),
    is_primary => JsValue::Boolean(pointer(s).is_primary),
});

attributes!(install_wheel, Wheel, "WheelEvent", s, {
    delta_x => JsValue::Number(wheel(s).delta_x),
    delta_y => JsValue::Number(wheel(s).delta_y),
    delta_z => JsValue::Number(wheel(s).delta_z),
    delta_mode => JsValue::Number(f64::from(wheel(s).delta_mode)),
});

// HTML §6.11.3 DragEvent.
attributes!(install_drag, Drag, "DragEvent", s, {
    data_transfer => match s.mouse.as_ref().expect("MouseEvent data").extra {
        MouseExtra::Drag(value) => value,
        _ => unreachable!("DragEvent data"),
    },
});
