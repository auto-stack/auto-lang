"""Generate the application boundary for three instruction targets."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import re
from pathlib import Path
import subprocess

from aace_app_ir import partition
from aace_ui import require, digest, write_json

TY = dict(str="String", int="i32", bool="bool", float="f64")


def encode(ty, x):
    return dict(int=x, bool=x + " as i32", str=f"heap(|a| a.put_s({x}))",
                float=f"heap(|a| a.put_f({x}))")[ty]


def decode(ty, x):
    return dict(int=x, bool=x + " != 0", str=f"heap(|a| a.s({x}).to_owned())",
                float=f"heap(|a| a.f({x}))")[ty]


def bindings(p, groups, backend, sources=None):
    lines = [Path(__file__).with_name("aace_app_host.rs").read_text(encoding="utf8")]
    quote = lambda s: json.dumps(s, ensure_ascii=False)
    lines.append("static STRINGS: &[&str] = &[" + ",".join(map(quote, p.strings)) + "];")
    ascii_ids = [p.strings.get(chr(n)) for n in range(128)]
    lines.append("static ASCII_KEYS: [i32; 128] = [" + ",".join(
        str(-v) if v is not None else "1" for v in ascii_ids) + "];")
    # Only imports need dispatch arms. Direct calls and the public API
    # remain typed calls to their original owner.
    imports = None if sources is None else {
        int(op)-100 for src in sources for op in re.findall(r"ahost\((\d+),", src)
        if int(op) >= 100
    }
    lines.append("static FLOATS: &[f64] = &[" + ",".join(p.floats) + "];")
    lines.append("""fn host(op:i32,x:i32,y:i32,z:i32) -> i32 {
        if op < 100 { return heap(|a| a.apply(op,x,y,z)); }
        match op - 100 {""")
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
                require(len(f.params) <= 1, f"unsupported payload arity: {f.name}")
                value = "(x0)" if f.params else ""
                expr = call(args)
                # Keep the bound model unchanged during incomplete numeric edits.
                if f.input_field and f.params[0][1] != "str":
                    ty = TY[f.params[0][1]]
                    finite = "if !x0.is_finite() { return false; }" if ty == "f64" else ""
                    expr = (f"{{ let Ok(x0) = x0.parse::<{ty}>() else {{ return false; }}; "
                            f"{finite} {expr} }}")
                handlers.append(f"AppMsg::{f.name}{value} => {expr},")
            else:
                exported.append(f"pub fn {f.name}({params}) -> {TY[f.result]} {{\n"
                                f"invoke(|| {{ let v = {call(args)}; if heap(|a| a.failed) {{ return Default::default(); }} {decode(f.result, 'v')} }})\n}}")
    lines.append('_ => unreachable!("bad link {op}") } }')
    lines.extend(exported)
    if initializer:
        action = " AppMsg::__NoAction => true " if p.no_action else ""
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


def compile_vm(sdk, src, folder):
    abc = folder / "main.abc"
    report = folder / "mir"
    clean = {k: v for k, v in os.environ.items() if not k.startswith(("AAC1047_", "AAC1055_"))}
    env = dict(clean, AAC1047_INPUT=src.as_posix(), AAC1047_HIR="mir",
               AAC1047_OUTPUT=report.as_posix(), AAC1047_SYS_TARGET="Windows",
               AAC1047_STEPS="200000000", AAC1047_TYPED="1", AAC1055_ABC=abc.as_posix(),
               A2X_RT_BUDGET="2000000000000")
    run = subprocess.run([sdk / "bin/aac1053-compile.exe"], cwd=folder, capture_output=True,
                         timeout=120, env=env, check=True)
    result = report.read_bytes().strip() if report.is_file() else b""
    require(run.stdout.strip() in (b"", b"value:0") and abc.is_file() and
            result == f"MIR aac.base-mir/1 {abc.stat().st_size}".encode(),
            f"AAV compilation failed in {folder}: {run.stdout[:240]} {result[:300]}")
    return abc


def archive(folder, libs):
    from aace_ui_codegen import _run
    root = _run(folder, "sysroot", ["rustc", "--print", "sysroot"]).decode().strip()
    lld = Path(root) / "lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe"
    library = folder / "app.lib"
    _run(folder, "archive", [lld, "-flavor", "link", "/lib", "/nologo", "/machine:x64",
                             f"/out:{library}", *libs])
    return library


def compile_app(p, backend, sdk, out, vm_src=None, jobs=3):
    require(backend in ("aav", "aac", "aa2r"), "invalid AACE backend")
    manifest = json.loads((sdk / "sdk-manifest.json").read_bytes())
    require(digest(sdk / "bin/aac1053-compile.exe") == manifest["tools"]["aac"]["sha256"],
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
            rust, obj = "", compile_vm(sdk, src, unit)
        elif backend == "aac":
            from aace_app_aac import emit_aac
            rust, obj = emit_aac(sdk, src, unit / "build", names)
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
    body = bindings(p, groups, backend, sources)
    body += vm_source(vm_src, objects) if backend == "aav" else "".join(units)
    library = archive(out, objects) if backend == "aac" else None
    (out / "runtime.rs").write_bytes(body.encode())
    write_json(out / "units.json", dict(backend=backend, units=records,
               sdk=digest(sdk / "sdk-manifest.json"), rust=digest(out / "runtime.rs"),
               fields=p.fields, functions=[dict(name=f.name, module=f.module, symbol=f.symbol,
               params=f.params, result=f.result, handler=f.handler, span=[f.body.start, f.body.end])
               for f in p.functions]))
    return body, library
