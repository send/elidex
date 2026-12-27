//! `Selection` tree preconditions (tree-model `tsel` plan §7, cells
//! J1-J16): the setters abort (no exception, no `selectionchange`) unless
//! the associated document is a shadow-including inclusive ancestor of the
//! node; `selectAllChildren()` / `addRange()` need the root to be the
//! document; `deleteFromDocument()`, `getRangeAt()`, `containsNode()` and
//! the six attributes read "in the document tree" as the associated
//! document's tree. Every expected value is the Selection API / DOM text's.
//!
//! After the attributes' clause a selection outside the document tree
//! reads `rangeCount` 0 like an empty one, so a cell that must tell
//! "aborted" from "set outside the document tree" reads what has no clause:
//! `isCollapsed`, `toString()`, and `collapseToStart()`, which throws
//! "InvalidStateError" exactly when the selection is empty. Those cells call
//! it last because the call replaces the associated range.

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use super::super::test_helpers::{bind_vm, eval_num, eval_str, with_bound_vm};
use super::super::value::JsValue;
use super::super::Vm;

/// The tree: `L` (the document element) > (`pre` text "pre", `H`, `post`
/// text "postTAIL"); `sr` is a closed shadow root of `H` > `se` > `st` text
/// "SHADOW"; `det` (detached) > `dt` text "detached"; a `DOMParser`
/// document's `fe` > `ft` text "foreign". A `selectionchange` listener
/// counts events in `n`.
const SETUP: &str = "globalThis.L = document.createElement('div');\
     document.appendChild(L);\
     globalThis.pre = document.createTextNode('pre');\
     globalThis.H = document.createElement('div');\
     globalThis.post = document.createTextNode('postTAIL');\
     L.appendChild(pre); L.appendChild(H); L.appendChild(post);\
     globalThis.sr = H.attachShadow({mode: 'closed'});\
     globalThis.se = document.createElement('span');\
     globalThis.st = document.createTextNode('SHADOW');\
     sr.appendChild(se); se.appendChild(st);\
     globalThis.det = document.createElement('p');\
     globalThis.dt = document.createTextNode('detached');\
     det.appendChild(dt);\
     globalThis.fd = new DOMParser().parseFromString('<p>foreign</p>', 'text/html');\
     globalThis.fe = fd.getElementsByTagName('p')[0];\
     globalThis.ft = fe.firstChild;\
     globalThis.s = window.getSelection();\
     globalThis.n = 0;\
     document.addEventListener('selectionchange', function() { globalThis.n += 1; });\
     globalThis.thr = function(f) { try { f(); return 'none'; } catch (e) { return e.name; } };";

fn with_tree(body: impl FnOnce(&mut Vm)) {
    with_bound_vm(
        |vm, session, dom, doc| {
            // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its guard unbinds.
            unsafe { bind_vm(vm, session, dom, doc) };
            vm.eval(SETUP).unwrap();
        },
        body,
    );
}

/// `String(expr)`.
fn val(vm: &mut Vm, expr: &str) -> String {
    eval_str(vm, &format!("String({expr})"))
}

/// The `DOMException` name `stmt` throws, or `"none"`.
fn thrown(vm: &mut Vm, stmt: &str) -> String {
    eval_str(vm, &format!("thr(function() {{ {stmt} }})"))
}

fn run(vm: &mut Vm, script: &str) {
    vm.eval(script).unwrap();
}

fn count(vm: &mut Vm) -> f64 {
    eval_num(vm, "n")
}

/// Live-range registry size (`HostData::live_range_registry`).
fn registry_len(vm: &Vm) -> usize {
    vm.inner
        .host_data
        .as_ref()
        .unwrap()
        .live_range_registry
        .len()
}

/// The selection reads as an empty one does through the attributes.
fn assert_attributes_outside(vm: &mut Vm, what: &str) {
    assert_eq!(val(vm, "s.anchorNode"), "null", "{what}: anchorNode");
    assert_eq!(val(vm, "s.anchorOffset"), "0", "{what}: anchorOffset");
    assert_eq!(val(vm, "s.focusNode"), "null", "{what}: focusNode");
    assert_eq!(val(vm, "s.focusOffset"), "0", "{what}: focusOffset");
    assert_eq!(val(vm, "s.rangeCount"), "0", "{what}: rangeCount");
    assert_eq!(val(vm, "s.type"), "None", "{what}: type");
    assert_eq!(
        thrown(vm, "s.getRangeAt(0);"),
        "IndexSizeError",
        "{what}: getRangeAt"
    );
}

