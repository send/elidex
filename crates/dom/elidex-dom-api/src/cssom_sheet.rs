//! `CSSStyleSheet` / `CSSStyleRule` / `CSSRuleList` / `StyleSheetList` DOM API
//! handlers (CSSOM §§6.1.2, 6.4.3, 6.4.1 and 6.2.2, respectively).
//!
//! ## Storage model
//!
//! Per stylesheet-owning element the parsed `Stylesheet` lives in
//! `SessionCore::cssom_sheets`, keyed by the owner `Entity`.  The cache is
//! populated lazily on first CSSOM access; on every entry the handler
//! checks the owner's source version against the cached snapshot version,
//! and reparses on a generation change. Style owners track HTML children
//! changed steps, and link owners use source identity and version. The cascade
//! still uses the broader document versions. Deletion moves a rule into
//! the session’s detached trees until no wrapper can reach it.
//!
//! ## Mutator round-trip (CRIT-3 Option II)
//!
//! `insertRule` / `deleteRule` mutate the cache, then re-serialise the
//! `Stylesheet` via [`elidex_css::serialize_stylesheet`] and write the
//! result back to the owner's source through `flush_sheet_mutation`:
//! for `<style>` the text is replaced via the `apply_replace_all` primitive
//! with its `MutationRecord`s **discarded** (so the cascade picks up the change
//! and `EcsDom::rev_version` fires for `LiveCollection` invalidation, but a
//! `MutationObserver` does NOT observe the engine-internal serialization as a
//! childList mutation — CSSOM edits are invisible to `MutationObserver`); for `<link>`
//! into the `LinkStylesheet` component (the void element has no text node).
//!
use std::sync::Arc;

use elidex_css::{serialize_stylesheet, Stylesheet};
use elidex_ecs::{EcsDom, Entity, LinkStylesheet};
use elidex_plugin::JsValue;
use elidex_script_session::{
    apply_replace_all_checked, CssomSheetState, DomApiError, DomApiErrorKind, DomApiHandler,
    SessionCore,
};

use crate::util::require_string_arg;

// ---------------------------------------------------------------------------
// Cache plumbing
// ---------------------------------------------------------------------------

/// Divergence-version of a stylesheet owner's source. `<link>` (with a
/// `LinkStylesheet` component) uses the component's monotonic counter;
/// `<style>` uses its subtree `EcsDom::inclusive_descendants_version`.
/// Cascade invalidation includes attributes. CSSOM tracks child edits separately.
pub(crate) fn sheet_version(sheet_entity: Entity, dom: &EcsDom) -> u64 {
    dom.world()
        .get::<&LinkStylesheet>(sheet_entity)
        .map_or_else(
            |_| dom.inclusive_descendants_version(sheet_entity),
            |link| link.version,
        )
}

/// A link can start at the same version after component replacement.
/// Style owners use their caller-specific version and have no link source.
pub(crate) fn same_source(
    old_version: u64,
    old: Option<&Arc<str>>,
    version: u64,
    source: Option<&Arc<str>>,
) -> bool {
    old_version == version && old.map(Arc::as_ptr) == source.map(Arc::as_ptr)
}

/// Apply `parse` to `owner`'s raw stylesheet source: `<link>` lends its
/// `LinkStylesheet` component text in place (no clone — the component can be a
/// large external sheet); `<style>` collects its child text content (CSSOM §6.3
/// associated style sheet vs `<style>` text node). The single owner-source
/// branch, shared by the CSSOM session cache ([`sync_and_get_state`]) and the cascade re-collection
/// ([`collect_document_stylesheets`](crate::collect_document_stylesheets)).
///
/// The re-collection injects the shell's compat/registry parser through this
/// seam (S5-6 §4.2 dependency-injection ruling) so vendor-prefix normalisation
/// and the `transition-*`/`animation-*` handler dispatch are not dropped on a
/// script CSSOM re-parse — `elidex-dom-api` stays engine/compat-agnostic (no
/// `elidex-dom-compat` dependency); the parser is a caller-supplied closure.
pub(crate) fn with_owner_source<R>(
    owner: Entity,
    dom: &EcsDom,
    parse: impl FnOnce(&str) -> R,
) -> R {
    match dom.world().get::<&LinkStylesheet>(owner) {
        Ok(link) => parse(&link.source),
        Err(_) => parse(&dom.child_text_content(owner).to_scalar()),
    }
}

