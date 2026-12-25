#!/usr/bin/env python3
"""PLAN-1441 tests for scripts/aace-module-dependencies.py and the m5-module-inputs example.

Two stages, run separately so that test bodies never build anything:

  python3 scripts/test_aace_module_dependencies.py --prepare
      explicit preparation: build the example and `prepare-m4-profile`,
      assemble the two profiles, capture the baseline report, export a
      repository copy. Everything lands under PLAN_1441_ARTIFACTS
      (default ~/autostack/plan-artifacts/plan-1441) and nothing outside
      that directory is touched. Writes `prep.json`; refuses to reuse a
      prepared example whose binary or commit changed.

  python3 scripts/test_aace_module_dependencies.py
      run the cases. A missing or stale preparation is a named
      `PreparationFailure`, never a build and never a pass. Per-case wall
      time is printed; any new case above 10.000s is reported as a failure.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SCRIPT = REPO / "scripts" / "aace-module-dependencies.py"
GUIDE = REPO / "docs" / "guides" / "aace-module-dependencies.md"
ARTIFACTS = Path(os.environ.get("PLAN_1441_ARTIFACTS",
                                Path.home() / "autostack/plan-artifacts/plan-1441"))
ASM = ARTIFACTS / "asm"
ENTRIES = ARTIFACTS / "entries"
COPY = ARTIFACTS / "copy"
PREP = ARTIFACTS / "prep.json"
LIMIT = 10.000

PROBE = """\
// PLAN-1441 legal entry: calls two closure modules.
use app.semantic_tree.active_frontend_contract
use app.profile_identity.config_name as probe_config

pub fn probe() Str {
    let a = active_frontend_contract()
    return probe_config() + "/" + a
}

pub fn main() int { return 0 }
"""
GHOST = """\
// use app.ghost.thing
pub fn ghost() Str {
    return "use app.ghost.in.string"
}

