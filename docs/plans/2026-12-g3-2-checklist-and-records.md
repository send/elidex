# G3-2 plan: the checklist, the site record, and how a site is gone through

**Tier (PM 1662)**: tier 3 for the checklist, the records, the procedure, the side window (§6.1) and the change to `hello`: no test result depends on
them, so a defect here hides no engine defect that a test should catch. Tier 1 for the rules that decide when a site counts (§5.4): an error there
could declare G3 met; G3-3 builds them. The tool of the looking agent (§10, unit T) is a security boundary and is reviewed as one.

## §0 Status
- **Lane**: CI/tools. **Program**: `docs/plans/2026-12-m4-12-exit-gates-umbrella.md` (below: the umbrella), slice G3-2 of its §9. Its §7 is fixed
  here; this pull request changes the umbrella in two places: more grounds for an exclusion (§7.1, PM 2843), and the place, now decided (Q12).
- **Status**: draft 3 (2026-12-23), after two reviews and the user's answers. Nothing was run, no site was opened.
- **Edge-dense**: yes (§2). It is a slice of an approved umbrella, so this plan with its own review is a terminal unit.

## §1 Decided: premises of this plan
- **Place** (user): a Linux virtual machine used for nothing else, called the guest below. **Lookers** (user): an agent looks; the second look is by
  an agent of another model; the user sits beside the very first site.
- **Four conditions** (user): the agent is outside the guest; it receives only pictures of the screen; it sends only mouse and keyboard input; while
  looking it has no tool for files or commands.
- **First five sites** (user), as they stand in the list: `https://wikipedia.org`, `https://nist.gov`, `https://cnn.com`, `https://tenki.jp`,
  `https://itmedia.co.jp`. The Layout lane's measurement reads these five (PM 2775).
- **Never**, on any site: a login, a purchase, an agreement to terms or cookies. **A live site is opened only after** the user has seen the result of
  the network checks and has said yes.
- **PM 2843**: whether a view of the live document is needed is decided after the five sites, from the count of `built by script`. Our own pages may
  be opened in the container the user allowed, with the network off.

## §2 Coupled invariants
- **N**: a site never counts because somebody did not look, and nothing is reported absent that could not be observed.
- **S**: no site content enters the repository, and no page gains power over the machine or the record.
- **B**: the expected side is a spec section or an elidex principle (umbrella §7.3).
- **K**: a problem has one route: a test with a `live` row, or a slot.
- **O**: an old record stays valid when the format grows.

| Pair | Intersection |
|---|---|
| N × S | What elidex prints holds text of the page, so the record holds counts per kind. The looker sees only pictures, so the source and stderr are shown on the screen too (§6.1). |
| N × B | If the expected side cannot be derived, the outcome is `undetermined`, never `ok`; the site then does not count. |
| N × K | `blocked` names the ID that hid an item, and keeps the site from counting even after the fix, until the item is looked at. |
| N × O | A new item makes old records incomplete, not wrong. A batch sent back stops counting by one line outside the records (§5.4). |
| S × B | The finding cites the section and describes the cause in our own words. The looker's answer is data for the driver, who writes the record. |
| S × O | Fields of other lanes hold numbers only, so no text gets in where nobody reviews the meaning (§5.2). |
| K × O | Looks are never rewritten, so a fixed `problem` stays readable; one that comes back gets a new ID (§6.2, step 7). |

