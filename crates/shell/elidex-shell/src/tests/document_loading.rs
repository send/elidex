use super::*;

#[test]
fn document_events_wait_for_a_turn_and_use_the_document_as_target() {
    let mut page = build_pipeline_interactive(
        r#"<div id="order"></div><script>
        const report = document.getElementById('order');
        const record = text => report.textContent += text + ',';
        record(document.readyState);
        document.addEventListener('readystatechange', () => record(document.readyState));
        document.addEventListener('DOMContentLoaded', e => {
            if (e.bubbles && !e.cancelable) record('dcl');
        });
        for (const name of ['load','pageshow']) {
            window.addEventListener(name, e => {
                if (e.target !== document || e.currentTarget !== window) return;
                if (name === 'load' && !e.bubbles && !e.cancelable) record(name);
                if (e instanceof PageTransitionEvent && e.persisted === false &&
                    e.bubbles && e.cancelable) record(name);
            });
        }
    </script>"#,
        "",
    );
    let order = find_by_id(&page, "div", "order").unwrap();
    assert_eq!(get_text_content(&page.dom, order), "loading,interactive,");
    assert!(!page.dom.is_completely_loaded(page.document));
    finish_static_tasks(&mut page);
    assert_eq!(
        get_text_content(&page.dom, order),
        "loading,interactive,dcl,complete,load,pageshow,"
    );
    assert!(page.dom.is_completely_loaded(page.document));
}

#[test]
fn parser_checkpoints_do_not_deliver_posted_messages_or_script_errors() {
    let mut page = build_pipeline_interactive(
        r#"<div id="order"></div><script src="" id="bad"></script><script>
        const report = document.getElementById('order');
        const record = text => report.textContent += text;
        record('A');
        window.addEventListener('message', () => record('M'));
        window.postMessage(1, '*');
        Promise.resolve().then(() => record('P'));
        const nested = document.createElement('script');
        nested.textContent = "record('N')";
        document.body.appendChild(nested);
        record('Z');
    </script><script>
        record('B');
        document.getElementById('bad').addEventListener('error', () => record('E'));
        document.addEventListener('readystatechange', () => record('R'));
    </script>"#,
        "",
    );
    let order = find_by_id(&page, "div", "order").unwrap();
    assert_eq!(get_text_content(&page.dom, order), "ANZPBR");
    finish_static_tasks(&mut page);
    assert_eq!(get_text_content(&page.dom, order), "ANZPBREMR");
}

#[test]
fn unload_callbacks_do_not_drain_pending_tasks() {
    for leave in [false, true] {
        let mut page = build_pipeline_interactive(
            r#"<div id="order"></div><script>
            const report = document.getElementById('order');
            const note = x => report.textContent += x;
            window.addEventListener('message', () => note('M'));
            document.addEventListener('DOMContentLoaded', () => note('D'));
            window.addEventListener('load', () => note('L'));
            window.addEventListener('pageshow', () => note('P'));
            function leaving(letter) {
                note(letter);
                window.postMessage(letter, '*');
                Promise.resolve().then(() => note('p'));
            }
            window.addEventListener('beforeunload', () => leaving('B'));
            window.addEventListener('unload', () => leaving('U'));
            window.postMessage('self', '*');
        </script>"#,
            "",
        );
        let order = find_by_id(&page, "div", "order").unwrap();
        let _ = page.fire_beforeunload();
        assert_eq!(get_text_content(&page.dom, order), "Bp");
        if leave {
            let _ = page.unload();
            assert_eq!(get_text_content(&page.dom, order), "BpUp");
            assert!(!page.runtime.has_queued_tasks());
        } else {
            finish_static_tasks(&mut page);
            assert_eq!(get_text_content(&page.dom, order), "BpMDLPM");
        }
    }
}

#[test]
fn static_turns_finish_an_empty_document_and_deliver_a_late_script_error_once() {
    let mut empty = build_pipeline_interactive("<body>", "");
    finish_static_tasks(&mut empty);
    assert!(empty.dom.is_completely_loaded(empty.document));

    let mut page = build_pipeline_interactive(
        r#"<div id="order"></div><script>
        const report = document.getElementById('order');
        const note = x => report.textContent += x;
        document.addEventListener('DOMContentLoaded', () => {
            note('D');
            const bad = document.createElement('script');
            bad.addEventListener('error', () => note('E'));
            bad.setAttribute('src', '');
            document.body.appendChild(bad);
            window.postMessage('later', '*');
        });
        window.addEventListener('load', () => note('L'));
        window.addEventListener('message', () => note('M'));
        </script>"#,
        "",
    );
    let order = find_by_id(&page, "div", "order").unwrap();
    assert_eq!(get_text_content(&page.dom, order), "");
    assert!(page.run_queued_tasks());
    assert_eq!(get_text_content(&page.dom, order), "DL");
    finish_static_tasks(&mut page);
    assert_eq!(get_text_content(&page.dom, order), "DLEM");
    assert!(!page.runtime.has_queued_tasks());
}

