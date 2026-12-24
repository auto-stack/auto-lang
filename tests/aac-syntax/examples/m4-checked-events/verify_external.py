#!/usr/bin/env python3
"""PLAN-1450 external-process verification for the checked-event export.

This script consumes only commands and input files: it invokes the prepared
`m4-checked-events` command and the `m4-checked-events-consumer` sample as
separate processes. It exercises the two handoff samples (AGE and component),
the semantic/identity/transport failure classes, last-good publication and
recovery, and stale-generation refusal. It never imports language test code.

Usage:
  python3 verify_external.py --tool <m4-checked-events> --consumer <consumer> \
      --gen1 <prepared-gen1-dir> --state-root <new-empty-directory>
"""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SAMPLES = HERE / "samples"


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(args, stdin_text=None):
    proc = subprocess.run(
        args,
        input=stdin_text,
        text=True,
        capture_output=True,
        timeout=120,
    )
    return proc.returncode, proc.stdout, proc.stderr


class Checks:
    def __init__(self):
        self.failures = []
        self.passed = 0

    def ok(self, cond, label, detail=""):
        if cond:
            self.passed += 1
            print(f"PASS {label}")
        else:
            self.failures.append((label, detail))
            print(f"FAIL {label}: {detail}")


def build_request(identity, package, entry, component, instance, generation, files, request_id):
    return {
        "protocol": "M4CE/1",
        "request_id": request_id,
        "package": package,
        "entry": entry,
        "component": component,
        "instance": instance,
        "module_generation": generation,
        "files": files,
        "expected": identity,
    }


