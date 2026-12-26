//! The pair of conversions between the two forms. Both consume the record.

use std::collections::HashMap;
use std::marker::PhantomData;

use crate::build::saturate;
use crate::check::{check_runs, validate_table, Invalid};
use crate::value::{
    BigInt, Field, Node, Run, SerializedValue, StrId, StringForm, StringHandle, Strings, Value,
};

impl<H: StringHandle> SerializedValue<H> {
    /// Gives the string-table form, asking `text` once for each distinct handle and
    /// `bigint` at each place that names a BigInt. Strings are numbered by first
    /// use: the root, then the nodes by id.
    ///
    /// # Errors
    /// The rule of the validation that the record breaks.
    pub fn into_table<'a>(
        self,
        text: impl Fn(H) -> &'a [u16],
        bigint: impl Fn(H::BigInt) -> BigInt,
    ) -> Result<SerializedValue, Invalid> {
        check_runs(&self)?;
        let mut ids = HashMap::new();
        let mut strings = Strings::default();
        let mut to = To {
            string: |handle| {
                Ok::<_, Invalid>(*ids.entry(handle).or_insert_with(|| {
                    // A table past `u32` repeats an id, and `UnusedString` refuses it.
                    let id = StrId(saturate(strings.len()));
                    strings.push(text(handle).iter().copied());
                    id
                }))
            },
            bigint: |handle| Ok(Box::new(bigint(handle))),
        };
        let Self {
            root,
            nodes,
            props: mut old_props,
            values: mut old_values,
            strings: _,
        } = self;
        let root = value(root, &mut to)?;
        let mut props = Vec::with_capacity(old_props.len());
        let mut values = Vec::with_capacity(old_values.len());
        // Only the items of runs are carried over, so slots outside every run are
        // dropped with their strings.
        let nodes = nodes
            .into_iter()
            .map(|mut each| {
                match &mut each {
                    Node::Object { run } => {
                        let start = props.len();
                        for (name, slot) in run.slice_mut(&mut old_props).unwrap_or_default() {
                            let old = std::mem::replace(slot, Value::Undefined);
                            props.push(((to.string)(*name)?, value(old, &mut to)?));
                        }
                        *run = run_from(start, props.len());
                    }
                    Node::Array { run, .. } => {
                        let start = values.len();
                        for slot in run.slice_mut(&mut old_values).unwrap_or_default() {
                            let old = std::mem::replace(slot, Value::Undefined);
                            values.push(value(old, &mut to)?);
                        }
                        *run = run_from(start, values.len());
                    }
                    _ => {}
                }
                node(each, &mut to)
            })
            .collect::<Result<_, Invalid>>()?;
        let record = SerializedValue {
            root,
            strings,
            nodes,
            props,
            values,
        };
        validate_table(&record)?;
        Ok(record)
    }
}

impl SerializedValue<StrId> {
    /// Gives the handle form, calling `enter` once for each string of the table and
    /// `enter_bigint` for each BigInt.
    ///
    /// # Errors
    /// The first error of the two.
    pub fn into_handles<H: StringHandle, E>(
        self,
        mut enter: impl FnMut(&[u16]) -> Result<H, E>,
        mut enter_bigint: impl FnMut(&BigInt) -> Result<H::BigInt, E>,
    ) -> Result<SerializedValue<H>, E> {
        let handles = self
            .strings
            .iter()
            .map(&mut enter)
            .collect::<Result<Vec<H>, E>>()?;
        let mut to = To {
            // A string-table record is validated, so every id is in range.
            string: |id: StrId| Ok(handles.get(id.0 as usize).copied().unwrap_or_default()),
            bigint: |n: Box<BigInt>| enter_bigint(&n),
        };
        // Each list keeps its places, and so every run, and its memory where the
        // two forms have items of one size.
        Ok(SerializedValue {
            root: value(self.root, &mut to)?,
            strings: PhantomData,
            nodes: self
                .nodes
                .into_iter()
                .map(|each| node(each, &mut to))
                .collect::<Result<_, E>>()?,
            props: self
                .props
                .into_iter()
                .map(|(name, v)| Ok::<_, E>(((to.string)(name)?, value(v, &mut to)?)))
                .collect::<Result<_, E>>()?,
            values: self
                .values
                .into_iter()
                .map(|v| value(v, &mut to))
                .collect::<Result<_, E>>()?,
        })
    }
}