/// Sync the cached `Stylesheet` against the current owner source and
/// return a mutable reference. HTML #the-style-element updates a style block on child
/// changes even when the resulting text is identical.
pub(crate) fn sync_and_get_state<'a>(
    sheet_entity: Entity,
    session: &'a mut SessionCore,
    dom: &mut EcsDom,
) -> &'a mut CssomSheetState {
    sync_with_ids(sheet_entity, session, dom).0
}

fn sync_with_ids<'a>(
    sheet_entity: Entity,
    session: &'a mut SessionCore,
    dom: &mut EcsDom,
) -> (&'a mut CssomSheetState, &'a mut u64) {
    let link = dom
        .world()
        .get::<&LinkStylesheet>(sheet_entity)
        .ok()
        .map(|link| (link.version, Arc::clone(&link.source)));
    let (version, source) = match link {
        Some((version, source)) => (version, Some(source)),
        None => (dom.track_children_version(sheet_entity), None),
    };
    let needs_reparse = session.cssom_sheets.get(&sheet_entity).is_none_or(|s| {
        !same_source(
            s.snapshot_version,
            s.link_source.as_ref(),
            version,
            source.as_ref(),
        )
    });
    if needs_reparse {
        with_owner_source(sheet_entity, dom, |css| {
            let parsed = Stylesheet::parse_with_ids(
                css,
                elidex_css::Origin::Author,
                elidex_style::default_css_property_registry(),
                &mut session.cssom_next_rule_id,
            );
            session.cssom_sheets.insert(
                sheet_entity,
                CssomSheetState {
                    parsed,
                    snapshot_version: version,
                    link_source: source,
                },
            );
        });
    }
    (
        session
            .cssom_sheets
            .get_mut(&sheet_entity)
            .expect("cssom_sheets entry just inserted"),
        &mut session.cssom_next_rule_id,
    )
}

/// Re-serialise the cached parsed stylesheet and write it back to the
/// owner's source, then synchronise [`CssomSheetState::snapshot_version`]
/// so the next `sync_and_get_state` skips a redundant re-parse.
///
/// - `<style>`: the serialised CSS replaces the element's text via
///   `apply_replace_all` (the §4.2.3 replace-all primitive), bumping
///   `EcsDom::rev_version` for cascade / `LiveCollection` invalidation — but its
///   returned `MutationRecord`s are **discarded**, NOT pushed to the session.
///   This re-serialization is engine-internal CSSOM↔source sync, not a
///   script-observable DOM mutation: a `MutationObserver` on the `<style>`'s
///   children must NOT see a childList record for an `insertRule`/`deleteRule`
///   (CSSOM edits are invisible to `MutationObserver`). This is the deliberate
///   counterpart to the public `Node.textContent` setter, which routes through the
///   same primitive but *delivers* the records.
/// - `<link rel="stylesheet">`: the void element has no text node, so the
///   serialised CSS is written into the `LinkStylesheet` component and its
///   monotonic `version` is bumped so readers see the updated sheet.
pub(crate) fn flush_sheet_mutation(
    sheet_entity: Entity,
    session: &mut SessionCore,
    dom: &mut EcsDom,
) {
    let serialized = {
        let state = session
            .cssom_sheets
            .get(&sheet_entity)
            .expect("flush_sheet_mutation called before sync_and_get_state");
        serialize_stylesheet(&state.parsed)
    };
    // Probe link-ness immutably first: the `<style>` arm re-borrows `dom`
    // mutably through `apply_replace_all`, so an `if let Ok(mut link)`
    // scrutinee borrow would extend into the else arm and conflict.
    let is_link = dom.world().get::<&LinkStylesheet>(sheet_entity).is_ok();
    if is_link {
        let (new_version, source) = {
            let mut link = dom
                .world_mut()
                .get::<&mut LinkStylesheet>(sheet_entity)
                .expect("LinkStylesheet present (checked above)");
            link.source = serialized.into();
            link.version = link.version.saturating_add(1);
            (link.version, Arc::clone(&link.source))
        };
        // A `<link>`-sheet CSSOM write-back is a document-visible style
        // mutation, but the raw component write above bumps no tree version —
        // an async turn (timer/worker) whose ONLY effect is a link-sheet
        // `insertRule`/`deleteRule` would be invisible to the document-root
        // version delta and silently lose its render. Bump explicitly
        // (S5-6 §4.2 option A / E11 false-negative direction); the `<style>`
        // arm already bumps via `apply_replace_all`, so this makes the two
        // write-back arms symmetric. No self-trigger: the `<link>` owner's
        // re-collection compare key is the `LinkStylesheet` counter
        // (`sheet_version`'s component-first branch), NOT
        // `inclusive_descendants_version`, so this bump cannot dirty the
        // per-owner compare.
        dom.rev_version_preserving_assignment(sheet_entity);
        if let Some(state) = session.cssom_sheets.get_mut(&sheet_entity) {
            state.snapshot_version = new_version;
            state.link_source = Some(source);
        }
    } else {
        // Engine-internal CSSOM↔source sync: replace the <style>'s text (bumping
        // rev_version for cascade / LiveCollection) but DISCARD the records so a
        // MutationObserver on the <style>'s children does not observe an
        // insertRule/deleteRule as a childList mutation (CSSOM edits are invisible
        // to MutationObserver). `apply_replace_all` returns the records; not
        // pushing them is the record-free path (the public textContent setter
        // pushes the same records — that is the only difference).
        let node = if serialized.is_empty() {
            None
        } else {
            let owner = dom.node_document_for_new_nodes(sheet_entity);
            Some(dom.create_text_with_owner(serialized, owner))
        };
        dom.preserving_children_version(sheet_entity, |dom| {
            let _ = apply_replace_all_checked(dom, sheet_entity, node);
        });
    }
}

