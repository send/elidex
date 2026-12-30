//! What a layout is for.

/// Whether the outputs of a layout are discarded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Probe {
    /// The layout that stays.
    #[default]
    No,
    /// A throwaway layout.
    Layout,
}

impl Probe {
    /// Whether this is a probe at all.
    #[must_use]
    pub const fn is_probe(self) -> bool {
        !matches!(self, Self::No)
    }

    /// The value for a probe that starts here. In a probe, the value of that probe stays.
    #[must_use]
    pub const fn start(self) -> Self {
        match self {
            Self::No => Self::Layout,
            inside => inside,
        }
    }
}
