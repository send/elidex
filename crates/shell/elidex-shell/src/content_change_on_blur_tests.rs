//! Change-on-blur user provenance (HTML §6.6.4 focus update steps step 2.1,
//! §4.10.5.5 Common event behaviors): whether `change` fires at a blur is
//! `elidex_form::take_change_on_blur`'s verdict, and `input` fires for a user
//! action only when it changed the value.
//!
//! Plans: `docs/plans/2026-11-change-on-blur-user-provenance.md` §6 (cells
//! C1–C29), `docs/plans/2026-11-focus-fixup-change-on-blur-baseline.md` §5 (cells
//! DC-n, PB-n) and the re-derivation
//! `docs/plans/2026-11-change-on-blur-spec-rederivation.md` (§6.1). User input is driven through `handle_key` /
//! `handle_ime`, UA focus moves through `content::focus::set_focus` /
//! `blur_current`, script steps through `eval_script`. Events are observed by
//! listeners that append to a log mirrored into `<body data-log>`, read back
//! Rust-side with `probe_body_attr` (no extra script bracket).

use elidex_form::FormControlState;

use super::event_handlers::handle_key;
use super::focus::{blur_current, set_focus};
use super::ime::handle_ime;
use super::test_support::{
    build_test_content_state, entity, eval, event_log, log_listener_js, set_test_clipboard,
    user_key, Browser,
};
use super::ContentState;
use crate::ipc::{ImeKind, ModifierState};

/// The events every logged control reports. `input` carries its `inputType`.
const LOGGER: &str = concat!(
    log_listener_js!(),
    "const fmt = (t, e) => (t === 'input' ? 'input:' + e.inputType : t); \
    for (const el of document.querySelectorAll('input, textarea')) { \
      for (const t of ['input', 'change', 'blur', 'focusout', 'compositionend']) { \
        listen(el, t, fmt); \
      } \
    }"
);

/// Build a content state over `body` (inner HTML of `<body>`) and install the
/// event logger on every `<input>` / `<textarea>`.
fn setup(body: &str) -> (ContentState, Browser) {
    let html = format!("<!DOCTYPE html><html><body>{body}</body></html>");
    let (mut state, browser) = build_test_content_state(&html, "");
    eval(&mut state.pipeline, LOGGER);
    (state, browser)
}

/// The UA focus path (`set_focus`, the shell sink's canonical transition).
fn ua_focus(state: &mut ContentState, id: &str) {
    let e = entity(state, id);
    set_focus(&mut state.pipeline, e);
}

/// A user Cmd+`k` (clipboard / select-all chords) at the focused element.
fn cmd_key(state: &mut ContentState, k: &str) {
    let mods = ModifierState {
        meta: true,
        ..ModifierState::default()
    };
    handle_key(state, "keydown", k, "", false, mods);
}

/// Clear the event log.
fn clear_log(state: &mut ContentState) {
    eval(
        &mut state.pipeline,
        "__log = []; document.body.setAttribute('data-log', '');",
    );
}

/// Read `#id`'s [`FormControlState`] through `f`.
fn with_fcs<T>(state: &ContentState, id: &str, f: impl FnOnce(&FormControlState) -> T) -> T {
    let e = entity(state, id);
    let fcs = state
        .pipeline
        .dom
        .world()
        .get::<&FormControlState>(e)
        .expect("form control state");
    f(&fcs)
}

fn value(state: &ContentState, id: &str) -> String {
    with_fcs(state, id, |f| f.value().into_owned())
}

/// Whether the log holds an event named `name` (an `input:<inputType>` entry
/// counts as `input`).
fn has_event(state: &ContentState, name: &str) -> bool {
    event_log(&state.pipeline)
        .split(',')
        .any(|t| t.split(':').next() == Some(name))
}

/// A script `#b.value = v`.
fn script_set_value(state: &mut ContentState, v: &str) {
    eval(
        &mut state.pipeline,
        &format!("document.getElementById('b').value = '{v}';"),
    );
}

