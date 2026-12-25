//! Web IDL §3.7.3 steps 12–14 and §3.7.6. Install attributes in declaration
//! order before operations, constants and the link to the constructor.
use crate::vm::event_state::{
    EventData, EventDetail, EventInterface, EventState, MouseData, MouseExtra,
};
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

fn mouse_data(state: &EventState) -> &MouseData {
    let EventData::Mouse(data) = &state.data else {
        unreachable!("validated MouseEvent")
    };
    data
}

fn mouse(state: &EventState) -> &elidex_plugin::MouseEventInit {
    &mouse_data(state).base
}

fn pointer(state: &EventState) -> &elidex_plugin::PointerEventData<crate::vm::value::StringId> {
    let MouseExtra::Pointer(data) = &mouse_data(state).extra else {
        unreachable!("PointerEvent data")
    };
    data
}

fn wheel(state: &EventState) -> &elidex_plugin::WheelEventInit {
    let MouseExtra::Wheel(data) = &mouse_data(state).extra else {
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
    data_transfer => match mouse_data(s).extra {
        MouseExtra::Drag(value) => value,
        _ => unreachable!("DragEvent data"),
    },
});

fn keyboard(state: &EventState) -> &elidex_plugin::KeyboardEventData<crate::vm::value::StringId> {
    let EventData::Keyboard(data) = &state.data else {
        unreachable!("validated KeyboardEvent")
    };
    data
}

attributes!(install_keyboard, Keyboard, "KeyboardEvent", s, {
    key => JsValue::String(keyboard(s).key),
    code => JsValue::String(keyboard(s).code),
    location => JsValue::Number(f64::from(keyboard(s).location)),
    ctrl_key => JsValue::Boolean(keyboard(s).ctrl_key),
    shift_key => JsValue::Boolean(keyboard(s).shift_key),
    alt_key => JsValue::Boolean(keyboard(s).alt_key),
    meta_key => JsValue::Boolean(keyboard(s).meta_key),
    repeat => JsValue::Boolean(keyboard(s).repeat),
    is_composing => JsValue::Boolean(keyboard(s).is_composing),
});

fn touch(state: &EventState) -> (&[ObjectId; 3], &elidex_plugin::TouchModifiers) {
    let EventData::Touch { lists, modifiers } = &state.data else {
        unreachable!("validated TouchEvent")
    };
    (lists, modifiers)
}

// Touch Events §5 declares alt and meta before ctrl and shift.
attributes!(install_touch, Touch, "TouchEvent", s, {
    touches => JsValue::Object(touch(s).0[0]),
    target_touches => JsValue::Object(touch(s).0[1]),
    changed_touches => JsValue::Object(touch(s).0[2]),
    alt_key => JsValue::Boolean(touch(s).1.alt_key),
    meta_key => JsValue::Boolean(touch(s).1.meta_key),
    ctrl_key => JsValue::Boolean(touch(s).1.ctrl_key),
    shift_key => JsValue::Boolean(touch(s).1.shift_key),
});

fn input(
    state: &EventState,
) -> (
    &elidex_plugin::InputEventData<crate::vm::value::StringId>,
    JsValue,
) {
    let EventData::Input(data, transfer) = &state.data else {
        unreachable!("validated InputEvent")
    };
    (data, *transfer)
}

attributes!(install_input, Input, "InputEvent", s, {
    data => input(s).0.data.map_or(JsValue::Null,JsValue::String),
    is_composing => JsValue::Boolean(input(s).0.is_composing),
    input_type => JsValue::String(input(s).0.input_type),
    data_transfer => input(s).1,
});

attributes!(install_composition, Composition, "CompositionEvent", s, {
    data => match &s.data {
        EventData::Composition(record) => JsValue::String(record.data),
        _ => unreachable!("validated CompositionEvent"),
    },
});

attributes!(install_clipboard, Clipboard, "ClipboardEvent", s, {
    clipboard_data => match &s.data {
        EventData::Clipboard(value) => *value,
        _ => unreachable!("validated ClipboardEvent"),
    },
});

