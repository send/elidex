//! EH-attrs-at-creation T3-b: cell T-19 (plan
//! `docs/plans/2026-11-eh-attrs-t3b-body-prototype.md` §6.1) — `HTMLBodyElement`
//! is the interface of a `body` in the HTML namespace only (WHATWG HTML §3.2.2
//! Elements in the DOM, *element interface* step 4; §4.3.1 The body element;
//! DOM §4.5 Interface Document; Web IDL §3.7.6 Attributes).
//!
//! Foreign `body` elements come from the harness
//! (`with_page_and_foreign_bodies`): no script can create one.

#![cfg(feature = "engine")]

use super::super::test_helpers::{run, with_page_and_foreign_bodies};

// ---- T-19 (red; R-D1, FN-3, D-T11): a non-HTML `body` is not an HTMLBodyElement ----
#[test]
fn t19_non_html_body_is_not_an_html_body_element() {
    with_page_and_foreign_bodies(|vm| {
        let got = run(
            vm,
            "var BP = Object.getPrototypeOf(document.createElement('body')); \
             var D = Object.getOwnPropertyDescriptor(BP, 'onhashchange'); \
             r.push(Object.getPrototypeOf(svgBody) === SVGElement.prototype, \
                    Object.getPrototypeOf(mathBody) === MathMLElement.prototype); \
             svgBody.onhashchange = fn; \
             svgBody.dispatchEvent(new Event('hashchange')); \
             r.push(fnRan === 0, window.onhashchange === null); \
             mathBody.onhashchange = fn; \
             r.push(window.onhashchange === null); \
             var brand = function (f) { try { f(); return false } catch (e) { \
                 return e instanceof TypeError && /Illegal invocation/.test(e.message) } }; \
             r.push(typeof D.get === 'function' && typeof D.set === 'function' \
                 && (D.get.call(document.body), true) \
                 && brand(function () { D.get.call(svgBody) }) \
                 && brand(function () { D.set.call(svgBody, fn) }) \
                 && brand(function () { D.get.call(mathBody) }))",
        );
        assert_eq!(
            got, "true,true,true,true,true,true",
            "T-19: a foreign `body` does not take the body prototype, its on<T> is an \
             ordinary property, and the body pair's accessor (descriptor present; getter and setter on \
             svgBody, getter on mathBody) rejects it with the brand-check TypeError (Illegal invocation)"
        );
    });
}