// ---------------------------------------------------------------------------
// The root check (facet 1)
// ---------------------------------------------------------------------------

#[test]
fn cross_root_set_base_and_extent_is_collapsed_and_empty() {
    for script in [
        "s.setBaseAndExtent(pre, 1, st, 3);",
        "s.setBaseAndExtent(st, 3, pre, 1);",
    ] {
        with_tree(|vm| {
            run(vm, script);
            assert_eq!(val(vm, "s.isCollapsed"), "true", "{script}");
            assert_eq!(val(vm, "s.toString()"), "", "{script}");
            // What the spec fixes wherever the collapse lands (Q-1).
            assert_eq!(
                val(vm, "(s.rangeCount === 0) === (s.anchorNode === null)"),
                "true"
            );
            assert_eq!(
                val(vm, "(s.anchorNode === null) === (s.focusNode === null)"),
                "true"
            );
            assert_eq!(
                val(vm, "s.type === (s.rangeCount === 0 ? 'None' : 'Caret')"),
                "true"
            );
            assert_eq!(
                val(
                    vm,
                    "(s.rangeCount === 0) === (thr(function() { s.getRangeAt(0); }) === 'IndexSizeError')"
                ),
                "true"
            );
            // Set (not empty): collapseToStart() does not throw.
            assert_eq!(thrown(vm, "s.collapseToStart();"), "none", "{script}");
        });
    }
}

/// A live range whose start was in a child moved out of a shadow root starts at
/// that root (DOM §5.6 live range pre-remove steps), so `addRange()` step 1
/// aborts: its root is not the document.
#[test]
fn add_range_left_behind_in_a_shadow_tree_aborts() {
    with_tree(|vm| {
        run(
            vm,
            "var host = document.createElement('div'); L.appendChild(host);\
             var sr2 = host.attachShadow({mode: 'open'});\
             var a = document.createElement('p'); a.appendChild(document.createTextNode('AAA'));\
             var b = document.createElement('p'); b.appendChild(document.createTextNode('BBB'));\
             sr2.appendChild(a); sr2.appendChild(b);\
             var r = document.createRange();\
             r.setStart(a.firstChild, 1); r.setEnd(b.firstChild, 2);\
             document.documentElement.appendChild(a);\
             globalThis.boundaries = [r.startContainer === sr2, r.startOffset,\
                 r.endContainer === b.firstChild, r.endOffset].join();\
             s.addRange(r);",
        );
        assert_eq!(val(vm, "globalThis.boundaries"), "true,0,true,2");
        assert_eq!(val(vm, "s.rangeCount"), "0");
        assert_eq!(val(vm, "s.anchorNode"), "null");
        assert_eq!(thrown(vm, "s.collapseToStart();"), "InvalidStateError");
    });
}

#[test]
fn cross_root_extend_collapses_at_focus() {
    for script in [
        "s.collapse(pre, 1); s.extend(st, 3);",
        "s.collapse(post, 2); s.extend(st, 3);",
    ] {
        with_tree(|vm| {
            run(vm, script);
            assert_eq!(val(vm, "s.isCollapsed"), "true", "{script}");
            assert_eq!(val(vm, "s.toString()"), "", "{script}");
            assert_eq!(val(vm, "s.direction"), "forward", "{script}");
            // The caret is at (st, 3), inside the shadow tree.
            assert_attributes_outside(vm, script);
        });
    }
}

#[test]
fn cross_root_delete_from_document_removes_nothing() {
    for script in [
        "s.setBaseAndExtent(pre, 1, st, 3);",
        "s.collapse(pre, 1); s.extend(st, 3);",
    ] {
        with_tree(|vm| {
            run(vm, script);
            run(vm, "s.deleteFromDocument();");
            assert_eq!(val(vm, "pre.data"), "pre", "{script}");
            assert_eq!(val(vm, "st.data"), "SHADOW", "{script}");
            assert_eq!(val(vm, "se.isConnected"), "true", "{script}");
        });
    }
}

// ---------------------------------------------------------------------------
// "Root is the document" (facet 2) and the shadow-including check (facet 3)
// ---------------------------------------------------------------------------

#[test]
fn select_all_children_outside_document_tree_is_noop() {
    for node in ["se", "sr", "det"] {
        with_tree(|vm| {
            assert_eq!(thrown(vm, &format!("s.selectAllChildren({node});")), "none");
            assert_eq!(val(vm, "s.toString()"), "", "{node}");
            assert_eq!(
                thrown(vm, "s.collapseToStart();"),
                "InvalidStateError",
                "{node}: still empty"
            );
        });
    }
}

