//! Records for the crate's tests: a pool of strings, a builder over it and a
//! reader of JSON literals.

use std::convert::Infallible;

use elidex_serialized_value::{
    BigInt, Builder, Field, Node, NodeId, Num, SerializedValue, StringHandle, Value,
};

/// A string of a [`Pool`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub(crate) struct Text(u32);

impl StringHandle for Text {
    type BigInt = u32;
}

/// The strings and nodes of one record.
#[derive(Default)]
pub(crate) struct Pool {
    builder: Builder<Text>,
    texts: Vec<Vec<u16>>,
}

pub(crate) fn number(n: f64) -> Value<Text> {
    Value::Number(Num::new(n))
}

/// The id of a node's value.
pub(crate) fn node_id(value: &Value<Text>) -> NodeId {
    let Value::Node(id) = value else {
        panic!("not a node");
    };
    *id
}

impl Pool {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn text(&mut self, text: &str) -> Text {
        self.units(text.encode_utf16().collect())
    }

    pub(crate) fn units(&mut self, units: Vec<u16>) -> Text {
        let at = self.texts.iter().position(|t| *t == units);
        let at = at.unwrap_or_else(|| {
            self.texts.push(units);
            self.texts.len() - 1
        });
        Text(u32::try_from(at).unwrap())
    }

    pub(crate) fn string(&mut self, text: &str) -> Value<Text> {
        Value::String(self.text(text))
    }

    /// A node whose children are made already.
    pub(crate) fn node(&mut self, node: Node<Text>) -> Value<Text> {
        let reserved = self.builder.reserve().unwrap();
        let id = reserved.id();
        self.builder.fill(reserved, node);
        Value::Node(id)
    }

    /// A node numbered before the children that `make` makes.
    pub(crate) fn parent(&mut self, make: impl FnOnce(&mut Self) -> Node<Text>) -> Value<Text> {
        let reserved = self.builder.reserve().unwrap();
        let id = reserved.id();
        let node = make(self);
        self.builder.fill(reserved, node);
        Value::Node(id)
    }

    fn props(&mut self, props: Vec<(Text, Value<Text>)>) -> Node<Text> {
        let mut run = self.builder.open_props(props.len()).unwrap();
        for (name, value) in props {
            self.builder.push_prop(&mut run, name, value).unwrap();
        }
        Node::Object { run: run.close() }
    }

    pub(crate) fn object(&mut self, props: Vec<(&str, Value<Text>)>) -> Value<Text> {
        let props = props
            .into_iter()
            .map(|(name, value)| (self.text(name), value))
            .collect();
        let object = self.props(props);
        self.node(object)
    }

    /// An Array of `length`: its leading elements, the ones after a hole, and
    /// its named properties.
    pub(crate) fn array(
        &mut self,
        length: u32,
        leading: Vec<Value<Text>>,
        rest: Vec<(u32, Value<Text>)>,
        named: Vec<(&str, Value<Text>)>,
    ) -> Value<Text> {
        let run = self.builder.open_elements(leading.into_iter()).unwrap();
        let named = named
            .into_iter()
            .map(|(name, value)| (self.text(name), value))
            .collect();
        self.node(Node::Array {
            length,
            run: run.close(),
            rest,
            named,
        })
    }

    pub(crate) fn blob(&mut self, bytes: &[u8], blob_type: &str) -> Value<Text> {
        let fields = self.blob_fields(bytes, blob_type);
        let interface = self.text(crate::key_path::BLOB_INTERFACE);
        self.node(Node::Platform { interface, fields })
    }

    pub(crate) fn file(
        &mut self,
        bytes: &[u8],
        file_type: &str,
        name: &str,
        last_modified: f64,
    ) -> Value<Text> {
        let fields = self.file_fields(bytes, file_type, name, last_modified);
        let interface = self.text(crate::key_path::FILE_INTERFACE);
        self.node(Node::Platform { interface, fields })
    }

    fn file_fields(
        &mut self,
        bytes: &[u8],
        file_type: &str,
        name: &str,
        last_modified: f64,
    ) -> Vec<(Text, Field<Text>)> {
        let mut fields = self.blob_fields(bytes, file_type);
        fields.push((
            self.text(crate::key_path::FILE_NAME_FIELD),
            Field::Value(self.string(name)),
        ));
        fields.push((
            self.text(crate::key_path::FILE_LAST_MODIFIED_FIELD),
            Field::Value(number(last_modified)),
        ));
        fields
    }

