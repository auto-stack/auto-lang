"""Linux measurement for one explicitly owned PLAN-1481 command.

Tree RSS sums concurrent /proc samples (shared pages can be counted twice).
wait4 includes reaped child CPU and block I/O, but ru_maxrss is the largest
individual high water mark (including pre-exec RSS). Processes shorter than
a scan may go unseen. Missing entries count observed /proc races only.
"""

import json
import os
from pathlib import Path
import select
import shutil
import signal
import sys
import tempfile
from time import monotonic_ns

_INTERVAL_NS = 10_000_000
_STARTUP_NS = 1_000_000
_PAGE_KIB = os.sysconf("SC_PAGE_SIZE") // 1024


def _snapshot(root, seen):
    # Linux assigns each child to its creating thread, including nonleaders.
    stack, visited = [root], set()
    rss = missed = counted = 0
    while stack:
        pid = stack.pop()
        if pid in visited:
            continue
        visited.add(pid)
        try:
            base = f"/proc/{pid}"
            with open(base + "/statm", "rb") as f:
                rss += int(f.read().split()[1]) * _PAGE_KIB
            seen.add(pid)
            counted += 1
            for tid in os.listdir(base + "/task"):
                try:
                    with open(f"{base}/task/{tid}/children", "rb") as f:
                        stack.extend(map(int, f.read().split()))
                except (FileNotFoundError, ProcessLookupError):
                    missed += 1
        except (FileNotFoundError, ProcessLookupError):
            missed += 1
    return rss, counted, missed


def _still_live(pids, session):
    # Sampled descendants may have made their own process groups. Report,
    # never signal, anything outside the group created by this invocation.
    for pid in pids - {session}:
        try:
            with open(f"/proc/{pid}/stat", "rb") as f:
                fields = f.read().rsplit(b") ", 1)[1].split()
            if fields[0] not in (b"Z", b"X") and int(fields[3]) == session:
                yield pid
        except (FileNotFoundError, ProcessLookupError):
            pass


def _kill_group(pid):
    try:
        os.killpg(pid, signal.SIGKILL)
    except ProcessLookupError:
        pass


def run(cmd: list[str], env: dict[str, str], log: Path,
        cancel_after: float | None = None) -> tuple[dict, bytes, bytes]:
    """Run a command directly and capture both streams without pipe backpressure."""
    exe = shutil.which(os.fspath(cmd[0]), path=env.get("PATH", os.defpath))
    if exe is None:
        raise FileNotFoundError(cmd[0])
    log.parent.mkdir(parents=True, exist_ok=True)
    out, err = log.with_suffix(".stdout"), log.with_suffix(".stderr")
    actions = [(os.POSIX_SPAWN_OPEN, 0, os.devnull, os.O_RDONLY, 0)]
    for fd, path in ((1, out), (2, err)):
        actions.append((os.POSIX_SPAWN_OPEN, fd, str(path),
                        os.O_WRONLY | os.O_CREAT | os.O_TRUNC | os.O_NOFOLLOW, 0o600))

    pid = pidfd = reaped = None
    cancelled = False
    seen, interrupts, handlers = set(), [], {}
    peak = samples = missed = max_processes = max_gap = 0
    try:
        # Defer delivery until the child is reaped, including signals that
        # arrive between the spawn syscall and assignment of its return PID.
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            handlers[sig] = signal.signal(sig, lambda n, _: interrupts.append(n))
        start = last = monotonic_ns()
        deadline = start + int(cancel_after * 1e9) if cancel_after is not None else None
        pid = os.posix_spawn(exe, cmd, env, file_actions=actions, setsid=True,
                             setsigdef=(signal.SIGPIPE,), setsigmask=())
        pidfd = os.pidfd_open(pid)
        while True:
            tick = monotonic_ns()
            max_gap = max(max_gap, tick - last)
            last = tick
            rss, count, lost = _snapshot(pid, seen)
            peak = max(peak, rss)
            max_processes = max(max_processes, count)
            samples += 1
            missed += lost
            now = monotonic_ns()
            if interrupts or (deadline is not None and now >= deadline):
                if not select.select([pidfd], [], [], 0)[0]:
                    _kill_group(pid)
                    cancelled = True
                break
            # The first statm can be zero before ELF startup. Fingerprint
            # queries can finish entirely inside one normal sample period.
            until = tick + (_STARTUP_NS if tick - start < _INTERVAL_NS else _INTERVAL_NS)
            if deadline is not None:
                until = min(deadline, until)
            if select.select([pidfd], [], [], max(0, until - now) / 1e9)[0]:
                break
        reaped, status, usage = os.wait4(pid, 0)
        end = monotonic_ns()
        wall = end - start
        max_gap = max(max_gap, end - last)
    finally:
        try:
            if pid is not None and reaped is None:
                _kill_group(pid)
                os.wait4(pid, 0)
        finally:
            if pidfd is not None:
                os.close(pidfd)
            for sig, handler in handlers.items():
                signal.signal(sig, handler)

    metrics = dict(
        pid=pid, reaped_pid=reaped, rc=os.waitstatus_to_exitcode(status), wall_ns=wall,
        user_ns=round(usage.ru_utime * 1e9), sys_ns=round(usage.ru_stime * 1e9),
        io_in_blocks=usage.ru_inblock, io_out_blocks=usage.ru_oublock,
        kernel_maxrss_kib=usage.ru_maxrss, tree_peak_kib=peak,
        samples=samples, interval_ms=_INTERVAL_NS // 1_000_000, max_gap_ns=max_gap,
        startup_interval_ms=_STARTUP_NS // 1_000_000,
        missed=missed, processes=len(seen), max_processes=max_processes,
        cancelled=cancelled, complete=not interrupts, live_pids=list(_still_live(seen, pid)),
    )
    log.with_suffix(".metrics.json").write_text(json.dumps(metrics) + "\n")
    if interrupts:
        raise KeyboardInterrupt(f"signal {interrupts[0]} during {cmd[0]}")
    return metrics, out.read_bytes(), err.read_bytes()