#[test]
fn add_range_outside_document_tree_is_noop() {
    for node in ["st", "dt"] {
        with_tree(|vm| {
            run(
                vm,
                &format!("globalThis.r = document.createRange(); r.setStart({node}, 0); r.setEnd({node}, 2);"),
            );
            assert_eq!(thrown(vm, "s.addRange(r);"), "none");
            assert_eq!(val(vm, "s.isCollapsed"), "true", "{node}");
            assert_eq!(val(vm, "s.toString()"), "", "{node}");
            assert_eq!(thrown(vm, "s.collapseToStart();"), "InvalidStateError");
        });
    }
}

#[test]
fn setters_outside_document_abort_without_throw() {
    with_tree(|vm| {
        for call in [
            "s.collapse(dt, 1);",
            "s.setBaseAndExtent(dt, 0, dt, 3);",
            "s.extend(dt, 1);",
            "s.collapse(ft, 1);",
            "s.setBaseAndExtent(ft, 1, pre, 0);",
            "s.selectAllChildren(fe);",
            "s.extend(ft, 1);",
        ] {
            assert_eq!(thrown(vm, call), "none", "{call}");
        }
        assert_eq!(val(vm, "s.toString()"), "");
        assert_eq!(thrown(vm, "s.collapseToStart();"), "InvalidStateError");
    });
    with_tree(|vm| {
        run(vm, "s.collapse(pre, 1);");
        assert_eq!(thrown(vm, "s.extend(dt, 1);"), "none");
        assert_eq!(val(vm, "s.anchorNode === pre"), "true");
        assert_eq!(val(vm, "s.anchorOffset"), "1");
        assert_eq!(val(vm, "s.focusNode === pre"), "true");
        assert_eq!(val(vm, "s.type"), "Caret");
    });
}

#[test]
fn aborted_setter_schedules_no_selectionchange() {
    for (setup, call) in [
        ("", "s.collapse(dt, 1);"),
        ("", "s.setBaseAndExtent(dt, 0, dt, 3);"),
        ("s.collapse(pre, 1);", "s.extend(dt, 1);"),
        ("", "s.selectAllChildren(se);"),
        (
            "globalThis.r = document.createRange(); r.setStart(st, 0); r.setEnd(st, 2);",
            "s.addRange(r);",
        ),
    ] {
        with_tree(|vm| {
            run(vm, setup);
            let before = count(vm);
            run(vm, call);
            assert_eq!(count(vm), before, "{call}: an abort schedules no event");
        });
    }
    with_tree(|vm| {
        run(vm, "s.collapse(pre, 1);");
        assert_eq!(count(vm), 1.0, "control: a set schedules one");
    });
}

#[test]
fn setter_step_order_exceptions() {
    with_tree(|vm| {
        // Offset before the document check (collapse step 3 before step 4).
        assert_eq!(thrown(vm, "s.collapse(ft, 99);"), "IndexSizeError");
        assert_eq!(thrown(vm, "s.collapse(dt, 99);"), "IndexSizeError");
        assert_eq!(
            thrown(vm, "s.setBaseAndExtent(dt, 99, pre, 0);"),
            "IndexSizeError"
        );
        // The document check before the emptiness check, then emptiness.
        assert_eq!(thrown(vm, "s.extend(pre, 1);"), "InvalidStateError");
    });
}

#[test]
fn shadow_tree_selection_is_accepted() {
    with_tree(|vm| {
        run(vm, "s.collapse(st, 1);");
        assert_eq!(count(vm), 1.0, "set, not aborted");
        assert_eq!(val(vm, "s.anchorNode"), "null");
        assert_eq!(val(vm, "s.anchorOffset"), "0");
        assert_eq!(val(vm, "s.rangeCount"), "0");
        assert_eq!(val(vm, "s.type"), "None");
        assert_eq!(thrown(vm, "s.collapseToStart();"), "none", "not empty");
        run(vm, "s.setBaseAndExtent(st, 0, st, 3);");
        assert_eq!(val(vm, "s.isCollapsed"), "false");
        assert_eq!(val(vm, "s.toString()"), "SHA");
        assert_eq!(val(vm, "s.anchorNode"), "null");
        assert_eq!(val(vm, "s.focusNode"), "null");
        assert_eq!(val(vm, "s.focusOffset"), "0");
        assert_eq!(val(vm, "s.rangeCount"), "0");
        assert_eq!(val(vm, "s.type"), "None");
    });
}

