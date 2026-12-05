//! PLAN-1169: the Python lane's task-scheduler runtime — the Python twin of
//! the A2R lane's appended scheduler runtime (`a2x-rust/src/sched_rt.txt`):
//! one OS thread per task chain, bounded FIFO mailboxes with sender
//! backpressure, single-consumer ask/reply ports, lazy futures and the
//! orderly exit drain. The frozen function names are shared with the Rust
//! lane so the lowered call shapes match call for call.

/// The scheduler runtime source (appended to the Python runtime for a
/// program that carries scheduler-surface intrinsics).
pub const PY_SCHED_RUNTIME: &str = r#"
# ---- PLAN-1169: the task-scheduler runtime (the A2R lane's scheduler twin) ----
# One OS thread per task chain; a bounded FIFO mailbox with sender
# backpressure; single-consumer ask/reply ports; lazy futures; an orderly
# exit drain (mailboxes close -> buffered messages still deliver -> the stop
# hooks run -> every thread joins).

import threading as _a2x_threading
import time as _a2x_time
from collections import deque as _a2x_deque

_A2X_CHAN_CLOSED = object()
_A2X_CHAN_EMPTY = object()


class _A2xChannelClosed(Exception):
    pass


class _A2xChan:
    """A bounded FIFO channel (the Rust lane's `sync_channel`): `send` parks
    the sender while the buffer is full; `close` drops the sender side —
    buffered items still deliver, then `recv` reports the closure."""

    def __init__(self, cap: int):
        self._cv = _a2x_threading.Condition()
        self._buf = _a2x_deque()
        self._cap = max(1, int(cap))
        self._closed = False
        # a reply channel whose awaiting end is gone (detach / consumed)
        self._abandoned = False
        # a failed producer publishes its trap for the awaiting end
        self.error = None

    def send(self, item) -> bool:
        with self._cv:
            while len(self._buf) >= self._cap and not self._closed:
                self._cv.wait()
            if self._closed:
                raise _A2xChannelClosed
            if self._abandoned:
                return False
            self._buf.append(item)
            self._cv.notify_all()
            _a2x_turn_advance()
            return True

    def close(self):
        with self._cv:
            self._closed = True
            self._cv.notify_all()

    def abandon(self):
        with self._cv:
            self._abandoned = True
            self._cv.notify_all()

    def recv(self):
        while True:
            with self._cv:
                while not self._buf and not self._closed:
                    self._cv.wait()
                if not self._buf:
                    return _A2X_CHAN_CLOSED
                if not _a2x_my_turn():
                    # an earlier task still owes an observation: wait for
                    # the turn to advance, then re-check this mailbox
                    _a2x_wait_turn()
                    continue
                item = self._buf.popleft()
                # a dequeue frees a slot: a parked sender may proceed
                self._cv.notify_all()
                return item

    def try_recv(self):
        with self._cv:
            if self._buf:
                item = self._buf.popleft()
                self._cv.notify_all()
                return item
            return _A2X_CHAN_CLOSED if self._closed else _A2X_CHAN_EMPTY


class _A2xTask:
    __slots__ = ("chan", "stopped", "thread", "busy", "done")

    def __init__(self, chan, stopped, thread):
        self.chan = chan
        self.stopped = stopped
        self.thread = thread
        # `busy`: the task is between a delivery and its next blocking
        # wait (its handler's observations are in flight)
        self.busy = False
        self.done = False


class _A2xRegistry:
    def __init__(self):
        self.lock = _a2x_threading.RLock()
        self.tasks = []
        # ask awaiters by 1-based port id (None = consumed / detached)
        self.awaiters = []
        # lazy futures (`~{ ... }` blocks, `~T` fn calls) by 1-based slot
        self.lazy = []
        self.go_threads = []
        self.used = False


_A2X_SCHED = _A2xRegistry()
_A2X_TLS = _a2x_threading.local()
# the turn gate: tasks take their deliveries in SPAWN order, each handler
# running to its next blocking wait before a later task observes (AV's
# deterministic per-task run-to-completion order — the Rust lane's free
# threads only meet it by timing).
_A2X_TURN = _a2x_threading.Condition()


