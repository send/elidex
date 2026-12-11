use super::*;
use elidex_plugin::{AnimationEventInit, TransitionEventInit};

#[test]
fn keyframes_registered_in_animation_engine() {
    let result = build_pipeline_interactive(
        "<div>Hello</div>",
        "@keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } } div { display: block; }",
    );
    assert!(
        result.animation_engine.get_keyframes("fadeIn").is_some(),
        "fadeIn keyframes should be registered in the animation engine"
    );
}

#[test]
fn animation_properties_parsed_from_stylesheet() {
    // Verify that transition/animation properties are parsed from stylesheets
    // via the CssPropertyRegistry handler dispatch.
    let css = "div { animation-name: fadeIn; animation-duration: 1s; \
               transition-property: opacity; transition-duration: 0.3s; }";
    let registry = create_css_property_registry();
    let ss = elidex_css::parse_stylesheet_with_registry(
        css,
        elidex_css::Origin::Author,
        Some(&registry),
    );
    assert_eq!(ss.rules.len(), 1);
    let decl_props: Vec<&str> = ss.rules[0]
        .declarations
        .iter()
        .map(|d| d.property.as_str())
        .collect();
    assert!(
        decl_props.contains(&"animation-name"),
        "animation-name should be parsed, got: {decl_props:?}"
    );
    assert!(
        decl_props.contains(&"animation-duration"),
        "animation-duration should be parsed, got: {decl_props:?}"
    );
    assert!(
        decl_props.contains(&"transition-property"),
        "transition-property should be parsed, got: {decl_props:?}"
    );
    assert!(
        decl_props.contains(&"transition-duration"),
        "transition-duration should be parsed, got: {decl_props:?}"
    );
}

#[test]
fn anim_style_populated_from_css() {
    use elidex_css_anim::style::{AnimStyle, TransitionProperty};

    let result = build_pipeline_interactive(
        "<div id=\"animated\">Hello</div>",
        "div { transition: opacity 0.3s ease; }",
    );

    let entity = find_by_id(&result, "div", "animated").expect("should find div#animated");
    let anim_style = result
        .dom
        .world()
        .get::<&AnimStyle>(entity)
        .expect("AnimStyle should be attached");
    assert_eq!(
        anim_style.transition_property,
        vec![TransitionProperty::Property("opacity".into())]
    );
    assert!((anim_style.transition_duration[0] - 0.3).abs() < 1e-6);
}

#[test]
fn anim_style_not_attached_without_animation_props() {
    use elidex_css_anim::style::AnimStyle;

    let result = build_pipeline_interactive("<div id=\"plain\">Hello</div>", "div { color: red; }");

    let entity = find_by_id(&result, "div", "plain").expect("should find div#plain");
    let anim_result = result.dom.world().get::<&AnimStyle>(entity);
    assert!(
        anim_result.is_err(),
        "AnimStyle should not be attached when no animation/transition properties are set"
    );
}

#[test]
fn css_animation_auto_started_on_initial_render() {
    // Verify that CSS animations declared in the stylesheet are automatically
    // started in the animation engine on initial pipeline build.
    let html = r#"<div id="box">Hello</div>"#;
    let css = "@keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } } \
               div { animation-name: fadeIn; animation-duration: 1s; }";
    let result = build_pipeline_interactive(html, css);

    let entity = find_by_id(&result, "div", "box").expect("should find div#box");
    let entity_bits = entity.to_bits().get();
    let active = active_animations(&result, entity_bits);
    assert_eq!(
        active.len(),
        1,
        "Expected 1 active animation, got {}",
        active.len()
    );
    assert_eq!(active[0].name(), "fadeIn");
}

#[test]
fn css_animation_not_started_without_keyframes() {
    // animation-name references a non-existent @keyframes — should not start.
    let html = r#"<div id="box">Hello</div>"#;
    let css = "div { animation-name: nonexistent; animation-duration: 1s; }";
    let result = build_pipeline_interactive(html, css);

    let entity = find_by_id(&result, "div", "box").expect("should find div#box");
    let entity_bits = entity.to_bits().get();
    let active = active_animations(&result, entity_bits);
    assert_eq!(
        active.len(),
        0,
        "Should not start animation without @keyframes"
    );
}

#[test]
fn css_animation_none_ignored() {
    // animation-name: none should not start any animation.
    let html = r#"<div id="box">Hello</div>"#;
    let css = "@keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } } \
               div { animation-name: none; animation-duration: 1s; }";
    let result = build_pipeline_interactive(html, css);

    let entity = find_by_id(&result, "div", "box").expect("should find div#box");
    let entity_bits = entity.to_bits().get();
    let active = active_animations(&result, entity_bits);
    assert_eq!(active.len(), 0, "animation-name: none should not start");
}