// ---------------------------------------------------------------------------
// deleteFromDocument (facet 4)
// ---------------------------------------------------------------------------

#[test]
fn delete_from_document_inside_shadow_tree_does_nothing() {
    with_tree(|vm| {
        run(
            vm,
            "globalThis.records = [];\
             new MutationObserver(function(r) { for (var i = 0; i < r.length; i++) records.push(r[i]); })\
                 .observe(sr, {characterData: true, subtree: true});\
             s.setBaseAndExtent(st, 0, st, 3);",
        );
        let before = count(vm);
        run(vm, "s.deleteFromDocument();");
        assert_eq!(val(vm, "st.data"), "SHADOW");
        assert_eq!(val(vm, "s.isCollapsed"), "false");
        assert_eq!(val(vm, "s.toString()"), "SHA");
        assert_eq!(val(vm, "s.rangeCount"), "0");
        assert_eq!(val(vm, "s.type"), "None");
        assert_eq!(val(vm, "s.anchorNode"), "null");
        assert_eq!(val(vm, "records.length"), "0", "no MutationRecord");
        assert_eq!(count(vm), before, "no selectionchange from the no-op");
    });
}

// ---------------------------------------------------------------------------
// The read paths (facets 5-7)
// ---------------------------------------------------------------------------

#[test]
fn contains_node_outside_document_tree_is_false() {
    with_tree(|vm| {
        run(vm, "s.selectAllChildren(L);");
        assert_eq!(val(vm, "s.containsNode(st)"), "false");
        assert_eq!(val(vm, "s.containsNode(st, true)"), "false");
        assert_eq!(val(vm, "s.containsNode(dt, true)"), "false");
        assert_eq!(val(vm, "s.containsNode(pre)"), "true", "control");
    });
}

#[test]
fn get_range_at_outside_document_tree_throws() {
    with_tree(|vm| {
        run(vm, "s.setBaseAndExtent(st, 0, st, 3);");
        assert_eq!(thrown(vm, "s.getRangeAt(0);"), "IndexSizeError");
    });
    with_tree(|vm| {
        run(vm, "s.setBaseAndExtent(pre, 0, pre, 2);");
        assert_eq!(val(vm, "s.getRangeAt(0) === s.getRangeAt(0)"), "true");
        assert_eq!(thrown(vm, "s.getRangeAt(1);"), "IndexSizeError");
    });
}

#[test]
fn attributes_outside_document_tree_are_null_zero_none() {
    with_tree(|vm| {
        run(vm, "s.setBaseAndExtent(st, 0, st, 3);");
        assert_attributes_outside(vm, "range in the shadow tree");
        // No clause on these: the concepts.
        assert_eq!(val(vm, "s.isCollapsed"), "false");
        assert_eq!(val(vm, "s.toString()"), "SHA");
        run(vm, "s.collapse(st, 1);");
        assert_eq!(val(vm, "s.anchorOffset"), "0");
        assert_eq!(val(vm, "s.focusOffset"), "0");
        assert_eq!(val(vm, "s.type"), "None");
    });
    with_tree(|vm| {
        run(vm, "s.setBaseAndExtent(pre, 0, pre, 2);");
        assert_eq!(val(vm, "s.anchorNode === pre"), "true");
        assert_eq!(val(vm, "s.anchorOffset"), "0");
        assert_eq!(val(vm, "s.focusNode === pre"), "true");
        assert_eq!(val(vm, "s.focusOffset"), "2");
        assert_eq!(val(vm, "s.rangeCount"), "1");
        assert_eq!(val(vm, "s.type"), "Range");
    });
}

// ---------------------------------------------------------------------------
// addRange over a selection outside the document tree (PM 901)
// ---------------------------------------------------------------------------

