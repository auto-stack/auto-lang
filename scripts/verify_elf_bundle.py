"""C-11 handoff. Read only, including during independent verification on Station D.

Only the guest can resolve dependencies and run these programs. Never use
ldd, an emulator, a guest shell or a target executable during this check.
"""
import argparse
import hashlib
import json
import re
import struct
import sys
from pathlib import Path

import m8_sdk_package as sdk
from m8_b2_apps_host_verify import SPARK_APP_SPECS

SCHEMA = "m85.windows-amd64-preparation/1"
MANIFEST = "bundle-manifest.json"
MUSL = "x86_64-unknown-linux-musl"
BRIDGE = "sdk/bin/ace-aac-bridge.exe"
TOOLS = ("sdk/bin/aav", "sdk/bin/aa2r", "sdk/bin/aac1053-compile.exe",
         "sdk/bin/auto-parser-auto.elf", BRIDGE)
# PLAN-1519's six frozen ABC inputs. A source edit or a changed ABC is a
# new comparison, even if the corresponding Windows and Linux bytes agree.
FROZEN_ABC = {
    "counter": "d25ef26f242d2bae25aa356a76ea1b8d0c3835163d362c68ab7ee3ea5714bea4",
    "notes": "e4012b02d54235f7fddb44dee175c9dd0039e7c8dbef13aea0bc0f80f77fb076",
    "explorer": "1811266eb5981579ccb1e9bddff1fb9f655f70fd9a3444e563da63bc087b54a8",
    "launcher": "08884e14b22524ec8a683db7fea7d4f314744dbfb2d7d57b263d26ef89d199c1",
    "autoterm": "904620ec90748a2baffcfc2f2e695700ce1bb55e926cd9c45cd40028a49091c6",
    "settings": "8f2639f61f08d1faa2fa726a9f902d7c7165941a3d02fe27d410b8e7b5920fa1",
}
STATION_A = "a14e36688cdbb949fe211caa691a53a93ca04b9f3612e6079f8a75df98686d6f"
APPS = dict(counter=32, notes=47, explorer=53, launcher=61, autoterm=74, settings=88)
INTERP = "/lib64/ld-linux-x86-64.so.2"
HOST = re.compile(rb"(?i)[a-z]:[\\/](?:users|autostack|soft|windows)|/home/zpm|/mnt/[a-z]/autostack")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def inspect(data):
    def read(off, n):
        require(0 <= off <= off + n <= len(data), "file range out of bounds")
        return data[off:off + n]

    def unpack(fmt, off):
        return struct.unpack(fmt, read(off, struct.calcsize(fmt)))

    require(read(0, 7) == b"\x7fELF\x02\x01\x01", "expected ELF64 little-endian")
    kind, machine, version, entry, table = unpack("<HHIQQ", 16)
    hdr, stride, count = unpack("<HHH", 52)
    require((machine, version, hdr, stride) == (62, 1, 64, 56), "bad AMD64 header")
    require(kind in (2, 3) and 0 < count < 65535, "bad image type or header count")
    loads, dyn, interp = [], [], []
    for i in range(count):
        tag, flags, off, va, _, size, mem, align = unpack("<IIQQQQQQ", table + i * stride)
        require(off + size <= len(data), "bad segment")
        if tag == 1:  # PT_LOAD
            require(size <= mem and (align < 2 or (align & (align - 1) == 0 and (va - off) % align == 0)), "bad PT_LOAD")
            loads.append((va, va + size, off, flags))
        elif tag == 2:
            dyn.append((off, size))
        elif tag == 3:
            raw = read(off, size)
            require(raw.endswith(b"\0") and raw.count(0) == 1, "malformed PT_INTERP")
            interp.append(raw[:-1].decode("ascii"))
    require(any(lo <= entry < hi and flags & 1 for lo, hi, _, flags in loads),
            "entry is outside file-backed executable code")
    require(len(dyn) <= 1 and len(interp) <= 1, "duplicate dynamic segment or loader")

    def at(va, size):
        for lo, hi, off, _ in loads:
            if lo <= va and va + size <= hi:
                return off + va - lo
        raise ValueError("virtual address is outside file-backed segments")

    result = dict(machine=machine, elf_type={2: "ET_EXEC", 3: "ET_DYN"}[kind],
                  entry=hex(entry), entry_executable=True, interpreter=interp, dynamic=bool(dyn),
                  needed=[], rpath=[], runpath=[], version_needs={}, highest_glibc_version=None,
                  host_paths=sorted({m[0].decode("ascii") for m in HOST.finditer(data)}),
                  remapped_runner_prefix_occurrences=data.count(b"/home/runner"))
    if not dyn:
        return result

    # Use the loader's program headers and dynamic table, independent of section names.
    off, size = dyn[0]
    require(size % 16 == 0, "partial dynamic entry")
    tags = {}
    for pos in range(off, off + size, 16):
        key, value = unpack("<qQ", pos)
        if key == 0:
            break
        tags.setdefault(key, []).append(value)
    else:
        raise ValueError("missing DT_NULL")

    def one(key):
        require(len(tags.get(key, [])) == 1, f"missing or duplicate tag {key:#x}")
        return tags[key][0]

    length = one(10)  # DT_STRSZ
    strings = read(at(one(5), length), length)  # DT_STRTAB

    def name(index):
        end = strings.find(b"\0", index)
        require(end >= index, "invalid dynamic string offset")
        return strings[index:end].decode("utf8")

    for key, label in [(1, "needed"), (15, "rpath"), (29, "runpath")]:
        result[label] = [name(x) for x in tags.get(key, [])]
    if 0x6ffffffe in tags or 0x6fffffff in tags:  # DT_VERNEED, DT_VERNEEDNUM
        pointer, n = one(0x6ffffffe), one(0x6fffffff)
        require(0 < n <= len(result["needed"]), "invalid version dependency count")
        for i in range(n):
            ver, num, file_idx, aux, nxt = unpack("<HHIII", at(pointer, 16))
            lib = name(file_idx)
            require(ver == 1 and num > 0 and aux >= 16 and lib in result["needed"],
                    "invalid version requirement")
            require(lib not in result["version_needs"], "duplicate version dependency")
            versions = result["version_needs"][lib] = []
            cursor = pointer + aux
            for j in range(num):
                _, _, _, idx, step = unpack("<IHHII", at(cursor, 16))
                versions.append(name(idx))
                require(step >= 16 if j + 1 < num else step == 0, "bad Vernaux chain")
                cursor += step
            require(nxt >= 16 if i + 1 < n else nxt == 0, "bad Verneed chain")
            pointer += nxt
    glibc = [v for versions in result["version_needs"].values() for v in versions
             if re.fullmatch(r"GLIBC_\d+(?:\.\d+)+", v)]
    result["highest_glibc_version"] = max(
        glibc, key=lambda v: tuple(map(int, v[6:].split("."))), default=None)
    return result


