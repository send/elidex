//! Objects of the kind [`ObjectKind::PlatformObject`]: which interfaces have such
//! instances, and the two functions that give an object the kind.

use elidex_plugin::PlatformInterface;

use super::super::shape::ROOT_SHAPE;
use super::super::value::{Object, ObjectId, ObjectKind, PlatformSlots, PropertyStorage};
use super::super::VmInner;
use super::host_brand::{brand_of, interface_of};
use super::serialized_value::interfaces::{
    Steps, DOM_EXCEPTION, DOM_RECT, DOM_RECT_READ_ONLY, IMAGE_DATA,
};

/// What the instances of an interface are to the VM. The steps are those of a
/// serializable interface (HTML §2.7.1).
pub(in crate::vm) enum PlatformBody {
    /// Only derived interfaces have instances of their own.
    Abstract,
    /// Of the kind [`ObjectKind::PlatformObject`].
    Generic(Option<&'static Steps>),
    /// Of another kind, which answers for them when they are serialized.
    OwnKind(Option<&'static Steps>),
}

impl PlatformBody {
    pub(in crate::vm) fn steps(self) -> Option<&'static Steps> {
        match self {
            Self::Abstract => None,
            Self::Generic(steps) | Self::OwnKind(steps) => steps,
        }
    }
}

pub(in crate::vm) const fn platform_body(interface: PlatformInterface) -> PlatformBody {
    match interface {
        PlatformInterface::DOMException => PlatformBody::Generic(Some(&DOM_EXCEPTION)),
        PlatformInterface::DOMRect => PlatformBody::Generic(Some(&DOM_RECT)),
        PlatformInterface::DOMRectReadOnly => PlatformBody::Generic(Some(&DOM_RECT_READ_ONLY)),
        PlatformInterface::ImageData => PlatformBody::Generic(Some(&IMAGE_DATA)),
        PlatformInterface::ByteLengthQueuingStrategy
        | PlatformInterface::Clients
        | PlatformInterface::CountQueuingStrategy
        | PlatformInterface::History
        | PlatformInterface::IntersectionObserverEntry
        | PlatformInterface::Location
        | PlatformInterface::MimeTypeArray
        | PlatformInterface::MutationRecord
        | PlatformInterface::Navigator
        | PlatformInterface::Performance
        | PlatformInterface::PluginArray
        | PlatformInterface::ResizeObserverEntry
        | PlatformInterface::ResizeObserverSize
        | PlatformInterface::TextMetrics
        | PlatformInterface::WorkerLocation
        | PlatformInterface::WorkerNavigator
        | PlatformInterface::XMLHttpRequestUpload => PlatformBody::Generic(None),
        PlatformInterface::XMLHttpRequestEventTarget => PlatformBody::Abstract,
        PlatformInterface::EventTarget => PlatformBody::OwnKind(None),
    }
}

/// An interface whose instances are of the kind [`ObjectKind::PlatformObject`].
/// Made by [`generic_interface!`], which refuses any other at compile time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::vm) struct GenericInterface(PlatformInterface);

impl GenericInterface {
    /// # Panics
    /// For an abstract interface or one whose instances have a kind of their own.
    pub(in crate::vm) const fn new(interface: PlatformInterface) -> Self {
        match platform_body(interface) {
            PlatformBody::Generic(_) => Self(interface),
            PlatformBody::Abstract => panic!("abstract interface"),
            PlatformBody::OwnKind(_) => panic!("the instances have a kind of their own"),
        }
    }

    pub(in crate::vm) const fn name(self) -> &'static str {
        self.0.name()
    }

    /// The one place that gives an object its slots. `[[ErrorData]]` is for a
    /// `DOMException` (Web IDL §3.8, "internally create a new object implementing
    /// the interface").
    const fn slots(self) -> PlatformSlots {
        let error_data = matches!(self.0, PlatformInterface::DOMException);
        PlatformSlots::new(brand_of(self.0), error_data)
    }
}

/// The [`GenericInterface`] of a [`PlatformInterface`] variant.
macro_rules! generic_interface {
    ($interface:ident) => {
        const {
            $crate::vm::host::platform_object::GenericInterface::new(
                ::elidex_plugin::PlatformInterface::$interface,
            )
        }
    };
}
pub(in crate::vm) use generic_interface;

impl VmInner {
    /// A new object that implements `interface`, with the prototype `prototype`.
    pub(in crate::vm) fn alloc_platform_object(
        &mut self,
        interface: GenericInterface,
        prototype: Option<ObjectId>,
    ) -> ObjectId {
        self.alloc_object(Object {
            kind: ObjectKind::PlatformObject(interface.slots()),
            storage: PropertyStorage::shaped(ROOT_SHAPE),
            prototype,
            extensible: true,
        })
    }

    /// Make a constructor's receiver an instance of `interface`, leaving its
    /// prototype alone (a subclass keeps newTarget's). Returns whether it did: only
    /// then may the constructor write the state of the interface. Only an `Ordinary`
    /// receiver takes the kind: any other kind is the identity of its object
    /// (VM-defined).
    #[must_use]
    pub(in crate::vm) fn promote_to_platform(
        &mut self,
        id: ObjectId,
        interface: GenericInterface,
    ) -> bool {
        let object = self.get_object_mut(id);
        let promoted = matches!(object.kind, ObjectKind::Ordinary);
        if promoted {
            object.kind = ObjectKind::PlatformObject(interface.slots());
        }
        promoted
    }

    /// The interface of `id`, where its kind is [`ObjectKind::PlatformObject`].
    pub(in crate::vm) fn platform_interface(&self, id: ObjectId) -> Option<PlatformInterface> {
        match self.get_object(id).kind {
            ObjectKind::PlatformObject(slots) => Some(interface_of(slots.brand())),
            _ => None,
        }
    }
}
