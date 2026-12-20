"""Controls T1-T13 for the local CI lock wrapper (`scripts/ci_lock.py`, launcher
`scripts/ci-lock.sh`; plan docs/plans/2026-12-local-ci-exclusive-lock.md, section 5.1).

Every test runs the real wrapper with `sys.executable` (T7: through the real launcher) on a
`--lock-file` inside the test's own temporary directory, never the machine-wide LOCK_PATH. T8
and T10 start three short-lived processes at once (wrapper A, wrapper B, one child); every other
test starts at most two. When a test needs a holder, the test
process itself holds the lock on a descriptor. Progress is driven by the wrapper's stderr
lines, by pipes and by marker files; HANG only bounds a wait that should end on its own. One
wait is a deliberate negative observation (T1: the wrapper is still blocked after
WAITING_PROBE); a correct wrapper passes it whatever the duration, and it is what tells a
wrapper that waits from one that goes on without the lock. Children are stopped in
`addCleanup` (the member contract of scripts/python-suites.sh, INTERRUPTION). This file
imports nothing from the pin-layer helpers.
"""

import fcntl
import json
import os
import queue
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
WRAPPER = os.path.join(HERE, "ci_lock.py")
LAUNCHER = os.path.join(HERE, "ci-lock.sh")
HANG = 60.0
WAITING_PROBE = 1.0
POLL = 0.02

# Child programs, run as `sys.executable -c CODE ARG...`.
TOUCH = "import sys; open(sys.argv[1], 'w').close()"
TOUCH_EXIT = "import sys; open(sys.argv[1], 'w').close(); sys.exit(int(sys.argv[2]))"
SELF_KILL = "import os, signal; os.kill(os.getpid(), signal.SIGKILL)"
# Writes its pid to argv[1], then blocks until stdin closes.
PARK = "import os, sys; open(sys.argv[1], 'w').write(str(os.getpid())); sys.stdin.read()"
# On the signal named argv[3]: writes argv[2], waits for stdin to close, exits 0. Its pid goes to
# argv[1] once the handler is in place. It sleeps in short steps, not in signal.pause(): a signal
# that comes just before a pause is not seen until the next one ("Signals during waits" in
# scripts/ci_lock.py).
TRAP = (
    "import os, signal, sys, time\n"
    "def on_sig(signum, frame):\n"
    "    open(sys.argv[2], 'w').close()\n"
    "    sys.stdin.read()\n"
    "    sys.exit(0)\n"
    "signal.signal(getattr(signal, sys.argv[3]), on_sig)\n"
    "open(sys.argv[1], 'w').write(str(os.getpid()))\n"
    "while True:\n"
    "    time.sleep(0.02)\n"
)
ARGV_OUT = "import json, sys; open(sys.argv[1], 'w').write(json.dumps(sys.argv[2:])); sys.exit(7)"


def read(path):
    with open(path) as f:
        return f.read()


def child(code, *args):
    return [sys.executable, "-c", code] + list(args)


class LockTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="ci-lock-")
        self.addCleanup(self._rmtree)
        self.lock = os.path.join(self.dir, "ci.lock")
        self.held = None

    def _rmtree(self):
        for root, dirs, files in os.walk(self.dir, topdown=False):
            for n in files:
                os.unlink(os.path.join(root, n))
            for n in dirs:
                os.rmdir(os.path.join(root, n))
        os.rmdir(self.dir)

    def path(self, name):
        return os.path.join(self.dir, name)

    # The test as a holder.

    def hold(self):
        fd = os.open(self.lock, os.O_RDONLY | os.O_CREAT, 0o644)
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        self.held = fd
        self.addCleanup(self.release)

    def release(self):
        if self.held is not None:
            os.close(self.held)
            self.held = None

    def lock_is_free(self):
        fd = os.open(self.lock, os.O_RDONLY | os.O_CREAT, 0o644)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            return True
        except BlockingIOError:
            return False
        finally:
            os.close(fd)

    def queue_dir(self):
        return self.lock + ".queue"

    def hold_ticket(self, number):
        """Stand in the queue as a live run with ticket `number`; returns its release."""
        os.makedirs(self.queue_dir(), exist_ok=True)
        path = os.path.join(self.queue_dir(), str(number))
        fds = [os.open(path, os.O_RDONLY | os.O_CREAT, 0o644)]
        fcntl.flock(fds[0], fcntl.LOCK_EX | fcntl.LOCK_NB)

        def leave():
            if fds:
                os.close(fds.pop())

        self.addCleanup(leave)
        return leave

    def assert_still_waiting(self, p, marker):
        with self.assertRaises(subprocess.TimeoutExpired):
            p.wait(timeout=WAITING_PROBE)
        self.assertFalse(os.path.exists(marker), "the child ran before its turn")

    # The wrapper.

    def start(self, command, env=None, stdin=None, argv=None):
        if argv is None:
            argv = [sys.executable, WRAPPER, "--lock-file", self.lock] + command
        p = subprocess.Popen(argv, stdin=stdin, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, env=env)
        self.addCleanup(self._stop, p)
        lines = queue.Queue()

        def pump():
            # The pipe is closed here, at EOF, never under a blocked read.
            with p.stderr:
                for raw in p.stderr:
                    lines.put(raw.decode("utf-8", "replace"))
            lines.put(None)

        t = threading.Thread(target=pump, daemon=True)
        t.start()
        p.lines = lines
        return p

    def _stop(self, p):
        if p.poll() is None:
            p.kill()
        p.wait()
        if p.stdin is not None:
            p.stdin.close()

    def kill_later(self, pid_file):
        """Stop, at cleanup, the child whose pid is in `pid_file` (it may outlive the wrapper).
        Registered after `start`, so it runs before the wrapper's own cleanup."""

        def stop():
            try:
                pid = int(read(pid_file))
            except (OSError, ValueError):
                return
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass

        self.addCleanup(stop)

    def next_line(self, p):
        try:
            line = p.lines.get(timeout=HANG)
        except queue.Empty:
            self.fail("no stderr line from the wrapper within %s s" % HANG)
        self.assertIsNotNone(line, "the wrapper's stderr ended before the expected line")
        return line

    def rest(self, p):
        p.wait(timeout=HANG)
        out = []
        while True:
            line = p.lines.get(timeout=HANG)
            if line is None:
                return "".join(out)
            out.append(line)

    def wait_for_file(self, name, p):
        """Wait for marker `name`; fail if the wrapper `p` ends first."""
        deadline = time.monotonic() + HANG
        while not os.path.exists(name):
            if p.poll() is not None and not os.path.exists(name):
                self.fail("the wrapper ended (status %s) before %s appeared" % (p.returncode, name))
            if time.monotonic() > deadline:
                self.fail("%s did not appear within %s s" % (name, HANG))
            time.sleep(POLL)
        if name.endswith(".pid"):
            while not read(name):
                time.sleep(POLL)


