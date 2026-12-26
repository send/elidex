//! CSS Variables §3 computed substitution and CSS Cascade §6.1 member replay.

mod substitute;
#[cfg(test)]
mod substitution_tokens;

use super::helpers::PropertyMap;
use crate::cascade::CascadeEntry;
use elidex_plugin::{component_values::ComputedCustomProperties, ComputedStyle, CssValue};
use std::{borrow::Cow, collections::HashMap, sync::Arc};
use substitute::Environment;

pub(crate) struct Resolved<'a> {
    pub(crate) custom: Arc<ComputedCustomProperties>,
    ordinary: HashMap<Cow<'a, str>, (CascadeEntry<'a>, Cow<'a, CssValue>)>,
}

impl Resolved<'_> {
    pub(crate) fn ordinary(&self) -> PropertyMap<'_> {
        self.ordinary
            .iter()
            .map(|(name, (_, value))| (name.as_ref(), value.as_ref()))
            .collect()
    }
}

fn insert<'a, T>(
    map: &mut HashMap<Cow<'a, str>, (CascadeEntry<'a>, T)>,
    key: Cow<'a, str>,
    candidate: CascadeEntry<'a>,
    value: T,
) {
    let entry = map.entry(key);
    if let std::collections::hash_map::Entry::Occupied(previous) = &entry {
        if !candidate.wins(previous.get().0) {
            return;
        }
    }
    entry.insert_entry((candidate, value));
}

pub(crate) fn resolve_candidates<'a>(
    candidates: &[CascadeEntry<'a>],
    parent: &ComputedStyle,
) -> Resolved<'a> {
    resolve_in_context(candidates, parent, false)
}

pub(crate) fn resolve_in_context<'a>(
    candidates: &[CascadeEntry<'a>],
    parent: &ComputedStyle,
    page_descriptors: bool,
) -> Resolved<'a> {
    let mut locals = HashMap::new();
    for &entry in candidates {
        if let CssValue::Custom(components) = entry.value {
            insert(
                &mut locals,
                Cow::Borrowed(entry.property),
                entry,
                components.clone(),
            );
        }
    }
    // CSS Variables §2: inherit the already computed values. Only a
    // declaration on this element requires a separate table.
    let custom = if locals.is_empty() {
        Arc::clone(&parent.custom_properties)
    } else {
        let locals = locals
            .into_iter()
            .map(|(name, (_, seq))| (name.into_owned(), seq))
            .collect();
        Arc::new(Environment::new(&parent.custom_properties, locals).computed())
    };
    let mut ordinary = HashMap::new();
    let mut env = Environment::new(&custom, HashMap::new());
    for &entry in candidates {
        if entry.property.starts_with("--") {
            continue;
        }
        if let CssValue::Pending(seq) = entry.value {
            let expanded = env.ordinary(seq).and_then(|v| {
                if page_descriptors && entry.property == "size" {
                    elidex_css::parse_page_size(v.source())
                        .map(|value| vec![elidex_css::Declaration::new("size", value)])
                } else {
                    #[cfg(test)]
                    if page_descriptors {
                        page_receivers::observe(entry.property, entry.registry);
                    }
                    elidex_css::parse_value_for_property(entry.property, v.source(), entry.registry)
                }
            });
            if let Some(declarations) = expanded {
                for decl in declarations {
                    insert(
                        &mut ordinary,
                        Cow::Owned(decl.property),
                        entry,
                        Cow::Owned(decl.value),
                    );
                }
            } else {
                let members = if page_descriptors && entry.property == "size" {
                    vec!["size".into()]
                } else {
                    elidex_css::declaration_members(entry.property, entry.registry)
                };
                for member in members {
                    insert(
                        &mut ordinary,
                        Cow::Owned(member),
                        entry,
                        Cow::Owned(CssValue::Unset),
                    );
                }
            }
        } else {
            insert(
                &mut ordinary,
                Cow::Borrowed(entry.property),
                entry,
                Cow::Borrowed(entry.value),
            );
        }
    }
    // CSS Variables 1 §2.1: use the winning consumer's location, including
    // after shorthand replay. Inherit already carries a computed list.
    if let Some((entry, value)) = ordinary.get_mut("background-image") {
        if let Some(location) = entry.location {
            resolve_images(value, location);
        }
    }
    Resolved { custom, ordinary }
}

// CSS Values 4 §§4.5.1–2, 4.5.4: preserve local, empty and failed URLs.
fn resolved_url(value: &CssValue, location: &url::Url) -> Option<CssValue> {
    let CssValue::Url(raw) = value else {
        return None;
    };
    if raw.is_empty() || raw.starts_with('#') {
        return None;
    }
    let absolute = location.join(raw).ok()?;
    (absolute.as_str() != raw).then(|| CssValue::Url(absolute.into()))
}

fn resolve_images(value: &mut Cow<'_, CssValue>, location: &url::Url) {
    let CssValue::List(items) = value.as_ref() else {
        if let Some(absolute) = resolved_url(value, location) {
            *value = Cow::Owned(absolute);
        }
        return;
    };
    // Clone the list only on the first actual change. A substituted list
    // is already owned and can be updated in place.
    let first = items
        .iter()
        .enumerate()
        .find_map(|(i, item)| resolved_url(item, location).map(|url| (i, url)));
    if let Some((i, url)) = first {
        if let CssValue::List(items) = value.to_mut() {
            items[i] = url;
            for item in &mut items[i + 1..] {
                if let Some(url) = resolved_url(item, location) {
                    *item = url;
                }
            }
        }
    }
}

#[cfg(test)]
mod page_receivers;
