//! What layout records about a box beside its geometry, for the readers that paint or hit it.

/// The column in which layout put this box, counted from 0 as
/// [`FragmentNode::fragmentainer`](crate::FragmentNode::fragmentainer) is.
///
/// It is on the atomic inlines of a run that breaks between columns. It does not name the
/// container. Only a reader that comes from a broken box of a container may read it, through
/// `column_of` in `elidex-layout-block`. After a pass only an atomic that the pass placed in a
/// column has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InColumn(pub u32);
