//! Callable and non-Node EventTarget checks for VM object kinds.

use super::ObjectKind;

impl ObjectKind {
    /// Returns `true` if this object kind is callable (Function, NativeFunction,
    /// BoundFunction, PromiseResolver, one of the Promise combinator/finally
    /// step wrappers, or an async-driver continuation step).
    #[inline]
    pub fn is_callable(&self) -> bool {
        let extra_engine = {
            #[cfg(feature = "engine")]
            {
                matches!(
                    self,
                    Self::ReadableStreamStartStep { .. }
                        | Self::ReadableStreamPullStep { .. }
                        | Self::ReadableStreamCancelStep { .. }
                        | Self::WasmExportedFunction
                )
            }
            #[cfg(not(feature = "engine"))]
            {
                false
            }
        };
        extra_engine
            || matches!(
                self,
                Self::Function(_)
                    | Self::NativeFunction(_)
                    | Self::BoundFunction { .. }
                    | Self::AsyncUnwrap { .. }
                    | Self::AsyncRejectClose { .. }
                    | Self::PromiseExecutor(_)
                    | Self::PromiseResolver { .. }
                    | Self::PromiseCombinatorStep(_)
                    | Self::PromiseFinallyStep { .. }
                    | Self::AsyncDriverStep { .. }
            )
    }

    /// Web IDL §2.2: a platform object also implements its inherited interfaces.
    #[cfg(feature = "engine")]
    pub(in crate::vm) fn implements_platform_interface(
        &self,
        expected: elidex_plugin::PlatformInterface,
    ) -> bool {
        let Self::PlatformObject(slots) = self else {
            return false;
        };
        let mut current = Some(crate::vm::host::host_brand::interface_of(slots.brand()));
        while let Some(interface) = current {
            if interface == expected {
                return true;
            }
            current = interface.parent();
        }
        false
    }

    /// Returns `true` if this kind is a **non-Node** EventTarget brand —
    /// the canonical set that routes to a `vm_event_listeners` home
    /// (`host::dispatch_target::target_from_this`) and is accepted by the
    /// WebIDL `EventTarget?` / `EventTarget` coercions (`relatedTarget`,
    /// `Touch.target`). Node EventTargets are `HostObject` wrappers, gated
    /// separately by the entity check at each site.
    ///
    /// Single SoT so the brand list cannot drift across the three sites —
    /// the `match_event_target` helper the `events_ui` accept-list doc
    /// anticipated. Adding a new non-Node EventTarget brand updates here
    /// only.
    #[cfg(feature = "engine")]
    pub(crate) fn is_non_node_event_target(&self) -> bool {
        #[cfg(feature = "compat-webapi")]
        if matches!(self, Self::Xhr { .. }) {
            return true;
        }
        matches!(
            self,
            Self::EventTarget
                | Self::AbortSignal
                | Self::IdbRequest
                | Self::IdbTransaction
                | Self::IdbDatabase
                | Self::WebSocket
                | Self::EventSource
                | Self::FileReader
                | Self::ServiceWorkerContainer
                | Self::ServiceWorker
                | Self::ServiceWorkerRegistration
                | Self::MediaQueryList
                | Self::VisualViewport
        ) || self.implements_platform_interface(elidex_plugin::PlatformInterface::EventTarget)
    }
}
