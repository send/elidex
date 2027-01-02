//! What an HTML element does when it is activated.
//!
//! The functions run over an [`ActivationHost`](elidex_script_session::ActivationHost).
//! They do not navigate: a submission leaves a request on the document for its owner.

mod form;

pub use form::{activate_button, submit_form};