class TestCiLock(LockTest):
    def test_T1_exclusion_and_wait(self):
        self.hold()
        marker = self.path("ran")
        p = self.start(child(TOUCH, marker))
        self.assertIn("ci-lock: waiting for %s;" % self.lock, self.next_line(p))
        self.assertFalse(os.path.exists(marker), "the child ran while the test held the lock")
        # A wrapper that goes on without the lock ends here; one that waits is still blocked.
        with self.assertRaises(subprocess.TimeoutExpired):
            p.wait(timeout=WAITING_PROBE)
        self.assertFalse(os.path.exists(marker), "the child ran while the test held the lock")
        self.release()
        tail = self.rest(p)
        self.assertEqual(p.returncode, 0, tail)
        self.assertIn("ci-lock: acquired after ", tail)
        self.assertTrue(os.path.exists(marker))
        self.assertTrue(self.lock_is_free())

    def test_T2_status_passes_through(self):
        for code, args, want in (
            (TOUCH_EXIT, [self.path("seven"), "7"], 7),
            (SELF_KILL, [], 128 + signal.SIGKILL),
            (TOUCH_EXIT, [self.path("zero"), "0"], 0),
        ):
            p = self.start(child(code, *args))
            tail = self.rest(p)
            self.assertEqual(p.returncode, want, (code, tail))
        self.assertTrue(os.path.exists(self.path("seven")))
        self.assertTrue(os.path.exists(self.path("zero")))

    def test_T3_holder_record_is_display_only(self):
        record = self.lock + ".holder"
        self.hold()
        with open(record, "w") as f:
            json.dump({"pid": 424242, "cwd": "/some/worktree", "started": "2026-12-10T09:00:00+09:00"}, f)
        p = self.start(child(TOUCH, self.path("a")))
        line = self.next_line(p)
        for part in ("pid 424242", "worktree /some/worktree", "since 2026-12-10T09:00:00+09:00"):
            self.assertIn(part, line)
        self.release()
        tail = self.rest(p)
        self.assertEqual(p.returncode, 0, tail)
        self.assertFalse(os.path.exists(record), "the wrapper leaves its own record behind")
        # Missing or malformed: still waits, then acquires.
        for content in (None, "not json", '{"pid": "x", "cwd": 1}', "[]"):
            if content is not None:
                with open(record, "w") as f:
                    f.write(content)
            self.hold()
            marker = self.path("b")
            p = self.start(child(TOUCH, marker))
            line = self.next_line(p)
            self.assertIn("waiting for", line, content)
            self.assertIn("holder record unavailable", line, content)
            self.assertFalse(os.path.exists(marker), content)
            self.release()
            tail = self.rest(p)
            self.assertEqual(p.returncode, 0, (content, tail))
            self.assertTrue(os.path.exists(marker), content)
            os.unlink(marker)

    def test_T4_wrapper_death_frees_the_lock_and_the_child_holds_nothing(self):
        pid_file = self.path("child.pid")
        p = self.start(child(PARK, pid_file), stdin=subprocess.PIPE)
        self.kill_later(pid_file)
        self.wait_for_file(pid_file, p)
        self.assertFalse(self.lock_is_free())
        p.kill()
        p.wait(timeout=HANG)
        child_pid = int(read(pid_file))
        os.kill(child_pid, 0)  # the child is still alive ...
        self.assertTrue(self.lock_is_free())  # ... and holds no part of the lock.

    def test_T5_signal_to_the_wrapper_is_sent_on_to_the_child(self):
        for name in ("SIGTERM", "SIGINT", "SIGHUP"):
            if hasattr(signal, name):
                with self.subTest(signal=name):
                    self.signal_case(getattr(signal, name), name)

    def signal_case(self, signum, name):
        # A lock of its own: a case that failed leaves its wrapper holding the lock until cleanup.
        self.lock = self.path(name + ".lock")
        pid_file, termed = self.path(name + ".pid"), self.path(name + ".termed")
        p = self.start(child(TRAP, pid_file, termed, name), stdin=subprocess.PIPE)
        self.kill_later(pid_file)
        self.wait_for_file(pid_file, p)
        p.send_signal(signum)  # the wrapper's PID only
        self.wait_for_file(termed, p)
        self.assertIsNone(p.poll(), "the wrapper ended before its child")
        self.assertFalse(self.lock_is_free(), "the lock was released before the child ended")
        p.stdin.close()
        tail = self.rest(p)
        self.assertEqual(p.returncode, 0, tail)
        self.assertTrue(self.lock_is_free())

    def test_T6_fail_closed_platform_and_nested(self):
        # (a) The lock file cannot be opened: refused, nothing runs.
        marker = self.path("a")
        argv = [sys.executable, WRAPPER, "--lock-file", self.path("no/such/dir/l")] + child(TOUCH, marker)
        p = self.start(None, argv=argv)
        tail = self.rest(p)
        self.assertEqual(p.returncode, 73, tail)
        self.assertIn("ci-lock: cannot open ", tail)
        self.assertFalse(os.path.exists(marker))
        # (b) No fcntl: runs unlocked, status passed through.
        marker = self.path("b")
        no_fcntl = (
            "import runpy, signal, sys; sys.modules['fcntl'] = None; del signal.SIGHUP; sys.argv = sys.argv[1:]; "
            "runpy.run_path(sys.argv[0], run_name='__main__')"
        )
        argv = [sys.executable, "-c", no_fcntl, WRAPPER, "--lock-file", self.lock] + child(TOUCH_EXIT, marker, "7")
        p = self.start(None, argv=argv)
        tail = self.rest(p)
        self.assertEqual(p.returncode, 7, tail)
        self.assertIn("ci-lock: no fcntl on this platform; running unlocked", tail)
        self.assertTrue(os.path.exists(marker))
        # (c) Nested under this lock: refused, nothing runs.
        marker = self.path("c")
        env = dict(os.environ, ELIDEX_CI_LOCK_HELD=os.path.realpath(self.lock))
        p = self.start(child(TOUCH, marker), env=env)
        tail = self.rest(p)
        self.assertEqual(p.returncode, 73, tail)
        self.assertIn("ci-lock: already under this lock", tail)
        self.assertFalse(os.path.exists(marker))
        # Another lock's value: an ordinary run, which still takes (and waits for) this lock.
        marker = self.path("d")
        env = dict(os.environ, ELIDEX_CI_LOCK_HELD=os.path.realpath(self.path("other.lock")))
        self.hold()
        p = self.start(child(TOUCH, marker), env=env)
        self.assertIn("ci-lock: waiting for ", self.next_line(p))
        self.assertFalse(os.path.exists(marker))
        self.release()
        tail = self.rest(p)
        self.assertEqual(p.returncode, 0, tail)
        self.assertTrue(os.path.exists(marker))

    def test_T7_launcher_passes_arguments_and_status(self):
        out = self.path("argv")
        args = ["a b", "", "--lock-file", "*"]
        argv = ["bash", LAUNCHER, "--lock-file", self.lock] + child(ARGV_OUT, out, *args)
        p = self.start(None, argv=argv)
        tail = self.rest(p)
        self.assertEqual(p.returncode, 7, tail)
        with open(out) as f:
            self.assertEqual(json.load(f), args)

    def test_T8_waiting_line_names_the_real_holder(self):
        # Two wrappers: A holds the lock (its child parked), B waits and names A.
        pid_file = self.path("a.pid")
        a = self.start(child(PARK, pid_file), stdin=subprocess.PIPE)
        self.kill_later(pid_file)
        self.wait_for_file(pid_file, a)
        b = self.start(child(TOUCH, self.path("b")))
        line = self.next_line(b)
        self.assertIn("pid %d," % a.pid, line)
        self.assertIn("worktree %s," % os.getcwd(), line)
        a.stdin.close()
        self.assertEqual(a.wait(timeout=HANG), 0)
        tail = self.rest(b)
        self.assertEqual(b.returncode, 0, tail)

    def test_T9_an_earlier_ticket_goes_first_even_when_the_lock_is_free(self):
        leave = self.hold_ticket(3)
        marker = self.path("ran")
        p = self.start(child(TOUCH, marker))
        self.assertIn("; 1 ahead in the queue", self.next_line(p))
        self.assert_still_waiting(p, marker)
        self.assertTrue(self.lock_is_free(), "the wrapper took the lock before its turn")
        leave()
        tail = self.rest(p)
        self.assertEqual(p.returncode, 0, tail)
        self.assertIn("ci-lock: acquired after ", tail)
        self.assertEqual(os.listdir(self.queue_dir()), [], "a ticket was left behind")

    def test_T10_two_waiters_run_in_order_of_arrival(self):
        order = self.path("order")
        append = "import sys; open(sys.argv[1], 'a').write(sys.argv[2])"
        self.hold()
        a = self.start(child(append, order, "a"))
        self.assertIn("; 0 ahead in the queue", self.next_line(a))
        b = self.start(child(append, order, "b"))
        self.assertIn("; 1 ahead in the queue", self.next_line(b))
        self.release()
        for p in (a, b):
            tail = self.rest(p)
            self.assertEqual(p.returncode, 0, tail)
        self.assertEqual(read(order), "ab")

    def test_T11_a_dead_run_blocks_nobody_and_hides_nobody(self):
        # A live run, then one that dies while it waits: the third still waits for the first.
        leave = self.hold_ticket(1)
        dead = self.start(child(TOUCH, self.path("dead")))
        self.assertIn("; 1 ahead in the queue", self.next_line(dead))
        dead.kill()
        dead.wait(timeout=HANG)
        self.assertIn("2", os.listdir(self.queue_dir()))
        marker = self.path("ran")
        p = self.start(child(TOUCH, marker))
        self.assertIn("; 1 ahead in the queue", self.next_line(p))
        self.assert_still_waiting(p, marker)
        leave()
        tail = self.rest(p)
        self.assertEqual(p.returncode, 0, tail)
        self.assertFalse(os.path.exists(self.path("dead")))
        self.assertEqual(os.listdir(self.queue_dir()), [])

    def test_T12_without_a_usable_queue_the_lock_still_excludes(self):
        open(self.queue_dir(), "w").close()  # a file where the directory belongs
        self.hold()
        marker = self.path("ran")
        p = self.start(child(TOUCH, marker))
        self.assertIn("order of arrival is not kept", self.next_line(p))
        self.assertIn("ci-lock: waiting for ", self.next_line(p))
        self.assert_still_waiting(p, marker)
        self.release()
        tail = self.rest(p)
        self.assertEqual(p.returncode, 0, tail)
        self.assertTrue(os.path.exists(marker))

    def test_T13_a_queue_that_breaks_during_the_wait_costs_only_the_order(self):
        # An earlier ticket that can no longer be opened, then a queue nothing can be removed
        # from: the run still waits for the lock, and runs. The ticket becomes a link to itself,
        # which root cannot open either; for root the second case breaks nothing and passes.
        for broken, says in (("2", True), ("", False)):
            with self.subTest(broken=broken or "the directory"):
                leave = [self.hold_ticket(1), self.hold_ticket(2)]
                self.hold()
                marker = self.path("ran" + broken)
                p = self.start(child(TOUCH, marker))
                self.assertIn("; 2 ahead in the queue", self.next_line(p))
                path = os.path.join(self.queue_dir(), broken)
                if broken:
                    os.symlink(path, path + ".link")
                    os.replace(path + ".link", path)
                else:
                    os.chmod(path, 0o500)
                    self.addCleanup(os.chmod, path, 0o700)
                leave[0]()
                if says:
                    self.assertIn("order of arrival is not kept", self.next_line(p))
                leave[1]()
                self.assert_still_waiting(p, marker)
                self.release()
                tail = self.rest(p)
                self.assertEqual(p.returncode, 0, tail)
                self.assertTrue(os.path.exists(marker))
                if broken:
                    os.unlink(path)


if __name__ == "__main__":
    unittest.main()
