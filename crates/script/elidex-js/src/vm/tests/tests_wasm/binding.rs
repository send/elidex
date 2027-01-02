use super::{bind, eval_bool, eval_string, setup_vm_for_binding, JsValue};

fn start_module(end: &str) -> String {
    let bytes = wat::parse_str(format!(
        r#"(module
        (import "elidex" "get_document" (func $doc (result i64)))
        (import "elidex" "create_element" (func $create (param i32 i32) (result i64)))
        (import "elidex" "append_child" (func $append (param i64 i64)))
        (memory (export "memory") 1)
        (data (i32.const 0) "div")
        (func $start
            (call $append (call $doc) (call $create (i32.const 0) (i32.const 3)))
            {end})
        (start $start))"#
    ))
    .unwrap();
    format!("new WebAssembly.Module(new Uint8Array({bytes:?}))")
}

#[test]
fn start_function_uses_the_document_binding() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    assert!(eval_bool(
        &mut vm,
        &format!(
            "new WebAssembly.Instance({}); document.querySelector('div').parentNode === document",
            start_module("")
        )
    ));
    vm.unbind();
}
fn guest_mutation(body: &str, script: &str) -> JsValue {
    guest_mutation_then(body, script, None)
}

fn guest_mutation_then(body: &str, script: &str, after: Option<&str>) -> JsValue {
    let bytes = wat::parse_str(format!(
        r#"(module
        (import "elidex" "get_document" (func $doc (result i64)))
        (import "elidex" "query_selector" (func $find (param i64 i32 i32) (result i64)))
        (import "elidex" "set_text_content" (func $text (param i64 i32 i32)))
        (import "elidex" "set_attribute" (func $set (param i64 i32 i32 i32 i32)))
        (import "elidex" "append_child" (func $append (param i64 i64)))
        (memory (export "memory") 1)
        (data (i32.const 0) "spanpaxy")
        (func (export "run") (local $node i64)
            (local.set $node (call $find (call $doc) (i32.const 0) (i32.const 4)))
            (call $set (local.get $node) (i32.const 5) (i32.const 1) (i32.const 6) (i32.const 1))
            {body}))"#
    ))
    .unwrap();
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    let result = vm.eval(&format!(r#"
        var root = document.createElement("div"), node = document.createElement("span");
        document.appendChild(root);
        root.appendChild(node);
        var dest = document.createElement("p");
        root.appendChild(dest);
        node.setAttribute("a", "old");
        var run = new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array({bytes:?}))).exports.run;
        var mo = new MutationObserver(function() {{ }});
        {script}
    "#)).unwrap();
    let result = after.map_or(result, |check| vm.eval(check).unwrap());
    vm.unbind();
    result
}

