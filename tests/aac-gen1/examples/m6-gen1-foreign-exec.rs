//! PLAN-1472 (M6 B1): Spark Gen1 explicit foreign native execution and 1093 end-to-end
//! verification.
//!
//! Daily tests NEVER compile tools, compilers, or providers: every prepared input must be
//! supplied explicitly via environment variables (`AAC1053_GEN1_DIR`, `ACE_GEN1_MODE`,
//! `ACE_AAC_TEXT_LIB`, `ACE_LINUX_ELF_LINKER`, `M6_PROVIDER_ROOT`, `M6_PROVIDER_APPROVAL`),
//! failing fast on any missing artifact without skipping.

#![cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]

fn main() {
    eprintln!(
        "m6-gen1-foreign-exec: run via `cargo test -p ace-aac-gen1-conformance --example m6-gen1-foreign-exec`"
    );
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use ace_aac_bridge::{
        Client as BridgeClient, Domains, ForeignConfig, InputIdentity, Mode, NativeRuntime,
        Options, Outcome, Request,
    };
    use ace_aac_gen1_conformance as gen1;
    use ace_av::foreign_source::{load_provider_for_native, ForeignSpec};
    use ace_native::mn_target::TargetDesc;
    use auto_tool_execution::{
        run_bounded, run_command_capture, BoundedPolicy, ExecutionSpec, ExitKind, StdioPolicy,
        TreeScope,
    };
    use serde_json::{json, Value as Json};
    use sha2::{Digest, Sha256};

    struct TestEnv {
        prep_dir: PathBuf,
        mode: gen1::Gen1Mode,
        worker_exe: PathBuf,
        bridge_exe: PathBuf,
        compile_exe: PathBuf,
        text_lib: PathBuf,
        provider_root: PathBuf,
        approval_path: PathBuf,
    }

    fn require_abs_env(var: &str, expect_dir: bool) -> PathBuf {
        let val =
            env::var_os(var).unwrap_or_else(|| panic!("PREPARATION_REQUIRED: {var} must be set"));
        let path = PathBuf::from(val);
        assert!(path.is_absolute(), "{var} must be absolute: {path:?}");
        if expect_dir {
            assert!(path.is_dir(), "{var} must be a directory: {path:?}");
        } else {
            assert!(path.is_file(), "{var} must be a file: {path:?}");
        }
        path
    }

    fn load_env() -> TestEnv {
        let prep_dir = require_abs_env("AAC1053_GEN1_DIR", true);
        let mode_raw = env::var("ACE_GEN1_MODE")
            .unwrap_or_else(|_| panic!("PREPARATION_REQUIRED: ACE_GEN1_MODE must be set"));
        let mode = gen1::Gen1Mode::parse(mode_raw.trim()).expect("valid ACE_GEN1_MODE");
        let compile_exe =
            gen1::admit_compile_from_with_mode(&prep_dir, Some(mode)).expect("admit Gen1 compiler");
        let worker_exe = prep_dir.join(gen1::WORKER_EXE);
        let bridge_exe = prep_dir.join(gen1::BRIDGE_EXE);
        assert!(worker_exe.is_file(), "missing worker: {worker_exe:?}");
        assert!(bridge_exe.is_file(), "missing bridge: {bridge_exe:?}");
        let text_lib = require_abs_env("ACE_AAC_TEXT_LIB", false);
        let _linker = require_abs_env("ACE_LINUX_ELF_LINKER", false);
        let provider_root = require_abs_env("M6_PROVIDER_ROOT", true);
        let approval_path = require_abs_env("M6_PROVIDER_APPROVAL", false);
        TestEnv {
            prep_dir,
            mode,
            worker_exe,
            bridge_exe,
            compile_exe,
            text_lib,
            provider_root,
            approval_path,
        }
    }

    fn fresh_scratch(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("plan1472-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(bytes);
        format!("{:x}", h.finalize())
    }

    fn blake3_hex(bytes: &[u8]) -> String {
        blake3::hash(bytes).to_hex().to_string()
    }

    fn build_ar_archive(member_name: &str, member_bytes: &[u8]) -> Vec<u8> {
        let mut out = b"!<arch>\n".to_vec();
        let header = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            member_name,
            "0",
            "0",
            "0",
            "100644",
            member_bytes.len()
        );
        assert_eq!(header.len(), 60);
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(member_bytes);
        if member_bytes.len() % 2 == 1 {
            out.push(b'\n');
        }
        out
    }

    fn invoke_worker(
        tenv: &TestEnv,
        scratch: &Path,
        program: &str,
        caps: Option<&[&str]>,
        foreign: Option<(&str, &str, &Path)>,
        approval: Option<&Path>,
    ) -> Json {
        let source = scratch.join("main.at");
        fs::write(&source, program).unwrap();
        let mut req = json!({
            "schema": "gen1worker/1",
            "nonce": "p1472",
            "prep_dir": tenv.prep_dir,
            "source_path": source,
            "mode": tenv.mode.as_str(),
            "budget_ms": 9500,
            "observe": ["channel"]
        });
        if let Some(caps) = caps {
            req["caps"] = json!(caps);
        }
        if let Some((kind, provider, root)) = foreign {
            req["foreign"] = json!({
                "kind": kind,
                "provider": provider,
                "artifact_root": root,
            });
        }
        let mut spec = ExecutionSpec::new([tenv.worker_exe.as_os_str()]);
        spec.tree_scope = TreeScope::ProcessTree;
        spec.env.push(("TMPDIR".into(), scratch.as_os_str().into()));
        spec.env
            .push(("ACE_AAC_TEXT_LIB".into(), tenv.text_lib.as_os_str().into()));
        if let Some(approval_path) = approval {
            spec.env.push((
                "ACE_GEN1_FOREIGN_APPROVAL".into(),
                approval_path.as_os_str().into(),
            ));
        }
        spec.stdin = StdioPolicy::Piped;
        spec.stdin_data = Some(format!("{req}\n").into_bytes());
        let out = run_bounded(
            &spec,
            &BoundedPolicy {
                exec_deadline: Duration::from_secs(9),
                cleanup_deadline: Duration::from_secs(1),
                stdout_cap: Some(65536),
                stderr_cap: Some(65536),
            },
        )
        .expect("run gen1-worker");
        assert_eq!(out.kind, ExitKind::Success, "worker process exit failed");
        let resp: Json =
            serde_json::from_slice(out.stdout.as_deref().unwrap_or_default()).expect("worker json");
        assert_eq!(resp["schema"], "gen1worker/1");
        assert_eq!(resp["nonce"], "p1472");
        assert_eq!(
            fs::read_dir(scratch).unwrap().count(),
            1,
            "worker leaked temporary workspace in {}",
            scratch.display()
        );
        resp["outcome"].clone()
    }

    fn copy_dir_recursive(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).unwrap();
        for entry in fs::read_dir(src).unwrap() {
            let entry = entry.unwrap();
            let from = entry.path();
            let to = dst.join(entry.file_name());
            if from.is_dir() {
                copy_dir_recursive(&from, &to);
            } else {
                fs::copy(&from, &to).unwrap();
            }
        }
    }

    fn assert_positive_1093_case(
        tag: &str,
        kind: &str,
        provider: &str,
        src: &str,
        expected_code: i64,
    ) {
        let tenv = load_env();
        let caps = &["foreign.scalar", "foreign.resource"];
        let prov_dir = tenv.provider_root.join(provider);
        let art = load_provider_for_native(&ForeignSpec {
            kind: kind.into(),
            provider: provider.into(),
            artifact_root: prov_dir.to_string_lossy().into_owned(),
        })
        .expect("load prepared provider");
        let expected_arch_b3 = blake3_hex(&fs::read(&art.import_lib).unwrap());

        let scratch = fresh_scratch(tag);
        let outcome = invoke_worker(
            &tenv,
            &scratch,
            src,
            Some(caps),
            Some((kind, provider, &prov_dir)),
            Some(&tenv.approval_path),
        );
        assert_eq!(outcome["kind"], "exit", "{tag}: {outcome}");
        assert_eq!(outcome["code"], expected_code, "{tag}: {outcome}");
        assert_eq!(
            outcome["channel"]["payload"], expected_code,
            "{tag}: {outcome}"
        );
        assert_eq!(outcome["stdout"], json!([]));
        assert_eq!(outcome["stderr"], json!([]));
        let ev = &outcome["evidence"];
        assert_eq!(ev["target"], "aarch64-unknown-linux-gnu", "{tag}: {ev}");
        assert_eq!(ev["runtime"], "text", "{tag}: {ev}");
        assert_eq!(ev["preparation_mode"], tenv.mode.as_str(), "{tag}: {ev}");
        assert_eq!(ev["foreign_provider"], provider, "{tag}: {ev}");
        assert_eq!(
            ev["foreign_archive_blake3"], expected_arch_b3,
            "{tag}: {ev}"
        );
        for field in [
            "abc_blake3",
            "object_bundle_blake3",
            "executable_blake3",
            "link_receipt_blake3",
        ] {
            blake3::Hash::from_hex(ev[field].as_str().unwrap()).unwrap();
        }
        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn p1472_v01a_1093_rust_utf8_nul_returns_9() {
        assert_positive_1093_case(
            "utf8-nul-9",
            "rust",
            "f0_text",
            "use.rs f0_text\nfn main() int { return text_byte_len(\"A中😀\\0\") }\n",
            9,
        );
    }

    #[test]
    fn p1472_v01b_1093_rust_empty_returns_0() {
        assert_positive_1093_case(
            "empty-0",
            "rust",
            "f0_text",
            "use.rs f0_text\nfn main() int { return text_byte_len(\"\") }\n",
            0,
        );
    }

    #[test]
    fn p1472_v01c_1093_c_strlen_returns_5() {
        assert_positive_1093_case(
            "c-strlen-5",
            "c",
            "parity1093_c",
            "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }\n",
            5,
        );
    }

    #[test]
    fn p1472_v02a_wrong_machine_archive_rejected_before_exec() {
        let tenv = load_env();
        let caps = &["foreign.scalar", "foreign.resource"];
        let c_src = "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }\n";
        let c_orig = tenv.provider_root.join("parity1093_c");
        let c_art = load_provider_for_native(&ForeignSpec {
            kind: "c".into(),
            provider: "parity1093_c".into(),
            artifact_root: c_orig.to_string_lossy().into_owned(),
        })
        .expect("load parity1093_c");
        let archive_rel = c_art
            .import_lib
            .strip_prefix(&c_orig)
            .expect("import_lib inside parity1093_c")
            .to_path_buf();

        let copy_x64_root = fresh_scratch("x64-prov");
        let copy_x64 = copy_x64_root.join("parity1093_c");
        copy_dir_recursive(&c_orig, &copy_x64);
        let x64_obj =
            ace_native::linux_support::emit_linux_support_object_for(TargetDesc::LINUX_X86_64)
                .unwrap();
        let x64_ar = build_ar_archive("wrong_x64.o", &x64_obj);
        fs::write(copy_x64.join(&archive_rel), &x64_ar).unwrap();

        let scratch = fresh_scratch("v02a-x64");
        let out = invoke_worker(
            &tenv,
            &scratch,
            c_src,
            Some(caps),
            Some(("c", "parity1093_c", &copy_x64)),
            None,
        );
        assert_eq!(out["kind"], "failure", "{out}");
        assert_eq!(out["code"], "gen1.foreign", "{out}");
        assert!(
            out["detail"]
                .as_str()
                .unwrap()
                .contains("foreign.archive-machine"),
            "expected foreign.archive-machine, got: {out}"
        );
        let _ = fs::remove_dir_all(&scratch);
        let _ = fs::remove_dir_all(&copy_x64_root);
    }

    #[test]
    fn p1472_v02b_swapped_archive_and_descriptor_rejected_by_approval() {
        let tenv = load_env();
        let caps = &["foreign.scalar", "foreign.resource"];
        let c_src = "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }\n";
        let c_orig = tenv.provider_root.join("parity1093_c");
        let c_art = load_provider_for_native(&ForeignSpec {
            kind: "c".into(),
            provider: "parity1093_c".into(),
            artifact_root: c_orig.to_string_lossy().into_owned(),
        })
        .expect("load parity1093_c");
        let archive_rel = c_art
            .import_lib
            .strip_prefix(&c_orig)
            .expect("import_lib inside parity1093_c")
            .to_path_buf();
        let so_rel = c_art
            .runtime_dll
            .strip_prefix(&c_orig)
            .expect("runtime_dll inside parity1093_c")
            .to_path_buf();

        let copy_swap_root = fresh_scratch("swap-prov");
        let copy_swap = copy_swap_root.join("parity1093_c");
        copy_dir_recursive(&c_orig, &copy_swap);
        let arm_obj =
            ace_native::linux_support::emit_linux_support_object_for(TargetDesc::LINUX_AARCH64)
                .unwrap();
        let fake_arm_ar = build_ar_archive("swapped_arm64.o", &arm_obj);
        fs::write(copy_swap.join(&archive_rel), &fake_arm_ar).unwrap();

        // 1. Same-name swapped AArch64 archive -> approval.archive-mismatch.
        let s1 = fresh_scratch("v02b-swap-ar");
        let o1 = invoke_worker(
            &tenv,
            &s1,
            c_src,
            Some(caps),
            Some(("c", "parity1093_c", &copy_swap)),
            Some(&tenv.approval_path),
        );
        assert_eq!(o1["kind"], "failure", "{o1}");
        assert_eq!(o1["code"], "gen1.foreign", "{o1}");
        assert!(
            o1["detail"]
                .as_str()
                .unwrap()
                .contains("approval.archive-mismatch"),
            "expected approval.archive-mismatch, got: {o1}"
        );
        let _ = fs::remove_dir_all(&s1);

        // 2. Also rewriting local descriptor.json (swapped .so + artifact_sha256) -> approval.descriptor-mismatch.
        let desc_path = copy_swap.join("parity1093_c.descriptor.json");
        let mut swapped_so = fs::read(copy_swap.join(&so_rel)).unwrap();
        swapped_so.push(0x00);
        fs::write(copy_swap.join(&so_rel), &swapped_so).unwrap();
        let mut desc: Json = serde_json::from_slice(&fs::read(&desc_path).unwrap()).unwrap();
        desc["artifact_sha256"] = json!(sha256_hex(&swapped_so));
        fs::write(&desc_path, serde_json::to_vec_pretty(&desc).unwrap()).unwrap();
        let s2 = fresh_scratch("v02b-swap-desc");
        let o2 = invoke_worker(
            &tenv,
            &s2,
            c_src,
            Some(caps),
            Some(("c", "parity1093_c", &copy_swap)),
            Some(&tenv.approval_path),
        );
        assert_eq!(o2["kind"], "failure", "{o2}");
        assert_eq!(o2["code"], "gen1.foreign", "{o2}");
        assert!(
            o2["detail"]
                .as_str()
                .unwrap()
                .contains("approval.descriptor-mismatch"),
            "expected approval.descriptor-mismatch, got: {o2}"
        );
        let _ = fs::remove_dir_all(&s2);
        let _ = fs::remove_dir_all(&copy_swap_root);
    }

    #[test]
    fn p1472_v02c_self_certifying_and_stale_approval_rejected_then_recovers() {
        let tenv = load_env();
        let caps = &["foreign.scalar", "foreign.resource"];
        let c_src = "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }\n";
        let c_orig = tenv.provider_root.join("parity1093_c");

        // 1. Self-certifying approval inside provider copy.
        let copy_root = fresh_scratch("v02c-self");
        let copy_c = copy_root.join("parity1093_c");
        copy_dir_recursive(&c_orig, &copy_c);
        let self_cert = copy_c.join("self-approval.json");
        fs::copy(&tenv.approval_path, &self_cert).unwrap();
        let s1 = fresh_scratch("v02c-self-run");
        let o1 = invoke_worker(
            &tenv,
            &s1,
            c_src,
            Some(caps),
            Some(("c", "parity1093_c", &copy_c)),
            Some(&self_cert),
        );
        assert_eq!(o1["kind"], "failure", "{o1}");
        assert_eq!(o1["code"], "gen1.foreign", "{o1}");
        assert!(
            o1["detail"]
                .as_str()
                .unwrap()
                .contains("approval.self-certifying"),
            "{o1}"
        );
        let _ = fs::remove_dir_all(&s1);
        let _ = fs::remove_dir_all(&copy_root);

        // 2. Stale approval (mismatched decls_blake3).
        let stale_dir = fresh_scratch("v02c-stale");
        let stale_path = stale_dir.join("stale.json");
        let mut stale_doc: Json =
            serde_json::from_slice(&fs::read(&tenv.approval_path).unwrap()).unwrap();
        stale_doc["providers"]["parity1093_c"]["decls_blake3"] = json!("0".repeat(64));
        fs::write(&stale_path, serde_json::to_vec_pretty(&stale_doc).unwrap()).unwrap();
        let s2 = fresh_scratch("v02c-stale-run");
        let o2 = invoke_worker(
            &tenv,
            &s2,
            c_src,
            Some(caps),
            Some(("c", "parity1093_c", &c_orig)),
            Some(&stale_path),
        );
        assert_eq!(o2["kind"], "failure", "{o2}");
        assert_eq!(o2["code"], "gen1.foreign", "{o2}");
        assert!(
            o2["detail"]
                .as_str()
                .unwrap()
                .contains("approval.authority-mismatch"),
            "{o2}"
        );
        let _ = fs::remove_dir_all(&s2);
        let _ = fs::remove_dir_all(&stale_dir);

        // 3. Recovery: valid request immediately succeeds returning 5.
        let s3 = fresh_scratch("v02c-recover");
        let o3 = invoke_worker(
            &tenv,
            &s3,
            c_src,
            Some(caps),
            Some(("c", "parity1093_c", &c_orig)),
            Some(&tenv.approval_path),
        );
        assert_eq!(o3["kind"], "exit", "{o3}");
        assert_eq!(o3["code"], 5, "{o3}");
        let _ = fs::remove_dir_all(&s3);
    }

    #[test]
    fn p1472_v03a_missing_capability_and_bare_header_refused() {
        let tenv = load_env();
        let caps = &["foreign.scalar", "foreign.resource"];
        let c_dir = tenv.provider_root.join("parity1093_c");

        // 1. Missing foreign.scalar capability -> compile refusal, 0 execution.
        let s1 = fresh_scratch("v03a-nocap");
        let r1 = invoke_worker(
            &tenv,
            &s1,
            "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }\n",
            Some(&[]),
            Some(("c", "parity1093_c", &c_dir)),
            Some(&tenv.approval_path),
        );
        assert_eq!(r1["kind"], "refused", "{r1}");
        assert!(
            r1["report_head"]
                .as_str()
                .unwrap()
                .starts_with("ERROR source.foreign-capability"),
            "{r1}"
        );
        let _ = fs::remove_dir_all(&s1);

        // 2. Bare header use.c <string.h> -> compile refusal, 0 execution.
        let s2 = fresh_scratch("v03a-bare-hdr");
        let r2 = invoke_worker(
            &tenv,
            &s2,
            "use.c <string.h>\nfn main() int { return 0 }\n",
            Some(caps),
            Some(("c", "parity1093_c", &c_dir)),
            Some(&tenv.approval_path),
        );
        assert_eq!(r2["kind"], "refused", "{r2}");
        assert!(
            r2["report_head"]
                .as_str()
                .unwrap()
                .starts_with("ERROR source.use-rs.provider"),
            "{r2}"
        );
        let _ = fs::remove_dir_all(&s2);
    }

    #[test]
    fn p1472_v03b_python_refused_and_valid_c_recovers() {
        let tenv = load_env();
        let caps = &["foreign.scalar", "foreign.resource"];
        let c_dir = tenv.provider_root.join("parity1093_c");

        // 1. Python foreign provider -> worker scope refusal, 0 execution.
        let s1 = fresh_scratch("v03b-python");
        let r1 = invoke_worker(
            &tenv,
            &s1,
            "fn main() int { return 1 }\n",
            Some(caps),
            Some(("python", "py", &c_dir)),
            None,
        );
        assert_eq!(r1["kind"], "failure", "{r1}");
        assert_eq!(r1["code"], "gen1.scope.foreign-python", "{r1}");
        let _ = fs::remove_dir_all(&s1);

        // 2. Recovery: valid C 1093 execution succeeds returning 5.
        let s2 = fresh_scratch("v03b-recover");
        let r2 = invoke_worker(
            &tenv,
            &s2,
            "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }\n",
            Some(caps),
            Some(("c", "parity1093_c", &c_dir)),
            Some(&tenv.approval_path),
        );
        assert_eq!(r2["kind"], "exit", "{r2}");
        assert_eq!(r2["code"], 5, "{r2}");
        let _ = fs::remove_dir_all(&s2);
    }

    #[test]
    fn p1472_v04_bridge_ct_refuses_real_1093_provider_zero_external_calls() {
        let tenv = load_env();
        let f0_dir = tenv.provider_root.join("f0_text");
        let art = load_provider_for_native(&ForeignSpec {
            kind: "rust".into(),
            provider: "f0_text".into(),
            artifact_root: f0_dir.to_string_lossy().into_owned(),
        })
        .expect("load f0_text");

        let work = fresh_scratch("v04-bridge-ct");
        let src_path = work.join("main.at");
        let out_report = work.join("report.txt");
        let abc_path = work.join("closure.abc");
        let decls_path = work.join("foreign-decls.json");
        fs::write(
            &src_path,
            "use.rs f0_text\nfn main() int { return text_byte_len(\"A中😀\\0\") }\n",
        )
        .unwrap();
        let decls_bytes = serde_json::to_vec(art.admitted.source_declarations_ref()).unwrap();
        let decls_auth = blake3_hex(&decls_bytes);
        fs::write(&decls_path, &decls_bytes).unwrap();

        let mut cmd = std::process::Command::new(&tenv.compile_exe);
        cmd.env_clear()
            .current_dir(&work)
            .env("A2X_RT_BUDGET", (1u64 << 27).to_string())
            .env("AAC1047_STEPS", "8000000")
            .env("AAC1047_OUTPUT", &out_report)
            .env("AAC1047_TYPED", "1")
            .env("AAC1047_HIR", "mir")
            .env("AAC1055_ABC", &abc_path)
            .env("AAC1047_INPUT", &src_path)
            .env("AAC1147_CAPS", "foreign.scalar\nforeign.resource")
            .env("AAC1147_CAPS_STATED", "1")
            .env("AAC1047_FOREIGN_PATH", &decls_path)
            .env("AAC1047_FOREIGN_AUTHORITY", &decls_auth);
        let compile_run =
            run_command_capture(cmd, TreeScope::ProcessTree, Some(Duration::from_secs(6))).unwrap();
        assert_eq!(compile_run.kind, ExitKind::Success);
        let abc = fs::read(&abc_path).expect("compiled closure.abc");
        let decoded = ace_av_core::abc::decode_abc(&abc).expect("decode ABC");
        let (schema, mode) =
            gen1::native_bridge_route_module(&decoded.module).expect("bridge route");
        assert_eq!(mode, Mode::NativeObjects);

        let canonical_lib = art.import_lib.canonicalize().unwrap();
        let lib_bytes = fs::read(&canonical_lib).unwrap();
        let manifest = art.admitted.manifest().clone();
        let exports: BTreeSet<String> = manifest
            .declarations
            .iter()
            .flat_map(|d| std::iter::once(d.symbol.clone()).chain(d.context_symbol.clone()))
            .collect();
        let cfg = ForeignConfig {
            library: canonical_lib,
            library_hash: *blake3::hash(&lib_bytes).as_bytes(),
            contract_digest: manifest.contract_digest().unwrap(),
            provider_digest: art.admitted.provider_digest().to_string(),
            exports,
            manifest,
        };
        let cfg_path = work.join("foreign-config.json");
        let cfg_bytes = serde_json::to_vec(&cfg).unwrap();
        let cfg_hash = *blake3::hash(&cfg_bytes).as_bytes();
        fs::write(&cfg_path, &cfg_bytes).unwrap();

        let bridge = BridgeClient::new(&tenv.bridge_exe)
            .unwrap()
            .with_foreign_provider(&cfg_path, cfg_hash)
            .unwrap();
        let make_req = |req_mode: Mode, tag: u8| Request {
            id: [tag; 16],
            mode: req_mode,
            domains: Domains::spark(req_mode).unwrap(),
            inputs: InputIdentity {
                source: [tag; 32],
                grammar: [2; 32],
                passes: [3; 32],
                stdlib: [4; 32],
                dependencies: [5; 32],
            },
            owner: if decoded.module.owner.module.is_empty() {
                "app.main".into()
            } else {
                decoded.module.owner.module.clone()
            },
            mir_schema: schema.to_string(),
            options: Options {
                remaining_ms: 4000,
                observe_lifecycle: false,
                lang_nonce: 0x1472_0001,
            },
            capabilities: decoded.module.capabilities.clone(),
            external_provider: Some(cfg_hash),
            globals: vec![],
            initializers: vec![],
        };

        // 1. Spark CT domain strictly refuses external provider (CT external calls = 0).
        let (ct_resp, ct_payload) = bridge.run(&make_req(Mode::CompileTime, 1), &abc).unwrap();
        assert!(
            matches!(&ct_resp.outcome, Outcome::Failure { error } if error.code == "bridge.foreign-domain"),
            "Spark CT must refuse external provider: {:?}",
            ct_resp.outcome
        );
        assert!(ct_payload.is_empty());

        // 2. Spark NativeObjects accepts the exact same permit and emits verified ELF64 AArch64 objects.
        let (nat_resp, nat_payload) = bridge.run(&make_req(Mode::NativeObjects, 2), &abc).unwrap();
        let Outcome::Objects {
            units,
            wrapper,
            runtime,
            ..
        } = nat_resp.outcome
        else {
            panic!("expected Objects, got {:?}", nat_resp.outcome);
        };
        assert_eq!(runtime, NativeRuntime::Text);
        assert_eq!(wrapper.symbol, "ac_start");
        let mut rest = nat_payload.as_slice();
        let mut obj_inputs = Vec::new();
        for unit in &units {
            let (u_bytes, tail) = rest.split_at(unit.len as usize);
            ace_av::elf_admission::check_elf_unit(u_bytes, 183, None).unwrap();
            obj_inputs.push(ace_native::link_driver::ObjectInput {
                name: unit.symbol.clone(),
                bytes: u_bytes.to_vec(),
            });
            rest = tail;
        }
        ace_av::elf_admission::check_elf_unit(rest, 183, Some("ac_start")).unwrap();

        // 3. Link with libac_text_runtime.a + libf0_text.a, then verify wrong-machine archive preserves prior out.elf.
        let link_dir = work.join("link");
        let linked = ace_native::link_driver::link_aarch64_elf_with_foreign(
            &obj_inputs,
            rest,
            &link_dir,
            Some(&tenv.text_lib),
            std::slice::from_ref(&art.import_lib),
        )
        .expect("link real 1093 AArch64 ELF");
        let good_elf_bytes = fs::read(&linked.exe_path).unwrap();

        let x64_obj =
            ace_native::linux_support::emit_linux_support_object_for(TargetDesc::LINUX_X86_64)
                .unwrap();
        let x64_ar = build_ar_archive("bad_x64.o", &x64_obj);
        let x64_path = work.join("libbad_x64.a");
        fs::write(&x64_path, &x64_ar).unwrap();
        let bad_link = ace_native::link_driver::link_aarch64_elf_with_foreign(
            &obj_inputs,
            rest,
            &link_dir,
            Some(&tenv.text_lib),
            std::slice::from_ref(&x64_path),
        );
        assert!(bad_link.is_err(), "x86_64 archive must fail before linking");
        assert_eq!(
            fs::read(&linked.exe_path).unwrap(),
            good_elf_bytes,
            "previous good out.elf must remain byte-identical on link refusal"
        );
        let _ = fs::remove_dir_all(&work);
    }
}
