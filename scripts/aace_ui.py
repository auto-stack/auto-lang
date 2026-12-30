"""Offline AACE execution adapter. AutoUI owns the view vocabulary."""
from dataclasses import dataclass, field
from hashlib import sha256
import json
import os
import subprocess


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def write_json(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n",
                    encoding="utf-8")


@dataclass
class Node:
    role: str
    kind: str
    start: int
    end: int
    source: bytes = field(repr=False)
    children: list = field(default_factory=list, repr=False)

    def text(self):
        return self.source[self.start:self.end].decode("utf-8")

    def error(self, why):
        return ValueError(f"{self.kind} @ {self.start}..{self.end}: {why}")

    def one(self, *, kind=None, role=None):
        found = [c for c in self.children if (kind is None or c.kind == kind)
                 and (role is None or c.role == role)]
        if len(found) != 1:
            raise self.error(f"expected one {kind or role}, found {len(found)}")
        return found[0]

    def walk(self):
        yield self
        for child in self.children:
            yield from child.walk()


def read_tree(data, report):
    # The generated frontend reports byte offsets, including for UTF-8 files.
    header, split, payload = report.partition("\nDIAGS\n")
    require(split and payload.startswith("AST\nAST\n"),
            "generated parser diagnostics: " + (payload or header)[:600])
    first = header.splitlines()[:4]
    require(len(first) == 4 and first[:2] == [
        "FRONTEND=generated-auto-av",
        "GRAMMAR=auto-source/age-package+auto-ui-component",
    ] and first[2].startswith("RC=") and first[3] == "CST", "wrong frontend or grammar")
    rows = payload.splitlines()[2:]
    require(0 < len(rows) == int(first[2][3:]), "invalid AST size")
    nodes = []
    for i, row in enumerate(rows):
        parent, role, kind, span, sid, origin, flags = row.split()
        lo, hi = map(int, span.split(".."))
        parent = int(parent)
        require((sid, origin, flags) == ("0", "0", "0") and
                0 <= lo <= hi <= len(data), f"invalid or recovered AST row {i}")
        n = Node(role, kind, lo, hi, data)
        if i == 0:
            require(parent == -1 and kind == "program", "expected program root")
            # The generated program envelope can exclude trivia (001 has a
            # shortened extent ending inside a comment). Never slice it.
            n.start, n.end = 0, len(data)
        else:
            require(0 <= parent < i, f"invalid AST parent at {i}")
            n.text()  # Reject byte offsets splitting a code point.
            nodes[parent].children.append(n)
        nodes.append(n)
    return nodes[0]


def parse_component(src, profiles, work):
    path = profiles / "profile-age-package.bin"
    manifest = json.loads((profiles / "manifest.json").read_text(encoding="utf-8"))
    require(manifest["schema"] == "plan1500-m7-closures-v1", "wrong M7 manifest")
    spec = manifest["closures"]["profile-age-package"]
    require(spec["binary"] == path.name and spec["binary_sha256"] == digest(path),
            "unmatched generated parser")
    source = src.read_bytes()
    source.decode("utf-8")
    copy = work / "author.at"
    with copy.open("xb") as fp:
        fp.write(source)
    report = work / "generated-ast.txt"
    env = dict(os.environ, M7_SAMPLE_FILE=copy.as_posix(), M7_OUT_FILE=report.as_posix())
    subprocess.run([path], env=env, cwd=work, check=True, timeout=5,
                   capture_output=True)
    root = read_tree(source, report.read_text(encoding="utf-8"))
    require(source == src.read_bytes() == copy.read_bytes(), "author changed during parse")
    write_json(work / "source.json", dict(source=str(src), source_sha256=digest(copy),
               parser=spec, ast_sha256=digest(report)))
    return root


def execute_view(program, cli, sdk, work):
    """A fresh project excludes old products and unrelated sibling files."""
    project = work / "projection"
    project.mkdir()
    entry = project / "main.at"
    entry.write_bytes(program.encode("utf-8"))
    cache = work / "cache"
    args = [cli, "--ace-impl=auto", "--sdk-root", sdk, "--cache-dir", cache,
            "--race-cache-dir", work / "unused-race", "run", "--project", project]
    result = subprocess.run(args, cwd=work, capture_output=True, timeout=8)
    (work / "run.json").write_bytes(result.stdout)
    (work / "run.stderr").write_bytes(result.stderr)
    if result.returncode:
        try:
            failure = json.loads(result.stdout)
            reason = failure.get("diagnostics") or failure.get("error") or failure.get("verdict")
        except (ValueError, AttributeError):
            reason = (result.stderr or result.stdout).decode("utf-8", "replace")[:500]
        raise ValueError(f"AAC/AAV rejected generated entry: {reason} ({work / 'run.json'})")
    r = json.loads(result.stdout)
    require(r["schema"] == "m8.aace-cli-receipt/1" and r["ok"] is True and
            r["command"] == "run" and r["ace_impl"] == "auto" and
            r["origin"] == "cli_flag" and r["sdk_probed"] is True and
            r["race_invocations"] == r["project_rs_invocations"] == 0 and
            r["aace_invocations"] == 2 and r["aav_status"] == "OK" and
            r["aav_steps"] > 0 and r["aav_live_allocs"] == 0,
            "missing AACE execution evidence")
    for key, binary in [("aac", "aac1053-compile.exe"), ("aav", "aav.exe")]:
        require(digest(sdk / "bin" / binary) == r["tool_sha256"][key], "wrong " + key)
    abc, = cache.rglob("s.abc")
    require(digest(abc) == r["abc_sha256"] and abc.stat().st_size == r["abc_bytes"] > 0,
            "ABC does not match receipt")
    require(entry.read_bytes() == program.encode("utf-8"), "entry changed during execution")
    require(r["aav_result"].startswith("str:"), "view must return text")
    write_json(work / "execution.json", dict(argv=list(map(str, args)),
               cli_sha256=digest(cli), entry_sha256=digest(entry), abc=str(abc),
               receipt_sha256=digest(work / "run.json")))
    return r["aav_result"][4:]
