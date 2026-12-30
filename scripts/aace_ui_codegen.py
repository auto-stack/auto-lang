"""Compile scalar AutoUI functions for an in-process Rust host on Windows x64."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import time


def _require(condition, reason):
    if not condition:
        raise ValueError(reason)


def _hash(path):
    return sha256(path.read_bytes()).hexdigest()


def _write(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def _lower(functions):
    """Return a closed scalar module and the integer domains safe for native calls."""
    _require(isinstance(functions, list) and functions, "expected at least one UI function")
    lines = []
    guards = {}
    for fn in functions:
        _require(isinstance(fn, dict), "expected UI function record")
        name, expr, arity = (fn.get(key) for key in ("name", "expr", "arity"))
        _require(isinstance(name, str) and re.fullmatch(r"ui_[a-z0-9]+", name),
                 f"invalid UI function name {name!r}")
        _require(name not in guards, f"duplicate UI function {name}")
        _require(type(arity) is int and arity in (0, 1) and isinstance(expr, str),
                 f"invalid UI signature for {name}")
        # The scalar native ABI terminates the process on arithmetic overflow.
        # Reject out-of-domain inputs before crossing that ABI. All result
        # arithmetic is performed by the emitted function.
        guard = None
        if arity and re.fullmatch(r"1 *- *x", expr):
            guard = "x < -2147483646"
            body = "1 - x"
        else:
            match = re.fullmatch(r"(?:x *([+-]) *)?(0|[1-9][0-9]{0,9})", expr)
            _require(match and (arity or not match[1]), f"unsupported UI expression for {name}")
            op, value = match[1], int(match[2])
            _require(value <= 2147483647, f"i32 literal out of range in {name}")
            if op and value:
                guard = f"x > {2147483647-value}" if op == "+" else f"x < {-2147483648+value}"
            body = f"x {op} {value}" if op else str(value)
        guards[name] = guard
        params = "x int" if arity else ""
        lines.append(f"fn {name}({params}) int {{ return {body} }}")
    # The SDK build command requires a process entry. It is never linked into
    # the UI host. The state functions have no dependency on the entry.
    lines.append("fn main() int { return 0 }")
    return "\n".join(lines) + "\n", guards


def _run(out, step, argv):
    env = dict(os.environ, CARGO_NET_OFFLINE="true", TEMP=str(out), TMP=str(out))
    start = time.perf_counter()
    args = list(map(str, argv))
    process = subprocess.run(args, cwd=out, capture_output=True, env=env, timeout=120)
    _write(out / f"{step}.command.json", dict(argv=args, exit_code=process.returncode,
           elapsed_ms=round(1000 * (time.perf_counter() - start), 2)))
    (out / f"{step}.stderr").write_bytes(process.stderr)
    (out / f"{step}.stdout").write_bytes(process.stdout)
    if process.returncode:
        detail = (process.stderr or process.stdout).decode("utf-8", "replace")
        raise RuntimeError(f"{step} exited {process.returncode}: {detail[:1600]}")
    return process.stdout


def _native(out, cli_call, functions, guards):
    # Both commands consume the same main.at. The checked HIR is authoritative
    # for declaration IDs. Never rely on COFF unit order or a fixed owner hash.
    report, check = cli_call("check")
    hir = (check / "check-report.txt").read_bytes()
    _require(sha256(hir).hexdigest() == report["hir_sha256"], "checked HIR digest mismatch")
    pairs = re.findall(r'(?m)^ +function (d[0-9]+) s[0-9]+ \{ name: "([a-z0-9_]+)";',
                       hir.decode("utf-8"))
    ids = {name: symbol for symbol, name in pairs}
    _require(set(ids) == set(guards) | {"main"} and len(ids) == len(pairs),
             "unexpected declarations in checked HIR")
    report, work = cli_call("build", "--out", out / "sdk-entry.exe")
    _require(_hash(work / "s.abc") == report["abc_sha256"], "AAC output digest mismatch")
    objects = {}
    for path in (work / "link-objs").glob("*.o"):
        obj = re.fullmatch(r"[0-9]+-ac8_([0-9a-f]{16})_(d[0-9]+)\.o", path.name)
        if obj and obj[2] != ids["main"]:
            symbol = f"ac8.{obj[1]}.{obj[2]}"
            data = path.read_bytes()
            _require(data.startswith(b"\x64\x86") and symbol.encode() + b"\0" in data
                     and obj[2] not in objects, f"unexpected COFF unit {path.name}")
            objects[obj[2]] = (path, symbol)
    _require(set(objects) == set(ids.values()) - {ids["main"]}, "missing or extra AAC units")
    sysroot = _run(out, "sysroot", ["rustc", "--print", "sysroot"]).decode().strip()
    lld = Path(sysroot) / "lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe"
    lib = out / "ui.lib"
    _run(out, "archive", [lld, "-flavor", "link", "/lib", "/nologo", "/machine:x64",
                          "/out:ui.lib", *(path for path, _ in objects.values())])
    bindings, units = [], {}
    for fn in functions:
        name = fn["name"]
        obj, symbol = objects[ids[name]]
        units[name] = dict(symbol=symbol, path=str(obj.relative_to(out)), sha256=_hash(obj))
        params, args = ("x: i32", "x") if fn["arity"] else ("", "")
        guard = guards[name]
        bindings.append(f"pub fn {name}({params}) -> Result<i32, String> {{")
        if guard:
            bindings.append(f'    if {guard} {{ return Err("Overflow".to_string()); }}')
        bindings.extend([
            '    unsafe extern "C" {',
            f'        #[link_name = "{symbol}"] fn invoke({params}) -> i32;',
            '    }',
            '    // SAFETY: this COFF unit implements the checked Windows x64 i32 ABI.',
            f'    Ok(unsafe {{ invoke({args}) }})',
            '}',
        ])
    _write(out / "symbols.json", units)
    return "\n".join(bindings) + "\n", lib


def _rust(out, cli_call, functions):
    project = out / "rust"
    report, _ = cli_call("emit-rust", "--out-dir", project)
    manifest = json.loads((project / "aa2r.manifest.json").read_bytes())
    _require(manifest["emitter"] == "aa2r-pure-auto/1" and manifest["offline_zero_external_deps"]
             and manifest["input_hir_sha256"] == report["hir_sha256"], "invalid AA2R manifest")
    members = {entry["path"]: entry["sha256"] for entry in manifest["files"]}
    _require(set(members) == {"src/main.rs", "src/aa2r_rt.rs", "Cargo.toml"}
             and all(_hash(project / path) == digest for path, digest in members.items()),
             "invalid AA2R project members")
    main = (project / "src/main.rs").read_text(encoding="utf-8")
    runtime = (project / "src/aa2r_rt.rs").read_text(encoding="utf-8")
    # Embed the SDK's emitted Rust inside the host module. Only the crate root
    # and CLI entry change. The original emitted files stay intact for audit.
    _, sep, body = main.partition("pub mod aa2r_rt;")
    body, entry, _ = body.partition("\nfn main()")
    _require(sep and entry, "unexpected AA2R crate layout")
    parts = ["#[allow(unused_mut, unused_variables, dead_code)]", "mod emitted {",
             "mod aa2r_rt {", runtime, "}", body.replace("crate::aa2r_rt::", "aa2r_rt::"), "}"]
    for fn in functions:
        name = fn["name"]
        params, args = ("x: i32", "x") if fn["arity"] else ("", "")
        _require(f"pub fn {name}(" in body, f"missing emitted function {name}")
        parts.extend([f"pub fn {name}({params}) -> Result<i32, String> {{",
                      f"    emitted::{name}({args}).map_err(|trap| trap.name().to_string())", "}"])
    return "\n".join(parts) + "\n", None


def compile_functions(functions: list[dict], backend: str, cli: Path, sdk: Path,
                      out: Path) -> tuple[str, Path | None]:
    """Return the Rust module body and, for AAC, a COFF library for -Clink-arg."""
    _require(backend in ("aac", "aa2r"), f"unsupported UI backend {backend}")
    source, guards = _lower(functions)
    cli, sdk, out = cli.resolve(strict=True), sdk.resolve(strict=True), out.resolve()
    out.mkdir(parents=True)
    src = out / "src"
    src.mkdir()
    (src / "main.at").write_bytes(source.encode())
    _write(out / "functions.json", functions)
    commands = {}
    sdk_digest = json.loads((sdk / "sdk-manifest.json").read_bytes())["sdk_digest"]

    def cli_call(command, *extra):
        cache = out / f"cache-{command}"
        raw = _run(out, command, [cli, "--ace-impl=auto", "--sdk-root", sdk, "--cache-dir", cache,
                   "--race-cache-dir", out / "race-cache", command, "--project", src, *extra])
        receipt = json.loads(raw)
        _require(receipt["ok"] and receipt["command"] == command and receipt["ace_impl"] == "auto"
                 and receipt["origin"] == "cli_flag" and receipt["sdk_digest"] == sdk_digest
                 and receipt["target_triple"] == "x86_64-pc-windows-msvc"
                 and receipt["race_invocations"] == receipt["project_rs_invocations"] == 0
                 and receipt["aace_invocations"] == (1 if command == "check" else 2),
                 f"invalid AACE receipt for {command}")
        _require((src / "main.at").read_bytes() == source.encode(), "input changed during compilation")
        commands[command] = receipt
        cache_root = Path(receipt["cache_dir"]).resolve()
        _require(cache_root.is_relative_to(cache.resolve()), "unexpected cache location")
        work, = [path for path in cache_root.glob("m8cli_*") if path.is_dir()]
        return receipt, work

    if backend == "aac":
        rust, library = _native(out, cli_call, functions, guards)
    else:
        rust, library = _rust(out, cli_call, functions)
    (out / "backend.rs").write_bytes(rust.encode())
    _write(out / "codegen.json", dict(backend=backend, cli_sha256=_hash(cli), commands=commands,
           source_sha256=_hash(src / "main.at"), rust_sha256=_hash(out / "backend.rs"),
           library_sha256=_hash(library) if library else None))
    return rust, library
