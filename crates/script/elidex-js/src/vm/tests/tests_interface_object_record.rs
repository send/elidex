//! A record of the global object, `WebAssembly`, `NodeFilter`, and every
//! interface object and interface prototype object in each kind of realm, pinned
//! as text.
//!
//! - `<realm>.facts.txt` has a line for each own property of each object: its
//!   attributes and what it holds. Before them stand the parent of the object,
//!   its `length`, its class string and, for a function, its [`CallShape`]. The
//!   lines are sorted.
//! - `<realm>.order.txt` has a line for each object, with its own keys in the
//!   order in which script sees them. The line of the global object shows the
//!   order in which the globals are defined.
//!
//! A function that a property holds, or that gets or sets it, is shown with its
//! `name`, its `length` and, unless it is `CallableOnly`, its shape. One that
//! several properties have is described at the first of them and named after it
//! at the others. What a function does when it is called is not in the record.
//!
//! The interface objects are found by themselves where a data property of the
//! global object or of `WebAssembly` holds one. An interface prototype object that
//! none of those leads to has to be in the list of [`unpublished`].
//!
//! The record is there while the interface objects move to one mechanism
//! (`docs/plans/2026-12-vm-interface-object-installer.md` §6): a pull request that
//! only moves them changes no facts file. The last one of that plan deletes it.
//!
//! # Renewal
//!
//! A member that is added or changed changes a line here. The failure gives the
//! command that writes the files again; its diff goes in the review. Two branches
//! that both changed the files settle the conflict with the same command.
//!
//! The files are those of a build with all features: without `compat-webapi`
//! there are fewer interfaces.

#![cfg(all(feature = "engine", feature = "compat-webapi"))]

use std::collections::BTreeMap;

use super::super::value::{CallShape, JsValue, NativeContext, ObjectId, ObjectKind, VmError};
use super::super::Vm;
use super::tests_platform_object_census::{ecmascript_names, in_realm, Realm};
use super::tests_worker::eval_str_on;

const RENEW: &str = "ELIDEX_RENEW_INTERFACE_RECORD";
const COMMAND: &str = "ELIDEX_RENEW_INTERFACE_RECORD=1 \
    cargo test -p elidex-js --all-features --lib interface_object_record";

/// The interface prototype objects that no property of the global object leads to
/// in one or more of the realms, by the name of the interface. `None` where the
/// realm has not made one.
fn unpublished(vm: &Vm) -> Vec<(&'static str, Option<ObjectId>)> {
    macro_rules! read {
        ($($name:literal $field:ident,)*) => { vec![$(($name, vm.inner.$field)),*] };
    }
    read! {
        "EventTarget" event_target_prototype,
        "Node" node_prototype,
        "CharacterData" character_data_prototype,
        "Text" text_prototype,
        "CDATASection" cdata_section_prototype,
        "DocumentType" document_type_prototype,
        "Element" element_prototype,
        "Document" document_prototype,
        "DocumentFragment" document_fragment_prototype,
        "ShadowRoot" shadow_root_prototype,
        "Attr" attr_prototype,
        "NamedNodeMap" named_node_map_prototype,
        "HTMLCollection" html_collection_prototype,
        "NodeList" node_list_prototype,
        "HTMLOptionsCollection" html_options_collection_prototype,
        "HTMLFormControlsCollection" html_form_controls_collection_prototype,
        "DOMTokenList" dom_token_list_prototype,
        "DOMStringMap" dom_string_map_prototype,
        "ValidityState" validity_state_prototype,
        "CSSStyleSheet" css_stylesheet_prototype,
        "StyleSheetList" style_sheet_list_prototype,
        "CSSStyleDeclaration" css_style_declaration_prototype,
        "Window" window_prototype,
        "DedicatedWorkerGlobalScope" worker_scope_prototype,
        "ServiceWorkerGlobalScope" service_worker_scope_prototype,
        "HTMLElement" html_element_prototype,
        "HTMLAnchorElement" html_anchor_prototype,
        "HTMLAreaElement" html_area_prototype,
        "HTMLBRElement" html_br_prototype,
        "HTMLBaseElement" html_base_prototype,
        "HTMLBodyElement" html_body_prototype,
        "HTMLButtonElement" html_button_prototype,
        "HTMLCanvasElement" html_canvas_prototype,
        "HTMLDListElement" html_dlist_prototype,
        "HTMLDataElement" html_data_prototype,
        "HTMLDataListElement" html_datalist_prototype,
        "HTMLDetailsElement" html_details_prototype,
        "HTMLDialogElement" html_dialog_prototype,
        "HTMLDivElement" html_div_prototype,
        "HTMLFieldSetElement" html_fieldset_prototype,
        "HTMLFormElement" html_form_prototype,
        "HTMLHRElement" html_hr_prototype,
        "HTMLHeadElement" html_head_prototype,
        "HTMLHeadingElement" html_heading_prototype,
        "HTMLHtmlElement" html_html_prototype,
        "HTMLIFrameElement" html_iframe_prototype,
        "HTMLImageElement" html_image_prototype,
        "HTMLInputElement" html_input_prototype,
        "HTMLLIElement" html_li_prototype,
        "HTMLLabelElement" html_label_prototype,
        "HTMLLegendElement" html_legend_prototype,
        "HTMLLinkElement" html_link_prototype,
        "HTMLMapElement" html_map_prototype,
        "HTMLMenuElement" html_menu_prototype,
        "HTMLMetaElement" html_meta_prototype,
        "HTMLMeterElement" html_meter_prototype,
        "HTMLOListElement" html_olist_prototype,
        "HTMLOptGroupElement" html_optgroup_prototype,
        "HTMLOptionElement" html_option_prototype,
        "HTMLOutputElement" html_output_prototype,
        "HTMLParagraphElement" html_p_prototype,
        "HTMLPictureElement" html_picture_prototype,
        "HTMLPreElement" html_pre_prototype,
        "HTMLProgressElement" html_progress_prototype,
        "HTMLQuoteElement" html_quote_prototype,
        "HTMLScriptElement" html_script_prototype,
        "HTMLSelectElement" html_select_prototype,
        "HTMLSlotElement" html_slot_prototype,
        "HTMLSpanElement" html_span_prototype,
        "HTMLStyleElement" html_style_prototype,
        "HTMLTableCaptionElement" html_table_caption_prototype,
        "HTMLTableCellElement" html_table_cell_prototype,
        "HTMLTableColElement" html_table_col_prototype,
        "HTMLTableElement" html_table_prototype,
        "HTMLTableRowElement" html_table_row_prototype,
        "HTMLTableSectionElement" html_table_section_prototype,
        "HTMLTemplateElement" html_template_prototype,
        "HTMLTextAreaElement" html_textarea_prototype,
        "HTMLTimeElement" html_time_prototype,
        "HTMLTitleElement" html_title_prototype,
        "HTMLUListElement" html_ulist_prototype,
        "HTMLUnknownElement" html_unknown_element_prototype,
    }
}

