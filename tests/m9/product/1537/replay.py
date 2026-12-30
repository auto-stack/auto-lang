"""PLAN-1537 targeted SDK integration. Requires explicit CLI, SDK and AAC MIR preparation."""
import argparse
import hashlib
import json
import re
import struct
import subprocess
from pathlib import Path
from time import perf_counter

ROOT = Path(__file__).resolve().parents[4]
CORPUS = ROOT / "crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad"


def require(ok, why):
    if not ok:
        raise ValueError(why)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def seal(body):
    checksum = 0xCBF29CE484222325
    for b in body:
        checksum = (checksum ^ b) * 0x100000001B3 & 0xffffffffffffffff
    return bytes(body) + struct.pack("<Q", checksum)


def wire_layout(abc, *, unstarted=False):
    """Walk the small compiler-produced 460 profile. Never scan operands for opcode bytes."""
    require(abc == seal(abc[:-8]) and abc.startswith(b"AVAD\x05\0\x06\0"), "closure envelope")
    cursor = 12

    def read(fmt):
        nonlocal cursor
        values = struct.unpack_from("<" + fmt, abc, cursor)
        cursor += struct.calcsize("<" + fmt)
        return values

    def field(fmt):
        return read(fmt)[0]

    ntypes, nconsts, imports, nfuncs, entry, caps = read("IIIIIH")
    require(not imports and entry < nfuncs, "unexpected module")
    for _ in range(caps):
        read(f"{field('H')}s")
    require(read("4sH") == (b"HOST", 0), "host calls")
    tags, type_positions = [], []
    for _ in range(ntypes):
        type_positions.append(cursor)
        tags.append(field("B"))
        if tags[-1] in (2, 17):
            read(f"{field('I') + 1}I")
        else:
            require(tags[-1] in {0, 1, 3, 4, 5, 6, 8, 9, 10, 18, 19, 20, 21}, "unexpected type")
    constants = {}
    for _ in range(nconsts):
        tag = field("B")
        if tag == 0:
            offset = cursor
            constants[field("i")] = offset
        else:
            require(tag == 7, "unexpected constant")
            read(f"{field('I')}s")
    functions = []
    for _ in range(nfuncs):
        sig_pos = cursor
        sig, nlen = read("IH")
        name = field(f"{nlen}s").decode()
        slots = [(cursor + 1, read("BI")[1]) for _ in range(field("I"))]
        entry_pos = cursor
        require(read("II") == (0, 1), "single-block control")
        ops = []
        for _ in range(field("I")):
            pos = cursor
            op = field("B")
            if op == 5:
                args = read("BIIB")
                args += read(f"{args[-1]}I")
            elif op == 50:
                args = read("IBIB")
                args += read("BI" * args[-1])
            else:
                args = read({1: "II", 2: "II", 3: "BIII", 11: "II", 12: "II", 14: "I",
                             19: "II", 24: "II", 52: "IH", 70: "I", 71: "II", 84: "II"}[op])
            ops.append((op, pos, args))
        term_pos = cursor
        term = read("BI")
        env = read(f"{field('B')}I") if field("B") == 1 else None
        functions.append(dict(name=name, sig=sig, slots=slots, ops=ops, term=term, env=env,
                              sig_pos=sig_pos, entry_pos=entry_pos, term_pos=term_pos, end_pos=cursor))

    main = functions[entry]
    create, future, copy, wait = main["ops"][-4:]
    require([create[0], future[0], copy[0], wait[0]] == [50, 84, 2, 1 if unstarted else 71],
            "task sequence")
    dest, kind, callee, n, mode, src = create[2]
    task = functions[callee]
    require(kind == 0 and n == 1 and mode == 0 and task["env"] == (main["slots"][src][1],)
            and tags[task["env"][0]] == 0, "task must move only the computed int")
    require(future[2][0] == dest and future[2][1] == copy[2][1] and (unstarted or copy[2][0] == wait[2][0])
            and main["term"] == (18, wait[2][0 if unstarted else 1]), "future handoff")
    require([i[0] for i in task["ops"]] == [1, 70, 52, 1, 3], "sleep and capture")
    require(task["ops"][2][2][1] == 0, "wrong environment field")
    call, = [args for op, _, args in main["ops"] if op == 5]
    helper = functions[call[1]]
    return dict(main=main, task=task, helper=helper, helper_sig_pos=type_positions[helper["sig"]],
                create=create[1],
                future=future[1], wait=wait[1],
                sleep=task["ops"][1][1], field=task["ops"][2][1], add=constants[36],
                delay=constants[25], dst=dest, callee=callee)


