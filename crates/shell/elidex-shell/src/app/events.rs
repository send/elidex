//! Mouse and keyboard event handling.

use elidex_ecs::{ElementNameQuery, Entity, MAX_ANCESTOR_DEPTH};
use elidex_plugin::{EventPayload, KeyboardEventInit, MouseEventInit};
use elidex_script_session::DispatchEvent;

use super::{winit_button_to_dom, App};
use crate::content::user_activation::is_activation_triggering;
use crate::ipc::ModifierState;
use crate::shortcuts::{browser_shortcut, BrowserShortcut};

impl App {
    /// Handle a mouse click event.
    ///
    /// Simplification: mousedown, mouseup, and click/auxclick are all
    /// dispatched synchronously on button press. Per DOM spec, mouseup
    /// should fire on button *release* (which may target a different
    /// element if the cursor moved), and click should only fire if
    /// press and release hit the same element.
    pub(super) fn handle_click(&mut self, button: winit::event::MouseButton) {
        // Dispatch events and re-render. Capture values needed after the
        // mutable borrow of `self.interactive` is released.
        let (button_num, click_prevented, hit) = {
            let Some(interactive) = &mut self.interactive else {
                return;
            };
            let Some(cursor) = interactive.cursor_pos else {
                return;
            };
            let content_pos =
                cursor.to_f32() - elidex_plugin::Vector::y_only(crate::chrome::CHROME_HEIGHT);
            if content_pos.y < 0.0 {
                return; // Click is within the chrome bar.
            }

            let pipeline = &mut interactive.pipeline;
            let Some(hit) = pipeline.hit_test(content_pos) else {
                return;
            };
            let hit_entity = hit.target.entity();

            pipeline.notify_user_activation();

            // Update focus through the shared reconciler — the canonical
            // `ElementState::FOCUS` bit is the single source of truth, so the
            // legacy single-thread path runs the same focusing steps (incl.
            // focus/blur event dispatch) as the content thread, not a separate
            // inline bit-write.
            crate::content::focus::set_focus(pipeline, hit_entity);

            let button_num = winit_button_to_dom(button);

            let mods = interactive.modifiers.state();
            let mouse_init = MouseEventInit {
                client_x: cursor.x,
                client_y: cursor.y,
                button: i16::from(button_num),
                alt_key: mods.alt_key(),
                ctrl_key: mods.control_key(),
                meta_key: mods.super_key(),
                shift_key: mods.shift_key(),
                ..Default::default()
            };

            // Dispatch mousedown, mouseup, and click/auxclick.
            // DOM spec: click fires only for the primary button (button 0);
            // auxclick fires for non-primary buttons (UI Events §3.5).
            let event_types: &[&str] = if button_num == 0 {
                &["mousedown", "mouseup", "click"]
            } else {
                &["mousedown", "mouseup", "auxclick"]
            };
            let mut click_prevented = false;
            for event_type in event_types {
                let mut event = DispatchEvent::new_composed(*event_type, hit_entity);
                // UI Events §3.5: auxclick is not cancelable.
                if *event_type == "auxclick" {
                    event.cancelable = false;
                }
                if *event_type == "click" {
                    elidex_form::click_dirties_checkedness(&mut pipeline.dom, hit_entity);
                }
                event.payload = EventPayload::Mouse(mouse_init.clone());
                let prevented = pipeline.dispatch_event(&mut event);
                if *event_type == "click" {
                    click_prevented = prevented;
                }
            }

            // Re-render after event handling.
            crate::re_render(pipeline);

            (button_num, click_prevented, pipeline.scoped(hit_entity))
        };

        // Drain this turn's staged navigation / history intents (Phase 1 in-task,
        // then Phase 2's deferred traversal apply — `DrainCoordinator::drain_same_turn`).
        //
        // `suppress_default` is the ONE shared default-suppression signal, computed
        // once by the coordinator at the END of Phase 1 as "an own-context effect
        // happened this turn OR a `Traversal` step is pending/in flight". Read the
        // field rather than re-deriving the queue query (One-issue-one-way with the
        // content shell's click path). Note the app-mode subtlety: `drain_same_turn`
        // has ALSO already applied the traversal by the time this reads the outcome,
        // but the field's value was fixed while the traversal was still
        // enqueued-but-unapplied — identical semantics in both shells. A no-op
        // `go(999)` never enqueues a `Traversal` step (§7.4.3 step 4.4 peek-classify),
        // so it does not over-suppress a legitimate link default.
        if self.process_pending_navigation().suppress_default {
            return;
        }

        // Link navigation: if click was not prevented, check for <a href>.
        if button_num == 0 && !click_prevented {
            // The drain can have replaced the document.
            let nav_target = {
                let Some(interactive) = &self.interactive else {
                    return;
                };
                let pipeline = &interactive.pipeline;
                pipeline
                    .resolve(hit)
                    .and_then(|hit| find_link_ancestor(&pipeline.dom, hit))
                    .and_then(|href| {
                        super::navigation::parse_nav_url(&pipeline.url_environment(), &href)
                            .filter(super::navigation::nav_scheme_allowed)
                    })
            };
            if let Some(target_url) = nav_target {
                self.navigate_to(&target_url);
            }
        }
    }

