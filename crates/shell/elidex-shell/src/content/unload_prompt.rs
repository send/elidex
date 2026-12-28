//! Whether the documents of a page may be unloaded (HTML §7.4.2.4 *checking if unloading is
//! canceled*), and the question to the user that decides it.

use super::iframe::{ask_documents_to_unload, FramesAsked};
use super::ContentState;
use crate::ipc::{ContentToBrowser, UnloadAnswer, UnloadPurpose};

/// The documents that a check asks.
#[derive(Clone, Copy, Debug)]
pub(super) enum UnloadScope {
    /// The top document and those of its frames.
    WithFrames,
    /// The top document alone.
    TopDocument,
}

/// Why the documents would be unloaded.
#[derive(Clone, Copy, Debug)]
pub(super) enum UnloadReason {
    /// A navigation or a traversal of the page. `makes_document` is false if the scheme of
    /// its URL gives it no document, so that the page stays whatever the user says.
    Navigation { makes_document: bool },
    /// The user closes the tab.
    Close,
    /// The application ends. HTML §7.3.1.6 *Navigable destruction*: the user agent may
    /// destroy a top-level traversable at any time.
    ForcedEnd,
}

impl UnloadReason {
    /// What a prompt would ask about. `None` if none is shown whatever the documents want:
    /// HTML §7.4.2.4 *steps to fire beforeunload* step 6, the condition that a prompt is not
    /// "annoying, deceptive, or pointless".
    fn prompt(self) -> Option<UnloadPurpose> {
        match self {
            Self::Navigation { makes_document } => {
                makes_document.then_some(UnloadPurpose::Navigation)
            }
            Self::Close => Some(UnloadPurpose::Close),
            Self::ForcedEnd => None,
        }
    }
}

impl ContentState {
    /// *Checking if unloading is canceled* (HTML §7.4.2.4): `beforeunload` at every document
    /// of `scope`, then at most one prompt. Returns whether the documents may be unloaded.
    /// Nothing is unloaded here.
    #[must_use]
    pub(super) fn may_unload(&mut self, scope: UnloadScope, reason: UnloadReason) -> bool {
        // `frames` holds the frame threads that want a prompt until this returns.
        let (wants_prompt, frames) = self.pipeline.ask_to_unload(|page| match scope {
            UnloadScope::WithFrames => ask_documents_to_unload(&mut self.iframes, page),
            UnloadScope::TopDocument => FramesAsked::default(),
        });
        match reason.prompt() {
            Some(purpose) if wants_prompt || frames.wants_prompt => self.ask_user(purpose),
            _ => true,
        }
    }

    /// Ask the user and wait for the answer (HTML §7.4.2.4 *steps to fire beforeunload* step
    /// 6.4). Returns whether to go on. If the browser's end is gone, nobody can refuse, and
    /// it goes on.
    ///
    /// The wait is *pause* (HTML §8.1.7.3): this thread runs no task and handles no message.
    /// Frame threads can be held meanwhile ([`FramesAsked`]), so there is no script here and
    /// no wait for a frame thread. The rendering that comes first (step 3) is therefore the
    /// paint alone, and the next turn renders in full ([`ContentState::render_owed`]).
    #[must_use]
    pub(super) fn ask_user(&mut self, purpose: UnloadPurpose) -> bool {
        self.paint();
        self.render_owed = true;
        self.send_picture();
        let _reads_nothing = self.iframes.stop_reading();
        let (answer, answered) = crossbeam_channel::bounded(1);
        self.notify_browser(ContentToBrowser::UnloadPrompt { purpose, answer });
        answered.recv() != Ok(UnloadAnswer::Stay)
    }
}
