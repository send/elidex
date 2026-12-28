//! The one way to start a thread that runs page script.
//!
//! Script that recurses through a native callback, a getter or a generator
//! nests the interpreter on the thread's Rust stack, and the VM ends such a
//! recursion with a `RangeError` once the stack runs low.  How deep script can
//! go therefore depends on the stack the thread was given.  Every thread that
//! runs script — a tab's content thread, a cross-origin iframe, a dedicated
//! worker, a service worker — is started here, so all of them get the same
//! stack.
//!
//! The size is VM-defined; no spec sets one (ECMA-262 §9.4 gives the execution
//! context stack no bound).  The OS reserves the address range and commits a
//! page only when it is first touched, so a larger stack costs address space,
//! not resident memory, until script uses it.

use std::thread::JoinHandle;

/// The stack of every thread that runs page script, in bytes.
pub const SCRIPT_THREAD_STACK_SIZE: usize = 8 * 1024 * 1024;

/// Start `body` on a new thread with [`SCRIPT_THREAD_STACK_SIZE`] of stack.
///
/// # Panics
///
/// If the OS cannot create the thread, as [`std::thread::spawn`] does.
pub fn spawn_script_thread<F, T>(body: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    try_spawn_script_thread(body).expect("failed to spawn a script thread")
}

/// Start a script thread with the same stack as [`spawn_script_thread`].
///
/// # Errors
///
/// Returns the OS error if the thread could not be created.
pub fn try_spawn_script_thread<F, T>(body: F) -> std::io::Result<JoinHandle<T>>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    std::thread::Builder::new()
        .stack_size(SCRIPT_THREAD_STACK_SIZE)
        .spawn(body)
}