#[test]
fn add_range_replaces_selection_outside_document_tree() {
    with_tree(|vm| {
        run(
            vm,
            "s.setBaseAndExtent(st, 0, st, 3);\
             globalThis.r = document.createRange(); r.setStart(pre, 0); r.setEnd(pre, 2);",
        );
        let (events, len) = (count(vm), registry_len(vm));
        run(vm, "s.addRange(r);");
        assert_eq!(val(vm, "s.getRangeAt(0) === r"), "true");
        assert_eq!(val(vm, "s.rangeCount"), "1");
        assert_eq!(val(vm, "s.anchorNode === pre"), "true");
        assert_eq!(count(vm), events + 1.0, "one selectionchange");
        assert_eq!(
            registry_len(vm),
            len - 1,
            "the displaced range had no wrapper, so it is freed"
        );
    });
    // Control: a selection in the document tree still blocks addRange().
    with_tree(|vm| {
        run(
            vm,
            "s.setBaseAndExtent(post, 0, post, 2);\
             globalThis.r = document.createRange(); r.setStart(pre, 0); r.setEnd(pre, 2);",
        );
        let (events, len) = (count(vm), registry_len(vm));
        run(vm, "s.addRange(r);");
        assert_eq!(val(vm, "s.getRangeAt(0) !== r"), "true");
        assert_eq!(count(vm), events);
        assert_eq!(registry_len(vm), len);
    });
}

// ---------------------------------------------------------------------------
// The third write source (§0.1 item 8): Range methods on the held wrapper
// ---------------------------------------------------------------------------

#[test]
fn range_method_moves_selection_out_of_document_tree() {
    for (dest, data) in [("st", "SHADOW"), ("dt", "detached"), ("ft", "foreign")] {
        with_tree(|vm| {
            run(
                vm,
                &format!(
                    "s.setBaseAndExtent(pre, 0, pre, 2); globalThis.r = s.getRangeAt(0); r.setStart({dest}, 0);"
                ),
            );
            assert_eq!(val(vm, "r.collapsed"), "true", "{dest}");
            assert_eq!(val(vm, &format!("r.startContainer === {dest}")), "true");
            assert_attributes_outside(vm, dest);
            assert_eq!(val(vm, "s.isCollapsed"), "true", "{dest}");
            run(vm, "s.deleteFromDocument();");
            assert_eq!(val(vm, &format!("{dest}.data")), data, "{dest}");
            if dest == "ft" {
                assert_eq!(val(vm, "s.containsNode(ft)"), "false");
            }
        });
    }
    // (d) A non-collapsed destination: deleteContents() would remove text.
    with_tree(|vm| {
        run(
            vm,
            "s.setBaseAndExtent(pre, 0, pre, 2); globalThis.r = s.getRangeAt(0);\
             r.setStart(st, 0); r.setEnd(st, 3);",
        );
        assert_eq!(val(vm, "r.collapsed"), "false");
        assert_eq!(val(vm, "s.isCollapsed"), "false");
        assert_eq!(val(vm, "s.toString()"), "SHA");
        assert_eq!(val(vm, "s.rangeCount"), "0");
        assert_eq!(val(vm, "s.type"), "None");
        let before = count(vm);
        run(vm, "s.deleteFromDocument();");
        assert_eq!(val(vm, "st.data"), "SHADOW");
        assert_eq!(
            count(vm),
            before,
            "the do-nothing branch schedules no event"
        );
    });
}

#[test]
fn add_range_displacing_held_wrapper_keeps_it_live() {
    for dest in ["st", "dt", "ft"] {
        with_tree(|vm| {
            run(
                vm,
                &format!(
                    "s.setBaseAndExtent(pre, 0, pre, 2); globalThis.r0 = s.getRangeAt(0); r0.setStart({dest}, 0);\
                     globalThis.r = document.createRange(); r.setStart(post, 0); r.setEnd(post, 2);"
                ),
            );
            let (events, len) = (count(vm), registry_len(vm));
            run(vm, "s.addRange(r);");
            assert_eq!(val(vm, "s.getRangeAt(0) === r"), "true", "{dest}");
            assert_eq!(val(vm, "s.rangeCount"), "1", "{dest}");
            assert_eq!(count(vm), events + 1.0, "{dest}: one selectionchange");
            assert_eq!(
                registry_len(vm),
                len,
                "{dest}: the held wrapper keeps the displaced range registered"
            );
            assert_eq!(thrown(vm, "r0.startContainer;"), "none", "{dest}");
            assert_eq!(val(vm, &format!("r0.startContainer === {dest}")), "true");
            assert_eq!(val(vm, "r0.collapsed"), "true", "{dest}");
        });
    }
}

