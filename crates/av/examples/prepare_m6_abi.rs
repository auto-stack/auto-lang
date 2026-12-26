//! PLAN-1473 (M6 B2): explicit preparation for AAPCS64 mixed scalar and
//! aggregate three-way parity (AV, Direct AC, A2R) plus independent C/Rust
//! typed controls and negative-control fixtures.
//!
//! Usage: `prepare_m6_abi <NEW_OUTPUT_DIR> [TARGET_TRIPLE]`
//! Fails closed if `<NEW_OUTPUT_DIR>` already exists or if the host/target
//! is not Linux AArch64 GNU (`aarch64-unknown-linux-gnu`).

#[path = "../tests/plan1398/inputs.rs"]
mod scalar_inputs;

#[path = "../tests/plan1403/inputs.rs"]
mod agg_inputs;

use ace_foreign_contract::{
    aggregate::{classify, Pass},
    manual::ManualManifest,
    plan::{ProviderAbi, LINUX_ARM_TARGET},
    resource::{CStructDef, ResKind, ResOut, ResourceForm},
};
use ace_native::mn_target::TargetDesc;
use auto_bindgen::{c_import as c, rust_import as r};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value as Json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const MANIFEST_SCHEMA: &str = "m6.abi-parity-fixture/1";
const APPROVAL_SCHEMA: &str = "m6.foreign-approval/1";

fn run(cmd: &mut Command) {
    eprintln!("{cmd:?}");
    let status = cmd.status().expect("spawn prepare tool");
    assert!(status.success(), "command failed: {cmd:?} ({status})");
}

fn sha256_file(path: &Path) -> String {
    ace_core::runtime_contract::sha256_hex(
        &fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())),
    )
}

fn blake3_file(path: &Path) -> String {
    ace_foreign_contract::blake3_hex(
        &fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())),
    )
}

fn write_json(path: &Path, value: &Json) {
    let text = serde_json::to_string_pretty(value).expect("serialize json") + "\n";
    fs::write(path, text).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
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

fn decl_summary(manifest: &ManualManifest) -> (String, Vec<Json>) {
    let mut decls = Vec::with_capacity(manifest.facts.functions.len());
    let mut hasher = blake3::Hasher::new();
    for f in &manifest.facts.functions {
        let name = manifest
            .declarations
            .iter()
            .find(|d| d.symbol == f.symbol)
            .map(|d| d.source_name.as_str())
            .unwrap_or(f.symbol.as_str());
        let mut entry = json!({
            "name": name,
            "symbol": f.symbol,
        });
        if let Some(res) = &f.resource {
            let params: Vec<String> = res.params.iter().map(ResKind::spell).collect();
            let (form, ret) = match &res.form {
                ResourceForm::Pure { ret } => ("pure", ret.spell()),
                ResourceForm::Fallible { out, .. } => (
                    "fallible",
                    out.as_ref().map_or_else(|| "void".into(), ResOut::spell),
                ),
            };
            entry["form"] = json!(form);
            entry["params"] = json!(params);
            entry["ret"] = json!(ret);
            entry["wide_scalars"] = json!(res.wide_scalars);
            entry["repr_c"] = json!(res.repr_c);
        }
        let line = serde_json::to_vec(&entry).expect("serialize decl");
        hasher.update(&line);
        hasher.update(b"\n");
        decls.push(entry);
    }
    (hasher.finalize().to_hex().to_string(), decls)
}

fn layout_summary(structs: &[&CStructDef], abi: ProviderAbi) -> BTreeMap<String, Json> {
    let mut out = BTreeMap::new();
    for def in structs {
        let layout = def.layout().expect("valid struct layout");
        let arg_class = classify(abi, def, false).expect("classify arg");
        let ret_class = classify(abi, def, true).expect("classify ret");
        let fmt_pass = |p: &Pass| format!("{p:?}");
        out.insert(
            def.name.clone(),
            json!({
                "size": layout.size,
                "align": layout.align,
                "field_offsets": layout.field_offsets,
                "fields": def.fields.iter().map(|(n, t)| json!({"name": n, "type": t.spell()})).collect::<Vec<_>>(),
                "aapcs64_arg_class": fmt_pass(&arg_class),
                "aapcs64_ret_class": fmt_pass(&ret_class),
            }),
        );
    }
    out
}

fn collect_structs<'a>(manifest: &'a ManualManifest) -> Vec<&'a CStructDef> {
    let mut seen = BTreeMap::new();
    fn add<'a>(def: &'a CStructDef, seen: &mut BTreeMap<String, &'a CStructDef>) {
        for (_, ft) in &def.fields {
            if let ace_foreign_contract::resource::CFieldType::Struct(sub) = ft {
                add(sub, seen);
            }
        }
        seen.entry(def.name.clone()).or_insert(def);
    }
    for f in &manifest.facts.functions {
        if let Some(res) = &f.resource {
            for p in &res.params {
                if let ResKind::RecVal(def) | ResKind::RecPtr { def, .. } = p {
                    add(def, &mut seen);
                }
            }
            if let ResourceForm::Pure {
                ret: ResOut::RecVal(def),
            }
            | ResourceForm::Fallible {
                out: Some(ResOut::RecVal(def)),
                ..
            } = &res.form
            {
                add(def, &mut seen);
            }
        }
    }
    seen.into_values().collect()
}