def data_family(instr):
    # AVAD data profile. Keep a valid companion to distinguish the wrong family
    # from an earlier rejection in the header, types, slots or checksum.
    header = struct.pack("<4s4H5IH", b"AVAD", 1, 2, 0, 0, 2, 1, 0, 1, 0, 0)
    types = struct.pack("<BBII", 0, 2, 0, 0)
    const = struct.pack("<Bi", 0, 27)
    fn = struct.pack("<IH1sIBIIII", 1, 1, b"f", 1, 2, 0, 0, 1, 2)
    return seal(header + types + const + fn + struct.pack("<BII", 1, 0, 0)
                + instr + struct.pack("<BI", 18, 0))


def change(abc, offset, fmt, value):
    body = bytearray(abc[:-8])
    struct.pack_into("<" + fmt, body, offset, value)
    return seal(body)


def observe(events, expected):
    """Exact edge order checks one retain/release, one wake and no extra poll."""
    require([(op, port, data) for op, port, data, _ in events] == expected, str(events))
    steps = [step for _, _, _, step in events]
    require(steps == sorted(steps), "reordered steps")
    for task in {port for _, port, _, _ in events}:
        by_name = {op: step for op, port, _, step in events if port == task}
        if "take" in by_name:
            require(by_name["park"] < by_name["start"] < by_name["publish"] < by_name["wake"]
                    == by_name["take"], "already-published result must be taken on first resumed poll")
        if "fire" in by_name:
            require(by_name["sleep"] < by_name["fire"] == by_name["resume"], "sleep never suspended")


class Replay:
    def __init__(self, args):
        self.args = args
        self.out = args.out
        self.tools = json.loads((args.sdk / "sdk-manifest.json").read_bytes())
        self.hashes = {k: v["sha256"] for k, v in self.tools["tools"].items()}
        self.aav = args.sdk / "bin/aav"
        self.binary = Path(args.aav)
        require(sha(self.binary.read_bytes()) == sha(self.aav.read_bytes()) == self.hashes["aav"],
                "prepared AAV differs from packaged AAV")
        self.rows = []

    def run(self, name, argv, rc):
        proc = subprocess.run(argv, cwd=self.out, env={}, capture_output=True, text=True, timeout=8)
        require(proc.returncode == rc, (name, proc.returncode, proc.stdout, proc.stderr))
        require("must-not-run" not in proc.stdout + proc.stderr, name)
        return proc

    def cli(self, name, source, expected, default=False):
        start = perf_counter()
        folder = self.out / name
        project = folder / "project"
        project.mkdir(parents=True)
        (project / "main.at").write_bytes(source)
        argv = [self.args.cli, "--cache-dir", folder / "cache", "--sdk-root"]
        if default:
            argv += [folder / "no-sdk", "check", "--project", project]
        else:
            argv += [self.args.sdk, "--ace-impl=auto", "run", "--project", project]
        rec = json.loads(self.run(name, argv, 0).stdout)
        require(rec["schema"] == "m8.aace-cli-receipt/1" and rec["ok"], name)
        if default:
            require(rec["ace_impl"] == "rust" and rec["origin"] == "default_omitted"
                    and rec["race_invocations"] == 1 and rec["aace_invocations"] == 0
                    and rec["sdk_probed"] is False, "unexpected SDK probe")
            abc = None
        else:
            path, = (folder / "cache").rglob("s.abc")
            abc = path.read_bytes()
            require(rec["ace_impl"] == "auto" and rec["aace_invocations"] == 2
                    and rec["race_invocations"] == rec["project_rs_invocations"] == 0
                    and rec["command"] == "run" and rec["sdk_probed"] and rec["origin"] == "cli_flag"
                    and rec["sdk_digest"] == self.tools["sdk_digest"] and rec["tool_sha256"] == self.hashes
                    and rec["abc_sha256"] == sha(abc) and rec["abc_bytes"] == len(abc)
                    and rec["aav_status"] == "OK" and rec["aav_result"] == expected
                    and rec["aav_steps"] > 0 and rec["aav_live_allocs"] == 0, (name, rec))
        self.rows.append(dict(name=name, receipt=rec, source=sha(source), seconds=perf_counter() - start))
        return abc, rec

    def check(self, name, data, *, verdict="OK", code="ok", value="", fuel=1000000,
              edges=None, ct=False, entry="-"):
        start = perf_counter()
        path = self.out / f"{name}.abc"
        path.write_bytes(data)
        argv = [self.binary]
        if ct:
            argv += ["cte-eval"]
        elif edges is not None:
            argv += ["trace-schedule"]
        argv += [path, entry]
        if ct:
            argv += ["strict"]
        proc = self.run(name, argv + [str(fuel)], {"OK": 0, "REJECT": 3, "TRAP": 2}[verdict])
        counters = dict(re.findall(r"^MN-COLL (\w+)=(\d+)$", proc.stderr, re.M))
        require(counters["allocs"] == counters["frees"] and
                all(counters[k] == "0" for k in ("live", "bytes", "invalid", "arena_live", "arena_invalid")),
                (name, counters))
        observed, events = {}, []
        for line in proc.stdout.splitlines():
            k, v = line.split("=", 1)
            if k == "SCHED":
                op, port, number, step = v.split(",")
                events.append((op, int(port), int(number), int(step)))
            else:
                require(k not in observed, (name, line))
                observed[k] = v
        steps = int(observed["STEPS"])
        expected = dict(STATUS=verdict, CODE=code, RESULT=value, LIVE_ALLOCS="0", STEPS=str(steps))
        if ct:
            expected.update(FORMAT="AR01", EXTERNAL_CALLS="0")
        require(observed == expected and (steps == 0 if verdict == "REJECT" else steps > 0),
                (name, observed, expected))
        observe(events, edges or [])
        path.unlink()
        self.rows.append(dict(name=name, abc=sha(data), status=observed, events=events,
                              seconds=perf_counter() - start))
        return steps, events


