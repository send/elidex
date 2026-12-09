# The python-suites offline guard. The python-suites driver's install()
# (scripts/python_suites_driver.py) copies this file to `sitecustomize.py` in the
# guard directory of the run's temporary directory, installed through
# PYTHONPATH; it runs at interpreter startup, before any member loads.
import os
import sys

_MARK = "_python_suites_guard_installs"
_TABLE = "_python_suites_guard_table"


class _OfflineRegimeError(OSError):
    pass


def _deny(what):
    def deny(*args, **kwargs):
        raise _OfflineRegimeError("python-suites offline regime: %s denied" % what)

    deny.__name__ = what.rsplit(".", 1)[-1]
    return deny


def _deny_unless_unix(what, original):
    """connect / connect_ex: AF_UNIX (local IPC: multiprocessing's forkserver
    and Manager, ...) goes through; every other family -- AF_INET, AF_INET6 and
    any family not known here -- is denied (fail closed)."""
    import socket

    unix = getattr(socket, "AF_UNIX", None)
    deny = _deny(what)

    def guarded(self, *args, **kwargs):
        if unix is not None and self.family == unix:
            return original(self, *args, **kwargs)
        return deny()

    guarded.__name__ = what.rsplit(".", 1)[-1]
    return guarded


def _install():
    import socket

    if getattr(socket, _MARK, 0):
        return
    table = [
        (socket.socket, "connect", _deny_unless_unix("socket.connect", socket.socket.connect)),
        (socket.socket, "connect_ex", _deny_unless_unix("socket.connect_ex", socket.socket.connect_ex)),
    ] + [
        (socket, name, _deny("socket." + name))
        for name in (
            "getaddrinfo",
            "gethostbyname",
            "gethostbyname_ex",
            "gethostbyaddr",
            "getnameinfo",
        )
    ]
    for owner, name, fn in table:
        setattr(owner, name, fn)
    setattr(socket, _TABLE, table)  # the loader checks these are still in place
    setattr(socket, _MARK, getattr(socket, _MARK, 0) + 1)


def _chain_next_sitecustomize():
    here = os.path.dirname(os.path.abspath(__file__))
    rest = None
    for i, p in enumerate(sys.path):
        if os.path.abspath(p or ".") == here:
            rest = sys.path[i + 1 :]
            break
    if rest is None:
        return
    import importlib.util
    from importlib.machinery import PathFinder

    spec = PathFinder.find_spec("sitecustomize", rest)
    if spec is None or spec.loader is None:
        return
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)


try:
    _install()
except BaseException as e:  # fail closed: `site` would print this and carry on
    sys.stderr.write(
        "python-suites: FAIL the offline guard did not install (%s: %s);"
        " refusing to run unguarded\n" % (type(e).__name__, e)
    )
    sys.stderr.flush()
    os._exit(97)
_chain_next_sitecustomize()