/// Run `project` against the rule with `rule_id` (extracted from
/// `args[0]`) under the synced cache; return `default` if the rule_id
/// is absent or `args[0]` is non-numeric. Centralises the
/// "stale rule_id ⇒ spec default" invariant for every rule-level
/// read accessor.
fn with_rule<R>(
    sheet: Entity,
    args: &[JsValue],
    session: &mut SessionCore,
    dom: &mut EcsDom,
    default: R,
    project: impl FnOnce(&elidex_css::CssRule, Option<&elidex_plugin::CssPropertyRegistry>) -> R,
) -> R {
    let Some(rule_id) = rule_id_arg(args) else {
        return default;
    };
    let parsed = rule_sheet(sheet, Some(rule_id), session, dom);
    parsed
        .rules
        .iter()
        .find(|r| r.rule_id == rule_id)
        .map_or(default, |r| project(r, parsed.grammar_registry.as_deref()))
}

fn syntax_error(message: impl Into<String>) -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::SyntaxError,
        message: message.into(),
    }
}

fn index_size_error(message: impl Into<String>) -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::IndexSizeError,
        message: message.into(),
    }
}

// ---------------------------------------------------------------------------
/// CSSOM §6.4. All reads follow the original rule ID after removal.
pub fn rule_sheet<'a>(
    owner: Entity,
    parent: Option<u64>,
    session: &'a mut SessionCore,
    dom: &mut EcsDom,
) -> &'a Stylesheet {
    if let Some(id) = parent.filter(|&id| session.detached_rules.get(owner, id).is_some()) {
        return session
            .detached_rules
            .get(owner, id)
            .expect("membership checked");
    }
    &sync_and_get_state(owner, session, dom).parsed
}

/// CSSOM §6.4.2. Deletion severs the parent sheet connection even
/// though the detached rule remains readable through `rule_sheet`.
#[must_use]
pub fn parent_style_sheet(owner: Entity, id: u64, session: &SessionCore) -> Option<Entity> {
    session
        .detached_rules
        .get(owner, id)
        .is_none()
        .then_some(owner)
}

/// CSS Conditional 3 §7.3. Only an attached rule can match the given
/// document's Window. A matching query alone is insufficient.
pub fn media_rule_matches(
    document: Entity,
    owner: Entity,
    id: u64,
    environment: &elidex_css::media::MediaEnvironment,
    session: &mut SessionCore,
    dom: &mut EcsDom,
) -> bool {
    dom.is_connected(owner)
        && dom.owner_document(owner) == Some(document)
        && parent_style_sheet(owner, id, session).is_some()
        && sync_and_get_state(owner, session, dom)
            .parsed
            .condition_matches(id, Some(environment))
}

