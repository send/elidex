//! Writing a generated key into a self-contained record (IndexedDB §6.1 step
//! 1.1.3), as serializing the injected clone would give it.

use std::marker::PhantomData;

use crate::build::end_of;
use crate::check::{is, is_array_index};
use crate::value::{ErrorName, Node, NodeId, Num, Prop, Run, SerializedValue, Str, StrId, Value};

/// Where [`SerializedValue::inject_number`] left the number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Injected {
    /// The record holds the number at the path.
    Kept,
    /// The record does not hold the number at the path, as serializing drops or
    /// converts it.
    Dropped,
}

/// Why [`SerializedValue::inject_number`] changed nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InjectError {
    /// A count would not fit `u32`.
    TooLarge,
    /// The caller broke a precondition.
    Occupied,
}

/// `extra`'s attribute bits of a property made by `CreateDataProperty`.
const DATA_ATTRIBUTES: u8 = 0b111;

/// Where the first name of the tail goes.
#[derive(Clone, Copy)]
enum Place {
    /// A property that holds `undefined`, at this position of its list.
    At(usize),
    /// A property that the holder does not have.
    New,
}

#[derive(Clone, Copy)]
enum Holder {
    Object(Place),
    Array(Place),
    Extra(Place),
    Message,
    Name,
    /// A node that keeps no properties.
    None,
}

impl SerializedValue<StrId> {
    /// Writes the number `n` at `tail` under `holder`: a new Object for each name
    /// but the last, then `n` under the last. An Error's `message` and `name`,
    /// and a node that keeps no properties, take what serializing would.
    ///
    /// `tail` is not empty, `holder` is a node of the record whose property
    /// `tail[0]` is absent or `undefined`, and `n` is an integer from 1 to 2^53.
    /// An Array's `tail[0]` is not `length` nor an array index.
    ///
    /// # Errors
    /// [`InjectError`]; the record is as it was.
    pub fn inject_number(
        &mut self,
        holder: NodeId,
        tail: &[&[u16]],
        n: f64,
    ) -> Result<Injected, InjectError> {
        let (&first, hops) = tail.split_first().ok_or(InjectError::Occupied)?;
        match self.holder(holder, first)? {
            Holder::Message => {
                let text = if hops.is_empty() {
                    // The decimal form of such an integer is its `Number::toString`.
                    n.to_string()
                } else {
                    // VM-defined: the backend runs no script.
                    "[object Object]".to_owned()
                };
                let text: Vec<u16> = text.encode_utf16().collect();
                self.room_for_strings(&[&text])?;
                let text = self.intern(&text);
                if let Some(Node::Error { message, .. }) = self.nodes.get_mut(holder.index()) {
                    *message = Some(text);
                }
                Ok(Injected::Dropped)
            }
            Holder::Name => {
                if let Some(Node::Error { name, .. }) = self.nodes.get_mut(holder.index()) {
                    *name = ErrorName::Error;
                }
                Ok(Injected::Dropped)
            }
            Holder::None => Ok(Injected::Dropped),
            Holder::Object(place) => {
                let slots = match (place, self.nodes.get(holder.index())) {
                    (Place::New, Some(Node::Object { run })) if !self.at_end(run) => {
                        run.len as usize + 1
                    }
                    (Place::New, _) => 1,
                    (Place::At(_), _) => 0,
                };
                self.check_room(tail, slots)?;
                let name = self.intern(first);
                let value = self.make_hops(hops, n);
                self.put_property(holder, place, name, value);
                Ok(Injected::Kept)
            }
            Holder::Array(place) => {
                self.check_room(tail, 0)?;
                let name = self.intern(first);
                let value = self.make_hops(hops, n);
                if let Some(Node::Array { named, .. }) = self.nodes.get_mut(holder.index()) {
                    match place {
                        Place::At(at) => named[at].1 = value,
                        Place::New => named.push((name, value)),
                    }
                }
                Ok(Injected::Kept)
            }
            Holder::Extra(place) => {
                self.check_room(tail, 0)?;
                let name = self.intern(first);
                let value = self.make_hops(hops, n);
                let after_cause = self.position_after_cause(holder);
                if let Some(Node::Error { extra, .. }) = self.nodes.get_mut(holder.index()) {
                    let new = (name, DATA_ATTRIBUTES, value);
                    match place {
                        Place::At(at) => extra[at] = new,
                        // The serializer's order: `cause`, `errors`, the rest.
                        Place::New if is(first, "cause") => extra.insert(0, new),
                        Place::New if is(first, "errors") => extra.insert(after_cause, new),
                        Place::New => extra.push(new),
                    }
                }
                Ok(Injected::Kept)
            }
        }
    }

