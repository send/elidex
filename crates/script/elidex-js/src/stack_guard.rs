//! How much of the running thread's Rust stack is left.
//!
//! JS that recurses through a native callback, a getter, a generator or a
//! synchronous construct nests the interpreter's `run()` on the Rust stack.
//! Nothing in JS bounds that depth, and running out of stack kills the
//! process.  [`ensure_stack`] asks first, so that the recursion ends in an
//! error instead.  No spec defines the limit: ECMA-262 §17 lists no resource
//! limit, and §9.4 gives the execution context stack no bound.
//!
//! The lower end of the stack is read from the OS once per thread and cached.
//! That is sound because nothing in the engine switches stacks; `deny.toml`
//! bans the crates that would.
//!
//! Plan: `docs/plans/2026-11-vm-stack-safety-guard-pr1.md` §4.

use std::cell::Cell;

/// Not enough Rust stack is left for the requested work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StackExhausted;

/// The bytes an entry into the interpreter and a step of the compiler ask for.
/// It covers what runs before the next check, building the error and unwinding
/// to the handler (measured at the interpreter's entries: about 31 KiB in debug
/// builds, 15 KiB in release).  The margin is
/// for natives that recurse without a check of their own.
const RESERVE: usize = 256 * 1024;

/// Without a bound from the OS, the stack is taken to end this far below the
/// thread's first check, [`RESERVE`] included.  Little depth is better than an
/// abort, so this is far less than any thread that runs script has.
const FALLBACK_SPAN: usize = 512 * 1024;

thread_local! {
    /// The lowest address of this thread's stack; 0 until the first check.
    static LOW: Cell<usize> = const { Cell::new(0) };
}

/// `Ok` if this thread's stack has room for one more entry into the
/// interpreter, or one more step of a recursion over a syntax tree.
#[inline]
pub(crate) fn ensure_stack() -> Result<(), StackExhausted> {
    ensure_stack_with_extra(0)
}

/// Require additional space for work that cannot probe again while recursing.
#[inline]
pub(crate) fn ensure_stack_with_extra(extra: usize) -> Result<(), StackExhausted> {
    let low = match LOW.with(Cell::get) {
        0 => init_low(),
        low => low,
    };
    if stack_pointer().saturating_sub(low) < reserve().saturating_add(extra) {
        Err(StackExhausted)
    } else {
        Ok(())
    }
}

/// An address in the current stack frame.
#[inline]
fn stack_pointer() -> usize {
    let local = 0u8;
    std::ptr::from_ref(std::hint::black_box(&local)).addr()
}

#[cold]
fn init_low() -> usize {
    let low = known_low().unwrap_or_else(|| stack_pointer().saturating_sub(FALLBACK_SPAN));
    // 0 means "not read yet".
    let low = low.max(1);
    LOW.with(|cell| cell.set(low));
    low
}

#[inline]
fn reserve() -> usize {
    RESERVE
}

#[cfg(not(test))]
fn known_low() -> Option<usize> {
    os_low()
}

#[cfg(test)]
use test_seam::known_low;

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn os_low() -> Option<usize> {
    // SAFETY: `pthread_self` is the calling thread's own handle, live for both
    // calls, and neither call writes through a pointer.
    let (top, size) = unsafe {
        let thread = libc::pthread_self();
        (
            libc::pthread_get_stackaddr_np(thread).addr(),
            libc::pthread_get_stacksize_np(thread),
        )
    };
    if size == 0 {
        return None;
    }
    top.checked_sub(size)
}

#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
fn os_low() -> Option<usize> {
    let mut attr = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
    let mut low = std::ptr::null_mut();
    let mut size = 0;
    // SAFETY: `pthread_getattr_np` initializes `attr` when it returns 0, and
    // only then is it read and destroyed (once).  `low` and `size` are live
    // locals.
    let status = unsafe {
        if libc::pthread_getattr_np(libc::pthread_self(), attr.as_mut_ptr()) != 0 {
            return None;
        }
        let status = libc::pthread_attr_getstack(attr.as_ptr(), &raw mut low, &raw mut size);
        libc::pthread_attr_destroy(attr.as_mut_ptr());
        status
    };
    (status == 0 && !low.is_null()).then(|| low.addr())
}

/// Windows raises the stack overflow before a thread reaches the lower end of
/// its stack: it keeps the thread's guarantee for the exception handler (Rust's
/// std asks for 20 KiB on every thread), and never commits the last page.  One
/// more page stands for the guard page, whose first touch raises the exception.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn os_low() -> Option<usize> {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThreadStackLimits, SetThreadStackGuarantee,
    };
    /// The page size of every Windows target Rust has.
    const PAGE: usize = 4096;
    let mut low = 0;
    let mut high = 0;
    // 0 asks for the current guarantee and changes nothing.
    let mut guarantee = 0;
    // SAFETY: the pointers are to live locals, which the calls fill in.
    let known = unsafe {
        GetCurrentThreadStackLimits(&raw mut low, &raw mut high);
        SetThreadStackGuarantee(&raw mut guarantee)
    };
    (known != 0).then(|| low + guarantee as usize + 2 * PAGE)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn os_low() -> Option<usize> {
    None
}

/// Overrides for one test thread.
#[cfg(test)]
pub(crate) mod test_seam {
    use std::cell::Cell;

    thread_local! {
        static BOUND_UNKNOWN: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn known_low() -> Option<usize> {
        if BOUND_UNKNOWN.with(Cell::get) {
            None
        } else {
            super::os_low()
        }
    }

    /// Act as if the OS did not report this thread's stack.  Call it before the
    /// thread's first check.
    pub(crate) fn forget_bound() {
        assert_eq!(super::LOW.with(Cell::get), 0, "the bound is already read");
        BOUND_UNKNOWN.with(|cell| cell.set(true));
    }

    /// Act as if this thread's stack ended at `low`.
    pub(crate) fn set_bound(low: usize) {
        super::LOW.with(|cell| cell.set(low));
    }

    /// The address below which this thread's checks fail: the bound plus the
    /// reserve.
    pub(crate) fn check_line() -> usize {
        bound() + super::reserve()
    }

    /// The bound this thread's checks use.
    pub(crate) fn bound() -> usize {
        let _ = super::ensure_stack();
        super::LOW.with(Cell::get)
    }

    /// The bound the OS reports for this thread.
    pub(crate) fn os_bound() -> Option<usize> {
        super::os_low()
    }
}

#[cfg(test)]
mod extra_tests {
    #[test]
    fn additional_reserve_is_checked_without_wrapping() {
        assert!(super::ensure_stack_with_extra(32).is_ok());
        assert_eq!(
            super::ensure_stack_with_extra(usize::MAX),
            Err(super::StackExhausted)
        );
        assert!(super::ensure_stack().is_ok());
    }
}
