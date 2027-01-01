"""Build one checked scalar AutoUI partition as an offline native static library (COFF or ELF)."""
import json
import os
from pathlib import Path
import re
import struct
import subprocess

from aace_ui_codegen import _hash, _require, _run, _write
from m8_b4_safety_amp_verify import _aq01_body_hash, blake3_hash
from m8_sdk_package import ELF_MACHINE_AARCH64, TARGET_TRIPLE, WINDOWS_TARGET, native_target, validate_sdk_dir


def _compile(compiler, src, out, package, mode):
    report = out / f"{mode}.txt"
    sys_target = "Windows" if os.name == "nt" else "Linux"
    env = dict(A2X_RT_BUDGET="2000000000000",
               AAC1047_STEPS="200000000", AAC1047_SYS_TARGET=sys_target, AAC1047_TYPED="1",
               AAC1047_PROJECT=src.parent.as_posix(), AAC1047_INVENTORY=src.stem,
               AAC1047_PACKAGE=package, AAC1047_HIR=mode, AAC1047_OUTPUT=report.as_posix())
    if "SystemRoot" in os.environ:
        env["SystemRoot"] = os.environ["SystemRoot"]
    if mode == "mir":
        env["AAC1055_ABC"] = (out / "app.abc").as_posix()
    p = subprocess.run([compiler], cwd=out, env=env, capture_output=True, timeout=300)
    _write(out / f"{mode}.command.json", dict(compiler=str(compiler), env=env,
                                             exit_code=p.returncode))
    (out / f"{mode}.stdout").write_bytes(p.stdout)
    (out / f"{mode}.stderr").write_bytes(p.stderr)
    text = report.read_text(encoding="utf-8") if report.is_file() else ""
    if p.returncode or p.stdout.strip() not in (b"", b"value:0") or not text or text.startswith("ERROR"):
        msg = (p.stderr or p.stdout).decode("utf-8", "replace")
        raise RuntimeError(f"AAC {mode} exited {p.returncode}: {text[:500]} {msg[:500]}")
    return text


def _checked_ids(hir, owner, names):
    """Check every ABI boundary against AAC's typed HIR before emitting unsafe calls."""
    _require(f' path: "{owner}"\n' in hir, "wrong AAC module")
    types = dict(re.findall(r"(?m)^ +type (t\d+) (i32|bool) \{\}$", hir))
    sigs = {sig: ([types.get(arg) for arg in json.loads(params)], types.get(ret))
            for sig, params, ret in re.findall(
                r'(?m)^ +type (s\d+) function \{ params: (\[[^\]]*\]); result: "(t\d+)" \}$', hir)}
    ids, seen = {}, set()
    for did, sig, name in re.findall(r'(?m)^ +function (d\d+) (s\d+) \{ name: "(\w+)";', hir):
        _require(name not in ids and did not in seen, f"duplicate AAC declaration: {name}")
        seen.add(did)
        ids[name] = did
        args, result = sigs.get(sig, (None, None))
        _require(args is not None and result == "i32", f"invalid AAC signature: {name}")
        if name == "abit":
            _require(args == ["bool"], "invalid AAC signature: abit")
        else:
            # Additional au* declarations can be typed import veneers, local to this partition.
            arity = {"ahost": 4, "main": 0}.get(name, names.get(name, len(args)))
            _require((name in {"ahost", "main"} or re.fullmatch(r"au[0-9]+", name))
                     and len(args) == arity and all(a == "i32" for a in args),
                     f"invalid AAC signature: {name}")
    missing = {"ahost", "abit", "main", *names} - ids.keys()
    _require(not missing, f"missing AAC declarations: {sorted(missing)}")
    # Discard only the reserved return-zero stubs. Neither may hide user logic.
    for name in ("ahost", "main"):
        body = hir.partition(f'owner: "{ids[name]}";')[2].partition("\n body ")[0]
        _require(re.search(
            r' entry: "(k\d+)"\n locals \{\n(?: local .*\n)* \}\n expressions \{\n'
            r' expr (e\d+) constant \{ type: "t\d+"; value: 0i32 \}\n \}\n blocks \{\n'
            r' block \1 \{ return\(value: "\2"\) \{\} \}\n \}\n \}', body),
            f"expected reserved AAC stub: {name}")
    return ids