    /// What `holder` is for the property `first`.
    fn holder(&self, holder: NodeId, first: &[u16]) -> Result<Holder, InjectError> {
        let known = self.find(first);
        let node = self
            .nodes
            .get(holder.index())
            .ok_or(InjectError::Occupied)?;
        Ok(match node {
            Node::Object { run } => {
                let props = run.slice(&self.props).unwrap_or_default();
                Holder::Object(place(props.iter().map(|(name, v)| (*name, v)), known)?)
            }
            Node::Array { named, .. } => {
                if is(first, "length") || is_array_index(first) {
                    return Err(InjectError::Occupied);
                }
                Holder::Array(place(named.iter().map(|(name, v)| (*name, v)), known)?)
            }
            Node::Error { message, .. } if is(first, "message") => {
                if message.is_some() {
                    return Err(InjectError::Occupied);
                }
                Holder::Message
            }
            Node::Error { .. } if is(first, "name") => Holder::Name,
            Node::Error { extra, .. } => {
                Holder::Extra(place(extra.iter().map(|(name, _, v)| (*name, v)), known)?)
            }
            Node::Boolean(_)
            | Node::Number(_)
            | Node::BigInt(_)
            | Node::String(_)
            | Node::Date(_)
            | Node::RegExp { .. }
            | Node::ArrayBuffer { .. }
            | Node::View { .. }
            | Node::Map { .. }
            | Node::Set { .. }
            | Node::Platform { .. } => Holder::None,
        })
    }

    fn find(&self, text: &[u16]) -> Option<StrId> {
        let at = self.strings.iter().position(|s| **s == *text)?;
        u32::try_from(at).ok().map(StrId)
    }

    /// Room for those of `texts` that the table does not have.
    fn room_for_strings(&self, texts: &[&[u16]]) -> Result<(), InjectError> {
        let new = texts
            .iter()
            .enumerate()
            .filter(|&(at, text)| !texts[..at].contains(text) && self.find(text).is_none())
            .count();
        room(self.strings.len(), new)
    }

    /// Room for what writing `tail` adds, where the holder's run takes `slots`
    /// new slots of `props`.
    fn check_room(&self, tail: &[&[u16]], slots: usize) -> Result<(), InjectError> {
        let hops = tail.len() - 1;
        self.room_for_strings(tail)?;
        room(self.nodes.len(), hops)?;
        let props = hops.checked_add(slots).ok_or(InjectError::TooLarge)?;
        room(self.props.len(), props)
    }

    /// The id of `text`, which is added where the table does not have it. There
    /// is room for it.
    fn intern(&mut self, text: &[u16]) -> StrId {
        self.find(text).unwrap_or_else(|| {
            let id = StrId(to_u32(self.strings.len()));
            self.strings.push(Str::from(text));
            id
        })
    }

    /// A new Object for each of `hops`, outermost first as the serializer numbers
    /// them; gives the value that the holder's property takes.
    fn make_hops(&mut self, hops: &[&[u16]], n: f64) -> Value<StrId> {
        let base = self.nodes.len();
        let value_at = |at: usize| {
            if at < hops.len() {
                Value::Node(NodeId(to_u32(base + at)))
            } else {
                Value::Number(Num::new(n))
            }
        };
        for (at, hop) in hops.iter().enumerate() {
            let name = self.intern(hop);
            let run = Run {
                start: to_u32(self.props.len()),
                len: 1,
                of: PhantomData,
            };
            self.props.push((name, value_at(at + 1)));
            self.nodes.push(Node::Object { run });
        }
        value_at(0)
    }

    fn at_end(&self, run: &Run<Prop>) -> bool {
        run.start as usize + run.len as usize == self.props.len()
    }

    /// Sets a property of the Object `holder`. A run that grows moves to the end
    /// of `props`.
    fn put_property(&mut self, holder: NodeId, place: Place, name: StrId, value: Value<StrId>) {
        let Some(Node::Object { run }) = self.nodes.get_mut(holder.index()) else {
            return;
        };
        let start = run.start as usize;
        let old = start..start + run.len as usize;
        match place {
            Place::At(at) => self.props[start + at].1 = value,
            Place::New => {
                if old.end != self.props.len() {
                    run.start = to_u32(self.props.len());
                    for at in old {
                        let moved = std::mem::replace(&mut self.props[at].1, Value::Undefined);
                        self.props.push((self.props[at].0, moved));
                    }
                }
                self.props.push((name, value));
                run.len += 1;
            }
        }
    }

    /// The position after `cause` in the Error's `extra`.
    fn position_after_cause(&self, holder: NodeId) -> usize {
        let Some(Node::Error { extra, .. }) = self.nodes.get(holder.index()) else {
            return 0;
        };
        let first = extra.first().and_then(|&(name, _, _)| self.text(name));
        usize::from(first.is_some_and(|name| is(name, "cause")))
    }
}

/// Where the property named `known` is in `list`.
fn place<'a>(
    mut list: impl Iterator<Item = (StrId, &'a Value<StrId>)>,
    known: Option<StrId>,
) -> Result<Place, InjectError> {
    let mut at = 0;
    let found = list.find(|&(name, _)| {
        let found = Some(name) == known;
        if !found {
            at += 1;
        }
        found
    });
    match found {
        Some((_, Value::Undefined)) => Ok(Place::At(at)),
        Some(_) => Err(InjectError::Occupied),
        None => Ok(Place::New),
    }
}

fn room(from: usize, more: usize) -> Result<(), InjectError> {
    end_of(from, more)
        .map(|_| ())
        .map_err(|_| InjectError::TooLarge)
}

// Room was checked before the first change.
fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}
