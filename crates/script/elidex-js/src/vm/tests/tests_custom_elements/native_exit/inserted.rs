use super::*;

#[test]
fn inserted_inline_script_sees_the_hosts_append_record() {
    on_page(|vm| {
        let parent = page_entity(vm, "document.body");
        let script = page_entity(
            vm,
            "globalThis.mo = new MutationObserver(() => say('unexpected'));
            mo.observe(document.body,{childList:true});
            const s = document.createElement('script');
            s.textContent = 'say(mo.takeRecords().length); mo.disconnect()'; s",
        );
        let records = elidex_script_session::apply_append_child(
            vm.host_data().unwrap().dom(),
            parent,
            script,
        );
        vm.inner.deliver_mutation_records(&records);
        assert_eq!(read(vm, "log.join()"), "1");
    });
}

#[test]
fn inserted_inline_script_at_a_wasm_exit_runs_even_on_trap() {
    for end in ["", "unreachable"] {
        let bytes = wat::parse_str(format!(r#"(module
            (import "elidex" "get_document" (func $doc (result i64)))
            (import "elidex" "query_selector" (func $find (param i64 i32 i32) (result i64)))
            (import "elidex" "set_text_content" (func $set (param i64 i32 i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "scriptsay(1)")
            (func (export "run")
                (call $set (call $find (call $doc) (i32.const 0) (i32.const 6)) (i32.const 6) (i32.const 6))
                {end}))"#)).unwrap();
        let setup = format!("document.body.append(document.createElement('script'));
            globalThis.w = new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array({bytes:?}))).exports;");
        assert_eq!(
            during(
                &setup,
                "try { w.run(); say(2); } catch(e) { say(e instanceof WebAssembly.RuntimeError); }"
            ),
            if end.is_empty() { "1,2" } else { "1,true" }
        );
    }
}

#[test]
fn inserted_inline_script_does_not_cross_unbind() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = super::super::build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    load_page(&mut vm);
    let parent = page_entity(&mut vm, "document.body");
    let s = page_entity(
        &mut vm,
        "const s = document.createElement('script'); s.textContent = 'say(1)'; s",
    );
    assert!(vm.host_data().unwrap().dom().append_child(parent, s));
    vm.unbind();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.inner.settle_tasks_and_reactions();
    assert_eq!(read(&mut vm, "log.join()"), "");
    assert_eq!(
        read(&mut vm, "s.remove(); document.body.append(s); log.join()"),
        "1"
    );
    vm.unbind();
}

#[test]
fn one_unchanged_native_reads_only_the_sequence_at_entry_and_exit() {
    on_page(|vm| {
        // Call directly to exclude the outer evaluation's checkpoint.
        let JsValue::Object(native) = vm.eval("Math.abs").unwrap() else {
            panic!("missing native")
        };
        let _ = VmInner::take_native_reads();
        vm.inner.call(native, JsValue::Undefined, &[]).unwrap();
        assert_eq!(VmInner::take_native_reads(), (2, 0));
    });
}

#[test]
#[allow(unsafe_code)]
fn inserted_inline_script_prepared_deep_in_an_inert_document_stays_inert() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = super::super::build_doc(&mut dom);
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, doc) };
    load_page(&mut vm);
    let body = page_entity(
        &mut vm,
        "const d = new DOMParser().parseFromString('<body></body>', 'text/html'); d.body",
    );
    let leaf = page_entity(&mut vm, "const leaf = d.createElement('div'); leaf");
    vm.unbind();

    // Build the fixture leaf first without dispatching a mutation for every level.
    let owner = dom.node_document_for_new_nodes(body);
    let mut root = leaf;
    for _ in 0..elidex_ecs::MAX_ANCESTOR_DEPTH {
        let parent = dom.create_element_with_owner("div", elidex_ecs::Attributes::default(), owner);
        assert!(dom.append_child(parent, root));
        root = parent;
    }
    assert!(dom.append_child(body, root));
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, doc) };
    assert_eq!(
        read(
            &mut vm,
            r#"
        const s = d.createElement('script');
        s.textContent = "say('unexpected')";
        leaf.append(s);
        document.body.append(s);
        say('moved');
        log.join()
    "#
        ),
        "moved"
    );
    vm.unbind();
}