def write_request(path: Path, req: dict):
    path.write_text(json.dumps(req, ensure_ascii=False, indent=2) + "\n")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--tool", required=True)
    ap.add_argument("--consumer", required=True)
    ap.add_argument("--gen1", required=True)
    ap.add_argument("--state-root", required=True)
    args = ap.parse_args()

    tool = str(Path(args.tool).resolve())
    consumer = str(Path(args.consumer).resolve())
    gen1 = str(Path(args.gen1).resolve())
    root = Path(args.state_root).resolve()
    if root.exists():
        if not root.is_dir() or any(root.iterdir()):
            print(
                "verify_external: --state-root must be a new or empty directory; "
                f"refusing to overwrite {root}",
                file=sys.stderr,
            )
            return 2
    else:
        root.mkdir(parents=True)

    checks = Checks()
    requests = root / "requests"
    requests.mkdir()

    # prepare / identity
    identity_path = root / "identity.json"
    code, out, err = run([tool, "prepare", "--gen1", gen1, "--out", str(identity_path)])
    checks.ok(code == 0 and identity_path.exists(), "prepare identity exit 0", f"exit={code} stderr={err}")
    if code != 0:
        return 1
    identity_doc = json.loads(identity_path.read_text())
    identity = identity_doc["identity"]
    checks.ok(
        identity.get("checker") == "m4ce-event/1"
        and len(identity.get("compiler", "")) == 64
        and len(identity.get("package", "")) == 64,
        "identity binds compiler/package/checker",
        json.dumps(identity),
    )

    # The two handoff samples through the external consumer.
    age_state = root / "age"
    code, out, err = run(
        [
            consumer,
            "replay",
            "--tool",
            tool,
            "--gen1",
            gen1,
            "--identity",
            str(identity_path),
            "--sample",
            str(SAMPLES / "age-counter.json"),
            "--state",
            str(age_state),
        ]
    )
    checks.ok(code == 0, "AGE sample consumer exit 0", f"exit={code} stderr={err} out={out[:500]}")
    if code == 0:
        age = json.loads(out)
        checks.ok(
            age.get("states") == [[7, 7], [12, 5]],
            "AGE Counter sends 7 then 5 -> (7,7),(12,5)",
            f"states={age.get('states')}",
        )
        add_handler = next((h for h in age.get("handlers", []) if h.get("msg") == "Add"), None)
        checks.ok(
            add_handler is not None
            and add_handler.get("params")
            and add_handler["params"][0].get("name") == "delta"
            and add_handler["params"][0].get("type") == "int",
            "AGE Add handler parameter binding/type",
            f"handler={add_handler}",
        )
        checks.ok(age.get("publication", {}).get("status") == "ok", "AGE published ABC linked/executed")

    comp_state = root / "component"
    code, out, err = run(
        [
            consumer,
            "replay",
            "--tool",
            tool,
            "--gen1",
            gen1,
            "--identity",
            str(identity_path),
            "--sample",
            str(SAMPLES / "component-selectday.json"),
            "--state",
            str(comp_state),
        ]
    )
    checks.ok(code == 0, "component sample consumer exit 0", f"exit={code} stderr={err} out={out[:500]}")
    comp = {}
    if code == 0:
        comp = json.loads(out)
        sends = comp.get("sends", [])
        by_slice = {s.get("slice"): s for s in sends}
        field_send = by_slice.get(".SelectDay(cell.date, cell.ymd)")
        checks.ok(field_send is not None, "component has SelectDay(cell.date, cell.ymd)")
        if field_send:
            a0, a1 = field_send["args"][0], field_send["args"][1]
            checks.ok(
                [a0["type"], a1["type"]] == ["str", "int"]
                and [a0["index"], a1["index"]] == [0, 1]
                and a0["slice"] == "cell.date"
                and a1["slice"] == "cell.ymd",
                "SelectDay field arguments ordered String then i32",
                f"args={[a0, a1]}",
            )
            checks.ok(
                a0["fields"] and a0["fields"][0]["name"] == "date"
                and a1["fields"] and a1["fields"][0]["name"] == "ymd",
                "field declarations recorded for both arguments",
                f"fields={[a0.get('fields'), a1.get('fields')]}",
            )
        cond_send = next(
            (s for s in sends if s.get("kind") == "event-call" and s["args"][0].get("kind") == "conditional"),
            None,
        )
        checks.ok(cond_send is not None, "conditional view event recorded")
        if cond_send:
            branches = cond_send["args"][0]["branches"]
            checks.ok(
                sorted(b["which"] for b in branches) == ["condition", "else", "then"]
                and all(b["type"] == "str" or b["which"] == "condition" for b in branches),
                "conditional branches both checked (str) with condition",
                f"branches={branches}",
            )
        placeholder = next(
            (a for s in sends for a in s["args"] if a.get("kind") == "placeholder"),
            None,
        )
        checks.ok(
            placeholder is not None
            and placeholder["slice"] == "$event"
            and placeholder["type"] == "str"
            and placeholder.get("placeholder", {}).get("name") == "age-child-event-payload",
            "$event placeholder checked with host payload type",
            f"placeholder={placeholder}",
        )
        closure_send = next((s for s in sends if s.get("kind") == "closure-call"), None)
        checks.ok(
            closure_send is not None
            and closure_send.get("closure_row", -1) >= 0
            and comp.get("closures"),
            "inline closure and its inner send distinguished",
            f"closure_send={closure_send}",
        )
        index_send = by_slice.get(".SelectDay(selected, nums[0])")
        checks.ok(
            index_send is not None and index_send["args"][1]["indices"],
            "index argument recorded",
            f"send={index_send}",
        )
        shadow_names = {
            b["name"]
            for s in sends
            for a in s["args"]
            for b in a.get("bindings", [])
            if b.get("shadowed")
        }
        checks.ok(
            "selected" in shadow_names and "cell" in shadow_names,
            "same-name local/loop shadowing distinguished from model fields",
            f"shadowed={sorted(shadow_names)}",
        )
        loop_send = by_slice.get(".SelectDay(selected, cell)")
        checks.ok(
            loop_send is not None
            and any(
                b["name"] == "cell" and b["target_kind"] == "local-let" and b["shadowed"]
                for b in loop_send["args"][1].get("bindings", [])
            ),
            "handler loop variable shadows the model cell",
            f"send={loop_send}",
        )
        checks.ok(
            any(s.get("kind") == "direct-message" for s in sends),
            "direct message send distinguished",
        )

    # Last-good state must exist before the failure matrix.
    result_path = comp_state / "result.json"
    accepted_path = comp_state / "accepted.json"
    checks.ok(result_path.exists() and accepted_path.exists(), "component last-good result published")
    if not result_path.exists():
        return 1
    good_result_hash = sha256(result_path)
    good_accepted_hash = sha256(accepted_path)
    good_result = json.loads(result_path.read_text())
    good_snapshot = good_result.get("snapshot")
    component_source = (SAMPLES / "component-selectday" / "main.at").read_text()

    def component_request(content, generation=1, request_id="component-mut", expected=None, files=None, **overrides):
        base_files = [
            {
                "name": "main.at",
                "version": 1,
                "epoch": generation,
                "content": content,
            }
        ]
        req = build_request(
            expected or identity,
            overrides.get("package", "app"),
            overrides.get("entry", "main"),
            overrides.get("component", "Calendar"),
            overrides.get("instance", "cal-1"),
            generation,
            files if files is not None else base_files,
            request_id,
        )
        return req

    def check_request(name, req, state=comp_state, extra=None):
        path = requests / f"{name}.json"
        write_request(path, req)
        cmd = [tool, "check", "--gen1", gen1, "--request", str(path), "--state", str(state)]
        if extra:
            cmd.extend(extra)
        code, out, err = run(cmd)
        try:
            response = json.loads(out)
        except Exception:
            response = {"status": "no-json", "stdout": out, "stderr": err}
        leftovers = list(state.glob("m4ce-snap-*")) if state.exists() else []
        checks.ok(not leftovers, f"{name}: snapshot directory removed", f"leftovers={leftovers}")
        return code, response

    def unchanged(label):
        checks.ok(
            result_path.exists()
            and sha256(result_path) == good_result_hash
            and accepted_path.exists()
            and sha256(accepted_path) == good_accepted_hash,
            f"{label}: last-good result preserved",
        )

    # V-01/V-02 semantic refusals (same generation; never replace the good result).
    swap = component_source.replace(
        ".SelectDay(cell.date, cell.ymd)", ".SelectDay(cell.ymd, cell.date)"
    )
    code, resp = check_request("swap", component_request(swap, request_id="swap"))
    checks.ok(
        code == 2
        and resp.get("status") == "rejected"
        and resp.get("code") == "source.type-mismatch"
        and resp.get("stage") == "typecheck"
        and resp.get("diagnostic", {}).get("located") is True
        and resp.get("diagnostic", {}).get("module") == "app.main",
        "swapped SelectDay arguments rejected with typecheck source range",
        f"exit={code} resp={json.dumps(resp)[:600]}",
    )
    unchanged("swap")

    one = component_source.replace(".SelectDay(cell.date, cell.ymd)", ".SelectDay(cell.date)")
    code, resp = check_request("arity-one", component_request(one, request_id="arity-one"))
    checks.ok(
        code == 2 and resp.get("code") == "source.age.component-event" and resp.get("stage") == "domain",
        "missing event argument rejected by domain gate",
        f"exit={code} resp={json.dumps(resp)[:400]}",
    )
    unchanged("arity-one")

    three = component_source.replace(
        ".SelectDay(cell.date, cell.ymd)", ".SelectDay(cell.date, cell.ymd, 1)"
    )
    code, resp = check_request("arity-three", component_request(three, request_id="arity-three"))
    checks.ok(
        code == 2 and resp.get("code") == "source.age.component-event" and resp.get("stage") == "domain",
        "extra event argument rejected by domain gate",
        f"exit={code} resp={json.dumps(resp)[:400]}",
    )
    unchanged("arity-three")

    unknown = component_source.replace(
        ".SelectDay(cell.date, cell.ymd)", ".Missing(cell.date, cell.ymd)"
    )
    code, resp = check_request("unknown-msg", component_request(unknown, request_id="unknown-msg"))
    checks.ok(
        code == 2
        and resp.get("status") == "rejected"
        and resp.get("stage") == "domain"
        and resp.get("code") == "source.age.component-event",
        "undeclared direct message rejected",
        f"exit={code} resp={json.dumps(resp)[:400]}",
    )
    unchanged("unknown-msg")

    missing = component_source.replace(
        ".SelectDay(cell.date, cell.ymd)", ".SelectDay(missing, cell.ymd)"
    )
    code, resp = check_request("undefined-name", component_request(missing, request_id="undefined-name"))
    checks.ok(
        code == 2
        and resp.get("status") == "rejected"
        and resp.get("code") == "bind.unresolved"
        and resp.get("stage") == "bind"
        and resp.get("diagnostic", {}).get("located") is True,
        "undefined binding rejected with located diagnostic",
        f"exit={code} resp={json.dumps(resp)[:400]}",
    )
    unchanged("undefined-name")

    bad_edit = component_source.rstrip()
    if bad_edit.endswith("}"):
        bad_edit = bad_edit[:-1]
    code, resp = check_request("bad-edit", component_request(bad_edit, request_id="bad-edit"))
    checks.ok(
        code == 2 and resp.get("status") == "rejected", "malformed edit rejected without new result",
        f"exit={code} resp={json.dumps(resp)[:400]}",
    )
    unchanged("bad-edit")

    missing_dep = "use helper.greet\n" + component_source
    code, resp = check_request(
        "missing-dep", component_request(missing_dep, request_id="missing-dep")
    )
    checks.ok(
        code == 2 and resp.get("code") == "source.module-missing" and resp.get("stage") == "bind",
        "omitted module dependency rejected",
        f"exit={code} resp={json.dumps(resp)[:400]}",
    )
    unchanged("missing-dep")

    # Request / identity validation.
    req = component_request(component_source, request_id="dup")
    req["files"].append(dict(req["files"][0]))
    code, resp = check_request("duplicate-file", req)
    checks.ok(code == 2 and resp.get("code") == "duplicate-file", "duplicate file rejected")
    unchanged("duplicate-file")

    req = component_request(component_source, request_id="badpath")
    req["files"][0]["name"] = "../main.at"
    code, resp = check_request("bad-path", req)
    checks.ok(code == 2 and resp.get("code") == "bad-file-path-component", "path outside request rejected")
    unchanged("bad-path")

    req = component_request(component_source, request_id="cross-gen")
    req["files"][0]["epoch"] = 0
    code, resp = check_request("cross-generation", req)
    checks.ok(code == 2 and resp.get("code") == "cross-generation", "mixed module generation rejected")
    unchanged("cross-generation")

    for field in ["compiler", "package", "checker"]:
        bad_identity = dict(identity)
        bad_identity[field] = "0" * 64 if field != "checker" else "old-checker"
        req = component_request(
            component_source,
            request_id=f"wrong-{field}",
            expected=bad_identity,
        )
        code, resp = check_request(f"wrong-{field}", req)
        checks.ok(
            code == 2 and resp.get("code") == f"wrong-{field}" and resp.get("stage") == "identity",
            f"wrong {field} identity rejected",
            f"exit={code} resp={json.dumps(resp)[:400]}",
        )
        unchanged(f"wrong-{field}")

    # Stale request below the accepted generation.
    stale_req = component_request(component_source, generation=0, request_id="stale")
    code, resp = check_request("stale-generation", stale_req)
    checks.ok(
        code == 4 and resp.get("status") == "stale" and resp.get("code") == "stale-generation",
        "old generation request refused as stale",
        f"exit={code} resp={json.dumps(resp)[:400]}",
    )
    unchanged("stale-generation")

    # Transport/producer failures. Every one must keep the last good result.
    valid_req = component_request(component_source, request_id="transport")
    code, resp = check_request(
        "truncated",
        valid_req,
        extra=["--max-report-bytes", "16"],
    )
    checks.ok(
        code == 3 and resp.get("status") == "failed" and resp.get("code") == "truncated",
        "truncated producer report rejected as transport failure",
        f"exit={code} resp={json.dumps(resp)[:300]}",
    )
    unchanged("truncated")

    cancel_flag = root / "cancel.flag"
    cancel_flag.write_text("cancel\n")
    code, resp = check_request(
        "cancelled",
        valid_req,
        extra=["--cancel-file", str(cancel_flag)],
    )
    checks.ok(
        code == 3 and resp.get("status") == "failed" and resp.get("code") == "cancelled",
        "cancellation refused without publication",
        f"exit={code} resp={json.dumps(resp)[:300]}",
    )
    unchanged("cancelled")
    cancel_flag.unlink()

    code, resp = check_request("timeout", valid_req, extra=["--timeout-ms", "0"])
    checks.ok(
        code == 3 and resp.get("status") == "failed" and resp.get("code") == "timeout",
        "timed-out producer is reaped and refused",
        f"exit={code} resp={json.dumps(resp)[:300]}",
    )
    unchanged("timeout")

    # Disabled producer: missing directory and tampered executable.
    path = requests / "producer-disabled.json"
    write_request(path, valid_req)
    code, out, err = run(
        [
            tool,
            "check",
            "--gen1",
            str(root / "no-such-gen1"),
            "--request",
            str(path),
            "--state",
            str(comp_state),
        ]
    )
    resp = json.loads(out) if out.strip().startswith("{") else {"stdout": out, "stderr": err}
    checks.ok(
        code == 3 and resp.get("status") == "failed" and resp.get("stage") == "producer",
        "disabled producer failed before request execution",
        f"exit={code} resp={json.dumps(resp)[:300]}",
    )
    unchanged("producer-disabled")

    tampered = root / "tampered-gen1"
    tampered.mkdir()
    manifest_lines = Path(gen1, "compile.manifest").read_text().splitlines()
    (tampered / "compile.manifest").write_text("\n".join(manifest_lines) + "\n")
    (tampered / "aac1053-compile.exe").write_bytes(b"not the prepared compiler\n")
    code, out, err = run(
        [
            tool,
            "check",
            "--gen1",
            str(tampered),
            "--request",
            str(path),
            "--state",
            str(comp_state),
        ]
    )
    resp = json.loads(out) if out.strip().startswith("{") else {"stdout": out, "stderr": err}
    checks.ok(
        code == 3
        and resp.get("status") == "failed"
        and "producer-entry-mismatch" in str(resp.get("code")),
        "tampered compiler executable rejected by identity recomputation",
        f"exit={code} resp={json.dumps(resp)[:300]}",
    )
    unchanged("tampered-compiler")

    # Tampered compiler package fingerprint with the real executable: the
    # request's expected package then disagrees with the actual package.
    wrong_pkg_dir = root / "wrong-package-gen1"
    wrong_pkg_dir.mkdir()
    alt_fingerprint = "f" * 64
    (wrong_pkg_dir / "compile.manifest").write_text(
        "\n".join([alt_fingerprint] + manifest_lines[1:]) + "\n"
    )
    os.symlink(Path(gen1, "aac1053-compile.exe"), wrong_pkg_dir / "aac1053-compile.exe")
    code, out, err = run(
        [
            tool,
            "check",
            "--gen1",
            str(wrong_pkg_dir),
            "--request",
            str(path),
            "--state",
            str(comp_state),
        ]
    )
    resp = json.loads(out) if out.strip().startswith("{") else {"stdout": out, "stderr": err}
    checks.ok(
        code == 2 and resp.get("status") == "rejected" and resp.get("code") == "wrong-package",
        "changed compiler package identity rejected",
        f"exit={code} resp={json.dumps(resp)[:300]}",
    )
    unchanged("wrong-package-generator")

    # V-01 effect sensitivity: change the Counter handler arithmetic and
    # replay through the same consumer path in an isolated state.
    age_src = (SAMPLES / "age-counter" / "main.at").read_text()
    alt_src = age_src.replace(".count += delta", ".count += delta + 1")
    alt_dir = root / "alt-age"
    alt_dir.mkdir()
    alt_manifest = json.loads((SAMPLES / "age-counter.json").read_text())
    alt_manifest["files"] = [{"name": "main.at", "version": 1, "path": "main.at"}]
    alt_manifest["expected_states"] = [[8, 7], [14, 5]]
    (alt_dir / "main.at").write_text(alt_src)
    alt_manifest_path = alt_dir / "sample.json"
    alt_manifest_path.write_text(json.dumps(alt_manifest, indent=2) + "\n")
    code, out, err = run(
        [
            consumer,
            "replay",
            "--tool",
            tool,
            "--gen1",
            gen1,
            "--identity",
            str(identity_path),
            "--sample",
            str(alt_manifest_path),
            "--state",
            str(root / "alt-age-state"),
        ]
    )
    checks.ok(
        code == 0 and json.loads(out).get("states") == [[8, 7], [14, 5]] if code == 0 else False,
        "handler arithmetic change moves Counter state (7+1 -> 8, 5+1 -> 14)",
        f"exit={code} stderr={err} out={out[:400]}",
    )

    # Same component name with a different event signature: old checked facts
    # cannot silently stand in for the new source.
    alt_component = component_source.replace("Direct(str, int)", "Direct(str, str)")
    alt_component = alt_component.replace(".Direct(\"x\", 1)", ".Direct(\"x\", \"y\")")
    alt_component = alt_component.replace(".SelectDay(cell.date, cell.ymd)", ".Direct(cell.date, cell.ymd)")
    alt_manifest2 = json.loads((SAMPLES / "component-selectday.json").read_text())
    alt_dir2 = root / "alt-component"
    alt_dir2.mkdir()
    (alt_dir2 / "main.at").write_text(alt_component)
    alt_manifest2["files"] = [{"name": "main.at", "version": 1, "path": "main.at"}]
    alt_manifest2_path = alt_dir2 / "sample.json"
    alt_manifest2_path.write_text(json.dumps(alt_manifest2, indent=2) + "\n")
    code, out, err = run(
        [
            consumer,
            "replay",
            "--tool",
            tool,
            "--gen1",
            gen1,
            "--identity",
            str(identity_path),
            "--sample",
            str(alt_manifest2_path),
            "--state",
            str(root / "alt-component-state"),
        ]
    )
    checks.ok(
        code == 2 and json.loads(out).get("status") == "rejected",
        "changed component signature rejects stale-shaped arguments",
        f"exit={code} stderr={err} out={out[:400]}",
    )

    # Recovery: a fixed source at the next generation is accepted, the old
    # generation is refused and the published snapshot changes.
    recovered_source = component_source.replace(".idx = ymd", ".idx = ymd + 1")
    recover_req = component_request(
        recovered_source, generation=2, request_id="recovered-generation-2"
    )
    code, resp = check_request("recovered", recover_req)
    checks.ok(
        code == 0 and resp.get("status") == "ok" and resp.get("module_generation") == 2,
        "fixed source at generation 2 accepted",
        f"exit={code} resp={json.dumps(resp)[:400]}",
    )
    checks.ok(
        result_path.exists()
        and accepted_path.exists()
        and sha256(result_path) != good_result_hash
        and json.loads(accepted_path.read_text()).get("module_generation") == 2
        and json.loads(result_path.read_text()).get("snapshot") != good_snapshot,
        "recovery publishes new generation and snapshot",
    )
    old_stale = component_request(component_source, generation=1, request_id="old-after-recover")
    code, resp = check_request("old-after-recover", old_stale)
    checks.ok(
        code == 4 and resp.get("status") == "stale" and resp.get("code") == "stale-generation",
        "old generation refused after recovery",
        f"exit={code} resp={json.dumps(resp)[:300]}",
    )
    checks.ok(
        json.loads(accepted_path.read_text()).get("module_generation") == 2
        and json.loads(result_path.read_text()).get("module_generation") == 2,
        "recovered generation remains published after stale refusal",
    )

    print(f"\n{checks.passed} passed, {len(checks.failures)} failed")
    if checks.failures:
        for label, detail in checks.failures:
            print(f"  - {label}: {detail}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
