//! What a layout is for.

/// Whether the outputs of a layout are discarded.
///
/// A probe and the layout that stays give the same box the same width: a formatter reads from a
/// probe what the box is in the end. The one exception is inside [`Self::ForMeasure`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Probe {
    /// The layout that stays.
    #[default]
    No,
    /// A throwaway layout.
    Layout,
    /// A throwaway layout that the intrinsic measure asked for. Only the measure of an
    /// orthogonal box sets it, and it holds for every layout below, another probe too. The
    /// measure of a float in it lays nothing out ([`crate::NoProbe::Definite`]), so an auto-width
    /// float in it can be narrower than in the end (`#11-orthogonal-atomic-chain-doubles-layout`).
    ForMeasure,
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