def branched_task(abc, layout, *, complete):
    """Same task, with a nonzero entry and an asymmetric diamond around the sleep delay.

    One path reaches the sleep before the longer path merges. Even though
    the sample takes the true branch, *both* arms must define the delay.
    """
    task = layout["task"]
    end = task["term_pos"] + 5
    head, sleep, get, constant, _ = [op[1] for op in task["ops"]]
    cond = len(task["slots"])
    slot_count = task["slots"][0][0] - 5
    prefix = bytearray(abc[:task["entry_pos"]])
    struct.pack_into("<I", prefix, slot_count, cond + 1)
    prefix += struct.pack("<BI", 2, 1)  # new bool temp
    prefix += struct.pack("<II", 3, 5)  # entry, block count

    def jump(target):
        return struct.pack("<BI", 16, target)

    def block(count, body):
        return struct.pack("<I", count) + body

    delay = struct.pack("<BII", 2, 1, 0)
    compare = struct.pack("<BBIII", 3, 11, cond, 2, 0)
    branch = struct.pack("<BIII", 17, cond, 1, 2)
    blocks = [
        block(3, struct.pack("<BI", 70, 1) + abc[constant:end]),
        block(1, delay + jump(0)),
        block(0, jump(4)),
        block(3, abc[head:sleep] + abc[get:constant] + compare + branch),
        block(1, delay + jump(0)) if complete else block(0, jump(0)),
    ]
    return seal(prefix + b"".join(blocks) + abc[end:-8])


