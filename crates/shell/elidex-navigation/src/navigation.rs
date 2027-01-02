//! `NavigationController` — session history management.
//!
//! Implements a linear history stack with back/forward/go navigation,
//! push, and replace operations. Mirrors the browser's session history
//! for a single browsing context.

use elidex_script_session::{NavigationRequest, NavigationType};

/// Scroll restoration mode — the session-history-entry field (WHATWG HTML §7.4.1.1
/// `#she-scroll-restoration-mode`); the `ScrollRestoration` WebIDL enum is §7.2.5.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollRestorationMode {
    #[default]
    Auto,
    Manual,
}

/// A single entry in the session history (WHATWG HTML §7.4.1).
#[derive(Clone, Debug)]
pub struct HistoryEntry {
    /// The URL for this history entry.
    pub url: url::Url,
    /// The document title (may be empty).
    pub title: String,
    /// Unique key for this entry (Navigation API). Survives replaceState.
    pub navigation_api_key: String,
    /// Unique ID for this entry (Navigation API). Changes on replaceState.
    pub navigation_api_id: String,
    /// Scroll restoration mode.
    pub scroll_restoration: ScrollRestorationMode,
    /// Saved scroll position (x, y) for scroll restoration.
    pub scroll_position: Option<(f64, f64)>,
    /// `StructuredSerializeForStorage(state)` bytes from pushState/replaceState
    /// (WHATWG HTML §7.2.5 step 3), restored on traversal via
    /// `StructuredDeserialize`. `Vec<u8>` (not `String`) is the single serialized
    /// representation shared with the `HistoryAction`/`HistoryStepEvents`
    /// `SerializedState` wire — so the JSON-shortcut interim → full
    /// `StructuredSerializeForStorage` upgrade (`#11-history-state-structured-serialize-fidelity`)
    /// swaps the serializer body, not this field type. `None` means there are no
    /// restorable bytes for this entry.
    pub classic_history_api_state: Option<Vec<u8>>,
    /// Navigation API state (WHATWG HTML §7.4.1, initially undefined).
    pub navigation_api_state: Option<String>,
    /// Opaque identity of the **document** this entry belongs to (a monotonic-id
    /// proxy for the session-history-entry *document* field, WHATWG HTML §7.4.1.1).
    /// Two entries are the **same document** ⇔ equal `document_sequence`: a
    /// cross-document navigation / `location.replace()` / reload allocates a fresh
    /// id; `pushState` / `replaceState` / a fragment navigation **inherit** the
    /// current document's id. A traversal is same-document (restore + fire popstate
    /// in place, no rebuild) iff the target entry's `document_sequence` equals the
    /// current entry's (WHATWG HTML §7.4.6.1 *apply the history step* step 14.11 —
    /// "targetEntry's document is displayedDocument"), NOT a URL comparison.
    pub document_sequence: u64,
}

// `NavigationRequest` + `HistoryAction` — the engine↔shell navigation intent
// types — moved to the engine-agnostic seam `elidex_script_session` (so a
// `crates/script/` engine produces the contract without depending on this
// `crates/shell/` crate). This crate owns the session-history *implementation*
// (`NavigationController` / `HistoryEntry`), not the wire intents.

/// Maximum number of history entries before oldest entries are evicted.
const MAX_HISTORY_ENTRIES: usize = 50;

/// Session history controller for a single browsing context.
///
/// Manages a linear stack of [`HistoryEntry`] values with a current index.
#[derive(Debug)]
pub struct NavigationController {
    entries: Vec<HistoryEntry>,
    /// Current position in the history. `None` means no page loaded.
    index: Option<usize>,
    /// Monotonic counter for generating unique entry keys/IDs.
    next_entry_id: u64,
    /// Monotonic counter for allocating document identities
    /// ([`HistoryEntry::document_sequence`]).
    next_document_sequence: u64,
}

