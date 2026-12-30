//! The identity of a Web IDL interface.

/// Makes the enum, `ALL`, `name` and `parent` from one list, so that none of them
/// can miss an interface.
macro_rules! platform_interfaces {
    ($($interface:ident $(: $parent:ident)?),* $(,)?) => {
        /// An interface whose instances are platform objects (Web IDL §2.12).
        ///
        /// It says which interface, and nothing else. A user that has an answer for
        /// each interface matches on it without a wildcard, so that a new variant does
        /// not compile before every user has answered.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum PlatformInterface {
            $($interface,)*
        }

        impl PlatformInterface {
            /// Every interface, in declaration order: a variant is at the position
            /// that is its discriminant.
            pub const ALL: &'static [Self] = &[$(Self::$interface,)*];

            /// The identifier of the interface (Web IDL §2.2).
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$interface => stringify!($interface),)*
                }
            }

            /// The interface that this one inherits from (Web IDL §2.2), if any.
            #[must_use]
            pub const fn parent(self) -> Option<Self> {
                match self {
                    $(Self::$interface => platform_interfaces!(@parent $($parent)?),)*
                }
            }
        }
    };
    (@parent) => { None };
    (@parent $parent:ident) => { Some(PlatformInterface::$parent) };
}

platform_interfaces! {
    ByteLengthQueuingStrategy,
    Clients,
    CountQueuingStrategy,
    DOMException,
    DOMRect: DOMRectReadOnly,
    DOMRectReadOnly,
    EventTarget,
    History,
    ImageData,
    IntersectionObserverEntry,
    Location,
    MimeTypeArray,
    MutationRecord,
    Navigator,
    Performance: EventTarget,
    PluginArray,
    ResizeObserverEntry,
    ResizeObserverSize,
    TextMetrics,
    WorkerLocation,
    WorkerNavigator,
    XMLHttpRequestEventTarget: EventTarget,
    XMLHttpRequestUpload: XMLHttpRequestEventTarget,
}

#[cfg(test)]
mod tests {
    use super::PlatformInterface;

    #[test]
    fn a_variant_is_at_its_discriminant() {
        for (position, &interface) in PlatformInterface::ALL.iter().enumerate() {
            assert_eq!(interface as usize, position, "{}", interface.name());
        }
    }

    #[test]
    fn a_name_is_the_identifier_of_the_interface() {
        assert_eq!(PlatformInterface::DOMRect.name(), "DOMRect");
        assert_eq!(PlatformInterface::MimeTypeArray.name(), "MimeTypeArray");
    }

    #[test]
    fn the_inheriting_interfaces_name_their_parent() {
        let inheriting: Vec<_> = PlatformInterface::ALL
            .iter()
            .filter_map(|interface| Some((*interface, interface.parent()?)))
            .collect();
        assert_eq!(
            inheriting,
            [
                (
                    PlatformInterface::DOMRect,
                    PlatformInterface::DOMRectReadOnly
                ),
                (
                    PlatformInterface::Performance,
                    PlatformInterface::EventTarget
                ),
                (
                    PlatformInterface::XMLHttpRequestEventTarget,
                    PlatformInterface::EventTarget
                ),
                (
                    PlatformInterface::XMLHttpRequestUpload,
                    PlatformInterface::XMLHttpRequestEventTarget
                ),
            ]
        );
    }
}