/// A script `#b.setSelectionRange(a, b)`.
fn select(state: &mut ContentState, a: usize, b: usize) {
    eval(
        &mut state.pipeline,
        &format!("document.getElementById('b').setSelectionRange({a}, {b});"),
    );
}

fn has_change(state: &ContentState) -> bool {
    has_event(state, "change")
}

fn has_input(state: &ContentState) -> bool {
    has_event(state, "input")
}

/// `<b>` (the control under test, `tag`) followed by a plain `<input id=c>`.
fn pair(tag: &str, attrs: &str, content: &str) -> String {
    if tag == "textarea" {
        format!("<textarea id=b {attrs}>{content}</textarea><input id=c>")
    } else {
        format!("<input id=b {attrs} value=\"{content}\"><input id=c>")
    }
}

// ---- Commit (1): controls green at HEAD ----------------------------------

/// C2: a user edit then a UA blur fires `input`, `change`, `blur`, `focusout`.
#[test]
fn c2_ua_blur_change_for_user_edit() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    ua_focus(&mut s, "b");
    clear_log(&mut s);
    user_key(&mut s, "a");
    ua_focus(&mut s, "c");
    assert_eq!(
        event_log(&s.pipeline),
        "input:insertText,change,blur,focusout"
    );
}

/// C4 (M1): user edit, then a script write; `change` fires.
fn c4(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    user_key(&mut s, "a");
    script_set_value(&mut s, "third");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        has_change(&s),
        "M1: change fires ({})",
        event_log(&s.pipeline)
    );
}

#[test]
fn c4_ua_blur_after_user_edit_then_script_write_input() {
    c4("input");
}

#[test]
fn c4_ua_blur_after_user_edit_then_script_write_textarea() {
    c4("textarea");
}

/// C5 (M2): user edit, then a script write restoring the focus-time value; no `change`.
fn c5(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    user_key(&mut s, "a");
    script_set_value(&mut s, "");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        !has_change(&s),
        "M2: no change ({})",
        event_log(&s.pipeline)
    );
}

#[test]
fn c5_ua_blur_after_user_edit_then_script_restore_input() {
    c5("input");
}

#[test]
fn c5_ua_blur_after_user_edit_then_script_restore_textarea() {
    c5("textarea");
}

/// C10: an IME commit fires `compositionend`, `input`, and marks (blur → `change`).
/// → `#11-ime-commit-event-order-and-input-type`
#[test]
fn c10_ime_commit_marks_and_fires_input() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    ua_focus(&mut s, "b");
    clear_log(&mut s);
    handle_ime(&mut s, ImeKind::Commit("あ".to_string()));
    assert_eq!(
        event_log(&s.pipeline),
        "compositionend,input:insertFromComposition"
    );
    ua_focus(&mut s, "c");
    assert!(
        has_change(&s),
        "IME commit is a user change ({})",
        event_log(&s.pipeline)
    );
}

/// C13: VM `focus()` seeds; a user edit then a UA blur fires `change`.
#[test]
fn c13_vm_focus_then_user_edit_fires_change() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    eval(&mut s.pipeline, "document.getElementById('b').focus();");
    user_key(&mut s, "a");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(has_change(&s), "{}", event_log(&s.pipeline));
}

/// C15: C2 on `<textarea>` with Enter.
#[test]
fn c15_textarea_user_edit_fires_change() {
    let (mut s, _b) = setup(&pair("textarea", "", ""));
    ua_focus(&mut s, "b");
    clear_log(&mut s);
    user_key(&mut s, "Enter");
    ua_focus(&mut s, "c");
    assert_eq!(
        event_log(&s.pipeline),
        "input:insertLineBreak,change,blur,focusout"
    );
}

/// C17 (M6): script `x`; type `a`; script `y`; blur → `change`.
fn c17(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    script_set_value(&mut s, "x");
    user_key(&mut s, "a");
    script_set_value(&mut s, "y");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(has_change(&s), "M6: change ({})", event_log(&s.pipeline));
}

#[test]
fn c17_script_write_user_edit_script_write_input() {
    c17("input");
}

#[test]
fn c17_script_write_user_edit_script_write_textarea() {
    c17("textarea");
}

