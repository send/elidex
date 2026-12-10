"""Run one command under the machine-wide local CI lock (`mise run ci`; plan
docs/plans/2026-12-local-ci-exclusive-lock.md, section 4.2).

Usage: ci_lock.py [--lock-file PATH] COMMAND [ARG...]

The `ci` task of `mise.toml` runs `mise run ci-run` through `scripts/ci-lock.sh`, which execs
this file. `--lock-file` is for the tests (scripts/test_ci_lock.py); the `ci` entry point does
not pass it, and `scripts/python_suites_readers.py` (`mise_problems`) pins that `run` string.

What it does:

1. Without COMMAND: usage, exit 2.
2. No `fcntl` module (the module is Unix-only -- Python-defined, Python docs "fcntl"): one
   line, then the command runs with no lock. The lane hosts are Darwin; this leg keeps
   `mise run ci` usable for a contributor on a host without it.
3. Nested: when ELIDEX_CI_LOCK_HELD equals this lock file's realpath, the caller already runs
   under this lock; waiting would deadlock, so exit 73 without running the command. The
   variable never lets a run skip the lock: a forged value can only make it refuse.
4. The lock file cannot be opened: exit 73 without running the command (fail closed; there is
   no second path, so there is one queue).
5. LOCK_EX | LOCK_NB first; when that fails, one `waiting` line naming the holder from the
   holder record, then a blocking LOCK_EX. No handler of our own is installed while waiting:
   unless SIGINT was inherited as ignored, it arrives as KeyboardInterrupt (Python's default
   SIGINT handler, installed only when the parent did not ignore it -- Python-defined, Python
   docs "signal", General rules), caught here: one line, exit 130. Unless inherited as ignored
   (an ignored disposition survives exec, e.g. under nohup), SIGTERM / SIGHUP take their
   default action and end the process (OS-defined, macOS man signal(3)); an ignored one leaves
   the wait running. In every case nothing is held and no child exists. Once acquired: the
   file's mtime is refreshed (best-effort), the holder record {pid, cwd, started} is
   replaced, and a wait is reported. THE RECORD IS FOR DISPLAY ONLY: nothing here decides
   anything from it, and a stale one is overwritten by the next holder.
6. The command runs as this process's child. SIGINT / SIGTERM / SIGHUP received meanwhile are
   sent on to the child's PID and this process keeps waiting, so a TERM to this PID alone
   does not orphan the child outside the lock. The child stays in this process group (Popen's
   default start_new_session=False -- Python-defined, Python docs "subprocess"), so a signal
   to the group reaches it too (group delivery -- OS-defined, macOS man kill(2)) -- twice,
   then; accepted. A command that cannot be started: exit 127.
7. The child's status is returned: its returncode, or 128+N when it died of signal N
   (os.waitstatus_to_exitcode is -N then -- Python-defined, Python docs "os", Python 3.9+).
   The child is reaped with os.waitpid, not Popen.wait (see `forward` in `run`).
   The holder record is removed first (the lock is still ours). LOCK_UN is never called:
   the lock goes with this process.

Ownership. Only this process holds the lock. The descriptor is not inheritable (Python 3.4+
creates non-inheritable descriptors -- Python-defined, PEP 446 / Python docs "os",
Inheritance of File Descriptors) and the child is started with Popen's defaults
(close_fds true, no pass_fds -- Python-defined, Python docs "subprocess"), so no descendant
shares it. That matters: descriptors from fork / dup refer to one lock, and a child that
unlocks one releases it for the parent too (OS-defined, macOS man flock(2), NOTES). Measured
2026-12-10 (Darwin 25.6.0, Python 3.15.2 and 3.9.6, plan section 3.1): a default-Popen child
sees no descriptor on the lock's inode, and after SIGKILL of the holder alone the lock is
free at once while its child still runs. So the lock covers "until this process's child
ends"; it does not cover a daemon the child detached, or descendants left behind when this
process alone is SIGKILLed (plan section 8, R2).

Signals during waits. A waiting process can be woken by a signal (OS-defined, macOS man
flock(2), NOTES). While the child runs, the forwarding handler returns without raising, and
Python retries the interrupted wait (PEP 475, Python 3.5+ -- Python-defined, Python docs
"exceptions", InterruptedError).

Python 3.9 compatible, standard library only. The interpreter pin is checked by tools-test,
not here.
"""

