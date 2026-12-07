#!/usr/bin/env python3
"""Cross-compile and verify PLAN-1219 (avc, avrs, ffi_frame) on Linux VM (192.168.29.131)."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
AVC_DIR = ROOT / "stdlib" / "ace" / "avc"
AVRS_DIR = ROOT / "stdlib" / "ace" / "avrs"
ZIG_TARGET = "x86_64-linux-musl"
RUST_TARGET = "x86_64-unknown-linux-musl"
VM_HOST = "visus@192.168.29.131"
VM_DIR = "/home/visus/plan-artifacts/plan-1219"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def check_elf64_x86_64(path: Path) -> None:
    data = path.read_bytes()
    if len(data) < 20 or data[:4] != b"\x7fELF" or data[4] != 2:
        raise RuntimeError(f"{path} is not ELF64")
    machine = int.from_bytes(data[18:20], "little")
    if machine != 62:
        raise RuntimeError(f"{path} machine={machine}, expected x86_64 (62)")


def make_zig_cc(work: Path) -> Path:
    zig = shutil.which("zig")
    if not zig:
        raise RuntimeError("zig not found in PATH")
    cc = work / "zig-cc.cmd"
    cc.write_text(f'@"{zig}" cc -target {ZIG_TARGET} %*\n', encoding="ascii")
    return cc


def build_avc_linux(work: Path, out_dir: Path) -> Path:
    src_dir = work / "avc_src"
    src_dir.mkdir(parents=True, exist_ok=True)
    header_lines = [
        f"// auto-ffi-c provider avc/1 target={RUST_TARGET}",
        "typedef unsigned char uint8_t;",
        "typedef unsigned long long uint64_t;",
        "typedef int int32_t;",
        "typedef unsigned char bool;",
        "",
    ]
    forwarder_lines = ['#include "avc.h"', ""]
    impl_lines = [
        "#ifndef _WIN32",
        "#define _POSIX_C_SOURCE 200809L",
        "#endif",
        "#include <stddef.h>",
        "#include <stdint.h>",
        "#include <stdio.h>",
        "#include <stdlib.h>",
        "#include <string.h>",
        "#include <errno.h>",
        "#include <fcntl.h>",
        "#include <sys/stat.h>",
        "#include <time.h>",
        "#include <unistd.h>",
        "",
        "typedef unsigned char bool;",
        "",
        "static int avc_copy_cstr(const uint8_t* data, uint64_t len, char* out, size_t cap) {",
        "    if (!data && len > 0) return -1;",
        "    if (len == 0) return -2;",
        "    if (len >= cap) return -9;",
        "    for (uint64_t i = 0; i < len; ++i) {",
        "        if (data[i] == 0) return -7;",
        "        out[i] = (char)data[i];",
        "    }",
        "    out[len] = '\\0';",
        "    return 0;",
        "}",
        "",
        "static int avc_copy_env_name(const uint8_t* data, uint64_t len, char* out, size_t cap) {",
        "    int rc = avc_copy_cstr(data, len, out, cap);",
        "    if (rc != 0) return rc;",
        "    for (uint64_t i = 0; i < len; ++i) {",
        "        if (out[i] == '=') return -7;",
        "    }",
        "    return 0;",
        "}",
        "",
    ]

    for mod in ("env", "fs", "io", "net", "process", "rand", "time", "thread", "udp", "ipc", "dns", "dl"):
        raw = (AVC_DIR / f"{mod}.c.at").read_text(encoding="utf-8")
        _, after_hdr = raw.split("// --- HEADER ---", 1)
        hdr_part, impl_part = after_hdr.split("// --- IMPL ---", 1)
        header_lines.append(hdr_part.strip())
        header_lines.append("")
        impl_lines.append(impl_part.strip())
        impl_lines.append("")
        for line in hdr_part.splitlines():
            t = line.strip()
            if not t or t.startswith("//") or "__avc_" in t or not t.endswith(";"):
                continue
            sig = t[:-1]
            open_idx = sig.find("(")
            close_idx = sig.rfind(")")
            head = sig[:open_idx].strip()
            ret_ty, fn_name = head.rsplit(" ", 1)
            params_str = sig[open_idx + 1 : close_idx].strip()
            args = []
            if params_str and params_str != "void":
                for p in params_str.split(","):
                    args.append(p.strip().split()[-1])
            forwarder_lines.append(f"{ret_ty} {fn_name}({params_str}) {{")
            forwarder_lines.append(f"    return __{fn_name}_impl({', '.join(args)});")
            forwarder_lines.append("}")

    (src_dir / "avc.h").write_text("\n".join(header_lines) + "\n", encoding="utf-8")
    (src_dir / "avc.c").write_text("\n".join(forwarder_lines) + "\n", encoding="utf-8")
    (src_dir / "avc_impl.c").write_text("\n".join(impl_lines) + "\n", encoding="utf-8")

    driver = r'''
#include "avc.h"
#include <stdio.h>
#include <string.h>

int main(void) {
    const char* p = "/tmp/avc_linux_1219.bin";
    const uint8_t* pu = (const uint8_t*)p;
    uint64_t plen = (uint64_t)strlen(p);

    if (avc_file_write_byte(pu, plen, 65) != 0) return 1;
    if (avc_file_append_byte(pu, plen, 228) != 0) return 2;
    if (avc_file_append_byte(pu, plen, 0) != 0) return 3;
    if (avc_file_read_len(pu, plen) != 3) return 4;
    if (!avc_file_exists(pu, plen)) return 5;
    if (avc_file_read_byte(pu, plen, 0) != 65) return 6;
    if (avc_file_read_byte(pu, plen, 2) != 0) return 7;
    if (avc_file_read_byte(pu, plen, 3) != -1) return 8;
    if (avc_file_remove(pu, plen) != 0) return 9;
    if (avc_file_exists(pu, plen)) return 10;

    const uint8_t nul_p[] = {'a', '\0', 'b'};
    if (avc_file_read_len(nul_p, 3) != -7) return 11;
    if (avc_file_read_len(pu, 0) != -2) return 12;
    char over[4100];
    memset(over, 'x', sizeof(over));
    if (avc_file_read_len((const uint8_t*)over, sizeof(over)) != -9) return 13;
    const char* miss = "/tmp/avc_missing_1219.bin";
    if (avc_file_read_len((const uint8_t*)miss, (uint64_t)strlen(miss)) != -8) return 14;

    if (avc_proc_pid((const uint8_t*)"t", 1) <= 0) return 15;
    if (avc_proc_cwd_len((const uint8_t*)"t", 1) <= 0) return 16;
    if (!avc_proc_env_has((const uint8_t*)"PATH", 4)) return 17;
    if (avc_proc_env_len((const uint8_t*)"PATH", 4) <= 0) return 18;
    const char* unset = "AUTO_AVC_UNSET_1219";
    if (avc_proc_env_len((const uint8_t*)unset, (uint64_t)strlen(unset)) != -203) return 19;
    if (avc_proc_env_len((const uint8_t*)"BAD=X", 5) != -7) return 20;
    if (avc_proc_exit_normalize((const uint8_t*)"t", 1, 1219) != 195) return 21;

    int m1 = avc_time_mono_ms_lo((const uint8_t*)"t", 1);
    int m2 = avc_time_mono_ms_lo((const uint8_t*)"t", 1);
    int uhi = avc_time_unix_ms_hi((const uint8_t*)"t", 1);
    if (m1 == -8 || m2 == -8 || uhi <= 0) return 22;

    if (avc_thread_cpu_count((const uint8_t*)"t", 1) < 1) return 23;
    if (avc_thread_yield_now((const uint8_t*)"t", 1) != 0) return 24;
    if (avc_thread_sleep_ms((const uint8_t*)"t", 1, 1) != 0) return 25;
    if (avc_thread_sleep_ms((const uint8_t*)"t", 1, -1) != -22) return 26;
    if (avc_udp_loopback_probe((const uint8_t*)"t", 1, 0) != 4) return 27;
    if (avc_udp_loopback_probe((const uint8_t*)"t", 1, -1) != -2) return 28;
    if (avc_ipc_pipe_roundtrip((const uint8_t*)"t", 1, 1257) != 1257) return 29;
    if (avc_dns_localhost_ok((const uint8_t*)"127.0.0.1", 9) != 1) return 30;
    if (avc_dns_localhost_ok((const uint8_t*)"", 0) != -2) return 31;
    const uint8_t dns_nul[] = {'a', '\0', 'b'};
    if (avc_dns_localhost_ok(dns_nul, 3) != -7) return 32;
    int dl_rc = avc_dl_self_open_ok((const uint8_t*)"t", 1);
    if (dl_rc != 1 && dl_rc != -8) return 33;

    printf("AVC_LINUX_1219 PASS\n");
    return 0;
}
'''
    (src_dir / "main.c").write_text(driver, encoding="utf-8")

    elf = out_dir / "avc_linux_1219.elf"
    cmd = [
        "zig",
        "cc",
        "-target",
        ZIG_TARGET,
        "-std=c11",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-Wno-unused-function",
        "-I",
        str(src_dir),
        "-o",
        str(elf),
        str(src_dir / "avc.c"),
        str(src_dir / "avc_impl.c"),
        str(src_dir / "main.c"),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if res.returncode != 0:
        raise RuntimeError(f"zig cc avc failed:\n{res.stderr}")
    check_elf64_x86_64(elf)
    return elf


def build_avrs_linux(work: Path, cc: Path, out_dir: Path) -> Path:
    mods = ["str", "math", "console", "file", "env", "time", "net", "rand"]
    parts = [
        "#![allow(dead_code)]",
        "// PLAN-1219 Linux x86_64-unknown-linux-musl verification of stdlib/ace/avrs",
        "",
    ]
    for m in mods:
        parts.append(f"// --- {m}.rs.at ---")
        parts.append((AVRS_DIR / f"{m}.rs.at").read_text(encoding="utf-8"))
        parts.append("")

    parts.append(
        r'''
fn main() {
    assert_eq!(str_byte_len("A中😀\0"), 9);
    assert_eq!(char_at("A中😀\0", 1), 20013);
    assert_eq!(abs(-7), 7);
    assert_eq!(console_write("avrs-linux\n"), 11);

    let p = "/tmp/avrs_linux_1219.bin";
    assert_eq!(file_write_byte(p, 65), 0);
    assert_eq!(file_append_byte(p, 228), 0);
    assert_eq!(file_append_byte(p, 0), 0);
    assert_eq!(file_read_len(p), 3);
    assert!(file_exists(p));
    assert_eq!(file_read_byte(p, 0), 65);
    assert_eq!(file_read_byte(p, 2), 0);
    assert_eq!(file_read_byte(p, 3), -1);
    assert_eq!(file_remove(p), 0);
    assert!(!file_exists(p));
    assert_eq!(file_read_len("/tmp/missing_1219.bin"), -8);
    assert_eq!(file_read_len("/tmp/bad\0path"), -7);
    assert_eq!(file_read_len(""), -2);
    let over = "x".repeat(4100);
    assert_eq!(file_read_len(&over), -9);

    assert!(env_has("PATH"));
    assert!(env_get_len("PATH") > 0);
    assert_eq!(env_get_len("AUTO_AVRS_UNSET_1219"), -203);
    assert_eq!(env_get_len("BAD=NAME"), -7);
    assert_eq!(env_remove("BAD\0NAME"), -7);

    let clk = clock_open();
    let _lo = clock_ms_lo(&clk);
    let hi = clock_ms_hi(&clk);
    assert!(hi > 0);
    assert_eq!(clock_close(clk), 0);

    assert_eq!(net_loopback_echo("hello-linux-1219"), 16);
    let r1 = rand_next("seed", 1);
    let r2 = rand_next("seed", 2);
    assert_ne!(r1, r2);
    println!("AVRS_LINUX_1219 PASS");
}
'''
    )
    rs = work / "avrs_linux_1219.rs"
    rs.write_text("\n".join(parts), encoding="utf-8")
    elf = out_dir / "avrs_linux_1219.elf"
    cmd = [
        "rustc",
        "--edition",
        "2021",
        "--target",
        RUST_TARGET,
        "-C",
        f"linker={cc}",
        "-C",
        "linker-flavor=gcc",
        "-C",
        "link-self-contained=no",
        "-o",
        str(elf),
        str(rs),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=False)
    if res.returncode != 0:
        raise RuntimeError(f"rustc avrs failed:\n{res.stderr}")
    check_elf64_x86_64(elf)
    return elf


def run_on_vm(elves: list[Path], cleanup_vm: bool) -> dict:
    subprocess.run(
        ["ssh", "-o", "BatchMode=yes", VM_HOST, f"mkdir -p {VM_DIR}"],
        check=True,
    )
    subprocess.run(
        ["scp", "-q", *[str(e) for e in elves], f"{VM_HOST}:{VM_DIR}/"],
        check=True,
    )
    run_cmd = " && ".join(
        [
            "uname -a",
            *[f"chmod +x {VM_DIR}/{e.name} && {VM_DIR}/{e.name}" for e in elves],
        ]
    )
    t0 = time.monotonic()
    res = subprocess.run(
        ["ssh", "-o", "BatchMode=yes", VM_HOST, run_cmd],
        capture_output=True,
        text=True,
        check=False,
    )
    wall = time.monotonic() - t0
    if cleanup_vm:
        subprocess.run(
            ["ssh", "-o", "BatchMode=yes", VM_HOST, f"rm -rf {VM_DIR}"],
            check=True,
        )
    if res.returncode != 0:
        raise RuntimeError(
            f"VM execution failed (exit={res.returncode}):\nstdout:\n{res.stdout}\nstderr:\n{res.stderr}"
        )
    return {"wall_seconds": round(wall, 3), "stdout": res.stdout.strip()}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True, help="Output directory for cross-compiled ELFs")
    ap.add_argument("--run-vm", action="store_true", help="scp & execute on Linux VM")
    ap.add_argument("--cleanup-vm", action="store_true", help="Remove /home/visus/plan-artifacts/plan-1219")
    args = ap.parse_args()

    out_dir = Path(args.out).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    work = out_dir / "_work"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)

    cc = make_zig_cc(work)
    avc_elf = build_avc_linux(work, out_dir)
    avrs_elf = build_avrs_linux(work, cc, out_dir)
    shutil.rmtree(work)

    report = {
        "artifacts": [
            {"name": avc_elf.name, "sha256": sha256_file(avc_elf), "bytes": avc_elf.stat().st_size},
            {"name": avrs_elf.name, "sha256": sha256_file(avrs_elf), "bytes": avrs_elf.stat().st_size},
        ]
    }
    if args.run_vm:
        report["vm"] = run_on_vm([avc_elf, avrs_elf], args.cleanup_vm)
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
