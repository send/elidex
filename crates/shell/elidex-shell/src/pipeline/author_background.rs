use elidex_navigation::{publish_document, receive_document, Embedding, LoadedDocument};
use elidex_net::{broker::NetworkHandle, HttpVersion, Response};
use elidex_plugin::{background::BackgroundImage, ComputedStyle, SandboxingFlagSet, Size};
use url::Url;

fn response(url: &Url, content_type: &str, body: &'static str) -> (Url, Result<Response, String>) {
    (
        url.clone(),
        Ok(Response {
            status: 200,
            headers: vec![("content-type".into(), content_type.into())],
            body: bytes::Bytes::from_static(body.as_bytes()),
            url: url.clone(),
            version: HttpVersion::H1,
            url_list: vec![url.clone()],
            is_redirect_tainted: false,
            credentialed_network: false,
        }),
    )
}

fn load(url: &Url, handle: &NetworkHandle) -> LoadedDocument {
    let accepted = receive_document(url, None, handle)
        .and_then(|response| response.accept(Embedding::TopLevel))
        .unwrap()
        .expect("a document");
    publish_document(accepted, handle, SandboxingFlagSet::unsandboxed())
}

#[test]
fn loaded_author_backgrounds() {
    let url = Url::parse("https://example.test/page/index.html").unwrap();
    let sheet = url.join("../css/main.css").unwrap();
    let handle = NetworkHandle::mock_with_responses(vec![
        response(
            &url,
            "text/html",
            r#"<!doctype html>
        <link rel="stylesheet" href="../css/main.css">
        <style>#short {background:url(short.png) no-repeat} #inline {background-image:url(local.png); background-size:cover; transform: translateX(12px);
        transition: opacity 2s; animation: pulse 3s; column-count:3; break-before:page}
        @keyframes pulse {from {transform:scale(1)} to {transform:scale(2)}}</style>
        <div id="short"></div><div id="external"></div><div id="inline"></div><div id="linked"></div>"#,
        ),
        response(
            &sheet,
            "text/css",
            "#linked {background-image:url(link.png)} #external {background:#fff url(external.png)}",
        ),
    ]);
    let mut page = load(&url, &handle);
    let registry = std::sync::Arc::new(crate::create_css_property_registry());
    let parsed = crate::screen_sheets(&mut page.dom, page.document, &registry);
    let sheets: Vec<_> = parsed.iter().map(AsRef::as_ref).collect();
    elidex_style::resolve_styles(&mut page.dom, &sheets, Size::new(800., 600.));
    assert_eq!(parsed.len(), 2);
    let again = crate::screen_sheets(&mut page.dom, page.document, &registry);
    assert_eq!(again.len(), parsed.len());
    assert!(parsed
        .iter()
        .zip(&again)
        .all(|(a, b)| std::sync::Arc::ptr_eq(a, b)));
    let mut engine = elidex_css_anim::engine::AnimationEngine::new();
    engine.sync_stylesheets(&parsed, &elidex_css::media::MediaEnvironment::default());
    let frames = &engine.get_keyframes("pulse").unwrap().keyframes;
    assert_eq!(frames.len(), 2);
    assert!(frames.iter().all(|frame| frame
        .declarations
        .iter()
        .any(|decl| decl.property == "transform")));
    let inline = page.dom.find_by_id(page.document, "inline").unwrap();
    let style = page.dom.world().get::<&ComputedStyle>(inline).unwrap();
    assert_eq!(style.column_count, Some(3));
    assert_eq!(style.break_before.as_ref(), "page");
    assert!(!style.transform.is_empty());
    assert!(matches!(
        style.backgrounds().sizes.values()[0],
        elidex_plugin::background::BgSize::Cover
    ));
    let anim = page
        .dom
        .world()
        .get::<&elidex_css_anim::style::AnimStyle>(inline)
        .unwrap();
    assert_eq!(anim.animation_name, ["pulse"]);
    assert_eq!(anim.animation_duration, [3.0]);
    assert_eq!(anim.transition_duration, [2.0]);
    assert_eq!(
        anim.transition_property,
        [elidex_css_anim::style::TransitionProperty::Property(
            "opacity".into()
        )]
    );
    let mut failed = Vec::new();
    for (id, expected) in [
        ("inline", "local.png"),
        ("linked", "link.png"),
        ("short", "short.png"),
        ("external", "external.png"),
    ] {
        let node = page.dom.find_by_id(page.document, id).unwrap();
        let style = page.dom.world().get::<&ComputedStyle>(node).unwrap();
        if id == "short" {
            let repeat = &style.backgrounds().repeats.values()[0];
            assert_eq!(repeat.x, elidex_plugin::background::BgRepeatAxis::NoRepeat);
            assert_eq!(repeat.y, elidex_plugin::background::BgRepeatAxis::NoRepeat);
        }
        if id == "external" {
            assert_eq!(style.background_color, elidex_plugin::CssColor::WHITE);
        }
        let image = style.backgrounds().images.values().first();
        if !matches!(image, Some(BackgroundImage::Url(value)) if value.ends_with(expected)) {
            failed.push(format!("{id}: {image:?}"));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join(", "));
}

// Exercise the existing explicit fetch helper independently of pipeline wiring.
// The asynchronous resource owner and stylesheet-relative URLs belong to B3.
#[test]
fn loaded_author_backgrounds_share_a_decode_and_survive_failure() {
    use elidex_ecs::BackgroundImages;
    use std::sync::Arc;

    let url = Url::parse("https://example.test/page/index.html").unwrap();
    let image = url.join("shared.png").unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(1, 1)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let mut ok = response(&image, "image/png", "");
    ok.1.as_mut().unwrap().body = png.into_inner().into();
    let handle = NetworkHandle::mock_with_responses(vec![
        response(
            &url,
            "text/html",
            r#"<!doctype html>
        <style>div {background-image:url(shared.png)} #failed {background-image:url(missing.png)}</style>
        <div id="a"></div><div id="failed"></div><div id="b"></div>"#,
        ),
        ok,
    ]);
    let mut page = load(&url, &handle);
    let registry = std::sync::Arc::new(crate::create_css_property_registry());
    let parsed = crate::screen_sheets(&mut page.dom, page.document, &registry);
    let sheets: Vec<_> = parsed.iter().map(AsRef::as_ref).collect();
    elidex_style::resolve_styles(&mut page.dom, &sheets, Size::new(800., 600.));
    let _ = handle.drain_recorded_requests();
    let mut cache = std::collections::HashMap::new();
    elidex_navigation::loader::fetch_background_images(
        &mut page.dom,
        &page.url,
        &handle,
        &mut cache,
    );
    let requests = handle.drain_recorded_requests();
    assert_eq!(requests.iter().filter(|req| req.url == image).count(), 1);
    assert_eq!(requests.len(), 2);
    let layer = |id: &str| {
        let node = page.dom.find_by_id(page.document, id).unwrap();
        page.dom
            .world()
            .get::<&BackgroundImages>(node)
            .unwrap()
            .layers[0]
            .clone()
    };
    assert!(layer("failed").is_none());
    assert!(Arc::ptr_eq(&layer("a").unwrap(), &layer("b").unwrap()));
}
