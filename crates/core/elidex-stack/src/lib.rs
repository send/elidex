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
pub struct StackExhausted;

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
    static ESTIMATED: Cell<bool> = const { Cell::new(false) };
    static OS_LOW: Cell<Option<usize>> = const { Cell::new(None) };
    static RENDER_LOW: Cell<usize> = const { Cell::new(0) };
}

/// `Ok` if this thread's stack has room for one more entry into the
/// interpreter, or one more step of a recursion over a syntax tree.
///
/// # Errors
/// Returns `StackExhausted` when the interpreter reserve is unavailable.
#[inline]
pub fn ensure_stack() -> Result<(), StackExhausted> {
    ensure_stack_with_extra(0)
}

/// Check the entry from script into a synchronous rendering pass.
///
/// # Errors
/// Returns `StackExhausted` if the interpreter cannot also leave room for layout.
pub fn ensure_render_entry() -> Result<(), StackExhausted> {
    const RENDER_ENTRY: usize = 384 * 1024;
    const FALLBACK_ENTRY: usize = 192 * 1024;
    // An estimated stack must leave space for script frames within FALLBACK_SPAN.
    let low = script_low();
    let extra = if ESTIMATED.with(Cell::get) {
        FALLBACK_ENTRY
    } else {
        RENDER_ENTRY
    };
    check(low, extra)
}

/// Require additional space for work that cannot probe again while recursing.
///
/// # Errors
/// Returns `StackExhausted` when the combined reserve is unavailable.
#[inline]
pub fn ensure_stack_with_extra(extra: usize) -> Result<(), StackExhausted> {
    check(script_low(), extra)
}

#[inline]
fn script_low() -> usize {
    match LOW.with(Cell::get) {
        0 => init_low(),
        low => low,
    }
}

#[inline]
fn check(low: usize, extra: usize) -> Result<(), StackExhausted> {
    #[cfg(any(test, feature = "fixtures"))]
    if extra != 0 && test_seam::extra_limit().is_some_and(|limit| extra > limit) {
        return Err(StackExhausted);
    }
    if fits(stack_pointer(), low, extra) {
        Ok(())
    } else {
        Err(StackExhausted)
    }
}

#[inline]
fn fits(pointer: usize, low: usize, extra: usize) -> bool {
    pointer.saturating_sub(low) >= reserve().saturating_add(extra)
}

/// An address in the current stack frame.
#[inline]
fn stack_pointer() -> usize {
    let local = 0u8;
    std::ptr::from_ref(std::hint::black_box(&local)).addr()
}

#[cold]
fn init_low() -> usize {
    let low = known_low().unwrap_or_else(|| {
        // A later successful OS query for rendering cannot change this estimate.
        ESTIMATED.with(|cell| cell.set(true));
        stack_pointer().saturating_sub(FALLBACK_SPAN)
    });
    // 0 means "not read yet".
    let low = low.max(1);
    LOW.with(|cell| cell.set(low));
    low
}

#[inline]
fn reserve() -> usize {
    RESERVE
}

// A fallback is relative to the first caller. Only an actual OS bound
// can be shared between script and rendering.
fn known_low() -> Option<usize> {
    #[cfg(any(test, feature = "fixtures"))]
    if test_seam::unknown() {
        return None;
    }
    OS_LOW.with(|low| {
        if let Some(address) = low.get() {
            return Some(address);
        }
        let address = os_low()?;
        low.set(Some(address));
        Some(address)
    })
}

/// Available space on the rendering thread, in bytes. On platforms without
/// a reported bound this is an estimate relative to the first rendering call.
#[inline]
#[must_use]
pub fn rendering_space() -> usize {
    #[cfg(any(test, feature = "fixtures"))]
    if let Some(space) = test_seam::rendering_limit() {
        return space;
    }
    let low = match RENDER_LOW.with(Cell::get) {
        0 => init_render_low(),
        low => low,
    };
    stack_pointer().saturating_sub(low)
}

#[cold]
fn init_render_low() -> usize {
    const RENDER_SPAN: usize = 512 * 1024;
    let low = known_low()
        .unwrap_or_else(|| stack_pointer().saturating_sub(RENDER_SPAN))
        .max(1);
    RENDER_LOW.with(|cell| cell.set(low));
    low
}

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
#[cfg(any(test, feature = "fixtures"))]
pub mod test_seam {
    use std::cell::Cell;