## §3 Spec coverage map
The basis of each item that rests on a spec; `load-page` and `errors-alive` rest on elidex principles (§4.2). "Touch" is the item. Looked up with
`webref` on 2026-12-23. No engine code is written and the breadth is that of a page, so the split rule for wide maps does not apply.

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.6.8.23 Link type "stylesheet" | load | external sheets of the source | `load-styles` | no, up to three | no |
| WHATWG HTML §8.1.4.6 Runtime script errors | report an exception | the page's `error` listener; the console | `errors-exceptions` | no | no |
| CSS2 §9.4.1 Block formatting contexts | vertical order | blocks in normal flow | `layout-flow` | no | no |
| CSS2 §9.5.2 Controlling flow next to floats: the clear property | clearance | content after a float | `layout-flow` | no | no |
| CSS FLEXBOX 1 §5 Ordering and Orientation | direction, wrap | a flex container | `layout-rows` | no | no |
| CSS GRID 2 §8 Placing Grid Items | placement | a grid | `layout-rows` | no | no |
| CSS TABLES 3 §3.9.1 Computing the table width | used width | a table | `layout-rows` | no | no |
| MEDIAQUERIES 4 §4.1 Width: the width feature | `width` | rules that switch between the two widths | `layout-narrow` | no | yes, window size |
| CSS FONTS 4 §5.2 Matching font styles | steps 7 and 8 | a font has the character; none has it | `paint-text` | no | no |
| WHATWG HTML §4.8.4 Images | what `img` represents | available; not available | `paint-images` | no | no |
| CSS BACKGROUNDS 3 §2.3 Image Sources: the background-image property | image | `url()`; gradient | `paint-images` | no | no |
| CSS BACKGROUNDS 3 §2.2 Base Color: the background-color property | colour | page; one block | `paint-colours` | no | no |
| CSS COLOR 4 §3.2 Foreground Color: the color property | colour | heading; link | `paint-colours` | no | no |
| CSS OVERFLOW 3 §3.1 Managing Overflow: the overflow-x, overflow-y, and overflow properties | scrollable box | viewport; a box inside the page | `input-scroll` | no | yes, wheel |
| CSS POSITION 3 §3.4 Sticky positioning | inset | a sticky box while its scroller moves | `input-scroll` | no | yes, wheel |
| WHATWG HTML §4.10.5.5 Common event behaviors | `input`, `change` | a text field, before and after it is left | `input-control` | no | yes, keys |
| WHATWG HTML §4.10.7 The select element | send select update notifications | `input` and `change` | `input-control` | no | yes, keys |
| WHATWG HTML §4.6.5 Following hyperlinks | follow | a link in the same window | `input-link` | no | yes, click |

## §4 The checklist, version 1: §4.1 What the shell does today
Read in the code at `ecf637768`; paths are below `crates/shell/elidex-shell/src/` unless given.

| Fact | Where |
|---|---|
| The document, then each stylesheet, script and image are fetched one after another before anything is drawn. One request may take up to 30 s. | `load_document` (`elidex-navigation`), `request_timeout` (`elidex-net`) |
| A first document that cannot be fetched prints `Content thread: failed to load …` and `Navigation to … failed`; its tab never loads again. A link that fails prints `Content thread navigation error`; an iframe has lines of its own. | `content/mod.rs`, `content/navigation.rs`, `app/content_messages.rs`, `content/iframe/` |
| An HTTP error status prints nothing, and the answer's body is shown as the page. A stylesheet, script or image that fails prints nothing. | `tracing` calls in `load_document` |
| The address bar and the tab show the address that was committed, after redirects, never the page's `<title>`. | `notify_navigation` |
| A panic of the page's thread prints Rust's own line at once. The window keeps the last picture. Each later input prints `Failed to send to content thread (disconnected)`, as it does after a failed first load. `Content thread panicked` comes only when the tab or window is closed, and closing waits for a hung page. | `app/mod.rs`, `app/tab.rs` |
| `console.log` prints its text without a mark, so a page can print a line that looks like one of the engine's. | `console_output` (`elidex-js`) |
| Wheel, pointer, click, keys to the focused element, Tab, window size and the buttons work by hand. No key scrolls the page. | `app/threaded.rs`, `content/event_handlers.rs` |

The shell shows neither the live document nor computed styles nor a page's source. **The source** is therefore fetched beside the look: a plain
request from inside the guest to the same address, with elidex's own `User-Agent`, and likewise for the page's stylesheets. It can differ from what
elidex received, and it says nothing about what scripts built later. An item that depends on such a part is looked at on another part of the page.
When there is no other part, the outcome is `undetermined` with the reason `built by script`.

