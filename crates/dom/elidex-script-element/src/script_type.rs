//! The type of a script element (WHATWG HTML §4.12.1.1, *prepare the script
//! element* steps 10 to 15).

use elidex_ecs::Attributes;
use elidex_plugin::DomString;

/// The *JavaScript MIME type* essence strings (MIME Sniffing §4.6 MIME type
/// groups).
const JAVASCRIPT_MIME_ESSENCES: [&str; 16] = [
    "application/ecmascript",
    "application/javascript",
    "application/x-ecmascript",
    "application/x-javascript",
    "text/ecmascript",
    "text/javascript",
    "text/javascript1.0",
    "text/javascript1.1",
    "text/javascript1.2",
    "text/javascript1.3",
    "text/javascript1.4",
    "text/javascript1.5",
    "text/jscript",
    "text/livescript",
    "text/x-ecmascript",
    "text/x-javascript",
];

/// A script element's *type*, when it is not null.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScriptType {
    Classic,
    Module,
    ImportMap,
    SpeculationRules,
}

/// *JavaScript MIME type essence match*: the whole string matches, so one with
/// parameters (`text/javascript;charset=utf-8`) does not.
fn is_javascript(type_string: &str) -> bool {
    JAVASCRIPT_MIME_ESSENCES
        .iter()
        .any(|essence| type_string.eq_ignore_ascii_case(essence))
}

/// Steps 10 to 15. `None` is the null type: the element does not run.
pub(crate) fn script_type(attributes: Option<&Attributes>) -> Option<ScriptType> {
    let attribute = |name| attributes.and_then(|a: &Attributes| a.get(name));
    let type_attribute: Option<&DomString> = attribute("type");
    let type_string = match (type_attribute, attribute("language")) {
        (Some(value), _) if value.is_empty() => "text/javascript".to_owned(),
        // A value that is not a scalar string equals none of the names below.
        (Some(value), _) => value.as_scalar()?.to_owned(),
        (None, Some(language)) if !language.is_empty() => {
            format!("text/{}", language.as_scalar()?)
        }
        (None, _) => "text/javascript".to_owned(),
    };
    // Only the type attribute is stripped, and only for JavaScript.
    let stripped = type_string.trim_matches(|c: char| c.is_ascii_whitespace());
    if is_javascript(&type_string) || (type_attribute.is_some() && is_javascript(stripped)) {
        return Some(ScriptType::Classic);
    }
    [
        ("module", ScriptType::Module),
        ("importmap", ScriptType::ImportMap),
        ("speculationrules", ScriptType::SpeculationRules),
    ]
    .into_iter()
    .find_map(|(name, kind)| type_string.eq_ignore_ascii_case(name).then_some(kind))
}
