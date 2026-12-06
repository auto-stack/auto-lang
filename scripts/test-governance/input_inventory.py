"""Real read-only input discovery, separate from executed test obligations."""
import hashlib
import json
import os
import re
from pathlib import Path
import subprocess

from governance_io import ROOT,load


def discover_inputs(output, language, inventory_runner=None, *, case_parent=None):
    """Read-only input inventories of the Auto VM wrapper families.

    `inventory_runner` is `(argv, cwd)` for the VM cache inventory of a prepared
    run: its listing names the lib test binary inside nextest's short-lived
    archive extraction, so the same source-bound binary is run out of the
    verified archive instead (nextest extracts, runs and removes it)."""
    if case_parent is None or not case_parent.is_file():
        raise ValueError('PREPARATION_REQUIRED: legacy input inventory needs the prepared case-parent executable')
    output=output.resolve()
    legacy=[str(case_parent),
            "legacy-inventory","--test-root",str(ROOT/"crates/auto-lang/test")]
    binary=language["rust-suites"]["auto-lang"]["binary-path"]
    vm=[binary,"--exact","tests::vm_file_tests::inventory_vm_cache_read_only","--ignored"]
    commands=[("legacy-inputs",legacy,"test-legacy-inventory/1",ROOT),
              ("vm-cache-inputs",vm,"test-vm-cache-inventory/1",ROOT)]
    if inventory_runner is not None:
        vm_cwd=inventory_runner[1]
        commands[1]=("vm-cache-inputs",inventory_runner[0],"test-vm-cache-inventory/1",vm_cwd)
    records=[]
    for name,command,schema,run_cwd in commands:
        path=output/(name+".json")
        from process_capture import capture
        env = dict(os.environ)
        if name != "legacy-inputs":
            env["AUTO_TEST_INVENTORY_OUT"] = str(path)
        result = capture(command, cwd=run_cwd, env=env, timeout=120)
        if name == "legacy-inputs":
            path.write_bytes(result.stdout)
        (output/(name+".log")).write_bytes(result.stderr if name == "legacy-inputs" else result.stdout+result.stderr)
        if result.measurement is not None:
            (output/(name+'.meter.json')).write_text(json.dumps(result.measurement,indent=2)+'\n',encoding='utf-8')
        if result.returncode:raise ValueError(f"read-only input discovery failed: {name}")
        value=load(path)
        if value.get("schema")!=schema or value.get("scope")!="discovery" or value.get("executed")!=0:
            raise ValueError("input metadata confused with body execution")
        records.append({"name":name,"path":path.name,"command":command,"exit":0,
                        "sha256":hashlib.sha256(path.read_bytes()).hexdigest()})
    return records


def attach_inputs(catalog,receipt,directory):
    def normalize(value,key=None):
        if isinstance(value,dict):return {k:normalize(v,k) for k,v in value.items()}
        if isinstance(value,list):return [normalize(v,key) for v in value]
        if isinstance(value,str) and key in ("path","source_path","root"):
            path=Path(value.removeprefix("\\\\?\\"))
            if path.is_absolute():
                path=path.resolve()
                if not path.is_relative_to(ROOT.resolve()):raise ValueError("input outside authorized repository")
                return path.relative_to(ROOT.resolve()).as_posix()
        return value
    inputs={}
    for record in receipt["inputs"]:
        path=directory/record["path"]
        if path.parent.resolve()!=directory.resolve() or record["exit"]!=0 or hashlib.sha256(path.read_bytes()).hexdigest()!=record["sha256"]:
            raise ValueError("input discovery receipt identity differs")
        inputs[record["name"]]=normalize(load(path))
    if set(inputs)!={"legacy-inputs","vm-cache-inputs"}:raise ValueError("incomplete input inventory")
    vm=inputs["vm-cache-inputs"]
    source=ROOT/"crates/auto-lang/src/tests/vm_file_tests.rs"
    if hashlib.sha256(source.read_bytes()).hexdigest()!=vm["wrapper_source_sha256"]:
        raise ValueError("VM wrapper declaration inventory stale")
    cases={row["id"]:row for row in vm["cases"]}
    wrappers={row["test"]:row for row in vm["declared_wrapper_bindings"]}
    registry={r['test']:r for r in catalog['obligations'] if r['recipe']=='language' and r['binary']=='auto-lang'}
    for binding in wrappers.values():
        binding['registered']=binding['test'] in registry
        binding['runtime_ignored']=registry[binding['test']]['ignored'] if binding['registered'] else None
    for row in catalog["obligations"]:
        if row["recipe"]=="language" and row["binary"]=="auto-lang" and row["test"] in wrappers:
            binding=wrappers[row["test"]]
            case=cases[binding["cache_id"]]
            if not binding["cache_present"] or binding["declared_ignore"]!=row["ignored"]:
                raise ValueError("VM declaration/runtime registry applicability differs")
            row["legacy_input"]={"kind":"vm-cache","id":case["id"],
                "source_sha256":case["source_sha256"],"oracle_sha256":case["oracle_sha256"]}
            path=Path(case["source_path"])
            stem=path.stem
            # PLAN-1066 T-08: the document is the single input edge of a cache
            # entry (sidecars are frozen history and never a consumer edge).
            row["input_paths"]=[path.as_posix()]
    catalog["input_inventory"]=inputs
    from wrapper_bindings import apply
    apply(catalog)