import datetime
import json
import os
import signal
import subprocess
import sys
import tempfile
import time

LOCK_PATH = "/tmp/elidex-ci.lock"
HELD_ENV = "ELIDEX_CI_LOCK_HELD"
EXIT_USAGE = 2
EXIT_REFUSED = 73
EXIT_CANNOT_RUN = 127
EXIT_INTERRUPTED = 130
# By name: not every host has every signal (Windows has no SIGHUP -- Python docs "signal",
# Availability), and a module-level reference must not break the import on a host that runs
# unlocked (step 2).
FORWARDED = tuple(
    getattr(signal, name) for name in ("SIGINT", "SIGTERM", "SIGHUP") if getattr(signal, name, None) is not None
)
USAGE = "usage: ci_lock.py [--lock-file PATH] COMMAND [ARG...]"


def say(msg):
    print("ci-lock: " + msg, file=sys.stderr, flush=True)


def holder_path(lock_path):
    return lock_path + ".holder"


def describe_holder(lock_path):
    """The holder record as one phrase, or `holder record unavailable` when it is missing or
    malformed. Display only."""
    try:
        with open(holder_path(lock_path), encoding="utf-8") as f:
            rec = json.load(f)
        pid, cwd, started = rec["pid"], rec["cwd"], rec["started"]
        if not (isinstance(pid, int) and isinstance(cwd, str) and isinstance(started, str)):
            raise ValueError("unexpected record shape")
    except (OSError, ValueError, KeyError, TypeError):
        return "holder record unavailable"
    return "held by pid %d, worktree %s, since %s" % (pid, cwd, started)


def write_holder(lock_path):
    """Replace the holder record (best-effort: a failure is one line, the run goes on)."""
    target = holder_path(lock_path)
    rec = {
        "pid": os.getpid(),
        "cwd": os.getcwd(),
        "started": datetime.datetime.now(datetime.timezone.utc).astimezone().isoformat(timespec="seconds"),
    }
    tmp = None
    try:
        fd, tmp = tempfile.mkstemp(prefix=os.path.basename(target) + ".", dir=os.path.dirname(target) or ".")
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(rec, f)
        os.replace(tmp, target)
    except OSError as e:
        say("cannot write the holder record %s: %s (display only; continuing)" % (target, e))
        if tmp is not None:
            try:
                os.unlink(tmp)
            except OSError:
                pass


def remove_holder(lock_path):
    try:
        os.unlink(holder_path(lock_path))
    except OSError:
        pass


def acquire(fcntl, lock_path):
    """Steps 3-5. Returns None once the lock is held, else the exit status."""
    real = os.path.realpath(lock_path)
    if os.environ.get(HELD_ENV) == real:
        say("already under this lock; run the inner command directly")
        return EXIT_REFUSED
    try:
        fd = os.open(lock_path, os.O_RDONLY | os.O_CREAT, 0o644)
    except OSError as e:
        say("cannot open %s: %s; not running" % (lock_path, e))
        return EXIT_REFUSED
    waited_since = None
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        say("waiting for %s; %s" % (lock_path, describe_holder(lock_path)))
        waited_since = time.monotonic()
        try:
            fcntl.flock(fd, fcntl.LOCK_EX)
        except KeyboardInterrupt:
            say("interrupted while waiting")
            return EXIT_INTERRUPTED
        except OSError as e:
            say("cannot lock %s: %s; not running" % (lock_path, e))
            return EXIT_REFUSED
    except OSError as e:
        say("cannot lock %s: %s; not running" % (lock_path, e))
        return EXIT_REFUSED
    # `fd` stays open (and the lock held) until this process ends.
    try:
        # A precaution: keep a held file from looking stale to a periodic /tmp cleaner, should
        # one run (its conditions are unverified; plan section 4.2 step 5). An unlinked lock
        # file would let the next run lock a second inode.
        os.utime(lock_path)
    except OSError:
        pass
    write_holder(lock_path)
    if waited_since is not None:
        say("acquired after %d s" % round(time.monotonic() - waited_since))
    return None