// HTML MessageEvent and ErrorEvent carry IDL any values unchanged.
fn message_fields(
    state: &EventState,
) -> &elidex_plugin::MessageEventData<crate::vm::value::StringId, JsValue> {
    let EventData::Message { fields, .. } = &state.data else {
        unreachable!("validated MessageEvent")
    };
    fields
}
attributes!(install_message, Message, "MessageEvent", s, {
    data => message_fields(s).data,
    origin => JsValue::String(message_fields(s).origin),
    last_event_id => JsValue::String(message_fields(s).last_event_id),
    source => match &s.data {
        EventData::Message { source, .. } => *source,
        _ => unreachable!("validated MessageEvent"),
    },
    ports => match &s.data {
        EventData::Message { ports, .. } => *ports,
        _ => unreachable!("validated MessageEvent"),
    },
});

fn error_fields(state: &EventState) -> &elidex_plugin::ErrorEventData<crate::vm::value::StringId> {
    let EventData::Error { fields, .. } = &state.data else {
        unreachable!("validated ErrorEvent")
    };
    fields
}
attributes!(install_error, ErrorEvent, "ErrorEvent", s, {
    message => JsValue::String(error_fields(s).message),
    filename => JsValue::String(error_fields(s).filename),
    lineno => JsValue::Number(error_fields(s).lineno),
    colno => JsValue::Number(error_fields(s).colno),
    error => match &s.data {
        EventData::Error { error, .. } => *error,
        _ => unreachable!("validated ErrorEvent"),
    },
});

attributes!(install_promise_rejection, PromiseRejection, "PromiseRejectionEvent", s, {
    promise => match &s.data {
        EventData::Rejection { promise, .. } => *promise,
        _ => unreachable!("validated PromiseRejectionEvent"),
    },
    reason => match &s.data {
        EventData::Rejection { reason, .. } => *reason,
        _ => unreachable!("validated PromiseRejectionEvent"),
    },
});

fn close_fields(state: &EventState) -> &elidex_plugin::CloseEventData<crate::vm::value::StringId> {
    let EventData::Close(fields) = &state.data else {
        unreachable!("validated CloseEvent")
    };
    fields
}
attributes!(install_close, Close, "CloseEvent", s, {
    was_clean => JsValue::Boolean(close_fields(s).was_clean),
    code => JsValue::Number(f64::from(close_fields(s).code)),
    reason => JsValue::String(close_fields(s).reason),
});

fn progress(state: &EventState) -> &elidex_plugin::ProgressEventData {
    let EventData::Progress(fields) = &state.data else {
        unreachable!("validated ProgressEvent")
    };
    fields
}
attributes!(install_progress, Progress, "ProgressEvent", s, {
    length_computable => JsValue::Boolean(progress(s).length_computable),
    loaded => JsValue::Number(progress(s).loaded),
    total => JsValue::Number(progress(s).total),
});

attributes!(install_transition, Transition, "TransitionEvent", s, {
    property_name => match &s.data {
        EventData::Transition(fields) => JsValue::String(fields.property_name),
        _ => unreachable!("validated TransitionEvent"),
    },
    elapsed_time => match &s.data {
        EventData::Transition(fields) => JsValue::Number(fields.elapsed_time),
        _ => unreachable!("validated TransitionEvent"),
    },
    pseudo_element => match &s.data {
        EventData::Transition(fields) => JsValue::String(fields.pseudo_element),
        _ => unreachable!("validated TransitionEvent"),
    },
});

attributes!(install_animation, Animation, "AnimationEvent", s, {
    animation_name => match &s.data {
        EventData::Animation(fields) => JsValue::String(fields.animation_name),
        _ => unreachable!("validated AnimationEvent"),
    },
    elapsed_time => match &s.data {
        EventData::Animation(fields) => JsValue::Number(fields.elapsed_time),
        _ => unreachable!("validated AnimationEvent"),
    },
    pseudo_element => match &s.data {
        EventData::Animation(fields) => JsValue::String(fields.pseudo_element),
        _ => unreachable!("validated AnimationEvent"),
    },
});