def _document_channel(text, check_id):
    """Decode one VM document channel the way the product decoder does.

    `vm-stdout`/`vm-result` sections are `### VM result` blocks whose
    `check-id` matches; the payload is the single author fence, with
    `final-newline: false` removing the closing newline.
    """
    marker = 'check-id: "%s"' % check_id
    index = text.find(marker)
    if index < 0:
        return None
    tail = text[index:]
    opening = re.search(r"(?m)^[ \t]*(`{3,}|~{3,})[^\n]*\n", tail)
    next_heading = re.search(r"(?m)^[ \t]*#{2,4} ", tail)
    if opening is None or (next_heading is not None and next_heading.start() < opening.start()):
        return None
    marker = opening.group(1)
    payload = tail[opening.end():]
    closing = re.search(rf"(?m)^[ \t]*{marker[0]}{{{len(marker)},}}[ \t]*$", payload)
    if closing is None:
        raise ValueError(f"VM input check fence is unclosed: {check_id}")
    body = payload[:closing.start()]
    if "final-newline: false" in tail[:opening.start()]:
        return body.removesuffix("\n")
    return body

def _document_oracle(text, document_case):
    if document_case is None:
        # Older inventories of single-case migration documents.
        stdout = _document_channel(text, "vm-stdout")
        result = _document_channel(text, "vm-result")
        return {"stdout": stdout, "result": result,
                "error_presence": 'check-id: "vm-error"' in text}

    lines = text.split("\n")
    start = document_case["heading_line"]
    end = document_case["end_line"]
    if not 1 <= start < end <= len(lines) + 1 or not lines[start - 1].startswith("## Case: "):
        raise ValueError("VM input case span differs")

    sections = {}
    for check_id in ("vm-stdout", "vm-result", "vm-error"):
        line = document_case["check_lines"].get(check_id)
        if line is None:
            continue
        if not start < line < end or not lines[line - 1].startswith("### VM "):
            raise ValueError(f"VM input check span differs: {check_id}")
        marker = f'check-id: "{check_id}"'
        for raw_field in lines[line:end - 1]:
            field = raw_field.strip()
            if field.startswith(("### ", "```", "~~~")):
                break
            if field == marker:
                sections[check_id] = "\n".join(lines[line:end - 1])
                break
        if check_id not in sections:
            raise ValueError(f"VM input check declaration differs: {check_id}")

    return {"stdout": _document_channel(sections.get("vm-stdout", ""), "vm-stdout"),
            "result": _document_channel(sections.get("vm-result", ""), "vm-result"),
            "error_presence": "vm-error" in sections}


def verify_inputs(catalog):
    # Reconstruct bindings from the source-bound discovered metadata so a
    # selection cannot silently remove a wrapper's child identity.
    inputs=catalog["input_inventory"]
    from wrapper_bindings import apply
    apply(catalog,verify=True)
    contract=load(ROOT/'scripts/test-governance/input-contract.json')
    if contract.get('schema')!='test-input-universe/1':raise ValueError('unsupported input universe')
    vm=inputs["vm-cache-inputs"]
    legacy=inputs['legacy-inputs']
    if (set(contract['vm_cache_ids'])-{r['id'] for r in vm['cases']}
        or {tuple(r) for r in contract['legacy_ids']}-{(r['family'],r['id']) for r in legacy['cases']}):
        raise ValueError('frozen input universe lost')
    if hashlib.sha256((ROOT/"crates/auto-lang/src/tests/vm_file_tests.rs").read_bytes()).hexdigest()!=vm["wrapper_source_sha256"]:
        raise ValueError("input wrapper source stale")
    lookup={r["test"]:r for r in catalog["obligations"] if r["recipe"]=="language" and r["binary"]=="auto-lang"}
    cases={r["id"]:r for r in vm["cases"]}
    for case in cases.values():
        # PLAN-1066 T-08: the entry identity is its migration document. The
        # frozen `.at`/`.as`/`.expected.*` sidecars are history and are never
        # read here (a doc-only tree verifies identically).
        document=ROOT/case["source_path"]
        if document.suffix!=".ad":
            raise ValueError("VM inventory row is not document-identified")
        digest=hashlib.sha256(document.read_bytes()).hexdigest()
        if digest!=case.get("document_sha256"):
            raise ValueError("VM input document hash differs")
        text=document.read_text(encoding="utf-8")
        oracle = _document_oracle(text, case.get("document_case"))
        if oracle!=case['oracle'] or hashlib.sha256(json.dumps(case['oracle'],separators=(',',':'),ensure_ascii=False).encode()).hexdigest()!=case["oracle_sha256"]:
            raise ValueError(f"VM input oracle hash differs: {case['id']}")
    for binding in vm["declared_wrapper_bindings"]:
        row=lookup.get(binding["test"])
        case=cases[binding["cache_id"]]
        if binding['registered']!=(row is not None):raise ValueError("VM runtime registration changed")
        if row is None:continue
        if row['ignored']!=binding['runtime_ignored'] or row.get("legacy_input")!={"kind":"vm-cache","id":case["id"],"source_sha256":case["source_sha256"],"oracle_sha256":case["oracle_sha256"]}:
            raise ValueError("VM input binding lost or altered")
        source=Path(case["source_path"])
        # The document is the single input/consumer edge for a cache entry.
        paths=[source.as_posix()]
        if row.get("input_paths")!=paths:raise ValueError("VM input source/consumer edge lost")
