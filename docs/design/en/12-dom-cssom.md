
# 12. DOM API & CSSOM

DOM and CSSOM expose page content and styles to scripts. Their handlers implement domain operations. ScriptSession defines how language bindings enter those operations and return their effects to the calling agent (Chapter 13).

## 12.1 DOM API Architecture

JS and Wasm bindings marshal receivers and arguments. Both use the same DOM operation to read current ECS state or synchronously apply a change.

### 12.1.1 DomApiHandler Plugin Trait

Each DOM API method is implemented as a plugin conforming to the DomApiHandler trait, following the same dual dispatch pattern as all other elidex plugins:

```rust
#[elidex_plugin(dispatch = "static")]
pub trait DomApiHandler: Send + Sync {
    fn method_name(&self) -> &str;
    fn spec_level(&self) -> DomSpecLevel;
    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError>;
}

pub enum DomSpecLevel {
    Living,       // DOM Living Standard: querySelector, addEventListener, etc.
    Legacy,       // Legacy APIs: getElementsByClassName (live), attachEvent, etc.
    Deprecated,   // Dangerous: document.write, document.all, etc.
}
```

This means every DOM method is individually toggleable. elidex-app can exclude legacy DOM APIs at compile time, while elidex-browser includes them via the compat layer.

### 12.1.2 Core vs. Compat DOM APIs

| API | Core | Compat | Notes |
| --- | --- | --- | --- |
| querySelector / querySelectorAll | ✓ | — | Returns static NodeList (snapshot). Primary query API. |
| getElementById | ✓ | — | Direct ECS lookup by ID component. Fast path. |
| addEventListener / removeEventListener | ✓ | — | ECS EventTarget component. Standard event flow. |
| createElement / createTextNode | ✓ | — | Creates new ECS entity with appropriate components. |
| appendChild / insertBefore / removeChild | ✓ | — | Update the tree synchronously and queue applicable child-list records in operation order. |
| getAttribute / setAttribute | ✓ | — | Read the current attribute or apply its value synchronously. |
| MutationObserver | ✓ | — | Queue records at mutation time. Deliver callbacks at a microtask checkpoint. |
| classList / dataset | ✓ | — | Convenience APIs backed by ECS Attributes component. |
| innerHTML / outerHTML | ✓ | — | Serialization and fragment parsing. Widely used by frameworks. |
| getElementsByClassName (live HTMLCollection) | ✗ | ✓ | Compare the root version on access and refresh stale results. |
| document.write / document.writeln | ✗ | ✓ | Interrupts parser stream. Extremely disruptive to pipeline. Compat shim serializes to innerHTML. |
| document.all | ✗ | ✓ | Famous quirk: typeof document.all === "undefined" yet it exists. Compat only. |
| element.attachEvent / detachEvent | ✗ | ✓ | IE legacy. Shimmed to addEventListener. |

> **Phase 0 Survey Result (Ch. 29 §29.4):** document.all 0% (Deprecated classification validated; candidate for first removal cycle), document.write JA 12.4% / EN 5.3% (confirms compat-only classification is appropriate).

### 12.1.3 ECS Integration Patterns

A selector reads the current tree. An attribute write updates the entity before returning, so a subsequent selector can match the new value. The operation hands its mutation records to the agent, which schedules observer delivery as described in §13.3.

### 12.1.4 Shadow DOM and Web Components

Shadow DOM is the foundation for Web Components and is actively used by modern web frameworks. The ECS can model shadow roots as a separate tree scope:

```rust
pub struct ShadowRoot {
    mode: ShadowRootMode,  // Open or Closed
    host: EntityId,         // Element that owns this shadow root
}

pub struct TreeRelation {
    parent: EntityId,
    first_child: Option<EntityId>,
    next_sibling: Option<EntityId>,
    shadow_root: Option<EntityId>,  // If this entity hosts a shadow tree
    tree_scope: TreeScope,           // Which scope this node belongs to
}
```

Shadow DOM support is important for elidex-app as well, since it provides component encapsulation for application UI. Implementation is scheduled for Phase 3 (Chapter 3).

## 12.2 CSSOM (CSS Object Model)

CSSOM handlers use the same operation and lifetime contract as DOM handlers. A write changes the stylesheet or inline declaration synchronously and updates the version or invalidation state consumed by style resolution.

### 12.2.1 CssomApiHandler Plugin Trait

```rust
#[elidex_plugin(dispatch = "static")]
pub trait CssomApiHandler: Send + Sync {
    fn method_name(&self) -> &str;
    fn spec_level(&self) -> CssomSpecLevel;
    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError>;
}

pub enum CssomSpecLevel {
    Living,       // CSSOM Living Standard (all current APIs)
    // Future: Legacy, Deprecated — architecture ready when needed
}
```

### 12.2.2 CSSOM API Coverage

| API | Core | Notes |
| --- | --- | --- |
| element.style | ✓ | Inline CSSStyleDeclaration. Wrapper interning preserves SameObject. Setters update the declaration synchronously. |
| window.getComputedStyle() | ✓ | Read-only live view of computed style. Reads reflect the current style after required recalculation. |
| document.styleSheets | ✓ | StyleSheetList exposing stable wrappers for stylesheet owners. |
| CSSStyleSheet.insertRule() / deleteRule() | ✓ | Update the rule list immediately and invalidate affected style inputs. |
| CSS.supports() | ✓ | Query against PluginRegistry. Returns true if a CssPropertyHandler exists for the given property/value. |
| CSSStyleSheet() constructor | ✓ | Constructable Stylesheets. Creates new ECS entity. Foundation for Shadow DOM styling. |
| element.computedStyleMap() (CSS Typed OM) | ✓ | CSSNumericValue-based typed access. No string parsing overhead. P2 priority. |
| element.style.cssText | ✓ | Replace the inline declaration block as one CSSOM operation. |
| getComputedStyle().getPropertyValue() | ✓ | Per-property read. Dispatches to CssPropertyHandler plugin via PluginRegistry. |

CSSOM is currently all core with no compat APIs. Unlike DOM, which accumulated decades of legacy APIs (document.all, attachEvent, live collections), CSSOM is relatively young and clean. However, the CssomSpecLevel enum includes the architectural provision for Legacy/Deprecated tiers when they become necessary—for example, if IE-era APIs like `element.currentStyle` or `element.runtimeStyle` are needed for compat.

> **Phase 0 Survey Result (Ch. 29 §29.2, §29.5):** width/height attributes are used on 60%+ of sites; presentational hints support is a P0 requirement. StyleSystem must treat these as CSS initial values during style resolution.

### 12.2.3 ECS Model for Stylesheets

Stylesheets are stored in the ECS as entities, allowing the same session-mediated pattern used for DOM nodes:

```rust
pub struct StyleSheetData {
    owner: StyleSheetOwner,       // <link>, <style>, or constructable
    rules: Vec<CssRuleEntity>,    // Each rule is also an entity
    disabled: bool,
    media: MediaList,
}

pub enum StyleSheetOwner {
    LinkElement(EntityId),        // <link rel="stylesheet">
    StyleElement(EntityId),       // <style>
    Constructed,                  // new CSSStyleSheet()
}
```

After a successful rule insertion, a script can read the new rule from the list in the same call stack. The style system consumes the updated stylesheet when resolving affected styles.
