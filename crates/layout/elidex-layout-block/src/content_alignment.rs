//! CSS Align 3 §§4–5. Resolve positions relative to the order of placement.
use elidex_plugin::{AlignContent as A, AlignmentSafety, Direction, JustifyContent as J};

/// Direction from logical start to end along the relevant left/right axis,
/// or None for a vertical main axis in a horizontal writing mode.
#[derive(Clone, Copy)]
pub enum ContentAlignment {
    Justify(J, Option<Direction>),
    Align(A),
}

/// Offsets run from the first track, item or flex line.
#[derive(Clone, Copy)]
pub enum ContentDistribution {
    Start,
    End,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
}

impl ContentAlignment {
    /// A reverse flex direction or wrap reverses placement relative to logical
    /// start. The caller already places items in the container writing mode.
    #[must_use]
    pub fn resolve(self, reverse: bool, safety: AlignmentSafety, free: f32) -> ContentDistribution {
        use ContentAlignment::{Align, Justify};
        use ContentDistribution::{
            Center, End, SpaceAround, SpaceBetween, SpaceEvenly, Start, Stretch,
        };
        let (start, end) = if reverse { (End, Start) } else { (Start, End) };
        // CSS Align 3 §4.4: overflow of a safe position uses flow-start,
        // including the safe fallback positions of §4.2.
        if free < 0.
            && (safety == AlignmentSafety::Safe
                || matches!(self, Align(A::Baseline | A::LastBaseline)))
        {
            return Start;
        }
        match self {
            // CSS Align 3 §4.2. Spec gap #11-content-baseline-alignment:
            // we use the safe fallback without aligning shared baselines.
            Justify(J::Start, _)
            | Align(A::Start | A::Baseline)
            | Justify(J::Left, Some(Direction::Ltr))
            | Justify(J::Right, Some(Direction::Rtl))
            | Justify(J::Left | J::Right, None) => start,
            Justify(J::End, _)
            | Align(A::End | A::LastBaseline)
            | Justify(J::Left, Some(Direction::Rtl))
            | Justify(J::Right, Some(Direction::Ltr)) => end,
            Justify(J::FlowStart | J::FlexStart, _) | Align(A::FlowStart | A::FlexStart) => Start,
            Justify(J::FlowEnd | J::FlexEnd, _) | Align(A::FlowEnd | A::FlexEnd) => End,
            Justify(J::Center, _) | Align(A::Center) => Center,
            Justify(J::Normal | J::Stretch, _) | Align(A::Normal | A::Stretch) => Stretch,
            Justify(J::SpaceBetween, _) | Align(A::SpaceBetween) => SpaceBetween,
            Justify(J::SpaceAround, _) | Align(A::SpaceAround) => SpaceAround,
            Justify(J::SpaceEvenly, _) | Align(A::SpaceEvenly) => SpaceEvenly,
        }
    }
}
