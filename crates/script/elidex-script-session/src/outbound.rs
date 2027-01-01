//! What a document asks of the owner of its navigable: the navigation of a script or of a
//! form, and the windows it opens.
//!
//! The requests are facts of the document that issued them, so they are a component of
//! that Document entity. They are appended while it runs; the owner takes each kind in the
//! phase of its turn that performs it.

use elidex_ecs::{EcsDom, Entity};

use crate::{NavigationRequest, WindowOpenIntent};

/// The most opens that wait on one document. The count covers popups and named targets
/// together, so it bounds the windows that one turn can ask for.
const MAX_PENDING_WINDOW_OPENS: usize = 1024;

/// One request of a document to the owner of its navigable.
#[derive(Clone, Debug)]
pub enum OutboundRequest {
    /// A navigation by `location`, or by `window.open` to the document's own navigable.
    Script(NavigationRequest),
    /// A `window.open` that creates a navigable or looks one up by name.
    Open(WindowOpenIntent),
    /// The navigation of a submitted form (HTML §4.10.22.3 steps 24 to 26).
    Form(FormNavigation),
}

/// What a submission asks for, decided when the form is submitted. `post` is `None` for a
/// GET, whose entries are in the URL.
#[derive(Clone, Debug)]
pub struct FormNavigation {
    pub navigation: NavigationRequest,
    pub post: Option<PostBody>,
}

/// The body of a POST, and its `Content-Type`.
#[derive(Clone, Debug)]
pub struct PostBody {
    pub content_type: &'static str,
    pub bytes: Vec<u8>,
}

/// The requests that wait on a Document, in the order in which they were issued.
///
/// The component holds at most one [`OutboundRequest::Script`], and a bounded number of
/// [`OutboundRequest::Open`].
#[derive(Debug, Default)]
pub struct OutboundRequests(Vec<OutboundRequest>);

/// Append `request` to the requests of `document`.
///
/// A `Script` takes the place of the earlier one and is the last request of the list: of
/// two navigations by script the later wins. An `Open` beyond the bound is dropped; the
/// earlier ones stay, because each is an effect of its own.
pub fn append_request(dom: &mut EcsDom, document: Entity, request: OutboundRequest) {
    if let Ok(mut requests) = dom.world_mut().get::<&mut OutboundRequests>(document) {
        requests.append(request);
        return;
    }
    let requests = OutboundRequests(vec![request]);
    let inserted = dom.world_mut().insert_one(document, requests);
    debug_assert!(inserted.is_ok(), "the document of a request exists");
}

/// Take the navigation that script asked for. The other requests keep their order.
#[must_use]
pub fn take_script_request(dom: &mut EcsDom, document: Entity) -> Option<NavigationRequest> {
    let mut requests = dom
        .world_mut()
        .get::<&mut OutboundRequests>(document)
        .ok()?;
    let at = requests.0.iter().position(OutboundRequest::is_script)?;
    match requests.0.remove(at) {
        OutboundRequest::Script(navigation) => Some(navigation),
        OutboundRequest::Open(_) | OutboundRequest::Form(_) => None,
    }
}

/// Take the first navigation of a form. The other requests keep their order. Who submits
/// a form takes its request at once, so none is left for a later phase.
#[must_use]
pub fn take_form_request(dom: &mut EcsDom, document: Entity) -> Option<FormNavigation> {
    let mut requests = dom
        .world_mut()
        .get::<&mut OutboundRequests>(document)
        .ok()?;
    let is_form = |request: &OutboundRequest| matches!(request, OutboundRequest::Form(_));
    let at = requests.0.iter().position(is_form)?;
    match requests.0.remove(at) {
        OutboundRequest::Form(form) => Some(form),
        OutboundRequest::Script(_) | OutboundRequest::Open(_) => None,
    }
}

/// Take the opens, in the order of the calls. The other requests keep their order.
#[must_use]
pub fn take_window_opens(dom: &mut EcsDom, document: Entity) -> Vec<WindowOpenIntent> {
    let Ok(mut requests) = dom.world_mut().get::<&mut OutboundRequests>(document) else {
        return Vec::new();
    };
    let opens = requests.0.extract_if(.., |request| request.is_open());
    opens
        .filter_map(|request| match request {
            OutboundRequest::Open(open) => Some(open),
            OutboundRequest::Script(_) | OutboundRequest::Form(_) => None,
        })
        .collect()
}

/// Whether a request of any kind waits on `document`.
#[must_use]
pub fn has_outbound_requests(dom: &EcsDom, document: Entity) -> bool {
    dom.world()
        .get::<&OutboundRequests>(document)
        .is_ok_and(|requests| !requests.0.is_empty())
}

impl OutboundRequest {
    fn is_script(&self) -> bool {
        matches!(self, Self::Script(_))
    }

