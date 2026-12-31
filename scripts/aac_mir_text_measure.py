#!/usr/bin/env python3
"""PLAN-1540 T-04 Spark paired measurement driver (M_AA, M_AB, D_AA, D_AB, Boot_AB, B_AB)."""
import argparse
from collections import defaultdict
from contextlib import chdir
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import threading
import time

REPO = Path(__file__).resolve().parents[1]
SCRIPTS = REPO / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))
sys.path.insert(0, str(REPO / "tests/aac-gen1/examples/gen1-cycle"))

import aace_aa_stats as stats
import aace_aa_window as occupancy
import aace_native_cycle as cycle
import m7_bootstrap_verify as boot_verify
import m8_c1_three_path_recovery as rec
import m8_sdk_package as sdk_pkg
import meter

SCHEMA = "aac-mir-text-measure/1"
CPU = [15, 16, 17, 18]
CONTROLS_SHA = "32bf1c7a7b096372deb9afb5d12bff7b8a15f6e7a81168196cfe4a052333212e"
SEED_SHA = "d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124"
OLD_BASE_SHA = "70500bb85ed70acd8197182104f78ef597668428e059ace56886939c280bf8d1"
GEN_ABC_SHA = "7cccd57208567b198c47c04c9195c150eba4e04d5f93140b30b968dbe64f67c3"
GEN_ELF_SHA = "0bd3829079036c2e12fdc97c0609279c2d5f19ddae3da8febca703d6eac61c0c"
GEN_FRONTEND_SHA = "397afd77723f3188d9efebf2d65ce95989801dd9968d6d710d1cf07a0997aea1"
BOOT_NONCE = 0xEEAF5C761B0E0761
BOOT_EXIT_VAL = boot_verify.expected_boot_exit(REPO)
BOOT_EXIT_LOW8 = BOOT_EXIT_VAL & 0xFF
BOOT_EXIT_WIDE = f"MN-LANG-EXIT {BOOT_NONCE:016x} {BOOT_EXIT_VAL:08x}"

CASES = [c for c in cycle.CASES[:-1]]
CASE_NAMES = [c[0] for c in CASES]
COUNTS = {"M_AA": 10, "M_AB": 10, "D_AA": 10, "D_AB": 10, "Boot_AB": 1, "B_AB": 6}


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sha(path):
    return digest(Path(path).read_bytes())


def read_json(path):
    return json.loads(Path(path).read_bytes())


def write_json(path, obj):
    raw = (json.dumps(obj, indent=2, sort_keys=False) + "\n").encode()
    Path(path).write_bytes(raw)
    return digest(raw)


def plan_root():
    root = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    expected = REPO.parents[2] / "plan-artifacts/plan-1540"
    require(root == expected and root.resolve(strict=True) == root, "wrong PLAN-1540 root")
    return root


def local(path, base):
    require(path.is_absolute() and not path.is_symlink(), f"bad path {path}")
    resolved = path.resolve()
    require(resolved == path and base in resolved.parents, f"path outside scope: {path}")
    return resolved


def git(*args, repo=REPO):
    return subprocess.check_output(["git", "-C", str(repo), *args], text=True).strip()


def tree_digest(directory):
    rows = []
    for p in sorted(directory.rglob("*.at")):
        require(not p.is_symlink(), f"symlink in tree {p}")
        rows.append(f"{p.relative_to(directory).as_posix()} {sha(p)}\n")
    return digest("".join(rows).encode())


def order(pair):
    return "AB" if pair % 2 else "BA"


def schedule(groups=None):
    selected = list(COUNTS) if groups is None else list(groups)
    require(bool(selected) and all(g in COUNTS for g in selected)
            and len(selected) == len(set(selected)), "invalid group list")
    return [(g, i) for g in selected for i in range(1, COUNTS[g] + 1)]


def label(group, pair, attempt):
    return f"{group}-{pair:02d}-{attempt:03d}"


def note(*parts):
    print(time.strftime("%Y-%m-%dT%H:%M:%S%z"), *parts, flush=True)


class PlanWindow:
    """Single-instance lease and 500ms observer for PLAN-1540, reusing 1520 Observer."""
    def __init__(self, root, mode="strict"):
        require(mode in occupancy.MODES, f"unknown occupancy mode: {mode!r}")
        self.root = Path(root)
        self.mode = mode
        self.lock = self.worker = None
        self.ready = False

    def __enter__(self):
        p = plan_root()
        require(self.root.is_relative_to(p / "t04") and self.root.resolve() == self.root
                and "DGX_Spark" in Path("/sys/class/dmi/id/product_name").read_text(),
                "wrong Spark campaign root")
        self.root.mkdir(parents=True, exist_ok=True)
        self.lock = (p / "cycle.lock").open("a")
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
        require(self.lock and not self.lock.closed and self.worker is None, "window state")
        start = time.monotonic_ns()
        check = occupancy.Observer(self.mode)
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
                    check = occupancy.Observer(self.mode)
                time.sleep(min(occupancy.INTERVAL, max(0.0, 60.0 - self.wait_ns / 1e9)))

    def start_pair(self):
        require(self.ready and not self.lock.closed, "wait_idle first")
        self.ready = False
        self.stop = threading.Event()
        self.check = occupancy.Observer(self.mode)
        self.check.sample()

        def observe():
            try:
                while not self.stop.wait(occupancy.INTERVAL):
                    self.check.sample()
            except Exception as exc:
                self.check.conflicts["observer"] = dict(reason="observer", error=repr(exc))

        self.worker = threading.Thread(target=observe, name="spark-1540")
        self.worker.start()

    def end_pair(self):
        require(self.worker is not None, "no active pair")
        self.stop.set()
        self.worker.join()
        self.worker = None
        self.check.sample()
        return dict(self.check.result(), wait_ns=self.wait_ns)


