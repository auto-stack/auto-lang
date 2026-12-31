"""Spark A/A lease and sampled interference detection for PLAN-1520.

The lease coordinates cooperating local campaigns. Linux /proc polling can
miss jobs shorter than the sample gap. Never stop unrelated work.
"""
from collections import deque
import fcntl
import json
import math
import os
from pathlib import Path
import re
import threading
import time

INTERVAL = 0.5
MAX_GAP_NS = 2_000_000_000
SPAN_NS = 2_000_000_000
MODES = ("strict", "pinned-cores")
HZ = os.sysconf("SC_CLK_TCK")
STACK = Path(__file__).resolve().parents[4]
JOBS = re.compile(
    r"cargo(?:-nextest)?|rustc|rustdoc|nextest.*|pytest.*|ctest|cmake|ninja|make|"
    r"(?:cc|c\+\+|gcc|g\+\+|cc1plus|cc1|clang(?:\+\+)?|ld|ld\.lld|rust-lld)(?:-\d+)?|"
    r"qemu-system-.*|bridge|aace-prepare-aa|gen-next|compiler\.elf|boot\.elf|m8-aace-cli|ace-aac-bridge.*|mir-hotspots|gen1-observe")
RUNNERS = re.compile(
    rb"(?:.*/)?(?:fixed-tests|test_[^/]*|aace_aa[^/]*|aace_native_cycle|"
    rb"ace_linux_suite|pytest|cycle|run_tests|aace_cycle_sdk)\.py|pytest|unittest")


def snapshot():
    """One pass over all visible user processes. Keep PID reuse distinct."""
    tasks = {}
    races = 0
    for name in os.listdir("/proc"):
        if not name.isdecimal():
            continue
        try:
            with open(f"/proc/{name}/stat", "rb") as stream:
                prefix, _, fields = stream.read().rpartition(b") ")
            fields = fields.split()
            if fields[0] in (b"X", b"Z") or int(fields[6]) & 0x200000:  # PF_KTHREAD
                continue
            comm = prefix.partition(b"(")[2].decode(errors="replace")
            job = JOBS.fullmatch(comm) is not None
            if comm.startswith("python") or comm in ("auto-ui-tool", "bash"):
                # Inspect script names, never persist arbitrary argument lists.
                with open(f"/proc/{name}/cmdline", "rb") as stream:
                    args = stream.read(1024).split(b"\0")
                if comm == "auto-ui-tool":
                    job = b"--internal-vm-exec-ace" in args
                elif comm == "bash":
                    job = any(b"/plan-artifacts/" in arg and arg.endswith(b"/batch")
                              for arg in args[1:3])
                else:
                    job = any(RUNNERS.fullmatch(arg) or arg.endswith(b"/experiments/zcore/arm64/run.py")
                              or (b"/tests/" in b"/" + arg and arg.endswith(b".py"))
                              for arg in args[1:5])
            tasks[int(name)] = (int(fields[1]), int(fields[19]), comm,
                                int(fields[11]) + int(fields[12]), job)
        except (FileNotFoundError, ProcessLookupError):
            races += 1
    if 1 not in tasks or os.getpid() not in tasks:
        raise RuntimeError("incomplete process visibility")
    return tasks, races


def external(tasks, owner):
    own = {owner}
    while True:
        children = {pid for pid, row in tasks.items() if row[0] in own} - own
        if not children:
            break
        own.update(children)
    return {(pid, birth): (name, ticks, job) for pid, (_, birth, name, ticks, job)
            in tasks.items() if pid not in own}


def leases():
    """Honor fixed-test leases in main and grouped checkouts. Never reclaim."""
    for pattern in ("auto-*/target/test-groups/active", ".wt/*/*/target/test-groups/active"):
        for path in STACK.glob(pattern):
            yield str(path.relative_to(STACK))


class Observer:
    def __init__(self, mode="strict"):
        if mode not in MODES:
            raise ValueError(f"unknown occupancy mode: {mode!r}")
        self.mode = mode
        self.history = deque()
        self.conflicts = {}
        self.external_observations = {}
        self.report = dict(samples=0, races=0, max_gap_ns=0, peak_external_cores=0,
                           peak_process_cores=0, interval_ms=500, start_ns=time.time_ns())

    def record(self, now, tasks, races, active):
        stats = self.report
        stats["samples"] += 1
        stats["races"] += races

        def mark(reason, key, **info):
            target = self.conflicts if (self.mode == "strict" or reason == "gap") else self.external_observations
            target.setdefault((reason, key), dict(reason=reason, sample=stats["samples"], **info))

        if self.history:
            gap = now - self.history[-1][0]
            stats["max_gap_ns"] = max(gap, stats["max_gap_ns"])
            if gap > MAX_GAP_NS or gap <= 0:
                mark("gap", 0, gap_ns=gap)
        for path in active:
            mark("lease", path, path=path)
        for key, (comm, _, job) in tasks.items():
            if job:
                mark("job", key, pid=key[0], start_tick=key[1], comm=comm)
        self.history.append((now, tasks))
        while len(self.history) > 1 and now - self.history[1][0] >= SPAN_NS:
            self.history.popleft()
        start, old = self.history[0]
        if now - start < SPAN_NS:
            return False
        window = (now - start) / 1e9 * HZ
        # A process first seen during the interval contributes from birth.
        usage = [((ticks - (old[key][1] if key in old else 0)) / window, key, comm)
                 for key, (comm, ticks, _) in tasks.items()]
        total = sum(item[0] for item in usage)
        peak, key, comm = max(usage, default=(0, (0, 0), ""))
        stats["peak_external_cores"] = max(stats["peak_external_cores"], total)
        stats["peak_process_cores"] = max(stats["peak_process_cores"], peak)
        if peak >= 0.8 or total >= 2:
            mark("cpu", key, pid=key[0], start_tick=key[1], comm=comm,
                 cores=peak, total_cores=total)
        return True

    def sample(self):
        tasks, races = snapshot()
        return self.record(time.monotonic_ns(), external(tasks, os.getpid()), races, leases())

    def result(self):
        out = dict(self.report, mode=self.mode, end_ns=time.time_ns(),
                   conflicts=list(self.conflicts.values()),
                   clean=not self.conflicts and self.report["samples"] >= 2)
        if self.mode == "pinned-cores":
            out["external_observations"] = list(self.external_observations.values())
        return out


