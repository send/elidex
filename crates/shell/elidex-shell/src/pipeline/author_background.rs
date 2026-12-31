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
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
            checked_cors: None,
        }),
    )
}

fn load(url: &Url, handle: &NetworkHandle) -> LoadedDocument {
    let accepted = receive_document(url, None, handle)
        .and_then(|response| response.accept(Embedding::TopLevel))
        .unwrap()
        .expect("a document");
    let origin = elidex_plugin::SecurityOrigin::from_url(accepted.url());
    publish_document(
        accepted,
        handle,
        SandboxingFlagSet::unsandboxed(),
        &origin,
        elidex_navigation::AsyncScriptFetch::BeforePublication,
    )
}

fn check_owner_viewport(
    page: &mut LoadedDocument,
    parsed: &[elidex_style::sheets::OwnerSheet],
) -> elidex_css::media::MediaEnvironment {
    let viewport = Size::new(800., 600.);
    let media = elidex_css::media::MediaEnvironment::for_viewport(
        viewport,
        elidex_css::media::Medium::Screen,
    );
    crate::screen_cascade(
        &mut page.dom,
        parsed,
        None,
        viewport,
        media,
        elidex_plugin::EngineMode::BrowserCompat,
    );
    assert_eq!(parsed.len(), 4);
    for id in ["outer", "inner"] {
        let node = page.dom.find_by_id(page.document, id).unwrap();
        assert_eq!(
            page.dom
                .world()
                .get::<&ComputedStyle>(node)
                .unwrap()
                .column_count,
            None,
            "{id}"
        );
    }
    media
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
        <style media="(min-width:900px)">#outer { column-count: 9 }</style>
        <style>@media (min-width:900px) { #inner { column-count: 9 } }</style>
        <div id="outer"></div><div id="inner"></div>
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
    let media = check_owner_viewport(&mut page, &parsed);
    let again = crate::screen_sheets(&mut page.dom, page.document, &registry);
    assert_eq!(again.len(), parsed.len());
    assert!(parsed
        .iter()
        .zip(&again)
        .all(|(a, b)| std::sync::Arc::ptr_eq(&a.parsed, &b.parsed)));
    let mut engine = elidex_css_anim::engine::AnimationEngine::new();
    crate::animation::sync_animation_sheets(&mut engine, &parsed, &media);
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
    assert_eq!(anim.animation_name, [Some("pulse".into())]);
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

#[test]
fn parsed_images_share_a_decode_and_survive_failure() {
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
        <img id="a" src="shared.png"><img id="failed" src="missing.png"><img id="b" src="./shared.png">"#,
        ),
        ok,
    ]);
    let page = load(&url, &handle);
    let requests = handle.drain_recorded_requests();
    assert_eq!(requests.iter().filter(|req| req.url == image).count(), 1);
    assert_eq!(requests.len(), 3);
    let pixels = |id: &str| {
        let node = page.dom.find_by_id(page.document, id).unwrap();
        page.dom.image_for_paint(node).map(|image| image.pixels)
    };
    assert!(pixels("failed").is_none());
    assert_eq!(pixels("a").unwrap().id(), pixels("b").unwrap().id());
}

#[test]
fn stylesheet_events_precede_window_load_and_skip_obsolete_links() {
    let url = Url::parse("https://example.test/index.html").unwrap();
    let html = r#"<!doctype html>
        <body>
        <link id="ok" rel="stylesheet" href="ok.css" media="print"
          onload="this.media='all'; record(this,event); document.getElementById('later').remove()">
        <link id="bad" rel="stylesheet" href="bad.css" onerror="record(this,event)">
        <link id="later" rel="stylesheet" href="later.css">
        <link id="gone" rel="stylesheet" href="gone.css">
        <link id="changed" rel="stylesheet" href="changed.css">
        <link id="disabled" rel="stylesheet" href="disabled.css" disabled>
        <link id="alt" rel="stylesheet" title="theme" href="theme.css">
        <link rel="stylesheet" href="http://[">
        <svg><link id="s" rel="stylesheet" href="svg.css"/></svg>
        <link id="toggle" rel="stylesheet" href="toggle.css">
        <link rel="stylesheet" href="">
        <link rel="stylesheet">
        <link rel="other" href="other.css">
        <div id="out"></div>
        <script>
          var trace = '';
          function record(link, e) {
            if (!e.isTrusted || e.target !== link || e.bubbles || e.cancelable) trace += 'flags';
            trace += link.id + ':' + e.type + ':' + !!link.sheet + ';';
          }
          var links = document.querySelectorAll('link');
          for (var i = 0; i < links.length; ++i) {
            links[i].addEventListener('load', function() {
              trace += this.id + ':listener-load;';
              queueMicrotask(function() { trace += 'micro;'; });
            });
            links[i].addEventListener('error', function() {
              trace += this.id + ':listener-error;';
            });
          }
          document.getElementById('disabled').removeAttribute('disabled');
          document.getElementById('alt').setAttribute('rel', 'Alternate stylesheet');
          document.getElementById('toggle').setAttribute('disabled', '');
          document.getElementById('gone').remove();
          document.getElementById('changed').setAttribute('href', 'new.css');
          window.addEventListener('load', function() {
            trace += document.getElementById('ok').getAttribute('media');
            document.getElementById('out').setAttribute('data-trace', trace);
          });
        </script>"#;
    let handle = NetworkHandle::mock_with_responses(vec![
        response(&url, "text/html", html),
        response(
            &url.join("ok.css").unwrap(),
            "text/css",
            r#"link[media="all"] ~ #out { column-count: 7 }"#,
        ),
        (url.join("bad.css").unwrap(), Err("offline".into())),
        response(&url.join("later.css").unwrap(), "text/css", ""),
        response(&url.join("gone.css").unwrap(), "text/css", ""),
        response(&url.join("changed.css").unwrap(), "text/css", ""),
        response(&url.join("disabled.css").unwrap(), "text/css", ""),
        response(&url.join("theme.css").unwrap(), "text/css", ""),
        response(&url.join("svg.css").unwrap(), "text/css", ""),
        response(&url.join("toggle.css").unwrap(), "text/css", ""),
    ]);
    let mut page = crate::build_pipeline_from_loaded(
        load(&url, &handle),
        std::rc::Rc::new(handle),
        std::sync::Arc::clone(elidex_text::FontDatabase::system()),
        None,
        None,
        Size::new(800., 600.),
        crate::ipc::DeviceFacts::default(),
        None,
        None,
    );
    page.run_initial_scripts();
    crate::finish_static_tasks(&mut page);
    let out = page.dom.find_by_id(page.document, "out").unwrap();
    let attrs = page
        .dom
        .world()
        .get::<&elidex_ecs::Attributes>(out)
        .unwrap();
    assert_eq!(
        attrs.get("data-trace").and_then(|value| value.as_scalar()),
        Some("ok:load:true;ok:listener-load;micro;bad:error:false;bad:listener-error;all")
    );
    let style = page.dom.world().get::<&ComputedStyle>(out).unwrap();
    assert_eq!(style.column_count, Some(7));
}