def invalid_cases(r, abc, layout):
    f, w, s = [layout[k] for k in ("future", "wait", "sleep")]
    c = layout["create"]
    err = "abc.verify.scheduler-operand"
    cap = "abc.verify.scheduler-capture"
    slot = "abc.verify.slot-bounds"
    init = "abc.verify.scheduler-uninitialized"
    sig = "abc.verify.scheduler-signature"
    main, task, helper = (layout[k] for k in ("main", "task", "helper"))
    n_copy = main["ops"][-5][1]
    size_call = main["ops"][-7][1]
    require(abc[n_copy] == 2 and abc[size_call] == 5, "expected copy from size call")
    unreachable = change(abc, w, "B", 2)  # replace await with COPY: task is never started
    for name, offset, fmt, value, expected in [
        ("unknown", f, "B", 0xff, "abc.decode.opcode"),
        ("future.src", f + 1, "I", 65536, slot),
        ("future.dst", f + 5, "I", 65536, slot),
        ("wait.src", w + 1, "I", 65536, slot),
        ("wait.dst", w + 5, "I", 65536, slot),
        ("sleep.src", s + 1, "I", 65536, slot),
        ("future.not-closure", f + 1, "I", 0, err),
        ("future.not-int", f + 5, "I", layout["dst"], err),
        ("wait.not-int", w + 1, "I", layout["dst"], err),
        ("wait.not-port", w + 1, "I", 1, err),
        ("wait.dst-not-int", w + 5, "I", layout["dst"], err),
        ("sleep.type", layout["task"]["slots"][0][0], "I", 1, err),
        ("closure.borrow", c + 11, "B", 2, cap),
        ("closure.capture-type", c + 12, "I", 0, cap),
        ("closure.field", layout["field"] + 5, "H", 1, cap),
        ("closure.callee", c + 6, "I", 65536, "abc.verify.func-bounds"),
        ("sleep.uninitialized", s + 1, "I", 1, init),
        ("capture.uninitialized", c + 12, "I", 2, init),
        ("wait.unwritten-return", w + 5, "I", 1, init),
        ("task.uninitialized-return", task["term_pos"] + 1, "I", 1, init),
        ("sleep.const-type", task["ops"][0][1] + 5, "I", 2, err),
        ("capture.copy-type", n_copy + 5, "I", 0, err),
        ("task.bin-type", task["slots"][-1][0], "I", 1, err),
        ("task.extra-param", task["slots"][0][0] - 1, "B", 0, sig),
        ("task.bin-uninitialized", task["ops"][-1][1] + 10, "I", 1, init),
        ("main.return-type", main["term_pos"] + 1, "I", 0, err),
        ("size.missing-param", helper["slots"][0][0] - 1, "B", 2, sig),
        ("size.return-type", helper["term_pos"] + 1, "I", 0, err),
        ("size.argument-type", size_call + 11, "I", 0, err),
        ("size.argument-uninitialized", main["ops"][3][1] + 1, "I", 3, init),
        ("capture.copy-uninitialized", n_copy + 5, "I", 2, init),
        ("wait.copy-uninitialized", w - 4, "I", 9, init),
    ]:
        r.check(name, change(abc, offset, fmt, value), verdict="REJECT", code=expected, edges=[])
    for name, routine in [("task.entry-missing-env", task), ("size.entry-missing-param", helper)]:
        r.check(name, abc, entry=routine["name"], verdict="REJECT", code=sig, edges=[])
    r.check("entry.unknown", abc, entry="absent", verdict="REJECT", code="abc.verify.entry-missing")
    # The previous copy retains the same runtime handle, but taking a
    # result consumes the right to wait through either alias.
    alias = main["ops"][-2][2][1]
    take = struct.pack("<BII", 71, alias, main["term"][1])
    body = bytearray(abc[:w + 9] + take + abc[w + 9:-8])
    struct.pack_into("<I", body, main["entry_pos"] + 8, len(main["ops"]) + 1)
    r.check("wait.repeated-alias", seal(body), verdict="REJECT", code=err, edges=[])
    r.check("task.partial-join", branched_task(abc, layout, complete=False),
            verdict="REJECT", code=init, edges=[])
    r.check("dead.sleep", change(unreachable, s + 1, "I", 65536), verdict="REJECT", code=slot, edges=[])
    for op, pos, length in [("future", f, 9), ("wait", w, 9), ("sleep", s, 5)]:
        r.check(op + ".short", seal(abc[:pos + length - 1]), verdict="REJECT",
                code="abc.decode.truncated", edges=[])
    r.check("data.valid", data_family(struct.pack("<BII", 2, 0, 0)), value="i32:27")
    for op, fmt in [(84, "BII"), (71, "BII"), (70, "BI")]:
        instr = struct.pack("<" + fmt, op, *([0] * (len(fmt) - 1)))
        r.check(f"data.{op}", data_family(instr), verdict="REJECT", code="abc.decode.opcode", edges=[])


