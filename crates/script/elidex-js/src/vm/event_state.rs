//! Internal Event interface identity, independent of the page's prototypes.
use super::value::{JsValue, ObjectId, ObjectKind, StringId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EventInterface {
    Event,
    Transition,
    Animation,
    Clipboard,
    Message,
    Close,
    MediaQueryList,
    HashChange,
    PageTransition,
    Storage,
    Custom,
    UI,
    Mouse,
    Keyboard,
    Focus,
    Input,
    PromiseRejection,
    ErrorEvent,
    PopState,
    Submit,
    FormData,
    Toggle,
    Composition,
    Progress,
    BeforeUnload(StringId),
    Wheel,
    Pointer,
    Drag,
    Touch,
    Extendable,
    Fetch,
    VersionChange,
}

impl ObjectKind {
    pub(crate) fn implements_event_interface(&self, expected: EventInterface) -> bool {
        use EventInterface as E;
        let Self::Event { state, .. } = self else {
            return false;
        };
        let actual = state.interface;
        expected == E::Event
            || actual == expected
            || matches!((actual, expected), (E::BeforeUnload(_), E::BeforeUnload(_)))
            || matches!(
                (actual, expected),
                (E::Pointer | E::Wheel | E::Drag, E::Mouse | E::UI)
                    | (
                        E::Mouse | E::Focus | E::Keyboard | E::Input | E::Composition | E::Touch,
                        E::UI
                    )
                    | (E::Fetch, E::Extendable)
            )
    }
}

/// DOM §2.9 keeps the adjusted endpoint as the next dispatch's input.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) enum RelatedTarget {
    #[default]
    Absent,
    Node(elidex_ecs::Entity, ObjectId),
    Other(ObjectId),
}

impl RelatedTarget {
    pub(crate) fn node(self) -> Option<elidex_ecs::Entity> {
        match self {
            Self::Node(node, _) => Some(node),
            _ => None,
        }
    }

    pub(crate) fn object(self) -> Option<ObjectId> {
        match self {
            Self::Node(_, id) | Self::Other(id) => Some(id),
            Self::Absent => None,
        }
    }
}

/// Mouse and derived interfaces share the same base data. Only their
/// additional fields are mutually exclusive.
#[derive(Debug, Clone)]
pub(crate) struct MouseData {
    pub(crate) base: elidex_plugin::MouseEventInit,
    pub(crate) extra: MouseExtra,
}

#[derive(Debug, Clone)]
pub(crate) enum MouseExtra {
    None,
    Wheel(elidex_plugin::WheelEventInit),
    Pointer(elidex_plugin::PointerEventData<StringId>),
    Drag(JsValue),
}

/// The most specific payload shared by the UA and script factories.
#[derive(Debug, Clone)]
pub(crate) enum EventData {
    None,
    Transition(elidex_plugin::TransitionEventData<StringId>),
    Animation(elidex_plugin::AnimationEventData<StringId>),
    MediaQueryList {
        media: StringId,
        matches: bool,
    },
    HashChange(elidex_plugin::HashChangeEventData<StringId>),
    PageTransition(elidex_plugin::PageTransitionEventInit),
    PopState(JsValue),
    #[cfg(feature = "compat-webapi")]
    Storage {
        key: JsValue,
        old_value: JsValue,
        new_value: JsValue,
        url: JsValue,
        storage_area: JsValue,
    },
    Submit(JsValue),
    FormData(JsValue),
    Toggle {
        old_state: StringId,
        new_state: StringId,
    },
    Fetch {
        request: ObjectId,
        client_id: StringId,
        resulting_client_id: StringId,
    },
    VersionChange {
        old_version: f64,
        new_version: Option<f64>,
    },
    Mouse(Box<MouseData>),
    Keyboard(elidex_plugin::KeyboardEventData<StringId>),
    Input(elidex_plugin::InputEventData<StringId>, JsValue),
    Composition(elidex_plugin::CompositionEventData<StringId>),
    Clipboard(JsValue),
    Message {
        fields: elidex_plugin::MessageEventData<StringId, JsValue>,
        source: JsValue,
        ports: JsValue,
    },
    Error {
        fields: elidex_plugin::ErrorEventData<StringId>,
        error: JsValue,
    },
    Close(elidex_plugin::CloseEventData<StringId>),
    Progress(elidex_plugin::ProgressEventData),
    Rejection {
        promise: JsValue,
        reason: JsValue,
    },
    Touch {
        lists: [ObjectId; 3],
        modifiers: elidex_plugin::TouchModifiers,
    },
}

/// DOM §2.4 and UI Events §3.2 declare unrelated detail attributes.
#[derive(Debug, Clone, Copy)]
pub(crate) enum EventDetail {
    Ui(elidex_plugin::UiEventData),
    Custom(JsValue),
    None,
}

#[derive(Debug, Clone)]
pub struct EventState {
    pub(crate) interface: EventInterface,
    pub(crate) data: EventData,
    pub(crate) related: RelatedTarget,
    pub(crate) view: JsValue,
    pub(crate) detail: EventDetail,
    pub(crate) target: Option<ObjectId>,
    pub(crate) current: Option<ObjectId>,
    /// DOM §2.2. Parallel to the private wrapper array, empty for non-Node dispatch.
    pub(crate) boundaries: Vec<elidex_script_session::event_dispatch::ClosedBoundary>,
    pub(crate) phase: elidex_plugin::EventPhase,
    pub(crate) trusted: bool,
    /// DOM §2.2 *dispatch flag*.
    pub(crate) dispatching: bool,
    pub(crate) timestamp: f64,
}

impl EventState {
    pub(crate) fn new(interface: EventInterface, trusted: bool, timestamp: f64) -> Self {
        Self {
            interface,
            trusted,
            dispatching: false,
            timestamp,
            data: EventData::None,
            related: RelatedTarget::Absent,
            view: JsValue::Null,
            detail: EventDetail::None,
            target: None,
            current: None,
            boundaries: Vec::new(),
            phase: elidex_plugin::EventPhase::None,
        }
    }
}

impl EventData {
    /// Visit the same edges during publication and collection.
    pub(crate) fn visit_values(&self, mut visit: impl FnMut(JsValue)) {
        match self {
            Self::Mouse(mouse) => {
                if let MouseExtra::Drag(value) = mouse.extra {
                    visit(value);
                }
            }
            Self::Touch { lists, .. } => {
                for &list in lists {
                    visit(JsValue::Object(list));
                }
            }
            Self::Fetch { request, .. } => visit(JsValue::Object(*request)),
            #[cfg(feature = "compat-webapi")]
            Self::Storage {
                storage_area: value,
                ..
            } => visit(*value),
            Self::PopState(value)
            | Self::Submit(value)
            | Self::FormData(value)
            | Self::Input(_, value)
            | Self::Clipboard(value)
            | Self::Error { error: value, .. } => {
                visit(*value);
            }
            Self::Message {
                fields,
                source,
                ports,
            } => {
                visit(fields.data);
                visit(*source);
                visit(*ports);
            }
            Self::Rejection { promise, reason } => {
                visit(*promise);
                visit(*reason);
            }
            Self::None
            | Self::Transition(_)
            | Self::Animation(_)
            | Self::MediaQueryList { .. }
            | Self::HashChange(_)
            | Self::PageTransition(_)
            | Self::Toggle { .. }
            | Self::VersionChange { .. }
            | Self::Keyboard(_)
            | Self::Composition(_)
            | Self::Close(_)
            | Self::Progress(_) => {}
        }
    }
}
