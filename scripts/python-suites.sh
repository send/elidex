#!/usr/bin/env bash
#
# `mise run tools-test` and the `tools` job in `.github/workflows/ci.yml`: run
# every tracked Python suite, offline, and fail loudly on any suite that could go
# silently uncollected. Both callers invoke it as `bash scripts/python-suites.sh`,
# so the set, the checks and the offline regime belong to this one file and
# neither caller can skip a part of them. Plan of record:
# docs/plans/2026-07-citation-hygiene-Aiii-suite-scheduler.md (slice A-iii).
#
# The Python half (driver, per-member loader, complement checks) is
# scripts/python_suites_driver.py and the offline guard is
# scripts/python_suites_guard.py. The bash part ends by `exec`-ing the driver,
# which blocks the signals it answers first and then makes the temporary
# directory, copies itself and the guard into it (a missing one stops the run)
# and owns it (INTERRUPTION below), so the procedure has one home, this header.
# They need the pinned interpreter's standard library and nothing else.
#
# ----------------------------------------------------------------------------
# THE PROCEDURE (one way for a suite to enter)
#
# 1. The pin. `python3` (first on PATH) must be exactly the interpreter named by the
#    root `.tool-versions` (read by `scripts/python_pin.py`, the one reader; release
#    level `final`), checked before anything else; any other version is refused,
#    by name, with the facts `python_pin.py` observed. `python3 -VV` is echoed. The
#    pin is *measured* by the CI `tools` job's one leg, which reads the same file;
#    a set `MISE_PYTHON_*` (except `MISE_PYTHON_VERSION`) / `MISE_GITHUB_ATTESTATIONS` variable is warned about.
# 2. The set is `git ls-files ':(glob)**/test_*.py'` (MEMBER_PATHSPEC) -- tracked files, repo-wide
#    (the `:(glob)` magic is what makes a top-level `test_x.py` count). An empty
#    set fails.
# 3. The complement, by property, over every tracked `.py`
#    (`git ls-files ':(glob)**/*.py'`; the set must be a subset of it) that is
#    NOT a set member (members are run by steps 4-5):
#    (a) a non-member defining a class whose base resolves, within that file, to
#        a `TestCase` / `IsolatedAsyncioTestCase` of any `unittest.*` module
#        fails, naming it -- whether or not any member names it (rename it
#        `test_*.py`). Resolution covers `import unittest [as u]`, any
#        `import unittest.<x>` (which binds `unittest`), `from unittest[.<x>]
#        import TestCase [as T]` / `*` / a submodule, simple and annotated
#        aliases (`T = unittest.TestCase`) and in-file subclass chains; a base
#        reached only through another file is outside (a), by design. A
#        dynamic import of a unittest module (`__import__("unittest...")`,
#        `importlib.import_module("unittest...")`) is a form the resolver
#        cannot follow: it fails, naming the file.
#    (b) a non-member entry-point self-test -- a top-level
#        `if __name__ == "__main__":` (either operand order, a single `==`) AND
#        a string constant `"--self-test"` anywhere in the file, both read from
#        the AST, never by a text grep -- must be NAMED BY PATH in some set
#        member, else the run fails naming it. Named by path = one string
#        constant equal to the entry point's path relative to the repository
#        root, or relative to the member's own directory (posixpath.relpath,
#        exact string equality). A bare filename elsewhere, or a path assembled
#        from several constants, is not a name. (b) checks the naming clause
#        only. The one path `scripts/python_suites_driver.py` is outside (b)'s
#        population: it is the checker, not a self-test entry point (its guard
#        launches it, its constant is (b)'s own needle); only being a tracked
#        `.py` puts it under (b)'s predicate.
#    A tracked `.py` -- member or not -- that does not parse under the running
#    interpreter fails, naming it.
# 4. The roots are the set's unique dirnames, derived on every run. Each MEMBER runs
#    in its own interpreter (the loader), NON-recursively: the loader imports exactly
#    that one member, loaded from its PATH under a module name that is not its stem
#    (sys.path[0] = the member's root, cwd = the repository root); a member that does
#    not come from its own path fails, naming both. The loader never walks a
#    directory. At most J loaders run at once, started in (root, member) order. J is
#    PYSUITES_JOBS when set (a positive decimal integer of at most six digits,
#    else the run fails naming it), otherwise half the CPUs this process may use
#    (at least 1); never more than the set. PYSUITES_JOBS is the driver's alone:
#    no loader sees it. A member's
#    output (stdout and stderr, its children's included) is held until every member
#    before it in that order has been reported, then printed as one block followed by
#    its verdict line and its time line, so the report does not depend on J or on
#    which member finishes first. A loader that ends without a result fails that
#    member alone, by name; the other members still run. A member writes only under
#    its own tempfile directory and binds only (host, 0): no fixed path, port or lock
#    name, since up to J members run at once. Every loader runs under the offline
#    regime below.
# 5. Every member contributes at least one test that executed and passed, else
#    the run fails naming the file. A test counts only if it executed and
#    passed: a failure, an error, a skip, an expected failure or an unexpected
#    success makes the run red, naming the test; so does a `test_*` method whose
#    body we cannot show runs: a generator / async generator function on any
#    class, or a coroutine function on a class that is not
#    IsolatedAsyncioTestCase (calling it runs no body). The only exemption is a
#    coroutine function on an IsolatedAsyncioTestCase.
#
# ----------------------------------------------------------------------------
# THE OFFLINE REGIME
#
# Environment half -- the REGIME KEYS, set for every member's interpreter:
#   PYTHONPATH            the guard's directory, first (inherited entries kept after it)
#   http_proxy/https_proxy  http://127.0.0.1:<a local port the driver holds bound, not listening, for the run>
#   NO_PROXY/no_proxy     absent
#   XDG_CACHE_HOME        a fresh empty directory per member
#   GIT_*                 every variable dropped (the driver's own git calls too)
# Each loader starts from the regime and runs one member, so nothing a member does in
# its own process -- to these keys, the socket guard or anything else -- reaches
# another member. The proxy port is held by one socket bound to 127.0.0.1 with
# neither SO_REUSEADDR nor SO_REUSEPORT, never listening, until the run ends: the
# claim is that no connection to it succeeds during the run (how it fails -- refused
# or timed out -- is the platform's), not that no other socket can bind the port.
#
# Behaviour half -- the socket guard, `scripts/python_suites_guard.py` copied to
# `sitecustomize.py` in the guard directory (a missing guard file stops the run),
# so it is installed at interpreter startup in the loader and in every Python
# child that inherits the regime. In a guarded process these fail with an
# OSError whose message starts "python-suites offline regime:":
#   socket.socket.connect, socket.socket.connect_ex (every family except AF_UNIX:
#   AF_INET, AF_INET6 and any family not known here are denied; AF_UNIX is local
#   IPC, e.g. multiprocessing's forkserver and Manager, and goes through),
#   socket.getaddrinfo, socket.gethostbyname, socket.gethostbyname_ex,
#   socket.gethostbyaddr, socket.getnameinfo.
# The guard installs exactly once per process (a marker on the socket module;
# a nested driver's guard sees it and skips), then chain-loads the next
# `sitecustomize` on sys.path after its own directory, so one that would run
# without the guard still runs. If the guard itself fails to install, the
# process exits 97 (fail closed) -- CPython's `site` would otherwise print the
# error and carry on unguarded. The loader also refuses to run (exit 98) unless
# the marker says the guard is installed exactly once, the table the guard
# published (the functions it installed) is present and non-empty, and every
# entry of it is still in place when the member is about to be imported.
#
# THE STATED LIMIT -- the unguarded-child class: a child whose environment
# differs from the regime (of the nearest enclosing driver run) on any regime key
# -- the guard's PYTHONPATH entry missing or not first, a proxy key changed,
# NO_PROXY/no_proxy present, XDG_CACHE_HOME changed -- however it came to differ,
# or that runs Python with -I / -E / -S, or is not Python. Also outside the claim,
# in a guarded process: socket-layer paths not listed above (`_socket` used
# directly, a raw `sendto`). A green run is the offline measurement for the
# loader and every child outside the class, over the functions listed above.
#
# ----------------------------------------------------------------------------
# INTERRUPTION
#
# The last step of this script is `exec`: from then on the process the caller
# launched IS the Python driver. The driver's first act is to block the signals
# it answers -- SIGINT, SIGTERM, SIGHUP and SIGQUIT (the stop signals) -- and
# it installs no handler: a blocked signal stays pending, and the driver reads
# the pending ones at one place, once per pass of its loop, and answers them
# there. Only then does it make the temporary directory, and it is the one to
# remove it: a stop signal before the block ends a driver that has made nothing
# and started nothing. A stop signal that was ignored when the driver started
# is left unblocked and ignored, so it is never pending and never answered; the
# loaders ignore it too, except SIGINT, whose handler a loader puts back as
# it starts its member: it is the signal the driver stops a loader with. Each
# loader starts with the signal mask the driver itself was started with, in its
# own session, and the driver sees a loader's exit without reaping it until the
# end, so a group ID it signals is never reused. On a stop signal the driver
# starts no further loader, sends SIGINT to the process group of every loader
# it started (by the PID it started), waits a grace period for the live ones to
# exit (once a second stop signal has been taken, by whatever path the driver
# came to the grace, the grace ends), sends SIGKILL to all those groups,
# reaps them all, and prints the report in (root, member) order: a finished
# member as usual, an unfinished one by name -- `interrupted (still running)`
# after its output so far, or `interrupted (not started)`. It then removes the
# temporary directory and ends itself by the first stop signal, at its default
# action and without a core file, so a calling script stops too (128 + the
# signal number only if that returns). A run that ends otherwise stops the
# groups the same way first. Every ending turns core files off and unblocks
# the stop signals before it exits, so a stop signal that arrives at any point
# up to the exit ends the run by a stop signal: none is left pending and
# unanswered. The directory is never removed while a loader is alive. A stop
# signal is answered at the loop's next pass, not at the instant it arrives.
# THE STATED LIMIT: a descendant that left its loader's process group gets
# none of these signals and is stopped only by its own parent's cleanup;
# SIGKILL to the driver leaves loaders and the directory behind, and SIGSTOP
# to it stops the driver alone. Job control is not passed on to the loaders
# yet (#11-tools-test-job-control-parity): Ctrl-Z (SIGTSTP), SIGTTIN and
# SIGTTOU are not blocked, so they stop the driver alone at their default
# action, and the loaders, each in its own session, keep running until they
# end -- before parallel members the whole group stopped together. Under
# `stty tostop` a background driver stops when it writes to the terminal, as
# before, but its loaders run on. Time the driver spends stopped counts
# against the grace period. A stop signal that arrives while it is stopped
# stays pending and is answered once it is continued. A SIGINT reaches no
# member when it comes before the loader has put the handler back under an
# inherited ignored SIGINT, or when the caller started the run with SIGINT
# blocked (the loaders keep that mask); such a member is stopped only by the
# SIGKILL after the grace. On SIGINT a loader runs only the current test's
# cleanups (doCleanups): tearDown and the class and module cleanups are not
# run.
#
# ----------------------------------------------------------------------------
# THE WRAPPER CONTRACT -- how a command-shaped self-test enters the set
#
# A self-test that is a command rather than a unittest module enters as a thin
# tracked `test_*.py` beside it (the wrapper). The contract:
#   - the command's self-test is reached by the flag `--self-test` from a
#     top-level `if __name__ == "__main__":` guard. `--self-test` is the one
#     normative spelling; `--selftest`, or a guard-less `__main__.py`, does not
#     conform (3(b) does not chase it);
#   - the command's own file is not named `test_*.py` (a member is excluded
#     from 3(b), so its self-test would never be required to run) and defines
#     no unittest.TestCase (3(a) would keep it red);
#   - the wrapper names the command's file by path (step 3(b));
#   - it runs the command through `sys.executable`, without -I / -E / -S, in an
#     environment equal to the regime on every regime key: it may add or change
#     only non-regime keys, and PYTHONPATH only by appending after the guard's
#     entry -- whether through an `env=` it builds or by mutating its own
#     os.environ / os.putenv before spawning;
#   - it asserts exit 0 AND nonzero control and mutant counts as the self-test
#     reports them (a self-test that ran no control is not a pass);
#   - it stays offline.
# Step 3(b) checks the naming clause; the other clauses are the wrapper's own
# test body, reviewed in the wrapper's PR.
#
# The pins for every clause above live in scripts/test_python_suites_{driver,regime,member,sched,interrupt,ci}.py
# (set members, so they run here too, with the helper modules python_suites_fixtures.py /
# python_suites_readers.py, which are not members; none ever runs this driver on the live tree --
# only on scratch repositories). `scripts/test_python_pin.py` (Step 1's reader and refusal)
# and `scripts/test_tracked_tool_config.py` (T5) are set members outside the pin layer --
# neither imports a pin file, and no pin file imports them.

