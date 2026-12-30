//! What a listener of one `FileReader` event does to the events after it (File API §6.2: the read operation's last steps, and
//! `abort()`).

#![cfg(feature = "engine")]

use super::super::host_data::HostData;
use super::super::value::JsValue;
use super::super::Vm;

/// Reads a first blob with a reader `r` whose events are logged as `type:result`, after `setup` has run.
fn events(setup: &str) -> String {
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    vm.eval(&format!(
        "globalThis.log = [];
         globalThis.r = new FileReader();
         for (const t of ['progress', 'load', 'loadend', 'abort']) {{
             r.addEventListener(t, (e) => log.push(e.type + ':' + r.result));
         }}
         {setup}
         r.readAsText(new Blob(['one']));"
    ))
    .unwrap();
    match vm.eval("log.join(',')").unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("not a string: {other:?}"),
    }
}

#[test]
fn one_read_fires_its_events_in_order() {
    assert_eq!(events(""), "progress:null,load:one,loadend:one");
}

#[test]
fn a_read_started_by_a_load_listener_takes_over_loadend() {
    for start in [
        "r.readAsText(new Blob(['two']));",
        "Promise.resolve().then(() => r.readAsText(new Blob(['two'])));",
    ] {
        assert_eq!(
            events(&format!(
                "r.addEventListener('load', () => {{ {start} }}, {{ once: true }});"
            )),
            "progress:null,load:one,progress:null,load:two,loadend:two",
            "{start}"
        );
    }
}

/// The state is "loading" until the read has ended, so a `progress` listener cannot start another read.
#[test]
fn a_progress_listener_cannot_start_a_read() {
    assert_eq!(
        events(
            "r.addEventListener('progress', () => {
                 try { r.readAsText(new Blob(['two'])); } catch (e) { log.push(e.name); }
             }, { once: true });"
        ),
        "progress:null,InvalidStateError,load:one,loadend:one"
    );
}

#[test]
fn a_progress_listener_can_abort_the_read() {
    for abort in ["r.abort();", "Promise.resolve().then(() => r.abort());"] {
        assert_eq!(
            events(&format!(
                "r.addEventListener('progress', () => {{ {abort} }});"
            )),
            "progress:null,abort:null,loadend:null",
            "{abort}"
        );
    }
}

#[test]
fn a_read_started_by_an_abort_listener_takes_over_loadend() {
    assert_eq!(
        events(
            "r.addEventListener('progress', () => r.abort(), { once: true });
             r.addEventListener('abort', () => r.readAsText(new Blob(['two'])));"
        ),
        "progress:null,abort:null,progress:null,load:two,loadend:two"
    );
}

/// A read that waits keeps its reader, also when only its own listener refers to it.
#[test]
fn a_waiting_read_keeps_its_reader_through_a_collection() {
    let mut vm = Vm::new();
    vm.install_host_data(HostData::new());
    let collect = vm.inner.create_native_function("collect", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("collect", JsValue::Object(collect));
    vm.eval(
        "globalThis.log = [];
         (() => {
             const r = new FileReader();
             r.onload = () => log.push(r.result);
             r.readAsText(new Blob(['one']));
         })();
         collect();",
    )
    .unwrap();
    assert_eq!(
        vm.eval("log.join() === 'one'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.inner.collect_garbage();
    assert!(vm.inner.vm_event_listeners.is_empty());
}