fn collect_files(root: &Path, current: &Path, out: &mut BTreeMap<String, String>) {
    for entry in fs::read_dir(current).expect("read dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_files(root, &path, out);
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .expect("relative path")
                .to_string_lossy()
                .replace('\\', "/");
            if rel != "manifest.json" {
                out.insert(rel, sha256_file(&path));
            }
        }
    }
}

const SCALAR_DIRECT_RUST: &str = r#"
#[path = "../providers/scalar_r/provider.rs"]
mod provider;

fn main() {
    let m0 = provider::mix(1, 2.5, 3, 4.25, 5.5, 6, 7.25);
    let m1 = provider::mix(1, 2.5, 3, 4.25, 6.5, 6, 7.25);
    let m2 = provider::mix(1, 2.5, 3, 4.25, 5.5, 6, 8.25);
    assert_eq!(m0, 146.25);
    assert_eq!(m1, 151.25);
    assert_eq!(m2, 153.25);
    let n9 = provider::ninth(1., 2., 3., 4., 5., 6., 7., 8., 9.);
    assert_eq!(n9, 285.0);
    let sp = provider::spill(1, 2, 3, 4, 5, 6, 7, 15., 8, 9, 16., 10, 11, 12, 13, 14);
    assert_eq!(sp, 1496);
    let fp = provider::fps(1., 2., 3., 4., 5., 6., 7., 8., 9., 11, 10.);
    assert_eq!(fp, 506.0);
    let neg0_f32_bits = provider::single(-0.0f32).to_bits();
    let neg0_f64_bits = provider::dbl(-0.0f64).to_bits();
    assert_eq!(neg0_f32_bits, 0x8000_0000u32);
    assert_eq!(neg0_f64_bits, 0x8000_0000_0000_0000u64);
    let lane_bits: Vec<u64> = (0..7u32)
        .map(|i| provider::lane(-8589934591, 2.5, 3, 4.25, -0.0, 8589934593, 7.25, i))
        .collect();
    let want_bits = vec![
        0xfffffffe00000001u64,
        0x40200000u64,
        3u64,
        0x4011000000000000u64,
        0x80000000u64,
        0x200000001u64,
        0x401d000000000000u64,
    ];
    assert_eq!(lane_bits, want_bits);
    let calls_before_touch = provider::count();
    assert_eq!(calls_before_touch, 3);
    provider::touch(10);
    let calls_after_touch = provider::count();
    assert_eq!(calls_after_touch, 13);
    assert_eq!(provider::version(), 1398);
    assert_eq!(provider::checked(1., 2., 3., 4., 5.), Some(15.0));
    assert_eq!(provider::checked(1., 2., 3., 4., -1.), None);
    println!(
        "{{\"control\":\"direct_rust_scalar\",\"mix\":[{},{},{}],\"ninth\":{},\"spill\":{},\"fps\":{},\"neg0_f32_hex\":\"{:08x}\",\"neg0_f64_hex\":\"{:016x}\",\"calls_before_touch\":{},\"calls_after_touch\":{},\"version\":{}}}",
        m0, m1, m2, n9, sp, fp, neg0_f32_bits, neg0_f64_bits, calls_before_touch, calls_after_touch, provider::version()
    );
}
"#;

