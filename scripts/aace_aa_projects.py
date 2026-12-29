"""PLAN-1520 serial project edits for untraced Spark A/A. No implicit preparation."""
from contextlib import chdir
import json
import os
from pathlib import Path
import sys
from time import monotonic_ns

import aace_native_cycle as cycle
from aace_native_cycle import digest, require, sha

sys.path.insert(0, str(cycle.REPO / "tests/aac-gen1/examples/gen1-cycle"))
import meter

# The extra text probe remains an open capability gap. Keep it in the control,
# never substitute a successful direct-AC experiment for this CLI case.
CASES = cycle.CASES[:-1]


def _bind(root, sdk, control, cli, linker):
    scope = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    require(scope.name == "plan-1520" and scope.resolve(strict=True) == scope, "artifact scope")
    cycle.local(root, scope)
    cycle.local(sdk, scope)
    cycle.disjoint(root, sdk)
    require(control["schema"] == "aace-traced-control/1"
            and [r["case"] for r in control["rows"]] == [c[0] for c in cycle.CASES]
            and control["rows"][-1]["gap"] == "bridge.capability", "control order or gap")
    val = cycle.package.validate_sdk_dir(sdk)
    manifest = json.loads((sdk / "sdk-manifest.json").read_bytes())
    require(val["valid"] and control["inputs"] == dict(
        sdk=val["sdk_digest"], frontend=manifest["frontend_digest"],
        tools={k: v["sha256"] for k, v in manifest["tools"].items()},
        cli=sha(cli), linker=sha(linker), rust_lld=sha(linker.parents[1] / "rust-lld"),
        lock=sha(cycle.REPO / "Cargo.lock")), "measured SDK/tool drift")


def _inputs(root, sdk, cli, i):
    name, main, util, _ = CASES[i]
    lane = "edit" if util is not None else "solo"
    files = {"main.at": main}
    if util is not None:
        files["util.at"] = util
    project, cache = root / (lane + "-project"), root / (lane + "-cache")
    out = root / f"case-{i:02d}"
    argv = [str(cli), "--ace-impl=auto", "--sdk-root", str(sdk), "--cache-dir", str(cache),
            "build", "--project", str(project), "--out", str(out / "app.elf"), "--verify-run"]
    return files, project, cache, out, argv


def _namespace(stamp, cache):
    data = ("schema=m8.aace-cache-key/1\nace_impl=auto\n"
            f"sdk_digest={stamp['sdk']}\nfrontend_digest={stamp['frontend']}\n"
            f"target_triple={cycle.TARGET}\n")
    key = digest(data.encode())
    leaf = f"{stamp['sdk'][:12]}-{stamp['frontend'][:12]}-{key[:12]}"
    return key, cache / "aace" / cycle.TARGET / leaf


def _observe(root, control, i, cache, out, argv, source, *, execute):
    case = CASES[i]
    name, _, _, expected = case
    stamp, ref = control["inputs"], control["rows"][i]
    metrics = json.loads((out / "cli.metrics.json").read_bytes())
    meter.validate(metrics)
    require(not metrics["cancelled"] and metrics["rc"] == ref["rc"], "CLI exit")
    rec_file = out / "cli.stdout"
    rec = json.loads(rec_file.read_bytes())
    key, ns = _namespace(stamp, cache)
    require(rec["schema"] == "m8.aace-cli-receipt/1" and rec["command"] == "build"
            and rec["ace_impl"] == "auto" and rec["origin"] == "cli_flag"
            and rec["sdk_probed"] is True and rec["sdk_digest"] == stamp["sdk"]
            and rec["tool_sha256"] == stamp["tools"]
            and rec["race_invocations"] == rec["project_rs_invocations"] == 0
            and rec["cache_key"] == key and rec["cache_dir"] == str(ns), "CLI identity")
    work = ns / f"m8cli_build_{metrics['pid']}_0"
    report = work / "build-compile.txt"
    abc, elf = work / "s.abc", out / "app.elf"
    row = dict(case=name, argv=argv, metrics=metrics, source=source, rc=metrics["rc"],
               report_file=str(report.relative_to(root)), report=report.read_text().rstrip(),
               receipt_sha256=sha(rec_file), stderr_sha256=sha(out / "cli.stderr"),
               cache_hits=None, skipped=0)
    require(all(row[k] == ref[k] for k in ("case", "source", "report", "rc")), "case drift")
    if isinstance(expected, tuple):
        require(rec["ok"] is False and rec["verdict"] == "diagnostics"
                and rec["aace_invocations"] == 1 and not abc.exists() and not elf.exists()
                and "abc_sha256" not in rec and "elf_path" not in rec
                and not (work / "link-objs").exists(), "rejection produced output")
        cycle.rejection(case, rec, row["report"])
    else:
        objects = {p.name: sha(p) for p in sorted((work / "link-objs").glob("*.o"))}
        size = sum((work / "link-objs" / p).stat().st_size for p in objects)
        require(bool(objects) and size == ref["object_bytes"], "linked object bytes")
        require(rec["ok"] is True and rec["verdict"] == "built" and rec["aace_invocations"] == 2
                and rec["elf_path"] == str(elf) and rec["elf_static_aarch64"] is True
                and rec["abc_bytes"] == abc.stat().st_size
                and rec["abc_sha256"] == ref["abc"] == sha(abc)
                and rec["elf_sha256"] == ref["elf"] == sha(elf)
                and rec["elf_bytes"] == ref["elf_bytes"] == elf.stat().st_size
                and rec["verify_run_result"] == rec["verify_run_exit_code"]
                == ref["value"] == expected, "wrong ABC, ELF or result")
        row.update(abc=ref["abc"], elf=ref["elf"], value=expected, elf_bytes=ref["elf_bytes"],
                   object_bytes=ref["object_bytes"], object_bytes_source="traced-control",
                   object_sha256=objects)
    if execute:
        # The independent ELF run is inside the measured edit interval.
        cycle.replay_result(case, ref, row, rec, elf, abc)
    return row