/// C18 (M7): type `a`; Backspace; blur → no `change`.
fn c18(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    user_key(&mut s, "a");
    user_key(&mut s, "Backspace");
    assert_eq!(value(&s, "b"), "");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        !has_change(&s),
        "M7: no change ({})",
        event_log(&s.pipeline)
    );
}

#[test]
fn c18_user_edit_then_revert_input() {
    c18("input");
}

#[test]
fn c18_user_edit_then_revert_textarea() {
    c18("textarea");
}

/// C19 (M8): type `a`; blur (`change`); focus; script `x`; type `b`; blur (`change`).
fn c19(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    user_key(&mut s, "a");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(has_change(&s), "M8 first blur ({})", event_log(&s.pipeline));
    ua_focus(&mut s, "b");
    script_set_value(&mut s, "x");
    user_key(&mut s, "b");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        has_change(&s),
        "M8 second blur ({})",
        event_log(&s.pipeline)
    );
}

#[test]
fn c19_second_focus_reseeds_first_focus_value_before_user_edit_input() {
    c19("input");
}

#[test]
fn c19_second_focus_reseeds_first_focus_value_before_user_edit_textarea() {
    c19("textarea");
}

// ---- Commit (2): `input` iff the user changed the value -------------------

/// The caret position of `#id`.
fn cursor(state: &ContentState, id: &str) -> usize {
    with_fcs(state, id, FormControlState::cursor_pos)
}

/// A script `value = "ab"` before focus leaves the caret at the end (the
/// setter's cursor move), so ArrowLeft has somewhere to go. (A collapsed VM `setSelectionRange(1, 1)`
/// does not move elidex's caret, `cursor_pos`, so it cannot set this up:
/// `#11-text-control-set-selection-range-caret`.)
fn focus_with_caret_at_end(state: &mut ContentState) {
    script_set_value(state, "ab");
    ua_focus(state, "b");
    assert_eq!(cursor(state, "b"), 2, "caret at the end");
}

/// C8 (N1): ArrowLeft moves the caret but leaves the value; no `input`.
#[test]
fn c8_arrow_key_fires_no_input() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    focus_with_caret_at_end(&mut s);
    clear_log(&mut s);
    user_key(&mut s, "ArrowLeft");
    assert_eq!(cursor(&s, "b"), 1, "the arrow moved the caret");
    assert_eq!(value(&s, "b"), "ab");
    assert!(
        !has_input(&s),
        "no input for a caret move ({})",
        event_log(&s.pipeline)
    );
}

/// C11: an IME commit into a full `maxlength` control inserts nothing; no `input`.
#[test]
fn c11_ime_commit_with_full_maxlength_fires_no_input() {
    let (mut s, _b) = setup(&pair("input", "maxlength=1", "z"));
    ua_focus(&mut s, "b");
    select(&mut s, 1, 1);
    clear_log(&mut s);
    handle_ime(&mut s, ImeKind::Commit("あ".to_string()));
    assert_eq!(value(&s, "b"), "z");
    assert_eq!(
        event_log(&s.pipeline),
        "compositionend",
        "compositionend only"
    );
}

/// The committed text is cut where `maxlength`, in UTF-16 code units, leaves no room for
/// the next character (HTML §4.10.19.3).
#[test]
fn an_ime_commit_is_cut_by_code_units() {
    for (maxlength, expected) in [("maxlength=2", "z"), ("maxlength=3", "z😀")] {
        let (mut s, _b) = setup(&pair("input", maxlength, "z"));
        ua_focus(&mut s, "b");
        select(&mut s, 1, 1);
        handle_ime(&mut s, ImeKind::Commit("😀x".to_string()));
        assert_eq!(value(&s, "b"), expected, "{maxlength}");
    }
}