def source_sha(files):
    return digest("".join(f"{name}\t{digest(text.encode())}\n"
                          for name, text in sorted(files.items())).encode())


def inventory(root):
    require(not any(sdk.is_link(p) for p in (root, *root.parents)), "linked root")
    files = set()

    def visit(folder):
        require(any(folder.iterdir()), f"empty directory: {folder}")
        for path in folder.iterdir():
            require(not sdk.is_link(path), f"link or reparse point: {path}")
            if path.is_dir():
                visit(path)
            else:
                require(path.is_file(), f"expected regular file: {path}")
                files.add(path.relative_to(root).as_posix())

    visit(root)
    return files


def record(root, rel, *, elf=False):
    raw = (root / rel).read_bytes()
    item = dict(rel_path=rel, size_bytes=len(raw), sha256=digest(raw))
    require(raw and not HOST.search(raw), f"{rel}: empty file or embedded build path")
    if not elf:
        require(not raw.startswith((b"MZ", b"\x7fELF")), f"{rel}: unexpected executable")
        return item
    item.update(inspect(raw))
    require(not item["rpath"] and not item["runpath"], f"{rel}: embedded loader paths")
    if rel.endswith(".aa2r.elf") or (rel == BRIDGE and item["dynamic"]):
        require(item["dynamic"] and item["interpreter"] == [INTERP],
                f"{rel}: unexpected GNU loader")
        require("libc.so.6" in item["needed"] and item["highest_glibc_version"] and
                all(re.fullmatch(r"[\w.+-]+\.so(?:\.\d+)*", lib) for lib in item["needed"]),
                f"{rel}: missing libc version or invalid library dependency")
    else:
        require(not item["dynamic"] and not item["interpreter"], f"{rel}: expected static ELF")
    return item