def validate(report, expected_mode="strict"):
    """Recheck the observation criteria when reading a saved pair report."""
    if expected_mode not in MODES:
        raise ValueError(f"unknown occupancy mode: {expected_mode!r}")
    integers = ("samples", "races", "start_ns", "end_ns", "wait_ns", "max_gap_ns", "interval_ms")
    if (not isinstance(report, dict) or type(report.get("clean")) is not bool
            or not isinstance(report.get("conflicts"), list)
            or any(type(report.get(k)) is not int or report[k] < 0 for k in integers)
            or any(type(report.get(k)) not in (int, float)
                   or not math.isfinite(report[k]) or report[k] < 0
                   for k in ("peak_external_cores", "peak_process_cores"))
            or report["samples"] < 2 or report["end_ns"] <= report["start_ns"]
            or report["interval_ms"] != 500 or report["wait_ns"] < SPAN_NS
            or report["peak_external_cores"] < report["peak_process_cores"]):
        raise ValueError("incomplete window report")
    mode = report.get("mode", "strict")
    if mode != expected_mode:
        raise ValueError(f"window mode mismatch: {mode!r} != {expected_mode!r}")
    if mode == "strict":
        if "external_observations" in report:
            raise ValueError("unexpected external_observations in strict report")
        clean = (not report["conflicts"] and 0 < report["max_gap_ns"] <= MAX_GAP_NS
                 and report["peak_process_cores"] < 0.8 and report["peak_external_cores"] < 2)
    else:
        if "mode" not in report or not isinstance(report.get("external_observations"), list):
            raise ValueError("incomplete pinned-cores window report")
        clean = (not report["conflicts"] and 0 < report["max_gap_ns"] <= MAX_GAP_NS)
    if clean != report["clean"]:
        raise ValueError("inconsistent window report")
    return clean


class Window:
    """Acquire once, then wait_idle -> start_pair -> end_pair for every attempt."""
    def __init__(self, root, mode="strict"):
        if mode not in MODES:
            raise ValueError(f"unknown occupancy mode: {mode!r}")
        self.root = Path(root)
        self.mode = mode
        self.lock = self.worker = None
        self.ready = False

    def __enter__(self):
        plan = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
        if (plan != STACK / "plan-artifacts/plan-1520" or
                not self.root.is_relative_to(plan / "t04") or self.root.resolve() != self.root or
                "DGX_Spark" not in Path("/sys/class/dmi/id/product_name").read_text()):
            raise ValueError("wrong Spark campaign root")
        self.root.mkdir(parents=True, exist_ok=True)
        self.lock = (plan / "cycle.lock").open("a")
        try:
            fcntl.flock(self.lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BaseException:
            self.lock.close()
            raise
        return self

    def __exit__(self, *_):
        try:
            if self.worker is not None:
                self.end_pair()
        finally:
            self.lock.close()

    def wait_idle(self):
        if not self.lock or self.lock.closed or self.worker is not None:
            raise RuntimeError("missing lease or pair still active")
        start = time.monotonic_ns()
        check = Observer(self.mode)
        self.ready = False
        with (self.root / "window-waits.jsonl").open("a") as log:
            while True:
                full = check.sample()
                self.wait_ns = time.monotonic_ns() - start
                if check.conflicts or full or self.wait_ns >= 60_000_000_000:
                    self.ready = full and not check.conflicts
                    print(json.dumps(dict(check.result(), clean=self.ready, wait_ns=self.wait_ns)),
                          file=log, flush=True)
                    if self.ready or self.wait_ns >= 60_000_000_000:
                        return self.ready
                    check = Observer(self.mode)
                time.sleep(min(INTERVAL, 60 - self.wait_ns / 1e9))

    def start_pair(self):
        if not self.ready or self.lock.closed:
            raise RuntimeError("wait for an idle window before every pair")
        self.ready = False
        self.stop = threading.Event()
        self.check = Observer(self.mode)
        self.check.sample()

        def observe():
            try:
                while not self.stop.wait(INTERVAL):
                    self.check.sample()
            except Exception as exc:
                self.check.conflicts["observer"] = dict(reason="observer", error=repr(exc))

        self.worker = threading.Thread(target=observe, name="spark-aa")
        self.worker.start()

    def end_pair(self):
        if self.worker is None:
            raise RuntimeError("no pair active")
        self.stop.set()
        self.worker.join()
        self.worker = None
        self.check.sample()
        return dict(self.check.result(), wait_ns=self.wait_ns)
