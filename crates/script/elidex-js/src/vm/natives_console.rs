//! The `console` namespace (Console Standard §1 and §2).
//!
//! Printer (§2.3) is implementation-defined. Here it writes one line to stderr
//! and keeps a bounded copy for the embedder ([`super::Vm::console_messages`]).

use std::collections::HashMap;
use std::time::Instant;

use super::shape::{self, PropertyAttrs};
use super::value::{
    JsValue, NativeContext, Object, ObjectKind, PropertyKey, PropertyStorage, PropertyValue,
    StringId, VmError,
};
use super::webidl_sequence::{webidl_sequence_to_vec, SeqMessages};
use super::{NativeFn, VmInner};

/// Maximum entries retained in the per-VM console-capture buffer
/// (`VmInner::console_capture`). Oldest entries drop first once full,
/// so a chatty page cannot grow the test-oracle buffer without bound.
pub(super) const CONSOLE_CAPTURE_LIMIT: usize = 1024;

/// Per-message byte cap for the capture buffer. The buffer is an
/// always-on embedder/test oracle, not page-visible state, so the count
/// cap alone is not enough — a page logging a few multi-MB values would
/// keep those cloned strings alive across batch unbinds. Each captured
/// message is truncated to this many bytes (stderr still gets the full
/// text), bounding the whole buffer to
/// `CONSOLE_CAPTURE_LIMIT * CONSOLE_CAPTURE_MSG_BYTES`. Realistic test
/// oracle strings are far under this.
pub(super) const CONSOLE_CAPTURE_MSG_BYTES: usize = 4096;

/// The deepest level of groups that Printer still indents (VM-defined), so that
/// a page that opens groups without end does not make every line longer.
const MAX_SHOWN_GROUPS: usize = 32;

/// What the Console Standard associates with a console namespace object.
#[derive(Default)]
pub(crate) struct ConsoleState {
    /// §1.2 count map.
    counts: HashMap<StringId, u64>,
    /// §1.3 group stack. A printed group cannot be reached again, so its depth
    /// is all there is to keep.
    groups: usize,
    /// §1.4 timer table.
    timers: HashMap<StringId, Instant>,
}

/// The operations of the namespace, in the order of the IDL (§1).
const OPERATIONS: &[(&str, NativeFn)] = &[
    ("assert", console_assert),
    ("clear", console_clear),
    ("debug", |ctx, _, args| log_args(ctx, "debug", args)),
    ("error", |ctx, _, args| log_args(ctx, "error", args)),
    ("info", |ctx, _, args| log_args(ctx, "info", args)),
    ("log", |ctx, _, args| log_args(ctx, "log", args)),
    ("table", console_table),
    ("trace", console_trace),
    ("warn", |ctx, _, args| log_args(ctx, "warn", args)),
    ("dir", console_dir),
    ("dirxml", |ctx, _, args| log_args(ctx, "dirxml", args)),
    ("count", console_count),
    ("countReset", console_count_reset),
    ("group", |ctx, _, args| open_group(ctx, "group", args)),
    ("groupCollapsed", |ctx, _, args| {
        open_group(ctx, "groupCollapsed", args)
    }),
    ("groupEnd", console_group_end),
    ("time", console_time),
    ("timeLog", console_time_log),
    ("timeEnd", console_time_end),
];

impl VmInner {
    /// Web IDL §3.13.1, with the prototype that Console Standard §1 asks for: an
    /// empty object that inherits from %Object.prototype%.
    pub(super) fn register_console(&mut self) {
        let mut parent = self.object_prototype;
        for _ in 0..2 {
            parent = Some(self.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: parent,
                extensible: true,
            }));
        }
        let console = parent.expect("allocated above");
        for &(name, func) in OPERATIONS {
            // Every argument in the IDL is optional or variadic, so `length` is 0.
            let function = self.create_native_with_arity(name, func, 0);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                console,
                key,
                PropertyValue::Data(JsValue::Object(function)),
                PropertyAttrs::DATA,
            );
        }
        self.install_builtin_tag(console, "console");
        let name = self.strings.intern("console");
        self.define_global_property(
            name,
            PropertyValue::Data(JsValue::Object(console)),
            PropertyAttrs::METHOD,
        );
    }
}

