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
            window.addEventListener('beforeunload', () => note('B'));
            window.addEventListener('unload', () => note('U'));
            window.postMessage('self', '*');
        </script>"#,
            "",
        );
        let order = find_by_id(&page, "div", "order").unwrap();
        let _ = page.fire_beforeunload();
        assert_eq!(get_text_content(&page.dom, order), "B");
        if leave {
            let _ = page.unload();
            assert_eq!(get_text_content(&page.dom, order), "BU");
            assert!(!page.runtime.has_queued_tasks());
        } else {
            finish_static_tasks(&mut page);
            assert_eq!(get_text_content(&page.dom, order), "BMDLP");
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