enum Edit<R> {
    Changed(R),
    Unchanged(R),
}

fn edit_sheet<R>(
    owner: Entity,
    target: Option<u64>,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    edit: impl FnOnce(&mut Stylesheet, &mut u64) -> Result<Edit<R>, DomApiError>,
) -> Result<R, DomApiError> {
    let detached = target.filter(|&id| session.detached_rules.get(owner, id).is_some());
    let result = if let Some(id) = detached {
        let ids = &mut session.cssom_next_rule_id;
        session
            .detached_rules
            .edit(owner, id, |tree| edit(tree, ids))
            .expect("detached membership checked")?
    } else {
        let (state, ids) = sync_with_ids(owner, session, dom);
        edit(&mut state.parsed, ids)?
    };
    if detached.is_none() && matches!(result, Edit::Changed(_)) {
        flush_sheet_mutation(owner, session, dom);
    }
    let (Edit::Changed(value) | Edit::Unchanged(value)) = result;
    Ok(value)
}

fn edit_error(error: &elidex_css::RuleEditError) -> DomApiError {
    use elidex_css::RuleEditError;
    match error {
        RuleEditError::IndexSize => index_size_error("Rule index out of range"),
        RuleEditError::Syntax => syntax_error("Expected a single CSS rule"),
        RuleEditError::MissingParent => DomApiError::not_found("Missing grouping rule"),
    }
}

/// CSSOM §4.4. Dispatch through the same edit path for detached groups.
pub enum MediaEdit {
    Set,
    Append,
    Delete,
}

impl DomApiHandler for MediaEdit {
    fn method_name(&self) -> &str {
        match self {
            Self::Set => "media.set",
            Self::Append => "media.append",
            Self::Delete => "media.delete",
        }
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(id) = rule_id_arg(args) else {
            return Ok(JsValue::Undefined);
        };
        let text = require_string_arg(args, 1)?;
        let mut list = elidex_css::media::parse_media_query_list(&text);
        let Some(current) = rule_sheet(this, Some(id), session, dom).media_list(id) else {
            return Ok(JsValue::Undefined);
        };
        if !matches!(self, Self::Set) {
            if list.0.len() != 1 {
                return Ok(JsValue::Undefined);
            }
            // CSSOM §4.2 compares serialized queries, including implicit "all".
            let query = list.0.remove(0);
            let serialized = query.to_string();
            list = current.clone();
            if matches!(self, Self::Append) {
                if list.0.iter().any(|q| q.to_string() == serialized) {
                    return Ok(JsValue::Undefined);
                }
                list.0.push(query);
            } else {
                list.0.retain(|q| q.to_string() != serialized);
                if &list == current {
                    return Err(DomApiError::not_found("Medium not found"));
                }
            }
        }
        edit_sheet(this, Some(id), session, dom, |sheet, _| {
            sheet.tree.replace_media(id, &list);
            Ok(Edit::Changed(JsValue::Undefined))
        })
    }
}

/// `CSSStyleSheet.insertRule(rule, index)` (CSSOM §6.1.2) — parse the rule
/// text, assign the next stable `rule_id`, splice into the rule list, then
/// re-serialise.  Returns the new rule's index.  Per spec:
/// - omitted `index` defaults to `0`
/// - `index > rules.length` throws `IndexSizeError`
/// - unparseable / multi-rule input throws `SyntaxError`
pub struct InsertRule;