// -- §2 Supporting abstract operations ----------------------------------------

/// An element of the list that Logger, Formatter and Printer pass on.
enum Part {
    /// Text made here, which no script can reach.
    Text(String),
    Value(JsValue),
}

fn display(ctx: &mut NativeContext<'_>, value: JsValue) -> String {
    let id = super::coerce::to_display_string(ctx.vm, value);
    ctx.vm.strings.get_utf8(id)
}

/// §2.1 Logger, for a list that is not empty.
fn logger(
    ctx: &mut NativeContext<'_>,
    level: &'static str,
    first: Part,
    rest: &[JsValue],
) -> Result<JsValue, VmError> {
    let parts = formatter(ctx, first, rest)?;
    Ok(printer(ctx, level, &parts))
}

/// Logger on the arguments as they are. Step 1: an empty list prints nothing.
fn log_args(
    ctx: &mut NativeContext<'_>,
    level: &'static str,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    match args.split_first() {
        Some((&first, rest)) => logger(ctx, level, Part::Value(first), rest),
        None => Ok(JsValue::Undefined),
    }
}

/// §2.2 Formatter. The recursion of step 8 is the loop. VM-defined: a first
/// element that is not a String holds no specifier; `%o` and `%O` insert what
/// Printer would print; `%c`, which step 6.6 leaves open, is removed with its CSS.
fn formatter(
    ctx: &mut NativeContext<'_>,
    first: Part,
    mut rest: &[JsValue],
) -> Result<Vec<Part>, VmError> {
    let target = match first {
        Part::Text(text) => Ok(text),
        Part::Value(JsValue::String(id)) => Ok(ctx.get_utf8(id)),
        other @ Part::Value(_) => Err(other),
    };
    let mut parts = Vec::with_capacity(rest.len() + 1);
    match target {
        Err(first) => parts.push(first),
        Ok(mut target) => {
            let mut from = 0;
            while let Some((&current, tail)) = rest.split_first() {
                let Some((at, specifier)) = find_specifier(&target, from) else {
                    break;
                };
                let converted = match (specifier, current) {
                    // Step 6.1: %String% describes a Symbol and converts the others.
                    (b's', JsValue::Symbol(_)) | (b'o' | b'O', _) => display(ctx, current),
                    (b's', _) => {
                        let id = ctx.to_string_val(current)?;
                        ctx.get_utf8(id)
                    }
                    (b'c', _) => String::new(),
                    (_, JsValue::Symbol(_)) => "NaN".to_owned(),
                    (b'f', _) => {
                        let n = super::natives::native_parse_float(
                            ctx,
                            JsValue::Undefined,
                            &[current],
                        )?;
                        display(ctx, n)
                    }
                    _ => {
                        let args = [current, JsValue::Number(10.0)];
                        let n = super::natives::native_parse_int(ctx, JsValue::Undefined, &args)?;
                        display(ctx, n)
                    }
                };
                target.replace_range(at..at + 2, &converted);
                // The next search starts from the left again. Only a `%` right before
                // the inserted text can make a new specifier to the left of it.
                from = at.saturating_sub(1);
                rest = tail;
            }
            parts.push(Part::Text(target));
        }
    }
    parts.extend(rest.iter().copied().map(Part::Value));
    Ok(parts)
}

/// The first format specifier (§2.2.1) at or after `from`.
fn find_specifier(target: &str, from: usize) -> Option<(usize, u8)> {
    let bytes = &target.as_bytes()[from..];
    let at = bytes
        .windows(2)
        .position(|pair| pair[0] == b'%' && b"sdifoOc".contains(&pair[1]))?;
    Some((from + at, bytes[at + 1]))
}

