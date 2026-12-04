#!/usr/bin/env python3
"""Generate or verify docs/specs/stdlib/reference/ace-stdlib-api-reference.md."""

from __future__ import annotations

import argparse
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent
OUT_PATH = ROOT / "docs" / "specs" / "stdlib" / "reference" / "ace-stdlib-api-reference.md"

PUB_FN_RE = re.compile(r"^pub\s+fn\s+([A-Za-z0-9_]+\s*\([^)]*\)[^{\n]*)")
AVC_SIG_RE = re.compile(r"^(?:int|bool|void|int32_t|int64_t|uint64_t)\s+(avc_[A-Za-z0-9_]+\s*\([^;]+\));")


def extract_auto_module(path: Path) -> tuple[list[str], list[str]]:
    lines = path.read_text(encoding="utf-8").splitlines()
    docs: list[str] = []
    for line in lines[:12]:
        s = line.strip()
        if s.startswith("//"):
            docs.append(s.lstrip("/ ").strip())
        elif s == "":
            continue
        else:
            break
    sigs: list[str] = []
    for line in lines:
        m = PUB_FN_RE.match(line.strip())
        if m:
            sigs.append("pub fn " + m.group(1).strip().rstrip("{").strip())
    return ([d for d in docs if d], sigs)


def extract_avc_module(path: Path) -> tuple[list[str], list[str]]:
    text = path.read_text(encoding="utf-8")
    docs: list[str] = []
    for line in text.splitlines()[:8]:
        s = line.strip()
        if s.startswith("//"):
            docs.append(s.lstrip("/ ").strip())
    sigs: list[str] = []
    if "// --- HEADER ---" in text and "// --- IMPL ---" in text:
        hdr = text.split("// --- HEADER ---", 1)[1].split("// --- IMPL ---", 1)[0]
        for line in hdr.splitlines():
            m = AVC_SIG_RE.match(line.strip())
            if m:
                sigs.append(line.strip().rstrip(";"))
    return ([d for d in docs if d], sigs)


def render() -> str:
    out: list[str] = [
        "# ACE 标准库全量 API 参考（自动生成）",
        "",
        "> 由 `scripts/gen_ace_stdlib_api_docs.py` 从 `stdlib/ace/{asm,sys,avc}/*.at` 确定性生成；",
        "> `python scripts/gen_ace_stdlib_api_docs.py --check` 强制校验零漂移（PLAN-1235）。",
        "",
    ]

    sections = [
        ("1. L0/L2/L3 纯 Auto 装配模块（`stdlib/ace/asm/`，零 OS 依赖）", ROOT / "stdlib" / "ace" / "asm", "std.", extract_auto_module),
        ("2. L1 系统与宿主服务模块（`stdlib/ace/sys/`）", ROOT / "stdlib" / "ace" / "sys", "std.", extract_auto_module),
        ("3. L1 AV/C 原生 Provider 骨架（`stdlib/ace/avc/`）", ROOT / "stdlib" / "ace" / "avc", "avc/", extract_avc_module),
    ]

    total_mods = 0
    total_fns = 0
    for title, folder, prefix, extractor in sections:
        out.append(f"## {title}")
        out.append("")
        files = sorted(folder.glob("*.at"), key=lambda p: p.name)
        for p in files:
            total_mods += 1
            mod_id = p.name[:-3] if not p.name.endswith(".c.at") else p.name[:-5]
            docs, sigs = extractor(p)
            total_fns += len(sigs)
            rel = p.relative_to(ROOT).as_posix()
            out.append(f"### `{prefix}{mod_id}` (`{rel}`)")
            out.append("")
            if docs:
                out.append("> " + " ".join(docs[:2]))
                out.append("")
            if sigs:
                out.append("```auto")
                out.extend(sigs)
                out.append("```")
            else:
                out.append("_（无公开导出函数）_")
            out.append("")

    out.insert(4, f"> 统计：共 **{total_mods}** 个模块文件、**{total_fns}** 个公开导出函数/原型。")
    out.insert(5, "")
    return "\n".join(out).rstrip() + "\n"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="Verify generated output matches file")
    args = parser.parse_args()

    generated = render()
    if args.check:
        if not OUT_PATH.exists():
            print(f"MISSING: {OUT_PATH}", file=sys.stderr)
            return 1
        current = OUT_PATH.read_text(encoding="utf-8")
        if current != generated:
            print(f"DRIFT DETECTED: {OUT_PATH} is out of date; run scripts/gen_ace_stdlib_api_docs.py", file=sys.stderr)
            return 1
        print(f"OK: {OUT_PATH.relative_to(ROOT).as_posix()} is up to date ({len(generated)} bytes)")
        return 0

    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text(generated, encoding="utf-8")
    print(f"GENERATED: {OUT_PATH.relative_to(ROOT).as_posix()} ({len(generated)} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