impl NavigationController {
    /// Create a new empty navigation controller.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            index: None,
            next_entry_id: 1,
            next_document_sequence: 1,
        }
    }

    /// Generate a unique opaque string for navigation API key/ID.
    fn next_id(&mut self) -> String {
        let id = self.next_entry_id;
        self.next_entry_id += 1;
        format!("{id:016x}")
    }

    /// Allocate a fresh [`HistoryEntry::document_sequence`] (a new-document event).
    fn next_document_sequence(&mut self) -> u64 {
        let seq = self.next_document_sequence;
        self.next_document_sequence += 1;
        seq
    }

    /// The `document_sequence` of the current entry, or `None` when no page is
    /// loaded — the id a [`push_same_document`](Self::push_same_document) /
    /// [`replace_same_document`](Self::replace_same_document) inherits.
    ///
    /// Also the **document-swap marker** a shell compares across a step that may
    /// rebuild the pipeline: every new-document event re-stamps it from the
    /// monotonic allocator ([`push`](Self::push) / [`replace`](Self::replace) /
    /// [`commit_rebuilt_document`](Self::commit_rebuilt_document), the latter
    /// reached by a reload and by a cross-document traversal's commit), while every
    /// same-document event ([`push_same_document`](Self::push_same_document) /
    /// [`replace_same_document`](Self::replace_same_document) /
    /// [`commit_index`](Self::commit_index) onto a document sibling) leaves it
    /// alone. Monotonic allocation means the comparison has no ABA: a changed value
    /// is a swap, an equal value is not.
    ///
    /// **⚠ The "same-document events leave it alone" half has ONE exception, and a
    /// marker comparison must account for it: the EMPTY entry list.**
    /// [`push_same_document`](Self::push_same_document) inherits the current
    /// sequence via `unwrap_or_else(|| self.next_document_sequence())`, and
    /// [`replace_same_document`](Self::replace_same_document) delegates to it when
    /// [`index`](Self::current_index) is `None` — so on a controller that has no
    /// entries yet, a same-document push ALLOCATES, moving the marker `None ->
    /// Some(n)`. There is nothing to inherit, so this is the only defensible
    /// behavior; it is called out because a caller reading the paragraph above
    /// would otherwise treat `None -> Some(n)` as proof of a document swap. A
    /// comparison that must not fire on it should either seed an entry first (the
    /// shells do — the initial entry is pushed at construction) or treat `None` as
    /// "no marker yet" rather than as a distinguishable value.
    #[must_use]
    pub fn current_document_sequence(&self) -> Option<u64> {
        self.index.map(|i| self.entries[i].document_sequence)
    }

    /// Append a new entry at `url` carrying `document_sequence`, discarding forward
    /// entries and evicting over the cap. The two public variants differ only in
    /// the document identity they stamp (see [`push`](Self::push) /
    /// [`push_same_document`](Self::push_same_document)).
    fn push_entry(&mut self, url: url::Url, document_sequence: u64) {
        // Truncate forward entries.
        let new_index = self.index.map_or(0, |i| i + 1);
        self.entries.truncate(new_index);

        let key = self.next_id();
        let id = self.next_id();
        self.entries.push(HistoryEntry {
            url,
            title: String::new(),
            navigation_api_key: key,
            navigation_api_id: id,
            scroll_restoration: ScrollRestorationMode::default(),
            scroll_position: None,
            classic_history_api_state: None,
            navigation_api_state: None,
            document_sequence,
        });
        self.index = Some(new_index);

        // Evict oldest entries if over the cap.
        if self.entries.len() > MAX_HISTORY_ENTRIES {
            let excess = self.entries.len() - MAX_HISTORY_ENTRIES;
            self.entries.drain(..excess);
            // Adjust index to account for removed entries.
            self.index = self.index.map(|i| i - excess);
        }
    }

    /// Push a new **cross-document** entry (a fresh navigation / initial load),
    /// discarding any forward entries and allocating a NEW `document_sequence` — so
    /// a later traversal to it (or from it) is classified cross-document (rebuild).
    pub fn push(&mut self, url: url::Url) {
        let seq = self.next_document_sequence();
        self.push_entry(url, seq);
    }

    /// Push a new **same-document** entry (`pushState` / a fresh fragment
    /// navigation), inheriting the current entry's `document_sequence` — so a
    /// traversal between it and its document-siblings is same-document (restore +
    /// fire in place, no rebuild). With no current entry, allocates a new document
    /// (there is nothing to be "same-document" with).
    pub fn push_same_document(&mut self, url: url::Url) {
        let seq = self
            .current_document_sequence()
            .unwrap_or_else(|| self.next_document_sequence());
        self.push_entry(url, seq);
    }

    /// Replace the current entry's URL in place with a **NEW document**
    /// (`location.replace()` — a cross-document replace, reached only after the
    /// same-document early-return). Allocates a fresh `document_sequence`. With no
    /// entries, behaves like [`push`](Self::push).
    /// The `navigation_api_key` is preserved (spec: key survives replace);
    /// `navigation_api_id` gets a new value.
    pub fn replace(&mut self, url: url::Url) {
        if let Some(idx) = self.index {
            let new_id = self.next_id();
            let seq = self.next_document_sequence();
            self.entries[idx].url = url;
            self.entries[idx].navigation_api_id = new_id;
            self.entries[idx].document_sequence = seq;
            // A NEW document replaces the entry in place, so it carries NONE of the
            // replaced entry's classic `history.state` or persisted scroll — else a
            // later reload/traversal of the replacement would seed/restore stale
            // state from the prior (e.g. `pushState`'d) document.
            self.entries[idx].classic_history_api_state = None;
            self.entries[idx].scroll_position = None;
        } else {
            self.push(url);
        }
    }

    /// Replace the current entry's URL in place within the **CURRENT document**
    /// (`replaceState` / an equal-URL fragment replace) — keeps the
    /// `document_sequence`. With no entries, behaves like
    /// [`push_same_document`](Self::push_same_document).
    pub fn replace_same_document(&mut self, url: url::Url) {
        if let Some(idx) = self.index {
            let new_id = self.next_id();
            self.entries[idx].url = url;
            self.entries[idx].navigation_api_id = new_id;
            // document_sequence intentionally unchanged (same document).
        } else {
            self.push_same_document(url);
        }
    }

    /// Commit a rebuilt document onto the entry at `index`: move the cursor there
    /// and write the document's identity (a fresh `document_sequence`) AND its URL
    /// together, so no caller can restamp one without the other.
    ///
    /// A reload (`index` = [`current_index`](Self::current_index)) or a
    /// cross-document traversal replaces the navigable's *document*
    /// (`isSameDocument=false`) without creating an entry, so a neighbor entry that
    /// shared the pre-rebuild id must NOT mis-classify same-document against the
    /// rebuilt entry on a later traversal (WHATWG HTML §7.4.6.1 — the rebuild
    /// populates a new Document). `url` is `LoadedDocument::url`, which the entry
    /// takes, and `redirected` is `LoadedDocument::redirected`: when set the entry's
    /// classic history API state is cleared, the same rule
    /// [`rebuild_history_state`](Self::rebuild_history_state) applies to the
    /// rebuilt document's seed. Scroll is left as it is (the caller reads it back
    /// for restore-on-arrive). No-op when there is no entry at `index`.
    pub fn commit_rebuilt_document(&mut self, index: usize, url: url::Url, redirected: bool) {
        if index >= self.entries.len() {
            return;
        }
        let seq = self.next_document_sequence();
        self.index = Some(index);
        let entry = &mut self.entries[index];
        entry.document_sequence = seq;
        entry.url = url;
        if redirected {
            entry.classic_history_api_state = None;
        }
    }

    /// The classic history API state a document rebuilt for the entry at `index`
    /// starts with: `None` when the load `redirected` (HTML §7.4.5 *create
    /// navigation params by fetching* step 21.17, see `LoadedDocument::redirected`),
    /// else the entry's state. [`commit_rebuilt_document`](Self::commit_rebuilt_document)
    /// applies the same rule to the entry itself.
    #[must_use]
    pub fn rebuild_history_state(&self, index: usize, redirected: bool) -> Option<Vec<u8>> {
        if redirected {
            return None;
        }
        self.entries
            .get(index)
            .and_then(|e| e.classic_history_api_state.clone())
    }

    /// Peek the back-traversal target WITHOUT moving the cursor: the
    /// `(index, URL)` a [`go_back`](Self::go_back) WOULD land on, or `None` at
    /// the start of history. Paired with [`commit_index`](Self::commit_index) for
    /// an **atomic traversal** — the shell peeks the target, loads it, and
    /// commits the cursor ONLY together with the document, so a traversal that ends
    /// without one never leaves the cursor speculatively moved (this retires the eager-move +
    /// rollback pattern a capture/restore cursor would need).
    pub fn peek_back(&self) -> Option<(usize, &url::Url)> {
        let target = self.index.filter(|&i| i > 0)? - 1;
        Some((target, &self.entries[target].url))
    }

    /// Peek the forward-traversal target WITHOUT moving the cursor (see
    /// [`peek_back`](Self::peek_back)); `None` at the end of history.
    pub fn peek_forward(&self) -> Option<(usize, &url::Url)> {
        let target = self.index? + 1;
        (target < self.entries.len()).then(|| (target, &self.entries[target].url))
    }

    /// Peek the `go(delta)` target WITHOUT moving the cursor (see
    /// [`peek_back`](Self::peek_back)); `None` if the delta resolves out of
    /// range. `delta == 0` resolves to the current entry (a reload).
    pub fn peek_go(&self, delta: i32) -> Option<(usize, &url::Url)> {
        let current = self.index?;
        let abs = delta.unsigned_abs() as usize;
        let target = if delta >= 0 {
            current.checked_add(abs)?
        } else {
            current.checked_sub(abs)?
        };
        (target < self.entries.len()).then(|| (target, &self.entries[target].url))
    }

    /// Peek the target of a [`TraversalDelta`](crate::TraversalDelta) WITHOUT
    /// moving the cursor — the single dispatch over
    /// [`peek_back`](Self::peek_back) / [`peek_forward`](Self::peek_forward) /
    /// [`peek_go`](Self::peek_go) shared by the shell's enqueue-time peek-classify
    /// and its Phase-2 apply body (so the `delta → peek_*` match lives in one
    /// place). `None` for a no-op (out of range, §7.4.3 sub-step 4.4).
    pub fn peek_delta(&self, delta: crate::TraversalDelta) -> Option<(usize, &url::Url)> {
        match delta {
            crate::TraversalDelta::Back => self.peek_back(),
            crate::TraversalDelta::Forward => self.peek_forward(),
            crate::TraversalDelta::Go(d) => self.peek_go(d),
        }
    }

    /// Commit the cursor to a peeked target index (from
    /// [`peek_back`](Self::peek_back) / [`peek_forward`](Self::peek_forward) /
    /// [`peek_go`](Self::peek_go)) after its load succeeded — the second half of
    /// an atomic traversal. A peek only returns in-range targets, so `index` is
    /// always a valid entry position; the `debug_assert` pins that peek-then-commit
    /// invariant (a violation would mean `entries` was mutated between peek and
    /// commit — the reentrant-drain case deferred to `#11-session-history-task-queue-model`).
    ///
    /// Moves the cursor only: for a same-document traversal, or the eager
    /// [`go_back`](Self::go_back) family. A traversal that rebuilds the document
    /// commits with [`commit_rebuilt_document`](Self::commit_rebuilt_document).
    pub fn commit_index(&mut self, index: usize) {
        debug_assert!(
            index < self.entries.len(),
            "commit_index: peeked target {index} out of range (entries.len() = {}) — \
             entries mutated between peek and commit",
            self.entries.len()
        );
        self.index = Some(index);
    }

    /// Navigate back one step. Returns the new current URL, or `None`
    /// if already at the beginning. Eager convenience over
    /// [`peek_back`](Self::peek_back) + [`commit_index`](Self::commit_index) for
    /// the chrome-button path (which always commits); the atomic JS-history drain
    /// uses peek-then-commit directly.
    pub fn go_back(&mut self) -> Option<&url::Url> {
        let target = self.peek_back().map(|(i, _)| i)?;
        self.commit_index(target);
        self.current_url()
    }

    /// Navigate forward one step. Returns the new current URL, or `None`
    /// if already at the end. Eager convenience over
    /// [`peek_forward`](Self::peek_forward) + [`commit_index`](Self::commit_index).
    pub fn go_forward(&mut self) -> Option<&url::Url> {
        let target = self.peek_forward().map(|(i, _)| i)?;
        self.commit_index(target);
        self.current_url()
    }

    /// Navigate by a relative offset. Positive = forward, negative = back.
    /// Returns the new current URL, or `None` if the offset is out of range.
    /// Eager convenience over [`peek_go`](Self::peek_go) +
    /// [`commit_index`](Self::commit_index).
    ///
    /// Note: `go(0)` returns the current URL. The shell re-fetches the same
    /// URL, effectively reloading the page (matching browser `history.go(0)`
    /// semantics).
    pub fn go(&mut self, delta: i32) -> Option<&url::Url> {
        let target = self.peek_go(delta).map(|(i, _)| i)?;
        self.commit_index(target);
        self.current_url()
    }

    /// Returns the URL of the current entry, or `None` if no page is loaded.
    pub fn current_url(&self) -> Option<&url::Url> {
        self.index.map(|i| &self.entries[i].url)
    }

    /// The current entry's persisted scroll offset `(x, y)` — the value a **reload**
    /// restores into the rebuilt document (scrollRestoration `auto`; the sibling of
    /// a traversal's `entry(target).scroll_position`). `None` when no page is loaded
    /// or nothing was captured.
    #[must_use]
    pub fn current_scroll_position(&self) -> Option<(f64, f64)> {
        self.index.and_then(|i| self.entries[i].scroll_position)
    }

    /// Classify a traversal to the peeked `target_index` by **document identity**
    /// (WHATWG HTML §7.4.6.1 *apply the history step* — same-document ⇔ the target
    /// entry's document is the current document, step 14.11), returning either the
    /// same-document restore payload (serialized `history.state` from step 7.3 +
    /// persisted scroll) or [`TraversalKind::Rebuild`]. Reads the **peeked target**
    /// entry (`entries[target_index]`), never the current entry — the cursor has
    /// not committed yet under peek-then-commit (both shells share this one
    /// engine-independent decision, so the classification is not re-derived per
    /// driver, and — critically — it is NOT a URL comparison: `pushState` routing
    /// gives same-document entries different URLs, and a fresh nav to an existing
    /// URL gives a different document the same URL).
    ///
    /// - `target_index == self.index` (a `go(0)`) → [`TraversalKind::Rebuild`]:
    ///   WHATWG HTML History.go step 4 — "If delta is 0, then reload … and return"
    ///   — a reload, NOT a same-document no-op.
    /// - target entry's `document_sequence` == current entry's (a different entry
    ///   in the same document) → [`TraversalKind::SameDocument`] with its restore
    ///   payload.
    /// - otherwise (a different document, or an out-of-range target — peek only
    ///   returns in-range, so unreachable in practice) → [`TraversalKind::Rebuild`].
    #[must_use]
    pub fn resolve_traversal(&self, target_index: usize) -> TraversalKind {
        // go(0) = reload (History.go step 4), never a same-document no-op.
        if self.index == Some(target_index) {
            return TraversalKind::Rebuild;
        }
        let same_document = self
            .current_document_sequence()
            .zip(self.entries.get(target_index))
            .is_some_and(|(current_seq, target)| target.document_sequence == current_seq);
        match self.entries.get(target_index) {
            Some(entry) if same_document => TraversalKind::SameDocument {
                state: entry.classic_history_api_state.clone(),
                scroll: entry.scroll_position,
            },
            _ => TraversalKind::Rebuild,
        }
    }

    /// Returns `true` if there is a previous entry to navigate to.
    pub fn can_go_back(&self) -> bool {
        self.index.is_some_and(|i| i > 0)
    }

    /// Returns `true` if there is a next entry to navigate to.
    pub fn can_go_forward(&self) -> bool {
        self.index.is_some_and(|i| i + 1 < self.entries.len())
    }

    /// Returns the number of entries in the history.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the history is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The current entry's 0-based session-history index (0 when no page is
    /// loaded — a length-0 history, so the index is a harmless base for the
    /// `pushState` `index + 1` update). Pairs with [`len`](Self::len) for
    /// `ScriptEngine::set_session_history`.
    #[must_use]
    pub fn current_index(&self) -> usize {
        self.index.unwrap_or(0)
    }

    /// Update the title of the current entry.
    pub fn set_current_title(&mut self, title: String) {
        if let Some(idx) = self.index {
            // Invariant: `index` always points to a valid entry.
            self.entries[idx].title = title;
        }
    }

    /// Returns the title of the current entry, or `None` if no page is loaded.
    pub fn current_title(&self) -> Option<&str> {
        self.index
            .and_then(|i| self.entries.get(i))
            .map(|e| e.title.as_str())
    }

    /// Store the `StructuredSerializeForStorage(state)` bytes on the **current**
    /// entry (WHATWG HTML §7.4.4 "URL and history update steps" step 3 —
    /// `newEntry`'s serialized state). Called by the shell's pushState/replaceState
    /// drain immediately after [`push`](Self::push)/[`replace`](Self::replace), so
    /// the just-committed entry carries its state for a later cross-document
    /// traversal to restore. A plain navigation never calls this, so its entry
    /// keeps `classic_history_api_state = None`.
    pub fn set_current_state(&mut self, serialized_state: Option<Vec<u8>>) {
        if let Some(idx) = self.index {
            // Invariant: `index` always points to a valid entry.
            self.entries[idx].classic_history_api_state = serialized_state;
        }
    }

    /// Capture the current viewport scroll offset onto the **current** entry
    /// **before** a traversal moves the cursor. HTML §7.4.6.2 restores persisted
    /// state at step 7.4.4 for an existing document or 7.5.2 for a new one. `Auto` mode only
    /// (the `Manual`-mode suppression is `#11-history-scroll-restoration-manual-mode`).
    pub fn set_current_scroll(&mut self, pos: (f64, f64)) {
        if let Some(idx) = self.index {
            self.entries[idx].scroll_position = Some(pos);
        }
    }

    /// Borrow the entry at `index` (e.g. a peeked traversal target) to read its
    /// `classic_history_api_state` + `scroll_position` at commit time — the
    /// read-source for delivering restored state (`popstate`) + scroll on a
    /// traversal (paired with [`peek_back`](Self::peek_back) etc., which return
    /// the target index). Reads the **target** entry, never `current()` (the
    /// cursor has not committed yet at read time under peek-then-commit).
    pub fn entry(&self, index: usize) -> Option<&HistoryEntry> {
        self.entries.get(index)
    }
}