/// A commit takes the place of the selection as far as it has room. With no room, the
/// value and the selection stay. The commit of no text deletes the selection.
#[test]
fn an_ime_commit_over_a_selection() {
    let changed = "compositionend,input:insertFromComposition";
    for (tag, maxlength, text, expected, log) in [
        ("input", "maxlength=1", "😀", "z", "compositionend"),
        ("input", "maxlength=2", "😀x", "😀", changed),
        ("input", "maxlength=1", "", "", changed),
        ("textarea", "maxlength=4", "😀\r\nx", "😀\nx", changed),
    ] {
        let (mut s, _b) = setup(&pair(tag, maxlength, "z"));
        ua_focus(&mut s, "b");
        select(&mut s, 0, 1);
        clear_log(&mut s);
        handle_ime(&mut s, ImeKind::Commit(text.to_string()));
        assert_eq!(value(&s, "b"), expected, "{maxlength} {text:?}");
        assert_eq!(event_log(&s.pipeline), log, "{maxlength} {text:?}");
        if expected == "z" {
            let control = entity(&s, "b");
            let world = s.pipeline.dom.world();
            let range = world.get::<&FormControlState>(control).unwrap();
            assert_eq!(range.safe_selection_range(), (0, 1));
        }
    }
}

/// `input` follows the raw value of a `<textarea>` (HTML §4.10.11), and `change` at the
/// blur its API value, in which the newlines are normalized.
#[test]
fn an_edit_of_only_the_form_of_a_newline_fires_input_and_no_change() {
    for (raw, limits, input) in [
        ("\\r\\n", "", true),
        ("\\r\\n", "minlength=2 maxlength=4", true),
        ("\\n", "", false),
        ("\\n", "maxlength=4", false),
    ] {
        for paste in [true, false] {
            let (mut s, _b) = setup(&pair("textarea", limits, ""));
            script_set_value(&mut s, raw);
            ua_focus(&mut s, "b");
            cmd_key(&mut s, "a");
            clear_log(&mut s);
            let expected = if paste {
                set_test_clipboard("\r\n");
                cmd_key(&mut s, "v");
                "input:insertFromPaste"
            } else {
                handle_ime(&mut s, ImeKind::Commit("\r\n".to_string()));
                "input:insertFromComposition"
            };
            let case = format!("{raw} {limits} {paste}");
            assert_eq!(value(&s, "b"), "\n", "{case}");
            assert_eq!(event_log(&s.pipeline).contains(expected), input, "{case}");
            assert_eq!(has_input(&s), input, "{case}");
            ua_focus(&mut s, "c");
            assert!(has_event(&s, "blur") && !has_change(&s), "{case}");
        }
    }
}

/// C12 (N2): ArrowLeft in a `readonly` control moves the caret; no `input`.
#[test]
fn c12_readonly_navigation_fires_no_input() {
    let (mut s, _b) = setup(&pair("input", "readonly", ""));
    focus_with_caret_at_end(&mut s);
    clear_log(&mut s);
    user_key(&mut s, "ArrowLeft");
    assert_eq!(cursor(&s, "b"), 1, "readonly navigation moved the caret");
    assert_eq!(value(&s, "b"), "ab");
    assert!(!has_input(&s), "no input ({})", event_log(&s.pipeline));
}

/// C27: paste into a `readonly` control leaves the value; no `input`.
fn c27(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "readonly", "ab"));
    set_test_clipboard("q");
    ua_focus(&mut s, "b");
    clear_log(&mut s);
    cmd_key(&mut s, "v");
    assert_eq!(value(&s, "b"), "ab");
    assert!(!has_input(&s), "no input ({})", event_log(&s.pipeline));
}

#[test]
fn c27_paste_into_readonly_fires_no_input_input() {
    c27("input");
}

#[test]
fn c27_paste_into_readonly_fires_no_input_textarea() {
    c27("textarea");
}

/// C28: paste into a full `maxlength` control leaves the value; no `input`.
fn c28(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "maxlength=1", "z"));
    set_test_clipboard("q");
    ua_focus(&mut s, "b");
    select(&mut s, 1, 1);
    clear_log(&mut s);
    cmd_key(&mut s, "v");
    assert_eq!(value(&s, "b"), "z");
    assert!(!has_input(&s), "no input ({})", event_log(&s.pipeline));
}