def ownership_cases(r, abc, layout):
    """Mutate the two lowerings of the synchronous read before the scalar task."""
    main, helper = layout["main"], layout["helper"]
    ops = main["ops"]
    require([op[0] for op in ops[:7]] == [1, 24, 11, 12, 5, 14, 2], "expected View/Call/BorrowEnd")
    offsets = [op[1] for op in ops] + [main["term_pos"]]
    code = [abc[left:right] for left, right in zip(offsets, offsets[1:])]
    ret = abc[main["term_pos"]:main["term_pos"] + 5]
    conflict = "abc.verify.scheduler-borrow"
    escape = "abc.verify.scheduler-capture"
    unbound = "abc.verify.scheduler-uninitialized"

    def instr(op, *args):
        return struct.pack("<B" + "I" * len(args), op, *args)

    def block(lines, term=ret):
        return struct.pack("<I", len(lines)) + b"".join(lines) + term

    def replace_main(lines, module=abc):
        return seal(module[:offsets[0] - 4] + block(lines) + module[main["term_pos"] + 5:-8])

    def trial(name, module, reject=None):
        if reject:
            r.check(name, module, verdict="REJECT", code=reject, edges=[])
        else:
            r.check(name, module, value="i32:42")

    drop, move = instr(15, 0), instr(11, 4, 0)
    for name, at, action, error in [
        ("drop-before-call", 4, drop, conflict),
        ("drop-after-call", 5, drop, conflict),
        ("drop-after-end", 6, drop, None),
        ("move-before-call", 4, move, conflict),
        ("move-after-end", 6, move, None),
        ("const-overwrite", 4, instr(1, 0, 2), conflict),
        ("materialize-overwrite", 4, instr(24, 0, 6), conflict),
        ("clone-during-view", 4, instr(10, 4, 0), None),
        ("self-move", 6, instr(11, 0, 0), conflict),
        ("ended-read", 6, instr(19, 5, 6), unbound),
    ]:
        trial("view." + name, replace_main(code[:at] + [action] + code[at:]), error)

    # Slot 3 initially contains a static view. Copying the local view to
    # it must keep the root pinned independently of BorrowEnd on slot 6.
    alias = code[:5] + [instr(2, 3, 6), code[5]]
    for name, extra, error in [
        ("copy-live", [drop], conflict),
        ("copy-static-without-end", [code[0], drop], conflict),
        ("copy-static-after-end", [instr(14, 3), code[0], drop], None),
        ("copy-ended", [instr(14, 3), drop], None),
        ("copy-rebound", [instr(10, 4, 0), instr(12, 3, 4), drop], None),
        ("second-live", [instr(12, 6, 0), instr(14, 3), move], conflict),
        ("move-overwrite", [instr(10, 4, 0), instr(11, 0, 4)], conflict),
        ("clone-overwrite", [instr(10, 4, 0), instr(10, 0, 4)], conflict),
    ]:
        trial("view." + name, replace_main(alias + extra + code[6:]), error)

    # Only the long, untaken branch may carry a live alias. The join has
    # already been visited when that edge arrives. Both releases are legal.
    cond = len(main["slots"])
    prefix = bytearray(abc[:main["entry_pos"]])
    struct.pack_into("<I", prefix, main["slots"][0][0] - 5, cond + 1)
    prefix += struct.pack("<BIII", 2, 1, 0, 5)
    compare = struct.pack("<BBIII", 3, 10, cond, 5, 5)
    for complete in (False, True):
        blocks = [
            block(alias + [compare], instr(17, cond, 1, 2)),
            block([instr(14, 3)], instr(16, 3)),
            block([], instr(16, 4)),
            block([drop] + code[6:]),
            block([instr(14, 3)] if complete else [], instr(16, 3)),
        ]
        module = seal(prefix + b"".join(blocks) + abc[main["term_pos"] + 5:-8])
        trial("view.both-ended" if complete else "view.partial-end", module, None if complete else conflict)

    # A borrow created on a loop backedge must also protect the owner
    # when a previously checked block is revisited.
    for complete in (False, True):
        blocks = [
            block(code[:6] + [compare], instr(16, 1)),
            block([instr(1, 0, 2)], instr(17, cond, 2, 3)),
            block(code[6:]),
            block([code[3], code[5]] if complete else [code[3]], instr(16, 1)),
        ]
        module = seal(prefix[:-4] + struct.pack("<I", 4) + b"".join(blocks) + abc[main["term_pos"] + 5:-8])
        trial("view.loop-ended" if complete else "view.loop-live", module, None if complete else conflict)

    # An owned argument consumes the root. A helper returning a view
    # passes on the provenance of its input, never a local owner's view.
    view_ty, owner_ty = main["slots"][6][1], main["slots"][0][1]
    helper_id = ops[4][2][1]

    def helper_module(arg_ty, result_ty, extra_ty, lines, result):
        buf = bytearray(abc[:helper["entry_pos"]])
        struct.pack_into("<II", buf, layout["helper_sig_pos"] + 5, arg_ty, result_ty)
        struct.pack_into("<I", buf, helper["slots"][0][0], arg_ty)
        if extra_ty is not None:
            struct.pack_into("<I", buf, helper["slots"][0][0] - 5, 3)
            buf += struct.pack("<BI", 2, extra_ty)
        return seal(buf + struct.pack("<II", 0, 1) + block(lines, instr(18, result)) + b"\0"
                    + abc[helper["end_pos"]:-8])

    consume = struct.pack("<BBIIBI", 5, 0, helper_id, 5, 1, 0)
    owned_arg = helper_module(owner_ty, main["slots"][5][1], view_ty,
                              [instr(12, 2, 0), instr(19, 1, 2), instr(14, 2)], 1)
    trial("view.move-in-live", replace_main(code[:4] + [consume] + code[5:], owned_arg), conflict)
    trial("view.move-in-ended", replace_main(code[:4] + [code[5], consume] + code[6:], owned_arg))

    identity = helper_module(view_ty, view_ty, None, [instr(2, 0, 0)], 0)
    other = helper_module(view_ty, view_ty, owner_ty, [instr(24, 2, 0), instr(12, 0, 2)], 0)
    pass_view = struct.pack("<BBIIBI", 5, 0, helper_id, 3, 1, 6)
    returned = code[:4] + [pass_view, instr(19, 5, 3), code[5]]
    clean = returned + [instr(14, 3), drop] + code[6:]
    trial("view.return-live", replace_main(returned + [drop] + code[6:], identity), conflict)
    trial("view.return-ended", replace_main(clean, identity))
    trial("view.return-local", replace_main(clean, other), conflict)

    # Rebind the same length helper as a zero-argument closure with a
    # borrowed StrView environment, as emitted by source lowering.
    body = bytearray(abc[:-8])
    struct.pack_into("<I", body, helper["sig_pos"], layout["task"]["sig"])
    body[helper["slots"][0][0] - 1] = 1  # local, populated by EnvGet
    first = helper["ops"][0][1]
    env = struct.pack("<BBI", 1, 1, helper["slots"][0][1])
    size = block([struct.pack("<BIH", 52, 0, 0), abc[first:helper["term_pos"]]],
                 abc[helper["term_pos"]:helper["term_pos"] + 5])
    body[first - 4:helper["end_pos"]] = size + env
    borrowed = seal(body)
    # Keep the synchronous temporary separate from the task producer.
    # Rust's conservative closure pin applies to a slot for the whole frame.
    tmp = len(main["slots"])

    def with_temp(module):
        pos = main["entry_pos"]
        buf = bytearray(module[:pos])
        struct.pack_into("<I", buf, main["slots"][0][0] - 5, tmp + 1)
        return seal(buf + struct.pack("<BI", 2, main["slots"][7][1]) + module[pos:-8])

    create = struct.pack("<BIBIBBI", 50, tmp, 0, ops[4][2][1], 1, 2, 0)
    bind = instr(11, 7, tmp)
    call = struct.pack("<BIIB", 51, 5, 7, 0)
    start = code[:3] + [create]
    for name, action, error in [
        ("sync", [bind, call], None),
        ("copy", [instr(2, 7, tmp), call], escape),
        ("clone", [instr(10, 7, tmp), call], escape),
        ("drop-owner", [bind, drop, call], conflict),
        ("move-owner", [bind, move, call], conflict),
        ("clone-owner", [bind, instr(10, 4, 0), call], conflict),
        ("rebind-owner", [bind, instr(1, 0, 2), call], conflict),
        ("view-owner", [bind, code[3], code[5], call], None),
        ("uncalled", [bind, instr(1, 5, 0)], escape),
        ("drop-uncalled", [bind, instr(15, 7), instr(1, 5, 0)], escape),
        ("called-drop", [bind, call, instr(15, 7)], None),
        ("called-move", [bind, call, instr(11, tmp, 7)], None),
        ("called-copy", [bind, call, instr(2, tmp, 7)], escape),
        ("called-clone", [bind, call, instr(10, tmp, 7)], escape),
        ("called-drop-owner", [bind, call, instr(15, 7), drop], conflict),
    ]:
        trial("borrow." + name, with_temp(replace_main(start + action + code[6:], borrowed)), error)
    trial("borrow.clone-after-wait", with_temp(replace_main(start + [bind, call] + code[6:] + [instr(10, tmp, 7)],
                                                           borrowed)), escape)
    for op, name in [(2, "copy"), (10, "clone"), (11, "move")]:
        # Ordinary owned scalar closures still support all three transfers.
        task = code[:8] + [instr(op, 7, 8), instr(84, 7, ops[8][2][1])] + code[9:]
        trial("owned." + name, replace_main(task))
        # Only Move can take the synchronous closure across a block edge.
        blocks = [block(start, instr(16, 1)), block([instr(op, 7, tmp), call] + code[6:])]
        module = seal(borrowed[:main["entry_pos"]] + struct.pack("<II", 0, 2) + b"".join(blocks)
                      + borrowed[main["term_pos"] + 5:-8])
        trial("borrow.cross-block-" + name, with_temp(module), None if op == 11 else escape)