def paths():
    p = plan_root()
    lld = Path(os.environ["ACE_LINUX_ELF_LINKER"])
    return dict(
        plan=p,
        seed=p / "t01/seed.elf",
        bridge=p / "tools/ace-aac-bridge",
        lld=lld,
        rust_lld=lld.parents[1] / "rust-lld",
        cli=REPO / "target/debug/examples/m8-aace-cli",
        av=REPO / "target/debug/abc-av-run",
        m35_runtime_dir=REPO / "target/aarch64-unknown-linux-gnu/runtime-dev",
        index_runtime=REPO / "target/index-runtime/runtime-dev/libace_collections_runtime.a",
        aav=p / "t03/aav/aav",
        aa2r=p / "t03/aa2r/aa2r",
        apa=p / "t01/origgen-link/image.elf",
        old_elf=p / "t01/old-link/image.elf",
        eoff_elf=p / "t01/eoff-link/image.elf",
        eon_elf=p / "t01/eon-link/image.elf",
        sdk_old=p / "t03/sdk-old",
        sdk_eon=p / "t03/sdk-eon",
        gen_src=p / "t01/generator",
        comp_old_src=p / "t01/compiler",
        comp_on_src=p / "t01/on",
        boot_old_src=p / "t01/boot",
        old_abc=p / "t01/old/out.abc",
        eon_abc=p / "t01/eon/out.abc",
    )


def identity(occupancy_mode="strict", groups=None):
    require(occupancy_mode in occupancy.MODES, "unknown occupancy mode")
    selected = list(COUNTS) if groups is None else list(groups)
    require(bool(selected) and all(g in COUNTS for g in selected)
            and len(selected) == len(set(selected)), "invalid group list")
    pt = paths()
    p = pt["plan"]
    require(sha(p / "controls.json") == CONTROLS_SHA, "controls.json changed")
    require(sha(pt["seed"]) == SEED_SHA, "seed changed")
    require(sha(pt["comp_old_src"] / "base_abc.at") == OLD_BASE_SHA, "original base_abc changed")
    require(sha(pt["comp_on_src"] / "base_abc.at") == sha(REPO / "aac/mir/base_abc.at"),
            "candidate base_abc drift vs repo")
    sdk_old_v = sdk_pkg.validate_sdk_dir(pt["sdk_old"])
    sdk_eon_v = sdk_pkg.validate_sdk_dir(pt["sdk_eon"])
    require(sdk_old_v["valid"] and sdk_eon_v["valid"], "invalid SDK")
    cpu = Path("/sys/devices/system/cpu")
    require(sorted(os.sched_getaffinity(0)) == CPU and os.uname().machine == "aarch64",
            "run on Spark with taskset -c 15-18")
    require(Path.cwd() == REPO and git("branch", "--show-current") == "plan-1540-dev"
            and not git("status", "--porcelain"), "freeze a clean PLAN-1540 branch")
    deps = {}
    for name in ("auto-parser", "auto-down"):
        repo = REPO.parent / name
        require(not git("status", "--porcelain", repo=repo), "dirty sibling")
        deps[name] = git("rev-parse", "HEAD", repo=repo)
    return dict(
        schema=SCHEMA,
        commit=git("rev-parse", "HEAD"),
        deps=deps,
        host=list(os.uname()),
        boot_id=Path("/proc/sys/kernel/random/boot_id").read_text().strip(),
        cpu=CPU,
        governors=[(cpu / f"cpu{i}/cpufreq/scaling_governor").read_text().strip() for i in CPU],
        priority=os.getpriority(os.PRIO_PROCESS, 0),
        occupancy_mode=occupancy_mode,
        python=sys.version,
        controls_sha256=CONTROLS_SHA,
        tools=dict(
            seed=SEED_SHA,
            bridge=sha(pt["bridge"]),
            lld=sha(pt["lld"]),
            rust_lld=sha(pt["rust_lld"]),
            cli=sha(pt["cli"]),
            av=sha(pt["av"]),
            index_runtime=sha(pt["index_runtime"]),
            m35_collections=sha(pt["m35_runtime_dir"] / "libace_collections_runtime.a"),
            aav=sha(pt["aav"]),
            aa2r=sha(pt["aa2r"]),
            apa=sha(pt["apa"]),
            old_elf=sha(pt["old_elf"]),
            eoff_elf=sha(pt["eoff_elf"]),
            eon_elf=sha(pt["eon_elf"]),
            old_abc=sha(pt["old_abc"]),
            eon_abc=sha(pt["eon_abc"]),
            sdk_old=sdk_old_v["sdk_digest"],
            sdk_eon=sdk_eon_v["sdk_digest"],
            lock=sha(REPO / "Cargo.lock"),
        ),
        closures=dict(
            generator=tree_digest(pt["gen_src"]),
            compiler_old=tree_digest(pt["comp_old_src"]),
            compiler_on=tree_digest(pt["comp_on_src"]),
            boot_old=tree_digest(pt["boot_old_src"]),
            base_abc_old=OLD_BASE_SHA,
            base_abc_on=sha(REPO / "aac/mir/base_abc.at"),
        ),
        counts={g: COUNTS[g] for g in selected},
        cases=CASE_NAMES,
        thresholds_pct=dict(m_aac_gain=10.0, regression_max=5.0),
    )