    /// Handle a keyboard event.
    pub(super) fn handle_keyboard(&mut self, event_type: &str, init: KeyboardEventInit) {
        let Some(interactive) = &mut self.interactive else {
            return;
        };
        let pipeline = &mut interactive.pipeline;

        let mods = ModifierState {
            alt: init.alt_key,
            ctrl: init.ctrl_key,
            meta: init.meta_key,
            shift: init.shift_key,
        };
        let reserved = browser_shortcut(&init.key, mods).is_some_and(BrowserShortcut::is_history);
        if is_activation_triggering(event_type, &init.key, reserved) {
            pipeline.notify_user_activation();
        }

        let key = pipeline.dispatch_key_event(event_type, init);
        if !key.answer.dispatched() {
            return;
        }

        crate::re_render(pipeline);

        // Drain this turn's staged navigation / history intents. Called for effect
        // only: a keyboard turn has no caller-owned default action to suppress, so
        // the `DrainOutcome` is ignored (unlike the click path above).
        self.process_pending_navigation();
    }
}

/// Find the nearest `<a href="...">` ancestor of an entity (including itself).
///
/// Depth-limited to [`MAX_ANCESTOR_DEPTH`] to guard against cycles (consistent with
/// `build_propagation_path` and other tree walkers in the codebase).
pub(crate) fn find_link_ancestor(dom: &elidex_ecs::EcsDom, entity: Entity) -> Option<String> {
    find_link_ancestor_with_target(dom, entity).map(|(href, _)| href)
}

/// Find the nearest `<a href="...">` ancestor of HTML or SVG, returning both the
/// `href` and the optional `target` attribute value.
///
/// Returns `Some((href, target))` where `target` is `None` when not specified.
///
/// An empty `href` of HTML makes a hyperlink too (HTML §4.6.2), to the empty reference.
/// An SVG `a` with one is passed over.
pub(crate) fn find_link_ancestor_with_target(
    dom: &elidex_ecs::EcsDom,
    entity: Entity,
) -> Option<(String, Option<elidex_plugin::DomString>)> {
    let mut current = Some(entity);
    let mut depth = 0;
    while let Some(e) = current {
        if depth > MAX_ANCESTOR_DEPTH {
            break;
        }
        let is = |query| dom.matches_element_name(e, query);
        let html = is(ElementNameQuery::Html("a"));
        if html || is(ElementNameQuery::Svg("a")) {
            let href = dom.href_reference(e);
            if let Some(href) = href.filter(|href| html || !href.is_empty()) {
                let target = dom.get_attribute(e, "target");
                return Some((href.to_scalar().into_owned(), target));
            }
        }
        current = dom.get_parent(e);
        depth += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::find_link_ancestor;

    #[test]
    fn svg_link_is_followed_by_href_before_xlink_href() {
        for (attributes, expected) in [
            ("href=a", Some("a")),
            ("xlink:href=b", Some("b")),
            ("xlink:href=b href=a", Some("a")),
            ("href='' xlink:href=b", None),
        ] {
            let body = format!("<svg><a {attributes}><g></g></a></svg>");
            for html in [
                format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>"),
                body.clone(),
            ] {
                let dom = elidex_html_parser::parse_progressive_str(
                    elidex_html_parser::ParseDocumentOptions::PAGE,
                    &html,
                )
                .dom;
                let inner = dom.query_by_tag("g")[0];
                let found = find_link_ancestor(&dom, inner);
                assert_eq!(found.as_deref(), expected, "{html}");
            }
        }
    }

    #[test]
    fn an_element_named_a_of_mathml_is_no_link() {
        let html = "<a href=outer><math><a href=inner><mi></mi></a></math></a>";
        let dom = elidex_html_parser::parse_progressive_str(
            elidex_html_parser::ParseDocumentOptions::PAGE,
            html,
        )
        .dom;
        let inner = dom.query_by_tag("mi")[0];
        assert_eq!(find_link_ancestor(&dom, inner).as_deref(), Some("outer"));
    }

    #[test]
    fn html_link_with_an_empty_href_is_a_link() {
        for (html, expected) in [
            ("<a href=''><i></i></a>", Some("")),
            ("<a href><i></i></a>", Some("")),
            ("<a><i></i></a>", None),
        ] {
            let dom = elidex_html_parser::parse_progressive_str(
                elidex_html_parser::ParseDocumentOptions::PAGE,
                html,
            )
            .dom;
            let found = find_link_ancestor(&dom, dom.query_by_tag("i")[0]);
            assert_eq!(found.as_deref(), expected, "{html}");
        }
    }

    #[test]
    fn html_link_is_not_followed_by_xlink_href() {
        let dom = elidex_html_parser::parse_progressive_str(
            elidex_html_parser::ParseDocumentOptions::PAGE,
            "<a xlink:href=b><i></i></a>",
        )
        .dom;
        assert_eq!(find_link_ancestor(&dom, dom.query_by_tag("i")[0]), None);
    }
}