def _objects(bridge, manifest, out, owner, target):
    """Send a scalar ABC to the SDK worker using the same AQ01 protocol as m8-aace-cli."""
    abc = (out / "app.abc").read_bytes()
    _require(len(abc) >= 8 and abc[:4] == b"AVAD", "invalid AAC bytecode")
    schema = {1: "auto.mir.av-probe/1", 2: "auto.mir.av-data/1"}.get(
        int.from_bytes(abc[6:8], "little"))
    _require(schema, "unsupported AAC scalar profile")
    digest = blake3_hash(abc)
    inputs = {"source": list(digest)}
    for key, value in (("grammar", manifest["frontend_digest"]),
                       ("passes", manifest["tools"]["aac"]["sha256"]),
                       ("stdlib", manifest["stdlib_digest"]),
                       ("dependencies", manifest["sdk_digest"])):
        inputs[key] = list(blake3_hash(value.encode()))
    abi = "msvc-x64/priv-i32-bool-v1" if target == WINDOWS_TARGET else "aapcs64/priv-i32-bool-v1"
    req = dict(id=list(digest[:16]), mode="native_objects", owner=owner, mir_schema=schema,
               domains=dict(build=target, host=target, target=target,
                            abi=abi, execution="native-object"),
               inputs=inputs, options=dict(remaining_ms=120000,
                                            lang_nonce=int.from_bytes(digest[:8], "little") | 1),
               capabilities=[], globals=[], initializers=[])
    meta = json.dumps(req, separators=(",", ":")).encode()
    checksum = _aq01_body_hash(meta, abc)
    frame = b"AQ01" + struct.pack("<II", len(meta), len(abc)) + checksum + meta + abc
    (out / "request.json").write_bytes(meta)
    p = subprocess.run([bridge, "--worker"], cwd=out, input=frame, capture_output=True, timeout=150)
    (out / "bridge.stderr").write_bytes(p.stderr)
    if p.returncode:
        raise RuntimeError(f"AAC bridge exited {p.returncode}: {p.stderr[:500]!r}")
    data = p.stdout
    _require(len(data) >= 44 and data[:4] == b"AR01", "invalid AAC bridge response")
    m, n = struct.unpack_from("<II", data, 4)
    meta, payload = data[44:44+m], data[44+m:]
    _require(len(data) == 44 + m + n and data[12:44] == _aq01_body_hash(meta, payload),
             "corrupt AAC bridge response")
    (out / "response.json").write_bytes(meta)
    reply = json.loads(meta)
    _require(reply["id"] == req["id"] and reply["request_hash"] == list(checksum),
             "wrong AAC bridge response")
    result = reply["outcome"]
    if result["status"] != "objects":
        raise RuntimeError(f"AAC bridge rejected bytecode: {result}")
    _require(result["runtime"] == "none", "expected freestanding AAC units")
    offset, units, helpers = 0, {}, {}
    for unit in [*result["units"], result["wrapper"]]:
        end = offset + unit["len"]
        obj = payload[offset:end]
        if target == WINDOWS_TARGET:
            valid_obj = obj.startswith(b"\x64\x86")
        else:
            valid_obj = (len(obj) >= 20 and obj.startswith(b"\x7fELF") and obj[4] == 2
                         and struct.unpack_from("<H", obj, 18)[0] == ELF_MACHINE_AARCH64)
        _require(offset < end <= len(payload) and list(blake3_hash(obj)) == unit["hash"]
                 and valid_obj, f"invalid native object for {target}")
        offset = end
        if unit is result["wrapper"]:
            continue
        symbol = unit["symbol"]
        if target != WINDOWS_TARGET and symbol == "_start":
            continue
        if target != WINDOWS_TARGET and symbol in ("mn_typed_trap", "mn_lang_exit_report"):
            _require(symbol not in helpers and symbol.encode() + b"\0" in obj,
                     f"unexpected native helper symbol: {symbol}")
            helpers[symbol] = obj
            continue
        match = re.fullmatch(r"ac8\.[0-9a-f]{16}\.(d\d+)", symbol)
        _require(match and match[1] not in units and symbol.encode() + b"\0" in obj,
                 f"unexpected native symbol: {symbol}")
        units[match[1]] = symbol, obj
    _require(offset == len(payload), "trailing object payload")
    return units, helpers