def run_aac_metered(aac_exe, project_dir, out_dir, steps=2000000000, timeout_s=900):
    out_dir.mkdir(parents=True, exist_ok=True)
    out_abc = out_dir / "out.abc"
    out_report = out_dir / "report.txt"
    inventory = rec._build_inventory(project_dir)
    env = {
        "A2X_RT_BUDGET": "2199023255552",
        "AAC1047_STEPS": str(steps),
        "AAC1047_PROJECT": str(project_dir),
        "AAC1047_PACKAGE": "app",
        "AAC1047_SYS_TARGET": "Linux",
        "AAC1047_INVENTORY": "\n".join(inventory),
        "AAC1047_OUTPUT": str(out_report),
        "AAC1047_TYPED": "1",
        "AAC1047_HIR": "mir",
        "AAC1055_ABC": str(out_abc),
    }
    with chdir(project_dir):
        m, _, err = meter.run([str(aac_exe)], env, out_dir / "aac", cancel_after=timeout_s)
    meter.validate(m)
    require(not m["cancelled"] and m["rc"] == 0, f"aac failed rc={m['rc']}: {err[-400:]!r}")
    rec.b4_verify.assert_zero_mn_coll_leaks(err.decode("utf-8", errors="replace"), aac_exe.name)
    require(out_abc.is_file() and out_report.is_file(), "missing aac outputs")
    return m, out_abc, out_report


def run_m_arm(directory, compiler_elf, pt):
    directory.mkdir()
    t0 = time.monotonic_ns()
    m_aac, out_abc, _ = run_aac_metered(compiler_elf, pt["gen_src"], directory / "compile")
    t1 = time.monotonic_ns()
    abc_bytes = out_abc.read_bytes()
    require(len(abc_bytes) == 776043 and digest(abc_bytes) == GEN_ABC_SHA, "generator ABC mismatch")
    obj_dir = directory / "objects"
    elf_path = directory / "gen.elf"
    link_rec = rec.bridge_and_link_static_elf64(
        abc_bytes, pt["bridge"], pt["lld"], pt["index_runtime"], obj_dir, elf_path,
        "aac1508.auto-parser-auto")
    require(link_rec["elf_bytes"] == 2458664 and link_rec["elf_sha256"] == GEN_ELF_SHA
            and link_rec["static_elf_aarch64"], "generator ELF mismatch")
    emit_rec = rec.run_auto_parser_auto_emit_aac(
        elf_path, REPO / "grammars/auto-source.at", directory / "emit",
        REPO / "tests/aac-syntax/fixtures/aace-frontend/aac")
    require(emit_rec["modules_count"] == 5 and emit_rec["byte_exact_vs_locked"]
            and emit_rec["aggregate_sha256"] == GEN_FRONTEND_SHA, "emitted frontend mismatch")
    t2 = time.monotonic_ns()
    # Keep disk usage bounded: remove linked generator ELF & emit dir after digest verification
    elf_path.unlink()
    shutil.rmtree(directory / "emit")
    out_abc.unlink()
    return dict(
        start=t0, after_aac=t1, end=t2,
        aac_ns=t1 - t0, e2e_ns=t2 - t0,
        aac_metrics=m_aac,
        abc_sha256=GEN_ABC_SHA, abc_bytes=776043,
        elf_sha256=GEN_ELF_SHA, elf_bytes=2458664,
        bridge_ms=link_rec["bridge_ms"], link_ms=link_rec["link_ms"],
        emit_ms=emit_rec["emit_ms"], frontend_sha256=GEN_FRONTEND_SHA,
    )


def expected_rejection_location(main_src, util_src, expected):
    exp_stage, exp_code, exp_mod, exp_tok = expected
    data = (main_src, util_src)[exp_mod].encode()
    start = data.index(exp_tok.encode())
    span = f"{start}..{start + len(exp_tok.encode())}"
    return exp_stage, exp_code, f"module={exp_mod} span={span}"