#[test]
fn c28_paste_into_full_maxlength_fires_no_input_input() {
    c28("input");
}

#[test]
fn c28_paste_into_full_maxlength_fires_no_input_textarea() {
    c28("textarea");
}

/// C30: the positive control for §4.2 row 3 (C27 / C28 are negative only) — a
/// paste that changes the value fires `input` (`insertFromPaste`), marks, and the
/// following blur fires `change`.
#[test]
fn c30_paste_changes_value_fires_input_and_change() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    set_test_clipboard("hi");
    ua_focus(&mut s, "b");
    clear_log(&mut s);
    cmd_key(&mut s, "v");
    assert_eq!(value(&s, "b"), "hi");
    assert_eq!(event_log(&s.pipeline), "input:insertFromPaste");
    ua_focus(&mut s, "c");
    assert!(
        has_change(&s),
        "paste is a user change ({})",
        event_log(&s.pipeline)
    );
}

/// C29: cut writes the clipboard, fires `input` (`deleteByCut`) and marks.
#[test]
fn c29_cut_marks_and_fires_input() {
    let (mut s, _b) = setup(&pair("input", "", "ab"));
    set_test_clipboard("");
    ua_focus(&mut s, "b");
    select(&mut s, 0, 1);
    clear_log(&mut s);
    cmd_key(&mut s, "x");
    assert_eq!(
        super::test_support::test_clipboard_text().as_deref(),
        Some("a")
    );
    assert_eq!(value(&s, "b"), "b");
    assert_eq!(event_log(&s.pipeline), "input:deleteByCut");
    ua_focus(&mut s, "c");
    assert!(
        has_change(&s),
        "cut is a user change ({})",
        event_log(&s.pipeline)
    );
}

// ---- The mark decides; the judgement compares with the first-focus value and the value before the first user edit ----

/// C1 (M0) / C14: a script write to a UA-focused control, then a UA blur; no `change`.
fn c1(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    script_set_value(&mut s, "x");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(has_event(&s, "blur"), "{}", event_log(&s.pipeline));
    assert!(
        !has_change(&s),
        "M0: no change ({})",
        event_log(&s.pipeline)
    );
}

#[test]
fn c1_ua_blur_no_change_for_script_written_value() {
    c1("input");
}

/// C14: C1 on `<textarea>`.
#[test]
fn c14_textarea_ua_blur_no_change_for_script_written_value() {
    c1("textarea");
}

/// C3: C1 with the blur through `blur_current` (the unfocusing steps).
#[test]
fn c3_blur_current_no_change_for_script_written_value() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    ua_focus(&mut s, "b");
    script_set_value(&mut s, "x");
    clear_log(&mut s);
    blur_current(&mut s.pipeline);
    assert!(has_event(&s, "blur"), "{}", event_log(&s.pipeline));
    assert!(
        !has_change(&s),
        "M0: no change ({})",
        event_log(&s.pipeline)
    );
}

/// DC-1 (was C6): script `x`; user Backspace (value back to the first-focus
/// value `""`); blur → no `change` (HTML §6.6.4 focus update steps step 2.1:
/// the value equals what it was when the control was first focused).
fn dc1(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    script_set_value(&mut s, "x");
    user_key(&mut s, "Backspace");
    assert_eq!(value(&s, "b"), "");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        !has_change(&s),
        "the value equals the first-focus value ({})",
        event_log(&s.pipeline)
    );
}

#[test]
fn dc1_script_write_then_user_revert_to_first_focus_value_input() {
    dc1("input");
}

#[test]
fn dc1_script_write_then_user_revert_to_first_focus_value_textarea() {
    dc1("textarea");
}

/// C9 (M5): ArrowLeft, then a script write, then a UA blur; no `change`.
#[test]
fn c9_arrow_key_then_script_write_no_change() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    focus_with_caret_at_end(&mut s);
    user_key(&mut s, "ArrowLeft");
    assert_eq!(cursor(&s, "b"), 1, "the arrow moved the caret");
    script_set_value(&mut s, "x");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        !has_change(&s),
        "M5: no change ({})",
        event_log(&s.pipeline)
    );
}

