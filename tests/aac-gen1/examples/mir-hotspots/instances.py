"""F14 through the typed instance worksheet and separately through the Worker."""
from contextlib import chdir
import json
import os

from cycle import Sample, require, sha
from counters import call_sites, count, symbol_table, unique
from processes import check, watch

# plan1252_t02a_f14_cross_module_same_short_name_and_body_import, exact order.
F14 = {
    "main": """use b.util.Box
use app.helper.wrap
fn main() int {
    let other = Box<bool> { b: true }
    if (!other.b) { return 1 }
    return wrap(1)
}""",
    "a/util": "pub type Box<T> { a T }\n",
    "b/util": "pub type Box<T> { b T }\n",
    "helper": """use a.util.Box
pub fn wrap<T>(v T) int {
    let box Box<T> = Box { a: v }
    return 42
}""",
}
PLAIN = {"main": "fn main() int { return 81 - 38 }\n"}


def refusal(sample, directory, modules):
    req = dict(schema="gen1worker/1", nonce=sample.row["id"], mode="debug",
               prep_dir=str(sample.dest), source_path=str(directory / "main.at"),
               project=dict(root=str(directory), files=[n + ".at" for n in modules]),
               budget_ms=5000, observe=["channel"])
    path = sample.dir / "request.json"
    path.write_text(json.dumps(req) + "\n")
    # meter.run captures output and owns the PID. Replace sh with the worker
    # after connecting the single request, without a shell-expanded string.
    worker = sample.dest / "gen1-worker.exe"
    out = sample.call("worker", ["sh", "-c", 'exec "$1" < "$2"', "worker", worker, path])
    answer = json.loads(out)
    require(answer["schema"] == req["schema"] and answer["nonce"] == req["nonce"]
            and answer["outcome"] == {"kind": "failure", "code": "gen1.scope.project",
                                      "detail": "Spark accepts one source file"},
            f"unexpected Worker outcome: {answer}")
    return answer["outcome"]


def instances(suite, case):
    sample = Sample(suite, "debug", case)
    sample.bind(suite.dest)
    modules = F14 if case == "f14" else PLAIN
    inputs = sample.dir / "app"
    sources = {}
    for name, source in modules.items():
        path = inputs / f"{name}.at"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(source)
        sources[name] = sha(path)

    fn, = (f for f in suite.trace["functions"] if f["name"].endswith("_instances_types_use_matches_suffix"))
    symbols = symbol_table(suite.exe)
    start, length = unique(symbols, fn["symbol"])
    require(length == fn["code_bytes"], "wrong function size")
    sites = call_sites(suite.exe, start, length, unique(symbols, "mn_coll_str_len")[0])
    require(len(sites) == 7, "unresolved use_matches_suffix calls")
    results = []
    for lane in ("plain", "count"):
        report = sample.dir / f"{lane}.report"
        sheet = sample.dir / f"{lane}.sheet"
        env = dict(A2X_RT_BUDGET="536870912", AAC1047_PROJECT=str(inputs), AAC1047_PACKAGE="app",
                   AAC1047_INVENTORY="\n".join(modules), AAC1047_OUTPUT=str(report),
                   AAC1047_TYPED="1", AAC1048_INSTANCES="1", AAC1048_WORKSHEET=str(sheet))
        with chdir(inputs), watch(suite.exe) as seen:
            if lane == "plain":
                sample.call(lane, [suite.exe], env)
                pid, owner = sample.row["steps"][-1]["pid"], os.getpid()
            else:
                pid, hits = count(sample, suite.exe, env, [start, *sites], lane)
                owner = sample.row["steps"][-1]["pid"]
        check(list(seen.values()), seen, owner, suite.sha256, 1)
        child, = seen.values()
        require(child["pid"] == pid, "instrumented process differs from observed PID")
        sample.row["steps"][-1]["gen1"] = child
        output = report.read_text()
        require(output.startswith("aac.type-report/1\n"), f"bad report {output[:200]}")
        if case == "f14":
            require(all(s in sheet.read_text() for s in ("Box_bool", "Box_i32")), "missing instances")
        else:
            require(not sheet.exists(), "unexpected worksheet")
        results.append((sha(report), sha(sheet) if sheet.exists() else None))
    require(results[0] == results[1], "observation changed report or worksheet")
    require((hits[start] > 0 if case == "f14" else not any(hits.values()))
            and hits[sites[0]] == hits[sites[1]] == hits[start], "insensitive counter")
    data = dict(sources=sources, result=results[0], symbol=fn["symbol"],
                object_blake3=fn["object_blake3"], hits=hits, entry=start, lengths=sites)
    if case == "f14":
        data["worker"] = refusal(sample, inputs, modules)
    sample.row["instances"] = data
    sample.finish()
    print(json.dumps(data))