/// §2.3 Printer: the elements separated by a space, indented by the open groups.
/// `log` prints bare; the other levels carry a `[level]` prefix.
fn printer(ctx: &mut NativeContext<'_>, level: &'static str, parts: &[Part]) -> JsValue {
    let text: Vec<String> = parts
        .iter()
        .map(|part| match part {
            Part::Text(text) => text.clone(),
            Part::Value(value) => display(ctx, *value),
        })
        .collect();
    let indent = "  ".repeat(ctx.vm.console_state.groups.min(MAX_SHOWN_GROUPS));
    let mut message = indent + &text.join(" ");
    if level == "log" {
        eprintln!("{message}");
    } else {
        eprintln!("[{level}] {message}");
    }
    // The full text went to stderr; the retained copy is bounded by entry count
    // and by bytes.
    if message.len() > CONSOLE_CAPTURE_MSG_BYTES {
        let mut end = CONSOLE_CAPTURE_MSG_BYTES;
        while !message.is_char_boundary(end) {
            end -= 1;
        }
        message = format!(
            "{}…[{} bytes truncated]",
            &message[..end],
            message.len() - end
        );
    }
    if ctx.vm.console_capture.len() >= CONSOLE_CAPTURE_LIMIT {
        ctx.vm.console_capture.pop_front();
    }
    ctx.vm.console_capture.push_back((level, message));
    JsValue::Undefined
}

// -- §1.1 Logging functions ---------------------------------------------------

/// §1.1.1. `condition` is `optional boolean condition = false`.
fn console_assert(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    const MESSAGE: &str = "Assertion failed";
    let (condition, data) = args.split_first().unwrap_or((&JsValue::Undefined, &[]));
    if ctx.to_boolean(*condition) {
        return Ok(JsValue::Undefined);
    }
    let (first, rest) = match data.split_first() {
        Some((&JsValue::String(id), rest)) => (format!("{MESSAGE}: {}", ctx.get_utf8(id)), rest),
        _ => (MESSAGE.to_owned(), data),
    };
    logger(ctx, "assert", Part::Text(first), rest)
}

/// §1.1.2. A line written to stderr cannot be taken back, so step 2 does nothing.
fn console_clear(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    ctx.vm.console_state.groups = 0;
    Ok(JsValue::Undefined)
}

/// §1.1.7. The standard gives no algorithm for the table, and its fallback is to
/// log the argument. `properties` is converted all the same (Web IDL §3.2.21).
fn console_table(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let properties = args.get(1).copied().unwrap_or(JsValue::Undefined);
    if !matches!(properties, JsValue::Undefined) {
        let messages = SeqMessages {
            not_iterable: "Failed to execute 'table' on 'console': properties is not iterable.",
            iter_not_object: "Failed to execute 'table' on 'console': \
                 the iterator of properties is not an object.",
            cap_exceeded: "Failed to execute 'table' on 'console': properties is too long.",
        };
        webidl_sequence_to_vec(ctx, properties, usize::MAX, &messages, |ctx, _, name| {
            ctx.to_string_val(name).map(drop)
        })?;
    }
    log_args(ctx, "table", &args[..args.len().min(1)])
}

/// §1.1.8. VM-defined: the representation of the call stack is only its label.
fn console_trace(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    if args.is_empty() {
        return Ok(printer(ctx, "trace", &[]));
    }
    log_args(ctx, "trace", args)
}

/// §1.1.10. `options` is `optional object?`: a value that is neither an object,
/// null nor undefined is a TypeError (Web IDL §3.2.13, §3.2.20). Printer has no use
/// for the options.
fn console_dir(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    if !matches!(
        args.get(1),
        None | Some(JsValue::Undefined | JsValue::Null | JsValue::Object(_))
    ) {
        return Err(VmError::type_error(
            "Failed to execute 'dir' on 'console': options is not an object.",
        ));
    }
    let item = args.first().copied().unwrap_or(JsValue::Undefined);
    Ok(printer(ctx, "dir", &[Part::Value(item)]))
}