def _snapshot(project):
    return {p.name: sha(p) for p in project.iterdir()}


def run_batch(root, sdk, control, cli, linker):
    """One fresh root, ten serial assertions. No tracing or fallback."""
    _bind(root, sdk, control, cli, linker)
    root.mkdir()
    for lane in ("edit", "solo"):
        (root / (lane + "-project")).mkdir()
    env = dict(ACE_LINUX_ELF_LINKER=str(linker), TMPDIR=os.environ["TMPDIR"],
               PATH="/usr/bin:/bin", LC_ALL="C")
    rows = []
    for i, case in enumerate(CASES):
        files, project, cache, out, argv = _inputs(root, sdk, cli, i)
        out.mkdir()
        before = set(cache.rglob("build-compile.txt"))
        start = monotonic_ns()
        for filename, text in files.items():
            path = project / filename
            if not path.exists() or path.read_bytes() != text.encode():
                require(case[0] != "reopen", "reopen would mutate project")
                path.write_bytes(text.encode())
        source = _snapshot(project)
        require(source == control["rows"][i]["source"], "unexpected project")
        with chdir(root):
            meter.run(argv, env, out / "cli", cancel_after=8)
        require(_snapshot(project) == source, "project changed while building")
        row = _observe(root, control, i, cache, out, argv, source, execute=True)
        end = monotonic_ns()
        require(set(cache.rglob("build-compile.txt")) - before == {root / row["report_file"]},
                "missing or duplicated work")
        row.update(start_ns=start, end_ns=end, ns=end - start)
        cycle.write(out / "sample.json", row)
        rows.append(row)
    return rows


def verify_batch(root, sdk, control, cli, linker, rows):
    """Recompute the observations from disk without running any product."""
    _bind(root, sdk, control, cli, linker)
    require([r["case"] for r in rows] == [c[0] for c in CASES], "case order")
    require(not any(p.is_symlink() for p in root.rglob("*")), "linked batch evidence")
    reports, final = set(), {}
    last = 0
    for i, row in enumerate(rows):
        files, project, cache, out, argv = _inputs(root, sdk, cli, i)
        source = {k: digest(v.encode()) for k, v in files.items()}
        final[project] = source
        observed = _observe(root, control, i, cache, out, argv, source, execute=False)
        start, end = row["start_ns"], row["end_ns"]
        require(type(start) is int and type(end) is int and start >= last
                and end - start >= observed["metrics"]["wall_ns"], "timing boundaries")
        last = end
        observed.update(start_ns=start, end_ns=end, ns=end - start)
        require(row == observed == json.loads((out / "sample.json").read_bytes()), "row drift")
        reports.add(root / row["report_file"])
    require(len(reports) == len(CASES) and reports == set(root.rglob("build-compile.txt")),
            "missing or duplicate CLI work")
    require(all(_snapshot(project) == source for project, source in final.items()), "project drift")
