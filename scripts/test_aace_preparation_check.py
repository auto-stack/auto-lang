"""Offline negative controls for reading back the separate preparation lane."""
import json
import os
from pathlib import Path
import tempfile
import time
import unittest
from unittest.mock import patch

import aace_preparation_check as check


def transcript(child, pid=12):
    stage = child / "link" / f".arm-link-{pid}"
    args = ["--entry=_start", "-static", "--build-id=none", "--gc-sections", "-o",
            str(stage / f".tmp-mn8-elf-{pid}"), str(stage / "00-ac_start.o"),
            str(stage / "01-f_1.o"), str(stage / "02-_start.o"), str(stage / "runtime.a")]
    return (f"PLAN-1040 elf link receipt\nlinker: /ld.lld\nentry: _start\nobjs: 3\nplan1404-linux-language\n"
            f'input "ac_start" blake3={"a"*64}\ninput "f.1" blake3={"b"*64}\ninput "_start" blake3={"c"*64}\n'
            f"runtime blake3={'d'*64}\ntarget=aarch64-unknown-linux-gnu argv={json.dumps(args)}\n"
            f"version=LLD\nentry=0x42 page={os.sysconf('SC_PAGE_SIZE')} image blake3={'e'*64}\n").encode()


def manifest(child, raw):
    return check.object_manifest(raw, child, "/ld.lld", "LLD", "d"*64, "e"*64, 0x42)


def execution_trace(root, kind, n, pin, linker, link):
    child = root / f"{kind}-{n}"
    parent = root / ("seed" if n == 1 else f"compiler-{n-1}")
    rust_lld = linker.parents[1] / "rust-lld"
    link_args = json.loads(link.decode().splitlines()[-3].split(" argv=")[1])
    calls = [
        (10, ["python3", "-B", "scripts/aace_native_cycle.py", "--preparation", "--suite", "generation",
              "--root", root, "--number", str(n), "--kind", kind, *([] if n == 1 else ["--parent-sha256", pin])]),
        (n, [root / "gen-next", "--experiment-parent", parent / "experiment.json", "--target", "linux-arm64",
             "--no-cache", "--experiment-preparation", *(["--compiler-entry"] if kind == "compiler" else []),
             parent, child]),
        (20, [parent / "compiler.elf"]), (21, [root / "seed/bridge", "--worker"]),
        (22, [linker, "--version"]), (22, [rust_lld, "-flavor", "gnu", "--version"]),
        (23, [linker, *link_args]), (23, [rust_lld, "-flavor", "gnu", *link_args]),
        (24, [child / "link/aac1054-gen-next.elf"]),
    ]
    for i in list(range(1, n + 1 if kind == "compiler" else n)) * 2:
        calls.append((30 + len(calls), [root / "gen-next", "--blake3", root / f"compiler-{i}/compiler-smoke/s.abc"]))
    lines = []
    for pid, args in calls:
        exe = "/usr/bin/python3" if pid == 10 else args[0]
        lines.append(f'{pid} execve("{exe}", {json.dumps(list(map(str, args)))}, 0x1 /* 7 vars */) = 0')
    for pid in sorted({pid for pid, _ in calls} - {10}):
        code = 93 if pid == 24 and kind == "boot" else 0
        lines.append(f"10 --- SIGCHLD {{si_code=CLD_EXITED, si_pid={pid}, si_uid=1, si_status={code}, ok}} ---")
    return ("\n".join(lines) + "\n").encode()