/// C16: a mark left by VM `blur()` does not survive the VM `focus()` re-seed.
#[test]
fn c16_stale_mark_does_not_survive_refocus() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    ua_focus(&mut s, "b");
    user_key(&mut s, "a");
    eval(
        &mut s.pipeline,
        "const b = document.getElementById('b'); b.blur(); b.focus(); b.value = 'x';",
    );
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(!has_change(&s), "no change ({})", event_log(&s.pipeline));
}

/// C20 (M9, W1 / W2; DC-2): D-3, class (b) — the user returns to the script-written
/// value; no second `change`.
fn c20(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    user_key(&mut s, "a");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(has_change(&s), "M9 first blur ({})", event_log(&s.pipeline));
    ua_focus(&mut s, "b");
    script_set_value(&mut s, "x");
    user_key(&mut s, "y");
    user_key(&mut s, "Backspace");
    assert_eq!(value(&s, "b"), "x");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        !has_change(&s),
        "M9 second blur ({})",
        event_log(&s.pipeline)
    );
}

#[test]
fn c20_user_returns_to_script_written_value_input() {
    c20("input");
}

#[test]
fn c20_user_returns_to_script_written_value_textarea() {
    c20("textarea");
}

/// D-3, class (b) — a script write, then a net-zero user edit: UA focus; `writer` changes the value to `expected`;
/// user `z`, Backspace (back to `expected`); UA blur → no `change`.
fn writer_then_net_zero_user_edit(body: &str, before_focus: &str, writer: &str, expected: &str) {
    let (mut s, _b) = setup(body);
    if !before_focus.is_empty() {
        eval(&mut s.pipeline, before_focus);
    }
    ua_focus(&mut s, "b");
    eval(&mut s.pipeline, writer);
    assert_eq!(value(&s, "b"), expected, "the writer ran: {writer}");
    user_key(&mut s, "z");
    user_key(&mut s, "Backspace");
    assert_eq!(value(&s, "b"), expected);
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        !has_change(&s),
        "{writer}: no change ({})",
        event_log(&s.pipeline)
    );
}

/// C21 (W3; DC-3): D-3, class (b) — the net-zero user edit after a script
/// write fires no `change`.
#[test]
fn c21_textarea_default_value_write_net_zero_user_edit() {
    writer_then_net_zero_user_edit(
        "<textarea id=b>p</textarea><input id=c>",
        "",
        "document.getElementById('b').defaultValue = 'q';",
        "q",
    );
}

/// C22 (W4; DC-4): D-3, class (b) — the net-zero user edit after a script
/// write fires no `change`.
#[test]
fn c22_value_attribute_write_net_zero_user_edit() {
    writer_then_net_zero_user_edit(
        "<input id=b value=\"p\"><input id=c>",
        "",
        "document.getElementById('b').setAttribute('value', 'q');",
        "q",
    );
}

/// C23 (W5; DC-5): D-3, class (b) — the net-zero user edit after a script
/// write fires no `change`.
#[test]
fn c23_type_change_sanitize_net_zero_user_edit() {
    writer_then_net_zero_user_edit(
        "<input id=b value=\" a\"><input id=c>",
        "",
        "document.getElementById('b').type = 'url';",
        "a",
    );
}

/// C24 (W6; DC-9): D-3, class (b) — the net-zero user edit after a script
/// write fires no `change`.
#[test]
fn c24_email_multiple_toggle_net_zero_user_edit() {
    writer_then_net_zero_user_edit(
        "<input id=b type=email value=\"a@b, c@d\"><input id=c>",
        "",
        "document.getElementById('b').setAttribute('multiple', '');",
        "a@b,c@d",
    );
}

/// C25 (W7; DC-6): D-3, class (b) — the net-zero user edit after a script
/// write fires no `change`.
#[test]
fn c25_set_range_text_net_zero_user_edit() {
    writer_then_net_zero_user_edit(
        "<input id=b value=\"p\"><input id=c>",
        "",
        "document.getElementById('b').setRangeText('q', 0, 0);",
        "qp",
    );
}

