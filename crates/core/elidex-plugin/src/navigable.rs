use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Identity of a navigable across document replacements (HTML §7.3.1).
#[derive(Clone, Debug)]
pub struct NavigableId(Arc<()>);

impl NavigableId {
    #[must_use]
    pub fn fresh() -> Self {
        Self(Arc::new(()))
    }
}

impl PartialEq for NavigableId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for NavigableId {}

impl Hash for NavigableId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::ptr::hash(Arc::as_ptr(&self.0), state);
    }
}