// HTML §4.2.4.1: media selects where the linked resource applies.
#[test]
fn print_link_applies_on_screen_only_after_load_changes_media() {
    use elidex_plugin::CssColor;

    let url = Url::parse("https://example.test/index.html").unwrap();
    let changed = url.join("changed.css").unwrap();
    let control = url.join("control.css").unwrap();
    let html = r#"<!doctype html>
        <link id="switch" rel="stylesheet" href="changed.css" media="print"
              onload="sample('before'); this.media='all'; sample('after')">
        <link id="keep" rel="stylesheet" href="control.css" media="print"
              onload="sample('keep')">
        <div id="target"></div><div id="control"></div>
        <div id="clear"></div><div id="white" style="background-color:white"></div>
        <script>
          var link = document.getElementById('switch');
          var keep = document.getElementById('keep');
          var sheet = link.sheet, rule = sheet.cssRules[0], other = keep.sheet;
          var trace = '';
          function background(id) {
            return getComputedStyle(document.getElementById(id)).backgroundColor;
          }
          function sample(stage) {
            if (sheet !== link.sheet || rule !== sheet.cssRules[0] ||
                sheet.cssRules.length !== 1 || keep.sheet !== other ||
                other.cssRules.length !== 1) trace += 'sheet changed';
            if (background('clear') === background('white')) trace += 'bad reference';
            if (keep.media !== 'print' || background('control') !== background('clear'))
              trace += 'control applied';
            trace += stage + ':' + link.media;
            // Already styled elements may return their old color until the next update.
            if (stage === 'script' || stage === 'before')
              trace += background('target') === background('clear') ? ':clear' : ':applied';
            trace += ';';
          }
          sample('script');
          window.addEventListener('load', function() {
            sample('window');
            link.setAttribute('data-trace', trace);
          });
        </script>"#;
    let handle = std::rc::Rc::new(NetworkHandle::mock_with_responses(vec![
        response(&url, "text/html", html),
        response(&changed, "text/css", "#target { background-color: white }"),
        response(&control, "text/css", "#control { background-color: white }"),
    ]));
    let mut page = crate::build_pipeline_from_loaded(
        load(&url, &handle),
        std::rc::Rc::clone(&handle),
        std::sync::Arc::clone(elidex_text::FontDatabase::system()),
        None,
        None,
        Size::new(800., 600.),
        crate::ipc::DeviceFacts::default(),
        None,
        None,
    );
    page.run_initial_scripts();
    let link = page.dom.find_by_id(page.document, "switch").unwrap();
    let trace = |page: &crate::PipelineResult| {
        page.dom
            .world()
            .get::<&elidex_ecs::Attributes>(link)
            .unwrap()
            .get("data-trace")
            .cloned()
    };
    // The Window load listener records the trace in the queued completion task.
    assert!(trace(&page).is_none());
    assert!(page.run_queued_tasks());
    let requests = handle.drain_recorded_requests();
    for css in [changed, control] {
        assert_eq!(requests.iter().filter(|req| req.url == css).count(), 1);
    }
    assert_eq!(
        trace(&page).as_ref().and_then(|v| v.as_scalar()),
        Some(concat!(
            "script:print:clear;before:print:clear;after:all;",
            "keep:all;window:all;"
        ))
    );
    for (id, expected) in [
        ("target", CssColor::WHITE),
        ("control", CssColor::TRANSPARENT),
    ] {
        let node = page.dom.find_by_id(page.document, id).unwrap();
        let style = page.dom.world().get::<&ComputedStyle>(node).unwrap();
        assert_eq!(style.background_color, expected, "{id}");
    }
}
