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
5. Order of arrival: the run takes a ticket in `<lock file>.queue/` and waits for every earlier
   one ("Order" below). Then LOCK_EX | LOCK_NB; when a ticket is ahead or that fails, one
   `waiting` line naming the holder from the holder record and the number of runs ahead, then
   a blocking LOCK_EX. No handler of our own is installed while waiting:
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
flock(2), NOTES). Python runs a handler between two of its own steps, not at the moment the
signal comes (Python docs "signal", Execution of Python signal handlers), so a signal that
comes just before a blocking call does not interrupt that call, and its handler waits until the
call returns. Measured 2026-12-20 (Darwin 25.6.0, Python 3.15.2): about 1 signal in 7000, in
os.waitpid and in signal.pause alike. So the child is waited for in steps of CHILD_POLL, which
is then the longest such delay. The blocking flock of step 5 has the same gap for SIGINT: a
second Ctrl-C ends that wait.

Order. The kernel promises no order among the waiters of one flock, so a later run could
overtake an earlier one. A ticket is an empty file named by a number, and the flock its owner
holds on it is what counts: it goes with the process, so a run that died blocks nobody and its
file is removed by the next run that meets it. Number and flock are taken together under a
flock on the directory, so a visible ticket without a flock is always dead. The number is one
above the highest present, so while a run waits, no ticket at or below its own can appear:
the earlier ones are a fixed set, and removing one by name cannot hit a new one. The run waits
for all of them, not only for the one before it, since that one can die first. The ticket is
given up once the lock is held. Only the lock excludes: when the queue cannot be used, one
line says so and the run goes on with the lock alone. A worktree with an older version of this
file takes no ticket and can still overtake.

Order. The kernel promises no order among the waiters of one flock, so a later run could
overtake an earlier one. A ticket is an empty file named by a number, and the flock its owner
holds on it is what counts: it goes with the process, so a run that died blocks nobody and its
file is removed by the next run that meets it. Number and flock are taken together under a
flock on the directory, so a visible ticket without a flock is always dead. The number is one
above the highest present, so while a run waits, no ticket at or below its own can appear:
the earlier ones are a fixed set, and removing one by name cannot hit a new one. The run waits
for all of them, not only for the one before it, since that one can die first. The ticket is
given up once the lock is held. Only the lock excludes: when the queue cannot be used, one
line says so and the run goes on with the lock alone. A worktree with an older version of this
file takes no ticket and can still overtake.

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
CHILD_POLL = 0.1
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


def queue_path(lock_path):
    return lock_path + ".queue"


def take_ticket(fcntl, lock_path):
    """Join the queue. Returns (path, descriptor) of this run's ticket and the paths of the
    earlier ones."""
    queue = queue_path(lock_path)
    os.makedirs(queue, exist_ok=True)
    gate = os.open(queue, os.O_RDONLY)
    try:
        fcntl.flock(gate, fcntl.LOCK_EX)
        earlier = sorted(int(name) for name in os.listdir(queue) if name.isdigit())
        path = os.path.join(queue, str(earlier[-1] + 1 if earlier else 1))
        fd = os.open(path, os.O_RDONLY | os.O_CREAT | os.O_EXCL, 0o644)
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    finally:
        os.close(gate)
    return (path, fd), [os.path.join(queue, str(n)) for n in earlier]


def passed(fcntl, path, block):
    """Whether the run that owns the ticket `path` has left the queue; with `block`, wait for it."""
    try:
        fd = os.open(path, os.O_RDONLY)
    except FileNotFoundError:
        return True
    try:
        fcntl.flock(fd, fcntl.LOCK_SH if block else fcntl.LOCK_SH | fcntl.LOCK_NB)
        drop_ticket(path, None)
        return True
    except BlockingIOError:
        return False
    finally:
        os.close(fd)


def drop_ticket(path, fd):
    """Remove a ticket (best-effort: a file left behind has no flock and blocks nobody); with
    `fd`, our own, whose flock goes last."""
    try:
        os.unlink(path)
    except OSError:
        pass
    if fd is not None:
        os.close(fd)


def say_unordered(lock_path, error):
    say("cannot use the queue %s: %s; order of arrival is not kept" % (queue_path(lock_path), error))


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
    ticket, ahead = None, []
    try:
        ticket, earlier = take_ticket(fcntl, lock_path)
        ahead = [path for path in earlier if not passed(fcntl, path, block=False)]
    except OSError as e:
        say_unordered(lock_path, e)
    waited_since = None
    try:
        if not ahead:
            try:
                fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                waited_since = time.monotonic()
        else:
            waited_since = time.monotonic()
        if waited_since is not None:
            say("waiting for %s; %s; %d ahead in the queue" % (lock_path, describe_holder(lock_path), len(ahead)))
            try:
                for path in ahead:
                    passed(fcntl, path, block=True)
            except OSError as e:
                say_unordered(lock_path, e)
            fcntl.flock(fd, fcntl.LOCK_EX)
    except KeyboardInterrupt:
        say("interrupted while waiting")
        return EXIT_INTERRUPTED
    except OSError as e:
        say("cannot lock %s: %s; not running" % (lock_path, e))
        return EXIT_REFUSED
    finally:
        if ticket is not None:
            drop_ticket(*ticket)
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
        while True:  # never a blocking wait ("Signals during waits" above)
            reaped, status = os.waitpid(child.pid, os.WNOHANG)
            if reaped != 0:
                break
            time.sleep(CHILD_POLL)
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