#[test]
fn re_render_preserves_running_animations() {
    // Verify that re_render with no style changes keeps existing animations running.
    let html = r#"<div id="box">Hello</div>"#;
    let css = "@keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } } \
               div { animation-name: fadeIn; animation-duration: 1s; }";
    let mut result = build_pipeline_interactive(html, css);

    let entity = find_by_id(&result, "div", "box").expect("should find div#box");
    let entity_bits = entity.to_bits().get();
    assert_eq!(
        active_animations(&result, entity_bits).len(),
        1,
        "Should have 1 animation before re_render"
    );

    // Re-render with no DOM changes — animation should persist.
    re_render(&mut result);

    let active = active_animations(&result, entity_bits);
    assert_eq!(
        active.len(),
        1,
        "Animation should persist across re_render with no changes"
    );
    assert_eq!(active[0].name(), "fadeIn");
}

#[test]
fn re_render_registers_dynamically_added_keyframes() {
    // Regression: a `@keyframes foo` defined *after* the pipeline is built
    // (here via a `<style>` injected into the live DOM) plus an element that
    // gains `animation-name: foo` in the same turn must start the animation.
    // Before the fix, `re_render` re-collected the new stylesheet for style
    // resolution but left `result.animation_engine` with only the
    // construction-time keyframe set, so `sync_css_animations` skipped the new
    // name (`get_keyframes("foo").is_none()`). This drives the lowest layer that
    // exercises the `re_render` re-registration path: a direct DOM `<style>`
    // append followed by `re_render`.
    let html = r#"<div id="box">Hello</div>"#;
    let mut result = build_pipeline_interactive(html, "div { color: black; }");

    let entity = find_by_id(&result, "div", "box").expect("should find div#box");
    let entity_bits = entity.to_bits().get();

    // Precondition: the construction-time engine has never seen `foo`, and no
    // animation is running.
    assert!(
        result.animation_engine.get_keyframes("foo").is_none(),
        "foo keyframes must not exist before the dynamic <style> is added"
    );
    assert_eq!(
        active_animations(&result, entity_bits).len(),
        0,
        "no animation should run before the dynamic <style> is added"
    );

    // Inject a connected `<style>` defining both the `@keyframes` and the rule
    // that puts `animation-name: foo` on the element — the same turn.
    let parent = result
        .dom
        .query_by_tag("body")
        .into_iter()
        .next()
        .unwrap_or(result.document);
    let style = result
        .dom
        .create_element_ownerless_fixture("style", elidex_ecs::Attributes::default());
    let text = result.dom.create_text_ownerless_fixture(
        "@keyframes foo { from { opacity: 0; } to { opacity: 1; } } \
         #box { animation-name: foo; animation-duration: 1s; }",
    );
    assert!(result.dom.append_child(style, text));
    assert!(result.dom.append_child(parent, style));

    re_render(&mut result);

    // The re-collected sheet's keyframes are now in the engine, and the
    // animation started this frame.
    assert!(
        result.animation_engine.get_keyframes("foo").is_some(),
        "foo keyframes should be re-registered from the re-collected stylesheet"
    );
    let active = active_animations(&result, entity_bits);
    assert_eq!(
        active.len(),
        1,
        "the dynamically-added animation should have started, got {}",
        active.len()
    );
    assert_eq!(active[0].name(), "foo");
}

#[test]
fn re_render_does_not_duplicate_animations() {
    // Verify that re_render with unchanged CSS doesn't duplicate animations.
    // sync_css_animations should skip already-running names.
    let html = r#"<div id="box">Hello</div>"#;
    let css = "@keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } } \
               @keyframes slideUp { from { opacity: 0; } to { opacity: 1; } } \
               div { animation-name: fadeIn, slideUp; animation-duration: 1s, 2s; }";
    let mut result = build_pipeline_interactive(html, css);

    let entity = find_by_id(&result, "div", "box").expect("should find div#box");
    let entity_bits = entity.to_bits().get();
    assert_eq!(
        active_animations(&result, entity_bits).len(),
        2,
        "Should have 2 animations initially"
    );

    // Re-render multiple times — count should stay at 2.
    re_render(&mut result);
    assert_eq!(
        active_animations(&result, entity_bits).len(),
        2,
        "Should still have 2 animations after first re_render"
    );

    re_render(&mut result);
    assert_eq!(
        active_animations(&result, entity_bits).len(),
        2,
        "Should still have 2 animations after second re_render"
    );
}