/// C26 (W8; DC-7): D-3, class (b) — the net-zero user edit after a script
/// write fires no `change`.
#[test]
fn c26_form_reset_net_zero_user_edit() {
    writer_then_net_zero_user_edit(
        "<form id=f><input id=b value=\"d\"></form><input id=c>",
        "document.getElementById('b').value = 'x';",
        "document.getElementById('f').reset();",
        "d",
    );
}

// ---- The first-focus value is the reference (DF-1) -----------------------
// (`docs/plans/2026-11-focus-fixup-change-on-blur-baseline.md`, B-4 / B-5)

/// DC-1v: the same as DC-1, focus established by VM `focus()` (slot req 3):
/// script `x`; user Backspace; blur → no `change`.
#[test]
fn dc1v_vm_focus_then_script_write_then_user_revert() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    eval(&mut s.pipeline, "document.getElementById('b').focus();");
    script_set_value(&mut s, "x");
    user_key(&mut s, "Backspace");
    assert_eq!(value(&s, "b"), "");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        !has_change(&s),
        "the value equals the first-focus value ({})",
        event_log(&s.pipeline)
    );
}

/// DC-8: script `x`; user types `a` (`"xa"`) then deletes twice (`""`); blur →
/// no `change` (the value is back to the first-focus value).
fn dc8(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    script_set_value(&mut s, "x");
    user_key(&mut s, "a");
    assert_eq!(value(&s, "b"), "xa");
    user_key(&mut s, "Backspace");
    user_key(&mut s, "Backspace");
    assert_eq!(value(&s, "b"), "");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        !has_change(&s),
        "the value equals the first-focus value ({})",
        event_log(&s.pipeline)
    );
}

#[test]
fn dc8_script_write_user_type_then_delete_to_first_focus_value_input() {
    dc8("input");
}

#[test]
fn dc8_script_write_user_type_then_delete_to_first_focus_value_textarea() {
    dc8("textarea");
}

/// A `focus` listener on `#b` that sets `b.value = 'x'`.
fn focus_listener_writes_x(state: &mut ContentState) {
    eval(
        &mut state.pipeline,
        "const fb = document.getElementById('b'); \
         fb.addEventListener('focus', () => { fb.value = 'x'; });",
    );
}

/// DC-10: a `focus` listener writes `x`; the user deletes it (`""`); blur → no
/// `change`. The first-focus value is taken at the designation (step 4.1),
/// before the listener runs (R-1), so `""` equals it.
#[test]
fn dc10_focus_listener_write_then_user_revert() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    focus_listener_writes_x(&mut s);
    ua_focus(&mut s, "b");
    assert_eq!(value(&s, "b"), "x", "the focus listener ran");
    user_key(&mut s, "Backspace");
    assert_eq!(value(&s, "b"), "");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(
        !has_change(&s),
        "the value equals the first-focus value ({})",
        event_log(&s.pipeline)
    );
}

/// DC-10n: a `focus` listener writes `x`; the user does nothing; blur → no
/// `change` (a non-user write alone never fires one, §4.10.5.5).
#[test]
fn dc10n_focus_listener_write_without_user_edit_no_change() {
    let (mut s, _b) = setup(&pair("input", "", ""));
    focus_listener_writes_x(&mut s);
    ua_focus(&mut s, "b");
    assert_eq!(value(&s, "b"), "x", "the focus listener ran");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(has_event(&s, "blur"), "{}", event_log(&s.pipeline));
    assert!(!has_change(&s), "no change ({})", event_log(&s.pipeline));
}

/// DC-17: script `x`; user types `a`, deletes it (`"x"`, net zero); script `y`;
/// blur → `change` (`"y"` differs from the first-focus value `""` and from the
/// value just before the first user edit, `"x"`).
fn dc17(tag: &str) {
    let (mut s, _b) = setup(&pair(tag, "", ""));
    ua_focus(&mut s, "b");
    script_set_value(&mut s, "x");
    user_key(&mut s, "a");
    user_key(&mut s, "Backspace");
    assert_eq!(value(&s, "b"), "x");
    script_set_value(&mut s, "y");
    clear_log(&mut s);
    ua_focus(&mut s, "c");
    assert!(has_change(&s), "change ({})", event_log(&s.pipeline));
}

