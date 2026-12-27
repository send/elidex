//! The "no probe" mark of the intrinsic measure ([`LayoutEnv::no_probe`]).

use crate::LayoutEnv;

/// Whether the measure may lay out an orthogonal box, its one way into layout. Where the mark
/// is set, the box gives zero.
///
/// [`LayoutEnv::deeper`] carries the mark, and it ends with the environment: every layout, the
/// final one of a measured box too, starts with [`Self::Off`] ([`LayoutEnv::from_input`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoProbe {
    /// Not set.
    #[default]
    Off,
    /// Not set, and no atomic inline sets it: a table column must hold what its cells hold.
    /// From the question of a table cell ([`LayoutEnv::deeper_for_cells`]).
    Never,
    /// Set by the block measure on the atomic inlines of a run
    /// ([`LayoutEnv::deeper_for_atomics`]). A table cell in one lifts it.
    On,
    /// Set by the block measure on what is in a block of a definite size, which does not need
    /// the size of it ([`LayoutEnv::deeper_without_probes`]). Nothing lifts it, a table cell
    /// neither: the layouts would double at each level of such blocks.
    Definite,
}

impl NoProbe {
    pub(crate) fn is_set(self) -> bool {
        matches!(self, Self::On | Self::Definite)
    }
}

impl LayoutEnv<'_> {
    /// [`Self::deeper`] for what is in a block of a definite size ([`NoProbe::Definite`]).
    #[must_use]
    pub fn deeper_without_probes(&self) -> Self {
        let mut env = self.deeper();
        env.no_probe = NoProbe::Definite;
        env
    }

    /// [`Self::deeper`] for an atomic inline of a run ([`NoProbe::On`]).
    #[must_use]
    pub fn deeper_for_atomics(&self) -> Self {
        let mut env = self.deeper();
        if env.no_probe == NoProbe::Off {
            env.no_probe = NoProbe::On;
        }
        env
    }

    /// [`Self::deeper`] for the question of a table cell ([`NoProbe::Never`]).
    #[must_use]
    pub fn deeper_for_cells(&self) -> Self {
        let mut env = self.deeper();
        env.in_cell_question = true;
        if env.no_probe != NoProbe::Definite {
            env.no_probe = NoProbe::Never;
        }
        env
    }
}
