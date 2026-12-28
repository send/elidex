//! The reactions that *upgrade an element* queues (HTML §4.13.5 steps 4, 5).

use super::{run, run_then_read};

/// They are queued before the element is constructed (step 11.3): what the
/// constructor changes is not in them. The element is not custom meanwhile, so
/// its changes queue nothing.
#[test]
fn the_first_reactions_are_those_from_before_the_constructor() {
    let mut wrong = Vec::new();
    for (constructor, expected) in [
        ("", "new,a:null>1,in"),
        ("this.setAttribute('a', 2);", "new,a:null>1,in"),
        ("this.removeAttribute('a');", "new,a:null>1,in"),
        ("this.setAttribute('b', 2);", "new,a:null>1,in"),
        ("this.remove();", "new,a:null>1,in"),
        ("throw 0;", ""),
        // *Try to upgrade* in insert (DOM §4.2.3) and in `upgrade()` queues an
        // upgrade reaction, and all that is queued runs before they return.
        ("document.body.append(this);", "a:null>1,in,new"),
        ("customElements.upgrade(this);", "a:null>1,in,new"),
        ("document.body.append(this); throw 0;", "a:null>1,in"),
    ] {
        let out = run_then_read(
            &format!(
                "globalThis.log = []; globalThis.constructed = 0; \
                 const e = document.createElement('my-el'); e.setAttribute('a', 1); \
                 document.body.append(e); \
                 customElements.define('my-el', class extends HTMLElement {{ \
                     static get observedAttributes() {{ return ['a', 'b']; }} \
                     constructor() {{ super(); constructed++; {constructor} log.push('new'); }} \
                     attributeChangedCallback(n, o, v) {{ log.push(n + ':' + o + '>' + v); }} \
                     connectedCallback() {{ log.push('in'); }} \
                     disconnectedCallback() {{ log.push('out'); }} }});"
            ),
            "log.join() + '|' + constructed",
        );
        if out != format!("{expected}|1") {
            wrong.push(format!("[{constructor}] {out}, expected {expected}|1"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `define()` runs the upgrade reactions before it returns (HTML §4.13.7 `[CEReactions]` step 4), but the script that
/// called it is still on the stack, so no microtask runs (HTML §8.1.4.4 clean up after running script, step 3).
#[test]
fn no_microtask_of_an_upgrade_runs_before_define_returns_to_the_script() {
    let log = run("var log = []; \
         document.body.appendChild(document.createElement('my-el')); \
         customElements.define('my-el', class extends HTMLElement { \
             constructor() { \
                 super(); \
                 log.push('ctor'); \
                 Promise.resolve().then(function () { log.push('micro'); }); \
             } \
         }); \
         log.push('end'); \
         log.join(',');");
    assert_eq!(log, "ctor,end");
}