#[test]
fn a_checkpoint_runs_promise_jobs_but_only_an_outer_dispatch_runs_messages() {
    // The same click can be an input task or the default action of another event.
    for (outer, events) in [
        (
            true,
            &["click", "keydown", "visibilitychange", "storage"][..],
        ),
        (
            false,
            &[
                "animationstart",
                "click",
                "focus",
                "blur",
                "change",
                "input",
                "submit",
                "close",
                "reset",
                "load",
                "compositionstart",
                "compositionupdate",
                "compositionend",
                "resize",
                "beforeunload",
                "unload",
            ][..],
        ),
    ] {
        for &name in events {
            let mut page = build_pipeline_interactive("<body><div id=order></div>", "");
            finish_static_tasks(&mut page);
            let target = find_by_id(&page, "div", "order").unwrap();
            let result = page.eval_script(&format!(
                "const target = document.getElementById('order');
                 window.addEventListener('message', () => target.textContent += 'M');
                 target.addEventListener('{name}', () => {{
                     target.textContent += 'E';
                     window.postMessage(0, '*');
                     Promise.resolve().then(() => target.textContent += 'P');
                 }});"
            ));
            assert!(result.outcome.is_ok(), "{name}");
            let mut event = DispatchEvent::new(name, target);
            if outer {
                page.dispatch_event(&mut event);
            } else {
                page.dispatch_during_turn(&mut event);
            }
            assert_eq!(
                get_text_content(&page.dom, target),
                if outer { "EPM" } else { "EP" },
                "{name}"
            );
            assert_eq!(page.run_queued_tasks(), !outer, "{name}");
            assert_eq!(get_text_content(&page.dom, target), "EPM", "{name}");
        }
    }
}

#[test]
fn readiness_callbacks_finish_their_jobs_before_the_next_event() {
    let mut page = build_pipeline_interactive(
        r"<div id=order></div><script>
        const target = document.getElementById('order');
        const note = value => target.textContent += value;
        window.addEventListener('message', e => note(e.data));
        function listen(type, label, dest) {
            dest.addEventListener(type, () => {
                note(label);
                window.postMessage(label.toLowerCase(), '*');
                Promise.resolve().then(() => note('P'));
            });
        }
        listen('readystatechange','R',document);
        listen('DOMContentLoaded','D',document);
        listen('load','L',window);
        listen('pageshow','S',window);
        </script>",
        "",
    );
    let order = find_by_id(&page, "div", "order").unwrap();
    assert_eq!(get_text_content(&page.dom, order), "RP");
    assert!(page.run_queued_tasks());
    assert_eq!(get_text_content(&page.dom, order), "RPrDPRPLPSP");
    assert!(page.run_queued_tasks());
    assert_eq!(get_text_content(&page.dom, order), "RPrDPRPLPSPdrls");
}

#[test]
fn an_unbound_engine_ignores_even_an_empty_parser_batch() {
    let mut page = build_pipeline_interactive("<body>", "");
    page.runtime
        .run_parser_scripts(page.document, elidex_ecs::ParserScripts::default());
    finish_static_tasks(&mut page);
    assert!(page.dom.is_completely_loaded(page.document));
}

#[test]
fn losing_the_window_before_completion_stops_load_and_pageshow() {
    let mut page = build_pipeline_interactive(
        r"<div id=order></div><script>
        const note = () => document.getElementById('order').textContent += 'event';
        window.addEventListener('load', note);
        window.addEventListener('pageshow', note);
        </script>",
        "",
    );
    let window = page.runtime.window_entity().unwrap();
    assert!(page.dom.destroy_entity(window));
    assert!(page.run_queued_tasks());
    let order = find_by_id(&page, "div", "order").unwrap();
    assert_eq!(get_text_content(&page.dom, order), "");
    assert!(!page.dom.is_completely_loaded(page.document));
}