attributes!(install_media_query_list, MediaQueryList, "MediaQueryListEvent", s, {
    media => match &s.data {
        EventData::MediaQueryList { media, .. } => JsValue::String(*media),
        _ => unreachable!("validated MediaQueryListEvent"),
    },
    matches => match &s.data {
        EventData::MediaQueryList { matches, .. } => JsValue::Boolean(*matches),
        _ => unreachable!("validated MediaQueryListEvent"),
    },
});

attributes!(install_hash_change, HashChange, "HashChangeEvent", s, {
    old_url => match &s.data {
        EventData::HashChange(fields) => JsValue::String(fields.old_url),
        _ => unreachable!("validated HashChangeEvent"),
    },
    new_url => match &s.data {
        EventData::HashChange(fields) => JsValue::String(fields.new_url),
        _ => unreachable!("validated HashChangeEvent"),
    },
});

attributes!(install_page_transition, PageTransition, "PageTransitionEvent", s, {
    persisted => match &s.data {
        EventData::PageTransition(fields) => JsValue::Boolean(fields.persisted),
        _ => unreachable!("validated PageTransitionEvent"),
    },
});

attributes!(install_pop_state, PopState, "PopStateEvent", s, {
    state => match &s.data {
        EventData::PopState(value) => *value,
        _ => unreachable!("validated PopStateEvent"),
    },
});

#[cfg(feature = "compat-webapi")]
attributes!(install_storage, Storage, "StorageEvent", s, {
    key => match &s.data {
        EventData::Storage { key, .. } => *key,
        _ => unreachable!("validated StorageEvent"),
    },
    old_value => match &s.data {
        EventData::Storage { old_value, .. } => *old_value,
        _ => unreachable!("validated StorageEvent"),
    },
    new_value => match &s.data {
        EventData::Storage { new_value, .. } => *new_value,
        _ => unreachable!("validated StorageEvent"),
    },
    url => match &s.data {
        EventData::Storage { url, .. } => *url,
        _ => unreachable!("validated StorageEvent"),
    },
    storage_area => match &s.data {
        EventData::Storage { storage_area, .. } => *storage_area,
        _ => unreachable!("validated StorageEvent"),
    },
});

attributes!(install_submit, Submit, "SubmitEvent", s, {
    submitter => match &s.data {
        EventData::Submit(value) => *value,
        _ => unreachable!("validated SubmitEvent"),
    },
});

attributes!(install_formdata, FormData, "FormDataEvent", s, {
    form_data => match &s.data {
        EventData::FormData(value) => *value,
        _ => unreachable!("validated FormDataEvent"),
    },
});

attributes!(install_toggle, Toggle, "ToggleEvent", s, {
    old_state => match &s.data {
        EventData::Toggle { old_state, .. } => JsValue::String(*old_state),
        _ => unreachable!("validated ToggleEvent"),
    },
    new_state => match &s.data {
        EventData::Toggle { new_state, .. } => JsValue::String(*new_state),
        _ => unreachable!("validated ToggleEvent"),
    },
});

attributes!(install_fetch, Fetch, "FetchEvent", s, {
    fetch_request => match &s.data {
        EventData::Fetch { request, .. } => JsValue::Object(*request),
        _ => unreachable!("validated FetchEvent"),
    },
    client_id => match &s.data {
        EventData::Fetch { client_id, .. } => JsValue::String(*client_id),
        _ => unreachable!("validated FetchEvent"),
    },
    resulting_client_id => match &s.data {
        EventData::Fetch { resulting_client_id, .. } => JsValue::String(*resulting_client_id),
        _ => unreachable!("validated FetchEvent"),
    },
});

attributes!(install_version_change, VersionChange, "IDBVersionChangeEvent", s, {
    old_version => match &s.data {
        EventData::VersionChange { old_version, .. } => JsValue::Number(*old_version),
        _ => unreachable!("validated IDBVersionChangeEvent"),
    },
    new_version => match &s.data {
        EventData::VersionChange { new_version, .. } => new_version.map_or(JsValue::Null,JsValue::Number),
        _ => unreachable!("validated IDBVersionChangeEvent"),
    },
});
