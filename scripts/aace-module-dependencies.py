#!/usr/bin/env python3
"""PLAN-1441: AACE module dependencies, assembly origins and reverse-dependency checks.

Answers, for the same commit and options, why a module enters the build or run
closure, who calls it and whether it can be removed. Three graphs are computed
separately and joined by package id, assembled module stem and named call site:

  cargo   declared conditions and resolved edges of the Cargo workspace
          (`cargo metadata`, cross-checked against `cargo tree`)
  auto    the nine assembled closure modules of real `prepare-m4-profile`
          output, read through `examples/m5-module-inputs` (strict reopen +
          real AV binding) and an independent text scan of `use` items
  calls   the small hand-verified call-site list kept in
          `docs/guides/aace-module-dependencies.md`

An edge that cannot be resolved or has no origin goes to the gap list. A gap is
never read as "no dependency". When an existing direction is violated the
command prints the start, the end, the concrete path and the reason.

PLAN-1457 adds the profile identity unit to the same discipline. On the Rust
side the unit file is scanned on every run: it may reference `std` only, the
facade must delegate and keep no second copy, and every Rust caller must be a
listed one. On the Auto side `--identity CONFIG=DIR` runs the example's
minimal reader (a driver importing only `app.profile_identity`) and its report
is checked against the independent text scan.

Exit codes: 0 = no violation and no gap, 1 = violation or gap,
2 = usage or preparation problem (a failing cargo is reported verbatim and
counts as 1, never as "no dependency").
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
from collections import OrderedDict
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
CARGO_ROOTS = [
    "auto-host-runtime",
    "auto-lang-ace-host",
    "ace-source-query",
    "ace-source-cte",
    "ace-av",
    "ace-aac-syntax-conformance",
]
CLOSURE_FILES = [
    "paged.at",
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
    "profile_identity.at",
    "semantic_frontend.at",
    "semantic_tree.at",
]
GENERATED_FILES = [
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
]
CALL_CATEGORIES = ["生成", "项目检查", "语义查询", "编译期调度", "执行", "结果准入"]
CALL_CLASSES = ["参考工具", "验证依赖", "运行必需", "待判"]
CALL_DIRECTIONS = ["Auto→Rust", "Rust→Auto", "Auto→Auto", "Rust→Rust"]
SCOPES = ["研发线", "产品线", "研发线+产品线"]


# Layering rules. Each names the start crate, the forbidden end and the
# written rule it restates. `any_of` matches package names by prefix.
RULES = [
    {
        "id": "L01",
        "start": "ace-source-cte",
        "forbidden": ["ace-av"],
        "any_of": [],
        "source": "crates/source-cte/Cargo.toml: it must NEVER depend on ace-av "
                  "(the 828 incremental-session frontend)",
    },
    {
        "id": "L02",
        "start": "ace-source-cte",
        "forbidden": ["ace-native"],
        "any_of": ["ace-comptime"],
        "source": "crates/source-cte/Cargo.toml: never ace-native or the ace-comptime* probes",
    },
    {
        "id": "L03",
        "start": "ace-source-query",
        "forbidden": ["ace-source-cte", "ace-av", "ace-native", "ace-lowering", "ace-abi"],
        "any_of": ["ace-a2x-"],
        "source": "crates/source-query/Cargo.toml: it must not depend on "
                  "av/native/a2x/lowering/abi; ace-source-cte is its consumer",
    },
    {
        "id": "L04",
        "start": "auto-host-runtime",
        "forbidden": ["auto-lang-ace-host"],
        "any_of": [],
        "source": "crates/auto-host-runtime/Cargo.toml: neutral facade with zero "
                  "legacy frontend dependencies; auto-lang-ace-host is the implementation",
    },
]
# Dependency classes of a root. Normal and build edges form the product
# build/run closure. A dev edge (followed from the root only) is reported as
# test-only and never counted as runtime-required.
# PLAN-1457: the profile identity unit and its facade.
IDENTITY_UNIT = "tests/aac-syntax/src/m4_profiles/profile_identity.rs"
IDENTITY_FACADE = "tests/aac-syntax/src/m4_profiles.rs"
IDENTITY_PACKAGE = "tests/aac-syntax/src"
# Rust files allowed to name the unit or call the facade's identity entry
# points. A file outside this list is an unknown caller (a gap).
IDENTITY_CALLERS = [IDENTITY_FACADE,
                   "tests/aac-syntax/tests/m4/generated_profiles.rs",
                   "tests/aac-syntax/tests/m4/domain_rows.rs"]
# Facade symbols through which the identity is produced.
IDENTITY_FACADE_SYMBOLS = ["profile_identity_source(", "custom_identity_source(",
                           "locked_identity_source(", "custom_identity_source_checked("]
# A reference the unit may not carry: (owner it would point back at, pattern).
IDENTITY_FORBIDDEN = [
    ("crate", re.compile(r"\buse\s+ace_|\bace_[a-z0-9_]+::")),
    ("crate", re.compile(r"\bextern\s+crate\b")),
    ("assembler", re.compile(r"\buse\s+(super|crate)\b|\b(super|crate)::")),
    ("file", re.compile(r"\binclude(?:_str|_bytes)?!|\benv!\s*\(")),
    ("host", re.compile(r"\bstd::(fs|env|process|net|thread|io)\b")),
]
# Text only the unit may hold: a second copy in the facade is a second
# criterion.
IDENTITY_FACADE_DUPLICATES = [
    ("function template", re.compile(r"\bfn\s+(config_name|grammar_id|n_rules)\s*\(\)")),
    ("literal escaper", re.compile(r"\bfn\s+auto_lit\b")),
    ("manifest schema", "m4-aace-frontend-assembled/1"),
    ("module header", "generated profile identity: stamped by assembly"),
]
SKIP_DIRS = {".git", "target", "node_modules"}

# PLAN-1496 (M7 A1): Pure-Auto M7 module roots (`aav/`, `aa2r/`) and forbidden
# Rust RACE fallback references. Absent or empty roots pass (0 files); once
# populated in Batch 1 (1498/1499) onward, any direct fallback to handwritten
# Rust RACE parser/interpreter/transpiler entry points is a violation.
M7_MODULE_ROOTS = ("aav", "aa2r")
M7_FORBIDDEN_RACE_FALLBACKS = [
    (
        "race-parser",
        re.compile(r"\bace_core::source::parser\b|\bace_source_parser\b|\bauto_lang_core::parser\b"),
    ),
    (
        "race-a2x-rust",
        re.compile(r"\bace_a2x_rust\b|\bace-a2x-rust\b|\bace_a2x_rust_[A-Za-z0-9_]*\b"),
    ),
    (
        "race-av-run",
        re.compile(
            r"\bace_av::run\b|\bace_av::eval\b|\bace_av::interpret\b|\bace_av_run_[A-Za-z0-9_]*\b"
        ),
    ),
    (
        "race-fallback-use",
        re.compile(r"\buse\s+(?:race|ace_core|ace_av|ace_a2x_rust)\b"),
    ),
]

# PLAN-1507 (M8 A1): Neutral facade (`crates/auto-host-runtime`) and pure-Auto
# M7/M8 roots (`aav/`, `aa2r/`, generated frontend) must have ZERO deps/imports
# on `ace-frontend-autoparser`, `auto-lang-ace-host::project`, and handwritten
# `syntax_{program,lexer,parse,grammar_data,frontend}`.
M8_NEUTRAL_FACADE_CRATE = "auto-host-runtime"
M8_NEUTRAL_FACADE_DIR = "crates/auto-host-runtime"
M8_NEUTRAL_FORBIDDEN_CARGO_DEPS = (
    "ace-frontend-autoparser",
    "auto-lang-ace-host",
    "ace-core",
    "ace-av",
    "ace-a2x-rust",
)
M8_HANDWRITTEN_SYNTAX_FILES = (
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
    "syntax_frontend.at",
)
M8_GENERATED_FRONTEND_PATHS = (
    "tests/aac-syntax/aace_generated_frontend.at",
    "tests/aac-syntax/fixtures/aace-frontend",
)
M8_FORBIDDEN_PATTERNS = [
    (
        "ace-frontend-autoparser",
        re.compile(r"\bace[-_]frontend[-_]autoparser\b"),
    ),
    (
        "auto-lang-ace-host::project",
        re.compile(
            r"\bauto[-_]lang[-_]ace[-_]host(?:::\s*project\b|/src/project\.rs)"
        ),
    ),
    (
        "handwritten-syntax",
        re.compile(
            r"\buse\s+app\.syntax_[A-Za-z0-9_.]*"
            r"|\b(?:syntax_program|syntax_lexer|syntax_parse|syntax_grammar_data|syntax_frontend)\b"
        ),
    ),
]

PRODUCT_KINDS = ("normal", "build")
CLASSES = OrderedDict([
    ("normal", ("normal",)),
    ("build", ("normal", "build")),
    ("dev", ("normal", "build", "dev")),
])


class Failure(Exception):
    """Usage or preparation problem (exit 2)."""


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def norm(path: Path, root: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return path.resolve().as_posix()


def kind_name(kind):
    return kind or "normal"


# --------------------------------------------------------------------------
# cargo
# --------------------------------------------------------------------------

def run_cargo(repo: Path, cargo: str, args: list[str]) -> str:
    env = dict(os.environ)
    env.pop("RUSTC_WRAPPER", None)
    command = [cargo, *args]
    try:
        done = subprocess.run(command, cwd=repo, env=env, capture_output=True, text=True)
    except OSError as error:
        raise Failure(f"cannot run {cargo}: {error}")
    if done.returncode != 0:
        lines = [
            f"cargo.unresolved: `{' '.join(command)}` exited {done.returncode} in {repo}",
            "the resolver refused this graph; its own error follows and is NOT a "
            "'no dependency' result:",
            *(done.stderr.strip().splitlines() or ["<no stderr>"]),
        ]
        return "\n".join(lines)
    return done.stdout


class CargoGraph:
    def __init__(self, repo: Path, metadata: dict, tree_text: str, commands: list[str]):
        self.repo = repo
        self.metadata = metadata
        self.tree_text = tree_text
        self.commands = commands
        self.packages = {p["id"]: p for p in metadata["packages"]}
        self.nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
        self.in_repo = OrderedDict()
        for pid, package in sorted(self.packages.items()):
            manifest = Path(package["manifest_path"])
            if package.get("source") is None and self._under(manifest):
                self.in_repo[pid] = norm(manifest.parent, repo)
        self.by_name: dict[str, str] = {}
        for pid in self.in_repo:
            name = self.packages[pid]["name"]
            if name in self.by_name:
                raise Failure(f"two in-repo packages named `{name}`: "
                              f"{self.in_repo[self.by_name[name]]} and {self.in_repo[pid]}")
            self.by_name[name] = pid
        self.name_of = {pid: self.packages[pid]["name"] for pid in self.packages}
        self._resolved_cache: dict[Path, Path] = {}
        # resolved edges: (from, to) -> conditions
        self.edges: dict[tuple[str, str], list[dict]] = {}
        for nid, node in self.nodes.items():
            for dep in node["deps"]:
                key = (nid, dep["pkg"])
                conditions = self.edges.setdefault(key, [])
                declared = self.declared_for(nid, dep)
                for kind in dep.get("dep_kinds") or []:
                    target = kind.get("target")
                    declared_here = [d for d in declared if d.get("target") == target]
                    optional = bool(declared_here and all(d.get("optional") for d in declared_here))
                    conditions.append({
                        "kind": kind_name(kind.get("kind")),
                        "target": target,
                        "optional": optional,
                        "features": sorted(dep.get("features") or []),
                    })
                if not dep.get("dep_kinds"):
                    conditions.append({"kind": "unknown", "target": None,
                                       "optional": False, "features": []})
        # declared but not resolved: optional edges no active feature enables
        self.unresolved: list[dict] = []
        for nid in self.in_repo:
            resolved = [d for d in self.nodes[nid]["deps"]]
            features = self.packages[nid].get("features") or {}
            for dep in self.packages[nid]["dependencies"]:
                if any(dep in self.declared_for(nid, r) for r in resolved):
                    continue
                enabling = sorted(f for f, parts in features.items()
                                  if f"dep:{dep['name']}" in parts)
                self.unresolved.append({
                    "from": self.packages[nid]["name"],
                    "to": dep["name"],
                    "kind": kind_name(dep.get("kind")),
                    "target": dep.get("target"),
                    "optional": bool(dep.get("optional")),
                    "enabled_by": enabling,
                    "declared_path": norm(Path(dep["path"]), repo) if dep.get("path") else None,
                })

    def declared_for(self, nid: str, dep: dict) -> list[dict]:
        """Declared records of `nid` behind one resolved dep (resolve names
        are lib names and may be renamed, so match by package identity)."""
        target = self.packages[dep["pkg"]]
        target_dir = self._resolved(Path(target["manifest_path"]).parent)
        records = []
        for record in self.packages[nid]["dependencies"]:
            if record.get("path"):
                same = self._resolved(Path(record["path"])) == target_dir
            else:
                same = record["name"] in (target["name"], dep["name"])
            if same:
                records.append(record)
        return records

    def _resolved(self, path: Path) -> Path:
        try:
            return self._resolved_cache[path]
        except KeyError:
            value = path.resolve()
            self._resolved_cache[path] = value
            return value

    def _under(self, path: Path) -> bool:
        try:
            path.resolve().relative_to(self.repo.resolve())
            return True
        except ValueError:
            return False

    def closure(self, root: str, kinds: tuple):
        """In-repo packages reached from `root` through edges of `kinds`.
        A `dev` kind is followed from the root only."""
        start = self.by_name.get(root)
        if start is None:
            raise Failure(f"root package `{root}` is not an in-repo package")
        seen = {start}
        parents = {}
        queue = [start]
        while queue:
            nid = queue.pop(0)
            for dep in self.nodes[nid]["deps"]:
                for cond in self.edges.get((nid, dep["pkg"]), []):
                    follow = cond["kind"] in kinds and (cond["kind"] != "dev" or nid == start)
                    if not follow:
                        continue
                    key = (nid, dep["pkg"])
                    if key not in parents:
                        parents[key] = cond
                    if dep["pkg"] not in seen:
                        seen.add(dep["pkg"])
                        queue.append(dep["pkg"])
        reached = sorted(pid for pid in seen if pid in self.in_repo)
        return reached, parents

    def path_to(self, start: str, end_pid: str, dev: bool):
        """Shortest product-kind path start -> end as a list of edge records."""
        origin = self.by_name[start]
        prev = {origin: None}
        queue = [origin]
        while queue:
            nid = queue.pop(0)
            if nid == end_pid:
                break
            for dep in self.nodes[nid]["deps"]:
                conds = [c for c in self.edges.get((nid, dep["pkg"]), [])
                         if c["kind"] in PRODUCT_KINDS
                         or (dev and nid == origin and c["kind"] == "dev")]
                if not conds or dep["pkg"] in prev:
                    continue
                prev[dep["pkg"]] = (nid, conds)
                queue.append(dep["pkg"])
        if end_pid not in prev:
            return None
        path = []
        cursor = end_pid
        while prev[cursor] is not None:
            nid, conds = prev[cursor]
            path.append({"from": self.name_of[nid], "to": self.name_of[cursor],
                         "conditions": conds})
            cursor = nid
        return list(reversed(path))

    def report(self):
        roots = OrderedDict()
        for root in CARGO_ROOTS:
            if root not in self.by_name:
                raise Failure(f"root package `{root}` is not an in-repo package")
            entry = OrderedDict()
            for label, kinds in CLASSES.items():
                reached, _ = self.closure(root, kinds)
                edges = []
                seen = set(reached)
                for (a, b), conds in sorted(self.edges.items()):
                    if a in seen and b in seen:
                        for cond in conds:
                            if cond["kind"] == "dev" and a != self.by_name[root]:
                                continue
                            edges.append({
                                "from": self.name_of[a], "to": self.name_of[b],
                                "from_path": self.in_repo[a], "to_path": self.in_repo[b],
                                **cond,
                            })
                in_repo = sorted(self.in_repo[pid] for pid in seen)
                entry[label] = OrderedDict([
                    ("in_repo_count", len(in_repo)),
                    ("in_repo", sorted(in_repo)),
                    ("edges", edges),
                ])
            dev_reached = set(entry["dev"]["in_repo"]) - set(entry["build"]["in_repo"])
            entry["test_only"] = sorted(dev_reached)
            roots[root] = entry
        return OrderedDict([
            ("commands", self.commands),
            ("lock_sha256", sha256_file(self.repo / "Cargo.lock")
             if (self.repo / "Cargo.lock").is_file() else None),
            ("metadata_version", self.metadata.get("version")),
            ("in_repo_packages", len(self.in_repo)),
            ("roots", roots),
            ("declared_not_resolved", sorted(self.unresolved,
                                             key=lambda u: (u["from"], u["to"], u["kind"] or ""))),
        ])

    def tree_edges(self, root: str):
        """Edges printed by `cargo tree` for `root` (both ends in this repo)."""
        stack: list[str] = []
        edges = set()
        seen_lines = 0
        for line in self.tree_text.splitlines():
            if not line.strip():
                continue
            depth = (len(line) - len(line.lstrip(" │├└─"))) // 4
            body = line.strip(" │├└─").strip()
            if not body:
                continue
            seen_lines += 1
            match = re.match(r"^([A-Za-z0-9_-]+) v[^ ]+ \(\/?([^)]*)\)(.*)$", body)
            if not match:
                name = body.split(" ")[0]
                target = self.by_name.get(name)
                if target is None:
                    continue
            else:
                name, where = match.group(1), match.group(2)
                target = self.by_name.get(name)
                if target is None or not where:
                    target = None
            stack = stack[:depth]
            if stack and stack[-1] is not None and target is not None:
                edges.add((stack[-1], target))
            if target is not None:
                stack.append(target)
            else:
                stack.append(None)
        if seen_lines < 2:
            raise Failure("cargo tree output has no edges")
        return edges, seen_lines

    def tree_report(self, root: str):
        tree, count = self.tree_edges(root)
        reached, _ = self.closure(root, CLASSES["normal"])
        seen = {pid for pid in self.edges and reached}
        mine = {(a, b) for (a, b) in self.edges if a in seen and b in seen
                and any(c["kind"] == "normal" for c in self.edges[(a, b)])}
        name = self.name_of
        tree_only = [{"from": name[a], "to": name[b]} for a, b in sorted(tree - mine)]
        mine_only = []
        for a, b in sorted(mine - tree):
            conds = self.edges[(a, b)]
            conditional = all(c["optional"] or c["target"] for c in conds
                              if c["kind"] == "normal")
            mine_only.append({"from": name[a], "to": name[b],
                              "conditional": conditional, "conditions": conds})
        return OrderedDict([
            ("root", root),
            ("tree_lines", count),
            ("tree_in_repo_edges", len(tree)),
            ("metadata_in_repo_edges", len(mine)),
            ("tree_only", tree_only),
            ("metadata_only", mine_only),
        ])


def check_rules(graph: CargoGraph, disabled: set[str]):
    violations = []
    for rule in RULES:
        if rule["id"] in disabled:
            continue
        start = graph.by_name[rule["start"]]
        for pid, path in graph.in_repo.items():
            name = graph.packages[pid]["name"]
            if pid == start:
                continue
            hit = name in rule["forbidden"] or any(name.startswith(p) for p in rule["any_of"])
            if not hit:
                continue
            # The written whitelist names no dependency kind, so a dev-kind
            # reverse edge (the only form cargo can resolve here) is reported
            # too, with its kind on the path.
            chain = graph.path_to(rule["start"], pid, dev=True)
            if chain is None:
                continue
            violations.append(OrderedDict([
                ("rule", rule["id"]),
                ("reason", rule["source"]),
                ("start", rule["start"]),
                ("end", name),
                ("end_path", path),
                ("path", chain),
            ]))
    return violations


# --------------------------------------------------------------------------
# auto
# --------------------------------------------------------------------------

IDENT = r"[A-Za-z_][A-Za-z0-9_]*"


def strip_comments_and_strings(source: str):
    """Blank out comments and string bodies; keep offsets and newlines.

    Auto has `//` line comments, `/* */` block comments and `"..."` strings
    with backslash escapes. An unterminated construct is reported so the
    caller can refuse instead of guessing.
    """
    out = []
    i, n = 0, len(source)
    problems = []
    while i < n:
        ch = source[i]
        if source.startswith("//", i):
            end = source.find("\n", i)
            end = n if end < 0 else end
            out.append(" " * (end - i))
            i = end
        elif source.startswith("/*", i):
            end = source.find("*/", i + 2)
            if end < 0:
                problems.append(("comment.unterminated", i))
                end = n - 2
            body = source[i:end + 2]
            out.append("".join("\n" if c == "\n" else " " for c in body))
            i = end + 2
        elif ch in "\"'":
            quote = ch
            j = i + 1
            while j < n and source[j] != quote:
                if source[j] == "\\":
                    j += 1
                elif source[j] == "\n":
                    break
                j += 1
            if j >= n or source[j] != quote:
                problems.append(("string.unterminated", i))
                out.append(" ")
                i += 1
                continue
            out.append(quote + " " * (j - i - 1) + quote)
            i = j + 1
        else:
            out.append(ch)
            i += 1
    return "".join(out), problems


USE = re.compile(rf"^(pub\s+)?use\s+({IDENT}(?:\.{IDENT})*)\s*(?:as\s+({IDENT}))?\s*$")


def scan_uses(source: str):
    """Independent text reading of `use` items of one module.

    Returns (imports, problems). Each import keeps its 1-based line so a
    reported edge can be read back in the source. Anything that is a `use`
    but not the three-segment `pkg.mod.item [as alias]` form is an
    unsupported form, never silently skipped.
    """
    text, problems = strip_comments_and_strings(source)
    imports = []
    for number, line in enumerate(text.split("\n"), start=1):
        stripped = line.strip()
        if not re.match(r"^(pub\s+)?use\b", stripped):
            continue
        match = USE.match(stripped)
        if not match:
            imports.append({"line": number, "form": "unsupported", "text": stripped[:160]})
            continue
        path = match.group(2).split(".")
        imports.append({"line": number, "form": "path", "path": path,
                        "alias": match.group(3), "reexport": bool(match.group(1))})
    return imports, [dict(kind=k, offset=o) for k, o in problems]


def auto_section(report: dict, assembled: dict[str, Path]):
    """Join the example report, the files on disk and the text scan.

    The text scan runs on every closure file and entry file whether or not
    the binder accepted, so a rejected binder never hides a missing,
    duplicated or unsupported import behind an empty unit list.
    """
    profiles = []
    for profile in report.get("profiles", []):
        config = profile["config"]
        directory = assembled.get(config, Path(profile["dir"]))
        row = OrderedDict([
            ("config", config),
            ("dir", directory.name),
            ("assembly", profile.get("assembly", {"status": "missing"})),
            ("binder", profile.get("binder", {"status": "missing"})),
        ])
        disk = {}
        if directory.is_dir():
            for name in sorted(os.listdir(directory)):
                path = directory / name
                if path.is_file():
                    disk[name] = path
        if row["assembly"].get("status") != "accepted":
            profiles.append(row)
            continue
        closure = []
        for item in profile.get("closure", []):
            name = item["name"]
            path = disk.get(name)
            disk_sha = sha256_file(path) if path else None
            closure.append(OrderedDict([
                ("name", name), ("stem", name[:-3]), ("origin", "closure"),
                ("bytes", item.get("bytes")), ("sha256", item.get("sha256")),
                ("disk_sha256", disk_sha), ("stale", item.get("sha256") != disk_sha),
            ]))
        row["closure"] = closure
        manifest_files = {f["name"]: f.get("sha256") for f in
                          (profile.get("manifest", {}).get("files") or [])}
        row["manifest"] = OrderedDict([
            ("config", profile["manifest"].get("config")),
            ("profile", profile["manifest"].get("profile")),
            ("auto_parser_commit", profile["manifest"].get("auto_parser_commit")),
            ("files", sorted(manifest_files)),
        ])
        row["manifest_matches_closure"] = (
            sorted(manifest_files) == sorted(GENERATED_FILES) and all(
                any(c["name"] == n and c["sha256"] == s for c in closure)
                for n, s in manifest_files.items()))

        binder_units = {u["key"]: u for u in profile.get("units", [])}
        sources: list[tuple[str, str, str]] = []  # key, origin, source
        for item in closure:
            path = disk.get(item["name"])
            if path is not None:
                sources.append(("app::" + item["stem"], "closure",
                                path.read_text(encoding="utf-8")))
        for entry in profile.get("entries", []):
            path = Path(entry["path"])
            if CLOSURE_FILES.count(entry["id"] + ".at") == 0 and path.is_file():
                sources.append(("app::" + entry["id"], "entry", path.read_text(encoding="utf-8")))
        known = {key for key, _, _ in sources}
        known |= set(binder_units)
        known |= {"std::" + k["id"] for k in profile.get("std", {}).get("kept", [])}
        rows = []
        for key, origin, source in sources:
            uses, lexical = scan_uses(source)
            rows.append(analyse_unit(key, origin, uses, lexical, known, binder_units.get(key)))
        for key in sorted(set(binder_units) - {r["key"] for r in rows}):
            unit = binder_units[key]
            rows.append(OrderedDict([
                ("key", key), ("origin", unit.get("origin")), ("sha256", unit.get("sha256")),
                ("binder_imports", binder_imports(unit)), ("text_imports", None),
                ("import_edges", []), ("problems", []),
            ]))
        row["units"] = rows
        calls, unresolved = analyse_calls(profile, set(binder_units))
        row["calls"] = calls
        row["unresolved_calls"] = unresolved
        profiles.append(row)
    return profiles


def binder_imports(unit):
    return [OrderedDict([("path", ".".join(i["path"])), ("alias", i.get("alias")),
                         ("bound_name", i.get("bound_name"))])
            for i in unit.get("imports", [])]


def analyse_unit(key, origin, uses, lexical, known, binder_unit):
    problems = [OrderedDict([("kind", "scan." + kind), ("offset", offset)])
                for kind, offset in lexical]
    edges = []
    seen_names: dict[str, int] = {}
    for use in uses:
        line = use["line"]
        if use["form"] != "path":
            problems.append(OrderedDict([("kind", "import.unsupported"), ("line", line),
                                         ("text", use["text"]) ]))
            continue
        path = use["path"]
        if path[0] == "app" and len(path) == 3:
            target, kind = "app::" + path[1], "internal"
        elif path[0] == "std" and len(path) >= 2:
            target, kind = "std::" + path[1], "external-injection"
        else:
            problems.append(OrderedDict([("kind", "import.unsupported"), ("line", line),
                                         ("text", ".".join(path))]))
            continue
        bound = use["alias"] or path[-1]
        if bound in seen_names:
            problems.append(OrderedDict([("kind", "import.duplicate"), ("line", line),
                                         ("text", f"`{bound}` also bound at line {seen_names[bound]}")]))
        seen_names.setdefault(bound, line)
        if target not in known:
            problems.append(OrderedDict([("kind", "import.missing"), ("line", line),
                                         ("text", target)]))
        edges.append(OrderedDict([("line", line), ("kind", kind), ("to", target),
                                  ("item", path[-1]), ("alias", use["alias"]),
                                  ("bound_name", bound)]))
    row = OrderedDict([
        ("key", key), ("origin", origin), ("sha256", None),
        ("binder_imports", binder_imports(binder_unit) if binder_unit else []),
        ("text_imports", uses), ("import_edges", edges), ("problems", problems),
    ])
    if binder_unit is not None:
        row["sha256"] = binder_unit.get("sha256")
        binder = {(i["path"], i["alias"]) for i in row["binder_imports"]}
        mine = {(".".join(u["path"]), u["alias"]) for u in uses if u["form"] == "path"}
        if binder != mine:
            row["problems"].append(OrderedDict([
                ("kind", "import.disagreement"),
                ("binder_only", sorted(map(str, binder - mine))),
                ("text_only", sorted(map(str, mine - binder))),
            ]))
    return row


def analyse_calls(profile, units):
    origins = profile.get("fn_origins", {})
    pairs: dict[tuple[str, str], dict] = {}
    unresolved = 0
    for call in profile.get("calls", []):
        source = origins.get(call["from"], {}).get("unit")
        target = origins.get(call["to"], {}).get("unit")
        if source not in units or target not in units:
            unresolved += 1
            continue
        entry = pairs.setdefault((source, target), {"count": 0, "functions": set()})
        entry["count"] += 1
        entry["functions"].add((call.get("from_fn"), call.get("to_fn")))
    calls = [OrderedDict([("from", a), ("to", b), ("count", v["count"]),
                          ("functions", sorted(x for x in v["functions"] if x[0]))])
             for (a, b), v in sorted(pairs.items())]
    return calls, unresolved


def check_auto(profiles):
    violations, gaps = [], []
    stems = {}
    for profile in profiles:
        config = profile["config"]
        where = config
        if profile["assembly"].get("status") != "accepted":
            violations.append(OrderedDict([("kind", "assembly.rejected"), ("where", where),
                                           ("detail", profile["assembly"].get("error"))]))
            continue
        names = [c["name"] for c in profile["closure"]]
        if sorted(names) != sorted(CLOSURE_FILES):
            violations.append(OrderedDict([("kind", "closure.shape"), ("where", where),
                                           ("detail", names)]))
        for item in profile["closure"]:
            stems.setdefault(item["stem"], OrderedDict())[config] = item["sha256"]
            if item["stale"]:
                violations.append(OrderedDict([
                    ("kind", "closure.stale"), ("where", f"{where}/{item['name']}"),
                    ("detail", f"report {str(item['sha256'])[:12]} != disk "
                               f"{str(item['disk_sha256'])[:12]}")]))
        if not profile["manifest_matches_closure"]:
            violations.append(OrderedDict([("kind", "manifest.drift"), ("where", where),
                                           ("detail", profile["manifest"]["files"])]))
        binder = profile.get("binder", {})
        if binder.get("status") != "accepted":
            violations.append(OrderedDict([("kind", "binder.rejected"), ("where", where),
                                           ("detail", binder.get("error") or binder)]))
        for unit in profile.get("units", []):
            for problem in unit["problems"]:
                entry = OrderedDict([("kind", problem["kind"]),
                                     ("where", f"{where}/{unit['key']}")])
                entry.update({k: v for k, v in problem.items() if k != "kind"})
                (gaps if problem["kind"].startswith(("import.", "scan.")) else violations).append(entry)
        if profile["unresolved_calls"]:
            gaps.append(OrderedDict([("kind", "call.unresolved"), ("where", where),
                                     ("detail", profile["unresolved_calls"])]))
    same_name = [OrderedDict([("stem", stem), ("by_config", by_config),
                              ("same_across_configs", len(set(by_config.values())) == 1)])
                 for stem, by_config in sorted(stems.items())]
    return violations, gaps, same_name


# --------------------------------------------------------------------------
# calls
# --------------------------------------------------------------------------

CALL_BLOCK = re.compile(r"```aace-call-sites\n(.*?)```", re.S)
CALL_COLUMNS = ["category", "direction", "line", "file", "symbol", "class", "scope"]
LINES = ["RACE", "AACE", "AACE→RACE", "RACE→AACE", "未标注"]


def read_call_sites(text: str):
    block = CALL_BLOCK.search(text)
    if not block:
        raise Failure("call-site block ```aace-call-sites is missing from the guide")
    rows = []
    for number, line in enumerate(block.group(1).split("\n"), start=1):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        cells = [c.strip() for c in line.split("|")]
        if len(cells) != len(CALL_COLUMNS):
            raise Failure(f"call-site row {number} needs {len(CALL_COLUMNS)} cells: {line!r}")
        row = dict(zip(CALL_COLUMNS, cells))
        row["row"] = number
        rows.append(row)
    if not rows:
        raise Failure("call-site list is empty")
    return rows


def check_calls(rows: list[dict], repo: Path):
    """Every listed call site must still exist in the source: the file is in
    the repository and the symbol text is found in it. A listed entry that
    cannot be found is a stale mapping, never skipped."""
    violations, seen = [], set()
    for row in rows:
        where = f"{row['file']}:{row['symbol']}"
        if row["category"] not in CALL_CATEGORIES:
            violations.append(("callsite.category", where, row["category"]))
            continue
        if row["direction"] not in CALL_DIRECTIONS:
            violations.append(("callsite.direction", where, row["direction"]))
            continue
        if row["line"] not in LINES:
            violations.append(("callsite.line", where, row["line"]))
            continue
        if row["class"] not in CALL_CLASSES:
            violations.append(("callsite.class", where, row["class"]))
            continue
        if row["scope"] not in SCOPES:
            violations.append(("callsite.scope", where, row["scope"]))
            continue
        if row["file"].startswith("/") or ".." in Path(row["file"]).parts:
            violations.append(("callsite.path", where, row["file"]))
            continue
        target = repo / row["file"]
        if not target.is_file():
            violations.append(("callsite.missing-file", where, row["file"]))
            continue
        if row["symbol"] not in target.read_text(encoding="utf-8", errors="replace"):
            violations.append(("callsite.stale", where, f"`{row['symbol']}` not in {row['file']}"))
            continue
        if (row["file"], row["symbol"]) in seen:
            violations.append(("callsite.duplicate", where, row["symbol"]))
        seen.add((row["file"], row["symbol"]))
    return [OrderedDict([("kind", k), ("where", w), ("detail", d)]) for k, w, d in violations]


# --------------------------------------------------------------------------
# identity (PLAN-1457)
# --------------------------------------------------------------------------

TEST_MODULE = re.compile(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+" + IDENT + r"\s*\{")


def rust_code(source: str, drop_tests: bool = True):
    """Blank out comments and string bodies of Rust text; keep offsets and
    newlines. With `drop_tests` each `#[cfg(test)] mod ... { ... }` block is
    blanked (the unit's own tests may name the unit); only the brace-balanced
    block is, so code placed after it is still scanned."""
    text, _ = strip_comments_and_strings(source)
    if not drop_tests:
        return text
    out, at = [], 0
    while True:
        hit = TEST_MODULE.search(text, at)
        if not hit:
            out.append(text[at:])
            return "".join(out)
        out.append(text[at:hit.start()])
        depth, i = 0, hit.end() - 1
        while i < len(text):
            if text[i] == "{":
                depth += 1
            elif text[i] == "}":
                depth -= 1
                if depth == 0:
                    break
            i += 1
        out.append("".join("\n" if c == "\n" else " " for c in text[hit.start():i + 1]))
        at = i + 1


def line_of(text: str, offset: int) -> int:
    return text.count("\n", 0, offset) + 1


def rust_files(root: Path):
    for base, dirs, files in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        for name in sorted(files):
            if name.endswith(".rs"):
                yield Path(base) / name


def check_identity_unit(repo: Path):
    """Rust side: the unit is std-only and present, the facade delegates
    without a second copy, and no unknown Rust caller exists."""
    violations, gaps = [], []
    unit, facade = repo / IDENTITY_UNIT, repo / IDENTITY_FACADE
    facts = OrderedDict([("unit", IDENTITY_UNIT), ("facade", IDENTITY_FACADE),
                         ("forbidden_references", 0), ("callers", [])])
    if not unit.is_file():
        violations.append(OrderedDict([("kind", "identity.unit.missing"),
                                       ("where", IDENTITY_UNIT), ("detail", "file not found")]))
        return violations, gaps, facts
    code = rust_code(unit.read_text(encoding="utf-8"))
    for owner, pattern in IDENTITY_FORBIDDEN:
        for hit in pattern.finditer(code):
            facts["forbidden_references"] += 1
            end = code.find("\n", hit.start())
            violations.append(OrderedDict([
                ("kind", "identity.unit.reverse-edge"),
                ("where", f"{IDENTITY_UNIT}:{line_of(code, hit.start())}"),
                ("start", IDENTITY_UNIT), ("end", owner),
                ("path", [OrderedDict([("from", IDENTITY_UNIT), ("to", owner),
                                       ("conditions", [{"kind": "source",
                                                         "target": code[hit.start():end].strip()[:160]}])])]),
                ("reason", f"the identity unit may not reference {owner}"),
            ]))
    facade_raw = facade.read_text(encoding="utf-8")
    facade_code = rust_code(facade_raw)
    if not re.search(r"^\s*(pub\s+)?mod\s+profile_identity\s*;", facade_code, re.M) or \
            not re.search(r"\bprofile_identity::", facade_code):
        violations.append(OrderedDict([("kind", "identity.facade.not-delegating"),
                                       ("where", IDENTITY_FACADE),
                                       ("detail", "no `mod profile_identity;` + `profile_identity::` call")]))
    for what, probe in IDENTITY_FACADE_DUPLICATES:
        found = probe in facade_raw if isinstance(probe, str) else bool(probe.search(facade_code))
        if found:
            violations.append(OrderedDict([("kind", "identity.facade.duplicate"),
                                           ("where", IDENTITY_FACADE), ("detail", what)]))
    # Callers: any Rust file naming the unit or a facade identity entry point.
    # A raw byte probe selects the few candidates; only those are read with
    # comments and strings blanked out, so a mention inside an Auto driver
    # string is not a caller.
    unit_refs = re.compile(r"\bprofile_identity::|\bmod\s+profile_identity\b")
    facade_refs = re.compile("|".join(re.escape(x) for x in IDENTITY_FACADE_SYMBOLS))
    probe = re.compile(rb"profile_identity::|\bmod\s+profile_identity\b|m4_profiles")
    callers = []
    for path in rust_files(repo):
        rel = norm(path, repo)
        if rel == IDENTITY_FACADE:
            continue
        raw = path.read_bytes()
        if not probe.search(raw):
            continue
        text = rust_code(raw.decode("utf-8", errors="replace"), drop_tests=False)
        why = []
        if unit_refs.search(text) and (rel == IDENTITY_UNIT or rel.startswith(IDENTITY_PACKAGE + "/")):
            why.append("names the identity unit")
        if facade_refs.search(text) and "m4_profiles" in text:
            why.append("calls the facade")
        if not why:
            continue
        callers.append(rel)
        if rel not in IDENTITY_CALLERS:
            gaps.append(OrderedDict([("kind", "identity.caller.unknown"), ("where", rel),
                                     ("detail", "; ".join(why))]))
    facts["callers"] = sorted(callers)
    for rel in IDENTITY_CALLERS:
        if rel == IDENTITY_FACADE:
            continue
        if rel not in callers:
            violations.append(OrderedDict([("kind", "identity.caller.stale"), ("where", rel),
                                           ("detail", "listed caller no longer calls the facade")]))
    return violations, gaps, facts


def check_identity_reads(report: dict):
    """Auto side: the minimal reader's report. The reopened identity must
    match the external manifest field by field, the program must hold only
    the reader and the identity module, and the independent text scan must
    agree with the binder on both."""
    violations, rows = [], []
    for item in report.get("identity", []):
        config = item["config"]
        where = f"identity {config}"
        assembly = item.get("assembly", {"status": "missing"})
        if assembly.get("status") != "accepted":
            violations.append(OrderedDict([("kind", "identity.assembly.rejected"), ("where", where),
                                           ("detail", assembly.get("error", assembly))]))
            rows.append(OrderedDict([("config", config), ("assembly", assembly)]))
            continue
        run = item.get("run", {})
        units = {u["key"]: u for u in run.get("units", [])}
        expected = item.get("expected", {})
        ok = [line for line in run.get("lines", []) if line.startswith("OK ")]
        bad = [line for line in run.get("lines", []) if line.startswith("BAD ")]
        if bad or item.get("bad"):
            violations.append(OrderedDict([("kind", "identity.value.mismatch"), ("where", where),
                                           ("detail", sorted(line[4:] for line in bad))]))
        if len(ok) != len(expected) or item.get("read_count") != len(expected):
            violations.append(OrderedDict([("kind", "identity.reader.incomplete"), ("where", where),
                                           ("detail", f"{len(ok)} OK of {len(expected)} expected, "
                                                      f"read_count {item.get('read_count')}")]))
        if set(units) != {"app::main", "app::profile_identity"}:
            violations.append(OrderedDict([("kind", "identity.program.shape"), ("where", where),
                                           ("detail", sorted(units))]))
        for key, unit in units.items():
            for imp in unit.get("imports", []):
                target = "::".join(imp["path"][:2])
                if key == "app::profile_identity" or target != "app::profile_identity":
                    violations.append(OrderedDict([
                        ("kind", "identity.reverse-edge"), ("where", f"{where}/{key}"),
                        ("start", key), ("end", target),
                        ("path", [OrderedDict([("from", key), ("to", target),
                                               ("conditions", [{"kind": "binder-import",
                                                                "target": ".".join(imp["path"])}])])]),
                        ("reason", "the identity program may only read from `app::profile_identity`"),
                    ]))
        sources = [("app::profile_identity", item.get("identity_source")),
                   ("app::main", item.get("reader_source"))]
        for key, source in sources:
            if source is None:
                continue
            uses, lexical = scan_uses(source)
            for kind, offset in lexical:
                violations.append(OrderedDict([("kind", f"identity.scan.{kind}"),
                                               ("where", f"{where}/{key}"), ("detail", offset)]))
            mine = sorted((".".join(u["path"]), u["alias"]) for u in uses if u["form"] == "path")
            theirs = sorted((".".join(i["path"]), i.get("alias")) for i in units.get(key, {}).get("imports", []))
            if mine != theirs:
                violations.append(OrderedDict([("kind", "identity.scan.disagreement"), ("where", f"{where}/{key}"),
                                               ("detail", {"text_only": sorted(map(str, set(mine) - set(theirs))),
                                                           "binder_only": sorted(map(str, set(theirs) - set(mine)))})]))
            for use in uses:
                if use["form"] != "path":
                    continue
                target = "::".join(use["path"][:2])
                if key == "app::profile_identity" or target != "app::profile_identity":
                    violations.append(OrderedDict([
                        ("kind", "identity.reverse-edge"), ("where", f"{where}/{key}:{use['line']}"),
                        ("start", key), ("end", target),
                        ("path", [OrderedDict([("from", key), ("to", target),
                                               ("conditions", [{"kind": "text-import",
                                                                "target": ".".join(use["path"])}])])]),
                        ("reason", "the identity program may only read from `app::profile_identity`"),
                    ]))
        for call in run.get("calls", []):
            if call.get("from") != "main" or "_profile_identity_" not in str(call.get("to")):
                violations.append(OrderedDict([("kind", "identity.reverse-edge"), ("where", where),
                                               ("detail", call)]))
        rows.append(OrderedDict([
            ("config", config), ("assembly", assembly), ("override", item.get("override")),
            ("read", {"ok": len(ok), "bad": len(bad), "expected": len(expected)}),
            ("units", [{"key": k, "imports": len(v.get("imports", [])), "exports": len(v.get("exports", []))}
                       for k, v in sorted(units.items())]),
            ("calls", len(run.get("calls", []))),
            ("identity_source_sha256", item.get("identity_source_sha256")),
        ]))
    return violations, rows


def check_m7_roots(repo: Path):
    """PLAN-1496: inspect M7 pure-Auto module roots (`aav/`, `aa2r/`) when
    present, reporting `.at` counts and verifying zero forbidden Rust RACE
    fallback references in non-comment/non-string code."""
    violations = []
    roots = OrderedDict()
    for root_name in M7_MODULE_ROOTS:
        root_dir = repo / root_name
        present = root_dir.is_dir()
        at_paths: list[Path] = []
        if present:
            for base, dirs, files in os.walk(root_dir):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                for name in sorted(files):
                    if name.endswith(".at"):
                        at_paths.append(Path(base) / name)
        total_lines = 0
        forbidden_count = 0
        for path in at_paths:
            rel = norm(path, repo)
            raw = path.read_text(encoding="utf-8", errors="replace")
            total_lines += len(raw.splitlines())
            code, _ = strip_comments_and_strings(raw)
            for owner, pattern in M7_FORBIDDEN_RACE_FALLBACKS:
                for hit in pattern.finditer(code):
                    forbidden_count += 1
                    end = code.find("\n", hit.start())
                    if end < 0:
                        end = len(code)
                    violations.append(OrderedDict([
                        ("kind", "m7.race-fallback"),
                        ("where", f"{rel}:{line_of(code, hit.start())}"),
                        ("start", rel),
                        ("end", owner),
                        ("path", [OrderedDict([
                            ("from", rel),
                            ("to", owner),
                            ("conditions", [{"kind": "source",
                                             "target": code[hit.start():end].strip()[:160]}]),
                        ])]),
                        ("reason", f"M7 pure-Auto root `{root_name}/` must not fall back to Rust RACE `{owner}`"),
                    ]))
        roots[root_name] = OrderedDict([
            ("root", root_name),
            ("present", present),
            ("at_files", len(at_paths)),
            ("lines", total_lines),
            ("forbidden_references", forbidden_count),
        ])
    return violations, OrderedDict([("roots", roots)])


def check_m8_isolation(repo: Path, cargo_graph: CargoGraph | None = None):
    """PLAN-1507 (M8 A1): verify neutral host facade (`auto-host-runtime`) and
    pure-Auto M7/M8 roots (`aav/`, `aa2r/`, generated 5-module frontend) carry
    zero deps/imports on `ace-frontend-autoparser`, `auto-lang-ace-host::project`,
    and handwritten `syntax_{program,lexer,parse,grammar_data,frontend}`."""
    violations = []

    # 1. Cargo dependency graph check from neutral facade `auto-host-runtime`
    cargo_checked = False
    if cargo_graph is not None and M8_NEUTRAL_FACADE_CRATE in cargo_graph.by_name:
        cargo_checked = True
        start_pid = cargo_graph.by_name[M8_NEUTRAL_FACADE_CRATE]
        for pid, path in cargo_graph.in_repo.items():
            if pid == start_pid:
                continue
            name = cargo_graph.packages[pid]["name"]
            if name not in M8_NEUTRAL_FORBIDDEN_CARGO_DEPS:
                continue
            chain = cargo_graph.path_to(M8_NEUTRAL_FACADE_CRATE, pid, dev=True)
            if chain is None:
                continue
            violations.append(OrderedDict([
                ("rule", "M8-ISO-CARGO"),
                ("kind", "m8.isolation.cargo"),
                ("reason", f"neutral facade `{M8_NEUTRAL_FACADE_CRATE}` must not depend on `{name}`"),
                ("start", M8_NEUTRAL_FACADE_CRATE),
                ("end", name),
                ("end_path", path),
                ("path", chain),
            ]))

    # 2. Neutral facade Rust source + Cargo.toml scan
    facade_dir = repo / M8_NEUTRAL_FACADE_DIR
    facade_rs_files = 0
    facade_forbidden = 0
    if facade_dir.is_dir():
        cargo_toml = facade_dir / "Cargo.toml"
        if cargo_toml.is_file():
            raw = cargo_toml.read_text(encoding="utf-8", errors="replace")
            cleaned = "\n".join(line.split("#", 1)[0] for line in raw.splitlines())
            rel = norm(cargo_toml, repo)
            for owner, pattern in M8_FORBIDDEN_PATTERNS:
                for hit in pattern.finditer(cleaned):
                    facade_forbidden += 1
                    end = cleaned.find("\n", hit.start())
                    end = len(cleaned) if end < 0 else end
                    violations.append(OrderedDict([
                        ("kind", "m8.isolation.neutral-facade"),
                        ("where", f"{rel}:{line_of(cleaned, hit.start())}"),
                        ("start", rel),
                        ("end", owner),
                        ("path", [OrderedDict([
                            ("from", rel),
                            ("to", owner),
                            ("conditions", [{"kind": "cargo-toml",
                                             "target": cleaned[hit.start():end].strip()[:160]}]),
                        ])]),
                        ("reason", f"neutral facade `{M8_NEUTRAL_FACADE_DIR}` must not reference `{owner}`"),
                    ]))
        for rpath in rust_files(facade_dir):
            facade_rs_files += 1
            rel = norm(rpath, repo)
            raw = rpath.read_text(encoding="utf-8", errors="replace")
            code = rust_code(raw, drop_tests=False)
            for owner, pattern in M8_FORBIDDEN_PATTERNS:
                for hit in pattern.finditer(code):
                    facade_forbidden += 1
                    end = code.find("\n", hit.start())
                    end = len(code) if end < 0 else end
                    violations.append(OrderedDict([
                        ("kind", "m8.isolation.neutral-facade"),
                        ("where", f"{rel}:{line_of(code, hit.start())}"),
                        ("start", rel),
                        ("end", owner),
                        ("path", [OrderedDict([
                            ("from", rel),
                            ("to", owner),
                            ("conditions", [{"kind": "source",
                                             "target": code[hit.start():end].strip()[:160]}]),
                        ])]),
                        ("reason", f"neutral facade `{M8_NEUTRAL_FACADE_DIR}` must not reference `{owner}`"),
                    ]))

    # 3. Pure-Auto M7/M8 roots (`aav/`, `aa2r/`, generated frontend)
    def scan_auto_paths(label: str, paths: list[Path]) -> OrderedDict:
        at_count = 0
        forbidden = 0
        for fpath in paths:
            rel = norm(fpath, repo)
            if fpath.name in M8_HANDWRITTEN_SYNTAX_FILES:
                forbidden += 1
                violations.append(OrderedDict([
                    ("kind", "m8.isolation.pure-auto-root"),
                    ("where", rel),
                    ("start", rel),
                    ("end", "handwritten-syntax"),
                    ("path", [OrderedDict([
                        ("from", rel),
                        ("to", "handwritten-syntax"),
                        ("conditions", [{"kind": "file", "target": fpath.name}]),
                    ])]),
                    ("reason", f"pure-Auto M8 root `{label}` must not contain handwritten `{fpath.name}`"),
                ]))
            at_count += 1
            raw = fpath.read_text(encoding="utf-8", errors="replace")
            code, _ = strip_comments_and_strings(raw)
            for owner, pattern in M8_FORBIDDEN_PATTERNS:
                for hit in pattern.finditer(code):
                    forbidden += 1
                    end = code.find("\n", hit.start())
                    end = len(code) if end < 0 else end
                    violations.append(OrderedDict([
                        ("kind", "m8.isolation.pure-auto-root"),
                        ("where", f"{rel}:{line_of(code, hit.start())}"),
                        ("start", rel),
                        ("end", owner),
                        ("path", [OrderedDict([
                            ("from", rel),
                            ("to", owner),
                            ("conditions", [{"kind": "source",
                                             "target": code[hit.start():end].strip()[:160]}]),
                        ])]),
                        ("reason", f"pure-Auto M8 root `{label}` must not reference `{owner}`"),
                    ]))
        return OrderedDict([("at_files", at_count), ("forbidden_references", forbidden)])

    auto_roots = OrderedDict()
    for root_name in M7_MODULE_ROOTS:
        root_dir = repo / root_name
        at_paths: list[Path] = []
        if root_dir.is_dir():
            for base, dirs, files in os.walk(root_dir):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                for name in sorted(files):
                    if name.endswith(".at"):
                        at_paths.append(Path(base) / name)
        auto_roots[root_name] = scan_auto_paths(root_name, at_paths)

    gen_paths: list[Path] = []
    for rel_entry in M8_GENERATED_FRONTEND_PATHS:
        target = repo / rel_entry
        if target.is_file() and target.name.endswith(".at"):
            gen_paths.append(target)
        elif target.is_dir():
            for base, dirs, files in os.walk(target):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                for name in sorted(files):
                    if name.endswith(".at"):
                        gen_paths.append(Path(base) / name)
    auto_roots["generated-frontend"] = scan_auto_paths("generated-frontend", gen_paths)

    facts = OrderedDict([
        ("cargo_checked", cargo_checked),
        ("neutral_facade", OrderedDict([
            ("crate", M8_NEUTRAL_FACADE_CRATE),
            ("rs_files", facade_rs_files),
            ("forbidden_references", facade_forbidden),
        ])),
        ("pure_auto_roots", auto_roots),
        ("violations_count", len(violations)),
    ])
    return violations, facts


# --------------------------------------------------------------------------
# main
# --------------------------------------------------------------------------

def parse_pair(value: str, flag: str, infer: bool = False):
    """`<config>=<path>`, or a bare directory whose `manifest.json` names the
    configuration (`--assembled` only)."""
    name, sep, rest = value.partition("=")
    if not sep and infer and name:
        manifest = Path(name) / "manifest.json"
        try:
            return json.loads(manifest.read_text(encoding="utf-8"))["config"], Path(name)
        except (OSError, ValueError, KeyError) as error:
            raise Failure(f"{flag} got `{value}` which has no readable `manifest.json` "
                          f"with a `config` field ({error}); pass <config>=<path>")
    if not sep or not name or not rest:
        raise Failure(f"{flag} expects <config>=<path>, got `{value}`")
    return name, Path(rest)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", type=Path, default=HERE)
    parser.add_argument("--cargo", default="cargo")
    parser.add_argument("--metadata", type=Path, help="captured `cargo metadata` JSON")
    parser.add_argument("--tree", type=Path, help="captured `cargo tree` text for the cte root")
    parser.add_argument("--assembled", action="append", default=[], metavar="CONFIG=DIR",
                        help="assembled profile directory; the config may be omitted when "
                             "the directory's manifest.json names it")
    parser.add_argument("--entry", action="append", default=[], metavar="CONFIG=FILE")
    parser.add_argument("--identity", action="append", default=[], metavar="CONFIG=DIR",
                        help="run the minimal identity reader on an assembled profile directory")
    parser.add_argument("--no-identity", action="store_true",
                        help="negative control only: skip the identity checks")
    parser.add_argument("--example-bin", type=Path)
    parser.add_argument("--report", type=Path, help="captured example report (skips the example)")
    parser.add_argument("--call-sites", type=Path, help="guide file (default docs/guides/...)")
    parser.add_argument("--graph-out", type=Path, help="write the full graph JSON here")
    parser.add_argument("--summary-out", type=Path, help="write the pass/fail summary JSON here")
    parser.add_argument("--check", action="store_true",
                        help="run the layering rules and consistency checks (always on; kept "
                             "as the documented invocation)")
    parser.add_argument("--no-cargo", action="store_true")
    parser.add_argument("--no-calls", action="store_true")
    parser.add_argument("--no-m7-roots", action="store_true",
                        help="negative control only: skip the M7 aav/aa2r zero-RACE-fallback checks")
    parser.add_argument("--check-m8-isolation", action="store_true",
                        help="PLAN-1507 (M8 A1): verify neutral host facade (auto-host-runtime) "
                             "and pure-Auto M7/M8 roots (aav/, aa2r/, generated frontend) have "
                             "zero deps/imports on ace-frontend-autoparser, "
                             "auto-lang-ace-host::project, and handwritten syntax_* modules")
    parser.add_argument("--disable-rules", action="append", default=[], metavar="ID",
                        help="negative control only: drop one layering rule")
    args = parser.parse_args(argv)

    repo = args.repo.resolve()
    # No absolute path and no timestamp: the same commit and options give
    # byte-identical output from any checkout location.
    graph: OrderedDict = OrderedDict([("schema", "m5-aace-module-dependencies/1")])
    violations, gaps = [], []
    cargo_error = None

    cargo_graph_obj = None
    # ---- cargo
    if not args.no_cargo:
        commands = []
        if args.metadata:
            metadata_text = args.metadata.read_text(encoding="utf-8")
            commands.append(f"captured metadata {args.metadata}")
        else:
            commands.append("cargo metadata --offline --locked --format-version 1")
            metadata_text = run_cargo(repo, args.cargo,
                                      ["metadata", "--offline", "--locked", "--format-version", "1"])
        if metadata_text.lstrip().startswith("{"):
            metadata = json.loads(metadata_text)
            if args.tree:
                tree_text = args.tree.read_text(encoding="utf-8")
                commands.append(f"captured tree {args.tree}")
            else:
                commands.append("cargo tree --offline --locked -p ace-source-cte -e normal")
                tree_text = run_cargo(repo, args.cargo,
                                      ["tree", "--offline", "--locked", "-p", "ace-source-cte",
                                       "-e", "normal"])
            if tree_text.startswith("cargo.unresolved:"):
                cargo_error = tree_text
            else:
                cargo = CargoGraph(repo, metadata, tree_text, commands)
                cargo_graph_obj = cargo
                cargo_report = cargo.report()
                tree_report = cargo.tree_report("ace-source-cte")
                graph["cargo"] = OrderedDict([("roots", cargo_report),
                                              ("tree_check", tree_report)])
                violations += check_rules(cargo, set(args.disable_rules))
                if tree_report["tree_only"]:
                    gaps.append(OrderedDict([("kind", "tree.edge-not-in-metadata"),
                                             ("where", "ace-source-cte"),
                                             ("detail", tree_report["tree_only"])]))
                unconditional = [e for e in tree_report["metadata_only"] if not e["conditional"]]
                if unconditional:
                    gaps.append(OrderedDict([("kind", "tree.edge-not-in-tree"),
                                             ("where", "ace-source-cte"), ("detail", unconditional)]))
        else:
            cargo_error = metadata_text

    # ---- auto
    report = None
    assembled = {}
    for value in args.assembled:
        config, path = parse_pair(value, "--assembled", infer=True)
        assembled[config] = path
    entries = [parse_pair(value, "--entry") for value in args.entry]
    identities = [parse_pair(value, "--identity") for value in args.identity]
    if args.report:
        report = json.loads(args.report.read_text(encoding="utf-8"))
    elif assembled or identities:
        binary = args.example_bin or repo / "target" / "debug" / "examples" / "m5-module-inputs"
        if not binary.is_file():
            raise Failure(f"example binary is missing: {binary}\n"
                          "prepare it with `cargo build --offline --locked "
                          "-p ace-aac-syntax-conformance --features m4-generated-driver "
                          "--example m5-module-inputs`")
        command = [str(binary), *(f"{c}={p}" for c, p in assembled.items()),
                   *(item for c, p in entries for item in ("--entry", f"{c}={p}")),
                   *(item for c, p in identities for item in ("--identity", f"{c}={p}"))]
        done = subprocess.run(command, capture_output=True, text=True)
        if done.returncode != 0:
            raise Failure(f"{' '.join(command)} exited {done.returncode}\n{done.stderr}")
        report = json.loads(done.stdout)
    if report is not None:
        profiles = auto_section(report, assembled)
        auto_violations, auto_gaps, same_name = check_auto(profiles)
        violations += auto_violations
        gaps += auto_gaps
        graph["auto"] = OrderedDict([("profiles", profiles), ("same_name_modules", same_name)])

    # ---- identity
    identity_rows = []
    if not args.no_identity:
        unit_violations, unit_gaps, unit_facts = check_identity_unit(repo)
        violations += unit_violations
        gaps += unit_gaps
        if report is not None:
            read_violations, identity_rows = check_identity_reads(report)
            violations += read_violations
        graph["identity"] = OrderedDict([("unit", unit_facts), ("reads", identity_rows)])

    # ---- calls
    if not args.no_calls:
        guide = args.call_sites or repo / "docs" / "guides" / "aace-module-dependencies.md"
        if not guide.is_file():
            raise Failure(f"call-site guide is missing: {guide}")
        rows = read_call_sites(guide.read_text(encoding="utf-8"))
        violations += check_calls(rows, repo)
        graph["calls"] = OrderedDict([("count", len(rows)), ("rows", rows)])

    # ---- m7_roots (PLAN-1496)
    if not args.no_m7_roots:
        m7_violations, m7_facts = check_m7_roots(repo)
        violations += m7_violations
        graph["m7_roots"] = m7_facts

    # ---- m8_isolation (PLAN-1507)
    if args.check_m8_isolation:
        m8_violations, m8_facts = check_m8_isolation(repo, cargo_graph_obj)
        violations += m8_violations
        graph["m8_isolation"] = m8_facts

    if cargo_error:
        status = "unresolved"
    elif violations:
        status = "violations"
    elif gaps:
        status = "gaps"
    else:
        status = "pass"
    summary = OrderedDict([("status", status), ("violations", violations), ("gaps", gaps)])
    if args.graph_out:
        args.graph_out.parent.mkdir(parents=True, exist_ok=True)
        args.graph_out.write_text(json.dumps(graph, indent=1, sort_keys=False) + "\n",
                                  encoding="utf-8")
    if args.summary_out:
        args.summary_out.parent.mkdir(parents=True, exist_ok=True)
        args.summary_out.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")

    out = []
    out.append(f"aace-module-dependencies: {status}")
    if cargo_error:
        out.append(cargo_error)
    if "cargo" in graph:
        roots = graph["cargo"]["roots"]
        out.append(f"cargo: in-repo packages {graph['cargo']['roots']['in_repo_packages']}, "
                   f"roots {len(roots['roots'])}, lock {str(roots['lock_sha256'])[:12]}")
        for name, entry in roots["roots"].items():
            out.append(f"  {name}: normal={entry['normal']['in_repo_count']} "
                       f"build={entry['build']['in_repo_count']} dev={entry['dev']['in_repo_count']} "
                       f"test-only={entry['test_only']}")
        tree = graph["cargo"]["tree_check"]
        out.append(f"  tree check ({tree['root']}): tree in-repo edges {tree['tree_in_repo_edges']}, "
                   f"metadata {tree['metadata_in_repo_edges']}, "
                   f"tree-only {len(tree['tree_only'])}, metadata-only {len(tree['metadata_only'])}")
    if "auto" in graph:
        for profile in graph["auto"]["profiles"]:
            config = profile["config"]
            if profile["assembly"].get("status") != "accepted":
                out.append(f"auto {config}: assembly rejected: {profile['assembly'].get('error', '')[:200]}")
                continue
            units = profile.get("units", [])
            internal = sum(1 for u in units for e in u["import_edges"] if e["kind"] == "internal")
            external = sum(1 for u in units for e in u["import_edges"] if e["kind"] != "internal")
            out.append(f"auto {config}: modules {len(units)}, internal imports {internal}, "
                       f"external-injection imports {external}, call pairs {len(profile['calls'])}")
            called = {c["to"] for c in profile["calls"]}
            for stem in CLOSURE_FILES:
                key = "app::" + stem[:-3]
                callers = sorted(c["from"] for c in profile["calls"] if c["to"] == key)
                out.append(f"    {key}: called by {len(callers)} module(s)"
                           + ("" if key in called else "  [no caller inside the closure]"))
    if "identity" in graph:
        facts = graph["identity"]["unit"]
        out.append(f"identity: unit {facts['unit']}, forbidden references {facts['forbidden_references']}, "
                   f"facade delegates, rust callers {len(facts['callers'])}")
        for row in graph["identity"]["reads"]:
            if row["assembly"].get("status") != "accepted":
                out.append(f"identity {row['config']}: assembly rejected: "
                           f"{str(row['assembly'].get('error', ''))[:200]}")
                continue
            out.append(f"identity {row['config']}: reader {row['read']['ok']}/{row['read']['expected']} OK, "
                       f"bad {row['read']['bad']}, program {[u['key'] for u in row['units']]}, "
                       f"identity imports {[u['imports'] for u in row['units'] if u['key'] == 'app::profile_identity'][0]}"
                       + ("  [OVERRIDE]" if row["override"] else ""))
    if "calls" in graph:
        by_class: dict[str, int] = {}
        for row in graph["calls"]["rows"]:
            by_class[row["class"]] = by_class.get(row["class"], 0) + 1
        out.append(f"calls: {graph['calls']['count']} call sites "
                   + ", ".join(f"{k}={v}" for k, v in sorted(by_class.items())))
    if "m7_roots" in graph:
        parts = []
        for root_name, info in graph["m7_roots"]["roots"].items():
            parts.append(
                f"{root_name}={info['at_files']} .at ({info['forbidden_references']} forbidden)"
            )
        out.append("m7 roots: " + ", ".join(parts))
    if "m8_isolation" in graph:
        m8 = graph["m8_isolation"]
        nf = m8["neutral_facade"]
        ar = m8["pure_auto_roots"]
        root_parts = [
            f"{k}={v['at_files']} .at ({v['forbidden_references']} forbidden)"
            for k, v in ar.items()
        ]
        out.append(
            f"m8 isolation: {nf['crate']}={nf['rs_files']} .rs "
            f"({nf['forbidden_references']} forbidden), "
            + ", ".join(root_parts)
            + f", violations={m8['violations_count']}"
        )
    def edge_label(edge):
        if "conditions" in edge:
            return "; ".join(c["kind"] + ("" if not c.get("target") else " " + c["target"])
                             for c in edge["conditions"])
        return edge.get("text", "")

    for item in violations:
        path = item.get("path")
        if path and "rule" in item:
            out.append(f"VIOLATION {item['rule']} {item['start']} -> {item['end']} "
                       f"({item['end_path']})")
            out.append(f"  reason: {item['reason']}")
            out.append("  path: " + " -> ".join(
                f"{e['from']} -> {e['to']} [{edge_label(e)}]" for e in path))
        elif path and "start" in item:
            out.append(f"VIOLATION {item['kind']} {item['start']} -> {item['end']} ({item['where']})")
            out.append(f"  reason: {item['reason']}")
            out.append("  path: " + " -> ".join(
                f"{e['from']} -> {e['to']} [{edge_label(e)}]" for e in path))
        else:
            out.append(f"{item['kind']}: {item['where']}: {str(item.get('detail'))[:240]}")
    for item in gaps:
        out.append(f"GAP {item['kind']}: {item['where']}: "
                   f"{str(item.get('text') or item.get('detail'))[:240]}")
    print("\n".join(out))
    return 1 if cargo_error or violations or gaps else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Failure as failure:
        print(f"aace-module-dependencies: {failure}", file=sys.stderr)
        sys.exit(2)
