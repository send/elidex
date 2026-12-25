//! Internal Event interface identity, independent of the page's prototypes.
use super::value::{ObjectId, ObjectKind, StringId};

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

#[derive(Debug, Clone, Copy)]
pub struct EventState {
    pub(crate) interface: EventInterface,
    pub(crate) target: Option<ObjectId>,
    pub(crate) current: Option<ObjectId>,
    pub(crate) phase: elidex_plugin::EventPhase,
    pub(crate) trusted: bool,
    pub(crate) timestamp: f64,
}

impl EventState {
    pub(crate) fn new(interface: EventInterface, trusted: bool, timestamp: f64) -> Self {
        Self {
            interface,
            trusted,
            timestamp,
            target: None,
            current: None,
            phase: elidex_plugin::EventPhase::None,
        }
    }
}