def _rust(names, symbols):
    lines = [f'#[unsafe(export_name = "{symbols["ahost"]}")]',
             'pub extern "C" fn ahost(op: i32, x: i32, y: i32, z: i32) -> i32 {',
             '    super::host(op, x, y, z)', '}']
    for name, count in names.items():
        args = [f"a{i}" for i in range(count)]
        params = ", ".join(f"{arg}: i32" for arg in args)
        lines.extend([f"pub fn {name}({params}) -> i32 {{",
                      '    unsafe extern "C" {',
                      f'        #[link_name = "{symbols[name]}"] fn invoke({params}) -> i32;',
                      '    }',
                      '    // SAFETY: AAC checked all parameters and the result as Windows x64 i32.',
                      f'    unsafe {{ invoke({", ".join(args)}) }}', '}'])
    return "\n".join(lines) + "\n"


def emit_aac(sdk: Path, src: Path, out: Path, names: dict[str, int], *, namespace: str = "ui") -> tuple[str, Path]:
    """Return a Rust module body calling super::host and its static library for -Clink-arg."""
    _require(isinstance(names, dict) and names and all(
        isinstance(name, str) and re.fullmatch(r"au[0-9]+", name)
        and type(arity) is int and arity >= 0 for name, arity in names.items()),
        "invalid AAC exports")
    _require(isinstance(namespace, str) and bool(re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", namespace)),
             f"invalid AAC namespace: {namespace!r}")
    src, out = src.resolve(strict=True), out.resolve()
    _require(src.name == "main.at", "AAC partition must be a main.at file")
    target = native_target()
    verified = validate_sdk_dir(sdk, target)
    _require(verified["valid"], f'invalid AAC SDK: {verified["errors"]}')
    sdk = sdk.resolve()
    manifest = json.loads((sdk / "sdk-manifest.json").read_bytes())
    compiler = sdk / manifest["tools"]["aac"]["rel_path"]
    bridge = sdk / manifest["tools"]["ace_aac_bridge"]["rel_path"]
    out.mkdir(parents=True, exist_ok=True)
    if any((out / filename).exists() for filename in ("hir.txt", "mir.txt", "app.abc", "objects")):
        raise FileExistsError(f"AAC output already exists in {out}")
    objdir = out / "objects"
    objdir.mkdir()
    # Distinct partitions all declare ahost and abit at the same source offsets.
    # Give each a stable, disjoint module owner before the bridge computes symbols.
    package = namespace + min(names)
    owner = package + ".main"
    digest = _hash(src)
    hir = _compile(compiler, src, out, package, "hir")
    ids = _checked_ids(hir, owner, names)
    _require(_hash(src) == digest, "source changed during AAC checking")
    report = _compile(compiler, src, out, package, "mir")
    abc = out / "app.abc"
    _require(abc.is_file() and report.strip() == f"MIR aac.base-mir/1 {abc.stat().st_size}",
             f"invalid AAC MIR report: {report[:200]}")
    _require(_hash(src) == digest, "source changed during AAC compilation")
    objects, _helpers = _objects(bridge, manifest, out, owner, target)
    _require(objects.keys() == set(ids.values()), "native objects and AAC declarations differ")
    symbols = {name: objects[did][0] for name, did in ids.items()}
    _write(out / "symbols.json", symbols)
    members = []
    for name, did in ids.items():
        if name in ("ahost", "main"):
            continue
        obj = objdir / f"{did}.o"
        obj.write_bytes(objects[did][1])
        members.append(obj.relative_to(out).as_posix())
    # Response files avoid command-line limits for large partitions.
    (out / "members.rsp").write_text("\n".join(members) + "\n", encoding="ascii")
    if target == WINDOWS_TARGET:
        sysroot = _run(out, "sysroot", ["rustc", "--print", "sysroot"]).decode().strip()
        lld = Path(sysroot) / "lib/rustlib" / WINDOWS_TARGET / "bin/rust-lld.exe"
        lib = out / f"{package}.lib"
        _run(out, "archive", [lld, "-flavor", "link", "/lib", "/nologo", "/machine:x64",
                              f"/out:{lib.name}", "@members.rsp"])
    else:
        lib = out / f"lib{package}.a"
        _run(out, "archive", ["ar", "rcs", lib.name, "@members.rsp"])
    body = _rust(names, symbols)
    (out / "backend.rs").write_bytes(body.encode())
    _write(out / "codegen.json", dict(owner=owner, exports=names, source_sha256=digest,
           sdk_digest=verified["sdk_digest"], hir_sha256=_hash(out / "hir.txt"),
           abc_sha256=_hash(out / "app.abc"), rust_sha256=_hash(out / "backend.rs"),
           library_sha256=_hash(lib)))
    return body, lib