def run_d_batch(root, sdk_dir, pt):
    root.mkdir()
    for lane in ("edit", "solo"):
        (root / f"{lane}-project").mkdir()
    env = dict(ACE_LINUX_ELF_LINKER=str(pt["lld"]), TMPDIR=os.environ["TMPDIR"],
               PATH="/usr/bin:/bin", LC_ALL="C")
    val = sdk_pkg.validate_sdk_dir(sdk_dir)
    require(val["valid"], "invalid SDK in batch")
    sdk_digest = val["sdk_digest"]
    rows = []
    for i, case in enumerate(CASES):
        name, main_src, util_src, expected = case
        lane = "edit" if util_src is not None else "solo"
        project, cache = root / f"{lane}-project", root / f"{lane}-cache"
        out = root / f"case-{i:02d}"
        out.mkdir()
        elf = out / "app.elf"
        argv = [str(pt["cli"]), "--ace-impl=auto", "--sdk-root", str(sdk_dir),
                "--cache-dir", str(cache), "build", "--project", str(project),
                "--out", str(elf), "--verify-run"]
        t0 = time.monotonic_ns()
        files = {"main.at": main_src}
        if util_src is not None:
            files["util.at"] = util_src
        for fn, text in files.items():
            fp = project / fn
            if not fp.exists() or fp.read_bytes() != text.encode():
                require(name != "reopen", "reopen mutated project")
                fp.write_bytes(text.encode())
        with chdir(root):
            m, stdout_b, _ = meter.run(argv, env, out / "cli", cancel_after=8)
        meter.validate(m)
        rec_obj = json.loads(stdout_b)
        require(rec_obj["schema"] == "m8.aace-cli-receipt/1"
                and rec_obj["ace_impl"] == "auto" and rec_obj["sdk_digest"] == sdk_digest
                and rec_obj["race_invocations"] == rec_obj["project_rs_invocations"] == 0,
                f"CLI identity failed on {name}")
        if isinstance(expected, tuple):
            exp_stage, exp_code, exp_loc = expected_rejection_location(main_src, util_src, expected)
            diags = rec_obj.get("diagnostics") or []
            require(m["rc"] == 1 and rec_obj["ok"] is False and rec_obj["verdict"] == "diagnostics"
                    and rec_obj["aace_invocations"] == 1 and not elf.exists()
                    and bool(diags) and diags[0]["stage"] == exp_stage
                    and diags[0]["code"] == exp_code
                    and diags[0]["location"] == exp_loc,
                    f"rejection failed on {name}: rc={m['rc']} diags={diags!r}")
            row = dict(case=name, rc=m["rc"], ok=False, elf_sha256=None, elf_bytes=0,
                       abc_sha256=None, value=None, metrics=m)
        else:
            require(m["rc"] == 0 and rec_obj["ok"] is True and rec_obj["verdict"] == "built"
                    and rec_obj["aace_invocations"] == 2 and rec_obj["elf_static_aarch64"]
                    and rec_obj["verify_run_exit_code"] == expected,
                    f"build failed on {name}")
            run_p = subprocess.run([str(elf)], cwd=out, capture_output=True, env={}, timeout=1)
            require(run_p.returncode == expected, f"independent exec mismatch on {name}")
            row = dict(case=name, rc=m["rc"], ok=True, elf_sha256=rec_obj["elf_sha256"],
                       elf_bytes=rec_obj["elf_bytes"], abc_sha256=rec_obj["abc_sha256"],
                       value=expected, metrics=m)
            elf.unlink()
        t1 = time.monotonic_ns()
        row.update(start_ns=t0, end_ns=t1, ns=t1 - t0)
        rows.append(row)
    shutil.rmtree(root / "edit-cache", ignore_errors=True)
    shutil.rmtree(root / "solo-cache", ignore_errors=True)
    return rows


def run_boot_arm(directory, is_on, pt):
    directory.mkdir()
    src_dir = directory / "src"
    shutil.copytree(pt["boot_old_src"], src_dir, symlinks=False)
    if is_on:
        shutil.copyfile(pt["comp_on_src"] / "base_abc.at", src_dir / "base_abc.at")
    t0 = time.monotonic_ns()
    m_aac, out_abc, _ = run_aac_metered(pt["seed"], src_dir, directory / "compile")
    abc_bytes = out_abc.read_bytes()
    abc_sha = digest(abc_bytes)
    elf_path = directory / "boot.elf"
    link_rec = rec.bridge_and_link_static_elf64(
        abc_bytes, pt["bridge"], pt["lld"], pt["index_runtime"], directory / "objects",
        elf_path, "aac1054.gen-next", lang_nonce=BOOT_NONCE)
    require(link_rec["static_elf_aarch64"], "boot not static aarch64")
    p = subprocess.run([str(elf_path)], cwd=directory, capture_output=True, text=True, env={}, timeout=5)
    require(p.returncode == BOOT_EXIT_LOW8 and BOOT_EXIT_WIDE in p.stderr,
            f"boot wide exit failed rc={p.returncode} expected_rc={BOOT_EXIT_LOW8} "
            f"expected_wide={BOOT_EXIT_WIDE!r} stderr={p.stderr!r}")
    rec.b4_verify.assert_zero_mn_coll_leaks(p.stderr, "boot")
    t1 = time.monotonic_ns()
    elf_path.unlink()
    out_abc.unlink()
    shutil.rmtree(src_dir)
    return dict(
        start=t0, end=t1, cold_ns=t1 - t0, aac_metrics=m_aac,
        abc_sha256=abc_sha, abc_bytes=len(abc_bytes),
        elf_sha256=link_rec["elf_sha256"], elf_bytes=link_rec["elf_bytes"],
        bridge_ms=link_rec["bridge_ms"], link_ms=link_rec["link_ms"],
        boot_rc=p.returncode,
    )