def product(r, src, abc, layout):
    start = perf_counter()
    first, receipt = r.cli("original", src, "i32:42")
    require(first == abc, "explicitly prepared ABC != CLI original")
    timed = [("sleep", 1, 25), ("fire", 1, 25), ("resume", 1, 2)]
    hold = [("retain", 1, 0)]
    launch = hold + [("park", 1, 0), ("start", 1, layout["callee"])]
    release = [("release", 1, 0)]
    cancel = [("cancel-wait", 1, 0)]
    closed = [("close", 1, 4)]

    def finish(val):
        return [("publish", 1, val)] + release + [("wake", 1, 0), ("take", 1, val)] + closed

    full = launch + timed + finish(42)
    steps, events = r.check("complete", abc, value="i32:42", edges=full)
    require(receipt["aav_steps"] == steps, "direct execution differs from CLI")
    r.check("entry.named", abc, entry=layout["main"]["name"], value="i32:42", edges=full)
    # A scheduled Move leaves a typed zero and taking a result leaves
    # initialized i32 values in the port slots (without the right to await).
    for slot, value in [(1, 0), (2, 1), (5, 1)]:
        r.check(f"main.initialized-{slot}", change(abc, layout["main"]["term_pos"] + 1, "I", slot),
                value=f"i32:{value}", edges=full)
    r.check("capture.clone", change(abc, layout["create"] + 11, "B", 1), value="i32:42", edges=full)
    relocated = change(abc, layout["wait"] + 5, "I", 1)
    relocated = change(relocated, layout["main"]["term_pos"] + 1, "I", 1)
    r.check("wait.relocated", relocated, value="i32:42", edges=full)
    r.check("task.complete-join", branched_task(abc, layout, complete=True), value="i32:42",
            edges=launch + timed[:2] + [("resume", 1, 1)] + finish(42))
    costs = {event: step for event, _, _, step in events}
    for tag, wrong in (("missing-wake", [e for e in events if e[0] != "wake"]),
                       ("duplicate-release", events + [next(e for e in events if e[0] == "release")])):
        before = perf_counter()
        try:
            observe(wrong, full)
        except ValueError:
            r.rows.append(dict(name=tag, seconds=perf_counter() - before))
        else:
            raise ValueError(f"observer accepted {tag}")
    second, _ = r.cli("edited", src.replace(b"n + 36", b"n + 37"), "i32:43")
    r.check("edit", second, value="i32:43", edges=launch + timed + finish(43))
    instant, _ = r.cli("without-timer", src.replace(b"sleep(25); ", b""), "i32:42")
    r.check("immediate-return", instant, value="i32:42", edges=launch + finish(42))
    deferred, _ = r.cli("unstarted", src.replace(b"return f.wait", b"return 11"), "i32:11")
    r.check("never-polled", deferred, value="i32:11", edges=hold + release + [("close", 1, 0)])
    sleep = wire_layout(deferred, unstarted=True)["sleep"]
    r.check("never-polled.uninitialized", change(deferred, sleep + 1, "I", 1),
            verdict="REJECT", code="abc.verify.scheduler-uninitialized", edges=[])
    # A second deferred task finishes first. The other capture remains live,
    # and the first timer is relative to the advanced clock (3 + 25).
    pair_src = src.replace(b"return f.wait",
                           b"let g = ~{ sleep(3); 1 }\n    let y = g.wait\n    return y + f.wait")
    pair, _ = r.cli("reverse-waits", pair_src, "i32:43")
    other = [("retain", 2, 1), ("park", 2, 0), ("start", 2, 2), ("sleep", 2, 3),
             ("fire", 2, 3), ("resume", 2, 2), ("publish", 2, 1), ("release", 2, 1),
             ("wake", 2, 0), ("take", 2, 1)]
    r.check("reverse-timers", pair, value="i32:43",
            edges=hold + other + launch[1:] + [timed[0], ("fire", 1, 28), timed[2]]
            + finish(42) + [("close", 2, 4)])
    r.check("negative-delay", change(abc, layout["delay"], "i", -1), value="i32:42",
            edges=launch + [("sleep", 1, -1), ("fire", 1, 0), ("resume", 1, 2)] + finish(42))
    for phase, edges in [
        ("retain", hold + release + [("close", 1, 0)]),
        ("park", launch[:2] + cancel + release + [("close", 1, 1)]),
        ("sleep", launch + timed[:1] + [("cancel-timer", 1, 2)] + cancel + release + [("close", 1, 2)]),
        ("publish", launch + timed + finish(42)[:2] + cancel + [("discard", 1, 42), ("close", 1, 3)]),
    ]:
        limit = costs[phase]
        got, _ = r.check("exhaust-" + phase, abc, verdict="TRAP", code="av.resource.instr-steps",
                         fuel=limit, edges=edges)
        require(got == limit + 1, "incorrect fuel boundary")
    r.check("task-error", change(abc, layout["add"], "i", 2**31 - 1), verdict="TRAP",
            code="av.trap.int-overflow", edges=launch + timed + cancel + release + [("close", 1, 2)])
    r.check("cte", abc, ct=True, verdict="REJECT", code="abc.decode.opcode")
    r.check("recover", abc, value="i32:42", edges=full)
    r.cli("race", b"fn main() int { return 7 }\n", None, default=True)
    return perf_counter() - start


