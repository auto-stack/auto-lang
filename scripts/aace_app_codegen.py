"""Generate the application boundary for three instruction targets."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import re
from pathlib import Path
import subprocess

from aace_app_ir import UNARY_MATH, partition
from aace_ui import require, digest, write_json

TY = dict(str="String", int="i32", bool="bool", float="f64")
TY.update({"List<str>": "Vec<String>", "List<int>": "Vec<i32>"})


def encode(ty, x):
    if ty == "List<str>":
        return f"heap(|a| {{ let rows = {x}.into_iter().map(|v| a.put_s(v)).collect(); a.put_list(rows) }})"
    if ty == "List<int>":
        return f"heap(|a| a.put_list({x}))"
    if ty == "records":
        return f"record_encode({x})"
    return dict(int=x, bool=x + " as i32", str=f"heap(|a| a.put_s({x}))",
                float=f"heap(|a| a.put_f({x}))")[ty]


def decode(ty, x):
    if ty == "List<str>":
        return f"heap(|a| a.list({x}).iter().map(|&v| a.s(v).to_owned()).collect())"
    if ty == "List<int>":
        return f"heap(|a| a.list({x}).to_vec())"
    if ty == "records":
        return f"record_decode({x})"
    return dict(int=x, bool=x + " != 0", str=f"heap(|a| a.s({x}).to_owned())",
                float=f"heap(|a| a.f({x}))")[ty]


def bindings(p, groups, backend, sources=None):
    lines = [Path(__file__).with_name("aace_app_host.rs").read_text(encoding="utf8")]
    quote = lambda s: json.dumps(s, ensure_ascii=False)
    lines.append("static STRINGS: &[&str] = &[" + ",".join(map(quote, p.strings)) + "];")
    lines.append("static STRINGS_META: &[i32] = &[" + ",".join(
        str(len(s) if s.isascii() else -len(s)) for s in p.strings) + "];")
    ascii_ids = [p.strings.get(chr(n)) for n in range(128)]
    lines.append("static ASCII_KEYS: [i32; 128] = [" + ",".join(
        str(-v) if v is not None else "1" for v in ascii_ids) + "];")
    # Only imports need dispatch arms. Direct calls and the public API
    # remain typed calls to their original owner.
    imports = None if sources is None else {
        int(op)-1000 for src in sources for op in re.findall(r"ahost\((\d+),", src)
        if int(op) >= 1000
    }
    lines.append("static FLOATS: &[f64] = &[" + ",".join(p.floats) + "];")
    if getattr(p, "extra_host", None):
        lines.append(p.extra_host)
    lines.append("fn host(op:i32,x:i32,y:i32,z:i32) -> i32 {")
    # Keep unused libm entry points out of releases that only use arithmetic.
    for name, op in UNARY_MATH.items():
        if sources is None or any(f"ahost({op}," in src for src in sources):
            method = name.split(".")[1]
            lines.append(f"""if op == {op} {{ return heap(|a| {{
                if a.failed {{ return 0; }}
                a.put_f(a.f(x).{method}())
            }}); }}""")
    if sources is None or any("ahost(16," in src for src in sources):
        lines.append("""if op == 16 { return heap(|a| {
            if !a.failed { clipboard_set(a.s(x)); } 0
        }); }""")
    if getattr(p, "extra_host", None):
        lines.append("""if op < 1000 { return heap(|a| {
            if a.failed && op != 51 { return 0; }
            extra_host(a,op,x,y,z).unwrap_or_else(|| a.apply(op,x,y,z))
        }); }""")
    else:
        lines.append("if op < 1000 { return heap(|a| a.apply(op,x,y,z)); }")
    lines.append("match op - 1000 {")
    exported, handlers = [], []
    initializer = None
    for unit, group in enumerate(groups):
        for local, i in enumerate(group):
            f = p.functions[i]
            require(len(f.params) <= 11, "too many arguments")
            def call(xs):
                params = ", ".join(xs)
                if backend == "aav":
                    return f"vm::run_abc({unit},{local+2},&[{params}])"
                return f"abc{unit}::{f.symbol}({params})"
            if imports is None or i in imports:
                args = ["x", "y", "z"] + [f"more[{j}]" for j in range(8)]
                read = "let more = heap(|a| a.more); " if len(f.params) > 3 else ""
                lines.append(f"{i} => {{ {read}{call(args[:len(f.params)])} }},")
            params = ", ".join(f"x{j}:{TY[t]}" for j, (_, t) in enumerate(f.params))
            args = [encode(t, f"x{j}") for j, (_, t) in enumerate(f.params)]
            if f.initializer:
                initializer = call([])
            elif f.handler:
                value = "(" + ", ".join(f"x{k}" for k in range(len(args))) + ")" if args else ""
                expr = call(args)
                # Keep the bound model unchanged during incomplete numeric edits.
                if f.input_field and f.params[0][1] != "str":
                    ty = TY[f.params[0][1]]
                    finite = "if !x0.is_finite() { return false; }" if ty == "f64" else ""
                    expr = (f"{{ let Ok(x0) = x0.parse::<{ty}>() else {{ return false; }}; "
                            f"{finite} {expr} }}")
                handlers.append(f"AppMsg::{f.name}{value} => {expr},")
            elif not any(ty.startswith("List<") for _, ty in f.params):
                # Mutating collection helpers share handles for one invocation.
                # Do not expose a by-value Rust wrapper that loses those writes.
                exported.append(f"pub fn {f.name}({params}) -> {TY[f.result]} {{\n"
                                f"invoke(|| {{ let v = {call(args)}; if heap(|a| a.failed) {{ return Default::default(); }} {decode(f.result, 'v')} }})\n}}")
    for name, types in getattr(p, "unhandled", {}).items():
        handlers.append(f"AppMsg::{name}{'(..)' if types else ''} => return false,")
    lines.append('_ => unreachable!("bad link {op}") } }')
    lines.extend(exported)
    if initializer:
        action = "".join(handlers) + (" AppMsg::__NoAction => true " if p.no_action else "")
        lines.append("impl App { fn handle(&mut self, msg: AppMsg) -> bool { match msg {"
                     + action + "} } fn __init_fields(&mut self) -> bool { invoke(|| {")
    else:
        lines.append("impl App { fn handle(&mut self, msg: AppMsg) -> bool { invoke(|| {")
        if p.no_action:
            handlers.append("AppMsg::__NoAction => return true,")
    initial = [encode(ty, f"self.{field}.clone()") for field, (ty, _) in p.fields.items()]
    lines.append("let fields = vec![" + ", ".join(initial) + "];")
    lines.append("heap(|a| a.model = fields);")
    if initializer:
        lines.append(initializer + ";")
    else:
        lines.append("match msg {" + "\n".join(handlers) + "};")
    lines.append("if heap(|a| a.failed) { return false; }")
    lines.append("let fields = heap(|a| std::mem::take(&mut a.model));")
    for field, (ty, i) in p.fields.items():
        lines.append(f"self.{field} = {decode(ty, f'fields[{i}]')};")
    lines.append("true }) } }")
    return "\n".join(lines)


def vm_source(vm_src, modules):
    from aace_abc_host import emit_vm
    return "mod vm {\n" + emit_vm(vm_src, modules, host_entries=(0,)) + """