#[test]
fn selection_collapse_replaces_the_range() {
    for method in ["collapseToStart", "collapseToEnd"] {
        with_tree(|vm| {
            run(vm, "s.selectAllChildren(L); globalThis.r = s.getRangeAt(0)");
            run(vm, &format!("s.{method}()"));
            assert_eq!(val(vm, "r === s.getRangeAt(0)"), "false");
            assert_eq!(val(vm, "r.startOffset + ',' + r.endOffset"), "0,3");
            assert_eq!(thrown(vm, "s.removeRange(r)"), "NotFoundError");
            assert_eq!(count(vm), 2.0);
        });
    }
}

#[test]
fn selection_children_and_direction() {
    with_tree(|vm| {
        run(vm, "s.selectAllChildren(pre)");
        assert_eq!(val(vm, "s.getRangeAt(0).endOffset"), "0");
        assert_eq!(val(vm, "s.direction"), "forward");
        run(vm, "s.removeAllRanges(); globalThis.r = document.createRange(); r.selectNodeContents(pre); s.addRange(r)");
        assert_eq!(val(vm, "s.direction"), "none");
        assert_eq!(val(vm, "s.anchorOffset + ',' + s.focusOffset"), "3,0");
        run(vm, "s.extend(pre, 1)");
        assert_eq!(val(vm, "s.direction"), "backward");
        assert_eq!(val(vm, "s.toString()"), "re");
    });
}

// Selection API §3 extend step 9 and setBaseAndExtent step 7.
#[test]
fn selection_equal_endpoints_are_forward_after_extend_and_set_base() {
    with_tree(|vm| {
        run(vm, "s.setBaseAndExtent(pre, 2, pre, 0)");
        assert_eq!(val(vm, "s.direction"), "backward");
        run(vm, "s.extend(pre, 2)");
        assert_eq!(val(vm, "s.direction"), "forward");
        assert_eq!(val(vm, "s.isCollapsed"), "true");
        run(vm, "s.setBaseAndExtent(post, 1, post, 1)");
        assert_eq!(val(vm, "s.direction"), "forward");
    });
}

// Selection API §3 removeRange checks identity even for equal endpoints.
#[test]
fn selection_remove_range_mismatch_preserves_the_association() {
    with_tree(|vm| {
        run(
            vm,
            "globalThis.r = document.createRange(); r.selectNodeContents(pre)",
        );
        assert_eq!(thrown(vm, "s.removeRange(r)"), "NotFoundError");
        assert_eq!(count(vm), 0.0);
        run(vm, "s.addRange(r)");
        assert_eq!(thrown(vm, "s.removeRange(r.cloneRange())"), "NotFoundError");
        assert_eq!(val(vm, "s.getRangeAt(0) === r"), "true");
        assert_eq!(count(vm), 1.0);
        run(vm, "s.removeRange(r)");
        assert_eq!(val(vm, "s.rangeCount"), "0");
        assert_eq!(count(vm), 2.0);
    });
}

// Selection API §3 containsNode, full containment of the document.
#[test]
fn selection_document_containment_checks_both_offsets() {
    with_tree(|vm| {
        run(vm, "s.selectAllChildren(document)");
        assert_eq!(val(vm, "s.containsNode(document, false)"), "true");
        for offset in [0, 1] {
            run(vm, &format!("s.collapse(document, {offset})"));
            assert_eq!(val(vm, "s.containsNode(document, false)"), "false");
        }
    });
}

#[test]
fn selection_delete_preserves_direction() {
    with_tree(|vm| {
        run(
            vm,
            "s.setBaseAndExtent(pre, 2, pre, 0); s.deleteFromDocument()",
        );
        assert_eq!(val(vm, "pre.data"), "e");
        assert_eq!(val(vm, "s.direction"), "backward");
    });
}

#[test]
fn selection_contains_checks_text_endpoints() {
    with_tree(|vm| {
        run(vm, "s.setBaseAndExtent(pre, 0, pre, 3)");
        assert_eq!(val(vm, "s.containsNode(pre)"), "true");
        run(vm, "s.setBaseAndExtent(pre, 1, pre, 3)");
        assert_eq!(val(vm, "s.containsNode(pre)"), "false");
        assert_eq!(val(vm, "s.containsNode(pre, true)"), "true");
    });
}
// Selection API §§3, 6.2. Each eval drains pending events.
#[test]
fn selection_change_requires_a_dissociation() {
    for call in ["s.removeAllRanges()", "s.empty()", "s.collapse(null)"] {
        with_tree(|vm| {
            run(vm, call);
            assert_eq!(count(vm), 0.0, "{call}");
            run(vm, "s.collapse(pre, 1)");
            run(vm, call);
            assert_eq!(count(vm), 2.0, "{call}");
            run(vm, call);
            assert_eq!(count(vm), 2.0, "{call}");
        });
    }
}

