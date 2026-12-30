//! CSS Values 4 §4.5.4. Derived state of one collected linked sheet.
//! The specified declarations and the CSSOM rule cache stay independent.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use elidex_plugin::CssValue;

use crate::{Declaration, Stylesheet};

/// The declaration block within a single stylesheet. Page indices are
/// physical indices before filtering by media or page selectors.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ImageBlock {
    Rule(u64),
    Page(usize, Option<usize>),
}

/// Initialized only when the declaration wins. None reuses the specified
/// value, including a large URL whose canonical serialization is identical.
pub type ImageResult = OnceLock<Option<Box<CssValue>>>;

#[derive(Debug)]
pub struct SheetLocation {
    url: url::Url,
    images: HashMap<(ImageBlock, usize), ImageResult>,
}

impl SheetLocation {
    pub fn url(&self) -> &url::Url {
        &self.url
    }

    pub fn image(&self, block: ImageBlock, position: usize) -> Option<&ImageResult> {
        self.images.get(&(block, position))
    }

    fn register(&mut self, block: ImageBlock, declarations: &[Declaration]) {
        for (position, decl) in declarations.iter().enumerate() {
            if decl.property != "background-image" {
                continue;
            }
            let has_url = match &decl.value {
                CssValue::Url(_) => true,
                CssValue::List(items) => items.iter().any(|item| matches!(item, CssValue::Url(_))),
                // CSS Variables 1 §2.1: pending substitutions depend on the element.
                _ => false,
            };
            if has_url {
                self.images.insert((block, position), ImageResult::new());
            }
        }
    }
}

impl Stylesheet {
    pub fn location(&self) -> Option<&url::Url> {
        self.location.as_deref().map(SheetLocation::url)
    }

    /// Bind a fresh parse or rebuild the derived state after changing its rules.
    pub fn bind_location(&mut self, location: Option<url::Url>) {
        self.location = location.map(|url| {
            let mut linked = SheetLocation {
                url,
                images: HashMap::new(),
            };
            for rule in self.rules() {
                linked.register(ImageBlock::Rule(rule.rule_id), &rule.declarations);
            }
            for (index, page) in self.page_rules.iter().enumerate() {
                linked.register(ImageBlock::Page(index, None), &page.value.declarations);
                for (margin, (_, declarations)) in page.value.boxes.iter().enumerate() {
                    linked.register(ImageBlock::Page(index, Some(margin)), declarations);
                }
            }
            Arc::new(linked)
        });
    }

    pub(crate) fn refresh_location(&mut self) {
        if let Some(url) = self.location() {
            self.bind_location(Some(url.clone()));
        }
    }
}
