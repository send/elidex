//! The parsed stylesheet Arc is issued by the owner's version-stamped ECS cache.
//! Keep one capture per live version and select the last rule in document order.
use super::{AnimationEngine, IndexedRule};
use elidex_css::{media::MediaEnvironment, Stylesheet};
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

#[derive(Clone, Debug)]
pub(super) struct SheetCapture {
    version: Weak<Stylesheet>,
    rules: Vec<Arc<IndexedRule>>,
    environment: Option<MediaEnvironment>,
}

impl SheetCapture {
    fn matches(&self, sheet: &Arc<Stylesheet>, env: &MediaEnvironment) -> bool {
        self.version.as_ptr() == Arc::as_ptr(sheet)
            && self
                .environment
                .as_ref()
                .is_none_or(|previous| previous == env)
    }

    fn new(sheet: &Stylesheet, version: Weak<Stylesheet>, env: &MediaEnvironment) -> Self {
        let registry = sheet.grammar_registry.as_deref();
        let rules = sheet
            .keyframes_raw
            .iter()
            .filter(|leaf| sheet.tree.active(leaf.parent, env))
            .map(|leaf| {
                let (name, body) = &leaf.value;
                let rule = crate::parse::parse_keyframes_with_registry(name, body, registry);
                Arc::new(IndexedRule::new(rule, registry))
            })
            .collect();
        let environment = sheet
            .keyframes_raw
            .iter()
            .any(|leaf| leaf.parent.is_some())
            .then_some(*env);
        Self {
            version,
            rules,
            environment,
        }
    }
}

impl AnimationEngine {
    /// Seed from the construction-time cascade before DOM version stamps are available.
    pub fn from_stylesheets(sheets: &[Stylesheet], env: &MediaEnvironment) -> Self {
        let mut engine = Self::new();
        let captures = sheets
            .iter()
            .filter(|s| !s.keyframes_raw.is_empty())
            .map(|sheet| SheetCapture::new(sheet, Weak::new(), env))
            .collect();
        engine.install_captures(captures);
        engine
    }

    /// Update only changed captures, including membership and source-order changes.
    pub fn sync_stylesheets(&mut self, sheets: &[Arc<Stylesheet>], env: &MediaEnvironment) {
        let relevant = sheets.iter().filter(|s| !s.keyframes_raw.is_empty());
        if self.sheets.len() == relevant.clone().count()
            && self
                .sheets
                .iter()
                .zip(relevant.clone())
                .all(|(capture, sheet)| capture.matches(sheet, env))
        {
            return;
        }
        let mut previous: HashMap<_, _> = Arc::make_mut(&mut self.sheets)
            .drain(..)
            .map(|s| (s.version.as_ptr(), s))
            .collect();
        let captures = relevant
            .map(|sheet| {
                previous
                    .remove(&Arc::as_ptr(sheet))
                    .filter(|capture| capture.matches(sheet, env))
                    .unwrap_or_else(|| SheetCapture::new(sheet, Arc::downgrade(sheet), env))
            })
            .collect();
        self.install_captures(captures);
    }

    fn install_captures(&mut self, captures: Vec<SheetCapture>) {
        let mut rules = HashMap::new();
        for capture in &captures {
            for indexed in &capture.rules {
                Arc::make_mut(&mut self.standalone).remove(&indexed.rule.name);
                rules.insert(indexed.rule.name.clone(), Arc::clone(indexed));
            }
        }
        self.sheets = Arc::new(captures);
        self.stylesheet_rules = Arc::new(rules);
    }
}
