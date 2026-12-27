//! Making a handle-form record.

use std::marker::PhantomData;

use crate::value::{Elem, Node, NodeId, Prop, Run, SerializedValue, StringHandle, Value};

/// Why a [`Builder`] cannot make a record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuildError {
    /// An id or a run does not fit `u32`, or a run has no free slot.
    TooLarge,
    /// A reserved node was not filled.
    Unfilled,
}

/// A node that has an id and no content yet. It is filled once.
#[derive(Debug)]
pub struct Reserved(NodeId);

impl Reserved {
    #[must_use]
    pub fn id(&self) -> NodeId {
        self.0
    }
}

/// A run that still takes items.
#[derive(Debug)]
pub struct OpenRun<T> {
    start: usize,
    len: usize,
    slots: usize,
    of: PhantomData<T>,
}

// `len` sizes the run; no caller asks only whether it is empty.
#[allow(clippy::len_without_is_empty)]
impl<T> OpenRun<T> {
    /// The number of items written.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub fn close(self) -> Run<T> {
        Run {
            start: saturate(self.start),
            len: saturate(self.len),
            of: PhantomData,
        }
    }
}

// Every `start` and `len` is checked against `u32` where the list grows.
pub(crate) fn saturate(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The end of `more` items added at `from`, where it fits `u32`.
pub(crate) fn end_of(from: usize, more: usize) -> Result<usize, BuildError> {
    from.checked_add(more)
        .filter(|&end| u32::try_from(end).is_ok())
        .ok_or(BuildError::TooLarge)
}

/// Makes a record of the handle form. It does not validate the record.
pub struct Builder<H: StringHandle> {
    nodes: Vec<Node<H>>,
    props: Vec<(H, Value<H>)>,
    values: Vec<Value<H>>,
    unfilled: usize,
}

impl<H: StringHandle> Default for Builder<H> {
    fn default() -> Self {
        Self::new()
    }
}

impl<H: StringHandle> Builder<H> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            props: Vec::new(),
            values: Vec::new(),
            unfilled: 0,
        }
    }

    /// Takes the next node id, so that the node's children can name it.
    ///
    /// # Errors
    /// [`BuildError::TooLarge`] where the node count would not fit `u32`.
    pub fn reserve(&mut self) -> Result<Reserved, BuildError> {
        let count = end_of(self.nodes.len(), 1)?;
        // A placeholder that allocates nothing.
        self.nodes.push(Node::Set {
            entries: Vec::new(),
        });
        self.unfilled += 1;
        Ok(Reserved(NodeId(saturate(count - 1))))
    }

    /// Opens a run of at most `slots` properties.
    ///
    /// # Errors
    /// [`BuildError::TooLarge`].
    pub fn open_props(&mut self, slots: usize) -> Result<OpenRun<Prop>, BuildError> {
        let start = self.props.len();
        let end = end_of(start, slots)?;
        self.props
            .resize_with(end, || (H::default(), Value::Undefined));
        Ok(OpenRun {
            start,
            len: 0,
            slots,
            of: PhantomData,
        })
    }

    /// Opens a run of elements that holds `leading` and has no free slot.
    ///
    /// # Errors
    /// [`BuildError::TooLarge`].
    pub fn open_elements(
        &mut self,
        leading: impl Iterator<Item = Value<H>>,
    ) -> Result<OpenRun<Elem>, BuildError> {
        let start = self.values.len();
        self.values.extend(leading);
        if u32::try_from(self.values.len()).is_err() {
            self.values.truncate(start);
            return Err(BuildError::TooLarge);
        }
        let len = self.values.len() - start;
        Ok(OpenRun {
            start,
            len,
            slots: len,
            of: PhantomData,
        })
    }

    /// Adds `more` free slots to a run, moving it where it is not the last.
    ///
    /// # Errors
    /// [`BuildError::TooLarge`].
    pub fn grow(&mut self, run: &mut OpenRun<Elem>, more: usize) -> Result<(), BuildError> {
        let slots = end_of(run.slots, more)?;
        let at_end = run.start.checked_add(run.slots) == Some(self.values.len());
        let start = if at_end { run.start } else { self.values.len() };
        let end = end_of(start, slots)?;
        if !at_end {
            for index in run.start..run.start.saturating_add(run.len) {
                let slot = self.values.get_mut(index).ok_or(BuildError::TooLarge)?;
                let value = std::mem::replace(slot, Value::Undefined);
                self.values.push(value);
            }
        }
        self.values.resize_with(end, || Value::Undefined);
        run.start = start;
        run.slots = slots;
        Ok(())
    }

    /// # Errors
    /// [`BuildError::TooLarge`] where the run has no free slot.
    pub fn push_prop(
        &mut self,
        run: &mut OpenRun<Prop>,
        name: H,
        value: Value<H>,
    ) -> Result<(), BuildError> {
        push(&mut self.props, run, (name, value))
    }

    /// # Errors
    /// [`BuildError::TooLarge`] where the run has no free slot.
    pub fn push_element(
        &mut self,
        run: &mut OpenRun<Elem>,
        value: Value<H>,
    ) -> Result<(), BuildError> {
        push(&mut self.values, run, value)
    }

    // Taking the reservation is what lets a node be filled only once.
    #[allow(clippy::needless_pass_by_value)]
    pub fn fill(&mut self, node: Reserved, with: Node<H>) {
        if let Some(slot) = self.nodes.get_mut(node.0.index()) {
            *slot = with;
            self.unfilled = self.unfilled.saturating_sub(1);
        }
    }

    /// # Errors
    /// [`BuildError::Unfilled`] where a reserved node was not filled.
    pub fn finish(self, root: Value<H>) -> Result<SerializedValue<H>, BuildError> {
        if self.unfilled != 0 {
            return Err(BuildError::Unfilled);
        }
        Ok(SerializedValue {
            root,
            strings: PhantomData,
            nodes: self.nodes,
            props: self.props,
            values: self.values,
        })
    }
}

fn push<T, K>(list: &mut [T], run: &mut OpenRun<K>, item: T) -> Result<(), BuildError> {
    // The sum cannot overflow: `start + slots` fits `u32`. The slot can be
    // absent where the run is another builder's.
    let slot = (run.len < run.slots)
        .then(|| run.start + run.len)
        .and_then(|index| list.get_mut(index))
        .ok_or(BuildError::TooLarge)?;
    *slot = item;
    run.len += 1;
    Ok(())
}