impl Default for NavigationController {
    fn default() -> Self {
        Self::new()
    }
}

/// The outcome of classifying a traversal to a peeked target index by document
/// identity (WHATWG HTML §7.4.6.1), produced by
/// [`NavigationController::resolve_traversal`].
#[derive(Clone, Debug, PartialEq)]
pub enum TraversalKind {
    /// A **same-document** traversal (the target entry is in the current
    /// document): restore its serialized `history.state` (step 7.3, `state`) and
    /// persisted scroll (step 7.4.4, `scroll`) and fire popstate in place — no
    /// rebuild. State bytes and saved scroll position are independently optional.
    SameDocument {
        /// `StructuredSerializeForStorage` bytes to restore, or `None` for null.
        state: Option<Vec<u8>>,
        /// Persisted scroll offset `(x, y)` to restore, or `None`.
        scroll: Option<(f64, f64)>,
    },
    /// A **cross-document** traversal (a different document), OR a `go(0)` reload
    /// (History.go step 4): rebuild the document. Fires no popstate in place; the
    /// rebuilt document seeds `history.state` at the pre-eval chokepoint (§6.5).
    Rebuild,
}

/// The same-document determination for a navigation (WHATWG HTML §7.4.2.2
/// "Beginning navigation", the *navigate* algorithm step 16).
///
/// Distinguishes a **fragment** navigation — which updates the active
/// document's URL, session-history entry, and scroll position *in place* (no
/// fetch, no reparse, the existing document and its focus state persist) — from
/// a navigation that rebuilds the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavClass {
    /// The two URLs are equal excluding fragments AND the target's fragment is
    /// non-null: a fragment navigation (navigate step 16 → *navigate to a
    /// fragment*). Handled in place, without rebuilding the document.
    SameDocument,
    /// Every other navigation — a genuine cross-document load, a same-URL
    /// reload, or a fragment **removal** (`…#x` → `…`, target fragment null).
    /// Handled by rebuilding the document.
    CrossDocument,
}

