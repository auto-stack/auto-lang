"""Station C static-format controls. No target tool, guest or compiler invocations."""
import json
from pathlib import Path
import struct
import unittest
from unittest.mock import patch

import verify_elf_bundle as audit


def header(machine=62, entry=0x400080, flags=5):
    # A header-only specimen with a single load. Never write it to disk.
    raw = bytearray(144)
    raw[:7] = b"\x7fELF\x02\x01\x01"
    struct.pack_into("<HHIQQ", raw, 16, 2, machine, 1, entry, 64)
    struct.pack_into("<HHH", raw, 52, 64, 56, 1)
    struct.pack_into("<IIQQQQQQ", raw, 64, 1, flags, 0, 0x400000, 0, 144, 144, 4096)
    return bytes(raw)


class StaticControls(unittest.TestCase):
    def test_rejects_foreign_and_unmapped_images(self):
        self.assertEqual(audit.inspect(header())["machine"], 62)
        for raw in (b"MZ" + bytes(144), header(machine=183), header(entry=0x400090),
                    header(flags=4), header()[:120]):
            with self.subTest(prefix=raw[:20]), self.assertRaises(ValueError):
                audit.inspect(raw)

    def test_rejects_host_paths_and_missing_dynamic_loader(self):
        for rel, raw in [("sdk/bin/aav", header() + b"D:\\autostack\\tools"),
                         ("apps/counter/counter.aa2r.elf", header())]:
            with self.subTest(rel=rel), patch.object(Path, "read_bytes", return_value=raw):
                with self.assertRaises(ValueError):
                    audit.record(Path("."), rel, elf=True)

    def test_rejects_wrong_pin_and_unfrozen_claim(self):
        metadata = dict(schema=audit.SCHEMA, target_triple=audit.sdk.GUEST_TARGET,
                        target_elf_machine=62, static_runner_target=audit.MUSL,
                        station_a_manifest_sha256=audit.STATION_A, station_d_executed=False,
                        auto_lang_commit="a" * 40, frozen=False)
        raw = json.dumps(metadata).encode()
        with patch.object(audit, "inventory", return_value={audit.MANIFEST}), \
             patch.object(Path, "read_bytes", return_value=raw):
            for commit, sha, error in [("b" * 40, None, "commit mismatch"),
                                       ("a" * 40, None, "frozen checkout"),
                                       (None, "b" * 64, "digest mismatch")]:
                with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                    audit.audit(Path("."), commit, sha)


if __name__ == "__main__":
    unittest.main()