### §4.2 The items
A *screen* is one window of the page. "First" means source order, so that the looker does not choose what looks good. "Rendered" leaves out what the
source hides, for example with `display: none`. The bases are in §3.

| Item | Do | Compare | Cannot show |
|---|---|---|---|
| `load-page` | wait until something is drawn (§6.3) | the address bar has the final address of the plain request; the first rendered heading and the last rendered text of the source are on the page. Basis: no silent loss | that loading finished; what a script would have added |
| `load-styles` | take the first three external stylesheets for screens; in each, the first rule that matches something visible | the rule's effect is on the page | a missing sheet after the third |
| `errors-exceptions` | read the exception lines; take the first of each different kind | if a spec defines what the line complains about, elidex lacks it or does it differently; if the spec makes the page's script throw, it is no problem. An `error` listener on `window` shows its effect | that no error happened: with no line, `at` says `no line printed`. Silent today: failed subresources, HTTP error status |
| `layout-flow` | go through the screens, top to bottom, at most 20 (a starting value) | blocks follow one another in source order; no text covers other text or is cut, unless a declaration says so | small errors of distance |
| `layout-rows` | take the first repeated group (menu, cards, table) | the number side by side, the order and the widest box follow from its `display` and sizes | exact sizes in pixels |
| `paint-text` | on the first two screens, read all text | every rendered text of the source is there and readable; no placeholder for a character that a font of the guest has | whether the right font was chosen |
| `paint-images` | on the first two screens, take the `img` elements and `background-image` declarations of the source | each is drawn, or its replacement text is | why one is missing |
| `paint-colours` | take the page, the first heading and the first link | background and text colour equal the winning declaration | small differences of shade |
| `input-scroll` | wheel to the end and back; then over the first box with `overflow: auto` or `scroll` | the last text is reached; the box moves its own content; a `sticky` box stays within its insets | scrolling by keys or script |
| `input-control` | type a prepared word in the first text field, then press Tab; without a field, change the first choice with the arrow keys. Never submit | the value appears; what the page does on `input` happens at once, on `change` after Tab (for a choice, at once) | text entered through an input method; sending a form |
| `layout-narrow` | make the window about half as wide, then as before | text wraps at the new width; `@media` rules on `width` switch; the first picture comes back | widths in between |
| `input-link` | click the first link to the same site that opens in the same window, then `<` | the address bar shows the link's address, then the old one | links that open a new tab |
| `errors-alive` | always last: turn the wheel over a link | the window reacts, and no panic, hang or lost thread was met during the whole look. Basis: no panic, no hang | a crash that needs a longer visit |

`not applicable` is judged by the source, not by the picture: a field that the source has and the page does not show is a problem.

**Changes.** An item ID never changes its meaning: a changed item gets a new ID and the old one ends, which is a declared weakening (§5.3). The
version is a whole number that grows with every change of the items, of the button words of §6.1 or of the task text of §6. After the first five sites
the list moves to `docs/exit-gates/checklist.toml` (NEW), then its only home. `[[item]]` has `id`, `heading`, `first` and `last` (versions; `last`
only when it ended), `do`, `compare`, `cannot-show` and `basis`. `[[version]]` has `number`, `words` (the buttons) and `unobserved` (the kinds of
error that could not be observed), so a record says those by naming the version.

## §5 The record: §5.1 Place and shape
`docs/exit-gates/sites/<host>.toml` (NEW directory; the umbrella leaves the name to G3-3, which takes this one unless it finds a reason against it).
The host is unique in `sites.toml`. An invented site, shortened:

```toml
url = "https://shop.example"      # the entry in sites.toml
copies = 2027-01-12               # the day the last local copy was deleted, or "none"
[[look]]
commit = "0123456789abcdef0123456789abcdef01234567"
date = 2027-01-12
looker = "agent-a"                # an entry of lookers.toml
batch = "first-five"              # an entry of lookers.toml
# second = true                   # only in a second look
checklist = 1
printed = { load-failed = 0, exception = 2, callback = 0, panic = 0, disconnected = 0, other = 14 }
[look.items]
load-page = { result = "ok", at = "main heading and the footer line" }
errors-exceptions = { result = "problem", ids = ["example-missing-interface"] }
[[look.finding]]
item = "errors-exceptions"
id = "example-missing-interface"  # left out when it was judged not to be a problem
did = "read the two exception lines after loading"
compared = "the script constructs an interface that the spec defines; elidex throws a ReferenceError"
basis = "the section that defines the interface"
[look.measured.layout]            # optional, defined by the Layout lane
example-count = 1234
[[dismissal]]                     # optional: an ID that a look above names and that is no problem
id = "example-wrong-id"
date = 2027-01-14
reason = "the looker had read a rule that a later one overrides"
basis = "the section that defines the order of the two rules"
```

`docs/exit-gates/lookers.toml` (NEW) holds three kinds of entries:
- `[[looker]]`: `name` (a label, never a person's name) and `model` (the exact model).
- `[[control]]`: `looker`, `date`, `commit`, `checklist`, and the lists of slots `planted` and `found`. It is passed when `found` has all of
  `planted`.
- `[[batch]]`: `name`, `looker` (of the first looks), `checklist`, `second-looks` (how many it needs, §8), `result` (`open`, `passed` or `sent back`),
  and `reason` once it is not `open`.

### §5.2 Rules of the fields
- **`problem`** only when the whole comparison of the item was finished. An item that a crash or hang cut short is `blocked` by that problem, unless
  it was finished after a restart. The finding is written either way, and `errors-alive` is a `problem` with that ID.
- **Later looks**: opening a site again adds a `[[look]]` at the end. It may hold only the items it repeats and both `errors-…` items.
- **`at`** is required with `ok`: a few own words on what was looked at.
- **`printed`** holds the number of lines per kind: `load-failed` (document, link, iframe); `exception` (lines of `report_exception`); `callback`
  (timers, observers, custom elements, promises); `panic`; `disconnected`; `other`. A page can imitate a line (§4.1), so the counts are a hint, not a
  proof.
- **No site content**: no markup, text, address below the site or picture. A cause is described in our own words.
- **Problem ID**: the slot's name without `#11-`. Each problem gets a slot unless its fix lands at once. A cause that is only part of a wide slot gets
  its own name; the known-failure line joins the two.
- **Dismissal**: for an ID that turned out to be no problem; it needs neither a slot nor a known-failure line. A look that names the ID after its date
  makes it void, until a new one follows. "Not seen now, the site has changed" is no dismissal.
- **Fields of other lanes** (PM 2776): any table `look.measured.<lane>` with numbers in it. No rule of G3 reads or requires them, so
  adding one touches no older record.

### §5.3 Form rules for G3-3, red at any time
1. The files parse, and a record's name is the host of `url`, which is in the list. Every key of §5.1 is there unless §5.1 says when it is left
   out; no text is empty, and there is no other key. `printed` has its six kinds, `look.measured.<lane>` only numbers under names of the lane's choice.
2. `commit` has 40 hex digits; dates are dates, and `copies` may be `"none"`; `looker`, `batch` and `checklist` exist. A look has the `checklist` of
   its batch; a first look has its `looker`, a second look one with another `model`.
3. Every item ID exists in the version the look names. The first look of a site has every item of that version, any other both `errors-…` items.
4. `result` is one of the five outcomes. `ok` has `at`; `problem` and `blocked` have `ids`; `not applicable` and `undetermined` have `reason`.
5. Each ID in `ids` has a finding in that look; the `id` of a finding is in the `ids` of an item of that look. A finding has `item`, one of that look,
   `did`, `compared` and `basis`.
6. **Each ID named anywhere in a record**, in a look that counts or not, first or second, in a batch of any `result`, **resolves to a `live` row, to a
   known-failure line, or to a `dismissal`** of that record that is not void. A dismissal has the ID of a look of its record. A line needs a record
   that names its ID and does not dismiss it. No ID has both a line and a `live` row (umbrella §7.4).
7. A batch has per site exactly one first look and at most one second look. One that is not `open` takes no further look: a later look belongs to a
   new batch. Breaking this is an error, and no declaration lifts it. A batch can be `passed` only if it has its `second-looks`; each second look
   holds every item of the look it checks and says `undetermined` only where that one does; and both lookers have passed a control for its
   `checklist`.
8. These need a declaration: a record removed; a landed look changed, other than by added `measured` fields; a dismissal removed or changed; an item
   ended; a control, looker or batch removed; a batch moved from `sent back` to anything else, or changed in its `looker` or `checklist`.

G3-3 also has to extend GC-1's files: a declaration's subject can be only a row, a failure or a job today, so a site (also for its dismissals), an
item and a batch need a form of their own; `G3` joins `KNOWN_FAILURE_GATES`; and each new line of G3 needs a declaration `known failure added`.

### §5.4 When a site counts
A look **counts** when it is not a second look and its batch is `passed`. The **outcome** of an item is the one in the last look, in file order, that
counts and holds the item. A site counts when both of these hold:
- **C1**: every item of the current checklist version has an outcome, and each is `ok`, `problem` or `not applicable`.
- **C2**: no look of the site is in an `open` batch. Otherwise it would go on counting by old outcomes while a new look is not yet judged.

**No problem drops out**, because rule 6 holds for every look: the slot keeps the problem, and no later look has to name it again. **`passed` or `sent
back` is the driver's judgment**, with its `reason`; the check sees only the form. A problem that the first look missed sends the batch back (umbrella
§7.5); whether it was missed, the site had changed, or it is no problem, the driver judges. Whether that is right, or a text came from the site, only
the review of the record can see. In the table, X is an ID; "older outcomes" are those of batches that passed before, if any.