impl DomApiHandler for InsertRule {
    fn method_name(&self) -> &str {
        "stylesheet.insertRule"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let rule_text = require_string_arg(args, 0)?;
        // Host-side `native_sheet_insert_rule` applies the WebIDL
        // `optional unsigned long index = 0` coercion: `args[1]` is
        // guaranteed to be a non-negative `JsValue::Number` (or 0.0
        // for the absent case). Anything else is a binding-layer bug.
        let index_f = match args.get(1).cloned() {
            Some(JsValue::Number(n)) if n.is_finite() && n >= 0.0 => n,
            _ => 0.0,
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = index_f as usize;

        let parent = rule_id_arg(args.get(2..).unwrap_or_default());
        edit_sheet(this, parent, session, dom, |sheet, ids| {
            sheet
                .insert_rule_at(parent, index, &rule_text, ids)
                .map_err(|error| edit_error(&error))?;
            Ok(Edit::Changed(JsValue::Number(index_f)))
        })
    }
}

/// `CSSStyleSheet.deleteRule(index)` (CSSOM §6.1.2). Per spec:
/// - `index >= rules.length` throws `IndexSizeError`
pub struct DeleteRule;

impl DomApiHandler for DeleteRule {
    fn method_name(&self) -> &str {
        "stylesheet.deleteRule"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        // Host-side `native_sheet_delete_rule` already applied the
        // WebIDL `unsigned long` → ToUint32 coercion (and threw TypeError
        // on missing arg), so we only need to handle the `JsValue::Number`
        // payload. A non-Number reaching here is a binding-layer bug,
        // not a script-level error — surface as `Other`.
        let JsValue::Number(idx_f) = args.first().cloned().unwrap_or(JsValue::Undefined) else {
            return Err(DomApiError {
                kind: DomApiErrorKind::Other,
                message: "stylesheet.deleteRule: numeric index expected from binding layer".into(),
            });
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = idx_f as usize;

        let parent = rule_id_arg(&args[1..]);
        let detached = edit_sheet(this, parent, session, dom, |sheet, _| {
            sheet
                .remove_rule_at(parent, index)
                .map(Edit::Changed)
                .map_err(|error| edit_error(&error))
        })?;
        let root = detached
            .single_rule_id()
            .expect("only exposed rules can be deleted");
        session.detached_rules.insert(this, root, detached);
        // Internal return for the binding to discard unobserved subtrees.
        #[allow(clippy::cast_precision_loss)]
        Ok(JsValue::Number(root as f64))
    }
}

// ---------------------------------------------------------------------------
// Rule-level handlers — keyed by `(sheet entity, rule_id)` where the rule_id
// arrives as `args[0]` (Number).  Returns spec defaults (empty string / null)
// when the rule_id is no longer present so stale wrapper reads do not throw.
// ---------------------------------------------------------------------------

fn rule_id_arg(args: &[JsValue]) -> Option<u64> {
    match args.first().cloned() {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(JsValue::Number(n)) if n.is_finite() && n >= 0.0 => Some(n as u64),
        _ => None,
    }
}

/// Append the serialisation of one [`Declaration`](elidex_css::Declaration) to `out` (`property:
/// value[ !important]`). Used by [`RuleStyleCssText`] to build the
/// declaration-block text in a single allocation rather than collecting
/// per-declaration `String`s into a `Vec` and joining (PR-B review F4).
fn push_declaration(out: &mut String, decl: &elidex_css::Declaration) {
    use elidex_plugin::css_serialization;
    css_serialization::push_declaration(
        out,
        &decl.property,
        &decl.value.to_css_string(),
        css_serialization::retains_authored_tokens(&decl.value),
        decl.important,
    );
}

// CSS Cascade 5 §6.1. Within a declaration block, later declarations
// win ties, but normal declarations cannot displace important ones.
fn winner<'a>(
    old: &'a elidex_css::Declaration,
    new: &'a elidex_css::Declaration,
) -> &'a elidex_css::Declaration {
    if old.important && !new.important {
        old
    } else {
        new
    }
}

fn winning_property<'a>(
    decls: &'a [elidex_css::Declaration],
    name: &str,
) -> Option<&'a elidex_css::Declaration> {
    decls.iter().filter(|d| d.property == name).reduce(winner)
}

/// CSSOM §6.6.1. Keep first-occurrence order for enumeration and
/// serialization. InlineStyle already resolves priority at parse time.
fn unique_properties(decls: &[elidex_css::Declaration]) -> Vec<&elidex_css::Declaration> {
    let mut slots = std::collections::HashMap::with_capacity(decls.len());
    let mut result = Vec::with_capacity(decls.len());
    for d in decls {
        let slot = *slots.entry(d.property.as_str()).or_insert(result.len());
        if slot == result.len() {
            result.push(d);
        } else {
            result[slot] = winner(result[slot], d);
        }
    }
    result
}

/// CSSOM §6.4.2. Group serialization includes direct children.
pub struct RuleCssText;