def run_b_arm(directory, is_on, pt, frozen):
    directory.mkdir()
    src_dir = pt["comp_on_src"] if is_on else pt["comp_old_src"]
    expected_abc = frozen["tools"]["eon_abc"] if is_on else frozen["tools"]["old_abc"]
    expected_elf = frozen["tools"]["eon_elf"] if is_on else frozen["tools"]["old_elf"]
    t0 = time.monotonic_ns()
    m_aac, out_abc, _ = run_aac_metered(pt["seed"], src_dir, directory / "compile")
    abc_bytes = out_abc.read_bytes()
    require(digest(abc_bytes) == expected_abc, "compiler ABC mismatch")
    elf_path = directory / "compiler.elf"
    link_rec = rec.bridge_and_link_static_elf64(
        abc_bytes, pt["bridge"], pt["lld"], pt["index_runtime"], directory / "objects",
        elf_path, "aac1054.gen-next")
    require(link_rec["elf_sha256"] == expected_elf and link_rec["static_elf_aarch64"],
            "compiler ELF mismatch")
    # Independent 42 smoke probe on the freshly built compiler
    smoke = directory / "smoke"
    smoke.mkdir()
    (smoke / "main.at").write_text("fn main() int { return 42 }\n")
    rec.compile_auto_project(elf_path, smoke, ["main"], smoke / "s.abc", smoke / "rep.txt", 200000000)
    av_p = subprocess.run([str(pt["av"]), str(smoke / "s.abc"), "app.main"],
                          cwd=smoke, capture_output=True, text=True, check=True, timeout=2)
    require(json.loads(av_p.stdout)["value"] == "42", f"compiler smoke failed: {av_p.stdout!r}")
    t_sdk0 = time.monotonic_ns()
    sdk_dir = directory / "sdk"
    sdk_res = sdk_pkg.build_sdk(sdk_dir, elf_path, pt["bridge"], pt["aav"], pt["aa2r"],
                                pt["apa"], pt["m35_runtime_dir"])
    require(sdk_res["ok"] and sdk_pkg.validate_sdk_dir(sdk_dir)["valid"], "fresh SDK failed")
    t1 = time.monotonic_ns()
    batches = []
    for i in range(4):
        batches.append(run_d_batch(directory / f"batch{i}", sdk_dir, pt))
    t2 = time.monotonic_ns()
    shutil.rmtree(sdk_dir)
    shutil.rmtree(smoke)
    elf_path.unlink()
    out_abc.unlink()
    return dict(
        start=t0, after_build=t1, end=t2,
        cold_ns=t1 - t0, sdk_ns=t1 - t_sdk0,
        cold_plus_1_ns=batches[0][-1]["end_ns"] - t0,
        cold_plus_4_ns=batches[3][-1]["end_ns"] - t0,
        warm_ns=[b[-1]["end_ns"] - b[0]["start_ns"] for b in batches],
        aac_metrics=m_aac,
        abc_sha256=expected_abc, abc_bytes=len(abc_bytes),
        elf_sha256=expected_elf, elf_bytes=link_rec["elf_bytes"],
        bridge_ms=link_rec["bridge_ms"], link_ms=link_rec["link_ms"],
        batches=batches,
    )


def run_arm(directory, group, arm, pt, frozen):
    is_on = (arm == "B") and group.endswith("_AB")
    if group.startswith("M_"):
        elf = pt["eon_elf"] if is_on else pt["old_elf"]
        row = run_m_arm(directory, elf, pt)
    elif group.startswith("D_"):
        sdk_dir = pt["sdk_eon"] if is_on else pt["sdk_old"]
        directory.mkdir()
        t0 = time.monotonic_ns()
        batches = [run_d_batch(directory / "batch0", sdk_dir, pt)]
        t1 = time.monotonic_ns()
        row = dict(start=t0, end=t1, batches=batches)
    elif group == "Boot_AB":
        row = run_boot_arm(directory, is_on, pt)
    elif group == "B_AB":
        row = run_b_arm(directory, is_on, pt, frozen)
    else:
        raise ValueError(f"unknown group {group}")
    row.update(group=group, arm=arm)
    write_json(directory / "arm.json", row)
    return row


def validate_pair(event, group, pair, attempt, previous, occupancy_mode="strict"):
    require(event["previous"] == previous
            and (event["group"], event["pair"], event["attempt"]) == (group, pair, attempt),
            "broken trial history")
    clean = occupancy.validate(event["window"], expected_mode=occupancy_mode)
    require(list(event["arms"]) == list(order(pair)) and event["eligible"] is clean,
            "missing arm or wrong eligibility")
    return clean


def evaluate_decision(summary):
    """AC-03 mechanical retain/reject decision. Never changes pre-registered gates."""
    m_aa_aac = summary["M_AA/aac"]["wall"]
    m_ab_aac = summary["M_AB/aac"]["wall"]
    m_aa_e2e = summary["M_AA/e2e"]["wall"]
    m_ab_e2e = summary["M_AB/e2e"]["wall"]
    m_ab_rss = summary["M_AB/aac"]["tree_peak_kib"]
    b_ab_cold = summary["B_AB/cold"]["wall"]

    aac_gain_pct = -m_ab_aac["p50_delta_pct"]
    aac_noise_pct = max(m_aa_aac["p50_floor_pct"], m_ab_aac["A"]["mad_pct"], m_ab_aac["B"]["mad_pct"])
    e2e_gain_pct = -m_ab_e2e["p50_delta_pct"]
    e2e_noise_pct = max(m_aa_e2e["p50_floor_pct"], m_ab_e2e["A"]["mad_pct"], m_ab_e2e["B"]["mad_pct"])
    rss_reg_pct = m_ab_rss["p50_delta_pct"]
    b_cold_reg_pct = b_ab_cold["p50_delta_pct"]

    checks = dict(
        m_aac_ge_10pct=aac_gain_pct >= 10.0,
        m_aac_above_noise=aac_gain_pct > aac_noise_pct,
        m_e2e_above_noise=e2e_gain_pct > e2e_noise_pct,
        m_rss_le_5pct=rss_reg_pct <= 5.0,
        b_cold_le_5pct=b_cold_reg_pct <= 5.0,
    )
    return dict(
        retain=all(checks.values()),
        checks=checks,
        metrics=dict(
            m_aac_gain_pct=aac_gain_pct,
            m_aac_noise_pct=aac_noise_pct,
            m_e2e_gain_pct=e2e_gain_pct,
            m_e2e_noise_pct=e2e_noise_pct,
            m_rss_delta_pct=rss_reg_pct,
            b_cold_delta_pct=b_cold_reg_pct,
        ),
    )


