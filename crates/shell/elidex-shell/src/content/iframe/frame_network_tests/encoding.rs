//! Load a compressed document and consume each compressed subresource.
use super::*;
use elidex_net::coding_fixture::{gzip, serve_gzip};

#[test]
fn compressed_frame_runs_script_applies_style_and_decodes_image() {
    let page = br#"<link rel="stylesheet" href="/a.css"><script src="/a.js"></script><img id="pic" src="/a.png"><div id="x"></div>"#;
    let (base, peer) = serve_gzip(vec![
        ("page", "text/html", gzip(page)),
        ("a.css", "text/css", gzip(b"#x {pointer-events: none}")),
        ("a.js", "text/javascript", gzip(b"globalThis.ran=7;")),
        ("a.png", "image/png", gzip(PNG)),
    ]);
    let broker = elidex_net::broker::spawn_network_process(crate::net_test_support::client(true));
    let network = broker.create_renderer_handle();
    let (mut state, _browser) =
        build_test_content_state_with_network("<body></body>", base, &network);
    load(&mut state, "src='/page'");
    let doc = frame(&mut state);
    assert!(!doc.is_error_document());
    eval(doc, "if (globalThis.ran !== 7) throw Error('script');
        if (getComputedStyle(document.getElementById('x')).pointerEvents !== 'none') throw Error('style');");
    let image = crate::content::test_support::by_id(doc, "pic");
    assert_eq!(doc.dom.image_dimensions(image), Some((2, 3)));
    state.iframes.destroy_all(&mut state.pipeline.dom);
    drop(state);
    broker.shutdown();
    peer.join().unwrap();
}

// Transparent 2 by 3 PNG.
const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 3, 8, 6, 0,
    0, 0, 185, 234, 222, 129, 0, 0, 0, 11, 73, 68, 65, 84, 120, 156, 99, 96, 192, 9, 0, 0, 27, 0,
    1, 202, 60, 74, 13, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