set -euo pipefail

# Resolve the script's real location (a symlink on PATH must not move the root),
# then the repository root, the same way scripts/trip-wires.sh does.
src="$0"
case "$src" in
  /*) ;;
  *) src="$(cd -P "$(dirname "$src")" && pwd)/$(basename "$src")" ;;
esac
while [ -L "$src" ]; do
  link_dir="$(cd -P "$(dirname "$src")" && pwd)"
  src="$(readlink "$src")"
  case "$src" in
    /*) ;;
    *) src="$link_dir/$src" ;;
  esac
done
root="$(cd -P "$(dirname "$src")/.." && pwd)"
# A relative TMPDIR is relative to the caller's cwd: resolve it before the cd below.
case ${TMPDIR:-} in "" | /*) ;; *) TMPDIR="$PWD/$TMPDIR" ;; esac
cd "$root"

# Step 1: the pin, before anything else. Run with -I -S: the admission is the
# interpreter's own property, so no inherited PYTHONPATH or sitecustomize (an
# enclosing driver's guard included) takes part. The cwd is `$root`, where the
# shim (if any) resolved this `python3`; `python_pin.py` prints what it observed.
if ! command -v python3 >/dev/null 2>&1; then
  echo "python-suites: FAIL pin: no python3 on PATH" >&2
  exit 1
fi
# python_pin.py ends stderr with `python-pin: exit N` on every non-zero exit and with
# `python-pin: admitted X.Y.Z` on exit 0; any other last
# line means python3 did not get that far (e.g. a mise shim refusing an untrusted config, or a
# kill). Its stderr is shown live and teed to a temp file; the trap is installed first so an
# interrupt does not leave the file behind. (bash 3.2: no `wait` on a process substitution.)
pin_err=""
trap 'rm -f ${pin_err:+"$pin_err"}' EXIT
if ! pin_err="$(mktemp "${TMPDIR:-/tmp}/python-suites-pin.XXXXXX")"; then
  pin_err=""
  echo "python-suites: FAIL pin: cannot create a temp file under ${TMPDIR:-/tmp}" >&2
  exit 1
fi
pin_rc=0
{ python3 -I -S "$root/scripts/python_pin.py" 2>&1 1>&3 3>&- | tee "$pin_err" >&2 || pin_rc="${PIPESTATUS[0]}"; } 3>&1
pin_last="$(tail -n 1 "$pin_err")"
if [ "$pin_rc" -ne 0 ]; then
  if [ "$pin_last" = "python-pin: exit $pin_rc" ]; then
    echo "python-suites: FAIL pin: scripts/python_pin.py refused or failed (exit $pin_rc; its output is above)" >&2
  else
    echo "python-suites: FAIL pin: python3 did not end with scripts/python_pin.py's exit line (exit $pin_rc)" >&2
  fi
  exit 1
fi
# Exit 0 is the pin's own only when its last line says so: `python-pin: admitted X.Y.Z`.
case "$pin_last" in
  "python-pin: admitted "*) ;;
  *)
    echo "python-suites: FAIL pin: python3 did not end with scripts/python_pin.py's exit line (exit 0)" >&2
    exit 1
    ;;
esac
echo "python-suites: python3 -VV: $(python3 -VV 2>&1 | tr '\n' ' ')"

driver_src="$root/scripts/python_suites_driver.py"
# Fail closed: no member loads without the driver from its tracked file. The driver
# copies itself and the guard into the directory it makes (header, INTERRUPTION).
if [ ! -f "$driver_src" ]; then
  echo "python-suites: FAIL driver: cannot install the driver from $driver_src -- refusing to run" >&2
  exit 1
fi

# The last step (header, INTERRUPTION): the driver replaces this shell, so the PID
# the caller started is the driver's and the trap above never runs after this line;
# it only cleans up a failure before it. What the shell alone holds goes first.
rm -f "$pin_err"
pin_err=""
exec python3 -I "$root/scripts/python_suites_driver.py" run "$root"
