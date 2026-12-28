use super::*;

#[test]
fn close_waits_for_the_write_or_its_deadline() {
    for (stalled, silent, amount, errors) in [
        (false, false, 1., 0.),
        (true, false, 4., 1.),
        (false, true, 1., 1.),
    ] {
        with_realtime_vm(false, |vm, handle| {
            vm.eval(
                "globalThis.s=new WebSocket('ws://example.com/socket');
                globalThis.errors=0; globalThis.closes=0; globalThis.amount=-1;
                s.onerror=function(){ errors++; };
                s.onclose=function(){ closes++; amount=s.bufferedAmount; };",
            )
            .unwrap();
            inject_ws(vm, 0, ws_connected());
            vm.eval("s.send('abc');").unwrap();
            handle.exercise_write(0, stalled, silent, || {
                vm.eval("s.close(); s.send('x');").unwrap();
                assert_eval_number(vm, "s.bufferedAmount", 4.);
            });
            vm.tick_network();
            vm.tick_network();
            assert_eval_number(vm, "amount", amount);
            assert_eval_number(vm, "errors", errors);
            assert_eval_number(vm, "closes", 1.);
        });
    }
}

#[test]
fn peer_observes_the_vm_close_reason() {
    for (cause, expected) in [
        ("document", Some(1001)),
        ("drop", Some(1001)),
        ("gc", None),
        ("script", None),
    ] {
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let doc = build_min_doc(&mut dom);
        let mut vm = Vm::new();
        vm.inner.navigation.current_url = url::Url::parse("http://example.com/").unwrap();
        let (client, upgrade) = NetworkHandle::test_close_peer();
        let keep = Rc::new(client);
        vm.install_network_handle(keep.clone());
        // SAFETY: session and DOM outlive the bound VM.
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, doc);
        }
        vm.eval("globalThis.s=new WebSocket('ws://example.com/socket');")
            .unwrap();
        let peer = upgrade();
        vm.tick_network();
        assert_eval_number(&mut vm, "s.readyState", 1.);
        match cause {
            "document" => vm.teardown_document(),
            "drop" => drop(vm),
            "gc" => {
                vm.eval("s=null;").unwrap();
                vm.inner.collect_garbage();
            }
            _ => {
                vm.eval("s.close();").unwrap();
                vm.teardown_document();
            }
        }
        assert_eq!(peer(), expected, "{cause}");
        assert!(!keep.has_events());
    }
}