const AGG_DIRECT_RUST: &str = r#"
#[path = "../providers/agg_r/provider.rs"]
mod provider;

use provider::{Large, Mix, Pair, Quad, Small3, Trio};

fn main() {
    let s1 = provider::bump(Small3 { a: 10, b: 20, c: 30 });
    assert_eq!((s1.a, s1.b, s1.c), (11, 22, 33));
    let s2 = provider::bump(Small3 { a: 40, b: 50, c: 60 });
    assert_eq!((s2.a, s2.b, s2.c), (41, 52, 63));

    let t1 = provider::rotate(Trio { x: 1.0, y: 2.0, z: 4.0 }, 1.5);
    assert_eq!((t1.x, t1.y, t1.z), (5.5, -0.5, 3.0));
    let t2 = provider::rotate(Trio { x: 2.0, y: 3.0, z: 5.0 }, 2.0);
    assert_eq!((t2.x, t2.y, t2.z), (7.0, 0.0, 6.0));

    let q1 = provider::swapq(
        3,
        Quad {
            lo: Pair { a: 1.0, b: 2.0 },
            hi: Pair { a: 4.0, b: 8.0 },
        },
        2.5,
    );
    assert_eq!((q1.lo.a, q1.lo.b, q1.hi.a, q1.hi.b), (10.5, 1.0, 5.0, 4.0));
    let q2 = provider::swapq(
        1,
        Quad {
            lo: Pair { a: 2.0, b: 3.0 },
            hi: Pair { a: 5.0, b: 9.0 },
        },
        1.5,
    );
    assert_eq!((q2.lo.a, q2.lo.b, q2.hi.a, q2.hi.b), (10.5, 4.0, 4.5, 3.0));

    let m1 = provider::mixed(Mix { x: 1.25, n: -7 }, 5, 3.25);
    assert_eq!((m1.x, m1.n), (4.5, -12));
    let m2 = provider::mixed(Mix { x: 2.5, n: 10 }, 3, 1.5);
    assert_eq!((m2.x, m2.n), (4.0, 7));

    let orig = Large { a: 11, b: 22, c: 33 };
    let l1 = provider::big(2, orig, 5);
    assert_eq!((l1.a, l1.b, l1.c), (35, 110, 18));
    assert_eq!((orig.a, orig.b, orig.c), (11, 22, 33));
    let orig2 = Large { a: 12, b: 20, c: 30 };
    let l2 = provider::big(3, orig2, 4);
    assert_eq!((l2.a, l2.b, l2.c), (33, 80, 19));
    assert_eq!((orig2.a, orig2.b, orig2.c), (12, 20, 30));

    let p1 = provider::pressure(1., 2., 3., 4., 5., 6., 7., Trio { x: 1., y: 2., z: 4. }, 8.);
    assert_eq!((p1.a, p1.b), (29.0, 34.0));
    let p2 = provider::pressure(1., 2., 3., 4., 5., 6., 7., Trio { x: 2., y: 3., z: 5. }, 10.);
    assert_eq!((p2.a, p2.b), (30.0, 43.0));

    println!(
        "{{\"control\":\"direct_rust_agg\",\"base\":{{\"bump\":[{},{},{}],\"rotate\":[{},{},{}],\"swapq\":[{},{},{},{}],\"mixed\":[{},{}],\"big\":[{},{},{}],\"pressure\":[{},{}]}},\"mutated\":{{\"bump\":[{},{},{}],\"rotate\":[{},{},{}],\"swapq\":[{},{},{},{}],\"mixed\":[{},{}],\"big\":[{},{},{}],\"pressure\":[{},{}]}}}}",
        s1.a, s1.b, s1.c, t1.x, t1.y, t1.z, q1.lo.a, q1.lo.b, q1.hi.a, q1.hi.b, m1.x, m1.n, l1.a, l1.b, l1.c, p1.a, p1.b,
        s2.a, s2.b, s2.c, t2.x, t2.y, t2.z, q2.lo.a, q2.lo.b, q2.hi.a, q2.hi.b, m2.x, m2.n, l2.a, l2.b, l2.c, p2.a, p2.b
    );
}
"#;