#[test]
fn dc17_script_user_net_zero_script_input() {
    dc17("input");
}

#[test]
fn dc17_script_user_net_zero_script_textarea() {
    dc17("textarea");
}

// ---- The population is the element; the kind is read at focus loss -------
// (`docs/plans/2026-11-focus-fixup-change-on-blur-baseline.md`, DF-2)

/// A script `#b.type = t`.
fn script_set_type(state: &mut ContentState, t: &str) {
    eval(
        &mut state.pipeline,
        &format!("document.getElementById('b').type = '{t}';"),
    );
}

/// DC-14: a control focused as a checkbox, then flipped to text, then user-edited,
/// fires `input` then `change` at blur (step 2.1's conjuncts hold at focus
/// loss; `"a"` differs from the first-focus value `""`).
#[test]
fn dc14_checkbox_focused_then_text_then_user_edit() {
    let (mut s, _b) = setup("<input id=b type=checkbox><input id=c>");
    ua_focus(&mut s, "b");
    script_set_type(&mut s, "text");
    assert_eq!(value(&s, "b"), "");
    clear_log(&mut s);
    user_key(&mut s, "a");
    ua_focus(&mut s, "c");
    assert_eq!(
        event_log(&s.pipeline),
        "input:insertText,change,blur,focusout"
    );
}

/// The DC-15/16/18/19 flow: a pair `#b` (text) / `#c`; focus `#b`; the user
/// types `key`; script sets `type` to each of `types` in turn; the log is
/// cleared. Returns the state (and the browser, which must outlive it) for the
/// call site to assert values and blur.
fn edit_then_retype(key: &str, types: &[&str]) -> (ContentState, Browser) {
    let (mut s, b) = setup(&pair("input", "", ""));
    ua_focus(&mut s, "b");
    user_key(&mut s, key);
    for t in types {
        script_set_type(&mut s, t);
    }
    clear_log(&mut s);
    (s, b)
}

/// DC-15: text → Number after a user edit: `change` applies to Number, the
/// user changed the value while focused, `"1"` differs from `""`.
#[test]
fn dc15_text_to_number_after_user_edit() {
    let (mut s, _b) = edit_then_retype("1", &["number"]);
    assert_eq!(value(&s, "b"), "1");
    ua_focus(&mut s, "c");
    assert!(has_change(&s), "change ({})", event_log(&s.pipeline));
}

/// DC-16 (control): text → Checkbox after a user edit: the Checkbox state
/// defines an input activation behavior, so no `change` at blur.
#[test]
fn dc16_text_to_checkbox_after_user_edit_no_change() {
    let (mut s, _b) = edit_then_retype("a", &["checkbox"]);
    ua_focus(&mut s, "c");
    assert!(!has_change(&s), "no change ({})", event_log(&s.pipeline));
}

/// DC-18: a round trip text → checkbox → text after a user edit: the value
/// stays `"a"` and the kind at focus loss is Text, so `change` fires.
#[test]
fn dc18_round_trip_through_checkbox() {
    let (mut s, _b) = edit_then_retype("a", &["checkbox", "text"]);
    assert_eq!(value(&s, "b"), "a");
    ua_focus(&mut s, "c");
    assert!(has_change(&s), "change ({})", event_log(&s.pipeline));
}

/// DC-19: a round trip text → color → text after a user edit: the sanitization
/// writes `"#000000"`, which differs from the value just before the first user
/// edit (`""`, the re-derivation's D-3), so `change` fires.
#[test]
fn dc19_round_trip_through_color() {
    let (mut s, _b) = edit_then_retype("a", &["color"]);
    assert_eq!(value(&s, "b"), "#000000");
    script_set_type(&mut s, "text");
    assert_eq!(value(&s, "b"), "#000000");
    ua_focus(&mut s, "c");
    assert!(has_change(&s), "change ({})", event_log(&s.pipeline));
}
