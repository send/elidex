//! What an activation behavior (DOM §2.9 *dispatch* step 12) needs of the driver that runs
//! the listeners of its document.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::SandboxingFlagSet;
use url::Url;

use super::DispatchEvent;
use crate::MutationRecord;

/// The driver of a document, as an activation behavior sees it. It does not navigate: the
/// behavior leaves a request on the document ([`append_request`](crate::append_request)).
pub trait ActivationHost {
    fn dom(&mut self) -> &mut EcsDom;
    fn document(&self) -> Entity;
    /// A DOM §2.9 dispatch during the running turn. True if the event was not canceled.
    fn fire(&mut self, event: &mut DispatchEvent) -> bool;
    /// Give the records of a tree change to the observers.
    fn deliver_records(&mut self, records: &[MutationRecord]);
    fn sandbox_flags(&self) -> SandboxingFlagSet;
    /// The document's URL now, which is not its base URL.
    fn document_url(&self) -> Url;
    /// Whether the owner navigates to the scheme of `url`. Logs a refusal.
    fn allows_navigation(&self, url: &Url) -> bool;
}
