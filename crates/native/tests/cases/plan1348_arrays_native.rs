//! PLAN-1348 (Phase D): fixed-length `[N]T` on AC — the native backend
//! compiles and runs the same programs the AV, A2R and A2Py tests run.

use ace_native::driver::MnDriver;

struct ScratchDir(std::path::PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("p1348-native-{tag}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(tag: &str, source: &str) -> i32 {
    let dir = ScratchDir::new(tag);
    // The language lane runs ephemeral (the mn-worker does the same); the
    // persisting store path stores an empty source identity on this lane.
    let mut driver = MnDriver::ephemeral();
    let run = driver.request_language(source, "main", &[], &dir.path().join("output"), None);
    assert!(run.ok, "{tag}: {:?}", run.error);
    run.exit_code.unwrap_or_else(|| panic!("{tag}: no exit code: {:?}", run.error))
}

#[test]
fn ac_fixed_arrays_run() {
    assert_eq!(
        run(
            "basic",
            "fn main() int { var a [3]int = [1, 2, 3]\n a[1] = 9\n var z [0]int = []\n return a[0] + a[1] + a[2] + a.len() + z.len() }"
        ),
        16
    );
    assert_eq!(
        run(
            "param",
            "fn take3(x [3]int) int { return x[0] * 100 + x[1] * 10 + x[2] }\nfn main() int { var a [3]int = [1, 2, 3]\n a[1] = 9\n return take3(a) }"
        ),
        193
    );
    assert_eq!(
        run(
            "nested",
            "fn main() int { var g [2][3]int = [[1, 2, 3], [4, 5, 6]]\n let before = g[1][2]\n g[1] = [7, 8, 9]\n g[1][2] = 0\n return before * 100 + g[1][0] * 10 + g[0][2] }"
        ),
        673
    );
    assert_eq!(
        run(
            "mixed",
            "fn main() int { var rows [][3]int = []\n var r1 [3]int = [1, 2, 3]\n var r2 [3]int = [4, 5, 6]\n rows.push(r1.move())\n rows.push(r2.move())\n var buckets [3][]int = [[10], [20, 30], []]\n buckets[2].push(40)\n return rows.len() * 1000 + rows[1][2] * 100 + buckets[0][0] + buckets[1][1] + buckets[2][0] }"
        ),
        2680
    );
    assert_eq!(
        run(
            "slice",
            "fn main() int { var a [4]int = [10, 20, 30, 40]\n let s = a.slice(1, 3)\n return s.len() * 100 + s[0] + s[1] }"
        ),
        250
    );
}

#[test]
fn ac_scratch_dir_is_unique_and_cleans_up() {
    let d1 = ScratchDir::new("same");
    let d2 = ScratchDir::new("same");
    assert_ne!(d1.path(), d2.path());
    let p1 = d1.path().to_path_buf();
    let p2 = d2.path().to_path_buf();
    assert!(p1.exists() && p2.exists());
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _held = d1;
        panic!("simulated failure");
    }));
    assert!(res.is_err());
    assert!(
        !p1.exists(),
        "panicking owner must clean up only its own dir"
    );
    assert!(
        p2.exists(),
        "peer concurrent dir with same tag must stay intact"
    );
    drop(d2);
    assert!(!p2.exists());
}
