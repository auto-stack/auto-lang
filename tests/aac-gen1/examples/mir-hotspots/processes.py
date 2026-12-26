"""Read only the children of the experiment. A PID alone is not an identity."""
from contextlib import contextmanager
import os
from pathlib import Path
from threading import Event, Thread

from cycle import sha, require


def processes(pid, ancestry=()):
    root = Path(f"/proc/{pid}")
    try:
        children = set()
        for task in (root / "task").iterdir():
            try:
                children.update(map(int, (task / "children").read_bytes().split()))
            except (FileNotFoundError, ProcessLookupError):
                continue
    except (FileNotFoundError, ProcessLookupError):
        return
    for child in children:
        lineage = (*ancestry, pid)
        yield child, lineage
        yield from processes(child, lineage)


@contextmanager
def watch(exe):
    """Only used in diagnostics. No process scan is added to a timed batch."""
    done = Event()
    seen, errors = {}, []

    def poll():
        try:
            while not done.is_set():
                for pid, ancestry in processes(os.getpid()):
                    root = Path(f"/proc/{pid}")
                    try:
                        image = root / "exe"
                        if not image.samefile(exe):
                            continue
                        # Field 22 of stat. Parenthesized comm may include spaces.
                        tick = int((root / "stat").read_bytes().rsplit(b") ", 1)[1].split()[19])
                        if (pid, tick) not in seen:
                            seen[pid, tick] = dict(pid=pid, start=tick, ancestry=ancestry,
                                                   sha256=sha(image))
                    except (FileNotFoundError, ProcessLookupError):
                        continue
                done.wait(0.005)
        except Exception as exc:
            errors.append(exc)

    thread = Thread(target=poll)
    thread.start()
    try:
        yield seen
    finally:
        done.set()
        thread.join()
        if errors:
            raise errors[0]


def check(samples, observed, owner, digest, n):
    require(len(samples) == n == len(observed)
            and len({(p["pid"], p["start"]) for p in samples}) == n, "missing or duplicate Gen1")
    for point in samples:
        pid, start = point["pid"], point["start"]
        require((pid, start) in observed and owner in observed[pid, start]["ancestry"],
                "wrong Gen1 PID")
        require(point["sha256"] == observed[pid, start]["sha256"] == digest, "wrong Gen1 ELF")


def controls(observed, owner, expected, other):
    check(list(observed.values()), observed, owner, expected, 1)
    sample, = observed.values()
    for wrong, reason in [({"pid": owner}, "wrong Gen1 PID"),
                          ({"sha256": other}, "wrong Gen1 ELF")]:
        try:
            check([sample | wrong], observed, owner, expected, 1)
        except ValueError as exc:
            if str(exc) != reason:
                raise
        else:
            raise AssertionError(f"accepted {reason}")
