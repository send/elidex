//! DOM §2.9 *dispatch* at a node.

/// What *dispatch* returns (DOM §2.9 step 13).
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchOutcome {
    Canceled,
    NotCanceled,
}

impl DispatchOutcome {
    /// The outcome for the event's canceled flag.
    pub fn from_canceled_flag(canceled: bool) -> Self {
        if canceled {
            Self::Canceled
        } else {
            Self::NotCanceled
        }
    }

    pub fn is_canceled(self) -> bool {
        self == Self::Canceled
    }

    pub fn is_not_canceled(self) -> bool {
        self == Self::NotCanceled
    }
}
