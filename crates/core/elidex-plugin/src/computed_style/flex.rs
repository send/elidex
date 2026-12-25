//! Flexbox keyword enums.

use std::fmt;

keyword_enum! {
    /// The CSS `flex-direction` property.
    FlexDirection {
        Row => "row",
        RowReverse => "row-reverse",
        Column => "column",
        ColumnReverse => "column-reverse",
    }
}

keyword_enum! {
    /// The CSS `flex-wrap` property.
    FlexWrap {
        Nowrap => "nowrap",
        Wrap => "wrap",
        WrapReverse => "wrap-reverse",
    }
}

keyword_enum! {
    /// The CSS `justify-content` property.
    ///
    /// `Normal` is the CSS initial value (CSS Box Alignment L3 §6.5).
    /// In flex contexts it behaves as `flex-start`; in grid contexts
    /// it behaves as `stretch`.
    JustifyContent {
        Normal => "normal",
        Start => "start",
        End => "end",
        FlowStart => "flow-start",
        FlowEnd => "flow-end",
        Left => "left",
        Right => "right",
        FlexStart => "flex-start",
        FlexEnd => "flex-end",
        Center => "center",
        SpaceBetween => "space-between",
        SpaceAround => "space-around",
        SpaceEvenly => "space-evenly",
        Stretch => "stretch",
    }
}

keyword_enum! {
    /// The CSS `align-items` property.
    AlignItems {
        Normal => "normal",
        SelfStart => "self-start",
        SelfEnd => "self-end",
        Start => "start",
        End => "end",
        Stretch => "stretch",
        FlexStart => "flex-start",
        FlexEnd => "flex-end",
        Center => "center",
        FlowStart => "flow-start",
        FlowEnd => "flow-end",
        LastBaseline => "last baseline",
        Baseline => "baseline",
    }
}

keyword_enum! {
    /// The CSS `align-self` property.
    AlignSelf {
        Auto => "auto",
        Normal => "normal",
        SelfStart => "self-start",
        SelfEnd => "self-end",
        Start => "start",
        End => "end",
        Stretch => "stretch",
        FlexStart => "flex-start",
        FlexEnd => "flex-end",
        Center => "center",
        FlowStart => "flow-start",
        FlowEnd => "flow-end",
        LastBaseline => "last baseline",
        Baseline => "baseline",
    }
}

keyword_enum! {
    /// The CSS `align-content` property.
    ///
    /// `Normal` is the CSS initial value (CSS Box Alignment L3 §6.5).
    /// In flex contexts it behaves as `stretch`; in grid contexts
    /// it behaves as `stretch`.
    AlignContent {
        Normal => "normal",
        Start => "start",
        End => "end",
        FlowStart => "flow-start",
        FlowEnd => "flow-end",
        Baseline => "baseline",
        LastBaseline => "last baseline",
        Stretch => "stretch",
        FlexStart => "flex-start",
        FlexEnd => "flex-end",
        Center => "center",
        SpaceBetween => "space-between",
        SpaceAround => "space-around",
        SpaceEvenly => "space-evenly",
    }
}

/// The CSS `flex-basis` property (CSS Flexbox §7.3).
///
/// Represents the initial main size of a flex item before free space distribution.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum FlexBasis {
    /// `auto` — uses the item's main-size property as the basis.
    #[default]
    Auto,
    /// `content` — uses the item's max-content size as the basis.
    Content,
    /// A fixed length in pixels.
    Length(f64),
    /// A percentage of the flex container's main size.
    Percentage(f64),
    /// A length and a percentage awaiting a reference.
    Calc(crate::css_resolve::MixedLength),
}

/// CSS Box Alignment Level 3 `safe`/`unsafe` modifier.
///
/// When `Safe`, alignment falls back to `start` if the aligned content
/// overflows the alignment container (preventing data loss).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum AlignmentSafety {
    /// No overflow safety — items may overflow (CSS default).
    #[default]
    Unsafe,
    /// Fall back to `start` alignment when items would overflow.
    Safe,
}