def contents(root, files):
    # Derive every path locally. Do not use manifest paths for file access.
    result = sdk.validate_sdk_dir(root / "sdk", sdk.GUEST_TARGET)
    require(result["valid"], f"offline SDK: {result.get('errors')}")
    sdk_paths = {p for p in files if p.startswith("sdk/")}
    require(set(TOOLS) <= sdk_paths, "incomplete toolset")
    sdk_entries = [record(root, p, elf=p in TOOLS) for p in sorted(sdk_paths)]
    expected = sdk_paths | {MANIFEST}
    apps = {}
    for app, value in APPS.items():
        prefix = f"apps/{app}/"
        sources = SPARK_APP_SPECS[app]["files"]
        row = dict(expected_value=value, same_source_sha256=source_sha(sources), sources=[])
        for name, text in sorted(sources.items()):
            rel = prefix + "src/" + name
            expected.add(rel)
            require((root / rel).read_bytes() == text.encode(), f"{app}: wrong source {name}")
            row["sources"].append(record(root, rel))
        for label, ext in [("aac_elf", ".aac.elf"), ("aa2r_elf", ".aa2r.elf"),
                           ("checked_abc", ".abc")]:
            rel = prefix + app + ext
            expected.add(rel)
            row[label] = record(root, rel, elf=ext.endswith(".elf"))
        require(row["checked_abc"]["sha256"] == FROZEN_ABC[app], f"{app}: ABC drift")
        apps[app] = row
    require(files == expected, f"file inventory mismatch: {sorted(files ^ expected)}")
    return dict(apps=apps, sdk=sdk_entries)


def audit(root, expected_commit=None, expected_sha256=None):
    root = root.absolute()
    files = inventory(root)
    raw = (root / MANIFEST).read_bytes()
    require(not HOST.search(raw), "manifest embeds host path")
    sha = digest(raw)
    require(not expected_sha256 or sha == expected_sha256, "manifest digest mismatch")
    m = json.loads(raw)
    require(m["schema"] == SCHEMA and m["target_triple"] == sdk.GUEST_TARGET and
            m["target_elf_machine"] == 62 and m["static_runner_target"] == MUSL and
            m["station_a_manifest_sha256"] == STATION_A and m["station_d_executed"] is False,
            "invalid preparation identity")
    commit = m["auto_lang_commit"]
    require(re.fullmatch(r"[a-f0-9]{40}", commit) and
            (not expected_commit or commit == expected_commit), "commit mismatch")
    require(type(m["frozen"]) is bool and (not expected_commit or m["frozen"]),
            "missing frozen checkout attestation")
    for key in ("windows_sdk_digest", "windows_cli_sha256", "emitter_sha256", "seed_digest"):
        require(re.fullmatch(r"[a-f0-9]{64}", m[key]), f"invalid {key}")
    if m["frozen"] or m["seed_manifest_sha256"] is not None:
        require(re.fullmatch(r"[a-f0-9]{64}", m["seed_manifest_sha256"]), "invalid seed pin")
    require(set(m["windows_inputs"]) == set(APPS), "wrong Windows input set")
    actual = contents(root, files)
    require(actual["apps"] == m["apps"] and actual["sdk"] == m["sdk"],
            "file metadata or digest differs from bundle manifest")
    for app, row in actual["apps"].items():
        proof = m["windows_inputs"][app]
        require(proof["value"] == row["expected_value"] and
                proof["abc_sha256"] == row["checked_abc"]["sha256"] and
                all(re.fullmatch(r"[a-f0-9]{64}", proof[key]) for key in
                    ("hir_sha256", "aa2r_input_sha256", "aa2r_manifest_sha256")),
                f"{app}: mismatched Windows inputs")
    images = [r for r in actual["sdk"] if r["rel_path"] in TOOLS]
    images += [row[key] for row in actual["apps"].values() for key in ("aac_elf", "aa2r_elf")]
    return dict(schema="m85.amd64-elf-audit/1", auto_lang_commit=commit, frozen=m["frozen"],
                manifest_sha256=sha, files_count=len(files), images=images,
                image_count=len(images), links=0, guest_executed=False,
                library_resolution_verified=False, passed=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--machine", choices=["EM_X86_64"], default="EM_X86_64")
    parser.add_argument("--expected-commit")
    parser.add_argument("--expected-sha256")
    args = parser.parse_args()
    try:
        report = audit(args.bundle, args.expected_commit, args.expected_sha256)
    except (OSError, KeyError, TypeError, ValueError, struct.error) as exc:
        print(json.dumps(dict(passed=False, error=str(exc), guest_executed=False)))
        return 1
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