#[test]
fn guest_slotchange_survives_a_trap_without_an_observer() {
    let result = guest_mutation_then(
        r"(call $append (call $find (call $doc) (i32.const 4) (i32.const 1)) (local.get $node))
        unreachable",
        r"
        var log = '', trapped = false, slot = document.createElement('slot');
        dest.attachShadow({mode:'open'}).appendChild(slot);
        slot.addEventListener('slotchange', () => log += 'S');
        Promise.resolve().then(() => log += 'P');
        try { run(); } catch (e) { trapped = true; }
        Promise.resolve().then(() => log += 'Q');
        ",
        Some("trapped && slot.assignedNodes()[0] === node && log === 'PSQ'"),
    );
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn guest_set_attribute_is_immediately_observable() {
    let result = guest_mutation(
        "",
        r#"
        mo.observe(node, {attributes:true, attributeOldValue:true});
        run();
        var records = mo.takeRecords();
        if (node.getAttribute("a") !== "x") throw Error("guest write failed");
        records.length === 1 && records[0].target === node &&
            records[0].attributeName === "a" && records[0].oldValue === "old" &&
            mo.takeRecords().length === 0
    "#,
    );
    assert!(matches!(result, JsValue::Boolean(true)), "{result:?}");
}

#[test]
fn guest_records_follow_operation_order_across_a_move() {
    let result = guest_mutation(
        r"
        (call $append (call $find (call $doc) (i32.const 4) (i32.const 1)) (local.get $node))
        (call $set (local.get $node) (i32.const 5) (i32.const 1) (i32.const 7) (i32.const 1))
    ",
        r#"
        mo.observe(dest, {subtree:true, attributes:true, attributeOldValue:true, childList:true});
        var direct = new MutationObserver(function(){});
        direct.observe(node, {attributes:true, attributeOldValue:true});
        run();
        var r = mo.takeRecords(), all = direct.takeRecords();
        r.length === 2 && r[0].type === "childList" && r[0].addedNodes[0] === node &&
            r[1].target === node && r[1].oldValue === "x" &&
            all.length === 2 && all[0].oldValue === "old" && all[1].oldValue === "x"
    "#,
    );
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn guest_trap_preserves_completed_writes() {
    let result = guest_mutation(
        "unreachable",
        r#"
        mo.observe(node, {attributes:true});
        var trapped = false;
        try { run(); } catch (e) { trapped = e instanceof WebAssembly.RuntimeError; }
        var r = mo.takeRecords();
        trapped && r.length === 1 && r[0].target === node && node.getAttribute("a") === "x"
    "#,
    );
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn guest_write_before_observe_stays_unobserved() {
    let result = guest_mutation(
        "",
        r#"
        run();
        mo.observe(node, {attributes:true});
        node.setAttribute("b","y");
        var r = mo.takeRecords();
        r.length === 1 && r[0].attributeName === "b"
    "#,
    );
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn start_records_are_scheduled_on_return() {
    for end in ["", "unreachable"] {
        let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
        unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
        vm.eval(&format!(r#"
            var log = "", trapped = false;
            var mo = new MutationObserver(function(r) {{
                if (r.length === 1 && r[0].addedNodes[0] === document.firstChild) log += "M";
            }});
            mo.observe(document, {{childList:true}});
            Promise.resolve().then(function() {{ log += "P"; }});
            try {{ new WebAssembly.Instance({}); }} catch (e) {{ trapped = e instanceof WebAssembly.RuntimeError; }}
            Promise.resolve().then(function() {{ log += "Q"; }});
        "#, start_module(end))).unwrap();
        vm.inner.drain_microtasks();
        assert_eq!(eval_bool(&mut vm, "trapped"), !end.is_empty());
        assert_eq!(eval_string(&mut vm, "log"), "PMQ");
        vm.unbind();
    }
}

#[test]
fn replacement_is_matched_before_a_guest_moves_its_target() {
    for end in ["", "unreachable"] {
        for between in [
            "",
            "(call $set (local.get $node) (i32.const 5) (i32.const 1) (i32.const 7) (i32.const 1))",
        ] {
            let result = guest_mutation(
                &format!(
                    r"
                (call $text (local.get $node) (i32.const 6) (i32.const 1))
                {between}
                (call $append (call $find (call $doc) (i32.const 4) (i32.const 1)) (local.get $node))
                {end}
            "
                ),
                r"
                mo.observe(dest, {subtree:true, attributes:true, childList:true});
                var direct = new MutationObserver(function(){});
                direct.observe(node, {childList:true});
                try { run(); } catch (_) {}
                var r = mo.takeRecords();
                r.length === 1 && r[0].target === dest && r[0].addedNodes[0] === node &&
                    direct.takeRecords().length === 1
            ",
            );
            assert_eq!(result, JsValue::Boolean(true), "{between} {end}");
        }
    }
}

#[test]
fn a_final_replacement_is_published_even_on_a_trap() {
    for end in ["", "unreachable"] {
        let result = guest_mutation(
            &format!("(call $text (local.get $node) (i32.const 6) (i32.const 1)) {end}"),
            r"
                mo.observe(node, {childList:true});
                try { run(); } catch (_) {}
                var r = mo.takeRecords();
                r.length === 1 && r[0].target === node && r[0].addedNodes[0] === node.firstChild
            ",
        );
        assert_eq!(result, JsValue::Boolean(true), "{end}");
    }
}