// -- §1.2 Counting, §1.3 Grouping, §1.4 Timing --------------------------------

/// `optional DOMString label = "default"`: undefined takes the default value, and
/// anything else goes through ToString, which can throw.
fn label(ctx: &mut NativeContext<'_>, args: &[JsValue]) -> Result<StringId, VmError> {
    match args.first() {
        None | Some(JsValue::Undefined) => Ok(ctx.intern("default")),
        Some(&value) => ctx.to_string_val(value),
    }
}

/// §1.2.1.
fn console_count(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let label = label(ctx, args)?;
    let count = ctx.vm.console_state.counts.entry(label).or_insert(0);
    *count += 1;
    let concat = format!("{}: {count}", ctx.vm.strings.get_utf8(label));
    logger(ctx, "count", Part::Text(concat), &[])
}

/// §1.2.2.
fn console_count_reset(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let label = label(ctx, args)?;
    if let Some(count) = ctx.vm.console_state.counts.get_mut(&label) {
        *count = 0;
        return Ok(JsValue::Undefined);
    }
    let message = format!("Count for '{}' does not exist", ctx.get_utf8(label));
    logger(ctx, "countReset", Part::Text(message), &[])
}

/// §1.3.1 and §1.3.2, which differ only in how an interactive console shows them.
/// The label is printed inside the parent group, before the push.
fn open_group(
    ctx: &mut NativeContext<'_>,
    level: &'static str,
    data: &[JsValue],
) -> Result<JsValue, VmError> {
    if data.is_empty() {
        printer(ctx, level, &[Part::Text(format!("console.{level}"))]);
    } else {
        log_args(ctx, level, data)?;
    }
    let groups = &mut ctx.vm.console_state.groups;
    *groups = groups.saturating_add(1);
    Ok(JsValue::Undefined)
}

/// §1.3.3.
fn console_group_end(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let groups = &mut ctx.vm.console_state.groups;
    *groups = groups.saturating_sub(1);
    Ok(JsValue::Undefined)
}

/// §1.4.1. A timer that already runs is kept, with the optional warning.
fn console_time(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let label = label(ctx, args)?;
    if ctx.vm.console_state.timers.contains_key(&label) {
        let message = format!("Timer '{}' already exists", ctx.get_utf8(label));
        return Ok(printer(ctx, "time", &[Part::Text(message)]));
    }
    ctx.vm.console_state.timers.insert(label, Instant::now());
    Ok(JsValue::Undefined)
}

/// §1.4.2. It prints through Printer, so `data` is not formatted.
fn console_time_log(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let label = label(ctx, args)?;
    let start = ctx.vm.console_state.timers.get(&label).copied();
    let mut parts = vec![duration(ctx, label, start)];
    parts.extend(args.iter().skip(1).copied().map(Part::Value));
    Ok(printer(ctx, "timeLog", &parts))
}

/// §1.4.3.
fn console_time_end(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let label = label(ctx, args)?;
    let start = ctx.vm.console_state.timers.remove(&label);
    let concat = duration(ctx, label, start);
    Ok(printer(ctx, "timeEnd", &[concat]))
}

/// The label and the time since `start`. The standard does not say what a label
/// without a timer prints; the message is VM-defined.
fn duration(ctx: &NativeContext<'_>, label: StringId, start: Option<Instant>) -> Part {
    let label = ctx.get_utf8(label);
    Part::Text(match start {
        Some(start) => format!("{label}: {:.3} ms", start.elapsed().as_secs_f64() * 1000.0),
        None => format!("Timer '{label}' does not exist"),
    })
}
