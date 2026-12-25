//! The pair of conversions between the two forms. Both consume the record.

use std::collections::HashMap;
use std::convert::Infallible;
use std::marker::PhantomData;

use crate::build::saturate;
use crate::check::{check_runs, validate, Invalid, Table};
use crate::value::{
    Field, Node, Run, SerializedValue, Str, StrId, StringForm, StringHandle, Value,
};

impl<H: StringHandle> SerializedValue<H> {
    /// Gives the string-table form, asking `text` once for each distinct handle.
    /// Strings are numbered by first use: the root, then the nodes by id.
    ///
    /// # Errors
    /// The rule of the validation that the record breaks.
    pub fn into_table<'a>(self, text: impl Fn(H) -> &'a [u16]) -> Result<SerializedValue, Invalid> {
        check_runs(&self)?;
        let mut ids = HashMap::new();
        let mut strings: Vec<Str> = Vec::new();
        let Ok(parts) = remap(self, &mut |handle| {
            Ok::<_, Infallible>(*ids.entry(handle).or_insert_with(|| {
                // A table past `u32` repeats an id, and `UnusedString` refuses it.
                let id = StrId(saturate(strings.len()));
                strings.push(text(handle).into());
                id
            }))
        });
        let record = parts.into_record(strings);
        validate(&record, &mut Table::new(&record.strings))?;
        Ok(record)
    }
}

impl SerializedValue<StrId> {
    /// Gives the handle form, calling `enter` once for each string of the table.
    ///
    /// # Errors
    /// The first error of `enter`.
    pub fn into_handles<H: StringHandle, E>(
        self,
        mut enter: impl FnMut(&[u16]) -> Result<H, E>,
    ) -> Result<SerializedValue<H>, E> {
        let handles = self
            .strings
            .iter()
            .map(|s| enter(s))
            .collect::<Result<Vec<H>, E>>()?;
        // A string-table record is validated, so every id is in range.
        let parts = remap(self, &mut |id: StrId| {
            Ok::<_, E>(handles.get(id.0 as usize).copied().unwrap_or_default())
        })?;
        Ok(parts.into_record(PhantomData))
    }
}

/// A record less its string table.
struct Parts<S: StringForm> {
    root: Value<S>,
    nodes: Vec<Node<S>>,
    props: Vec<(S, Value<S>)>,
    values: Vec<Value<S>>,
}

impl<S: StringForm> Parts<S> {
    fn into_record(self, strings: S::Table) -> SerializedValue<S> {
        SerializedValue {
            root: self.root,
            strings,
            nodes: self.nodes,
            props: self.props,
            values: self.values,
        }
    }
}

/// Renames every string, in the order of the walk. Only the items of runs are
/// carried over, so slots outside every run are dropped with their strings.
/// The runs must be inside their lists.
#[allow(clippy::too_many_lines)] // one arm per node kind
fn remap<A, B, E>(
    record: SerializedValue<A>,
    rename: &mut impl FnMut(A) -> Result<B, E>,
) -> Result<Parts<B>, E>
where
    A: StringForm + Copy,
    B: StringForm,
{
    let SerializedValue {
        root,
        nodes,
        props: mut old_props,
        values: mut old_values,
        strings: _,
    } = record;
    let root = value(root, rename)?;
    let mut props = Vec::with_capacity(old_props.len());
    let mut values = Vec::with_capacity(old_values.len());
    let mut nodes_out = Vec::with_capacity(nodes.len());
    for node in nodes {
        nodes_out.push(match node {
            Node::Object { run } => {
                let start = props.len();
                for (name, slot) in run.slice_mut(&mut old_props).unwrap_or_default() {
                    let old = std::mem::replace(slot, Value::Undefined);
                    props.push((rename(*name)?, value(old, rename)?));
                }
                Node::Object {
                    run: run_from(start, props.len()),
                }
            }
            Node::Array {
                length,
                run,
                rest,
                named,
            } => {
                let start = values.len();
                for slot in run.slice_mut(&mut old_values).unwrap_or_default() {
                    let old = std::mem::replace(slot, Value::Undefined);
                    values.push(value(old, rename)?);
                }
                Node::Array {
                    length,
                    run: run_from(start, values.len()),
                    rest: rest
                        .into_iter()
                        .map(|(index, v)| value(v, rename).map(|v| (index, v)))
                        .collect::<Result<_, E>>()?,
                    named: named
                        .into_iter()
                        .map(|(name, v)| Ok::<_, E>((rename(name)?, value(v, rename)?)))
                        .collect::<Result<_, E>>()?,
                }
            }
            Node::Boolean(b) => Node::Boolean(b),
            Node::Number(n) => Node::Number(n),
            Node::BigInt(n) => Node::BigInt(n),
            Node::String(s) => Node::String(rename(s)?),
            Node::Date(time) => Node::Date(time),
            Node::RegExp { source, flags } => Node::RegExp {
                source: rename(source)?,
                flags: rename(flags)?,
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
                    .map(|(k, v)| Ok::<_, E>((value(k, rename)?, value(v, rename)?)))
                    .collect::<Result<_, E>>()?,
            },
            Node::Set { entries } => Node::Set {
                entries: entries
                    .into_iter()
                    .map(|v| value(v, rename))
                    .collect::<Result<_, E>>()?,
            },
            Node::Error {
                name,
                message,
                extra,
            } => Node::Error {
                name,
                message: message.map(&mut *rename).transpose()?,
                extra: extra
                    .into_iter()
                    .map(|(n, attributes, v)| {
                        Ok::<_, E>((rename(n)?, attributes, value(v, rename)?))
                    })
                    .collect::<Result<_, E>>()?,
            },
            Node::Platform { interface, fields } => Node::Platform {
                interface: rename(interface)?,
                fields: fields
                    .into_iter()
                    .map(|(n, field)| {
                        let n = rename(n)?;
                        let field = match field {
                            Field::Value(v) => Field::Value(value(v, rename)?),
                            Field::Bytes(bytes) => Field::Bytes(bytes),
                            Field::Secret(bytes) => Field::Secret(bytes),
                        };
                        Ok::<_, E>((n, field))
                    })
                    .collect::<Result<_, E>>()?,
            },
        });
    }
    Ok(Parts {
        root,
        nodes: nodes_out,
        props,
        values,
    })
}

fn run_from<T>(start: usize, end: usize) -> Run<T> {
    Run {
        start: saturate(start),
        len: saturate(end - start),
        of: PhantomData,
    }
}

fn value<A, B, E>(
    value: Value<A>,
    rename: &mut impl FnMut(A) -> Result<B, E>,
) -> Result<Value<B>, E> {
    Ok(match value {
        Value::Undefined => Value::Undefined,
        Value::Null => Value::Null,
        Value::Boolean(b) => Value::Boolean(b),
        Value::Number(n) => Value::Number(n),
        Value::BigInt(n) => Value::BigInt(n),
        Value::String(s) => Value::String(rename(s)?),
        Value::Node(id) => Value::Node(id),
    })
}
