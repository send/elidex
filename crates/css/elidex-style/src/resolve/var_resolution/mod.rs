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

#[cfg(test)]
pub(crate) fn resolve_candidates<'a>(
    candidates: &[CascadeEntry<'a>],
    parent: &ComputedStyle,
) -> Resolved<'a> {
    resolve_in_context(candidates, parent, false, None)
}

pub(crate) fn resolve_in_context<'a>(
    candidates: &[CascadeEntry<'a>],
    parent: &ComputedStyle,
    page_descriptors: bool,
    base: Option<(&url::Url, &std::cell::Cell<bool>)>,
) -> Resolved<'a> {
    let mut locals = HashMap::new();
    for &entry in candidates {
        if let CssValue::Custom(components) = &entry.declaration.value {
            insert(
                &mut locals,
                Cow::Borrowed(entry.declaration.property.as_str()),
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
        let property = entry.declaration.property.as_str();
        if property.starts_with("--") {
            continue;
        }
        if let CssValue::Pending(seq) = &entry.declaration.value {
            let expanded = env.ordinary(seq).and_then(|v| {
                if page_descriptors && property == "size" {
                    elidex_css::parse_page_size(v.source())
                        .map(|value| vec![elidex_css::Declaration::new("size", value)])
                } else {
                    #[cfg(test)]
                    if page_descriptors {
                        page_receivers::observe(property, entry.registry);
                    }
                    elidex_css::parse_value_for_property(property, v.source(), entry.registry)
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
                let members = if page_descriptors && property == "size" {
                    vec!["size".into()]
                } else {
                    elidex_css::declaration_members(property, entry.registry)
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
                Cow::Borrowed(property),
                entry,
                Cow::Borrowed(&entry.declaration.value),
            );
        }
    }
    if let Some((entry, value)) = ordinary.get_mut("background-image") {
        resolve_winning_images(*entry, value, base);
    }
    Resolved { custom, ordinary }
}

// CSS Variables 1 §2.1: the winning consumer supplies the location even
// after shorthand replay. Only static declarations share a computed result.
fn resolve_winning_images<'a>(
    entry: CascadeEntry<'a>,
    value: &mut Cow<'a, CssValue>,
    base: Option<(&url::Url, &std::cell::Cell<bool>)>,
) {
    let Some((sheet, block)) = entry.location else {
        // The document base can change without changing the declaration.
        if let Some((location, used)) = base {
            resolve_images(value, location, Some(used));
        }
        return;
    };
    let location = sheet.url();
    let Some(cell) = sheet.image(block, entry.position) else {
        resolve_images(value, location, None);
        return;
    };
    let changed = cell.get_or_init(|| {
        let mut result = Cow::Borrowed(&entry.declaration.value);
        resolve_images(&mut result, location, None);
        match result {
            Cow::Borrowed(_) => None,
            Cow::Owned(resolved) => Some(Box::new(resolved)),
        }
    });
    if let Some(resolved) = changed {
        *value = Cow::Borrowed(resolved.as_ref());
    }
}

// CSS Values 4 §§4.5.1–2, 4.5.4: preserve local, empty and failed URLs.
fn resolved_url(
    value: &CssValue,
    location: &url::Url,
    used: Option<&std::cell::Cell<bool>>,
) -> Option<CssValue> {
    let CssValue::Url(raw) = value else {
        return None;
    };
    if raw.is_empty() || raw.starts_with('#') {
        return None;
    }
    // Mark failed relative references too: a different base can make them
    // valid. Special schemes can be relative even with a scheme (https:x).
    let joined = location.join(raw);
    if let Some(flag) = used {
        let independent = joined.as_ref().is_ok_and(|url| {
            raw.split_once(':').is_some_and(|(scheme, rest)| {
                scheme.eq_ignore_ascii_case(url.scheme())
                    && (!url.has_authority() || rest.starts_with("//"))
            })
        });
        if !independent {
            flag.set(true);
        }
    }
    let absolute = joined.ok()?;
    (absolute.as_str() != raw).then(|| CssValue::Url(absolute.into()))
}

fn resolve_images(
    value: &mut Cow<'_, CssValue>,
    location: &url::Url,
    used: Option<&std::cell::Cell<bool>>,
) {
    let CssValue::List(items) = value.as_ref() else {
        if let Some(absolute) = resolved_url(value, location, used) {
            *value = Cow::Owned(absolute);
        }
        return;
    };
    // Clone the list only on the first actual change. A substituted list
    // is already owned and can be updated in place.
    let first = items
        .iter()
        .enumerate()
        .find_map(|(i, item)| resolved_url(item, location, used).map(|url| (i, url)));
    if let Some((i, url)) = first {
        if let CssValue::List(items) = value.to_mut() {
            items[i] = url;
            for item in &mut items[i + 1..] {
                if let Some(url) = resolved_url(item, location, used) {
                    *item = url;
                }
            }
        }
    }
}

#[cfg(test)]
mod page_receivers;