/// What a conversion does with each string and each BigInt.
struct To<F, G> {
    string: F,
    bigint: G,
}

/// Converts what a node itself holds. A run stays as it is.
fn node<A, B, E>(
    node: Node<A>,
    to: &mut To<impl FnMut(A) -> Result<B, E>, impl FnMut(A::BigInt) -> Result<B::BigInt, E>>,
) -> Result<Node<B>, E>
where
    A: StringForm,
    B: StringForm,
{
    Ok(match node {
        Node::Object { run } => Node::Object { run },
        Node::Array {
            length,
            run,
            rest,
            named,
        } => Node::Array {
            length,
            run,
            rest: rest
                .into_iter()
                .map(|(index, v)| value(v, to).map(|v| (index, v)))
                .collect::<Result<_, E>>()?,
            named: named
                .into_iter()
                .map(|(name, v)| Ok::<_, E>(((to.string)(name)?, value(v, to)?)))
                .collect::<Result<_, E>>()?,
        },
        Node::Boolean(b) => Node::Boolean(b),
        Node::Number(n) => Node::Number(n),
        Node::BigInt(n) => Node::BigInt((to.bigint)(n)?),
        Node::String(s) => Node::String((to.string)(s)?),
        Node::Date(time) => Node::Date(time),
        Node::RegExp { source, flags } => Node::RegExp {
            source: (to.string)(source)?,
            flags: (to.string)(flags)?,
        },
        Node::ArrayBuffer { bytes } => Node::ArrayBuffer { bytes },
        Node::View {
            kind,
            buffer,
            byte_offset,
            byte_length,
        } => Node::View {
            kind,
            buffer,
            byte_offset,
            byte_length,
        },
        Node::Map { entries } => Node::Map {
            entries: entries
                .into_iter()
                .map(|(k, v)| Ok::<_, E>((value(k, to)?, value(v, to)?)))
                .collect::<Result<_, E>>()?,
        },
        Node::Set { entries } => Node::Set {
            entries: entries
                .into_iter()
                .map(|v| value(v, to))
                .collect::<Result<_, E>>()?,
        },
        Node::Error {
            name,
            message,
            extra,
        } => Node::Error {
            name,
            message: message.map(|s| (to.string)(s)).transpose()?,
            extra: extra
                .into_iter()
                .map(|(n, attributes, v)| Ok::<_, E>(((to.string)(n)?, attributes, value(v, to)?)))
                .collect::<Result<_, E>>()?,
        },
        Node::Platform { interface, fields } => Node::Platform {
            interface: (to.string)(interface)?,
            fields: fields
                .into_iter()
                .map(|(n, field)| {
                    let n = (to.string)(n)?;
                    let field = match field {
                        Field::Value(v) => Field::Value(value(v, to)?),
                        Field::Bytes(bytes) => Field::Bytes(bytes),
                        Field::Secret(bytes) => Field::Secret(bytes),
                    };
                    Ok::<_, E>((n, field))
                })
                .collect::<Result<_, E>>()?,
        },
    })
}

fn run_from<T>(start: usize, end: usize) -> Run<T> {
    Run {
        start: saturate(start),
        len: saturate(end - start),
        of: PhantomData,
    }
}

fn value<A: StringForm, B: StringForm, E>(
    value: Value<A>,
    to: &mut To<impl FnMut(A) -> Result<B, E>, impl FnMut(A::BigInt) -> Result<B::BigInt, E>>,
) -> Result<Value<B>, E> {
    Ok(match value {
        Value::Undefined => Value::Undefined,
        Value::Null => Value::Null,
        Value::Boolean(b) => Value::Boolean(b),
        Value::Number(n) => Value::Number(n),
        Value::BigInt(n) => Value::BigInt((to.bigint)(n)?),
        Value::String(s) => Value::String((to.string)(s)?),
        Value::Node(id) => Value::Node(id),
    })
}