impl DomApiHandler for RuleCssText {
    fn method_name(&self) -> &str {
        "rule.cssText.get"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let text = rule_id_arg(args)
            .and_then(|id| {
                let sheet = rule_sheet(this, Some(id), session, dom);
                if let Some(rule) = sheet.rules.iter().find(|r| r.rule_id == id) {
                    return rule.standalone_css_text();
                }
                sheet.rule_css_text(id, |rule| {
                    let mut out = String::new();
                    for declaration in unique_properties(&rule.declarations) {
                        if !out.is_empty() {
                            out.push(' ');
                        }
                        push_declaration(&mut out, declaration);
                        out.push(';');
                    }
                    out
                })
            })
            .unwrap_or_default();
        Ok(JsValue::String(text.into()))
    }
}

/// CSSOM §6.4.3. Resolve the original ID after Web IDL conversion,
/// which may have removed the rule or replaced the owner's source.
pub struct SetRuleSelectorText;

impl DomApiHandler for SetRuleSelectorText {
    fn method_name(&self) -> &'static str {
        "rule.selectorText.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(id) = rule_id_arg(args) else {
            return Ok(JsValue::Undefined);
        };
        let text = require_string_arg(args, 1)?;
        if !dom.world().contains(this) && session.detached_rules.get(this, id).is_none() {
            return Ok(JsValue::Undefined);
        }
        edit_sheet(this, Some(id), session, dom, |sheet, _| {
            let changed = sheet
                .rules
                .iter_mut()
                .find(|rule| rule.rule_id == id)
                .is_some_and(|rule| rule.set_selector_text(&text));
            Ok(if changed {
                Edit::Changed(JsValue::Undefined)
            } else {
                Edit::Unchanged(JsValue::Undefined)
            })
        })
    }
}

/// CSSOM §6.4.3, serialize the associated selector list.
pub struct RuleSelectorText;

impl DomApiHandler for RuleSelectorText {
    fn method_name(&self) -> &str {
        "rule.selectorText.get"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let text = with_rule(this, args, session, dom, String::new(), |r, _| {
            r.serialized_selector().unwrap_or_default()
        });
        Ok(JsValue::String(text.into()))
    }
}

/// `CSSStyleRule.style.getPropertyValue(name)` — read declaration for
/// the named property from the rule's parsed declarations. Returns the
/// empty string when the rule_id is stale or the property is absent.
pub struct RuleStyleGetPropertyValue;

impl DomApiHandler for RuleStyleGetPropertyValue {
    fn method_name(&self) -> &str {
        "rule.style.getPropertyValue"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let property = require_string_arg(args, 1)?;
        let normalized = crate::util::normalize_property_name(&property);
        let value = with_rule(this, args, session, dom, String::new(), |r, registry| {
            // A shorthand reconstructs from its longhands via the same canonical
            // `elidex_style::serialize_shorthand_value` the inline path
            // uses — rules are always parser-expanded, so a shorthand key
            // never appears in `declarations` directly.
            let value_of = |name: &str| {
                winning_property(&r.declarations, name)
                    .map(|d| (d.value.to_css_string(), d.important))
            };
            elidex_style::serialize_shorthand_value(
                registry.unwrap_or_else(|| elidex_style::default_css_property_registry()),
                &normalized,
                value_of,
            )
            .or_else(|| value_of(&normalized).map(|(value, _)| value))
            .unwrap_or_default()
        });
        Ok(JsValue::String(value.into()))
    }
}

/// `CSSStyleRule.style.getPropertyPriority(name)` — returns `"important"`
/// when the rule's declaration for the named property carries the
/// `!important` flag, the empty string otherwise (CSSOM §6.6.1). The
/// highest priority wins, mirroring `getPropertyValue`.
pub struct RuleStyleGetPropertyPriority;

impl DomApiHandler for RuleStyleGetPropertyPriority {
    fn method_name(&self) -> &str {
        "rule.style.getPropertyPriority"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let property = require_string_arg(args, 1)?;
        let normalized = crate::util::normalize_property_name(&property);
        let important = with_rule(this, args, session, dom, false, |r, registry| {
            // §6.6.1 getPropertyPriority step 1.2: a shorthand reads
            // "important" iff every mapped longhand does (the parser
            // stores rules longhand-expanded, so the shorthand key
            // itself never appears in `declarations`).
            let is_important =
                |name: &str| winning_property(&r.declarations, name).is_some_and(|d| d.important);
            let longhands = elidex_css::shorthand_family(&normalized, registry)
                .map(|family| family.members)
                .unwrap_or_default();
            if longhands.is_empty() || r.declarations.iter().any(|d| d.property == normalized) {
                is_important(&normalized)
            } else {
                longhands.iter().all(|name| is_important(name))
            }
        });
        Ok(JsValue::String(
            if important { "important" } else { "" }.to_string().into(),
        ))
    }
}

