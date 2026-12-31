# Script elements: prepare and execute (umbrella S)

- Draft 4, 2026-12-20 (PM 2117, PM 2125, PM 2132, PM 2136, and PM 2147 for the plan review's 8 + 4 findings). Structure review: PASS with four conditions, all worked in here. Owner: L3. VM P4 reviews the engine side (S2, S3). Slot: `#11-script-element-prepare-lifecycle`.
- Structure: the architect's ruling of 2026-12-20 on script elements and modules. §5 departs from it in one place.
- Base for code cites: `34937f76f`. Everything here was read, not run.

## §0. What this decides

A `<script>` that a page creates and inserts never runs, and no error says so. `async` and `defer` are not read: every script runs after the parse, in document order.
The shell collects the scripts once from the parsed document (`collect_scripts`) and evaluates them in one loop (`run_initial_scripts`).

After this program, parser scripts and inserted scripts take the same path: *prepare the script element*, one of the document's lists, *execute the script element* (HTML §4.12.1.1).
`collect_scripts`, `ResolvedScript` and the loop are gone.

**Not here, with receivers:**

| Not here | Receiver |
|---|---|
| Stopping the parser for a script without `async` or `defer`. Such scripts still run after the parse, in document order | `#11-parser-blocking-script-execution` |
| `document.write` and the ignore-destructive-writes counter | compat layer |
| `type="module"`, `nomodule`, import maps | umbrella M (VM P4). `nomodule` scripts keep running until module scripts do, or pages lose both bundles |
| Content Security Policy, `integrity`, `crossorigin`, `nonce`, `referrerpolicy` | X47. Prepare reads the attributes into the request (§4), and the loader ignores them as it does today. Security attributes that are ignored silently belong in the security gate's list of what is not offered; CI/tools adds them (PM 2136) |
| Render blocking (prepare 35.7 and 35.9, execute 3) | none of it exists, and a page is first painted after its parser scripts ran, so nothing is visible until a page is painted while it is being parsed. `#11-parser-blocking-script-execution` |
| `speculationrules` | not planned; the type is recognised and nothing runs |

## §1. Where things live

For external classic scripts, preparation fixes the fallback encoding from the element's `charset` or the document. The parser loader passes the response charset and bytes to `ScriptEncoding::decode`. S4 uses the same function. A byte order mark takes precedence over both the response charset and the fallback (HTML §4.12.1.1 prepare 25, §8.1.4.2 fetch a classic script 5.3–5.5).


| Part | Form | Place |
|---|---|---|
| State of one script | `ScriptState` (NEW), a component on the element: already started, parser document, intended document, preparation-time document, force async, type, from an external file, result, delays the load event | type in `elidex-ecs`, because both parsers write it |
| The document's lists | `ScriptLists` (NEW), a component on the Document: run after parsing, in order as soon as possible, as soon as possible, and *inserted* (§5); also the current script | `elidex-ecs` |
| Prepare, choice of list, execute | functions over the World | a new crate `elidex-script-element` (NEW), which M also uses for specifiers |
| Noticing an insertion, a child change, a new `src` or `async` | one more consumer in `ConsumerDispatcher`. It writes components and runs nothing | `elidex-script-element`, composed in `elidex-js` |
| Evaluating a source | a trait with two methods: run this classic script, fire this event | implemented by `elidex-js` |
| Choosing the phase | the shell says "the parse ended" or "a result arrived" | shell |

An element without the component has HTML's initial values (not started, force async true). So `createElement` writes nothing.
A source is plain text. No part holds an `ObjectId`.

## §2. Invariants and where they cross

- **I1 once**: an element runs at most once (already started).
- **I2 one path**: parser and inserted scripts go through the same prepare and the same execute.
- **I3 order**: each list keeps HTML's order. A script inserted by a running script runs before the rest of the outer insertion.
- **I4 right document**: a script runs only in the document it was prepared for, and an answer for a replaced document reaches nobody.
- **I5 inert stays inert**: markup parsed by `innerHTML` never runs a script, wherever it is moved. A document made by `DOMParser` runs none; a script of it that never started may run after it has been filled in and moved to the page.
- **I6 quiet consumers**: noticing happens inside mutation dispatch, running never does.

| Pair | Where they meet |
|---|---|
| I1 × I5 | The fragment parser sets already started. Without that, I2 would make every `innerHTML` script run. The marks therefore land before anything runs inserted scripts |
| I1 × cloning | A clone copies already started and nothing else (HTML's cloning steps). Copying the whole component would be wrong: a clone has no parser document, and its force async is true again |
| I1 × `DOMParser` | elidex parses such a document as a fragment of its `html` element. HTML parses a document, so its scripts get the document's marks and are prepared. Only those that reach step 17 count as started |
| I1 × end of input | A script without its end tag is started and never runs (§13.2.6.4.8). The finished tree does not show it, so the parser reports it |
| I1 × `<template>` | A script in a template is prepared at its end tag while not connected. That clears its parser document, so a later clone runs when inserted. Prepare must visit template contents, or such a script counts as parser-inserted when it is moved out itself, and never runs |
| I2 × I3 | Scripts without `async` or `defer` run first after the parse, then the deferred ones. Document order alone is wrong once `defer` is read. Preparing follows the order of the end tags, which both parsers keep. The finished tree has lost it around a declarative shadow root |
| I3 × mutation records | A replace (`replaceChildren`, `replaceChild`, `textContent`) inserts with notifications suppressed and publishes its one record after the insertion's scripts have run. A plain insertion publishes first. So the exit runs the scripts before it publishes a replace's record and queues the observers' microtask; every other record stays where it is |
| force async × `s.async` | The setter clears force async even if no attribute changes, and the getter reads it. A consumer of attribute changes sees nothing of `s.async = false` on a new script, so the setter and the getter go through the crate |
| I3 × I6 | The consumer appends to *inserted*. The exit of the native takes the whole list and runs it. A nested native finds an empty list and takes only its own |
| I3 × microtasks | A script that runs inside another script must not drain microtasks, tasks or custom element reactions of the outer one. `Vm::eval` drains all three, so it can't be the entry for nested scripts. S3 writes no rule of its own: it uses the one definition of the checkpoint from VM P4's microtask program (only when no script is running) |
| I4 × fetch | Prepare names the element, the URL and the options, and knows no generation. The shell writes the target document into the request when it takes it, with the attempt number of the navigation that made it. An `Entity` alone is not enough: the next document is a new World, where the same index can exist |
| I5 × scripting | Prepare step 20 reads the existing `scripting_disabled_for_platform_object`. It already says yes for a node of any document but the bound one, and for a sandbox without `allow-scripts` |
| I6 × shadow trees | `fire_after_insert` sends no event when the parent is a shadow root. A script directly under one would not be noticed. See §5 |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.12.1.1 Processing model | prepare 1–9 | started, empty, not connected | S1 | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | prepare 10–15 | type, `language`, unknown type | S1 | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | prepare 16–20, 24 | document moved, scripting disabled, `for` and `event` | S1 | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | prepare 21–23 | `nomodule`; inline check of the policy | none, §0 | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | prepare 25–35 | request; bad or empty `src` | S1, S4 | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | prepare 36–38 | list or at once | S1, S3, S4, S5 | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | execute 1–8 | moved, error, classic, `load` | S3 | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | post-connection, children changed, attribute change | `src` set, `async` added | S3, S4 | ✓ | yes |
| WHATWG HTML §13.2.6.4.4 The "in head" insertion mode | script start tag 2–6 | document, fragment | S1 | ✓ | yes |
| WHATWG HTML §13.2.7 The end | 4, 7–11 | deferred, `DOMContentLoaded`, `load` | S5 | ✓ | yes |
| WHATWG HTML §4.13.7 Custom element reactions | `[CEReactions]` 1–6 | return, throw | S2 | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | insert 10–12 | still connected or not | S3 | ✓ | yes |

**Breadth**: K=2, M=12. Five PRs, and one small one before S3 (§5).

## §4. Fetching

Prepare returns what to run and when: the text, or the URL as written. It keeps only HTML's four marks on the element (`ScriptState`). The type, the request and the document at preparation are not kept, because
S1 uses them at once. S4 adds the request with its fetch options, and what it needs to recognise the document when the answer arrives. The shell takes the request, adds the target document, and hands it to the loader function that parser
scripts use today and writes the answer back. The algorithm never sees the network, and X47's step N4 replaces the loader's side for both kinds of script at once.

- Parser scripts keep the blocking fetch in S1. Inserted ones (S4) and parser scripts with `async` (S5) use `NetworkHandle::fetch_async`, and the answer arrives as an event-loop task.
- **New traffic**: a page's inserted external scripts are fetched. That is the same kind of request that parser scripts make today, with the same checks and the same missing ones. S4's PR lists it.
- S4 needs a number for each navigation attempt, so that an answer for a replaced document is recognised. L3 adds it in a PR of its own before S4.

## §5. The exit of a native, and a premise that does not hold

The ruling runs an inserted inline script "at the exit of the native, where custom element reactions run". **Custom element reactions do not run there today.** `flush_ce_reactions` is
called at the end of `eval`, after a timer, in `define()` and when a listener or timer turn settles. No native drains anything when it returns
(`#11-ce-reactions-method-scope-drain`, L3, found earlier). So the place must be built, and it should be built once, for both:

- The native arm of `call_dispatch_rooted` is the one place that calls natives (`git grep -nP 'nf\.func\b'` finds no other outside tests). After the native returns and the collector is on again, it asks whether anything was queued since it was entered, and returns at once if
  not. Every native call pays for that question, so it reads one number and looks up no component. A test counts the lookups of a native that changes nothing. S2's plan picks the form. The native's result or error stays rooted, and is handed on afterwards.
  "The collector is on again" holds only for an outermost native. A native that calls JS may itself run with the collector off, so the exit keeps the state it finds; switching it on could lose what the outer native holds unrooted.
  A native that changes nothing also takes no lock, allocates nothing and scans no list, and the outer native does not look again at what an inner one already took.
- **Scripts first, then reactions.** HTML's post-connection steps run inside *insert*; reactions run after the method's steps.
- **Each native has its own share.** It takes the inserted scripts and the reactions that were queued since it was entered. A nested native, or a nested script, never drains the outer one's. This is HTML's
  element queue stack. The share holds **elements**, not reactions: each element has its own queue of reactions, and running an element runs that whole queue in order. So if an inner native enqueues on an
  element for which the outer one has a reaction pending, both run at the inner exit, the older first. One flat list of reactions can't do that, so **`#11-ce-element-queue-grouping` is part of S2**. Nothing here says where the queue lives: the PR that moves shared state into the World and C4 (who produces reactions) both touch this
  queue, and neither should have to rewrite it.
- **Outside `[CEReactions]`.** HTML puts a reaction queued in an operation without `[CEReactions]` on the backup queue, which runs in a microtask. With a share for every native it would run at that native's exit, earlier
  than HTML. S2's plan lists the natives that can queue a reaction without `[CEReactions]`. Such a native has no share. What it queues goes to the innermost share that is open, and to the microtask only if none is.
- **No microtasks at the exit.** Today the flush drains microtasks after each wave, and `define()` flushes everything while it is still running. Moved to the exit as it is, that would run a promise callback before the next statement of the
  page. S2 takes the drain out of the synchronous run and moves `define()`'s flush to the same exit. Microtasks run where they run today, at the end of the script. S2 does not wait for the checkpoint program.
- Mutations that the shell applies outside any native run at the checkpoint that exists today.
- Two consequences outside this program: `#11-ce-reactions-method-scope-drain` closes, with its ordering condition (attribute callbacks before mutation observers). A custom element's callback then runs before the
  method returns, which existing tests may contradict. Those tests follow HTML.

**Shadow roots.** S3 needs the event for a child inserted directly under a shadow root. That is `#11-ce-reactions-shadow-root-direct-child` (L3). The event is sent like any other, because no consumer
was right without it (PM 2142). It lands before S3, as its own PR. The consumer records the connected parent and the roots linked by each insertion. At the native exit the host detaches the entries above the entry mark before invoking page code. For each entry, run the parent's children changed steps once, then walk all its inserted roots in shadow-including tree order, excluding template contents. Snapshot the scripts before running the first one and check each connection again immediately before preparation. A host that arrives with its shadow tree is covered too.

**Relation to `#11-element-lifecycle-hooks`.** That program gives every element type insertion and attribute steps for every writer. Script elements are the first with post-connection steps. S3's *inserted* list is written so that the
program can take it over: it holds entities, and only the function it calls is about scripts.

**Known difference.** A native with several insertions in a row (`Range.surroundContents`, not implemented today) runs the scripts after the last one, HTML after each. Cell C29 records it. Successive removals in one call also see only the final text, so when removing a comment would run the old script, `replaceChildren()` can skip it and assigning `textContent` can run the replacement instead. Receiver: `#11-multi-insert-native-runs-scripts-after-the-last` (DOM).

## §6. The PRs

| PR | Content | Waits for | Size |
|---|---|---|---|
| **S1** marks and prepare | Components, the crate, prepare. Both parsers set the marks, for documents and for fragments; cloning copies. A script cut off by the end of the input is started. The loader calls prepare in the order of the end tags, template contents and shadow trees included, with the frame's sandbox flags. `DOMParser`'s documents are prepared too. `collect_scripts` and `is_classic_script_type` go away. Scripts still run after the parse in the old loop, now with deferred ones last | — | 3–4 days |
| **S2** the exit of a native | §5, for custom element reactions, with one queue per element, no microtasks in the synchronous run, and `define()` at the same exit. Closes `#11-ce-reactions-method-scope-drain` and `#11-ce-element-queue-grouping` | VM P4's review | 3–4 days |
| **S3** execute, and inserted inline scripts | One entry that runs a script: `document.currentScript`, the error report, `load` and `error` events, no draining inside another script. The consumer. `s.async` through the crate. A replace's mutation record after its scripts. Inserted inline scripts run at S2's exit | S1, S2, GDI-2 (the engine's entry), the microtask program's definition of the checkpoint, the shadow-root PR | 3 days |
| **S4** inserted external scripts | The consumer takes elements with a `src`. The request, the answer as a task, the two lists *in order* and *as soon as possible*. The shell's event loop gets one call, "a script's answer arrived", which leads into S3's entry | S3, the attempt number (§4), the classic script decoder | 2–3 days |
| **S5** parser scripts and the document's phases | Parser scripts with `async` leave the blocking fetch. `DOMContentLoaded` after the deferred ones, `load` after every pending script. `run_initial_scripts`' loop and `ResolvedScript` go away | S4, O1 | 3 days |

Each lands green and right alone:

- After S1, inserted scripts still don't run, and the marks that keep `innerHTML` inert are in place and tested.
- After S3, inserted external scripts still don't run. S3's consumer passes over an element with a `src`, with one warning for each, and does not prepare it. Preparing it would mark it as started
  without anyone fetching it.
- S4 does not wait for O1, because external scripts are most of what pages lose today (PM 2132). Whichever of the two comes second moves that one call.
- From S3 to S5 there are two schedules. Parser scripts are still walked by the loop in `run_initial_scripts`, inserted ones come from the lists. Both call S3's one entry, so `currentScript` and the events are right for both.
  I2 holds in full when S5 lands, and **S5 closes `#11-script-element-prepare-lifecycle`**.
- Between S4 and S5, the `load` event does not wait for an inserted script, because the events after the parse still fire in one go. It is no worse than today, when the script never runs.
- `#11-window-load-does-not-wait-for-frames` needs the same split of the end of loading as S5, with one wait for everything that delays the `load` event. Whichever comes first builds it, and the other adds its reason.

## §7. Cells

In S1 no inserted script runs, so a "does not run" cell is always green there. Its S1 test reads the marks; S3 tests that nothing runs.

| Cell | Input | Expected | Today | PR |
|---|---|---|---|---|
| C1 | `s.textContent = "globalThis.x = 1"; body.append(s); globalThis.x` in one script | 1 on the same line | red | S3 |
| C2 | `append(s1, s2)`, where `s1` logs `s2.isConnected` and removes `s2` | `true`; only `s1` runs | red | S3 |
| C3 | `append(s1, s2)`, where `s1` inserts `s3` | order `s1`, `s3`, `s2` | red | S3 |
| C4 | a microtask is already queued; `s` logs and queues another; the outer script logs after `append` | `s`, outer, the first microtask, the second | red | S3 |
| C5 | `div.innerHTML = "<script>…"`, with `div` connected | never runs | guard | S1, S3 |
| C6 | the script of C5, moved, or cloned and inserted | never runs | guard | S1, S3 |
| C7 | a `<template>` in the page with a script; `content.cloneNode(true)` and insert, twice (with `importNode` once `#11-import-node` is there) | runs once for each clone | red | S1, S3 |
| C7b | the same template; the script itself is moved out and inserted | runs | red; stays red if prepare does not visit template contents | S1, S3 |
| C7c | a script that never started, with `async = false` and no attribute; clone it | the clone's `async` is true | red | S3 |
| C8 | a classic script with text of a `DOMParser` document, adopted and inserted | does not run | guard | S1, S3 |
| C8b | an empty one, and one of an unknown type; adopted, filled in or given a type, and inserted | run | red | S1, S3 |
| C9 | a script that ran is removed and inserted again | no second run | guard | S3 |
| C10 | an empty connected script; then `append` of a text child | runs then | red | S3 |
| C11 | a script in a sandboxed frame without `allow-scripts`, parsed and inserted | neither runs; the external one is not fetched | red for the fetch | S1, S3 |
| C12 | `document.currentScript` in an inline script, in a nested one and after it, in a shadow tree, in a timer | the script; the inner; the outer again; null; null | red | S3 |
| C13 | a script that throws, inserted by another one | the error is reported; the outer one goes on after `append` | red | S3 |
| C13b | `const r = body.appendChild(s)`, where `s` throws | `r` is `s`, and no exception reaches the caller | red | S3 |
| C13c | an inline script whose first line is `document.currentScript.remove()` | it runs to its end; the outer one goes on | red | S3 |
| C14 | an inserted script calls a native with a reaction on `y`, while the outer native has one pending on `x` | `y` at the inner exit, `x` after all inserted scripts | red | S3 |
| C14b | the same, with the inner reaction on `x` too (`append(x, s)`, and `s` changes an observed attribute of `x`) | `connectedCallback`, then `attributeChangedCallback`, both at the inner exit | red | S2, S3 |
| C15 | an external script with `defer`, then an external one, then an inline one | external, inline, deferred, `DOMContentLoaded` | red | S1; the order against `DOMContentLoaded` is tested in S4 |
| C15b | an inline script with `defer`, and one with `async`; an external one with both | the inline ones in their place; the external one counts as `async` | guard | S1 |
| C15c | a script without its end tag at the end of the page, inline and external | does not run and is not fetched | red | S1 |
| C16 | `type=" text/javascript "`, `type=""`, `language="javascript"`, `language="vbscript"`, `type="text/javascript;charset=utf-8"` | runs, runs, runs, no, no | red for the `language` one that must not run | S1 |
| C17 | `for="window" event="onload"` and `for="x" event="onload"` | runs; does not | second red | S1 |
| C17b | a script in a declarative shadow root of the page, with one before and one after the `<template>`; and with the `<template>` first | markup order in both | red: the collection skips shadow roots | S1 |
| C17c | the script in the shadow root reads `document.currentScript` | null | red | S3 |
| C17d | an SVG script: nested in another one; closed by `</svg>`; with `href`, with `xlink:href`, with an empty `href` | inner before outer; does not run; fetched; fetched; nothing runs | red | S1 |
| C18 | `el.setAttribute("x", …)` on a custom element, then a read on the next line | `attributeChangedCallback` has run | red | S2 |
| C19 | the same with a `MutationObserver` | the callback comes before the observer | red | S2 |
| C19b | `Promise.resolve().then(log)`, then `x.setAttribute(…)`, then a log; the same with `define()` in place of `setAttribute` | callback, log, promise | red | S2 |
| C20 | a native that throws after it queued a reaction; the reaction throws as well | the reaction runs and its error is reported; the caller gets the native's own error object | red | S2 |
| C20b | natives that return, and that throw, a new object held by nobody else, with a collection forced in the callback at the exit | the object arrives whole | guard | S2 |
| C21 | insert an external script | fetched, runs in a later task, then `load` | red | S4 |
| C22 | its fetch fails; its `src` is empty | `error` in a later task; nothing runs | red | S4 |
| C23 | insert two external scripts with `async = false`, no attribute ever set; the second answers first; also with the first one failing | order of insertion; after a failure the second still runs | red | S4 |
| C23b | `setAttribute("async", "")`, then `removeAttribute("async")`; and `removeAttribute` alone | in order; by arrival | red | S4 |
| C24 | the same without `async = false` | order of arrival | red | S4 |
| C25 | navigate while a script is being fetched; the answer is delivered afterwards, and the new World has a script at the same `Entity` | it runs in neither document; no event | guard | S4 |
| C26a | an external script is pending when DOMContentLoaded is queued. Its listener and a microtask insert more scripts | Window load waits for all of them, including failures | red | S5 |
| C26b | nothing delays load when DOMContentLoaded is queued. Its listener and the load listener insert scripts | the queued load fires once without waiting for those scripts | guard | S5 |
| C27 | a parser script with `async` and a slow answer | `DOMContentLoaded` does not wait, `load` does | red | S5 |
| C28 | a script moved to another document while it is fetched | does not run | guard | S4 |
| C29 | a test-only native that inserts two scripts in two insertions; the first script looks for the second | both run once; the first one finds the second. HTML: it does not | red | S3 |
| C30 | an observer on `p`; `s` logs `observer.takeRecords().length`; `p.append(s)`, and `p.replaceChildren(s)` | 1; 0, and 1 after the call returns | red | S3 |

Mutants: no mark in the fragment parser → C5. The mark not copied by cloning → C6. The whole component copied by cloning → C7c. Template contents not visited → C7b. Shadow trees always first, or always last → C17b. Run from the consumer → C2. Take the whole queue, not one's own share → C14. `eval` as
the nested entry → C4. The drain left in the reaction run → C19b. One flat list of reactions → C14b. Records published as today → C30. No document check on the answer → C25.

Supported-surface tests: the cells above as engine-independent tests of the crate where they need no engine, and as `elidex-js` and shell tests otherwise. WPT: the `html/semantics/scripting-1/the-script-element`
directory, minus what §0 leaves out: modules, `nomodule`, import maps, speculation rules, `document.write`, scripts that stop the parser, render blocking and the policy. A test that needs an interface elidex doesn't have is listed as such, not as a failure of this program.

The review also lists acceptance conditions for each PR. Each PR's plan takes its own over.

## §8. Settled in the structure review

One exit for scripts and reactions, scripts first, each native with its own share. A new crate, because the loader needs prepare but not the rest of `elidex-dom-api`, and M needs a home for specifiers.

## §9. Not verified

- All "today" columns are by reading. Each PR runs its red cells first.
- Whether the collector or a detach can despawn a script element that is waiting for its answer and that the page no longer references. HTML keeps it alive. S4 settles it.
- What the strict parser needs to stop at a script's end tag. S1 only keeps the order of the end tags.
- Whether a frame's parent can reach the frame's document and insert a script there. Step 20's reading would refuse it, which is safe and not HTML.
- How many existing tests assume that custom element callbacks run at the end of the script.