def summarize_rows(rows):
    buckets = defaultdict(list)
    rss_buckets = defaultdict(lambda: {"A": [], "B": []})
    kmax_buckets = defaultdict(lambda: {"A": [], "B": []})

    def push(key, pair, arm, ns, tree_kib, kmax_kib):
        buckets[key].append(dict(pair=pair, arm=arm, ns=ns))
        rss_buckets[key][arm].append(tree_kib)
        kmax_buckets[key][arm].append(kmax_kib)

    for pair_num, row in rows:
        g, a = row["group"], row["arm"]
        if g.startswith("M_"):
            m = row["aac_metrics"]
            push(f"{g}/aac", pair_num, a, row["aac_ns"], m["tree_peak_kib"], m["kernel_maxrss_kib"])
            push(f"{g}/e2e", pair_num, a, row["e2e_ns"], m["tree_peak_kib"], m["kernel_maxrss_kib"])
        elif g.startswith("D_"):
            for item in row["batches"][0]:
                m = item["metrics"]
                push(f"{g}/{item['case']}", pair_num, a, item["ns"], m["tree_peak_kib"], m["kernel_maxrss_kib"])
        elif g == "Boot_AB":
            m = row["aac_metrics"]
            push("Boot_AB/cold", pair_num, a, row["cold_ns"], m["tree_peak_kib"], m["kernel_maxrss_kib"])
        elif g == "B_AB":
            m = row["aac_metrics"]
            all_m = [m] + [it["metrics"] for b in row["batches"] for it in b]
            b1_m = [m] + [it["metrics"] for it in row["batches"][0]]
            push("B_AB/cold", pair_num, a, row["cold_ns"], m["tree_peak_kib"], m["kernel_maxrss_kib"])
            push("B_AB/cold_plus_1", pair_num, a, row["cold_plus_1_ns"],
                 max(x["tree_peak_kib"] for x in b1_m), max(x["kernel_maxrss_kib"] for x in b1_m))
            push("B_AB/cold_plus_4", pair_num, a, row["cold_plus_4_ns"],
                 max(x["tree_peak_kib"] for x in all_m), max(x["kernel_maxrss_kib"] for x in all_m))
            for idx, b in enumerate(row["batches"], 1):
                bm = [it["metrics"] for it in b]
                push(f"B_AB/warm_{idx}", pair_num, a, row["warm_ns"][idx - 1],
                     max(x["tree_peak_kib"] for x in bm), max(x["kernel_maxrss_kib"] for x in bm))

    summary = {}
    for key, obs in sorted(buckets.items()):
        group = key.split("/", 1)[0]
        summary[key] = dict(
            wall=stats.paired(obs, COUNTS[group]),
            tree_peak_kib=stats.summarize(rss_buckets[key], unit="KiB"),
            kernel_maxrss_kib=stats.summarize(kmax_buckets[key], unit="KiB"),
        )
    return summary


def replay(root, pin, full, occupancy_mode="strict"):
    raw = (root / "freeze.json").read_bytes()
    require(digest(raw) == pin, "freeze pin mismatch")
    frozen = json.loads(raw)
    selected = list(frozen["counts"])
    require(identity(occupancy_mode, groups=selected) == frozen, "different preflight identity")
    entries = sorted(root.glob("*/event.json"), key=lambda f: read_json(f)["serial"])
    require({d for d in root.iterdir() if d.is_dir()} == {f.parent for f in entries},
            "retained unfinished attempt")
    jobs, rows, excluded = schedule(selected), [], []
    previous, attempt, index, last, prior_end = pin, 1, 0, 0, 0
    for serial, path in enumerate(entries, 1):
        require(index < len(jobs), "unexpected extra pair")
        group, pair = jobs[index]
        event = read_json(path)
        require(event["serial"] == serial and path.parent.name == label(group, pair, attempt),
                "missing or repeated attempt")
        clean = validate_pair(event, group, pair, attempt, previous, occupancy_mode=occupancy_mode)
        report = event["window"]
        require(report["start_ns"] > prior_end, "window order")
        prior_end = report["end_ns"]
        begin = last
        for arm, arm_pin in event["arms"].items():
            arm_path = path.parent / arm / "arm.json"
            arm_raw = arm_path.read_bytes()
            require(digest(arm_raw) == arm_pin, f"arm digest mismatch {arm_path}")
            row = json.loads(arm_raw)
            require(row["group"] == group and row["arm"] == arm and last < row["start"] < row["end"],
                    "arm overlap or drift")
            if arm == order(pair)[0]:
                begin = row["start"]
            last = row["end"]
            if clean:
                rows.append((pair, row))
        require(last - begin <= report["end_ns"] - report["start_ns"] + 15_000_000
                and last - begin <= report["samples"] * report["max_gap_ns"], "observer coverage")
        previous = sha(path)
        if clean:
            index += 1
            attempt = 1
        else:
            excluded.append(path.parent.name)
            attempt += 1
    if full:
        require(index == len(jobs) and read_json(root / "complete.json") ==
                dict(freeze=pin, head=previous, attempts=len(entries)), "incomplete campaign")
    return dict(index=index, attempt=attempt, serial=len(entries), head=previous,
                excluded=excluded, rows=rows)


