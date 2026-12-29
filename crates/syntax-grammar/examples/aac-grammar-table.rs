//! Standalone offline generator and strict read-only checker for
//! `tests/aac-syntax/fixtures/reference-grammar/syntax_grammar_data.at` (PLAN-1439/1526).
//!
//! Unlike the legacy `tests/aac-syntax/src/bin/generate-grammar.rs`, this tool
//! depends only on `ace-syntax-grammar` and `std` — it never depends on
//! `ace-aac-syntax-conformance` (which embeds `syntax_grammar_data.at` via
//! `include_str!`), breaking the bootstrap cycle.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

const HEADER_LINE_1: &str =
    "// AAC canonical grammar data. Regenerate with the ace-syntax-grammar aac-grammar-table example.";
const HEADER_LINE_2: &str =
    "// Each 128-character chunk stays within a bounded text-access window on AV.";
const HEADER_LINE_3: &str =
    "// The conformance suite compares these bytes with the shared grammar compiler.";

const PROFILES: [&str; 8] = [
    "auto",
    "age-package",
    "packages-ct",
    "packages-modules",
    "text-record-instances",
    "scalar",
    "scheduler",
    "aac",
];

enum Mode {
    Output(PathBuf),
    Check(PathBuf),
}

struct CliArgs {
    grammar: PathBuf,
    file_mode: PathBuf,
    mode: Mode,
}

fn usage() -> &'static str {
    "Usage: aac-grammar-table <grammar.at> <file-mode-overlay.at> (--output <path> | --check <path>)"
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<CliArgs, String> {
    let mut positionals: Vec<PathBuf> = Vec::new();
    let mut output: Option<PathBuf> = None;
    let mut check: Option<PathBuf> = None;

    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--output" => {
                if output.is_some() {
                    return Err("duplicate `--output` flag".to_string());
                }
                let val = iter
                    .next()
                    .ok_or_else(|| "missing path after `--output`".to_string())?;
                output = Some(PathBuf::from(val));
            }
            "--check" => {
                if check.is_some() {
                    return Err("duplicate `--check` flag".to_string());
                }
                let val = iter
                    .next()
                    .ok_or_else(|| "missing path after `--check`".to_string())?;
                check = Some(PathBuf::from(val));
            }
            "-h" | "--help" => {
                return Err(usage().to_string());
            }
            flag if flag.starts_with('-') => {
                return Err(format!("unknown flag `{flag}`\n{}", usage()));
            }
            _ => positionals.push(PathBuf::from(arg)),
        }
    }

    if positionals.len() != 2 {
        return Err(format!(
            "expected exactly 2 positional arguments (<grammar.at> <file-mode-overlay.at>), got {}\n{}",
            positionals.len(),
            usage()
        ));
    }

    let mode = match (output, check) {
        (Some(p), None) => Mode::Output(p),
        (None, Some(p)) => Mode::Check(p),
        (Some(_), Some(_)) => {
            return Err(format!(
                "`--output` and `--check` are mutually exclusive\n{}",
                usage()
            ));
        }
        (None, None) => {
            return Err(format!(
                "must specify exactly one of `--output <path>` or `--check <path>`\n{}",
                usage()
            ));
        }
    };

    let mut pos = positionals.into_iter();
    Ok(CliArgs {
        grammar: pos.next().expect("grammar path"),
        file_mode: pos.next().expect("file mode overlay path"),
        mode,
    })
}

fn compile_all_profiles(grammar_src: &str, file_mode_src: &str) -> Result<String, String> {
    let mut out = String::with_capacity(512 * 1024);
    let _ = writeln!(out, "{HEADER_LINE_1}");
    let _ = writeln!(out, "{HEADER_LINE_2}");
    let _ = writeln!(out, "{HEADER_LINE_3}");

    for profile in PROFILES {
        let program = match profile {
            "auto" | "aac" => {
                ace_syntax_grammar::compile_profile_overlay(grammar_src, Some(profile), &[file_mode_src])
            }
            _ => ace_syntax_grammar::compile_profile(grammar_src, profile),
        }
        .map_err(|err| format!("compile grammar profile `{profile}`: {err:?}"))?;

        let fn_name = profile.replace('-', "_");
        let _ = writeln!(
            out,
            "\n/// Canonical program bytes of profile {profile:?} (hex, 128-char chunks)."
        );
        let _ = writeln!(out, "pub fn {fn_name}_parts() List<Str> {{");
        let _ = writeln!(out, "    var p = List<Str>.new()");
        for chunk in program.canonical_bytes().chunks(64) {
            out.push_str("    p.push(\"");
            for byte in chunk {
                let _ = write!(out, "{byte:02x}");
            }
            out.push_str("\")\n");
        }
        let _ = writeln!(out, "    return p\n}}");
    }

    Ok(out)
}

