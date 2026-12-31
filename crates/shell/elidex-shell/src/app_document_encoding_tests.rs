//! A link of a page in a legacy encoding, in app mode (HTML §4.6.5, step 4).

use super::test_support::{app_at, base, current_url, cursor_over_content, url};
use crate::net_test_support::{bytes_handle, with_kana, LEGACY_ENCODINGS};

#[test]
fn app_link_takes_the_encoding_of_the_document() {
    let page = url("https://example.com/page");
    for (label, kana, query) in LEGACY_ENCODINGS {
        let mut app = app_at("<p>before</p>", base());
        let html = "<!doctype html><a href='/n?あ' \
            style='display:block;width:200px;height:100px'>a</a>";
        let content_type = format!("text/html;charset={label}");
        app.interactive.as_mut().unwrap().pipeline.network_handle =
            bytes_handle(&page, &content_type, with_kana(html, kana));
        app.navigate_to(&page);
        assert_eq!(current_url(&app).as_deref(), Some(page.as_str()));
        cursor_over_content(&mut app, 50.0, 50.0);
        app.handle_click(winit::event::MouseButton::Left);
        let expected = format!("https://example.com/n?{query}");
        assert_eq!(current_url(&app), Some(expected), "{label}");
    }
}