| Case | Does the site count? | Is the problem tracked? | Way out |
|---|---|---|---|
| The site has older outcomes; in a new batch the second look names X, the first does not | not while the batch is open; then by the new outcomes if it passed, by the older ones if it was sent back | yes, rule 6 asks for X in every case | the driver closes the batch |
| The second look is empty, or all `undetermined` | not by this batch: it cannot pass, or the first look is `undetermined` too (C1) | yes, for every ID that was named | sent back or passed, then a new batch |
| A look is added after its batch was closed | unchanged: the check is red, so it cannot land | when it lands in a new batch | a new batch |
| X was simply wrong | yes, the item was looked at; an item `blocked` by X still has to be | no longer: dismissed here; its line goes when no other record needs it | the dismissal |
| X is real, the batch is sent back, and the site changes before the repeat | yes, once the new batch passed, though it does not show X | yes, the old look still names X | the fix with its `live` row |
| Two batches with the site are sent back | only by older outcomes | yes, for the IDs of both | the looker or the checklist changes (§8), then a new batch |
| A dismissed X is seen again | by its outcomes, like any look | yes: the dismissal is void, so the check is red until X has a line or a new dismissal | either of the two |
| A later look holds fewer items | the last outcome of each item stands; both `errors-…` ones are new | yes | none needed |
| A new version adds or changes an item | not until the new ID is looked at; ended items are not read | yes | a look at that item |
| A crash in the middle of an item | no: `blocked`, also after the fix | yes, the crash has an ID | a later look that finishes the item |
| X is seen again at a commit with its fix | by its outcomes | only if the driver gives a new ID and slot (§6.2, step 7); the check cannot see it | the new slot |
| The site is excluded after its record landed | it left the list | the slot stays in the ledger; a line that no other record needs goes | the record is removed with a declaration |