/// `CSSStyleRule.style.length` — number of declared properties (after
/// shorthand expansion) for the rule.
pub struct RuleStyleLength;

impl DomApiHandler for RuleStyleLength {
    fn method_name(&self) -> &str {
        "rule.style.length"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        #[allow(clippy::cast_precision_loss)]
        let len = with_rule(this, args, session, dom, 0.0, |r, _| {
            unique_properties(&r.declarations).len() as f64
        });
        Ok(JsValue::Number(len))
    }
}

/// `CSSStyleRule.style[i]` — declared property name at index `i`.
pub struct RuleStyleItem;

impl DomApiHandler for RuleStyleItem {
    fn method_name(&self) -> &str {
        "rule.style.item"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        // CSSOM §6.6.1 `item(unsigned long index)` — WebIDL ToUint32
        // coercion (NaN → 0), matching the inline `StyleItem` path.
        let idx_f = match args.get(1) {
            Some(JsValue::Number(n)) => *n,
            _ => 0.0,
        };
        let idx = crate::util::webidl_unsigned_long(idx_f);
        let name = with_rule(this, args, session, dom, String::new(), |r, _| {
            unique_properties(&r.declarations)
                .get(idx)
                .map_or_else(String::new, |d| d.property.clone())
        });
        Ok(JsValue::String(name.into()))
    }
}

/// `CSSStyleRule.style.cssText` (read) — concatenated declaration block
/// as CSS text (`property: value; …`).  Per CSSOM §6.6.1.4 "serialize
/// a CSS declaration block": each property name appears at most once;
/// duplicates collapse to the cascade-winning declaration.
pub struct RuleStyleCssText;

impl DomApiHandler for RuleStyleCssText {
    fn method_name(&self) -> &str {
        "rule.style.cssText.get"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let text = with_rule(this, args, session, dom, String::new(), |r, _| {
            let mut out = String::new();
            for (i, d) in unique_properties(&r.declarations).iter().enumerate() {
                if i > 0 {
                    out.push_str("; ");
                }
                push_declaration(&mut out, d);
            }
            out
        });
        Ok(JsValue::String(text.into()))
    }
}

// ---------------------------------------------------------------------------
// document.styleSheets walker
// ---------------------------------------------------------------------------

/// Collect all stylesheet-owning element entities (`<style>` and loaded
/// `<link rel="stylesheet">`) in document (tree) order. Backs the
/// host-side `document.styleSheets` indexed-property exotic and `item`
/// (CSSOM §6.2 orders document-associated sheets in tree order after HTTP Link sheets).
#[must_use]
pub fn collect_stylesheet_owners(document: Entity, dom: &EcsDom) -> Vec<Entity> {
    let mut out = Vec::new();
    walk_styles(document, dom, |e| out.push(e));
    out
}

/// Count stylesheet-owning entities under `document` without
/// materialising the entity list. Backs `document.styleSheets.length` so
/// the common length-only read path avoids a per-access `Vec` allocation.
#[must_use]
pub fn count_stylesheet_owners(document: Entity, dom: &EcsDom) -> usize {
    let mut n: usize = 0;
    walk_styles(document, dom, |_| n += 1);
    n
}

/// `true` if `entity` is a `<link>` with an associated CSS style sheet —
/// non-null only after a successful load (CSSOM §6.3), i.e. a
/// `LinkStylesheet` component is attached. Backs the host `link.sheet`
/// getter (CSSOM §6.3.2 `LinkStyle.sheet`).
#[must_use]
pub fn link_has_loaded_sheet(entity: Entity, dom: &EcsDom) -> bool {
    dom.world().get::<&LinkStylesheet>(entity).is_ok()
}

/// Resolved absolute URL of a `<link>`-loaded sheet (CSSOM §6.1.1
/// `StyleSheet.href`); `None` for a `<style>` sheet (no href). Backs the
/// host `sheet.href` getter.
#[must_use]
pub fn link_sheet_href(entity: Entity, dom: &EcsDom) -> Option<String> {
    dom.world()
        .get::<&LinkStylesheet>(entity)
        .ok()
        .map(|link| link.href.clone())
}