def _a2x_my_turn() -> bool:
    me = _a2x_tls("task")
    for entry in _A2X_SCHED.tasks:
        if entry is me:
            return True
        if not entry.done and entry.busy:
            return False
    return True


def _a2x_wait_turn():
    with _A2X_TURN:
        _A2X_TURN.wait(0.05)


def _a2x_turn_advance():
    with _A2X_TURN:
        _A2X_TURN.notify_all()


def _a2x_task_idle(idle: bool):
    """Mark the calling task (if any) as parked on a blocking wait or
    back in its handler; a parked task does not hold the turn."""
    entry = _a2x_tls("task")
    if entry is not None:
        entry.busy = not idle
        _a2x_turn_advance()


def _a2x_sched_fail(message) -> None:
    """The scheduler's named process-level failure: the message on stderr,
    then exit 70 (the Rust lane's own transport)."""
    sys.stderr.write(f"{message}\n")
    sys.stderr.flush()
    sys.stdout.flush()
    os._exit(70)


# ---- scheduler values ----------------------------------------------------

def a2x_v_i(v) -> int:
    if isinstance(v, bool):
        return 1 if v else 0
    return int(v)


def a2x_v_b(v) -> bool:
    return bool(v)


def a2x_v_s(v) -> A2xOwnedStr:
    return a2x_str_to_owned(v)


def a2x_v_lit(v) -> A2xOwnedStr:
    return a2x_str_from_lit(v)


def a2x_v_unit(_v) -> int:
    return 0


def a2x_v_i64(v) -> int:
    # a 64-bit-typed message value narrows to the int32 mailbox domain
    return ((int(v) + 0x80000000) & 0xFFFFFFFF) - 0x80000000


def _a2x_un(v, want):
    if not isinstance(v, want):
        raise A2xTrap("SchedValue", f"scheduler value is not a {want.__name__}")
    return v


def a2x_un_i(v) -> int:
    return _a2x_un(v, int)


def a2x_un_b(v) -> bool:
    return _a2x_un(v, bool)


def a2x_un_s(v) -> A2xOwnedStr:
    return _a2x_un(v, A2xOwnedStr)


def a2x_un_i64(v) -> int:
    return _a2x_un(v, int)


def a2x_un_unit(_v):
    return None


# ---- the task thread's own state -----------------------------------------

def _a2x_tls(name):
    return getattr(_A2X_TLS, name, None)


def _a2x_release_reply(chan):
    # the task no longer holds this reply sender: its awaiting end observes
    # the closure (the Rust lane drops `TASK_REPLY`)
    if chan is not None:
        chan.close()


def _a2x_task_thread(chan, stopped, inits, driver):
    _A2X_TLS.rx = chan
    _A2X_TLS.task = None
    _A2X_TLS.stopped = stopped
    _A2X_TLS.reply = None
    _A2X_TLS.stash = None
    _A2X_TLS.recv_real = False
    entry = _a2x_tls("task")
    try:
        driver(list(inits))
    except A2xTrap:
        # the Rust adapter discards the driver's error result: the task ends
        pass
    finally:
        _a2x_release_reply(_a2x_tls("reply"))
        _A2X_TLS.reply = None
        if entry is not None:
            entry.busy = False
            entry.done = True
        _a2x_turn_advance()


def a2x_sched_spawn(cap, inits, driver) -> int:
    # no silent clamp — a 0-slot mailbox is refused by name
    cap = int(cap)
    if cap < 1:
        _a2x_sched_fail("sched: task mailbox capacity must be at least 1")
    chan = _A2xChan(cap)
    stopped = [False]
    entry = _A2xTask(chan, stopped, _a2x_threading.Thread(
        target=_a2x_task_thread, args=(chan, stopped, inits, driver), name="a2x-task"))
    with _A2X_SCHED.lock:
        _A2X_SCHED.tasks.append(entry)
        _A2X_SCHED.used = True
    entry.thread.start()
    return len(_A2X_SCHED.tasks)


def a2x_sched_singleton(name, cap, inits, driver) -> int:
    # a `#[single]` task's static handle: the registry is keyed by task name
    seen = _a2x_tls("singletons")
    if seen is None:
        seen = {}
        _A2X_TLS.singletons = seen
    key = str(name)
    if key in seen:
        return seen[key]
    handle = a2x_sched_spawn(cap, inits, driver)
    seen[key] = handle
    return handle