/// Classify a navigation as same-document (fragment) or cross-document (WHATWG
/// HTML §7.4.2.2 *navigate* step 16).
///
/// `current` is the active document's URL; `target` is the requested URL.
/// Returns [`NavClass::SameDocument`] **iff** the two URLs are equal excluding
/// their fragments AND `target`'s fragment is non-null (step 16 conjuncts 3-4);
/// otherwise [`NavClass::CrossDocument`] — which covers a true cross-document
/// load, a same-URL reload, AND a fragment removal.
///
/// The predicate is deliberately **URL-pure** so it can live in this
/// engine-independent crate: step 16's other two conjuncts (`documentResource
/// is null`, `response is null`) are not URL facts and are gated by the shell
/// caller.
///
/// The fragment-**removal** case (`http://x/a#x` → `http://x/a`) is
/// `CrossDocument`: the target's fragment is null, so step 16's fourth conjunct
/// fails and the navigation is a full reload. A naive
/// "fragments differ" predicate would wrongly treat removal as same-document
/// (pinned in the truth-table test).
pub fn classify_navigation(current: &url::Url, target: &url::Url) -> NavClass {
    // navigate step 16 conjunct 3 ("url equals … with exclude fragments set to
    // true") and conjunct 4 ("url's fragment is non-null").
    if url_equals_excluding_fragments(current, target) && target.fragment().is_some() {
        NavClass::SameDocument
    } else {
        NavClass::CrossDocument
    }
}

