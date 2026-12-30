"""Exercise the actual standalone UI frontend from scripts/build_aav_ui.py."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


@unittest.skipUnless(os.environ.get("AACE_UI_FRONTEND") and os.environ.get("AUTO_PLAN_ARTIFACTS"),
                     "set AACE_UI_FRONTEND and AUTO_PLAN_ARTIFACTS")
class UiFrontendTests(unittest.TestCase):
    def parse(self, source: bytes, accepted=True):
        root = Path(tempfile.mkdtemp(prefix="ui-parse-", dir=os.environ["AUTO_PLAN_ARTIFACTS"]))
        path = root / "app.at"
        path.write_bytes(source)
        result = subprocess.run([os.environ["AACE_UI_FRONTEND"], path], capture_output=True,
                                cwd=root, timeout=30)
        self.assertEqual(result.returncode, 0 if accepted else 3, result.stdout[:800])
        self.assertEqual(path.read_bytes(), source)
        if not accepted:
            self.assertTrue(result.stdout.startswith(b"ERROR\t"))
            self.assertNotIn(b"END_AST", result.stdout)
            self.assertLess(len(result.stdout), 4096)
            return
        lines = result.stdout.decode().splitlines()
        self.assertEqual(lines[:2], ["FRONTEND=generated-auto-av",
                                     "GRAMMAR=auto-source/age-package+auto-ui-component"])
        self.assertEqual(lines[-1], "END_AST")
        self.assertEqual(lines[6], f"-1 _ program 0..{len(source)} 0 0 0")
        self.assertEqual(lines[2], f"RC={len(lines) - 7}")
        nodes = []
        for line in lines[6:-1]:
            _, _, kind, span, *_ = line.split()
            begin, end = map(int, span.split(".."))
            self.assertTrue(0 <= begin <= end <= len(source))
            nodes.append((kind, source[begin:end].decode()))
        return nodes

    def test_nested_callbacks_cross_pages(self):
        source = ("// 字节边界\n" * 6500 + 'style skin = "semi; colon"\n' +
                  'widget App { on {\n' +
                  ''.join(f'.Action{i} -> {{ if .x {{ .x = 1 }} else {{ '
                          '.x = 2; .name = "值; 名";\t.y = f(.x, 0) } }\n' for i in range(20)) +
                  '} }\n').encode()
        nodes = self.parse(source)
        self.assertGreater(len(source), 65536)
        self.assertEqual(sum(k == "age-on-widget-handler" for k, _ in nodes), 20)
        self.assertEqual(nodes.count(("str-lit", '"值; 名"')), 20)
        self.assertEqual(nodes.count(("semi", ";")), 40)
        self.assertIn(("ident", "Action19"), nodes)

    def test_refuse_malformed_input(self):
        body = b'widget App { on {\n' + b''.join(
            f'.Action{i} -> {{ .x = 1; .y = 2 }}\n'.encode() for i in range(75))
        for source in [body + b'.Bad -> { .x = } } }', body + b'}', b'// \xff\nwidget App {}',
                       b'widget App {}' + b' ' * 524288]:
            with self.subTest(tail=source[-20:]):
                self.parse(source, accepted=False)


if __name__ == "__main__":
    unittest.main()