def a2x_sched_send(handle, msg) -> int:
    with _A2X_SCHED.lock:
        entry = _A2X_SCHED.tasks[max(int(handle) - 1, 0)] if _A2X_SCHED.tasks else None
        if entry is None:
            _a2x_sched_fail("sched: unknown task handle")
        if entry.stopped[0]:
            _a2x_sched_fail("sched: send on a closed task")
        try:
            entry.chan.send((msg, 0, None))
        except _A2xChannelClosed:
            _a2x_sched_fail("sched: send on a closed task")
    return 0


def a2x_sched_ask(handle, msg) -> int:
    reply = _A2xChan(1)
    with _A2X_SCHED.lock:
        entry = _A2X_SCHED.tasks[max(int(handle) - 1, 0)] if _A2X_SCHED.tasks else None
        if entry is None:
            _a2x_sched_fail("sched: unknown task handle")
        if entry.stopped[0]:
            _a2x_sched_fail("sched: ask on a closed task")
        port = len(_A2X_SCHED.awaiters) + 1
        _A2X_SCHED.awaiters.append(reply)
        try:
            entry.chan.send((msg, port, reply))
        except _A2xChannelClosed:
            _a2x_sched_fail("sched: ask on a closed task")
    return port


def a2x_sched_reply(value) -> int:
    reply = _a2x_tls("reply")
    if reply is None:
        _a2x_sched_fail("sched: reply is only legal while handling an ask message")
    # a reply to a detached / consumed future is a LATE result: dropped
    try:
        reply.send(value)
    except _A2xChannelClosed:
        pass
    return 0


def a2x_sched_await(port):
    port = int(port)
    with _A2X_SCHED.lock:
        idx = max(port - 1, 0)
        if idx >= len(_A2X_SCHED.awaiters):
            _a2x_sched_fail("sched: await on an unknown future")
        reply = _A2X_SCHED.awaiters[idx]
        _A2X_SCHED.awaiters[idx] = None
    if reply is None:
        _a2x_sched_fail("sched: await on an already-consumed future")
    _a2x_task_idle(True)
    try:
        value = reply.recv()
    finally:
        _a2x_task_idle(False)
    if value is _A2X_CHAN_CLOSED:
        # a producer that trapped publishes its error for this end: the
        # trap crosses the await as the catchable language error it is
        if reply.error is not None:
            raise reply.error
        _a2x_sched_fail("sched: task closed without replying")
    return value


def a2x_sched_recv():
    if _a2x_tls("reply") is not None:
        # the previous ask's handler returned WITHOUT a reply: its future
        # ends with the named error (a later reply is the dropped late one)
        _A2X_TLS.reply.error = A2xTrap("LangError", "task closed without replying")
        _a2x_release_reply(_A2X_TLS.reply)
        _A2X_TLS.reply = None
    stash = _a2x_tls("stash")
    if stash is not None:
        _A2X_TLS.stash = None
        env = stash
    else:
        rx = _a2x_tls("rx")
        # parked on the mailbox: no observation is in flight
        _a2x_task_idle(True)
        env = rx.recv() if rx is not None else _A2X_CHAN_CLOSED
        _a2x_task_idle(False)
    if env is _A2X_CHAN_CLOSED:
        _A2X_TLS.recv_real = False
        return 0
    _A2X_TLS.recv_real = True
    # the previous message's reply sender is dropped here
    _a2x_release_reply(_a2x_tls("reply"))
    _A2X_TLS.reply = env[2]
    return env[0]


def a2x_sched_port() -> int:
    return 1 if _a2x_tls("reply") is not None else 0


def a2x_sched_stopping() -> bool:
    # a just-delivered REAL message masks stopping for exactly one check
    if _a2x_tls("recv_real"):
        _A2X_TLS.recv_real = False
        return False
    # stopping = the mailbox is EXHAUSTED: pending messages deliver first
    if _a2x_tls("stash") is not None:
        return False
    rx = _a2x_tls("rx")
    pulled = rx.try_recv() if rx is not None else _A2X_CHAN_CLOSED
    if pulled is _A2X_CHAN_CLOSED:
        return True
    if pulled is _A2X_CHAN_EMPTY:
        return False
    # PEEK by pulling into the stash — the message is not consumed here
    _A2X_TLS.stash = pulled
    return False