    thread_local! {
        static EXTRA: Cell<Option<usize>> = const { Cell::new(None) };
        static BOUND_UNKNOWN: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn extra_limit() -> Option<usize> {
        EXTRA.with(Cell::get)
    }

    /// Keep ordinary interpreter entries available while limiting extra work.
    pub fn with_extra_limit<T>(bytes: usize, f: impl FnOnce() -> T) -> T {
        struct Restore(Option<usize>);
        impl Drop for Restore {
            fn drop(&mut self) {
                EXTRA.with(|cell| cell.set(self.0));
            }
        }
        let _restore = Restore(EXTRA.with(|cell| cell.replace(Some(bytes))));
        f()
    }

    #[cfg(test)]
    pub(super) fn report_bound(address: usize) {
        super::OS_LOW.with(|cell| cell.set(Some(address)));
        BOUND_UNKNOWN.with(|cell| cell.set(false));
    }

    pub(super) fn unknown() -> bool {
        BOUND_UNKNOWN.with(Cell::get)
    }

    thread_local! {
        static RENDER:Cell<Option<(usize,usize)>>=const {Cell::new(None)};
    }

    pub(super) fn rendering_limit() -> Option<usize> {
        RENDER.with(|cell| {
            let (left, space) = cell.get()?;
            if left == 0 {
                return Some(space);
            }
            cell.set(Some((left - 1, space)));
            None
        })
    }

    /// Report a fixed remaining space after the first `skip` rendering queries.
    pub fn with_rendering_space<T>(skip: usize, bytes: usize, f: impl FnOnce() -> T) -> T {
        struct Restore(Option<(usize, usize)>);
        impl Drop for Restore {
            fn drop(&mut self) {
                RENDER.with(|cell| cell.set(self.0));
            }
        }
        let _restore = Restore(RENDER.with(|cell| cell.replace(Some((skip, bytes)))));
        f()
    }

    /// Act as if the OS did not report this thread's stack.  Call it before the
    /// thread's first check.
    ///
    /// # Panics
    /// Panics if the interpreter has already checked the bound.
    pub fn forget_bound() {
        assert_eq!(super::LOW.with(Cell::get), 0, "the bound is already read");
        BOUND_UNKNOWN.with(|cell| cell.set(true));
    }

    /// Act as if this thread's stack ended at `low`.
    pub fn set_bound(low: usize) {
        super::LOW.with(|cell| cell.set(low));
    }

    /// The address below which this thread's checks fail: the bound plus the
    /// reserve.
    #[must_use]
    pub fn check_line() -> usize {
        bound() + super::reserve()
    }

    /// The bound this thread's checks use.
    #[must_use]
    pub fn bound() -> usize {
        let _ = super::ensure_stack();
        super::LOW.with(Cell::get)
    }

    /// The bound the OS reports for this thread.
    #[must_use]
    pub fn os_bound() -> Option<usize> {
        super::os_low()
    }
}

#[cfg(test)]
mod extra_tests {
    #[test]
    fn a_later_os_bound_does_not_change_the_script_reserve() {
        std::thread::spawn(|| {
            super::test_seam::forget_bound();
            let estimate = super::test_seam::bound();
            super::test_seam::report_bound(estimate.saturating_sub(1024));
            assert_ne!(super::known_low(), Some(estimate));
            assert_eq!(super::test_seam::bound(), estimate);
            super::test_seam::with_extra_limit(192 * 1024, || {
                assert!(super::ensure_render_entry().is_ok());
            });
        })
        .join()
        .unwrap();
    }

    #[test]
    fn synchronous_rendering_fits_a_fresh_estimated_stack() {
        std::thread::spawn(|| {
            super::test_seam::forget_bound();
            assert!(super::ensure_stack().is_ok());
            assert!(super::ensure_render_entry().is_ok());
            super::test_seam::with_extra_limit(0, || {
                assert_eq!(super::ensure_render_entry(), Err(super::StackExhausted));
                assert!(super::ensure_stack().is_ok());
            });
        })
        .join()
        .unwrap();
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_consumer_keeps_its_own_estimate() {
        for script_first in [true, false] {
            std::thread::spawn(move || {
                test_seam::forget_bound();
                if script_first {
                    assert!(ensure_stack().is_ok());
                    assert_eq!(RENDER_LOW.with(Cell::get), 0);
                } else {
                    assert!(rendering_space() > 0);
                    assert_eq!(LOW.with(Cell::get), 0);
                }
                let script = test_seam::bound();
                assert!(rendering_space() > 0);
                assert_eq!(script, test_seam::bound());
                assert_eq!(test_seam::check_line(), script + 256 * 1024);
                assert_eq!(OS_LOW.with(Cell::get), None);
            })
            .join()
            .unwrap();
        }
    }
}

#[cfg(test)]
mod boundary_tests {
    #[test]
    fn the_last_byte_of_the_reserve_is_available() {
        let low = 100;
        let needed = super::reserve();
        assert!(super::fits(low + needed, low, 0));
        assert!(!super::fits(low + needed - 1, low, 0));
        assert!(!super::fits(low + needed, low, 1));
        assert!(!super::fits(low + needed, low, usize::MAX));
    }
}
