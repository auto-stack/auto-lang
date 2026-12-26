"""Executed inside GDB for *its own* Gen1 child. Keep probes out of timing runs."""
import os
import signal
import threading

import gdb


def register(name):
    return int(gdb.selected_frame().read_register(name))


def stack():
    frame = gdb.newest_frame()
    frames = []
    # Report truncated and unknown frames as such. Never impute a caller.
    while frame is not None and len(frames) < 24:
        try:
            frames.append(str(int(frame.pc())))
            frame = frame.older()
        except gdb.error:
            break
    return " ".join(frames)


def sample(pid):
    # GDB and its child execute synchronously. Arm the next interrupt only
    # after the previous stack has been read. Do not charge pauses to Gen1.
    done = threading.Event()
    armed = threading.Event()
    stops = []
    gdb.events.stop.connect(stops.append)
    gdb.execute("handle SIGSTOP stop nopass")

    def interrupt():
        i = 0
        while armed.wait(0.02) or not done.is_set():
            if not armed.is_set():
                continue
            armed.clear()
            i += 1
            if done.wait(0.001 + (i * 37 % 101) / 100000):
                break
            try:
                signal.pidfd_send_signal(child_fd, signal.SIGSTOP)
            except ProcessLookupError:
                break

    child_fd = os.pidfd_open(pid)
    thread = threading.Thread(target=interrupt)
    thread.start()
    try:
        while gdb.selected_inferior().pid:
            armed.set()
            gdb.execute("continue", to_string=True)
            if not gdb.selected_inferior().pid:
                break
            if getattr(stops.pop(), "stop_signal", None) != "SIGSTOP":
                raise ValueError("unexpected sample stop")
            print("sample-pcs", stack())
    finally:
        done.set()
        thread.join()
        os.close(child_fd)


def witness():
    # First entry only. This proves a real execution, not an invocation count.
    names = ("mn_coll_str_len", "ac_rt_text_scalars", "mn_coll_clone", "mn_coll_share",
             "mn_coll_move", "ac_rt_own_clone", "ac_rt_own_from_lit")
    entries = {gdb.Breakpoint("*" + name).number: name for name in names}
    returns = {}
    stops = []
    gdb.events.stop.connect(stops.append)
    while gdb.selected_inferior().pid:
        gdb.execute("continue", to_string=True)
        if not gdb.selected_inferior().pid:
            break
        event = stops.pop()
        point, = event.breakpoints
        point.enabled = False
        number = point.number
        if number in returns:
            name, length = returns.pop(number)
            # For positive lengths the successful runtime path cannot return
            # a null pointer. Only report payload, never allocator overhead.
            if register("x0") == 0 or length <= 0:
                raise ValueError("not a successful nonempty copy")
            print("copied", name, length)
        else:
            name = entries[number]
            print("witness", name, stack())
            if name in ("ac_rt_own_clone", "ac_rt_own_from_lit"):
                ret = gdb.Breakpoint(f"*{register('x30')}")
                returns[ret.number] = (name, register("x1") & 0xffffffff)
    if returns:
        raise ValueError("unfinished copy")


child = gdb.selected_inferior().pid
print("probe-pid", child)
if os.environ["MIR_DIAGNOSTIC"] == "sample":
    sample(child)
else:
    witness()
print("probe-exit", int(gdb.parse_and_eval("$_exitcode")))