def launch_arm(directory, group, arm, freeze_path):
    """Run one arm in a separate child process so the parent's 500ms Observer has zero GIL contention."""
    cmd = [
        sys.executable, "-B", str(Path(__file__).resolve()),
        "arm", "--root", str(directory), "--group", group, "--arm", arm,
        "--freeze", str(freeze_path),
    ]
    proc = subprocess.run(cmd, cwd=str(REPO), env=dict(os.environ))
    require(proc.returncode == 0, f"arm child failed rc={proc.returncode}")
    return read_json(directory / "arm.json")


def campaign(root, pin, occupancy_mode="strict"):
    raw = (root / "freeze.json").read_bytes()
    require(digest(raw) == pin, "freeze pin mismatch")
    frozen = json.loads(raw)
    selected = list(frozen["counts"])
    require(not (root / "complete.json").exists(), "campaign already closed")
    with PlanWindow(root, mode=occupancy_mode) as window:
        state = replay(root, pin, False, occupancy_mode=occupancy_mode)
        previous, serial, attempt = state["head"], state["serial"], state["attempt"]
        for group, pair in schedule(selected)[state["index"]:]:
            while True:
                require(identity(occupancy_mode, groups=selected) == frozen, "changed campaign identity")
                while not window.wait_idle():
                    note("waiting", group, pair)
                key = label(group, pair, attempt)
                note("start", key, order(pair))
                directory = root / key
                directory.mkdir()
                arms = {}
                window.start_pair()
                try:
                    for arm in order(pair):
                        row = launch_arm(directory / arm, group, arm, root / "freeze.json")
                        arms[arm] = sha(directory / arm / "arm.json")
                        note(key, arm, round((row["end"] - row["start"]) / 1e9, 3))
                except BaseException as exc:
                    write_json(directory / "failure.json", dict(error=repr(exc), window=window.end_pair()))
                    raise
                report = window.end_pair()
                clean = occupancy.validate(report, expected_mode=occupancy_mode)
                serial += 1
                event = dict(previous=previous, serial=serial, group=group, pair=pair,
                             attempt=attempt, arms=arms, window=report, eligible=clean)
                previous = write_json(directory / "event.json", event)
                note("accepted" if clean else "excluded", key, previous,
                     dict(peak_proc=round(report["peak_process_cores"], 3),
                          peak_ext=round(report["peak_external_cores"], 3),
                          max_gap_ms=round(report["max_gap_ns"] / 1e6, 1),
                          external_obs=len(report.get("external_observations", []))))
                require(identity(occupancy_mode, groups=selected) == frozen, "identity changed during trial")
                if clean:
                    attempt = 1
                    break
                attempt += 1
                if attempt > 3:
                    note("busy after repeated interference, retain all attempts")
                    return
        seal = write_json(root / "complete.json", dict(freeze=pin, head=previous, attempts=serial))
        note("complete", seal)


def replay_campaign_archive(root, pin, *, seal=None, expected_groups=None, occupancy_mode="strict"):
    """Verify a historical frozen campaign directory without requiring HEAD == freeze commit."""
    raw = (root / "freeze.json").read_bytes()
    require(digest(raw) == pin, "freeze pin mismatch")
    frozen = json.loads(raw)
    require(frozen.get("schema") == SCHEMA and frozen.get("occupancy_mode") == occupancy_mode,
            "campaign schema or occupancy mode mismatch")
    selected = list(frozen["counts"]) if expected_groups is None else list(expected_groups)
    require(all(g in frozen["counts"] for g in selected), "requested group missing from freeze")
    entries = sorted(root.glob("*/event.json"), key=lambda f: read_json(f)["serial"])
    jobs = schedule(selected)
    rows, excluded = [], []
    previous, attempt, index, last, prior_end = pin, 1, 0, 0, 0
    for serial, path in enumerate(entries, 1):
        event = read_json(path)
        g = event["group"]
        if expected_groups is not None and g not in expected_groups:
            break
        require(index < len(jobs), "unexpected extra pair")
        group, pair = jobs[index]
        require(event["serial"] == serial and path.parent.name == label(group, pair, attempt),
                "missing or repeated attempt")
        clean = validate_pair(event, group, pair, attempt, previous, occupancy_mode=occupancy_mode)
        report = event["window"]
        require(report["start_ns"] > prior_end, "window order")
        prior_end = report["end_ns"]
        begin = last
        for arm, arm_pin in event["arms"].items():
            arm_path = path.parent / arm / "arm.json"
            arm_raw = arm_path.read_bytes()
            require(digest(arm_raw) == arm_pin, f"arm digest mismatch {arm_path}")
            row = json.loads(arm_raw)
            require(row["group"] == group and row["arm"] == arm and last < row["start"] < row["end"],
                    "arm overlap or drift")
            if arm == order(pair)[0]:
                begin = row["start"]
            last = row["end"]
            if clean:
                rows.append((pair, row))
        require(last - begin <= report["end_ns"] - report["start_ns"] + 15_000_000
                and last - begin <= report["samples"] * report["max_gap_ns"], "observer coverage")
        previous = sha(path)
        if clean:
            index += 1
            attempt = 1
        else:
            excluded.append(path.parent.name)
            attempt += 1
    require(index == len(jobs), f"incomplete archive: {index}/{len(jobs)} pairs")
    if seal is not None:
        require(sha(root / "complete.json") == seal
                and read_json(root / "complete.json") ==
                dict(freeze=pin, head=previous, attempts=len(entries)), "seal mismatch")
    return dict(frozen=frozen, excluded=excluded, rows=rows, head=previous, pairs=index)


