"""Set AACE_AAC_COMPILER, AACE_AAV_SRC and AUTO_PLAN_ARTIFACTS to test Windows ABC."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from aace_abc_host import _bind_calls, emit_vm


_SOURCE = """\
fn api(a int, b int) int { return 0 }
fn inc(x int) int { return x + 1 }
fn step(x int) int {
    var sum = 0
    var i = x
    for (i > 0) {
        sum = inc(sum)
        i = i - 1
    }
    return api(sum, x) + inc(x)
}
fn identity(x int) int { return x }
fn main() int { return 0 }
"""


class AbcHostTests(unittest.TestCase):
    def test_incompatible_binding(self):
        with self.assertRaisesRegex(ValueError, "AA2R"):
            _bind_calls("pub fn exec_core_with_state() {}")
        with self.assertRaisesRegex(ValueError, "ABC module"):
            emit_vm(Path(), [])

    @unittest.skipUnless(os.name == "nt" and all(os.environ.get(k) for k in
                         ("AACE_AAC_COMPILER", "AACE_AAV_SRC", "AUTO_PLAN_ARTIFACTS")),
                         "requires local AAC and AA2R AAV emission")
    def test_embedded_reentrant_abc(self):
        root = Path(tempfile.mkdtemp(prefix="abc-", dir=os.environ["AUTO_PLAN_ARTIFACTS"]))
        source, abc = root / "input.at", root / "input.abc"
        source.write_bytes(_SOURCE.encode())
        env = dict(os.environ, AAC1047_INPUT=source.as_posix(), AAC1047_HIR="mir",
                   AAC1047_OUTPUT=(root / "mir").as_posix(), AAC1047_SYS_TARGET="Windows",
                   AAC1047_STEPS="200000000", AAC1047_TYPED="1", AAC1055_ABC=abc.as_posix(),
                   TEMP=str(root), TMP=str(root))
        subprocess.run([env["AACE_AAC_COMPILER"]], cwd=root, env=env, check=True, timeout=90)
        damaged = bytearray(abc.read_bytes())
        damaged[-1] ^= 1
        bad = root / "invalid.abc"
        bad.write_bytes(damaged)
        fragment = emit_vm(Path(env["AACE_AAV_SRC"]), [abc, abc, bad])
        rust = root / "main.rs"
        rust.write_text("mod vm {\n" + fragment + """
fn host_call(module: usize, entry: i32, args: &[i32]) -> Option<i32> {
    if entry != 0 { return None; }
    if module == 0 {
        Some(run_abc(1, 2, &[args[0]]) + run_abc(0, 3, &[args[1]]))
    } else {
        Some(args[0] * 10 + args[1])
    }
}
// A pool with a fresh allocation per invocation would also compute the right
// results. Check the identity of the actual slot buffers and their reset.
pub fn free_frames() -> Vec<usize> {
    ABC_FREE.with(|pool| pool.borrow().iter().map(|frame| {
        assert!(frame.integer.get().is_none());
        assert!(frame.args.borrow().is_empty() && frame.status.borrow().is_empty());
        assert!(frame.buffers.iter().all(|b| b.borrow().is_empty()));
        std::rc::Rc::as_ptr(&frame.buffers[1]) as usize
    }).collect())
}
pub fn oversize() {
    let frame = AbcFrame::default();
    frame.buffers[1].borrow_mut().reserve(32769);
    frame.recycle();
}
}
fn main() {
    use vm::run_abc;
    assert_eq!(run_abc(0, 4, &[]), 0);
    assert_eq!(run_abc(0, 3, &[i32::MIN]), i32::MIN);
    assert_eq!(run_abc(0, 3, &[i32::MAX]), i32::MAX);
    assert_eq!(run_abc(1, 2, &[3]), 37);
    assert_eq!(run_abc(0, 2, &[3]), 44);
    let frames = vm::free_frames();
    assert_eq!(frames.len(), 2);
    assert_ne!(frames[0], frames[1]);
    for i in 1..=16 { assert_eq!(run_abc(0, 2, &[i]), 14*i+2); }
    vm::oversize();
    assert_eq!(vm::free_frames(), frames);
    assert_eq!(run_abc(0, 2, &[-4]), -6);
    std::panic::set_hook(Box::new(|_| {}));
    assert!(std::panic::catch_unwind(|| run_abc(2, 4, &[])).is_err());
    assert!(std::panic::catch_unwind(|| run_abc(0, 1, &[])).is_err());
    assert!(std::panic::catch_unwind(|| run_abc(0, 1, &[i32::MAX])).is_err());
    assert_eq!(vm::free_frames().len(), 1);
    assert_eq!(run_abc(0, 2, &[3]), 44);
    assert_eq!(vm::free_frames().len(), 2);
}
""", encoding="utf-8")
        exe = root / "run.exe"
        subprocess.run(["rustc", "--edition=2021", "-Dwarnings", "-Cdebuginfo=0",
                        rust, "-o", exe], cwd=root, env=env, check=True, timeout=180)
        standalone = root / "standalone"
        standalone.mkdir()
        isolated = standalone / exe.name
        exe.rename(isolated)
        subprocess.run([isolated], cwd=standalone, check=True, timeout=30)


if __name__ == "__main__":
    unittest.main()