#[test]
fn cancel_animations_by_name_selective() {
    // Test that cancel_animations_by_name only removes specified names.
    let html = r#"<div id="box">Hello</div>"#;
    let css = "@keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } } \
               @keyframes slideUp { from { opacity: 0; } to { opacity: 1; } } \
               div { animation-name: fadeIn, slideUp; animation-duration: 1s, 2s; }";
    let mut result = build_pipeline_interactive(html, css);
    result.tick_animations(0.0);

    let entity = find_by_id(&result, "div", "box").expect("should find div#box");
    let entity_bits = entity.to_bits().get();
    assert_eq!(active_animations(&result, entity_bits).len(), 2,);

    // Cancel only fadeIn — slideUp should remain.
    let mut to_cancel = std::collections::HashSet::new();
    to_cancel.insert("fadeIn");
    let events = result
        .dom
        .world()
        .get::<&mut elidex_css_anim::engine::ActiveAnimations>(entity)
        .unwrap()
        .cancel_animations_by_name(entity_bits, &to_cancel);
    assert_eq!(events.len(), 1, "Should emit 1 cancel event");

    let active = active_animations(&result, entity_bits);
    assert_eq!(active.len(), 1, "Should have 1 remaining animation");
    assert_eq!(active[0].name(), "slideUp");
}

#[test]
fn re_render_with_transitions_does_not_panic() {
    // Verify the full re_render pipeline (including transition detection
    // and animated value application) doesn't panic with transition CSS.
    let mut result = build_pipeline_interactive(
        "<div>Hello</div>",
        "div { opacity: 1; transition: opacity 0.5s linear; }",
    );

    // Re-render should succeed without panic.
    re_render(&mut result);
    // Just verify re_render completes successfully.
}

#[test]
fn transition_event_dispatched_to_js_listener() {
    let html = r#"<div id="box">test</div>
<script>
  var el = document.getElementById("box");
  el.addEventListener("transitionend", function(e) {
    console.log("te:" + e.propertyName + ":" + e.elapsedTime + ":" + e.pseudoElement);
  });
</script>"#;
    let css = "div { opacity: 1; transition: opacity 0.3s linear; }";
    let mut result = build_pipeline_interactive(html, css);

    let div = find_by_id(&result, "div", "box").unwrap();

    // Dispatch a synthetic transitionend event.
    let mut event = DispatchEvent::new_composed("transitionend", div);
    event.cancelable = false;
    event.payload = EventPayload::Transition(TransitionEventInit {
        property_name: "opacity".into(),
        elapsed_time: 0.3,
        pseudo_element: String::new(),
    });
    result.dispatch_event(&mut event);

    let messages = result.runtime.vm().console_messages();
    assert!(
        messages.iter().any(|m| m.1.starts_with("te:opacity:0.3")),
        "Expected transitionend with propertyName=opacity, got: {messages:?}"
    );
}

#[test]
fn animation_event_dispatched_to_js_listener() {
    let html = r#"<div id="box">test</div>
<script>
  var el = document.getElementById("box");
  el.addEventListener("animationend", function(e) {
    console.log("ae:" + e.animationName + ":" + e.elapsedTime + ":" + e.pseudoElement);
  });
</script>"#;
    let css = "div { opacity: 1; }";
    let mut result = build_pipeline_interactive(html, css);

    let div = find_by_id(&result, "div", "box").unwrap();

    // Dispatch a synthetic animationend event.
    let mut event = DispatchEvent::new_composed("animationend", div);
    event.cancelable = false;
    event.payload = EventPayload::Animation(AnimationEventInit {
        animation_name: "fadeIn".into(),
        elapsed_time: 1.0,
        pseudo_element: String::new(),
    });
    result.dispatch_event(&mut event);

    let messages = result.runtime.vm().console_messages();
    assert!(
        messages.iter().any(|m| m.1.starts_with("ae:fadeIn:1:")),
        "Expected animationend with animationName=fadeIn, got: {messages:?}"
    );
}

fn active_animations(
    result: &PipelineResult,
    bits: u64,
) -> Vec<elidex_css_anim::instance::AnimationInstance> {
    let entity = elidex_ecs::Entity::from_bits(bits).unwrap();
    result
        .dom
        .world()
        .get::<&elidex_css_anim::engine::ActiveAnimations>(entity)
        .ok()
        .map_or_else(Vec::new, |t| t.active_animations().to_vec())
}

#[test]
fn css_sync_queues_animation_cancel_until_the_document_event_phase() {
    let mut pipeline = build_pipeline_interactive(
        "<div id='target' class='on'></div>",
        "@keyframes z {to {opacity:0.5}} .on {animation:z 1s linear}",
    );
    let target = find_by_id(&pipeline, "div", "target").unwrap();
    let script = pipeline.eval_script("var t=document.getElementById('target'); t.addEventListener('animationcancel',()=>t.setAttribute('cancelled','yes'));");
    assert!(script.error.is_none());
    pipeline.dom.remove_attribute(target, "class");
    re_render(&mut pipeline);
    assert_eq!(pipeline.dom.get_attribute(target, "cancelled"), None);
}
