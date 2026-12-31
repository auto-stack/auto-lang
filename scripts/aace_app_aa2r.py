"""Compile a scalar application unit to an embedded AA2R Rust module body."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import time

from m8_b4_safety_amp_verify import project_aac_hir_to_aa2r


def _digest(path: Path) -> str:
    return sha256(path.read_bytes()).hexdigest()


def _run(out: Path, step: str, argv: list[Path | str], **settings: str) -> None:
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("AAC1047_", "AAC1055_"))}
    settings.update(A2X_RT_BUDGET="2000000000000", TEMP=str(out), TMP=str(out),
                    CARGO_NET_OFFLINE="true")
    args = [str(a) for a in argv]
    start = time.perf_counter()
    result = subprocess.run(args, cwd=out, env={**env, **settings}, timeout=600,
                            stdin=subprocess.DEVNULL, capture_output=True)
    receipt = dict(argv=args, settings=settings, exit_code=result.returncode,
                   elapsed_s=round(time.perf_counter() - start, 4))
    (out / f"{step}.json").write_text(json.dumps(receipt, indent=2), encoding="utf-8")
    (out / f"{step}.stdout").write_bytes(result.stdout)
    (out / f"{step}.stderr").write_bytes(result.stderr)
    if result.returncode:
        detail = (result.stderr or result.stdout).decode("utf-8", "replace")
        raise RuntimeError(f"{step} failed ({result.returncode}): {detail[:1600]}")


def _module(project: Path, hir: Path, names: dict[str, int]) -> str:
    manifest = json.loads((project / "aa2r.manifest.json").read_bytes())
    members = {item["path"]: item["sha256"] for item in manifest["files"]}
    if not (manifest["schema"] == "aa2r.project-manifest/1"
            and manifest["emitter"] == "aa2r-pure-auto/1"
            and manifest["offline_zero_external_deps"] is True
            and manifest["input_hir_sha256"] == _digest(hir)
            and manifest["modules"] == 1 and len(manifest["files"]) == 3
            and set(members) == {"Cargo.toml", "src/main.rs", "src/aa2r_rt.rs"}
            and all(_digest(project / name) == h for name, h in members.items())):
        raise ValueError("AA2R emitted an unexpected module or digest")
    main = (project / "src/main.rs").read_text(encoding="utf-8")
    runtime = (project / "src/aa2r_rt.rs").read_text(encoding="utf-8")
    _, separator, body = main.partition("pub mod aa2r_rt;")
    body, entry, _ = body.partition("\nfn main()")
    if not separator or not entry:
        raise ValueError("unexpected AA2R crate layout")
    # Bind only the reserved stub. Preserve every application function,
    # ordinary in-unit call, checked operation and trap from AA2R.
    stub = ("pub fn ahost(mut op: i32, mut x: i32, mut y: i32, mut z: i32) "
            "-> Result<i32, crate::aa2r_rt::Aa2rTrap> {\n    return Ok(0i32);\n}")
    if not body.lstrip().startswith(stub) or body.count("pub fn ahost(") != 1:
        raise ValueError("expected the reserved ahost(op, x, y, z) stub")
    body = body.replace(stub, stub.replace("0i32", "super::super::host(op, x, y, z)"), 1)
    parts = ["#[allow(unused_assignments, unused_mut, unused_variables, unused_parens, "
             "dead_code, unreachable_code)]", "mod emitted {", "mod aa2r_rt {", runtime, "}",
             body.replace("crate::", "self::"), "}"]
    signatures = dict(re.findall(
        r"(?m)^pub fn (\w+)\(([^)]*)\) -> Result<i32, crate::aa2r_rt::Aa2rTrap> \{", body))
    for name, arity in names.items():
        if name not in signatures:
            raise ValueError(f"missing i32 AA2R export {name}")
        params = signatures[name].split(", ") if signatures[name] else []
        if len(params) != arity or any(not re.fullmatch(r"mut \w+: i32", p) for p in params):
            raise ValueError(f"wrong AA2R parameter signature for {name}")
        args = [f"arg{i}" for i in range(arity)]
        decl = ", ".join(f"{arg}: i32" for arg in args)
        parts.extend([f"pub fn {name}({decl}) -> i32 {{",
                      f'    emitted::{name}({", ".join(args)}).expect("AA2R trap in {name}")',
                      "}"])
    return "\n".join(parts) + "\n"


def emit_aa2r(sdk: Path, src: Path, out: Path, names: dict[str, int]) -> str:
    """Return the content of mod abcN, whose parent supplies fn host(i32,...)."""
    if not isinstance(names, dict) or any(
            not isinstance(name, str) or not re.fullmatch(r"[a-zA-Z_][a-zA-Z_0-9]*", name)
            or name in {"ahost", "aa2r_user_main"} or type(arity) is not int or arity < 0
            for name, arity in names.items()):
        raise ValueError("invalid application export signature")
    sdk, src, out = sdk.resolve(strict=True), src.resolve(strict=True), out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    raw, hir, project = out / "main.hir", out / "aa2r.hir", out / "rust"
    if any(p.exists() for p in (raw, hir, project)):
        raise FileExistsError(f"AA2R output already exists in {out}")
    info = json.loads((sdk / "sdk-manifest.json").read_bytes())
    aac = sdk / info["tools"]["aac"]["rel_path"]
    aa2r = sdk / info["tools"]["aa2r"]["rel_path"]
    tools = {"aac": _digest(aac), "aa2r": _digest(aa2r)}
    if any(info["tools"][key]["sha256"] != digest for key, digest in tools.items()):
        raise ValueError("AAC or AA2R does not match SDK manifest")
    source_hash = _digest(src)
    sys_target = "Windows" if os.name == "nt" else "Linux"
    _run(out, "aac", [aac], AAC1047_INPUT=src.as_posix(), AAC1047_HIR="1",
         AAC1047_OUTPUT=raw.as_posix(), AAC1047_SYS_TARGET=sys_target,
         AAC1047_STEPS="200000000", AAC1047_TYPED="1")
    if _digest(src) != source_hash:
        raise ValueError("input source changed during AAC compilation")
    hir.write_bytes(project_aac_hir_to_aa2r(raw.read_text(encoding="utf-8")).encode())
    _run(out, "aa2r", [aa2r, "emit", hir.as_posix(), project.as_posix()])
    fragment = _module(project, hir, names)
    (out / "backend.rs").write_bytes(fragment.encode())
    report = dict(backend="aa2r", sdk_digest=info["sdk_digest"], tools=tools, exports=names,
                  source_sha256=source_hash, aac_hir_sha256=_digest(raw),
                  aa2r_hir_sha256=_digest(hir), module_sha256=_digest(out / "backend.rs"))
    (out / "codegen.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    return fragment
