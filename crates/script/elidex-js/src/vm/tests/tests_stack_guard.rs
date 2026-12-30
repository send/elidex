//! Recursion that nests the interpreter on the Rust stack ends in a
//! `RangeError` (`elidex_stack::ensure_stack`, checked by `resource_limit::check_entry`).
//!
//! A missing check overflows the stack, which aborts the test process.  Each
//! body therefore runs on a thread of its own with a known stack size: 2 MiB,
//! less than the `elidex_plugin::SCRIPT_THREAD_STACK_SIZE` page script gets.

use super::super::error::STACK_EXHAUSTED_MSG;
use super::super::resource_limit::MAX_JS_FRAMES;
use super::super::value::JsValue;
use super::super::Vm;
use elidex_stack::test_seam;

const PAGE_THREAD: usize = 2 * 1024 * 1024;

pub(super) fn on_thread<R: Send + 'static>(
    bytes: usize,
    body: impl FnOnce() -> R + Send + 'static,
) -> R {
    std::thread::Builder::new()
        .stack_size(bytes)
        .spawn(body)
        .unwrap()
        .join()
        .unwrap()
}

/// Endless recursion through the two entries into the interpreter.
const ENDLESS: &[(&str, &str)] = &[
    ("native callback", "function f() { [1].map(f); } f();"),
    (
        "reviver",
        "function r(k, v) { return k === '' ? JSON.parse('[1]', r) : v; } JSON.parse('[1]', r);",
    ),
    ("getter", "const o = { get x() { return this.x; } }; o.x;"),
    (
        "super()",
        "class B { constructor() { new C(); } }
         class C extends B { constructor() { super(); } } new C();",
    ),
    ("join of a cycle", "const a = []; a[0] = a; String(a);"),
    (
        "generator",
        "function* g() { g().next(); yield 1; } g().next();",
    ),
];

fn assert_every_recursion_ends_in_the_limit() {
    for (what, source) in ENDLESS {
        let mut vm = Vm::new();
        let error = vm.eval(source).expect_err(what);
        assert!(error.is_resource_limit(), "{what}: {error:?}");
        assert_eq!(&*error.message, STACK_EXHAUSTED_MSG, "{what}");
    }
}

#[test]
fn endless_recursion_is_a_range_error() {
    on_thread(PAGE_THREAD, assert_every_recursion_ends_in_the_limit);
}

/// The most stack any recursion takes below a passing check.  A quarter of the
/// reserve stays unused, so this turns red long before a growing interpreter
/// frame endangers the reserve.
const MOST_USED_BELOW_THE_CHECK: usize = 192 * 1024;

/// The pattern the stack below the check line is painted with.
const PAINT: u8 = 0xA5;

/// The stack below the check line is painted first; after the recursions, the
/// lowest byte that no longer holds the paint is the deepest any of them went.
#[test]
fn the_reserve_has_a_margin() {
    on_thread(PAGE_THREAD, || {
        let line = test_seam::check_line();
        // Clear of the guard page and of anything the OS keeps at the bottom.
        let floor = test_seam::bound() + 16 * 1024;
        paint_down_to(floor);
        assert_every_recursion_ends_in_the_limit();
        let deepest = lowest_overwritten(floor, line);
        let used = line - deepest;
        println!("deepest use below the check line: {used} bytes");
        assert!(
            used <= MOST_USED_BELOW_THE_CHECK,
            "{used} bytes used below the check line"
        );
    });
}

/// Paint this thread's stack from well below the caller's frame down to
/// `floor`, one byte at a time from the top, so that on Windows every page is
/// touched in order and the stack grows into it.
#[inline(never)]
#[allow(unsafe_code)]
fn paint_down_to(floor: usize) {
    const PAGE: usize = 4096;
    // A local, not `&0u8`: a constant's reference is promoted to a static.
    let local = 0u8;
    let here = std::ptr::from_ref(std::hint::black_box(&local)).addr();
    let top = here - 64 * 1024;
    let mut at = here;
    while at > top {
        at -= PAGE;
        // SAFETY: `at` lies in this thread's stack below the live frames; the
        // read only makes the stack grow past it, page by page.
        unsafe { std::ptr::with_exposed_provenance::<u8>(at).read_volatile() };
    }
    let mut at = top;
    while at > floor {
        at -= 1;
        // SAFETY: `at` lies in this thread's own stack, between its lower bound
        // and 64 KiB below the live frames, a range no frame occupies now.
        unsafe { std::ptr::with_exposed_provenance_mut::<u8>(at).write_volatile(PAINT) };
    }
}