/// `record.add` takes an object once. An object that a recorded one leads to has a
/// name: its own, or that of an ECMA-262 intrinsic; `record.name` throws for any
/// other, so that no part of the chain is left out.
///
/// `record.functions` has the first property, in the order of the text, that each
/// function without a name of the record is found at. `record.shapeOf` is
/// [`shape_of`].
///
/// The names are bindings of the script and not properties of the global object.
const RECORD: &str = r"
let record = {
    objects: [], names: new Map(), functions: new Map(), symbols: new Map(), facts: [], order: [],
    shapeOf: undefined,
    isObject: (v) => (typeof v === 'object' && v !== null) || typeof v === 'function',
    add: (name, object) => {
        const known = record.names.get(object);
        if (known === name) return;
        if (known !== undefined) throw new Error(name + ' is ' + known);
        record.names.set(object, name);
        record.objects.push([name, object]);
    },
    name: (object, from) => {
        if (object === null) return 'null';
        const name = record.names.get(object);
        if (name === undefined) throw new Error(from + ' is an object without a name');
        return name;
    },
    // `@@` is for the well-known symbols, by identity. A key can hold any
    // character: one with a space or a quote would break a line.
    keyText: (key) => {
        if (typeof key === 'symbol') {
            if (!record.symbols.has(key)) throw new Error('the symbol ' + String(key));
            return record.symbols.get(key);
        }
        if (key === '' || key.startsWith('@@') || /[\s']/.test(key)) throw new Error('the key ' + key);
        return key;
    },
    keys: (object) => Object.getOwnPropertyNames(object).concat(Object.getOwnPropertySymbols(object)),
    primitive: (value) => typeof value === 'string' ? JSON.stringify(value) : String(value),
    // The functions of a property, each with its place.
    functionsOf: (name, key, d) => {
        const place = name + ' .' + record.keyText(key);
        return [[place, d.value], [place + ' get', d.get], [place + ' set', d.set]]
            .filter(([, f]) => typeof f === 'function' && !record.names.has(f));
    },
    findFunctions: (name, object) => {
        for (const key of record.keys(object)) {
            const d = Object.getOwnPropertyDescriptor(object, key);
            for (const [place, f] of record.functionsOf(name, key, d)) {
                const first = record.functions.get(f);
                if (first === undefined || place < first) record.functions.set(f, place);
            }
        }
    },
    ownText: (object, key) => {
        const d = Object.getOwnPropertyDescriptor(object, key);
        return d === undefined ? 'absent' : 'value' in d ? record.primitive(d.value) : 'accessor';
    },
    functionText: (place, f) => {
        const first = record.functions.get(f);
        if (first !== place) return 'is ' + first;
        const shape = record.shapeOf(f);
        return record.ownText(f, 'name') + ' ' + record.ownText(f, 'length')
            + (shape === 'CallableOnly' ? '' : ' ' + shape);
    },
    held: (value, place) => {
        if (!record.isObject(value)) return typeof value + ' ' + record.primitive(value);
        if (record.names.has(value)) return record.names.get(value);
        if (typeof value === 'function') return 'function ' + record.functionText(place, value);
        return typeof value;
    },
    accessor: (kind, f, place) => {
        if (f === undefined) return [];
        return [kind + ' ' + (record.names.has(f) ? record.names.get(f) : record.functionText(place + ' ' + kind, f))];
    },
    describe: (name, object) => {
        const head = [
            'parent ' + record.name(Object.getPrototypeOf(object), 'the parent of ' + name),
            'length ' + record.ownText(object, 'length'),
            'class string ' + record.ownText(object, Symbol.toStringTag),
        ];
        if (typeof object === 'function') head.push('shape ' + record.shapeOf(object));
        head.forEach((line, index) => record.facts.push(name + ' ' + index + ' ' + line));
        const keys = [];
        for (const key of record.keys(object)) {
            const d = Object.getOwnPropertyDescriptor(object, key), shown = record.keyText(key);
            const place = name + ' .' + shown;
            keys.push(shown);
            const attributes = ('value' in d ? (d.writable ? 'W' : '-') : 'a')
                + (d.enumerable ? 'E' : '-') + (d.configurable ? 'C' : '-');
            const what = 'value' in d ? record.held(d.value, place)
                : record.accessor('get', d.get, place).concat(record.accessor('set', d.set, place)).join(', ');
            record.facts.push(place + ' ' + attributes + ' ' + what);
        }
        record.order.push([name + ':', ...keys].join(' '));
    },
    intrinsics: (names) => {
        for (const key of Object.getOwnPropertyNames(Symbol)) {
            if (typeof Symbol[key] === 'symbol') record.symbols.set(Symbol[key], '@@' + key);
        }
        for (const name of names) {
            const f = name.split('.').reduce((o, key) => o === undefined ? o : o[key], globalThis);
            if (f === undefined) throw new Error('no ' + name);
            record.names.set(f, name);
            record.names.set(f.prototype, name + '.prototype');
        }
        record.names.set(globalThis, 'globalThis');
        record.objects.push(['globalThis', globalThis]);
    },
    published: () => {
        for (const [path, holder] of [['', globalThis], ['WebAssembly.', WebAssembly]]) {
            for (const key of Object.getOwnPropertyNames(holder)) {
                const d = Object.getOwnPropertyDescriptor(holder, key);
                if (typeof d.value !== 'function' || record.names.has(d.value)) continue;
                const p = Object.getOwnPropertyDescriptor(d.value, 'prototype');
                if (p === undefined || !record.isObject(p.value)) continue;
                record.add(path + key, d.value);
                record.add(path + key + '.prototype', p.value);
            }
        }
        record.add('WebAssembly', WebAssembly);
        if (typeof NodeFilter !== 'undefined') record.add('NodeFilter', NodeFilter);
    },
    describeAll: () => {
        for (const [name, object] of record.objects) record.findFunctions(name, object);
        for (const [name, object] of record.objects) record.describe(name, object);
    },
};
";

/// The [`CallShape`] of a native function, as text.
fn shape_of(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let shape: CallShape = match args {
        [JsValue::Object(id)] => match &ctx.vm.get_object(*id).kind {
            ObjectKind::NativeFunction(function) => function.shape,
            _ => panic!("not a native function"),
        },
        other => panic!("not one object: {other:?}"),
    };
    Ok(JsValue::String(
        ctx.vm.strings.intern(&format!("{shape:?}")),
    ))
}

/// The two texts of a realm: the facts and the order.
fn record(vm: &mut Vm) -> (String, String) {
    let run = |vm: &mut Vm, source: &str| {
        if let Err(error) = vm.eval(source) {
            panic!("{source}: {}", vm.inner.exception_text(&error));
        }
    };
    // Give `object` to an expression of the script, in which it is `recordObject`.
    let hand_over = |vm: &mut Vm, object: ObjectId, source: &str| {
        vm.set_global("recordObject", JsValue::Object(object));
        run(vm, &format!("{source}; delete globalThis.recordObject;"));
    };
    run(vm, RECORD);
    let shape = vm.inner.create_native_function("shapeOf", shape_of);
    hand_over(vm, shape, "record.shapeOf = recordObject");
    let names: Vec<String> = ecmascript_names().map(|name| format!("'{name}'")).collect();
    run(
        vm,
        &format!(
            "record.intrinsics([{}]); record.published();",
            names.join(",")
        ),
    );
    let mut not_made = Vec::new();
    for (name, prototype) in unpublished(vm) {
        match prototype {
            Some(id) => hand_over(
                vm,
                id,
                &format!("record.add('{name}.prototype', recordObject)"),
            ),
            None => not_made.push(format!("{name}.prototype not made")),
        }
    }
    run(vm, "record.describeAll();");
    let facts = eval_str_on(vm, "record.facts.join('\\n')");
    let order = eval_str_on(vm, "record.order.join('\\n')");
    let facts = facts.lines().chain(not_made.iter().map(String::as_str));
    (sorted(facts), sorted(order.lines()))
}

fn sorted<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    let mut lines: Vec<_> = lines.collect();
    lines.sort_unstable();
    lines.join("\n") + "\n"
}

/// The keys of each object, sorted.
fn keys_of_order(order: &str) -> BTreeMap<&str, Vec<&str>> {
    order
        .lines()
        .map(|line| {
            let (name, keys) = line.split_once(':').expect("an object and its keys");
            let mut keys: Vec<_> = keys.split_whitespace().collect();
            keys.sort_unstable();
            (name, keys)
        })
        .collect()
}

/// The keys of each object, sorted. An object without own properties has none.
fn keys_of_facts(facts: &str) -> BTreeMap<&str, Vec<&str>> {
    let mut objects: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for line in facts.lines().filter(|line| !line.ends_with(" not made")) {
        let mut words = line.split(' ');
        let (name, second) = (words.next().unwrap(), words.next().unwrap());
        let keys = objects.entry(name).or_default();
        if let Some(key) = second.strip_prefix('.') {
            keys.push(key);
        }
    }
    for keys in objects.values_mut() {
        keys.sort_unstable();
    }
    objects
}

/// The lines that only one of the two texts has, at most 40.
fn difference(pinned: &str, actual: &str) -> String {
    let only = |mark: char, a: &str, b: &str| -> Vec<String> {
        let b: std::collections::BTreeSet<_> = b.lines().collect();
        let lines = a.lines().filter(|line| !b.contains(line));
        lines.map(|line| format!("{mark} {line}")).collect()
    };
    let mut lines = only('-', pinned, actual);
    lines.extend(only('+', actual, pinned));
    if lines.is_empty() {
        return "the same lines in another order".to_owned();
    }
    let more = lines.len().saturating_sub(40);
    lines.truncate(40);
    if more > 0 {
        lines.push(format!("and {more} more"));
    }
    lines.join("\n")
}

fn check(realm: Realm, files: [(&str, &str); 2]) {
    let mut texts = (String::new(), String::new());
    in_realm(realm, |vm| texts = record(vm));
    let (facts, order) = texts;
    assert_eq!(
        keys_of_order(&order),
        keys_of_facts(&facts),
        "the two files are of the same objects and keys"
    );
    let renew = std::env::var(RENEW).is_ok_and(|value| value == "1");
    let mut failures = Vec::new();
    for ((file, pinned), actual) in files.into_iter().zip([facts, order]) {
        // A checkout on Windows can turn the line ends into CRLF.
        let pinned = pinned.replace("\r\n", "\n");
        if pinned == actual {
            continue;
        }
        if renew {
            let crate_dir = std::env::var_os("CARGO_MANIFEST_DIR")
                .expect("cargo / nextest set CARGO_MANIFEST_DIR at run time");
            let path = std::path::Path::new(&crate_dir)
                .join("src/vm/tests/tests_interface_object_record")
                .join(file);
            std::fs::write(&path, &actual).expect("write the record");
            failures.push(format!("{file}: written, run again without {RENEW}"));
        } else {
            failures.push(format!("{file}:\n{}", difference(&pinned, &actual)));
        }
    }
    assert!(
        failures.is_empty(),
        "{}\n\nIf the change is meant, write the files again and review the diff:\n{COMMAND}",
        failures.join("\n\n")
    );
}

macro_rules! files {
    ($realm:literal) => {
        [
            (
                concat!($realm, ".facts.txt"),
                include_str!(concat!(
                    "tests_interface_object_record/",
                    $realm,
                    ".facts.txt"
                )),
            ),
            (
                concat!($realm, ".order.txt"),
                include_str!(concat!(
                    "tests_interface_object_record/",
                    $realm,
                    ".order.txt"
                )),
            ),
        ]
    };
}

#[test]
fn interface_object_record_of_a_window() {
    check(Realm::Window, files!("window"));
}

#[test]
fn interface_object_record_of_a_dedicated_worker() {
    check(Realm::DedicatedWorker, files!("dedicated_worker"));
}

#[test]
fn interface_object_record_of_a_service_worker() {
    check(Realm::ServiceWorker, files!("service_worker"));
}
