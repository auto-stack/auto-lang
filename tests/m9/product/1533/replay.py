"""PLAN-1533 explicit Spark integration. All compiler tools must be prebuilt."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from time import monotonic

from cases import boundaries, edits, modes, require, transfers
from oracle import argument_modes, controls, trace_modes, versions, worksheet

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import m8_b4_safety_amp_verify as b4
import m8_c1_three_path_recovery as c1
import m8_sdk_package as package


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def save(path, obj):
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=2) + "\n")


def invoke(args, project, log, env=None):
    p = subprocess.run(args, env=env or {}, cwd=project, timeout=9, capture_output=True)
    log.with_suffix(".out").write_bytes(p.stdout)
    log.with_suffix(".err").write_bytes(p.stderr)
    return p


def identity(args):
    sdk = package.validate_sdk_dir(args.sdk)
    require(sdk["valid"], sdk)
    info = json.loads((args.sdk / "sdk-manifest.json").read_bytes())
    require(info["target_triple"] == "aarch64-unknown-linux-gnu" and
            info["frontend_mode"] == "generated-auto-av" and
            info["handwritten_syntax_files"] == 0, "not a generated Spark SDK")
    for path in (args.cli, args.trace, args.inspect, args.linker):
        require(path.is_file() and os.access(path, os.X_OK), f"prepare tool {path}")
    return dict(sdk_digest=sdk["sdk_digest"], tool_sha256={
        name: item["sha256"] for name, item in info["tools"].items()},
        cli=digest(args.cli), trace=digest(args.trace), inspect=digest(args.inspect),
        linker=digest(args.linker))


def native_resource(args, abc, work, expected):
    # M8 CLI sends an empty capabilities vector. Keep its actual refusal visible
    # and admit the SAME ABC through the SDK's existing capability-aware bridge.
    _, _, profile, caps = c1.parse_abc_header_caps(abc)
    require(caps and profile in (3, 4), "unexpected native capabilities")
    if profile == 3:
        manifest = json.loads((args.sdk / "sdk-manifest.json").read_bytes())
        result = b4.build_and_run_aac_static_elf(args.sdk, manifest, abc, work)
        require(result["passed"] and result["value"] == result["exit_code"] == expected and
                result["live_allocs"] == 0 and result["capabilities"] == caps and
                result["elf_static_aarch64"], result)
    else:
        work.mkdir()
        elf = work / "app.elf"
        result = c1.bridge_and_link_static_elf64(
            abc, args.sdk / "bin/ace-aac-bridge.exe", args.linker,
            args.sdk / "lib/runtime-dev/libace_collections_runtime.a",
            work / "objects", elf, "app.main",
            lang_nonce=int.from_bytes(b4.blake3_hash(abc)[:8], "little") | 1)
        run = invoke([elf], work, work / "exec")
        counters = b4.assert_zero_mn_coll_leaks(run.stderr.decode(), "1533")
        require(result["static_elf_aarch64"] and result["elf_sha256"] == digest(elf)
                and run.returncode == expected, result)
        result.update(exit_code=run.returncode, counters=counters, capabilities=caps)
    save(work / "integration.json", result)


def aac(args, project, out, trace=False):
    out.mkdir()
    env = dict(A2X_RT_BUDGET="536870912", AAC1047_PROJECT=str(project),
               AAC1047_PACKAGE="app", AAC1047_INVENTORY="main",
               AAC1047_TYPED="1", AAC1047_OUTPUT=str(out / "report"),
               AAC1048_WORKSHEET=str(out / "sheet"))
    if trace:
        env.update(AAC1047_HIR="mir", AAC1047_SYS_TARGET="Linux",
                   AAC1055_ABC=str(out / "s.abc"), AAC1533_TRACE=str(out))
    else:
        env["AAC1048_INSTANCES"] = "1"
    tool = args.trace if trace else args.sdk / "bin/aac1053-compile.exe"
    raw = invoke([tool], project, out / "aac", env)
    require(raw.returncode == 0, raw.stderr)
    sheet = out / "sheet"
    return (out / "report").read_text(), sheet.read_text() if sheet.exists() else None


def cli(args, method, project, cache, out):
    command = [args.cli, "--ace-impl=auto", "--sdk-root", args.sdk, "--cache-dir", cache,
               method, "--package", "app", "--project", project]
    if method == "build":
        command.extend(["--out", out / "app.elf", "--linker", args.linker, "--verify-run"])
    if method == "emit-rust":
        command.extend(["--out-dir", out / "rust"])
    p = invoke(command, project, out / method)
    r = json.loads(p.stdout)
    require(r["schema"] == "m8.aace-cli-receipt/1" and r["command"] == method and
            r["origin"] == "cli_flag" and r["ace_impl"] == "auto" and r["sdk_probed"]
            and r["race_invocations"] == r["project_rs_invocations"] == 0
            and r["sdk_digest"] == args.identity["sdk_digest"] and
            r["tool_sha256"] == args.identity["tool_sha256"], "implementation changed")
    return p.returncode, r


def execution(args, case, project, cache, out):
    binaries = []
    native = None

    def compile_path(method):
        # Keep each CLI consumer's reopen cache independent across processes.
        root = cache / method
        pattern = f"m8cli_{method}_*"
        old = set(root.rglob(pattern))
        rc, r = cli(args, method, project, root, out)
        scratch, = set(root.rglob(pattern)) - old
        require(scratch.parent == Path(r["cache_dir"]), "wrong scratch")
        return method, rc, r, scratch

    with ThreadPoolExecutor(max_workers=2) as pool:
        observed = list(pool.map(compile_path, ("run", "build")))
    for method, rc, r, scratch in observed:
        report = (scratch / f"{method}-compile.txt").read_text()
        path = scratch / "s.abc"
        elf = out / "app.elf"
        if isinstance(case.expected, str):
            stage = "resolve" if case.expected == "source.instances-bound" else "verify"
            diagnostic, = r["diagnostics"]
            require(rc == 1 and not r["ok"] and r["verdict"] == "diagnostics" and
                    r["aace_invocations"] == 1 and diagnostic["stage"] == stage and
                    diagnostic["code"] == case.expected and report.startswith("ERROR " + case.expected + " ")
                    and not path.exists() and not elf.exists() and
                    not any(k.startswith(("elf_", "abc_", "aav_")) for k in r), r)
            continue
        abc = path.read_bytes()
        require(abc and r["abc_sha256"] == sha256(abc).hexdigest() and
                len(abc) == r["abc_bytes"] and report == f"MIR aac.base-mir/1 {len(abc)}\n"
                and r["aace_invocations"] == 2, r)
        binaries.append(abc)
        if method == "run":
            require(rc == 0 and r["ok"] and r["aav_result"] == f"i32:{case.expected}" and
                    r["aav_status"] == "OK" and r["aav_steps"] > 0 and r["aav_live_allocs"] == 0, r)
            continue
        if rc == 0:
            require(r["ok"] and r["elf_sha256"] == digest(elf) and r["elf_static_aarch64"]
                    and r["verify_run_result"] == r["verify_run_exit_code"] == case.expected, r)
            native = "cli"
        else:
            failure = r["error"]
            require(rc == 3 and not r["ok"] and not elf.exists() and
                    failure["code"] == "aace.bridge/rejected" and
                    '"code":"bridge.capability"' in failure["message"], r)
            native_resource(args, abc, out / "native", case.expected)
            native = "sdk-bridge (CLI bridge.capability)"
    if not binaries:
        return None, None
    require(len(binaries) == 2 and binaries[0] == binaries[1], "different ABC paths")
    proc = invoke([args.inspect, "--abc", path], project, out / "wire")
    require(proc.returncode == 0, proc.stderr)
    argument_modes(case, json.loads(proc.stdout))
    return binaries[0], native


def observe(args, case, lane):
    t = monotonic()
    out = args.out / lane / case.name
    out.mkdir(parents=True)
    work = args.out / "shared" if lane == "reopen" else out
    project = work / "app"
    project.mkdir(parents=True, exist_ok=True)
    cache = work / "cache"
    main = project / "main.at"
    main.write_bytes(case.source.encode())
    (out / "input.at").write_bytes(main.read_bytes())
    evidence = dict(source=digest(main), expected=case.expected)
    with ThreadPoolExecutor(max_workers=1) as pool:
        future = pool.submit(execution, args, case, project, cache, out)
        if lane in ("clean", "reopen"):
            report, sheet = aac(args, project, out / "typed")
            evidence["worksheet"] = worksheet(case, report, sheet)
            evidence["report"] = sha256(report.encode()).hexdigest()
        if case.params:
            trace = out / "trace"
            report, _ = aac(args, project, trace, trace=True)
            evidence["reparsed"] = trace_modes(case, trace)
        abc, native = future.result()
    evidence["abc"] = sha256(abc).hexdigest() if abc else None
    evidence["native"] = native
    if case.params:
        traced_abc = trace / "s.abc"
        if abc:
            require(traced_abc.read_bytes() == abc, "trace does not match shipped ABC")
        else:
            require(not traced_abc.exists() and report.startswith(f"ERROR {case.expected} "), report)
    if (lane, case.name) in (("modes", "generic-unmarked-2"), ("clean", "base"),
                             ("clean", "missing"), ("clean", "plain")):
        # Record any preexisting diagnostic or unsupported AA2R type separately.
        for method in ("check", "emit-rust"):
            rc, receipt = cli(args, method, project, cache, out)
            evidence[method] = [rc, receipt.get("diagnostics") or receipt.get("error")]
            if case.name == "plain":
                require(rc == 0 and receipt["ok"], receipt)
    require(main.read_bytes() == case.source.encode(), "compiler modified input")
    save(out / "result.json", evidence)
    elapsed = monotonic() - t
    print(f"{lane}/{case.name} {elapsed:.6f}s {native or 'rejected'}", flush=True)
    require(elapsed <= 10, f"{lane}/{case.name}: {elapsed}")
    return evidence, elapsed


def main():
    start = monotonic()
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("cli", "sdk", "out"):
        parser.add_argument("--" + flag, type=Path, required=True)
    parser.add_argument("--trace", type=Path, default=os.getenv("M9_1533_TRACE"))
    parser.add_argument("--inspect", type=Path,
                        default=ROOT / "target/debug/examples/m9_1533_trace")
    parser.add_argument("--linker", type=Path, default=os.getenv("ACE_LINUX_ELF_LINKER"))
    args = parser.parse_args()
    require(args.trace and args.linker, "prepare trace and linker first")
    require(all(p.is_absolute() for p in vars(args).values()), "absolute paths required")
    require(Path(os.environ["AUTO_PLAN_ARTIFACTS"]).resolve() in args.out.resolve().parents,
            "output outside plan")
    args.identity = identity(args)
    args.out.mkdir(parents=True)
    save(args.out / "tools.json", args.identity)
    prep = monotonic() - start
    suites = dict(clean=list(edits()), modes=list(modes()), boundaries=list(boundaries()),
                  transfers=list(transfers()))
    discovered = monotonic() - start
    results, times = {}, {}
    # Reopening one project is strictly ordered. Other cases use disjoint
    # project, cache, worksheet and output roots.
    with ThreadPoolExecutor(max_workers=7) as pool:
        jobs = {(lane, case.name): pool.submit(observe, args, case, lane)
                for lane, cases in suites.items() for case in cases}
        for case in suites["clean"]:
            key = ("reopen", case.name)
            results[key], times["/".join(key)] = observe(args, case, "reopen")
        for key, job in jobs.items():
            results[key], times["/".join(key)] = job.result()
    for case in suites["clean"]:
        fresh = results["clean", case.name]
        for field in ("source", "abc", "worksheet", "report", "native"):
            require(results["reopen", case.name][field] == fresh[field], f"reopen {case.name}/{field}")
    versions({c.name: results["reopen", c.name]["worksheet"] for c in suites["clean"]})
    mutations = controls(suites["clean"] + suites["modes"], args.out)
    require(identity(args) == args.identity, "tools changed during verification")
    save(args.out / "times.json", dict(preparation=prep, discovery=discovered - prep, cases=times,
                                      controls=mutations))
    elapsed = monotonic() - start
    print(f"{len(times)} cases, {elapsed:.6f}s. Outputs retained for review.")
    require(elapsed <= 10, f"replay took {elapsed}s")


if __name__ == "__main__":
    main()