#[test]
fn selection_change_skips_collapsed_deletion() {
    with_tree(|vm| {
        run(vm, "s.collapse(pre, 1)");
        run(vm, "s.deleteFromDocument()");
        assert_eq!(count(vm), 1.0);
        run(vm, "s.setBaseAndExtent(pre, 2, pre, 0)");
        run(vm, "s.deleteFromDocument()");
        assert_eq!(count(vm), 3.0);
        assert_eq!(val(vm, "pre.data"), "e");
        assert_eq!(val(vm, "s.direction"), "backward");
    });
}

#[test]
fn selection_change_tracks_the_associated_range() {
    with_tree(|vm| {
        run(vm, "s.selectAllChildren(L); globalThis.r = s.getRangeAt(0)");
        run(vm, "r.setStart(L, 1); r.setStart(L, 0)");
        assert_eq!(count(vm), 2.0, "coalesce even when the change is reversed");
        run(vm, "r.setStart(L, 0); r.cloneRange().collapse(true)");
        assert_eq!(count(vm), 2.0, "unchanged or unrelated");
        run(vm, "r.collapse(true)");
        assert_eq!(count(vm), 3.0);
        run(vm, "s.removeAllRanges()");
        run(vm, "r.selectNode(pre)");
        assert_eq!(count(vm), 4.0, "displaced range");
        run(vm, "s.addRange(r)");
        run(vm, "r.selectNodeContents(post)");
        assert_eq!(count(vm), 6.0, "range passed to addRange");
    });
}

#[test]
fn selection_change_tracks_live_boundary_adjustments() {
    with_tree(|vm| {
        run(vm, "s.collapse(pre, 2)");
        run(vm, "post.deleteData(0, 1)");
        assert_eq!(count(vm), 1.0);
        run(vm, "pre.deleteData(0, 1)");
        assert_eq!(val(vm, "s.anchorOffset"), "1");
        assert_eq!(count(vm), 2.0);
        run(vm, "L.removeChild(pre)");
        assert_eq!(val(vm, "s.anchorNode === L"), "true");
        assert_eq!(count(vm), 3.0);
    });
}

#[test]
fn selection_change_reentry_runs_after_a_microtask_checkpoint() {
    with_tree(|vm| {
        run(
            vm,
            "globalThis.order = ''; document.addEventListener('selectionchange', e => {
            order += 'E';
            if (n === 1) {
                s.getRangeAt(0).setEnd(pre, 2);
                Promise.resolve().then(() => { order += 'M'; });
                throw Error('listener failed');
            }
        });
        s.collapse(pre, 1);
        Promise.resolve().then(() => { order += 'P'; });",
        );
        assert_eq!(vm.get_global("n"), Some(JsValue::Number(2.0)));
        assert!(vm.inner.deferred_tasks.is_empty());
        assert_eq!(val(vm, "order"), "PEME");
        assert_eq!(count(vm), 2.0);
    });
}

#[test]
fn selection_change_coalesces_until_dispatch() {
    with_tree(|vm| {
        run(
            vm,
            "s.setBaseAndExtent(pre, 0, pre, 0); globalThis.r = s.getRangeAt(0)",
        );
        let JsValue::Object(f) = vm.eval("() => r.setEnd(pre, r.endOffset + 1)").unwrap() else {
            panic!("expected callback");
        };
        vm.call(f, JsValue::Undefined, &[]).unwrap();
        super::super::host::dom_selection_proto::check_selection_boundaries(&mut vm.inner);
        assert_eq!(vm.inner.pending_tasks.len(), 1);
        vm.call(f, JsValue::Undefined, &[]).unwrap();
        assert!(vm.inner.run_next_task());
        assert!(!vm.inner.run_next_task());
        assert_eq!(count(vm), 2.0);
        assert_eq!(val(vm, "s.focusOffset"), "2");
    });
}