const OVER_LIMIT_SCALAR_RS: &str = r#"//! auto-ffi provider scalar_over/1 target=TARGET profile=scalar.v1
// auto-ffi fn over17 symbol=r.over17.v1 form=pure ret=u64
pub fn over17(
    a0: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64, a6: u64, a7: u64,
    a8: u64, a9: u64, a10: u64, a11: u64, a12: u64, a13: u64, a14: u64, a15: u64,
    a16: u64,
) -> u64 {
    a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 + a9 + a10 + a11 + a12 + a13 + a14 + a15 + a16
}
"#;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let root = PathBuf::from(
        args.first()
            .expect("usage: prepare_m6_abi <NEW_OUTPUT_DIR> [TARGET]"),
    );
    let target = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| LINUX_ARM_TARGET.to_string());
    assert_eq!(
        target, LINUX_ARM_TARGET,
        "prepare_m6_abi requires {LINUX_ARM_TARGET}"
    );
    let abi = ProviderAbi::for_target(&target).expect("supported target ABI");
    assert_eq!(abi, ProviderAbi::Aapcs64);
    assert!(
        !root.exists(),
        "refusing to overwrite existing fixture root {}",
        root.display()
    );

    let repo_root = env::current_dir().expect("cwd");
    let cargo_lock = repo_root.join("Cargo.lock");
    let cargo_lock_sha256 = sha256_file(&cargo_lock);
    let git_rev = String::from_utf8(
        Command::new("git")
            .args(["rev-parse", "HEAD"])
            .output()
            .expect("git rev-parse")
            .stdout,
    )
    .expect("utf8 git rev")
    .trim()
    .to_string();
    let rustc_v = Command::new("rustc")
        .arg("-vV")
        .output()
        .expect("rustc -vV");
    assert!(rustc_v.status.success());
    let rustc_identity = String::from_utf8(rustc_v.stdout).expect("utf8 rustc -vV");
    assert!(
        rustc_identity.contains(&format!("host: {target}\n")),
        "expected host {target}, got:\n{rustc_identity}"
    );
    let cc_v = Command::new("cc")
        .arg("--version")
        .output()
        .expect("cc --version");
    assert!(cc_v.status.success());
    let cc_identity = String::from_utf8(cc_v.stdout)
        .expect("utf8 cc --version")
        .lines()
        .next()
        .unwrap_or("")
        .to_string();

    fs::create_dir_all(root.join("sources/scalar")).expect("mkdir sources/scalar");
    fs::create_dir_all(root.join("sources/agg")).expect("mkdir sources/agg");
    fs::create_dir_all(root.join("providers/scalar_r/out")).expect("mkdir scalar_r");
    fs::create_dir_all(root.join("providers/scalar_c")).expect("mkdir scalar_c");
    fs::create_dir_all(root.join("providers/agg_r/out")).expect("mkdir agg_r");
    fs::create_dir_all(root.join("providers/agg_c")).expect("mkdir agg_c");
    fs::create_dir_all(root.join("consumers")).expect("mkdir consumers");
    fs::create_dir_all(root.join("controls/x86_64")).expect("mkdir controls/x86_64");
    fs::create_dir_all(root.join("controls/decl_limit/out")).expect("mkdir controls/decl_limit");

    let mut source_hashes = BTreeMap::new();
    for (name, text) in scalar_inputs::INPUTS {
        let p = root.join("sources/scalar").join(name);
        fs::write(&p, text.replace("TARGET", &target)).expect("write scalar source");
        source_hashes.insert(format!("sources/scalar/{name}"), sha256_file(&p));
    }
    for (name, text) in agg_inputs::INPUTS {
        let p = root.join("sources/agg").join(name);
        fs::write(&p, text.replace("TARGET", &target)).expect("write agg source");
        source_hashes.insert(format!("sources/agg/{name}"), sha256_file(&p));
    }

    let rust_cdylib_flags = [
        "--edition=2021",
        "--target",
        target.as_str(),
        "-C",
        "strip=debuginfo",
        "--crate-type=cdylib",
    ];
    let rust_staticlib_flags = [
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=abort",
        "-C",
        "strip=debuginfo",
        "--crate-type=staticlib",
    ];
    let c_shared_flags = ["-shared", "-fPIC"];
    let c_static_flags = [
        "-O2",
        "-fno-stack-protector",
        "-ffunction-sections",
        "-fdata-sections",
        "-c",
    ];

    let schema = ace_av::foreign_source::DESCRIPTOR_SCHEMA;
    let mut providers_meta = BTreeMap::new();
    let mut approval_providers = BTreeMap::new();

    // 1. Rust providers: scalar_r and agg_r
    for (provider, src_rel, crate_name) in [
        ("scalar_r", "sources/scalar/scalar.rs", "scalar_r"),
        ("agg_r", "sources/agg/aggregate.rs", "agg_r"),
    ] {
        let pdir = root.join("providers").join(provider);
        let source = fs::read_to_string(root.join(src_rel)).expect("read rust provider source");
        let manifest = r::import(&source).expect("import rust provider");
        let shim = r::generate_shim(&manifest);
        let p_digest = r::provider_digest(&source);
        let s_digest = r::shim_digest(&shim);
        let manual = r::to_manual_manifest_for_target(
            &manifest,
            "f0-rust-provider/1",
            &p_digest,
            &s_digest,
            &target,
        )
        .expect("rust manual manifest");
        manual.validate().expect("validate rust manual manifest");

        let provider_rs = pdir.join("provider.rs");
        fs::write(&provider_rs, format!("{source}\n{shim}")).expect("write provider.rs");
        let stamp_path = pdir.join("out/f0-build-stamp.txt");
        fs::write(
            &stamp_path,
            format!("{p_digest}\n{s_digest}\n{rustc_identity}\n"),
        )
        .expect("write stamp");

        let so_name = format!("lib{crate_name}.so");
        let a_name = format!("lib{crate_name}.a");
        let so_path = pdir.join("out").join(&so_name);
        let a_path = pdir.join("out").join(&a_name);

        let mut cmd_so = Command::new("rustc");
        cmd_so
            .args(rust_cdylib_flags)
            .arg(&provider_rs)
            .args(["--crate-name", crate_name, "-o"])
            .arg(&so_path);
        run(&mut cmd_so);

        let mut cmd_a = Command::new("rustc");
        cmd_a
            .args(rust_staticlib_flags)
            .arg(&provider_rs)
            .args(["--crate-name", crate_name, "-o"])
            .arg(&a_path);
        run(&mut cmd_a);

        // Verify the built static archive is genuine AArch64 ELF64 LE relocatable code.
        TargetDesc::LINUX_AARCH64
            .require_runtime_library(&a_path)
            .expect("verify rust staticlib archive");

        let dll_sha = sha256_file(&so_path);
        let lib_sha = sha256_file(&a_path);
        let lib_b3 = blake3_file(&a_path);
        let desc = json!({
            "schema": schema,
            "provider": provider,
            "kind": "rust",
            "dll": so_name,
            "lib": a_name,
            "stamp": "f0-build-stamp.txt",
            "artifact_sha256": dll_sha,
            "source_b64": STANDARD.encode(source.as_bytes()),
            "rustc_identity": rustc_identity,
        });
        let desc_path = pdir.join(format!("{provider}.descriptor.json"));
        write_json(&desc_path, &desc);
        let desc_sha = sha256_file(&desc_path);
        let (decls_b3, decls) = decl_summary(&manual);

        providers_meta.insert(
            provider.to_string(),
            json!({
                "kind": "rust",
                "provider": provider,
                "target": target,
                "abi": abi.callconv(),
                "provider_digest": p_digest,
                "shim_digest": s_digest,
                "decls_blake3": decls_b3,
                "declarations": decls,
                "descriptor": format!("providers/{provider}/{provider}.descriptor.json"),
                "descriptor_sha256": desc_sha,
                "dll": format!("providers/{provider}/out/{so_name}"),
                "dll_sha256": dll_sha,
                "static_archive": format!("providers/{provider}/out/{a_name}"),
                "static_archive_sha256": lib_sha,
                "static_archive_blake3": lib_b3,
                "stamp": format!("providers/{provider}/out/f0-build-stamp.txt"),
            }),
        );
        approval_providers.insert(
            provider.to_string(),
            json!({
                "kind": "rust",
                "target": target,
                "abi": abi.callconv(),
                "descriptor_sha256": desc_sha,
                "dll_sha256": dll_sha,
                "static_archive_sha256": lib_sha,
                "static_archive_blake3": lib_b3,
                "decls_blake3": decls_b3,
            }),
        );
    }

    // 2. C providers: scalar_c and agg_c
    let mut agg_c_manual_for_layout: Option<ManualManifest> = None;
    for (provider, header_rel, c_rel, review_id, extra_define) in [
        (
            "scalar_c",
            "sources/scalar/scalar.h",
            "sources/scalar/scalar.c",
            "scalar-c/1",
            Some("-DVERSION=1398"),
        ),
        (
            "agg_c",
            "sources/agg/aggregate.h",
            "sources/agg/aggregate.c",
            "agg-c/1",
            None,
        ),
    ] {
        let pdir = root.join("providers").join(provider);
        let header_path = root.join(header_rel);
        let c_path = root.join(c_rel);
        let header = fs::read_to_string(&header_path).expect("read C header");
        let entries = c::parse_annotations(&header).expect("parse C annotations");
        let decls_src = header
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        c::audit_shapes(&decls_src).expect("audit C shapes");
        let digest = ace_foreign_contract::blake3_hex(header.as_bytes());
        let mut manual = c::to_manual_manifest(
            provider,
            &entries,
            &c::parse_declarations(&decls_src),
            review_id,
            &digest,
        )
        .expect("C manual manifest");
        manual.target = target.clone();
        manual.callconv = abi.callconv().to_string();
        manual.validate().expect("validate C manual manifest");

        let so_name = format!("lib{provider}.so");
        let a_name = format!("lib{provider}.a");
        let so_path = pdir.join(&so_name);
        let obj_path = pdir.join(format!("{provider}.o"));
        let a_path = pdir.join(&a_name);

        let mut cmd_so = Command::new("cc");
        cmd_so.args(c_shared_flags);
        if let Some(def) = extra_define {
            cmd_so.arg(def);
        }
        cmd_so
            .arg("-I")
            .arg(header_path.parent().expect("header dir"))
            .arg(&c_path)
            .arg("-o")
            .arg(&so_path);
        run(&mut cmd_so);

        let mut cmd_obj = Command::new("cc");
        cmd_obj.args(c_static_flags);
        if let Some(def) = extra_define {
            cmd_obj.arg(def);
        }
        cmd_obj
            .arg("-I")
            .arg(header_path.parent().expect("header dir"))
            .arg(&c_path)
            .arg("-o")
            .arg(&obj_path);
        run(&mut cmd_obj);

        let mut cmd_ar = Command::new("ar");
        cmd_ar.args(["rcs"]).arg(&a_path).arg(&obj_path);
        run(&mut cmd_ar);
        fs::remove_file(&obj_path).expect("remove temp .o");

        TargetDesc::LINUX_AARCH64
            .require_runtime_library(&a_path)
            .expect("verify C static archive");

        let dll_sha = sha256_file(&so_path);
        let lib_sha = sha256_file(&a_path);
        let lib_b3 = blake3_file(&a_path);
        let desc = json!({
            "schema": schema,
            "provider": provider,
            "kind": "c",
            "dll": so_name,
            "lib": a_name,
            "artifact_sha256": dll_sha,
            "source_b64": STANDARD.encode(header.as_bytes()),
            "manifest_b64": STANDARD.encode(serde_json::to_vec(&manual).expect("serialize C manual")),
            "provider_digest": digest,
        });
        let desc_path = pdir.join(format!("{provider}.descriptor.json"));
        write_json(&desc_path, &desc);
        let desc_sha = sha256_file(&desc_path);
        let (decls_b3, decls) = decl_summary(&manual);

        if provider == "agg_c" {
            agg_c_manual_for_layout = Some(manual);
        }
        providers_meta.insert(
            provider.to_string(),
            json!({
                "kind": "c",
                "provider": provider,
                "target": target,
                "abi": abi.callconv(),
                "provider_digest": digest,
                "decls_blake3": decls_b3,
                "declarations": decls,
                "descriptor": format!("providers/{provider}/{provider}.descriptor.json"),
                "descriptor_sha256": desc_sha,
                "dll": format!("providers/{provider}/{so_name}"),
                "dll_sha256": dll_sha,
                "static_archive": format!("providers/{provider}/{a_name}"),
                "static_archive_sha256": lib_sha,
                "static_archive_blake3": lib_b3,
            }),
        );
        approval_providers.insert(
            provider.to_string(),
            json!({
                "kind": "c",
                "target": target,
                "abi": abi.callconv(),
                "descriptor_sha256": desc_sha,
                "dll_sha256": dll_sha,
                "static_archive_sha256": lib_sha,
                "static_archive_blake3": lib_b3,
                "decls_blake3": decls_b3,
            }),
        );
    }

    // 3. Independent typed C/Rust consumers + Direct Rust controls
    let consumers_dir = root.join("consumers");
    run(Command::new("cc")
        .arg(root.join("sources/scalar/from_c.c"))
        .arg("-L")
        .arg(root.join("providers/scalar_r/out"))
        .args([
            "-lscalar_r",
            "-Wl,-rpath,$ORIGIN/../providers/scalar_r/out",
            "-o",
        ])
        .arg(consumers_dir.join("scalar_c_to_rust")));
    run(Command::new("rustc")
        .args([
            "--edition=2021",
            "--target",
            &target,
            "-C",
            "strip=debuginfo",
        ])
        .arg(root.join("sources/scalar/from_rust.rs"))
        .arg("-L")
        .arg(root.join("providers/scalar_c"))
        .args([
            "-C",
            "link-arg=-Wl,-rpath,$ORIGIN/../providers/scalar_c",
            "-o",
        ])
        .arg(consumers_dir.join("scalar_rust_to_c")));
    let scalar_direct_rs = consumers_dir.join("scalar_direct_rust.rs");
    fs::write(&scalar_direct_rs, SCALAR_DIRECT_RUST).expect("write scalar_direct_rust.rs");
    run(Command::new("rustc")
        .args([
            "--edition=2021",
            "--target",
            &target,
            "-C",
            "strip=debuginfo",
        ])
        .arg(&scalar_direct_rs)
        .arg("-o")
        .arg(consumers_dir.join("scalar_direct_rust")));

    run(Command::new("cc")
        .arg("-I")
        .arg(root.join("sources/agg"))
        .arg(root.join("sources/agg/from_c.c"))
        .arg("-L")
        .arg(root.join("providers/agg_r/out"))
        .args(["-lagg_r", "-Wl,-rpath,$ORIGIN/../providers/agg_r/out", "-o"])
        .arg(consumers_dir.join("agg_c_to_rust")));
    run(Command::new("rustc")
        .args([
            "--edition=2021",
            "--target",
            &target,
            "-C",
            "strip=debuginfo",
        ])
        .arg(root.join("sources/agg/from_rust.rs"))
        .arg("-L")
        .arg(root.join("providers/agg_c"))
        .args(["-C", "link-arg=-Wl,-rpath,$ORIGIN/../providers/agg_c", "-o"])
        .arg(consumers_dir.join("agg_rust_to_c")));
    let agg_direct_rs = consumers_dir.join("agg_direct_rust.rs");
    fs::write(&agg_direct_rs, AGG_DIRECT_RUST).expect("write agg_direct_rust.rs");
    run(Command::new("rustc")
        .args([
            "--edition=2021",
            "--target",
            &target,
            "-C",
            "strip=debuginfo",
        ])
        .arg(&agg_direct_rs)
        .arg("-o")
        .arg(consumers_dir.join("agg_direct_rust")));

    let mut consumers_meta = BTreeMap::new();
    for name in [
        "scalar_c_to_rust",
        "scalar_rust_to_c",
        "scalar_direct_rust",
        "agg_c_to_rust",
        "agg_rust_to_c",
        "agg_direct_rust",
    ] {
        let p = consumers_dir.join(name);
        consumers_meta.insert(
            name.to_string(),
            json!({
                "path": format!("consumers/{name}"),
                "sha256": sha256_file(&p),
            }),
        );
    }

    // 4. Negative controls: EM_X86_64 archive and over-limit (17-param) scalar provider
    let x64_obj =
        ace_native::linux_support::emit_linux_support_object_for(TargetDesc::LINUX_X86_64)
            .expect("emit EM_X86_64 control object");
    let x64_ar = build_ar_archive("x64_control.o", &x64_obj);
    let x64_ar_path = root.join("controls/x86_64/libwrong_x86_64.a");
    fs::write(&x64_ar_path, &x64_ar).expect("write x86_64 control archive");
    assert!(
        TargetDesc::LINUX_AARCH64
            .check_runtime_archive_bytes(&x64_ar_path, &x64_ar)
            .is_err(),
        "x86_64 archive control must be rejected for AArch64"
    );

    let over_dir = root.join("controls/decl_limit");
    let over_src = OVER_LIMIT_SCALAR_RS.replace("TARGET", &target);
    let over_err = r::import(&over_src).expect_err("17-param declaration must be rejected");
    assert_eq!(over_err.code, "rust-import.domain");
    let over_so = over_dir.join("out/libscalar_over.so");
    let over_a = over_dir.join("out/libscalar_over.a");
    fs::copy(root.join("providers/scalar_r/out/libscalar_r.so"), &over_so)
        .expect("copy dummy over so");
    fs::copy(root.join("providers/scalar_r/out/libscalar_r.a"), &over_a)
        .expect("copy dummy over a");
    fs::write(
        over_dir.join("out/f0-build-stamp.txt"),
        "over-limit-control\n",
    )
    .expect("write over stamp");
    let over_desc = json!({
        "schema": schema,
        "provider": "scalar_over",
        "kind": "rust",
        "dll": "libscalar_over.so",
        "lib": "libscalar_over.a",
        "stamp": "f0-build-stamp.txt",
        "artifact_sha256": sha256_file(&over_so),
        "source_b64": STANDARD.encode(over_src.as_bytes()),
        "rustc_identity": rustc_identity,
    });
    write_json(&over_dir.join("scalar_over.descriptor.json"), &over_desc);

    let layouts = layout_summary(
        &collect_structs(agg_c_manual_for_layout.as_ref().expect("agg_c manual")),
        abi,
    );

    // 5. Out-of-band approval record and complete provenance manifest
    let approval = json!({
        "schema": APPROVAL_SCHEMA,
        "source": "prepare_m6_abi/explicit-prepare",
        "target": target,
        "abi": abi.callconv(),
        "git_revision": git_rev,
        "cargo_lock_sha256": cargo_lock_sha256,
        "providers": approval_providers,
    });
    let approval_path = root.join("approval.json");
    write_json(&approval_path, &approval);
    let approval_sha = sha256_file(&approval_path);

    let mut files = BTreeMap::new();
    collect_files(&root, &root, &mut files);

    let manifest = json!({
        "schema": MANIFEST_SCHEMA,
        "target": target,
        "abi": abi.callconv(),
        "git_revision": git_rev,
        "cargo_lock_sha256": cargo_lock_sha256,
        "rustc_identity": rustc_identity,
        "cc_identity": cc_identity,
        "compiler_flags": {
            "rust_cdylib": rust_cdylib_flags,
            "rust_staticlib": rust_staticlib_flags,
            "c_shared": c_shared_flags,
            "c_static": c_static_flags,
        },
        "sources": {
            "plan1398_identity": scalar_inputs::identity(),
            "plan1403_identity": agg_inputs::identity(),
            "files": source_hashes,
        },
        "layouts": layouts,
        "providers": providers_meta,
        "consumers": consumers_meta,
        "controls": {
            "x86_64_archive": {
                "path": "controls/x86_64/libwrong_x86_64.a",
                "sha256": sha256_file(&x64_ar_path),
                "blake3": blake3_file(&x64_ar_path),
            },
            "decl_limit_over17": {
                "root": "controls/decl_limit",
                "provider": "scalar_over",
                "descriptor_sha256": sha256_file(&over_dir.join("scalar_over.descriptor.json")),
                "dll_sha256": sha256_file(&over_so),
            },
        },
        "approval": {
            "path": "approval.json",
            "schema": APPROVAL_SCHEMA,
            "source": "prepare_m6_abi/explicit-prepare",
            "sha256": approval_sha,
        },
        "files": files,
    });
    write_json(&root.join("manifest.json"), &manifest);
    println!("prepared PLAN-1473 M6 ABI fixtures at {}", root.display());
}