fn first_diff_location(actual: &[u8], expected: &[u8]) -> (usize, usize, usize) {
    let limit = actual.len().min(expected.len());
    let mut line = 1usize;
    let mut col = 1usize;
    for i in 0..limit {
        if actual[i] != expected[i] {
            return (i, line, col);
        }
        if actual[i] == b'\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (limit, line, col)
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn write_atomic(target: &Path, content: &str) -> Result<(), String> {
    let parent = match target.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if !parent.exists() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create output directory `{}`: {e}", parent.display()))?;
    }
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("syntax_grammar_data.at");
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.{}.{}.tmp", process::id(), seq));

    let write_res = (|| -> Result<(), String> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
            .map_err(|e| format!("create temp file `{}`: {e}", tmp_path.display()))?;
        f.write_all(content.as_bytes())
            .map_err(|e| format!("write temp file `{}`: {e}", tmp_path.display()))?;
        f.sync_all()
            .map_err(|e| format!("sync temp file `{}`: {e}", tmp_path.display()))?;
        drop(f);
        fs::rename(&tmp_path, target).map_err(|e| {
            format!(
                "rename `{}` -> `{}`: {e}",
                tmp_path.display(),
                target.display()
            )
        })
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

fn run(args: CliArgs) -> Result<(), String> {
    let grammar_src = fs::read_to_string(&args.grammar)
        .map_err(|e| format!("read grammar `{}`: {e}", args.grammar.display()))?;
    let file_mode_src = fs::read_to_string(&args.file_mode)
        .map_err(|e| format!("read overlay `{}`: {e}", args.file_mode.display()))?;

    let expected = compile_all_profiles(&grammar_src, &file_mode_src)?;

    match args.mode {
        Mode::Output(target) => write_atomic(&target, &expected),
        Mode::Check(target) => {
            let actual = fs::read(&target)
                .map_err(|e| format!("read target `{}`: {e}", target.display()))?;
            let exp_bytes = expected.as_bytes();
            if actual != exp_bytes {
                let (offset, line, col) = first_diff_location(&actual, exp_bytes);
                let act_byte = actual
                    .get(offset)
                    .map(|b| format!("0x{b:02x}"))
                    .unwrap_or_else(|| "EOF".to_string());
                let exp_byte = exp_bytes
                    .get(offset)
                    .map(|b| format!("0x{b:02x}"))
                    .unwrap_or_else(|| "EOF".to_string());
                return Err(format!(
                    "drift detected in `{}` at byte {offset} (line {line}, col {col}): actual={act_byte} ({} B), expected={exp_byte} ({} B)",
                    target.display(),
                    actual.len(),
                    exp_bytes.len()
                ));
            }
            Ok(())
        }
    }
}

fn main() {
    let cli = match parse_args(env::args().skip(1)) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("error: {msg}");
            process::exit(2);
        }
    };
    if let Err(err) = run(cli) {
        eprintln!("error: {err}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = env::temp_dir().join(format!(
                "aac-grammar-table-test-{label}-{}-{seq}",
                process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("crates/")
            .parent()
            .expect("repo root")
            .to_path_buf()
    }

    fn parse_profile_functions(text: &str) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut cur_name: Option<String> = None;
        let mut cur_hex = String::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("pub fn ") {
                let name = rest
                    .strip_suffix("_parts() List<Str> {")
                    .expect("valid fn signature");
                cur_name = Some(name.to_string());
                cur_hex.clear();
            } else if let Some(rest) = line.strip_prefix("    p.push(\"") {
                let chunk = rest.strip_suffix("\")").expect("valid push chunk");
                assert!(chunk.len() <= 128, "chunk exceeds 128 hex chars");
                cur_hex.push_str(chunk);
            } else if line == "    return p" {
                let name = cur_name.take().expect("matching fn header");
                assert_eq!(cur_hex.len() % 2, 0, "odd hex length for {name}");
                let bytes = (0..cur_hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&cur_hex[i..i + 2], 16).expect("valid hex byte"))
                    .collect();
                out.push((name, bytes));
            }
        }
        assert!(cur_name.is_none(), "unterminated function block");
        out
    }

    #[test]
    fn m85_handwritten_recovery_table_stays_frozen() {
        // Independent of the live conformance table. Keep the original M8
        // recovery input, also checked by m8_c2_joint_signoff.py (SHA-256).
        let frozen = fs::read(repo_root().join("aac/syntax/syntax_grammar_data.at"))
            .expect("read M8 recovery table");
        assert_eq!(
            blake3::hash(&frozen).to_hex().as_str(),
            "be2738de2b70eee59bb93e52fa0ed5327dbc6b9ec345d5aa672bd27d63524851"
        );
    }

    #[test]
    fn v01_generated_table_matches_committed_and_all_8_profiles_decode_identically() {
        let root = repo_root();
        let g_path = root.join("grammars/auto-source.at");
        let ov_path = root.join("grammars/overlays/auto-file-mode.at");
        let data_path =
            root.join("tests/aac-syntax/fixtures/reference-grammar/syntax_grammar_data.at");

        let g_src = fs::read_to_string(&g_path).expect("read grammar");
        let ov_src = fs::read_to_string(&ov_path).expect("read overlay");
        let generated = compile_all_profiles(&g_src, &ov_src).expect("compile all profiles");

        // Header and LF-only invariants.
        assert!(!generated.contains('\r'), "generated output must be LF-only");
        let mut lines = generated.lines();
        assert_eq!(lines.next(), Some(HEADER_LINE_1));
        assert_eq!(lines.next(), Some(HEADER_LINE_2));
        assert_eq!(lines.next(), Some(HEADER_LINE_3));

        // Exact profile order and byte-for-byte decoded canonical bytes.
        let decoded = parse_profile_functions(&generated);
        assert_eq!(decoded.len(), PROFILES.len());
        for (profile, (fn_name, got_bytes)) in PROFILES.iter().zip(decoded.iter()) {
            assert_eq!(fn_name, &profile.replace('-', "_"));
            let expected = match *profile {
                "auto" | "aac" => {
                    ace_syntax_grammar::compile_profile_overlay(&g_src, Some(profile), &[&ov_src])
                }
                _ => ace_syntax_grammar::compile_profile(&g_src, profile),
            }
            .expect("independent compile")
            .canonical_bytes();
            assert_eq!(
                got_bytes, &expected,
                "canonical bytes mismatch for profile `{profile}`"
            );
        }

        // Strict read-only --check against committed file succeeds.
        run(CliArgs {
            grammar: g_path,
            file_mode: ov_path,
            mode: Mode::Check(data_path),
        })
        .expect("--check against committed syntax_grammar_data.at must pass");
    }

    #[test]
    fn v02_check_rejects_hex_tamper_crlf_missing_overlay_and_preserves_target() {
        let root = repo_root();
        let g_path = root.join("grammars/auto-source.at");
        let ov_path = root.join("grammars/overlays/auto-file-mode.at");
        let tmp = TempDirGuard::new("v02");
        let out_path = tmp.path().join("syntax_grammar_data.at");

        // Initial clean --output succeeds.
        run(CliArgs {
            grammar: g_path.clone(),
            file_mode: ov_path.clone(),
            mode: Mode::Output(out_path.clone()),
        })
        .expect("initial output");
        let baseline = fs::read_to_string(&out_path).expect("read baseline");

        // 1. Flip 1 hex char -> --check rejects without modifying file.
        let mut flipped = baseline.clone();
        let idx = flipped.find("p.push(\"").expect("push line") + 8;
        let replacement = if flipped.as_bytes()[idx] == b'0' {
            "1"
        } else {
            "0"
        };
        flipped.replace_range(idx..idx + 1, replacement);
        fs::write(&out_path, &flipped).expect("write flipped");
        let err = run(CliArgs {
            grammar: g_path.clone(),
            file_mode: ov_path.clone(),
            mode: Mode::Check(out_path.clone()),
        })
        .expect_err("hex tamper must fail --check");
        assert!(err.contains("drift detected"), "unexpected err: {err}");
        assert_eq!(
            fs::read_to_string(&out_path).unwrap(),
            flipped,
            "--check must not alter tampered file"
        );

        // 2. LF -> CRLF -> --check rejects strictly without modifying file.
        let crlf = baseline.replace('\n', "\r\n");
        fs::write(&out_path, &crlf).expect("write crlf");
        let err = run(CliArgs {
            grammar: g_path.clone(),
            file_mode: ov_path.clone(),
            mode: Mode::Check(out_path.clone()),
        })
        .expect_err("CRLF tamper must fail --check");
        assert!(err.contains("drift detected"), "unexpected err: {err}");
        assert_eq!(fs::read_to_string(&out_path).unwrap(), crlf);

        // Restore clean baseline.
        fs::write(&out_path, &baseline).expect("restore baseline");

        // 3. Missing overlay file -> --output fails and preserves existing target.
        let missing_ov = tmp.path().join("missing-overlay.at");
        let err = run(CliArgs {
            grammar: g_path.clone(),
            file_mode: missing_ov,
            mode: Mode::Output(out_path.clone()),
        })
        .expect_err("missing overlay must fail");
        assert!(err.contains("read overlay"), "unexpected err: {err}");
        assert_eq!(
            fs::read_to_string(&out_path).unwrap(),
            baseline,
            "failed --output must preserve existing file"
        );

        // 4. Empty overlay file -> fails because auto/aac require file-mode overlay rules.
        let empty_ov = tmp.path().join("empty-overlay.at");
        fs::write(&empty_ov, "").expect("write empty overlay");
        assert!(run(CliArgs {
            grammar: g_path.clone(),
            file_mode: empty_ov,
            mode: Mode::Output(out_path.clone()),
        })
        .is_err());
        assert_eq!(fs::read_to_string(&out_path).unwrap(), baseline);

        // 5. Broken grammar syntax -> --output fails and preserves existing target.
        let bad_g = tmp.path().join("broken.at");
        fs::write(&bad_g, "grammar(name: \"broken\" {").expect("write broken grammar");
        let err = run(CliArgs {
            grammar: bad_g,
            file_mode: ov_path.clone(),
            mode: Mode::Output(out_path.clone()),
        })
        .expect_err("broken grammar must fail");
        assert!(
            err.contains("compile grammar profile"),
            "unexpected err: {err}"
        );
        assert_eq!(fs::read_to_string(&out_path).unwrap(), baseline);

        // 6. Valid grammar mutation (bumping revision) changes output cleanly and restoring restores --check.
        let g_src = fs::read_to_string(&g_path).expect("read grammar");
        let mutated_src = g_src.replacen("revision: ", "revision: 99", 1);
        assert_ne!(mutated_src, g_src);
        let mutated_g = tmp.path().join("mutated.at");
        fs::write(&mutated_g, &mutated_src).expect("write mutated grammar");
        let err = run(CliArgs {
            grammar: mutated_g.clone(),
            file_mode: ov_path.clone(),
            mode: Mode::Check(out_path.clone()),
        })
        .expect_err("mutated grammar must fail --check against baseline");
        assert!(err.contains("drift detected"), "unexpected err: {err}");
        run(CliArgs {
            grammar: mutated_g,
            file_mode: ov_path.clone(),
            mode: Mode::Output(out_path.clone()),
        })
        .expect("mutated grammar --output");
        assert_ne!(fs::read_to_string(&out_path).unwrap(), baseline);
        // Restoring original grammar regenerates exact baseline bytes.
        run(CliArgs {
            grammar: g_path,
            file_mode: ov_path,
            mode: Mode::Output(out_path.clone()),
        })
        .expect("restore output");
        assert_eq!(fs::read_to_string(&out_path).unwrap(), baseline);

        // 7. Invalid CLI flag combinations rejected.
        assert!(parse_args([] as [String; 0]).is_err());
        assert!(parse_args(["a".into(), "b".into()]).is_err());
        assert!(parse_args([
            "a".into(),
            "b".into(),
            "--output".into(),
            "c".into(),
            "--check".into(),
            "d".into()
        ])
        .is_err());
        assert!(parse_args(["a".into(), "b".into(), "--bogus".into()]).is_err());
    }
}
