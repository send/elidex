# Architecture: Core (elidex-plugin, elidex-ecs, elidex-serialized-value, elidex-stack)

## elidex-plugin

- **Traits**: `CssPropertyHandler`, `HtmlElementHandler`, `LayoutModel`, `NetworkMiddleware` (all `Send + Sync`).
- **PluginRegistry**: Generic (`Debug` impl), static-first lookup, `#[must_use]` on `resolve()`, same-name re-registration overwrites. `is_shadowed()` helper for dedup.
- **SpecLevel enums**: All `#[non_exhaustive]`, `Default` with `#[default]` on first variant.
- **Error types**: `define_error_type!` macro for DRY error boilerplate (`ParseError`, `HtmlParseError`, `NetworkError`).
- **JsValue**: `#[non_exhaustive]` enum (Undefined/Null/Bool/Number/String/ObjectRef) — cross-engine JS value type.
- **Network types**: `HttpRequest` (method/url/headers), `HttpResponse` (status/headers), `NetworkError` (kind/message), `NetworkErrorKind` enum.
- **PlatformInterface** (`platform_interface.rs`): the identity of a Web IDL interface whose instances are platform objects, with its identifier and its parent interface.
- **Forgiving base64** (`forgiving_base64.rs`): the one encoder and decoder (Infra) for `btoa` / `atob`, `data:` URLs and `FileReader`.
- **ProcessModel**: `SiteIsolation`/`PerTab`/`Shared{max_renderers}`/`SingleProcess` — `#[non_exhaustive]`, Phase 3.5 implements `SingleProcess` only.
- **Sandbox types** (`sandbox.rs`): `FilesystemAccess` (None/ReadOnly/ReadWrite), `NetworkAccess` (None/SameOrigin/Full), `SandboxPolicy` (filesystem/network/ipc/gpu) with `strict()`/`permissive()`/`web_content()` constructors, `PlatformSandbox` (LinuxSeccomp/MacOSAppSandbox/WindowsRestricted/Unsandboxed). Type-only — enforcement deferred to OS process isolation phase.
- **Built-in handlers** (`handlers/`): Demo trait implementations for HTML and layout plugins. `create_html_element_registry()` (div/a/img/script/button), `create_layout_registry()` (block/flex/grid/table). Layout models use stub layout (actual dispatch remains in elidex-layout). CSS property handlers moved to dedicated plugin crates (elidex-css-{box,text,flex,grid,table,float}).
- **css_resolve module**: Shared resolution utilities re-exported for plugin crates — `resolve_length`, `resolve_dimension`, `resolve_to_px`, `resolve_calc_expr`, `resolve_non_negative_f32`, `resolve_i32`, `keyword_from`, `parse_length_unit`.

## elidex-ecs

- **Tree invariants**: No cycles (ancestor walk with depth counter, capped at 10,000), consistent sibling links, parent↔child consistency, destroyed entity safety. `#[must_use]` on all mutation methods.
- **Internal helpers**: `update_rel()`, `read_rel()`, `clear_rel()` for TreeRelation access. `is_child_of()` for parent validation. `all_exist()` for entity checks.
- **API**: `append_child`, `insert_before`, `replace_child` (validates before detach), `detach`, `destroy_entity`. Helpers: `get_parent`, `get_first_child`, `get_last_child`, `get_next_sibling`, `get_prev_sibling`, `contains`.
- **Attributes** stores ordered `DomString` names and values. Parser insertion and script mutations compare exact UTF-16 units. Replacing a value keeps its position. The parser still drops namespaces on insertion, so adjusted XLink and plain href share a local key until `#11-attribute-namespace-model`.
- **Shadow DOM**: `ShadowRoot` (mode + host), `ShadowHost` (shadow_root), `ShadowRootMode` (Open/Closed), `SlotAssignment` (assigned_nodes), `SlottedMarker`, `TemplateContents` (fragment forward-link, HTML §4.12.3) components. `attach_shadow(host, mode)` with WHATWG element whitelist (18 tags). `get_shadow_root(host)`. `composed_children(entity)` — shadow hosts return shadow tree children, slots return assigned nodes (or fallback), others return normal children.

## elidex-serialized-value

- **The record** (`SerializedValue`): what a structured clone (HTML §2.7) holds between serialization and deserialization. A root `Value` and a flat table of `Node`s that name each other by `NodeId`, so no operation recurses with the depth of the graph. No dependency and no knowledge of the VM. The VM's serializer (`vm/host/serialized_value`) makes it in the handle form and uses it up in `structuredClone`, and takes it to the string-table form for a stored value (IndexedDB).
- **Two forms**: the string-table form (the default parameter) is self-contained and `Send`; the handle form names strings by a `StringHandle` of the VM's pool and is neither `Send` nor `Sync`. `into_table` / `into_handles` convert, consuming the record.
- **Makers**: `Builder` makes the handle form. One validation (`Invalid` has a variant per rule) checks either form; `into_table` always runs it.

## elidex-stack

The interpreter and rendering code share a per-thread lower stack bound.
The first check queries the OS and caches the result. This assumes the
thread stays on its original stack, so `deny.toml` bans stack switching.
Callers decide how to handle a failed check. The interpreter raises a
`RangeError` and layout stops descending into the affected subtree.
When a script reads a value that requires a screen update, the shell
checks for room to enter layout before starting the pass. Failure raises
the same interpreter error. Reads that reuse the current screen skip
this extra check. If the OS supplies no bound, the interpreter and
rendering each estimate one from their own first check.