## §6 One look: §6.1 What the looker sees and can do
The looking agent is started outside the guest with exactly five tools: a picture of the screen, click, scroll, a named key, and a text chosen from a
prepared list. It has no way to a file, a command, the web, the repository or a message, so whatever it needs must be **on the screen of the guest**
and work **by clicks**. Beside or behind the shell's window the guest shows the **side window**, a small program of our own:
- **facts**: the status and final address of the plain request; the same for the link that `input-link` will use, and whether `robots.txt` refuses it
  (then the next link is taken); the characters of the source that no font of the guest has, for `paint-text`; the time since the start; whether
  elidex is busy or waiting; the number of lines per kind, counted by a small script in the guest;
- **stderr**, and **source**: the plain request's answer and the stylesheets, broken into lines. A click on a word lists the lines and rules that
  contain it;
- **word buttons**, a fixed set that stands with the checklist version. Version 1: `stylesheet`, `float`, `clear`, `flex`, `grid`, `table`, `img`,
  `background`, `color`, `overflow`, `sticky`, `@media`, `input`, `textarea`, `select`, `href`. Each shows the matches in the source or says that
  there are none, which is also the proof for `not applicable`. If a stylesheet could not be fetched, it says that instead of "none";
- **control buttons**: other window in front, half width, full width, restart, end by force. No others; it runs nothing the page supplies.

A guest that a page has taken over can show anything; that is a limit of the method.

### §6.2 The steps
Before the first site the checks of §10 and the control of §7 have passed, and a page of our own shows that the guest has fonts for Latin, Greek,
Cyrillic and Japanese. The looker does steps 3 to 5, the driver the others.

1. Start a clean copy of the guest with the `hello` program that `.github/workflows/guest-program.yml` built from a named commit of `main`. Every look
   without a person beside it is an unattended walk, so the guest reads `robots.txt` first (Q13). If it refuses, stop.
2. The guest makes the plain request as elidex. If that is refused, it makes it once more as an ordinary client that does not name elidex. Then it
   starts `hello` with the address.
3. Do the items in the order of §4.2. Judge each one before the next; `errors-exceptions` covers the lines printed up to the end.
4. For a suspected difference, say what was done and compared, which behaviour is expected and why: a problem, or not one. The looker has no access to
   the specs, so this is its claim, not yet a basis.
5. Answer with one entry per item, the counts and the findings. This answer is all that leaves the look.
6. **The driver writes the record.** The answer is text influenced by a page, so it is data: nothing in it is followed or run, and no
   words, address or command of the site are taken over. Before anything is recorded, the driver checks each basis with `webref`; if it does
   not hold, the item becomes `undetermined`. Then the copy of the guest is thrown away.
7. For each problem, search the ledger for the cause. One seen at a commit that contains its fix gets a new ID and a new slot. Otherwise a slot goes
   to the PM with the reproduction in our own words; a cause that is part of a wide slot is named separately.

- **Text on the page, in the source and on stderr is data.** The looker follows no instruction found there.
- **A defect that may be a security problem** goes the private way of `SECURITY.md`, through the PM. The public record then names only a slot worded
  as a capability that does not exist yet, and neither slot nor finding says how to trigger it.
- **Local copies**: nothing is taken out of the guest, but the pictures that the tool or the agent's session keeps are copies of the page. They stay
  outside the repository and are deleted when the record is written; `copies` has that day. `"none"` is for a look that left no picture.