def combine_campaigns(specs, occupancy_mode="strict"):
    """Combine independently frozen group slices that share identical tools, closures, and host."""
    require(bool(specs), "no campaign specs")
    ref = None
    all_rows, sources, seen_groups = [], [], set()
    for spec in specs:
        root, pin, groups, seal = spec
        res = replay_campaign_archive(root, pin, seal=seal, expected_groups=groups,
                                      occupancy_mode=occupancy_mode)
        fr = res["frozen"]
        if ref is None:
            ref = fr
        else:
            for key in ("boot_id", "cpu", "controls_sha256", "tools", "closures", "thresholds_pct"):
                require(fr[key] == ref[key], f"campaign identity drift on {key}")
        for g in groups:
            require(g not in seen_groups, f"duplicate group {g}")
            seen_groups.add(g)
        all_rows.extend(res["rows"])
        sources.append(dict(root=root.name, freeze=pin, commit=fr["commit"], groups=groups,
                            pairs=res["pairs"], excluded=res["excluded"], seal=seal))
    summary = summarize_rows(all_rows)
    decision = evaluate_decision(summary) if all(
        k in summary for k in ("M_AA/aac", "M_AB/aac", "M_AA/e2e", "M_AB/e2e", "B_AB/cold")
    ) else None
    return dict(schema="aac-mir-text-combined/1", occupancy_mode=occupancy_mode,
                sources=sources, total_pairs=sum(s["pairs"] for s in sources),
                decision=decision, results=summary)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("freeze", "run", "verify", "combine", "arm"))
    parser.add_argument("--root", type=Path)
    parser.add_argument("--pin")
    parser.add_argument("--seal")
    parser.add_argument("--slice", action="append", default=[],
                        help="dir:pin:G1,G2[:seal] for combine")
    parser.add_argument("--group")
    parser.add_argument("--groups", help="comma-separated subset of groups for freeze")
    parser.add_argument("--arm", choices=("A", "B"))
    parser.add_argument("--freeze", type=Path)
    parser.add_argument("--pinned-cores", action="store_true")
    args = parser.parse_args(argv)
    mode = "pinned-cores" if args.pinned_cores else "strict"
    if args.phase == "combine":
        base = plan_root() / "t04"
        specs = []
        for raw in args.slice:
            parts = raw.split(":")
            require(len(parts) in (3, 4), f"bad slice {raw}")
            r = local(Path(parts[0]), base)
            seal = parts[3] if len(parts) == 4 and parts[3] else None
            specs.append((r, parts[1], parts[2].split(","), seal))
        print(json.dumps(combine_campaigns(specs, occupancy_mode=mode), indent=2))
        return
    require(args.root is not None, "missing --root")
    root = local(args.root, plan_root() / "t04")
    if args.phase == "arm":
        require(bool(args.group) and bool(args.arm) and bool(args.freeze) and not args.pinned_cores,
                "bad arm arguments")
        frozen = read_json(args.freeze)
        run_arm(root, args.group, args.arm, paths(), frozen)
        return
    require((args.phase in ("run", "verify")) == bool(args.pin)
            and (args.phase == "verify") == bool(args.seal), "missing pin or seal")
    if args.phase == "freeze":
        selected = args.groups.split(",") if args.groups else None
        frozen = identity(mode, groups=selected)
        root.mkdir(parents=True, exist_ok=False)
        print(write_json(root / "freeze.json", frozen))
    elif args.phase == "run":
        campaign(root, args.pin, occupancy_mode=mode)
    else:
        require(sha(root / "complete.json") == args.seal, "seal mismatch")
        state = replay(root, args.pin, True, occupancy_mode=mode)
        summary = summarize_rows(state["rows"])
        decision = evaluate_decision(summary) if all(
            k in summary for k in ("M_AA/aac", "M_AB/aac", "M_AA/e2e", "M_AB/e2e", "B_AB/cold")
        ) else None
        print(json.dumps(dict(schema=SCHEMA, occupancy_mode=mode, freeze=args.pin, seal=args.seal,
                              exclusions=state["excluded"], decision=decision,
                              results=summary), indent=2))


if __name__ == "__main__":
    main()