def run(argv, env):
    """Steps 6-7: run `argv` as the child, forwarding stop signals to it; return its status."""
    state = {"child": None, "pending": [], "status": None}

    def forward(signum, frame):
        child = state["child"]
        if child is None:
            state["pending"].append(signum)
            return
        # The child is reaped by `os.waitpid` below, never by Popen.wait: a Popen sets
        # `returncode` only after the reap (CPython implementation, not documented API), so a
        # signal landing between the two would be sent to a pid that may be reused. Here the
        # handler does a WNOHANG reap itself, so "the child is alive" is decided by the kernel,
        # not by a flag: it signals only when the reap reports the child still running, and
        # keeps the status when it was the reaper.
        try:
            reaped, status = os.waitpid(child.pid, os.WNOHANG)
        except ChildProcessError:
            return  # already reaped by the main flow
        if reaped == 0:
            try:
                os.kill(child.pid, signum)
            except ProcessLookupError:
                pass
        else:
            state["status"] = status

    for s in FORWARDED:
        signal.signal(s, forward)
    try:
        child = subprocess.Popen(argv, env=env)
    except OSError as e:
        say("cannot run %s: %s" % (argv[0], e))
        if state["pending"]:
            return 128 + state["pending"][0]
        return EXIT_CANNOT_RUN
    state["child"] = child
    # Accepted residuals (code review). (a) A second forwarded signal whose handler runs inside
    # the first, between its WNOHANG returning 0 and its os.kill, can send to a child the
    # inner handler just reaped: the inner handler keeps the status, ProcessLookupError is
    # caught, and pid reuse inside that window is the only exposure. (b) Started with SIGCHLD
    # ignored, the kernel auto-reaps the child, both waits get ECHILD, and this reports "lost
    # the status" and returns 1: red, never green.
    # A signal that arrived while the child was being started goes to it now.
    for signum in state["pending"]:
        forward(signum, None)
    try:
        _, status = os.waitpid(child.pid, 0)
    except ChildProcessError:  # the handler reaped it
        status = state["status"]
    if status is None:
        say("lost the status of %s" % argv[0])
        return 1
    rc = os.waitstatus_to_exitcode(status)
    # Popen's own bookkeeping: CPython's Popen.__del__ warns (ResourceWarning) about a child
    # whose returncode is still None (CPython implementation, not documented API).
    child.returncode = rc
    return rc if rc >= 0 else 128 - rc


def main(args):
    lock_path = LOCK_PATH
    if args[:1] == ["--lock-file"]:
        if len(args) < 2:
            print(USAGE, file=sys.stderr)
            return EXIT_USAGE
        lock_path, args = args[1], args[2:]
    if not args:
        print(USAGE, file=sys.stderr)
        return EXIT_USAGE
    try:
        import fcntl
    except ImportError:
        say("no fcntl on this platform; running unlocked")
        return run(args, None)
    try:
        refused = acquire(fcntl, lock_path)
    except KeyboardInterrupt:
        say("interrupted while waiting")
        return EXIT_INTERRUPTED
    if refused is not None:
        return refused
    env = dict(os.environ)
    env[HELD_ENV] = os.path.realpath(lock_path)
    try:
        return run(args, env)
    finally:
        remove_holder(lock_path)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