def a2x_sched_sleep(ms) -> int:
    _a2x_task_idle(True)
    _a2x_time.sleep(max(int(ms), 0) / 1000.0)
    _a2x_task_idle(False)
    return 0


def a2x_sched_go(args, f) -> int:
    thread = _a2x_threading.Thread(target=f, args=(list(args),), name="a2x-go")
    with _A2X_SCHED.lock:
        _A2X_SCHED.go_threads.append(thread)
        _A2X_SCHED.used = True
    thread.start()
    return 0


def a2x_sched_future_lazy(f, env) -> int:
    # nothing runs yet — the thunk's thread spawns on the first await/go
    with _A2X_SCHED.lock:
        _A2X_SCHED.lazy.append({"f": f, "env": list(env), "port": None})
        return -len(_A2X_SCHED.lazy)


def _a2x_sched_materialize(handle) -> int:
    handle = int(handle)
    if handle >= 0:
        return handle
    with _A2X_SCHED.lock:
        idx = max(-handle - 1, 0)
        slot = _A2X_SCHED.lazy[idx] if idx < len(_A2X_SCHED.lazy) else None
        if slot is None:
            _a2x_sched_fail("sched: await on an unknown future")
        if slot["port"] is not None:
            return slot["port"]
        f, env = slot["f"], slot["env"]
    reply = _A2xChan(1)

    def run():
        try:
            value = f(list(env))
        except A2xTrap as trap:
            # the body trapped: publish it for the awaiting end (a trap
            # in an awaited body is the catchable language error it is)
            reply.error = trap
            reply.close()
            return
        # the awaiting end may be gone: the late result is dropped
        try:
            reply.send(value)
        except _A2xChannelClosed:
            pass

    thread = _a2x_threading.Thread(target=run, name="a2x-future")
    with _A2X_SCHED.lock:
        port = len(_A2X_SCHED.awaiters) + 1
        _A2X_SCHED.awaiters.append(reply)
        _A2X_SCHED.go_threads.append(thread)
        slot["port"] = port
    thread.start()
    return port


def a2x_sched_await_any(handle):
    return a2x_sched_await(_a2x_sched_materialize(handle))


def a2x_sched_detach(handle) -> int:
    # `go` CONSUMES the deferred value: a later await on it is the
    # already-consumed failure
    port = _a2x_sched_materialize(handle)
    if port >= 1:
        with _A2X_SCHED.lock:
            idx = port - 1
            if idx < len(_A2X_SCHED.awaiters):
                if _A2X_SCHED.awaiters[idx] is not None:
                    _A2X_SCHED.awaiters[idx].abandon()
                _A2X_SCHED.awaiters[idx] = None
    return 0


def a2x_sched_stop(handle) -> int:
    with _A2X_SCHED.lock:
        idx = int(handle) - 1
        if 0 <= idx < len(_A2X_SCHED.tasks):
            entry = _A2X_SCHED.tasks[idx]
            entry.stopped[0] = True
            entry.chan.close()
    return 0


def a2x_sched_drain():
    """The orderly drain: close every mailbox (buffered messages still
    deliver), raise the stop flags, join every thread."""
    with _A2X_SCHED.lock:
        for entry in _A2X_SCHED.tasks:
            entry.chan.close()
        for entry in _A2X_SCHED.tasks:
            entry.stopped[0] = True
        threads = [e.thread for e in _A2X_SCHED.tasks]
        threads.extend(_A2X_SCHED.go_threads)
    for thread in threads:
        if thread is not _a2x_threading.current_thread():
            thread.join()


def a2x_sched_drain_if_used():
    if _A2X_SCHED.used:
        a2x_sched_drain()


def a2x_sched_finish(exit_code: int):
    """End the process: once the scheduler ran, its threads must not outlive
    the observation (the Rust lane's process exit)."""
    if _A2X_SCHED.used:
        sys.stdout.flush()
        sys.stderr.flush()
        os._exit(int(exit_code))
    sys.exit(exit_code)
"#;