#[test]
fn selection_change_does_not_cross_documents() {
    for (replace, select_next) in [(false, false), (false, true), (true, false)] {
        let mut vm = Vm::new();
        let mut session = elidex_script_session::SessionCore::new();
        let mut dom = elidex_ecs::EcsDom::new();
        let root = dom.create_document_root();
        // SAFETY: both host objects outlive each bind bracket.
        unsafe { bind_vm(&mut vm, &mut session, &mut dom, root) };
        vm.eval(SETUP).unwrap();
        if replace {
            // Host replacement cancels the current task turn inside the
            // listener. The host closes the bracket once JS returns.
            let replace = vm.inner.create_native_function("replace", |ctx, _, _| {
                ctx.vm.discard_document_tasks();
                Ok(JsValue::Undefined)
            });
            vm.set_global("replace", JsValue::Object(replace));
            run(
                &mut vm,
                "document.addEventListener('selectionchange', () => {
                if (n === 1) { s.collapse(pre, 2); replace(); }
            }); s.collapse(pre, 1)",
            );
            assert!(vm.inner.pending_tasks.is_empty());
            assert!(vm.inner.deferred_tasks.is_empty());
            vm.teardown_document();
        } else {
            let JsValue::Object(f) = vm.eval("() => s.collapse(pre, 1)").unwrap() else {
                panic!("expected callback");
            };
            vm.call(f, JsValue::Undefined, &[]).unwrap();
            assert_eq!(vm.inner.pending_tasks.len(), 1);
            vm.unbind();
        }
        let next = dom.create_document_root();
        // SAFETY: the first bracket is closed, both objects remain live.
        unsafe { bind_vm(&mut vm, &mut session, &mut dom, next) };
        run(
            &mut vm,
            if select_next {
                "document.addEventListener('selectionchange', () => { n += 10; }); document.getSelection().collapse(document, 0)"
            } else {
                "document.addEventListener('selectionchange', () => { n += 10; })"
            },
        );
        let expected = if select_next {
            10.0
        } else if replace {
            1.0
        } else {
            0.0
        };
        assert_eq!(count(&mut vm), expected);
        vm.unbind();
    }
}

#[test]
fn selection_change_observes_a_call_before_unbind() {
    let mut vm = Vm::new();
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    // SAFETY: both objects remain live throughout both brackets.
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, root) };
    run(&mut vm, SETUP);
    let JsValue::Object(f) = vm
        .eval("s.collapse(pre, 0); () => s.getRangeAt(0).setEnd(pre, 1)")
        .unwrap()
    else {
        panic!("expected callback");
    };
    assert_eq!(vm.get_global("n"), Some(JsValue::Number(1.0)));
    vm.call(f, JsValue::Undefined, &[]).unwrap();
    vm.unbind();
    // SAFETY: the first bracket has closed over the same host objects.
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, root) };
    run(&mut vm, "0");
    assert_eq!(count(&mut vm), 2.0);
    vm.unbind();
}

#[test]
fn cross_root_extend_validates_before_assignment() {
    with_tree(|vm| {
        run(vm, "s.collapse(pre, 1)");
        assert_eq!(thrown(vm, "s.extend(st, 99)"), "IndexSizeError");
        assert_eq!(
            val(vm, "s.anchorNode === pre && s.anchorOffset === 1"),
            "true"
        );
        assert_eq!(count(vm), 1.0);
    });
}

#[test]
fn failed_registered_setter_does_not_schedule_selectionchange() {
    with_tree(|vm| {
        run(vm, "globalThis.b = new Range(); b.selectNodeContents(dt)");
        run(vm, "s.collapse(pre, 1); globalThis.r = s.getRangeAt(0)");
        assert_eq!(count(vm), 1.0);
        let host = vm.inner.host_data.as_mut().unwrap();
        let id = host
            .selection_state
            .as_ref()
            .unwrap()
            .current_range_id()
            .unwrap();
        let (dom, registry) = host.split_dom_and_live_ranges();
        let start = registry
            .with_range(id, dom, |r, _| r.start_container)
            .unwrap();
        // Reproduce a stale endpoint without running the mutation hook.
        host.dom().world_mut().despawn(start).unwrap();
        assert_eq!(
            thrown(vm, "r.compareBoundaryPoints(999, r)"),
            "NotSupportedError"
        );
        assert_eq!(
            thrown(vm, "r.compareBoundaryPoints(0, b)"),
            "WrongDocumentError"
        );
        assert_eq!(thrown(vm, "r.comparePoint(dt, 1)"), "WrongDocumentError");
        assert_eq!(val(vm, "r.isPointInRange(dt, 1)"), "false");
        assert_eq!(count(vm), 1.0);
        assert_eq!(thrown(vm, "r.setStart(post, 99)"), "IndexSizeError");
        assert_eq!(count(vm), 1.0);
        run(vm, "r.setStart(post, 1)");
        assert_eq!(count(vm), 2.0, "a successful edit still notifies");
    });
}