def validate(metrics):
    """Reject an incomplete measurement independently of the command's outcome."""
    for key in ("pid", "wall_ns", "samples", "interval_ms", "processes", "max_processes",
                "tree_peak_kib", "kernel_maxrss_kib", "startup_interval_ms", "user_ns", "sys_ns", "missed",
                "io_in_blocks", "io_out_blocks", "max_gap_ns"):
        n = metrics.get(key)
        if type(n) is not int or n < 0:
            raise ValueError(f"missing or invalid measurement: {key}")
    if not all(metrics[k] for k in ("pid", "wall_ns", "samples", "interval_ms", "processes",
                                     "max_processes", "tree_peak_kib", "kernel_maxrss_kib")):
        raise ValueError("empty process measurement")
    if (metrics["max_processes"] > metrics["processes"]
            or metrics["interval_ms"] * 1_000_000 != _INTERVAL_NS
            or metrics["startup_interval_ms"] * 1_000_000 != _STARTUP_NS
            or metrics["max_gap_ns"] > metrics["wall_ns"]
            or metrics["wall_ns"] > (metrics["samples"] + 1) * metrics["max_gap_ns"]):
        raise ValueError("truncated process tree or sampling interval")
    if (metrics.get("complete") is not True or metrics.get("live_pids") != []
            or metrics.get("reaped_pid") != metrics["pid"]
            or type(metrics.get("rc")) is not int or type(metrics.get("cancelled")) is not bool):
        raise ValueError("incomplete process tree or missing terminal status")


def _self_test():
    if not __debug__:
        raise RuntimeError("self-test requires Python assertions")
    start = monotonic_ns()
    env = dict(os.environ)
    with tempfile.TemporaryDirectory(dir=env["AUTO_PLAN_ARTIFACTS"]) as tmp:
        # The child is created by a secondary thread and lives for 12 scans.
        script = """
import subprocess, sys, threading
def child():
    subprocess.run([sys.executable, '-B', '-c', 'import time; time.sleep(.12)'], check=True)
t = threading.Thread(target=child)
t.start()
t.join()
print('done')
print('err', file=sys.stderr)
sys.exit(7)
"""
        m, out, err = run([sys.executable, "-B", "-c", script], env, Path(tmp) / "tree")
        validate(m)
        assert m["rc"] == 7 and out == b"done\n" and err == b"err\n"
        assert m["max_processes"] >= 2 and m["samples"] >= 2
        for bad in ({"samples": 0}, {"processes": 1}, {"max_gap_ns": 0},
                    {"complete": False}, {"reaped_pid": -1}, {"live_pids": [1]}):
            try:
                validate({**m, **bad})
            except ValueError:
                continue
            raise AssertionError(f"undetected invalid sample: {bad}")
        cancelled, _, _ = run([sys.executable, "-B", "-c", "import time; time.sleep(3)"],
                              env, Path(tmp) / "cancel", cancel_after=0.05)
        validate(cancelled)
        assert cancelled["cancelled"] and cancelled["rc"] == -signal.SIGKILL
    print(json.dumps(dict(tree=m, cancel=cancelled, elapsed_ns=monotonic_ns() - start)))


if __name__ == "__main__" and sys.argv[1:] == ["--self-test"]:
    _self_test()