/// The lowest address in `floor..line` whose byte is no longer [`PAINT`].
#[allow(unsafe_code)]
fn lowest_overwritten(floor: usize, line: usize) -> usize {
    (floor..line)
        // SAFETY: the range was painted by `paint_down_to`, so it is mapped.
        .find(|&at| unsafe { std::ptr::with_exposed_provenance::<u8>(at).read_volatile() } != PAINT)
        .unwrap_or(line)
}

/// Without the OS's bound even a thread with a small stack gets the error.
#[test]
fn the_fallback_bound_stops_the_recursion_too() {
    for size in [512 * 1024, PAGE_THREAD] {
        on_thread(size, || {
            test_seam::forget_bound();
            assert_ne!(Some(test_seam::bound()), test_seam::os_bound());
            assert_every_recursion_ends_in_the_limit();
        });
    }
}

/// An async function's body runs in a coroutine that the call itself resumes.
#[test]
fn endless_async_recursion_rejects_the_promise() {
    on_thread(PAGE_THREAD, || {
        let mut vm = Vm::new();
        vm.eval("async function f() { await f(); } f().catch(e => { globalThis.r = e.name; });")
            .unwrap();
        let JsValue::String(id) = vm.eval("globalThis.r").unwrap() else {
            panic!("the promise was not rejected");
        };
        assert_eq!(vm.inner.strings.get_utf8(id), "RangeError");
    });
}

/// Script catches the error like any other, and the VM goes on.
#[test]
fn script_catches_the_error_and_goes_on() {
    on_thread(PAGE_THREAD, || {
        let mut vm = Vm::new();
        let again = format!(
            "let caught = 0;
             function f() {{ [1].map(f); }}
             for (let i = 0; i < 3; i++) {{
                 try {{ f(); }} catch (e) {{
                     if (e.name === 'RangeError' && e.message === '{STACK_EXHAUSTED_MSG}') caught++;
                 }}
             }}
             caught === 3 && [1, 2].map(x => x * 2).join() === '2,4';"
        );
        assert!(matches!(vm.eval(&again).unwrap(), JsValue::Boolean(true)));
    });
}

/// Calls from JS to JS take no Rust stack; the frames have a limit of their
/// own (`resource_limit::check_frame`).
#[test]
fn recursion_without_a_native_ends_at_the_frame_limit() {
    on_thread(PAGE_THREAD, || {
        let mut vm = Vm::new();
        vm.eval("function f(n) { return n === 0 ? 0 : 1 + f(n - 1); }")
            .unwrap();
        // The script's own frame and that of `f(0)` count.
        let deepest = MAX_JS_FRAMES - 2;
        let at = format!("f({deepest}) === {deepest};");
        assert!(matches!(vm.eval(&at).unwrap(), JsValue::Boolean(true)));
        let error = vm.eval(&format!("f({});", deepest + 1)).unwrap_err();
        assert!(error.is_resource_limit(), "{error:?}");
        assert!(matches!(vm.eval(&at).unwrap(), JsValue::Boolean(true)));
    });
}

/// The bound in use is the running thread's own, whatever its size.
#[test]
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
fn the_bound_is_the_running_threads() {
    const SLACK: usize = 128 * 1024;
    for size in [512 * 1024, PAGE_THREAD, 8 * 1024 * 1024] {
        let left = on_thread(size, || {
            let here = 0u8;
            let low = test_seam::bound();
            assert_eq!(Some(low), test_seam::os_bound());
            std::ptr::from_ref(std::hint::black_box(&here)).addr() - low
        });
        assert!(
            left.abs_diff(size) < SLACK,
            "{left} bytes left of a stack of {size}"
        );
    }
}

/// On Windows the bound lies above what the OS keeps for handling a stack
/// overflow, and reading it leaves that guarantee as it was.
#[test]
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn the_bound_is_above_the_windows_guarantee() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThreadStackLimits, SetThreadStackGuarantee,
    };
    fn guarantee() -> usize {
        let mut bytes = 0;
        // SAFETY: the pointer is to a live local; 0 only asks for the value.
        assert_ne!(unsafe { SetThreadStackGuarantee(&raw mut bytes) }, 0);
        bytes as usize
    }
    on_thread(PAGE_THREAD, || {
        let (mut low, mut high) = (0, 0);
        // SAFETY: both pointers are to live locals.
        unsafe { GetCurrentThreadStackLimits(&raw mut low, &raw mut high) };
        let before = guarantee();
        assert!(before > 0, "std asks for a guarantee on every thread");
        let bound = test_seam::bound();
        assert!(
            bound > low + before,
            "bound {bound:#x}, low {low:#x}, guarantee {before:#x}"
        );
        assert_eq!(guarantee(), before);
    });
}