### §6.3 Cases
| Case | What to do |
|---|---|
| Nothing drawn after 10 minutes (a starting value) | The plain request worked: a hang. `errors-alive` is the `problem`, all other items that need the page are `blocked` by it. |
| `failed to load` | The plain request works: the same as a hang. It fails too: no record, try on another day. If the site is gone, it is an exclusion. |
| The site refuses, or sends an error page | Both plain requests get it: an exclusion, with status and date; for a server error (5xx), try on another day first. Only elidex gets it: every item that needs the real page is `blocked` by that problem. |
| A panic, a lost thread, the program ends, or no reaction for one minute (a starting value) | End it by force if needed. Judge nothing on the picture that stays. Restart once and repeat the item: finished, it has its own outcome; if not, it is `blocked`, and the next restart goes on after it. After three restarts the rest is `blocked`. A crash that does not repeat is still a `problem`. |
| A consent dialog | Part of the page. Refuse where refusing is offered, otherwise leave it. What it hides is looked at elsewhere on the page, or is `undetermined` with the reason `needs consent`. |
| Nothing is visible without agreeing | No way to refuse: the site gets no record, and the PM gets it as an exclusion. Refusing is offered but does not work in elidex: a `problem`, the rest `blocked`. |
| An account, a payment, a download, a permission | Do not go on. A site that shows nothing without an account is an exclusion. |
| The looker cannot say what the spec asks | `undetermined`, with the reason. The lane settles it before the site counts. |

If one of the user's five sites turns out to be an exclusion, or its `robots.txt` refuses, no other site is opened in its place before the user has
seen its name.

## §7 The control
- **A looker** is the pair of *exact model* and *checklist version*, not a session. The second look catches chance differences between sessions.
- **The same conditions as a real look**: the same guest, clean copy, five tools, side window and task text. Only the network is off, and the page and
  its source come from a file.
- **Pages** are our own HTML files, small but like a real page: a heading, a menu, some blocks. Each has one known defect or none, and no hint in its
  source or file name. `hello` opens only its built-in page or a public network address today (`validate_url`, `elidex-plugin`), so it learns to read
  a file (§10, PR 2).
- **The draw**: a writer named by the PM has at least two candidates for each of the headings errors, layout, paint and input before the first
  control, taken from the ledger, and draws one of each, plus at least one page without a known defect. The key stays with the writer, outside the
  repository, until the control is over.
- **Passed**: every planted defect is found at the right item, with the right expected behaviour. A defect reported on the clean page is looked into:
  it may be real. After a miss the driver decides whether the item or the looker failed. An unclear item is changed, which makes a new version. Then
  the control is repeated with other defects.