    /// A Blob with the fields of a File, which no serializer writes.
    pub(crate) fn blob_with_a_name_and_a_time(&mut self) -> Value<Text> {
        let fields = self.file_fields(&[1], "a/b", "f.txt", 7.0);
        let interface = self.text(crate::key_path::BLOB_INTERFACE);
        self.node(Node::Platform { interface, fields })
    }

    fn blob_fields(&mut self, bytes: &[u8], blob_type: &str) -> Vec<(Text, Field<Text>)> {
        vec![
            (
                self.text(crate::key_path::BLOB_BYTES_FIELD),
                Field::Bytes(bytes.into()),
            ),
            (
                self.text(crate::key_path::BLOB_TYPE_FIELD),
                Field::Value(self.string(blob_type)),
            ),
        ]
    }

    /// The record with the root `root`, in the string-table form.
    pub(crate) fn finish(self, root: Value<Text>) -> SerializedValue {
        let Self { builder, texts } = self;
        builder
            .finish(root)
            .unwrap()
            .into_table(
                |text| texts[text.0 as usize].as_slice(),
                |_| BigInt::new(false, Vec::new()),
            )
            .unwrap()
    }

    /// The value of a JSON literal of Objects, Arrays, Numbers, Strings without
    /// escapes, `true`, `false` and `null`.  A node is numbered before its
    /// children.
    pub(crate) fn literal(&mut self, json: &str) -> Value<Text> {
        let mut rest = json;
        let value = self.read(&mut rest);
        assert!(rest.trim().is_empty(), "{json}");
        value
    }

    fn read(&mut self, rest: &mut &str) -> Value<Text> {
        if eat(rest, "{") {
            let reserved = self.builder.reserve().unwrap();
            let id = reserved.id();
            let mut props = Vec::new();
            while !eat(rest, "}") {
                eat(rest, ",");
                assert!(eat(rest, "\""), "a name: {rest}");
                let name = self.quoted(rest);
                assert!(eat(rest, ":"), "a colon: {rest}");
                props.push((name, self.read(rest)));
            }
            let object = self.props(props);
            self.builder.fill(reserved, object);
            Value::Node(id)
        } else if eat(rest, "[") {
            let reserved = self.builder.reserve().unwrap();
            let id = reserved.id();
            let mut items = Vec::new();
            while !eat(rest, "]") {
                eat(rest, ",");
                items.push(self.read(rest));
            }
            let length = u32::try_from(items.len()).unwrap();
            let run = self.builder.open_elements(items.into_iter()).unwrap();
            self.builder.fill(
                reserved,
                Node::Array {
                    length,
                    run: run.close(),
                    rest: Vec::new(),
                    named: Vec::new(),
                },
            );
            Value::Node(id)
        } else if eat(rest, "\"") {
            Value::String(self.quoted(rest))
        } else if eat(rest, "true") {
            Value::Boolean(true)
        } else if eat(rest, "false") {
            Value::Boolean(false)
        } else if eat(rest, "null") {
            Value::Null
        } else {
            let end = rest.find([',', ']', '}']).unwrap_or(rest.len());
            let (text, after) = rest.split_at(end);
            *rest = after;
            number(text.trim().parse().unwrap())
        }
    }

    /// The String after its opening quote.
    fn quoted(&mut self, rest: &mut &str) -> Text {
        let (text, after) = rest.split_once('"').expect("a closing quote");
        *rest = after;
        self.text(text)
    }
}

/// Take `token` from the start of `rest`, after any space.
fn eat(rest: &mut &str, token: &str) -> bool {
    let trimmed = rest.trim_start();
    let found = trimmed.strip_prefix(token);
    *rest = found.unwrap_or(trimmed);
    found.is_some()
}

/// The record of a JSON literal.
pub(crate) fn record(json: &str) -> SerializedValue {
    let mut pool = Pool::new();
    let root = pool.literal(json);
    pool.finish(root)
}

/// The bytes of a record with its strings numbered by first use, so that two
/// records with equal contents give equal bytes.  The record's own bytes must
/// decode.
pub(crate) fn canonical(value: &SerializedValue) -> Vec<u8> {
    let mut pool = Pool::new();
    let copy = SerializedValue::decode(&value.encode()).unwrap();
    let handles = copy
        .into_handles(
            |units| Ok::<_, Infallible>(pool.units(units.to_vec())),
            |_| Ok(0),
        )
        .unwrap();
    handles
        .into_table(
            |text| pool.texts[text.0 as usize].as_slice(),
            |_| BigInt::new(false, Vec::new()),
        )
        .unwrap()
        .encode()
}

/// [`canonical`] of the record of a JSON literal.
pub(crate) fn bytes(json: &str) -> Vec<u8> {
    canonical(&record(json))
}