fn host_call(_:usize, entry:i32, args:&[i32]) -> Option<i32> {
    if entry == 0 {
        Some(super::host(args[0], args[1], args[2], args[3]))
    } else { None }
}
}
"""


def compile_vm(sdk, src, folder, aac_path=None):
    abc = folder / "main.abc"
    report = folder / "mir"
    if aac_path is None:
        manifest = json.loads((sdk / "sdk-manifest.json").read_bytes())
        aac_path = sdk / manifest["tools"]["aac"]["rel_path"]
    sys_target = "Windows" if os.name == "nt" else "Linux"
    clean = {k: v for k, v in os.environ.items() if not k.startswith(("AAC1047_", "AAC1055_"))}
    env = dict(clean, AAC1047_INPUT=src.as_posix(), AAC1047_HIR="mir",
               AAC1047_OUTPUT=report.as_posix(), AAC1047_SYS_TARGET=sys_target,
               AAC1047_STEPS="200000000", AAC1047_TYPED="1", AAC1055_ABC=abc.as_posix(),
               A2X_RT_BUDGET="2000000000000")
    run = subprocess.run([aac_path], cwd=folder, capture_output=True,
                         timeout=120, env=env, check=True)
    result = report.read_bytes().strip() if report.is_file() else b""
    require(run.stdout.strip() in (b"", b"value:0") and abc.is_file() and
            result == f"MIR aac.base-mir/1 {abc.stat().st_size}".encode(),
            f"AAV compilation failed in {folder}: {run.stdout[:240]} {result[:300]}")
    return abc


def archive(folder, libs):
    from aace_ui_codegen import _run
    if os.name == "nt":
        root = _run(folder, "sysroot", ["rustc", "--print", "sysroot"]).decode().strip()
        lld = Path(root) / "lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe"
        library = folder / "app.lib"
        _run(folder, "archive", [lld, "-flavor", "link", "/lib", "/nologo", "/machine:x64",
                                 f"/out:{library}", *libs])
        return library
    library = folder / "libapp.a"
    if library.exists():
        library.unlink()
    mri_lines = [f"CREATE {library.as_posix()}"]
    for lib in libs:
        mri_lines.append(f"ADDLIB {Path(lib).resolve().as_posix()}")
    mri_lines.extend(["SAVE", "END", ""])
    proc = subprocess.run(["ar", "-M"], cwd=folder, input="\n".join(mri_lines).encode("utf-8"),
                          capture_output=True, timeout=120)
    require(proc.returncode == 0 and library.is_file() and library.stat().st_size > 0,
            f"ar -M failed ({proc.returncode}): {proc.stderr.decode('utf-8', 'replace')[:400]}")
    return library


def compile_app(p, backend, sdk, out, vm_src=None, jobs=3, *, namespace="ui", emit_trap=True):
    require(backend in ("aav", "aac", "aa2r"), "invalid AACE backend")
    manifest = json.loads((sdk / "sdk-manifest.json").read_bytes())
    aac_path = sdk / manifest["tools"]["aac"]["rel_path"]
    require(digest(aac_path) == manifest["tools"]["aac"]["sha256"],
            "compiler differs from SDK manifest")
    out.mkdir(parents=True)
    groups, sources = zip(*partition(p))

    def compile_unit(idx):
        group = groups[idx]
        names = {p.functions[i].symbol: len(p.functions[i].params) for i in group}
        unit = out / f"u{idx}"
        unit.mkdir()
        src = unit / "main.at"
        src.write_bytes(sources[idx].encode())
        if backend == "aav":
            rust, obj = "", compile_vm(sdk, src, unit, aac_path=aac_path)
        elif backend == "aac":
            from aace_app_aac import emit_aac
            rust, obj = emit_aac(sdk, src, unit / "build", names, namespace=namespace)
        else:
            from aace_app_aa2r import emit_aa2r
            rust, obj = emit_aa2r(sdk, src, unit / "build", names), None
        require(src.read_bytes() == sources[idx].encode(), "changed input")
        record = dict(index=idx, span=[group.start, group.stop], source_sha256=digest(src),
                      object_sha256=digest(obj) if obj else None)
        if rust:
            (unit / "mod.rs").write_bytes(rust.encode())
            record["rust_sha256"] = digest(unit / "mod.rs")
            rust = f"mod abc{idx} {{\n" + rust + "\n}\n"
        return rust, obj, record

    with ThreadPoolExecutor(max_workers=jobs) as workers:
        results = list(workers.map(compile_unit, range(len(groups))))
    units, objects, records = zip(*results)
    # Programs with a typed collection ABI can supply their own desktop boundary.
    body = getattr(p, "bindings", bindings)(p, groups, backend, sources)
    if backend == "aac" and os.name != "nt" and emit_trap:
        body += (
            '\n#[cfg(target_os = "linux")]\n'
            '#[unsafe(no_mangle)]\n'
            'pub extern "C" fn mn_typed_trap(code: i32) -> ! {\n'
            '    eprintln!("AAC typed trap: code={code}");\n'
            '    std::process::exit(101);\n'
            '}\n'
        )
    body += vm_source(vm_src, objects) if backend == "aav" else "".join(units)
    library = archive(out, objects) if backend == "aac" else None
    (out / "runtime.rs").write_bytes(body.encode())
    write_json(out / "units.json", dict(backend=backend, units=records,
               sdk=digest(sdk / "sdk-manifest.json"), rust=digest(out / "runtime.rs"),
               fields=p.fields, functions=[dict(name=f.name, module=f.module, symbol=f.symbol,
               params=f.params, result=f.result, handler=f.handler, span=[f.body.start, f.body.end])
               for f in p.functions]))
    return body, library