def main():
    import os
    start = perf_counter()
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("cli", "sdk", "abc", "out"):
        parser.add_argument("--" + flag, required=True, type=Path)
    parser.add_argument("--aav", type=Path, default=os.environ.get("M7_AAV_BIN"))
    args = parser.parse_args()
    for path in [args.sdk, args.cli, args.abc, args.aav]:
        require(path and path.is_absolute() and path.exists() and not path.is_symlink(),
                f"PREPARATION_REQUIRED: specify prepared CLI, SDK, ABC and M7_AAV_BIN ({path})")
    require(args.out.is_absolute() and not args.out.exists(), "use a fresh absolute output scope")
    args.out.mkdir(parents=True)
    original = CORPUS.read_bytes().split(b'id: "av.parity.1370.async-borrow-consumed-before-wait"\n')[1]
    source = original.split(b'path: "main.at"\n\n' + b'\x60' * 3 + b'auto\n')[1].split(b'\x60' * 3)[0]
    abc = args.abc.read_bytes()
    layout = wire_layout(abc)
    r = Replay(args)
    discovery = perf_counter() - start
    invalid_cases(r, abc, layout)
    ownership_cases(r, abc, layout)
    positive_s = product(r, source, abc, layout)
    elapsed = perf_counter() - start
    summary = dict(abc=sha(abc), cli=sha(args.cli.read_bytes()), aav=r.hashes["aav"],
                   sdk=r.tools["sdk_digest"], layout=layout, seconds=elapsed, discovery=discovery,
                   product_seconds=positive_s, cases=r.rows)
    (args.out / "receipt.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"{len(r.rows)} cases, {elapsed:.6f}s, slowest {max(x['seconds'] for x in r.rows):.6f}s")
    require(perf_counter() - start <= 10.0, "replay above 10s")


if __name__ == "__main__":
    main()