/// The history handling of a navigation that is asked for now (HTML §7.4.2.2 *navigate*
/// step 14): one to the URL of the document, fragment included, replaces its entry.
///
/// `requested` is `Push` for the handling "auto". An explicit replace and a reload stay as
/// they are.
///
/// `document_url` is the URL of the active document at the moment of the request. A change
/// of it before the navigation runs does not count.
///
/// Step 14.1 also wants browser UI or an initiator of the origin of the document. So it is
/// for the address bar and for what a document asks for itself, not for a request from
/// another document.
#[must_use]
pub fn history_handling(
    requested: NavigationType,
    target: &url::Url,
    document_url: Option<&url::Url>,
) -> NavigationType {
    match requested {
        NavigationType::Push if document_url == Some(target) => NavigationType::Replace,
        requested => requested,
    }
}

/// [`history_handling`] of a request that a script made with `location` or
/// `window.open`, or of a form, when it runs. `target` is its URL, and `now` the URL that
/// the document has at the drain.
///
/// The request keeps the URL of its moment, which step 14 compares with. A fragment
/// navigation (step 16) is still applied at the drain, after the history updates that came
/// later, so it is compared with `now`: a replacement would take the entry of such an
/// update away (`#11-script-fragment-navigation-synchronous-url`).
#[must_use]
pub fn script_history_handling(
    request: &NavigationRequest,
    target: &url::Url,
    now: Option<url::Url>,
) -> NavigationType {
    let document_url = match classify_navigation(&request.document_url, target) {
        NavClass::SameDocument => now,
        NavClass::CrossDocument => Some(request.document_url.clone()),
    };
    history_handling(request.nav_type, target, document_url.as_ref())
}

/// Compare two URLs ignoring their fragments — navigate step 16's "url equals
/// navigable's active session history entry's URL with exclude fragments set to
/// true".
///
/// Clears each URL's fragment on a clone and compares by the `url` crate's
/// serialization. This is a robustness upgrade over a crude `split('#').next()`
/// string compare: it uses normalized serializations, so default-port,
/// percent-encoding, and other normalization differences are handled correctly.
fn url_equals_excluding_fragments(a: &url::Url, b: &url::Url) -> bool {
    let mut a = a.clone();
    let mut b = b.clone();
    a.set_fragment(None);
    b.set_fragment(None);
    a == b
}
#[cfg(test)]
#[path = "navigation_tests.rs"]
mod tests;