pub fn ghost_two() int { return 1 }
"""
MISSING = "use app.absent_mod.nothing\n\npub fn main() int { return 0 }\n"
DUP = ("use app.paged.paged_len\nuse app.paged.paged_len as paged_len\n\n"
       "pub fn main() int { return 0 }\n")
UNSUPPORTED = "use std.text.split: a, b\nuse super.x\n\npub fn main() int { return 0 }\n"
ENTRIES_TEXT = {"m5_probe": PROBE, "m5_ghost": GHOST, "m5_missing": MISSING,
                "m5_dup": DUP, "m5_unsupported": UNSUPPORTED}

ENV = {k: v for k, v in os.environ.items() if k != "RUSTC_WRAPPER"}


class PreparationFailure(Exception):
    pass


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def git_head(repo: Path) -> str:
    return subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True,
                          text=True, check=True).stdout.strip()


def run(command, cwd=None, check=True):
    done = subprocess.run([str(c) for c in command], cwd=cwd, env=ENV, capture_output=True,
                          text=True)
    if check and done.returncode != 0:
        raise AssertionError(f"{command} exited {done.returncode}\n{done.stderr[-2000:]}")
    return done


def checker(*args, cwd=None):
    return run([sys.executable, SCRIPT, *args], cwd=cwd, check=False)


def load_summary(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def kinds(summary: dict, bucket: str) -> list[str]:
    return [item["kind"] for item in summary[bucket]]


# ---------------------------------------------------------------- preparation

def prepare():
    if not ARTIFACTS.is_dir():
        ARTIFACTS.mkdir(parents=True)
    head = git_head(REPO)
    target = REPO / "target" / "debug"
    started = time.time()
    run(["cargo", "build", "--offline", "--locked", "-p", "ace-aac-syntax-conformance",
         "--features", "m4-generated-driver", "--bin", "prepare-m4-profile",
         "--example", "m5-module-inputs"], cwd=REPO)
    build = time.time() - started
    prepare_bin = target / "prepare-m4-profile"
    example = target / "examples" / "m5-module-inputs"
    ASM.mkdir(parents=True, exist_ok=True)
    ENTRIES.mkdir(parents=True, exist_ok=True)
    for name, text in ENTRIES_TEXT.items():
        (ENTRIES / f"{name}.at").write_text(text, encoding="utf-8")
    for config in ("aac", "auto-plain"):
        out = ASM / config
        if out.exists():
            shutil.rmtree(out)
        run([prepare_bin, config, out])
    started = time.time()
    run([example, f"aac={ASM / 'aac'}", f"auto-plain={ASM / 'auto-plain'}",
         "--out", ARTIFACTS / "report.json"])
    report = time.time() - started
    if COPY.exists():
        shutil.rmtree(COPY)
    COPY.mkdir()
    started = time.time()
    archive = subprocess.Popen(["git", "archive", "HEAD"], cwd=REPO, stdout=subprocess.PIPE)
    subprocess.run(["tar", "-x", "-C", str(COPY)], stdin=archive.stdout, check=True)
    archive.wait()
    export = time.time() - started
    receipt = {
        "head": head,
        "example_sha256": sha256(example),
        "prepare_bin_sha256": sha256(prepare_bin),
        "script_sha256": sha256(SCRIPT),
        "copy_head": head,
        "assembled": {c: {p.name: sha256(p) for p in sorted((ASM / c).iterdir())}
                      for c in ("aac", "auto-plain")},
        "seconds": {"build": round(build, 3), "report": round(report, 3),
                    "export": round(export, 3)},
    }
    PREP.write_text(json.dumps(receipt, indent=1) + "\n", encoding="utf-8")
    print(json.dumps({"prepared": str(ARTIFACTS), **receipt["seconds"]}))


def require_preparation():
    if not PREP.is_file():
        raise PreparationFailure(
            f"preparation receipt is missing: {PREP}; run "
            f"`python3 scripts/test_aace_module_dependencies.py --prepare` first")
    receipt = json.loads(PREP.read_text(encoding="utf-8"))
    if receipt["head"] != git_head(REPO):
        raise PreparationFailure("repository HEAD changed since preparation; prepare again")
    example = REPO / "target/debug/examples/m5-module-inputs"
    if not example.is_file() or sha256(example) != receipt["example_sha256"]:
        raise PreparationFailure("example binary is missing or differs from the receipt")
    if sha256(SCRIPT) != receipt["script_sha256"]:
        raise PreparationFailure("the dependency script changed since preparation")
    for config, files in receipt["assembled"].items():
        for name, digest in files.items():
            if sha256(ASM / config / name) != digest:
                raise PreparationFailure(f"assembled {config}/{name} changed since preparation")
    return receipt


# ---------------------------------------------------------------- tests

class TextScan(unittest.TestCase):
    """The independent `use` scanner and its agreement with the real binder."""

    def test_scan_ignores_comment_and_string_text(self):
        spec = load_module()
        source = ('// use app.ghost.line\n'
                  '/* use app.ghost.block */\n'
                  'pub fn f() Str {\n'
                  '    let s = "use app.ghost.string \\" use app.ghost.escape"\n'
                  '    return s\n'
                  '}\n'
                  'use app.real.symbol\n')
        imports, problems = spec.scan_uses(source)
        self.assertEqual(problems, [])
        self.assertEqual([(i["path"], i["alias"], i["line"]) for i in imports],
                         [(["app", "real", "symbol"], None, 7)])

    def test_scan_reports_unsupported_duplicate_and_missing(self):
        spec = load_module()
        source = ("use std.text.split: a, b\n"
                  "use super.x\n"
                  "use app.paged.paged_len\n"
                  "use app.paged.paged_len as paged_len\n"
                  "use app.absent_mod.fn\n")
        imports, problems = spec.scan_uses(source)
        self.assertEqual([i["form"] for i in imports],
                         ["unsupported", "path", "path", "path", "path"])
        self.assertEqual(problems, [])
        units = {f"app::{s}": {} for s in ("paged",)}
        row = spec.analyse_unit("app::m5", "entry", imports, [], set(units), None)
        found = sorted(p["kind"] for p in row["problems"])
        self.assertEqual(found, ["import.duplicate", "import.missing",
                                 "import.unsupported", "import.unsupported"])

    def test_real_closure_scan_equals_binder_imports(self):
        report = json.loads((ARTIFACTS / "report.json").read_text(encoding="utf-8"))
        spec = load_module()
        total = 0
        for profile in report["profiles"]:
            directory = ASM / profile["config"]
            binder = {u["key"]: u for u in profile["units"]}
            for unit in profile["units"]:
                if unit["origin"] != "closure":
                    continue
                name = unit["key"].split("::")[1] + ".at"
                source = (directory / name).read_text(encoding="utf-8")
                uses, lexical = spec.scan_uses(source)
                self.assertEqual(lexical, [], f"{name}")
                mine = sorted((".".join(u["path"]), u["alias"]) for u in uses)
                theirs = sorted((".".join(i["path"]), i["alias"]) for i in binder[unit["key"]]["imports"])
                self.assertEqual(mine, theirs, f"{profile['config']}/{name}")
                total += len(mine)
        self.assertEqual(total, 2 * 232, "230 internal and 2 external imports per profile")


class CargoRules(unittest.TestCase):
    """Layering rules over real cargo resolution in an exported copy."""

    def setUp(self):
        require_preparation()
        self.copy = COPY

    def insert(self, manifest, section, line):
        path = self.copy / manifest
        original = path.read_text(encoding="utf-8")
        header = f"[{section}]\n"
        if header in original:
            path.write_text(original.replace(header, header + line, 1), encoding="utf-8")
        else:
            path.write_text(original + "\n" + header + line, encoding="utf-8")
        def restore():
            path.write_text(original, encoding="utf-8")
        self.addCleanup(restore)
        return restore

    def add_mid(self, name, dep, rel, section="dependencies"):
        d = self.copy / "crates" / name.replace("ace-", "").replace("auto-", "")
        d.mkdir(exist_ok=True)
        self.addCleanup(shutil.rmtree, d, True)
        (d / "Cargo.toml").write_text(
            f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\npublish = false\n\n'
            f"[lib]\npath = \"lib.rs\"\n\n[{section}]\n{dep} = {{ path = \"{rel}\" }}\n",
            encoding="utf-8")
        (d / "lib.rs").write_text("pub fn probe() {}\n", encoding="utf-8")
        if section == "build-dependencies":
            (d / "build.rs").write_text("fn main() {}\n", encoding="utf-8")
        return "../" + d.name

    def test_baseline_copy_passes(self):
        done = checker("--repo", self.copy, "--no-calls")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("ace-source-cte: normal=20 build=20 dev=20 test-only=[]", done.stdout)

    def test_tree_and_metadata_agree_for_the_cte_root(self):
        done = checker("--repo", self.copy, "--no-calls", "--graph-out", ARTIFACTS / "t-graph.json")
        self.assertEqual(done.returncode, 0, done.stdout)
        graph = json.loads((ARTIFACTS / "t-graph.json").read_text(encoding="utf-8"))
        tree = graph["cargo"]["tree_check"]
        self.assertEqual(tree["tree_only"], [])
        self.assertEqual(tree["metadata_only"], [])
        self.assertEqual(tree["tree_in_repo_edges"], tree["metadata_in_repo_edges"])
        self.assertGreater(tree["tree_in_repo_edges"], 30)

    def test_test_only_edges_are_not_product_dependencies(self):
        done = checker("--repo", self.copy, "--no-calls", "--graph-out", ARTIFACTS / "t-graph.json")
        self.assertEqual(done.returncode, 0, done.stdout)
        roots = json.loads((ARTIFACTS / "t-graph.json").read_text(encoding="utf-8"))["cargo"]["roots"]["roots"]
        av = roots["ace-av"]
        self.assertIn("crates/a2x-rust", av["test_only"])
        self.assertIn("crates/native", av["test_only"])
        self.assertNotIn("crates/a2x-rust", av["normal"]["in_repo"])
        self.assertNotIn("crates/native", av["normal"]["in_repo"])
        self.assertEqual(roots["auto-host-runtime"]["test_only"], [])

    def test_reverse_edges_the_resolver_rejects_keep_the_original_error(self):
        cases = [
            ("ace-source-cte", "crates/source-cte/Cargo.toml", "ace-av", "../av", "dependencies"),
            ("auto-host-runtime", "crates/auto-host-runtime/Cargo.toml",
             "auto-lang-ace-host", "../auto-lang-ace-host", "dependencies"),
        ]
        for crate, manifest, dep, rel, section in cases:
            with self.subTest(crate=crate, dep=dep):
                restore = self.insert(manifest, section, f'{dep} = {{ path = "{rel}" }}\n')
                try:
                    done = checker("--repo", self.copy, "--no-calls")
                finally:
                    restore()
                self.assertEqual(done.returncode, 1, done.stdout)
                self.assertEqual(done.stdout.splitlines()[0].split(": ")[1], "unresolved")
                self.assertIn("cyclic package dependency", done.stdout)
                self.assertIn(f"package `{crate} v", done.stdout)
                self.assertNotIn("VIOLATION", done.stdout)
        rel = self.add_mid("ace-m5-mid", "ace-native", "../native")
        restore = self.insert("crates/source-cte/Cargo.toml", "dependencies",
                              f'ace-m5-mid = {{ path = "{rel}" }}\n')
        try:
            done = checker("--repo", self.copy, "--no-calls")
        finally:
            restore()
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertIn("cyclic package dependency", done.stdout)
        restore = self.insert("crates/source-query/Cargo.toml", "dependencies",
                              'ace-source-cte = { path = "../source-cte" }\n')
        try:
            done = checker("--repo", self.copy, "--no-calls")
        finally:
            restore()
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertIn("package `ace-source-query v", done.stdout)

    def capture_unlocked(self, manifest, dep, rel):
        """Insert one dev-kind reverse edge and capture cargo's real answer.

        A new dev edge changes the copy's own lock file, so the capture is
        unlocked; the copy is material, the repository lock is never touched.
        """
        self.restore_insert = self.insert(manifest, "dev-dependencies",
                                          f'{dep} = {{ path = "{rel}" }}\n')
        lock = self.copy / "Cargo.lock"
        self.addCleanup(lock.write_bytes, lock.read_bytes())
        meta = run(["cargo", "metadata", "--offline", "--format-version", "1"], cwd=self.copy)
        self.assertEqual(meta.returncode, 0, meta.stderr[-800:])
        tree = run(["cargo", "tree", "--offline", "-p", "ace-source-cte", "-e", "normal"],
                   cwd=self.copy)
        self.assertEqual(tree.returncode, 0, tree.stderr[-800:])
        (ARTIFACTS / "t-meta.json").write_text(meta.stdout, encoding="utf-8")
        (ARTIFACTS / "t-tree.txt").write_text(tree.stdout, encoding="utf-8")

    def check_captured(self, *extra, out="t-rule.json"):
        return checker("--repo", self.copy, "--no-calls", "--metadata", ARTIFACTS / "t-meta.json",
                       "--tree", ARTIFACTS / "t-tree.txt", "--summary-out", ARTIFACTS / out, *extra)

    RESOLVABLE = [
        ("crates/source-cte/Cargo.toml", "ace-av", "../av", "L01", "ace-source-cte", "ace-av"),
        ("crates/source-cte/Cargo.toml", "ace-native", "../native", "L02", "ace-source-cte",
         "ace-native"),
        ("crates/source-query/Cargo.toml", "ace-source-cte", "../source-cte", "L03",
         "ace-source-query", "ace-source-cte"),
        ("crates/auto-host-runtime/Cargo.toml", "auto-lang-ace-host", "../auto-lang-ace-host",
         "L04", "auto-host-runtime", "auto-lang-ace-host"),
        # the same cited whitelist also forbids the ace-comptime* probes
        ("crates/source-cte/Cargo.toml", "ace-comptime", "../comptime", "L02",
         "ace-source-cte", "ace-comptime"),
    ]

    def assert_resolvable(self, index, expected_hits=1):
        manifest, dep, rel, rule, start, end = self.RESOLVABLE[index]
        self.capture_unlocked(manifest, dep, rel)
        self.restore_insert()
        done = self.check_captured()
        self.assertEqual(done.returncode, 1, done.stdout)
        summary = load_summary(ARTIFACTS / "t-rule.json")
        hits = [v for v in summary["violations"] if v["rule"] == rule]
        self.assertEqual(len(hits), expected_hits, done.stdout)
        hit = [v for v in hits if v["end"] == end][0]
        self.assertEqual((hit["start"], hit["end"]), (start, end))
        self.assertEqual(hit["path"][0]["from"], start)
        self.assertEqual(hit["path"][0]["conditions"][0]["kind"], "dev")
        self.assertEqual(hit["path"][-1]["to"], end)
        self.assertIn(f"VIOLATION {rule} {start} -> {end}", done.stdout)
        self.assertIn("reason:", done.stdout)
        return summary

    def test_resolvable_cte_to_av_reports_start_end_and_path(self):
        self.assert_resolvable(0)

    def test_resolvable_cte_to_native_reports_start_end_and_path(self):
        self.assert_resolvable(1)

    def test_resolvable_query_to_cte_reports_start_end_and_path(self):
        # the reverse edge also drags the rest of the consumer layer in
        self.assert_resolvable(2, expected_hits=2)

    def test_resolvable_facade_to_implementation_reports_start_end_and_path(self):
        self.assert_resolvable(3)

    def test_resolvable_cte_to_comptime_probe_reports_start_end_and_path(self):
        summary = self.assert_resolvable(4, expected_hits=4)
        self.assertEqual({v["end"] for v in summary["violations"] if v["rule"] == "L02"},
                         {"ace-comptime", "ace-comptime-contract", "ace-comptime-core",
                          "ace-native"})

    def test_removing_only_the_rule_lets_the_counterexample_pass(self):
        manifest, dep, rel, rule, start, end = self.RESOLVABLE[0]
        self.capture_unlocked(manifest, dep, rel)
        self.restore_insert()
        self.assertEqual(self.check_captured().returncode, 1)
        done = self.check_captured("--disable-rules", "L01")
        self.assertEqual(done.returncode, 0, done.stdout)
        done = self.check_captured("--disable-rules", "L02")  # another rule is not enough
        self.assertEqual(done.returncode, 1, done.stdout)

    def test_relocated_root_keeps_repository_relative_paths(self):
        here = checker("--no-calls", "--graph-out", ARTIFACTS / "t-here.json")
        there = checker("--repo", self.copy, "--no-calls", "--graph-out", ARTIFACTS / "t-there.json")
        self.assertEqual(here.returncode, 0, here.stdout + here.stderr)
        self.assertEqual(there.returncode, 0, there.stdout + there.stderr)
        a = json.loads((ARTIFACTS / "t-here.json").read_text(encoding="utf-8"))["cargo"]
        b = json.loads((ARTIFACTS / "t-there.json").read_text(encoding="utf-8"))["cargo"]
        self.assertEqual(a, b)
        for root in a["roots"]["roots"].values():
            for kind in ("normal", "build", "dev"):
                self.assertFalse(any(p.startswith("/") for p in root[kind]["in_repo"]))


class Assembly(unittest.TestCase):
    """Real assemblies, real binder verdicts and the three rejection classes."""

    def setUp(self):
        self.receipt = require_preparation()
        self.example = REPO / "target/debug/examples/m5-module-inputs"

    def example_report(self, name, config="auto-plain", assembled=None, entry=None):
        out = ARTIFACTS / f"t-{name}.json"
        command = [self.example, f"{config}={assembled or ASM / config}"]
        if entry:
            command += ["--entry", f"{config}={entry}"]
        command += ["--out", out]
        started = time.time()
        run(command)
        return out, time.time() - started

    def copy_assembly(self, name, config):
        target = ARTIFACTS / "t-asm" / name
        if target.exists():
            shutil.rmtree(target)
        shutil.copytree(ASM / config, target)
        self.addCleanup(lambda: shutil.rmtree(target, ignore_errors=True))
        return target

    def test_legal_entry_is_bound_and_adds_real_call_edges(self):
        out, _ = self.example_report("probe", entry=ENTRIES / "m5_probe.at")
        done = checker("--no-cargo", "--no-calls", "--report", out, "--graph-out", ARTIFACTS / "t-probe-graph.json")
        self.assertEqual(done.returncode, 0, done.stdout)
        graph = json.loads((ARTIFACTS / "t-probe-graph.json").read_text(encoding="utf-8"))
        profile = graph["auto"]["profiles"][0]
        self.assertEqual(profile["binder"]["status"], "accepted")
        pairs = {(c["from"], c["to"]) for c in profile["calls"]}
        self.assertIn(("app::m5_probe", "app::semantic_tree"), pairs)
        self.assertIn(("app::m5_probe", "app::profile_identity"), pairs)
        edges = {e["to"] for u in profile["units"] if u["key"] == "app::m5_probe"
                 for e in u["import_edges"]}
        self.assertEqual(edges, {"app::semantic_tree", "app::profile_identity"})
        self.assertEqual(profile["calls"] and [c for c in profile["calls"]
                                               if c["to"] == "app::profile_identity"
                                               and c["from"] != "app::m5_probe"], [])

    def test_imports_inside_comments_and_strings_make_no_edge(self):
        out, _ = self.example_report("ghost", entry=ENTRIES / "m5_ghost.at")
        done = checker("--no-cargo", "--no-calls", "--report", out)
        self.assertEqual(done.returncode, 0, done.stdout)
        self.assertNotIn("ghost", done.stdout)
        report = json.loads(out.read_text(encoding="utf-8"))["profiles"][0]
        unit = [u for u in report["units"] if u["key"] == "app::m5_ghost"][0]
        self.assertEqual(unit["imports"], [])

    def test_missing_import_is_a_graph_check_rejection(self):
        out, _ = self.example_report("missing", entry=ENTRIES / "m5_missing.at")
        done = checker("--no-cargo", "--no-calls", "--report", out,
                       "--summary-out", ARTIFACTS / "t-missing.json")
        self.assertEqual(done.returncode, 1, done.stdout)
        summary = load_summary(ARTIFACTS / "t-missing.json")
        self.assertIn("binder.rejected", kinds(summary, "violations"))
        gaps = [g for g in summary["gaps"] if g["kind"] == "import.missing"]
        self.assertEqual([g["text"] for g in gaps], ["app::absent_mod"])
        rejected = [v for v in summary["violations"] if v["kind"] == "binder.rejected"][0]
        self.assertEqual(rejected["detail"]["code"], "source.module-missing")

    def test_duplicate_and_unsupported_imports_are_reported(self):
        out, _ = self.example_report("dup", entry=ENTRIES / "m5_dup.at")
        done = checker("--no-cargo", "--no-calls", "--report", out,
                       "--summary-out", ARTIFACTS / "t-dup.json")
        self.assertEqual(done.returncode, 1, done.stdout)
        summary = load_summary(ARTIFACTS / "t-dup.json")
        self.assertEqual(kinds(summary, "violations"), ["binder.rejected"])
        self.assertEqual(kinds(summary, "gaps"), ["import.duplicate"])
        out, _ = self.example_report("unsupported", entry=ENTRIES / "m5_unsupported.at")
        checker("--no-cargo", "--no-calls", "--report", out,
                "--summary-out", ARTIFACTS / "t-unsupported.json")
        summary = load_summary(ARTIFACTS / "t-unsupported.json")
        self.assertEqual(kinds(summary, "gaps"), ["import.unsupported", "import.unsupported"])
        self.assertEqual(kinds(summary, "violations"), ["binder.rejected"])

    def test_deleted_module_is_an_assembly_rejection(self):
        directory = self.copy_assembly("deleted", "aac")
        (directory / "semantic_tree.at").unlink()
        out, _ = self.example_report("deleted", config="aac", assembled=directory)
        report = json.loads(out.read_text(encoding="utf-8"))["profiles"][0]
        self.assertEqual(report["assembly"]["status"], "rejected")
        self.assertIn("missing [semantic_tree.at]", report["assembly"]["error"])
        self.assertNotIn("units", report)
        done = checker("--no-cargo", "--no-calls", "--report", out, "--assembled", f"aac={directory}",
                       "--summary-out", ARTIFACTS / "t-deleted.json")
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertEqual(kinds(load_summary(ARTIFACTS / "t-deleted.json"), "violations"),
                         ["assembly.rejected"])

    def test_swapped_same_name_module_is_an_assembly_rejection(self):
        directory = self.copy_assembly("swapped", "auto-plain")
        shutil.copyfile(ASM / "aac" / "aace_gen_parser.at", directory / "aace_gen_parser.at")
        out, _ = self.example_report("swapped", assembled=directory)
        report = json.loads(out.read_text(encoding="utf-8"))["profiles"][0]
        self.assertEqual(report["assembly"]["status"], "rejected")
        done = checker("--no-cargo", "--no-calls", "--report", out)
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertIn("assembly.rejected", done.stdout)
        self.assertNotIn("binder.rejected", done.stdout)
        # The same files under the other configuration label are refused too.
        out, _ = self.example_report("mislabelled", config="aac", assembled=ASM / "auto-plain")
        report = json.loads(out.read_text(encoding="utf-8"))["profiles"][0]
        self.assertEqual(report["assembly"]["status"], "rejected")

    def test_stale_report_is_a_graph_check_rejection_and_recovers(self):
        directory = self.copy_assembly("stale", "auto-plain")
        path = directory / "semantic_tree.at"
        path.write_text("// edited after the report was captured\n" + path.read_text(encoding="utf-8"),
                        encoding="utf-8")
        done = checker("--no-cargo", "--no-calls", "--report", ARTIFACTS / "report.json",
                       "--assembled", f"auto-plain={directory}", "--summary-out", ARTIFACTS / "t-stale.json")
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertEqual(kinds(load_summary(ARTIFACTS / "t-stale.json"), "violations"),
                         ["closure.stale"])
        # aac still matches; restoring the file makes the same report pass again
        shutil.copyfile(ASM / "auto-plain" / "semantic_tree.at", path)
        done = checker("--no-cargo", "--no-calls", "--report", ARTIFACTS / "report.json",
                       "--assembled", f"auto-plain={directory}")
        self.assertEqual(done.returncode, 0, done.stdout)

    def test_stale_call_site_fails_then_recovers(self):
        text = GUIDE.read_text(encoding="utf-8")
        broken = text.replace("pub fn exchange(", "pub fn exchange_removed(")
        self.assertNotEqual(broken, text)
        copy = ARTIFACTS / "t-guide.md"
        copy.write_text(broken, encoding="utf-8")
        done = checker("--no-cargo", "--call-sites", copy,
                       "--summary-out", ARTIFACTS / "t-callsite.json")
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertEqual(kinds(load_summary(ARTIFACTS / "t-callsite.json"), "violations"),
                         ["callsite.stale"])
        copy.write_text(text, encoding="utf-8")
        done = checker("--no-cargo", "--call-sites", copy)
        self.assertEqual(done.returncode, 0, done.stdout)

    def test_the_guide_list_passes_against_this_source_tree(self):
        done = checker("--no-cargo", "--summary-out", ARTIFACTS / "t-guide-pass.json")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("37 call sites", done.stdout)


def load_module():
    import importlib.util
    spec = importlib.util.spec_from_file_location("aace_module_dependencies", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class TimedResult(unittest.TextTestResult):
    """Prints each case's wall time and fails any case above the 10 s limit."""

    def startTest(self, test):
        self.started = time.time()
        self.failed = 0
        super().startTest(test)

    def addFailure(self, test, err):
        self.failed += 1
        super().addFailure(test, err)

    def addError(self, test, err):
        self.failed += 1
        super().addError(test, err)

    def addSubTest(self, test, subtest, err):
        if err is not None:
            self.failed += 1
        super().addSubTest(test, subtest, err)

    def stopTest(self, test):
        elapsed = time.time() - self.started
        name = test.id().split(".")[-1]
        if elapsed > LIMIT:
            self.failed += 1
            self.failures.append((test, (f"over the {LIMIT} s limit: {elapsed:.3f} s",)))
            print(f"  {elapsed:7.3f}s  {name:70s} OVER LIMIT", flush=True)
        else:
            print(f"  {elapsed:7.3f}s  {name:70s} "
                  f"{'FAIL' if self.failed else 'PASS'}", flush=True)
        super().stopTest(test)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--prepare", action="store_true")
    options, unittest_args = parser.parse_known_args()
    if options.prepare:
        prepare()
        return 0
    started = time.time()
    try:
        require_preparation()
    except PreparationFailure as failure:
        print(f"PREPARATION FAILURE: {failure}")
        return 3
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules["__main__"])
    result = unittest.TextTestRunner(verbosity=0, resultclass=TimedResult).run(suite)
    print(f"cases={result.testsRun} failures={len(result.failures)} errors={len(result.errors)} "
          f"wall={time.time() - started:.3f}s")
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