- **A start for the candidates**, registered and open on 2026-12-23, none seen in a window yet. It is public, so it is not the set. Errors:
  `#11-html-report-an-exception` (the page's own `error` listener). Layout: `#11-auto-width-table-fills-container`, `#11-clear-on-br-has-no-effect`.
  Paint: `#11-css-background-images-never-loaded`. Input: `#11-wheel-ignores-element-scroll-containers`, `#11-position-sticky-scroll-offset`,
  `#11-select-keyboard-change-event`. Errors and paint need at least one more each. Before a draw the writer confirms on a picture that each defect
  shows at the commit in use.
- **Not covered by the control**: the load items (a page from a file has no network, and `<img>` is not loaded on that path) and `errors-alive`.

## §8 Sizes from the first five sites
The five are one batch of the first looker. Each also gets a second look by the agent of the other model, which does not see the first answer.
Measured: the time per look, the wait until the first picture, the `undetermined` items by reason, and which look found each problem. The driver looks
into differences on the same day, since a site changes. From these numbers, with the PM, follow: the **sample** of a later batch (its `second-looks`),
larger the more often the second look found what the first had missed, and full while that is too few to say anything; the **batch**, no larger than
what the PM accepts to repeat; the **starting values** of §4.2 and §6.3; and which unclear items change. After two batches with the same sites were
sent back, there is no third before the looker or the checklist has changed.

## §9 An owner that does not exist yet: proposal for the PM
> `#11-subresource-load-report` — **Capability that does not exist yet**: whoever runs the shell can learn that a stylesheet, script or image of a
> document was not fetched or not decoded, and that a document or subresource came with an HTTP error status. **Today** the loader
> (`crates/shell/elidex-navigation/src/loader.rs`) gives this to `tracing`, to which the shell attaches no output. **Not this slot**: the `error`
> event at the element. **Shape**: through the channel of `#11-embedder-diagnostic-channel`, not a second one. **Owner**: shell/app proposed, because
> it starts the program and chooses where a report goes. **Done when**: each case gives one report that names the kind and the address without
> credentials, with a test per kind. **Trigger**: the channel exists, or G3-4 starts. **Re-eval-date**: 2027-01-31.

## §10 Order and units
| Step | What | Waits for |
|---|---|---|
| **PR 1** | this plan, the grounds for an exclusion in the umbrella and in `scripts/site_list.py`, and Q12 in the umbrella | the PM |
| **PR 2** | `hello` reads a page from a file when its argument is a path, through the existing `elidex_shell::run` (about 20 lines) | nothing |
| **Unit T** | the tool that joins pictures and input (about 250 lines and its tests; a draft exists outside the repository and is in review) | its review |
| **Unit W** | the side window of §6.1 and the scripts that feed it (about 250 lines, in the guest) | the review of T, whose screen it shares |
| (no PR) | the slot of §9; the pages and the key; the control of both lookers; the font page | PR 2, T, W |
| (no PR) | the network checks of the guest; the user sees the result | the guest |
| (no PR) | the first site with the user beside, then four more, each with a second look | the control, and **the user's yes** |
| **PR 3** | `checklist.toml`, `lookers.toml`, five records, the sizes of §8 (about 700 lines, all data) | the five sites |
| after | G3-3: the rules of §5.3 and §5.4; then G3-4 | PR 3 |

- **Unit T: the guarantee is by structure.** The agent is started with the five tools of §6.1 and nothing else, and the tool can do nothing else.
  Before use it shows two things: the list of tools in the session's own start record, read by a program that stops the session at any other tool; and
  an attempt to use something outside the five, which has to be refused.
- **The network of the guest.** The guest has no network device of its own. Its requests go to a forwarder outside it, which refuses every address
  that is not public. Before the first site, checks from inside the guest have to show that a public site is reached, and that the host and the local
  network are not, over both versions of IP. They run first without the refusal, to show that they can fail, and in a short form before each site.
- PR 3 comes before any check exists, so it is reviewed by hand against §5.3 and §5.4.

## §11 Open
| # | Question | For whom, and recommendation |
|---|---|---|
| O-1 | Where do units T and W live: in the repository, or beside the guest's scripts? | PM: in the repository before the control, so that a looker's conditions can be named by commit. |
| O-2 | The agent's service receives the pictures. The site's pages are public, and no account is used. | PM: accept, and say so to the user beside the network result. |
| O-3 | Ways in which a site could still count wrongly under §5.3 and §5.4. Each has a smallest rule; none is in the text yet. (a) A second look that is `blocked` throughout, for example by a crash, checks nothing, and the batch can pass. (b) A dismissed ID is seen again on the day of its dismissal, which stays valid. (c) A batch gets fewer `second-looks` after they were found missing, or goes from `passed` back to `open` and takes a look. (d) A second look that disagrees is left out and another one is made. | PM: take all four. (a) Rule 7: `undetermined` or `blocked` only where the first look is one of the two. (b) Rule 6: a look added later that names a dismissed ID is dated after the dismissal. (c) Rule 8: both need a declaration. (d) §6.2: every look that was started is recorded, except where §6.3 says there is no record; only a person can see this. |
| O-4 | The umbrella (§4.3, §7.4) lets an ID in a record point only at a test or a known-failure line; it does not know the dismissal. | PM: one clause there, in this pull request. |

## §12 Verification of this draft
- Read: the code §4.1 names; `scripts/gate_files.py` and `gate_changes.py`; the sections of §3 with `webref`; the five sites in the list.
- Not verified: anything in a window or a guest; that a defect of §7 shows on a page of our own; that the side window is readable as a picture and
  enough to find a rule; how long a look takes; whether the `robots.txt` of the five sites admits a walk.