class Controls(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns() - start)/1e9:.9f}s")

    def test_trace_identity(self):
        root = Path("/example/preparation-3600")
        linker = Path("/tools/gcc-ld/ld.lld")
        link = transcript(root / "boot-2", 2)
        raw = execution_trace(root, "boot", 2, "published", linker, link)
        args = (root, "boot", 2, "published", linker, link)
        self.assertEqual(check.trace_processes(raw, *args)["probe_pid"], 24)
        for before, after in [(b"--no-cache", b"--other"), (b"published", b"different"),
                              (b"22 execve", b"23 execve"), (b"si_status=93", b"si_status=0"),
                              (b"compiler-1/compiler.elf", b"seed/compiler.elf"), (b"22 execve", b"22 exec")]:
            with self.subTest(before=before), self.assertRaises(ValueError):
                check.trace_processes(raw.replace(before, after), *args)
        with self.assertRaises(ValueError):
            check.trace_processes(raw + raw, *args)

    def test_link_manifest(self):
        child = Path("/example/boot-2")
        original = transcript(child)
        other = child.with_name("boot-3")
        self.assertEqual(manifest(child, original), manifest(other, transcript(other, 34)))
        for old, new in [(b"objs: 3", b"objs: 2"), (b'"f.1"', b'"_start"'), (b'01-f_1', b'01-_start'),
                         (b"b"*64, b"b"*63), (b"runtime.a", b"alternate.a"), (b"boot-2", b"boot-3"),
                         (b"entry=0x42", b"entry=0x43"), (b"d"*64, b"a"*64), (b"e"*64, b"c"*64)]:
            with self.subTest(old=old), self.assertRaises(ValueError):
                manifest(child, original.replace(old, new))

    def test_equal_elf_alone_is_insufficient(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            rows, objects = {}, {}
            for name in ("boot-2", "boot-3"):
                child = root / name
                child.mkdir()
                (child / "s.abc").write_bytes(b"abc")
                (child / "boot.elf").write_bytes(b"elf")
                rows[name] = {"object_bytes": 42}
                objects[name] = manifest(child, transcript(child))
            check.compare_pair(root, "boot", rows, objects)
            for key in ("s.abc", "boot.elf"):
                path = child / key
                data = path.read_bytes()
                path.write_bytes(data[::-1])
                with self.assertRaisesRegex(ValueError, key):
                    check.compare_pair(root, "boot", rows, objects)
                path.write_bytes(data)
            rows["boot-3"]["object_bytes"] += 1
            with self.assertRaisesRegex(ValueError, "sizes"):
                check.compare_pair(root, "boot", rows, objects)
            rows["boot-3"]["object_bytes"] -= 1
            objects["boot-3"] = manifest(child, transcript(child).replace(b"b"*64, b"a"*64))
            with self.assertRaisesRegex(ValueError, "linked inputs"):
                check.compare_pair(root, "boot", rows, objects)

    def test_publication(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve() / "preparation-3600"
            child = root / "boot-2"
            child.mkdir(parents=True)
            (child / "s.abc").write_bytes(b"abc")
            (child / "boot.elf").write_bytes(b"elf")
            (child / "compile-report.txt").write_bytes(b"MIR aac.base-mir/1 3\n")
            lane = dict(parent_compile_seconds=3600, timing_eligible=False)
            rec = dict(schema="aace-preparation-generation/1", preparation=lane, parent_sha256="published",
                       probe="boot-exit=1123076701", image="boot.elf", image_sha256="elf", abc_sha256="abc",
                       source="src", grammar="g", stdlib="s", inventory_sha256="inv", link_sha256="link")
            check.cycle.write(child / "experiment.json", rec)
            pin = check.sha(child / "experiment.json")
            line = (f"experiment boot boot-exit=1123076701 compile_ms=10 bridge_ms=2 link_ms=3 probe_ms=4 "
                    f"object_bytes=5 receipt_sha256={pin}\n")
            stdout = root.parent / "boot-2.stdout"
            raw = line + json.dumps(rec)
            stdout.write_text(raw)
            with patch.object(check.cycle, "check_generation", return_value=rec) as validated:
                summary = check.cycle.accept_generation(root, 2, "boot", line, preparation=True)
                check.cycle.write(root / "boot-2.json", summary)
                row = check.check_publication(child, 2, "boot", "published")
                self.assertEqual(row["receipt"], pin)
                validated.assert_called_with(root, 2, "boot", published=pin, preparation=True)
                with self.assertRaisesRegex(ValueError, "ancestry"):
                    check.check_publication(child, 2, "boot", "not-published")
                for old, new in [(pin, "0"*64), ("compile_ms=10", "compile_ms=3"),
                                 ("3600", "900"), ("false", "true"), ("1123076701", "42")]:
                    stdout.write_text(raw.replace(old, new))
                    with self.subTest(old=old), self.assertRaises(ValueError):
                        check.check_publication(child, 2, "boot", "published")
                stdout.write_text(raw)
                (child / "experiment.json").write_bytes(b"{}")
                (root / "boot-2.pin").write_text(json.dumps(check.sha(child / "experiment.json")))
                with self.assertRaisesRegex(ValueError, "publication mismatch"):
                    check.check_publication(child, 2, "boot", "published")

    def test_three_pairs(self):
        # Simulate only the existing binary validator and command probes. Use the
        # actual producer of the per-kind JSON and independent publication pins.
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp).resolve()
            root = base / "preparation-3600"
            seed = root / "seed"
            seed.mkdir(parents=True)
            lld = base / "gcc-ld/ld.lld"
            lld.parent.mkdir()
            files = dict(gen_next=root / "gen-next", bridge=seed / "bridge",
                         runtime=seed / "collections.a", seed=seed / "compiler.elf",
                         lld=lld, rust_lld=base / "rust-lld")
            record = dict(schema="aace-preparation-seed/1", directory=str(seed),
                          preparation=dict(descendant_compile_seconds=3600, timing_eligible=False),
                          lock_sha256=check.sha(check.cycle.REPO / "Cargo.lock"))
            for key, path in files.items():
                path.write_text(key)
                record[key + "_sha256"] = check.sha(path)
            check.cycle.write(seed / "experiment.json", record)
            check.cycle.write(base / "seed.stdout", record)
            parent = check.sha(base / "seed.stdout")
            check.cycle.write(root / "seed.pin", parent)

            def validator(directory, number, kind, *, published, preparation):
                self.assertTrue(preparation)
                path = directory / f"{kind}-{number}/experiment.json"
                self.assertEqual(check.sha(path), published)
                return json.loads(path.read_bytes())

            def probe(tool, option, *args):
                if option == "--version":
                    return "LLD"
                return ("d" if args[0] == files["runtime"] else "e") * 64

            with (patch.object(check.cycle, "SEED", record["seed_sha256"]),
                  patch.object(check.cycle, "check_generation", validator),
                  patch.object(check, "capture", probe)):
                for n in (1, 2, 3):
                    for kind in ("compiler", "boot"):
                        child = root / f"{kind}-{n}"
                        child.mkdir()
                        image = kind + ".elf"
                        (child / "s.abc").write_bytes(b"abc")
                        (child / image).write_bytes(bytes(24) + b"B")
                        (child / "compile-report.txt").write_text("MIR aac.base-mir/1 3\n")
                        link = transcript(child, pid=n).replace(b"/ld.lld", str(lld).encode())
                        (child / "experiment-link.txt").write_bytes(link)
                        (base / (child.name + ".trace")).write_bytes(execution_trace(root, kind, n, parent, lld, link))
                        rec = dict(schema="aace-preparation-generation/1", parent_sha256=parent, image=image,
                                   probe=check.PROBES[kind], preparation=check.cycle.preparation_record(n),
                                   image_sha256=check.sha(child / image), abc_sha256=check.sha(child / "s.abc"),
                                   source=kind, grammar="g", stdlib="s", inventory_sha256="i", link_sha256=check.digest(link))
                        check.cycle.write(child / "experiment.json", rec)
                        pin = check.sha(child / "experiment.json")
                        line = (f"experiment {kind} {rec['probe']} compile_ms=1 bridge_ms=2 link_ms=3 "
                                f"probe_ms=4 object_bytes=5 receipt_sha256={pin}\n")
                        summary = check.cycle.accept_generation(root, n, kind, line, preparation=True)
                        check.cycle.write(root / (child.name + ".json"), summary)
                        (base / (child.name + ".stdout")).write_text(line + json.dumps(rec))
                    parent = check.sha(root / f"compiler-{n}/experiment.json")
                result = check.verify(root, lld)
                self.assertIs(result["timing_eligible"], False)
                self.assertEqual(len(result["rows"]), 6)
                self.assertEqual(result["rows"]["boot-3"]["parent"], result["rows"]["compiler-2"]["receipt"])
                files["runtime"].write_text("new")
                with self.assertRaisesRegex(ValueError, "changed runtime"):
                    check.verify(root, lld)
                (base / "seed.stdout").write_text("{}")
                with self.assertRaisesRegex(ValueError, "unbound seed"):
                    check.verify(root, lld)


if __name__ == "__main__":
    unittest.main()