    fn is_open(&self) -> bool {
        matches!(self, Self::Open(_))
    }
}

impl OutboundRequests {
    fn append(&mut self, request: OutboundRequest) {
        if request.is_script() {
            self.0.retain(|earlier| !earlier.is_script());
        } else if request.is_open() && self.opens_are_at_the_bound() {
            return;
        }
        self.0.push(request);
    }

    /// A list shorter than the bound cannot have that many opens, so they are counted only
    /// from there on.
    fn opens_are_at_the_bound(&self) -> bool {
        self.0.len() >= MAX_PENDING_WINDOW_OPENS
            && self.0.iter().filter(|request| request.is_open()).count() >= MAX_PENDING_WINDOW_OPENS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NamedFrameNavigation, NavigationType, OpenTabRequest};

    fn document() -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        (dom, document)
    }

    fn navigation(path: &str) -> NavigationRequest {
        let document_url = url::Url::parse("https://example.com/").unwrap();
        NavigationRequest {
            url: document_url.join(path).unwrap().to_string(),
            document_url,
            nav_type: NavigationType::Push,
        }
    }

    fn script(path: &str) -> OutboundRequest {
        OutboundRequest::Script(navigation(path))
    }

    fn form(path: &str) -> OutboundRequest {
        OutboundRequest::Form(FormNavigation {
            navigation: navigation(path),
            post: None,
        })
    }

    fn popup(name: &str) -> OutboundRequest {
        OutboundRequest::Open(WindowOpenIntent::Popup(OpenTabRequest {
            url: format!("https://example.com/{name}"),
        }))
    }

    fn named(name: &str) -> OutboundRequest {
        OutboundRequest::Open(WindowOpenIntent::NamedFrame(NamedFrameNavigation {
            name: name.to_owned(),
            url: None,
            aux_nav_allowed: true,
        }))
    }

    /// The kind and the last part of each waiting request, in the order of the list.
    fn waiting(dom: &EcsDom, document: Entity) -> Vec<String> {
        let last = |url: &str| url.rsplit('/').next().unwrap().to_owned();
        let requests = dom.world().get::<&OutboundRequests>(document).unwrap();
        let describe = |request: &OutboundRequest| match request {
            OutboundRequest::Script(navigation) => format!("script {}", last(&navigation.url)),
            OutboundRequest::Open(open) => describe_open(open),
            OutboundRequest::Form(form) => format!("form {}", last(&form.navigation.url)),
        };
        requests.0.iter().map(describe).collect()
    }

    fn describe_open(open: &WindowOpenIntent) -> String {
        match open {
            WindowOpenIntent::Popup(tab) => {
                format!("popup {}", tab.url.rsplit('/').next().unwrap())
            }
            WindowOpenIntent::NamedFrame(frame) => format!("named {}", frame.name),
        }
    }

    fn append_all(
        dom: &mut EcsDom,
        document: Entity,
        requests: impl IntoIterator<Item = OutboundRequest>,
    ) {
        for request in requests {
            append_request(dom, document, request);
        }
    }

    #[test]
    fn the_last_script_navigation_is_taken_once() {
        let (mut dom, document) = document();
        append_all(&mut dom, document, [script("a"), script("b")]);
        let taken = take_script_request(&mut dom, document).expect("a navigation");
        assert_eq!(taken.url, "https://example.com/b");
        assert!(take_script_request(&mut dom, document).is_none());
    }

    #[test]
    fn a_second_script_navigation_goes_behind_the_requests_between() {
        let (mut dom, document) = document();
        let requests = [script("a"), popup("b"), named("c"), popup("d"), script("e")];
        append_all(&mut dom, document, requests);
        assert_eq!(
            waiting(&dom, document),
            ["popup b", "named c", "popup d", "script e"]
        );
    }

    #[test]
    fn opens_are_taken_in_call_order_and_leave_the_script_navigation() {
        let (mut dom, document) = document();
        let requests = [popup("a"), script("b"), named("c"), popup("d")];
        append_all(&mut dom, document, requests);
        let opens = take_window_opens(&mut dom, document);
        let opens: Vec<_> = opens.iter().map(describe_open).collect();
        assert_eq!(opens, ["popup a", "named c", "popup d"]);
        assert_eq!(waiting(&dom, document), ["script b"]);
        assert!(take_window_opens(&mut dom, document).is_empty());
    }

    #[test]
    fn the_script_navigation_is_taken_from_between_the_opens() {
        let (mut dom, document) = document();
        let requests = [popup("a"), script("b"), named("c"), popup("d")];
        append_all(&mut dom, document, requests);
        assert!(take_script_request(&mut dom, document).is_some());
        assert_eq!(waiting(&dom, document), ["popup a", "named c", "popup d"]);
    }

    #[test]
    fn a_form_navigation_is_taken_from_between_the_others() {
        let (mut dom, document) = document();
        assert!(take_form_request(&mut dom, document).is_none());
        let requests = [popup("a"), form("b"), script("c"), form("d"), named("e")];
        append_all(&mut dom, document, requests);
        let taken = take_form_request(&mut dom, document).expect("a form");
        assert_eq!(taken.navigation.url, "https://example.com/b");
        assert_eq!(
            waiting(&dom, document),
            ["popup a", "script c", "form d", "named e"]
        );
        assert!(take_form_request(&mut dom, document).is_some());
        assert!(take_form_request(&mut dom, document).is_none());
        assert_eq!(waiting(&dom, document), ["popup a", "script c", "named e"]);
    }

    #[test]
    fn the_other_takes_and_a_script_navigation_leave_the_form_navigation() {
        let (mut dom, document) = document();
        let requests = [script("a"), form("b"), popup("c"), script("d")];
        append_all(&mut dom, document, requests);
        assert_eq!(waiting(&dom, document), ["form b", "popup c", "script d"]);
        assert_eq!(take_window_opens(&mut dom, document).len(), 1);
        assert!(take_script_request(&mut dom, document).is_some());
        assert!(take_script_request(&mut dom, document).is_none());
        assert_eq!(waiting(&dom, document), ["form b"]);
    }

    #[test]
    fn the_bound_drops_the_new_open_and_counts_only_opens() {
        for (before, kept) in [
            (vec![], vec![]),
            (vec![script("a")], vec!["script a"]),
            (vec![form("a")], vec!["form a"]),
            (vec![form("a"), script("b")], vec!["form a", "script b"]),
            (vec![form("a"), form("b")], vec!["form a", "form b"]),
        ] {
            let (mut dom, document) = document();
            append_all(&mut dom, document, before);
            for n in 0..=MAX_PENDING_WINDOW_OPENS {
                // Both kinds of open share the one bound.
                let name = n.to_string();
                let open = if n % 2 == 0 {
                    popup(&name)
                } else {
                    named(&name)
                };
                append_request(&mut dom, document, open);
            }
            let opens = take_window_opens(&mut dom, document);
            assert_eq!(opens.len(), MAX_PENDING_WINDOW_OPENS, "{kept:?}");
            assert_eq!(describe_open(&opens[0]), "popup 0");
            assert_eq!(describe_open(opens.last().unwrap()), "named 1023");
            assert_eq!(waiting(&dom, document), kept);
        }
    }

    #[test]
    fn a_navigation_is_appended_when_the_opens_are_at_the_bound() {
        let (mut dom, document) = document();
        for n in 0..=MAX_PENDING_WINDOW_OPENS {
            append_request(&mut dom, document, popup(&n.to_string()));
        }
        append_all(&mut dom, document, [script("last"), form("last")]);
        assert!(take_script_request(&mut dom, document).is_some());
        assert!(take_form_request(&mut dom, document).is_some());
        assert_eq!(
            take_window_opens(&mut dom, document).len(),
            MAX_PENDING_WINDOW_OPENS
        );
    }

    #[test]
    fn the_question_is_true_for_each_kind_and_false_after_its_take() {
        let (mut dom, document) = document();
        assert!(!has_outbound_requests(&dom, document));

        append_request(&mut dom, document, script("a"));
        assert!(has_outbound_requests(&dom, document));
        assert!(
            has_outbound_requests(&dom, document),
            "asking takes nothing"
        );
        assert!(take_script_request(&mut dom, document).is_some());
        assert!(!has_outbound_requests(&dom, document));

        for open in [popup("b"), named("c")] {
            append_request(&mut dom, document, open);
            assert!(has_outbound_requests(&dom, document));
            assert_eq!(take_window_opens(&mut dom, document).len(), 1);
            assert!(!has_outbound_requests(&dom, document));
        }

        append_request(&mut dom, document, form("d"));
        assert!(has_outbound_requests(&dom, document));
        assert!(take_form_request(&mut dom, document).is_some());
        assert!(!has_outbound_requests(&dom, document));
    }

    #[test]
    fn a_take_from_a_document_without_requests_adds_no_component() {
        let (mut dom, document) = document();
        assert!(take_script_request(&mut dom, document).is_none());
        assert_eq!(take_window_opens(&mut dom, document).capacity(), 0);
        assert!(dom.world().get::<&OutboundRequests>(document).is_err());
    }

    #[test]
    fn requests_are_of_the_document_they_were_appended_to() {
        let (mut dom, document) = document();
        let (mut other_dom, other) = self::document();
        append_request(&mut dom, document, script("a"));
        assert!(!has_outbound_requests(&other_dom, other));
        assert!(take_script_request(&mut other_dom, other).is_none());
        assert!(has_outbound_requests(&dom, document));
    }
}