fn walk_styles(document: Entity, dom: &EcsDom, mut visit: impl FnMut(Entity)) {
    dom.traverse_descendants(document, |entity| {
        if owns_sheet(entity, dom) {
            visit(entity);
        }
        true
    });
}

/// CSSOM §§6.2 and 6.2.3 include document-associated sheets in tree order: that of a `<style>`,
/// and that of a `<link rel="stylesheet">` once its resource has loaded (CSSOM §6.3), which the
/// `LinkStylesheet` component attached by the resource loader says.
pub(crate) fn owns_sheet(entity: Entity, dom: &EcsDom) -> bool {
    has_name(entity, dom, "style") || dom.world().get::<&LinkStylesheet>(entity).is_ok()
}

/// An element that has a sheet, or gets one when its resource has loaded. Its name says it, so
/// the answer changes for no element.
pub(crate) fn can_own_sheet(entity: Entity, dom: &EcsDom) -> bool {
    has_name(entity, dom, "style") || has_name(entity, dom, "link")
}

/// ASCII case-insensitive tag match per WHATWG DOM §4.2.6.2: `<STYLE>` (mixed-case via raw
/// `create_element_with_owner`) is a valid HTML style element and must surface in
/// `document.styleSheets`.
fn has_name(entity: Entity, dom: &EcsDom, name: &str) -> bool {
    dom.with_tag_name(entity, |tag| {
        tag.is_some_and(|tag| tag.eq_ignore_ascii_case(name))
    })
}

#[cfg(test)]
mod media_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn rule_priority_for_registered_transition_uses_the_sheet_registry() {
        use super::{
            DomApiHandler, EcsDom, InsertRule, JsValue, RuleStyleGetPropertyPriority, SessionCore,
        };
        let mut dom = EcsDom::new();
        let sheet =
            dom.create_element_ownerless_fixture("style", elidex_ecs::Attributes::default());
        let mut session = SessionCore::new();
        InsertRule
            .invoke(
                sheet,
                &[
                    JsValue::String("div { transition: initial !important }".into()),
                    JsValue::Number(0.),
                ],
                &mut session,
                &mut dom,
            )
            .unwrap();
        let id = session.cssom_sheets[&sheet].parsed.rules[0].rule_id;
        #[allow(clippy::cast_precision_loss)]
        let args = [
            JsValue::Number(id as f64),
            JsValue::String("transition".into()),
        ];
        assert_eq!(
            RuleStyleGetPropertyPriority
                .invoke(sheet, &args, &mut session, &mut dom)
                .unwrap(),
            JsValue::String("important".into())
        );
    }

    #[test]
    fn inserted_rule_flex_members_keep_priority_and_following_declaration() {
        use super::{
            DomApiHandler, EcsDom, InsertRule, JsValue, RuleStyleGetPropertyPriority,
            RuleStyleGetPropertyValue, SessionCore,
        };
        let mut dom = EcsDom::new();
        let sheet =
            dom.create_element_ownerless_fixture("style", elidex_ecs::Attributes::default());
        let mut session = SessionCore::new();
        InsertRule
            .invoke(
                sheet,
                &[
                    JsValue::String("div {flex:10px 2 3 !important; width:5px}".into()),
                    JsValue::Number(0.),
                ],
                &mut session,
                &mut dom,
            )
            .unwrap();
        #[allow(clippy::cast_precision_loss)]
        let id = session.cssom_sheets[&sheet].parsed.rules[0].rule_id as f64;
        for (name, value) in [
            ("flex-grow", "2"),
            ("flex-shrink", "3"),
            ("flex-basis", "10px"),
            ("width", "5px"),
        ] {
            let args = [JsValue::Number(id), JsValue::String(name.into())];
            assert_eq!(
                RuleStyleGetPropertyValue
                    .invoke(sheet, &args, &mut session, &mut dom)
                    .unwrap(),
                JsValue::String(value.into())
            );
            let priority = if name == "width" { "" } else { "important" };
            assert_eq!(
                RuleStyleGetPropertyPriority
                    .invoke(sheet, &args, &mut session, &mut dom)
                    .unwrap(),
                JsValue::String(priority.into())
            );
        }
    }
}
