//! PLAN-960 packages conformance: the complete module package surface
//! (packages, aliases/re-exports, public types/consts, module stores) through
//! the SAME producer chain as the 950 lane, observed on FOUR ends with
//! independent oracles — AV (value), native/mn (exit code), Rust (rustc exe
//! stdout) and C (cl exe stdout) — plus recovery from the packages root and
//! the a2x fragment stores.
//!
//! Oracles are independent expected values computed by hand from the source;
//! the ends are never compared against each other.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_a2x_c::CTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::AUTO_SOURCE_ADMISSION_CAP;
use ace_source_query::modules::packages::{
    compile_package_product, compile_package_product_auto, PackageProduct,
};
use ace_source_query::modules::{PackageStore, PackageStoreReceipt};
use std::path::{Path, PathBuf};
use std::process::Command;

fn input(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}
fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.into()]
}
fn compile(inputs: &[PackageModuleInput]) -> Result<PackageProduct, String> {
    compile_package_product(inputs, "app::main", &caps(), FrontBudget::WORK_OWNED_64MIB).map_err(
        |ds| {
            format!(
                "{}: {} {}",
                ds[0].module, ds[0].diagnostic.code, ds[0].diagnostic.message
            )
        },
    )
}
fn err(inputs: &[PackageModuleInput]) -> String {
    match compile(inputs) {
        Ok(_) => panic!("expected rejection"),
        Err(e) => e,
    }
}
fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/pkg960/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The four-end product: a public Str function in one package consumed by
/// the entry of another (text/record domain, no module globals — global
/// cells are AV/mn-side state; their a2x emission is a named follow-up).
/// main = base() + "m2".len() = 40 + 2 = 42.
fn four_end_inputs() -> Vec<PackageModuleInput> {
    vec![
        input(
            "lib",
            "std",
            "pub fn base() int { return 40 }\npub fn greet() str { return \"m2\" }\nfn hidden() int { return 1 }",
        ),
        input(
            "app",
            "main",
            "use lib.std.greet\nuse lib.std.base\nfn main() int { return base() + greet().len() }",
        ),
    ]
}

fn rust_value(files: &[(String, String)], dir: &Path, expected: i32) {
    std::fs::create_dir_all(dir).unwrap();
    for (path, content) in files {
        std::fs::write(dir.join(path), content).unwrap();
    }
    let exe = dir.join("pkg.exe");
    let mut cmd = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(dir);
    let compile = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .unwrap();
    assert_eq!(
        compile.kind,
        auto_tool_execution::ExitKind::Success,
        "{}",
        String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]))
    );
    let mut cmd = Command::new(&exe);
    cmd.current_dir(dir);
    let run = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .unwrap();
    assert_eq!(run.kind, auto_tool_execution::ExitKind::Success);
    assert_eq!(
        String::from_utf8_lossy(run.stdout.as_deref().unwrap()).trim(),
        format!("value:{expected}")
    );
}

fn c_value(files: &[(String, String)], manifest: &str, dir: &Path, expected: i32) {
    std::fs::create_dir_all(dir).unwrap();
    for (path, content) in files {
        std::fs::write(dir.join(path), content).unwrap();
    }
    std::fs::write(dir.join("manifest.json"), manifest).unwrap();
    let exe = dir.join("pkg_c.exe");
    ace_a2x_worker::crun::compile_c_fileset(dir, &exe).unwrap_or_else(|e| panic!("cl failed: {e}"));
    let run = ace_a2x_worker::crun::run_exe(&exe).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&run.stdout).trim(),
        format!("value:{expected}")
    );
}

/// native/mn: `ac_start` forwards the entry's i32 to ExitProcess bit-exact.
fn native_value(product: &PackageProduct, dir: &Path, expected: i32) {
    let mut driver = ace_native::driver::MnDriver::ephemeral();
    let built = driver
        .build_checked(&product.compiled.checked, "d_main", dir, None, None, 960)
        .unwrap_or_else(|e| panic!("mn build: {e:?}"));
    let status = Command::new(&built.exe_path)
        .current_dir(dir)
        .status()
        .expect("run mn exe");
    assert_eq!(status.code(), Some(expected), "mn exit code");
}

#[cfg(feature = "test-toolchain")]
#[test]
fn packages_960_four_ends_run_public_str_and_recover() {
    let inputs = four_end_inputs();
    let product = compile(&inputs).unwrap();
    // identity is input-order independent (V-05)
    let mut reordered = inputs.clone();
    reordered.reverse();
    assert_eq!(
        compile(&reordered).unwrap().bound.input_hash,
        product.bound.input_hash
    );

    // ---- AV: value + the Str function observed as a view ----
    let av_dir = scratch("av");
    let av = PackageAvTarget::cold(&av_dir, &product).unwrap();
    assert_eq!(av.run_value(), Ok(Value::I32(42)));
    let greet =
        PackageAvTarget::cold_with_entry(&av_dir, &product, "d_p3_libm3_std_greet").unwrap();
    assert!(matches!(greet.run_value(), Ok(Value::StrView(_))));

    // one shared managed store for the a2x fragments and the packages root
    // (required edges must resolve inside one store)
    let store = scratch("store");
    // ---- Rust: cold fileset → rustc → run; receipt → restore reuses fragments ----
    let rust_dir = scratch("rust");
    let mut rust = PackageA2xTarget::cold(
        &store,
        "pkg960",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &product,
    )
    .unwrap();
    rust_value(&rust.current.files, &rust_dir.join("build"), 42);
    let rust_receipt = rust.receipt().unwrap();
    let restored_rust = PackageA2xTarget::restore(
        &store,
        "pkg960",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &rust_receipt,
        &product,
    )
    .unwrap();
    assert_eq!(restored_rust.stats().lower, 0, "restore re-emits nothing");
    assert_eq!(restored_rust.stats().print, 0);
    assert_eq!(restored_rust.current.files, rust.current.files);

    // ---- C: cold fileset → cl → run; receipt → restore ----
    let c_dir = scratch("c");
    let mut c = PackageA2xTarget::cold(
        &store,
        "pkg960",
        "app",
        16 << 20,
        CTargetProvider::v1(),
        &product,
    )
    .unwrap();
    c_value(
        &c.current.files,
        &c.current.manifest,
        &c_dir.join("build"),
        42,
    );
    let c_receipt = c.receipt().unwrap();
    let restored_c = PackageA2xTarget::restore(
        &store,
        "pkg960",
        "app",
        16 << 20,
        CTargetProvider::v1(),
        &c_receipt,
        &product,
    )
    .unwrap();
    assert_eq!(restored_c.stats().lower, 0);
    assert_eq!(restored_c.current.files, c.current.files);

    // ---- native/mn: real exe, exit-code oracle ----
    native_value(&product, &scratch("mn"), 42);

    // ---- packages root: identity-only persistence, recovery re-admits ----
    let root_dir = store.clone();
    let targets = vec![
        (
            "a2x-rust".to_string(),
            PackageStoreReceipt {
                artifact: rust_receipt.artifact.clone(),
                digest: rust_receipt.digest.clone(),
            },
        ),
        (
            "a2x-c".to_string(),
            PackageStoreReceipt {
                artifact: c_receipt.artifact.clone(),
                digest: c_receipt.digest.clone(),
            },
        ),
    ];
    let receipt = PackageStore::prepare(&root_dir, &product, &inputs, &targets).unwrap();
    let (restored, restored_targets) = PackageStore::restore(&root_dir, &receipt).unwrap();
    assert_eq!(restored.bound.input_hash, product.bound.input_hash);
    assert_eq!(restored_targets.len(), 2);
    let av2 = PackageAvTarget::cold(&scratch("av2"), &restored).unwrap();
    assert_eq!(av2.run_value(), Ok(Value::I32(42)));
    let payload =
        String::from_utf8(PackageStore::root_payload(&root_dir, &receipt).unwrap()).unwrap();
    assert!(payload.contains("source-packages-root/2"));
    for forbidden in ["\"cells\"", "\"globals\"", "addr"] {
        assert!(
            !payload.contains(forbidden),
            "{forbidden} leaked into the root"
        );
    }
    // a tampered receipt never restores
    let bad = PackageStoreReceipt {
        artifact: receipt.artifact.clone(),
        digest: "0".repeat(64),
    };
    assert!(PackageStore::restore(&root_dir, &bad).is_err());
    // a foreign product never restores an a2x root
    let other = compile(&[
        input(
            "lib",
            "std",
            "pub fn base() int { return 41 }\npub fn greet() str { return \"m2\" }",
        ),
        input(
            "app",
            "main",
            "use lib.std.greet\nuse lib.std.base\nfn main() int { return base() + greet().len() }",
        ),
    ])
    .unwrap();
    assert!(PackageA2xTarget::restore(
        &store,
        "pkg960",
        "app",
        16 << 20,
        RustTargetProvider::v1(),
        &rust_receipt,
        &other,
    )
    .is_err());
}

#[test]
fn packages_960_isolation_rejections_and_repair() {
    // V-01: same-name private symbols in two packages stay isolated.
    let p = compile(&[
        input(
            "one",
            "m",
            "fn helper() int { return 1 }\npub fn get() int { return helper() }",
        ),
        input(
            "two",
            "m",
            "fn helper() int { return 2 }\npub fn get() int { return helper() }",
        ),
        input(
            "app",
            "main",
            "fn main() int { return one.m.get() * 10 + two.m.get() }",
        ),
    ])
    .unwrap();
    let av = PackageAvTarget::cold(&scratch("v01"), &p).unwrap();
    assert_eq!(av.run_value(), Ok(Value::I32(12)));

    // V-02: re-exporting a private type is rejected by name.
    let e = err(&[
        input(
            "lib",
            "geo",
            "type Secret { x int }\npub fn f() int { return 1 }",
        ),
        input(
            "app",
            "main",
            "pub use lib.geo.Secret\nfn main() int { return 1 }",
        ),
    ]);
    assert!(e.contains("source.module-reexport-private"), "{e}");

    // V-04: a missing export is rejected at the binding gate and repaired
    // by adding the export; the repaired program runs.
    let mut inputs = vec![
        input("lib", "std", "pub fn answer() int { return 42 }"),
        input("app", "main", "fn main() int { return lib.std.missing() }"),
    ];
    let e = err(&inputs);
    assert!(e.contains("source.module-symbol"), "{e}");
    inputs[0]
        .source
        .push_str("\npub fn missing() int { return 99 }");
    let repaired = compile(&inputs).unwrap();
    assert_eq!(
        PackageAvTarget::cold(&scratch("v04"), &repaired)
            .unwrap()
            .run_value(),
        Ok(Value::I32(99))
    );

    // V-03: a dependency body update changes only the reader's observed
    // value; the unrelated unit keeps its source identity.
    inputs[0].source =
        "pub fn answer() int { return 42 }\npub fn missing() int { return 7 }".into();
    let updated = compile(&inputs).unwrap();
    assert_eq!(
        PackageAvTarget::cold(&scratch("v03"), &updated)
            .unwrap()
            .run_value(),
        Ok(Value::I32(7))
    );
    let seg = |p: &PackageProduct, m: &str| {
        p.bound
            .segments
            .iter()
            .find(|s| s.module == m)
            .map(|s| ace_core::runtime_contract::sha256_hex(s.source.as_bytes()))
            .unwrap()
    };
    assert_eq!(seg(&repaired, "main"), seg(&updated, "main"));
    assert_ne!(seg(&repaired, "std"), seg(&updated, "std"));

    // V-06: a value-initialization cycle is rejected by name and the
    // previously published program keeps running.
    let good = compile(&[input(
        "app",
        "main",
        "const A int = 2\nconst B int = A + 1\nfn main() int { return B }",
    )])
    .unwrap();
    let old = PackageAvTarget::cold(&scratch("v06"), &good).unwrap();
    assert_eq!(old.run_value(), Ok(Value::I32(3)));
    let e = err(&[input(
        "app",
        "main",
        "const A int = B + 1\nconst B int = A + 1\nfn main() int { return B }",
    )]);
    assert!(e.contains("source.module-init-cycle"), "{e}");
    assert_eq!(
        old.run_value(),
        Ok(Value::I32(3)),
        "old generation still runs"
    );
}

#[test]
fn packages_963_owned_generic_parameters_and_returns_cross_modules() {
    // PLAN-963（T-08，V-08「资源泛型跨模块参数/返回」）：模板 `Holder<T>`
    // 声明在 lib、以 **owned 文本**实参在 app 实例化；参数与返回都跨模块。
    // 手算 oracle：wrap("m2") 得到的 Holder<str> 其 get() 仍是同一文本 → len = 2。
    let inputs = vec![
        input(
            "lib",
            "std",
            "pub type Holder<T> { item T\n fn use_it() int { return .item.len() } }\npub fn wrap(move v Str) Holder<Str> { return Holder { item: v.move } }",
        ),
        input(
            "app",
            "main",
            "use lib.std.wrap\nuse lib.std.Holder\nfn main() int { let s Str = \"m2\"\n let h Holder<Str> = wrap(s.move)\n return h.use_it() }",
        ),
    ];
    let product = compile(&inputs).expect("owned generic instance across modules");
    let av_dir = scratch("av-963-owned");
    let av = PackageAvTarget::cold(&av_dir, &product).expect("AV cold admission");
    assert_eq!(av.run_value(), Ok(Value::I32(2)), "closed-form oracle");
}

#[test]
fn packages_960_assembly_whitelist_admits_native_and_c_producers() {
    use ace_semantics_contract::assembly::{
        Consumer, Manifest, SemanticAssembly, C_PRODUCER, NATIVE_PRODUCER,
    };
    for producer in [NATIVE_PRODUCER, C_PRODUCER] {
        let consumer = Consumer {
            producer: producer.into(),
            abi: "abi/1".into(),
            runtime: "rt/1".into(),
            toolchain: "tc/1".into(),
            providers: Vec::new(),
        };
        let semantic = SemanticAssembly {
            profile: PACKAGES_CAPABILITY.into(),
            host: "ace.explicit-finite-host/1".into(),
            platform: "x86_64-pc-windows-msvc".into(),
            declarations: Vec::new(),
            references: Vec::new(),
            sources: Vec::new(),
        };
        let m = Manifest::freeze(semantic, consumer).expect("freeze");
        assert!(m.validate().is_ok(), "{producer}");
    }
}

fn compile_auto(inputs: &[PackageModuleInput]) -> Result<PackageProduct, String> {
    let caps = vec![PACKAGES_CAPABILITY.into(), AUTO_SOURCE_ADMISSION_CAP.into()];
    compile_package_product_auto(inputs, "app::main", &caps, FrontBudget::WORK_OWNED_64MIB).map_err(
        |ds| {
            format!(
                "{}: {} {} @{}..{}",
                ds[0].module,
                ds[0].diagnostic.code,
                ds[0].diagnostic.message,
                ds[0].diagnostic.span.start,
                ds[0].diagnostic.span.end
            )
        },
    )
}

#[test]
fn packages_1366_v01_v02_v05_stateless_identity_and_visibility() {
    // V-01: stateless same-name modules in two packages (4 and 2 -> 42;
    // swap aliases -> 24; reverse input order -> unchanged 42 & input_hash).
    let base_inputs = vec![
        input("one", "values", "pub fn val() int { return 4 }"),
        input("two", "values", "pub fn val() int { return 2 }"),
        input(
            "app",
            "main",
            "use one.values.val as first\nuse two.values.val as second\nfn main() int { return first() * 10 + second() }",
        ),
    ];
    let p1 = compile(&base_inputs).unwrap();
    assert_eq!(
        PackageAvTarget::cold(&scratch("1366-v01-a"), &p1)
            .unwrap()
            .run_value(),
        Ok(Value::I32(42))
    );
    let mut reversed = base_inputs.clone();
    reversed.reverse();
    let p_rev = compile(&reversed).unwrap();
    assert_eq!(p_rev.bound.input_hash, p1.bound.input_hash);
    assert_eq!(
        PackageAvTarget::cold(&scratch("1366-v01-rev"), &p_rev)
            .unwrap()
            .run_value(),
        Ok(Value::I32(42))
    );

    let swapped_alias = compile(&[
        input("one", "values", "pub fn val() int { return 4 }"),
        input("two", "values", "pub fn val() int { return 2 }"),
        input(
            "app",
            "main",
            "use two.values.val as first\nuse one.values.val as second\nfn main() int { return first() * 10 + second() }",
        ),
    ])
    .unwrap();
    assert_eq!(
        PackageAvTarget::cold(&scratch("1366-v01-swap"), &swapped_alias)
            .unwrap()
            .run_value(),
        Ok(Value::I32(24))
    );

    // V-02: indirect private re-export through alias fails with
    // `source.module-reexport-private` on the facade unit.
    let e_indirect = err(&[
        input("lib", "inner", "fn secret() int { return 7 }"),
        input("mid", "facade", "pub use lib.inner.secret as exposed"),
        input(
            "app",
            "main",
            "use mid.facade.exposed\nfn main() int { return exposed() }",
        ),
    ]);
    assert!(
        e_indirect.contains("mid::facade: source.module-reexport-private"),
        "{e_indirect}"
    );

    // V-02: missing import and cyclic import diagnostics.
    let e_missing = err(&[input(
        "app",
        "main",
        "use absent.answer\nfn main() int { return answer() }",
    )]);
    assert!(e_missing.contains("source.module-missing"), "{e_missing}");

    let e_cycle = err(&[
        input("app", "a", "use b.two\npub fn one() int { return two() }"),
        input("app", "b", "use a.one\npub fn two() int { return one() }"),
        input("app", "main", "use a.one\nfn main() int { return one() }"),
    ]);
    assert!(e_cycle.contains("source.module-cycle"), "{e_cycle}");

    // V-05: user-private `spec JsonEncodable` cannot be imported by name match
    // and keeps original module identity & span; adjacent `pub` item works.
    let fake_err = compile_auto(&[
        input(
            "fake",
            "json",
            "spec JsonEncodable {\n    fn json_encode() Str\n}\npub type Helper {\n    x int\n}",
        ),
        input(
            "app",
            "main",
            "use fake.json.JsonEncodable\nfn main() int { return 1 }",
        ),
    ])
    .err()
    .expect("private fake JsonEncodable must be rejected");
    assert!(
        fake_err
            .contains("app::main: source.module-private private type `fake::json.JsonEncodable`"),
        "{fake_err}"
    );

    let fake_ok = compile_auto(&[
        input(
            "fake",
            "json",
            "spec JsonEncodable {\n    fn json_encode() Str\n}\npub type Helper {\n    x int\n}",
        ),
        input(
            "app",
            "main",
            "use fake.json.Helper\nfn main() int {\n    let h = Helper { x: 42 }\n    return h.x\n}",
        ),
    ])
    .unwrap();
    assert_eq!(
        PackageAvTarget::cold(&scratch("1366-v05-fake-adj"), &fake_ok)
            .unwrap()
            .run_value(),
        Ok(Value::I32(42))
    );
}

#[test]
fn packages_1366_v04_v05_json_csv_packages_and_minimal_spec_controls() {
    let single_file_src = r#"
type Item as JsonEncodable {
    code Str
    qty int
    price f64
}

fn main() int {
    let it = Item { code: "sku-9", qty: 3, price: 4.5d }
    let doc = parse_strict(encode(it))
    if doc.get_str("code") != "sku-9" || doc.get_int("qty") != 3 { return 1 }

    let j = csv_parse("k,v\nx,\"1,2\"")
    if csv_encode(j) != "k,v\nx,\"1,2\"" { return 2 }
    let tsv = csv_parse_with_delimiter("a\tb\n1\t2", "\t")
    if tsv != "[[\"a\",\"b\"],[\"1\",\"2\"]]" { return 3 }
    return 42
}
"#;
    let single_checked = ace_core::source::adapter::compile_language_source_with(
        single_file_src,
        "1366_single.at",
        &[],
        |program| {
            ace_source_query::instances::instantiate_auto_program(program, "1366_single.at", &[])
        },
    )
    .unwrap();
    let single_mir =
        ace_lowering::lower_checked_auto_language(&single_checked.checked, "d_main", 0x1366)
            .unwrap();
    ace_av_core::verify_mir(&single_mir).unwrap();
    let single_abc = ace_av_core::abc::encode_abc(&single_mir).unwrap();
    let single_loaded =
        ace_av_core::abc_verify::verify_abc_bytes(&single_abc.to_flat(), &single_mir.owner)
            .unwrap();
    let mut single_capture = ace_av::console_host::ConsoleCapture::default();
    let (single_outcome, _) = ace_av_core::av::execute_sched(
        &single_loaded,
        &ace_av_core::av::ExecLimits::default(),
        &ace_av_core::av::CancelFlag::new(false),
        &mut single_capture,
    );
    assert!(matches!(
        single_outcome,
        ace_av_core::contract::ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));

    // Original `av.parity.1124.json-csv-packages` package shape (`model.at` + `main.at`).
    let model_full = r#"
use std.json.JsonEncodable

pub type Item as JsonEncodable {
    code Str
    qty int
    price f64
}
"#;
    let main_full = r#"
use model.Item
use std.json: encode, parse_strict
use std.csv: csv_encode, csv_parse_with_delimiter
use std.encoding.csv.csv_parse

fn main() int {
    let it = Item { code: "sku-9", qty: 3, price: 4.5d }
    let doc = parse_strict(encode(it))
    if doc.get_str("code") != "sku-9" || doc.get_int("qty") != 3 { return 1 }

    let j = csv_parse("k,v\nx,\"1,2\"")
    if csv_encode(j) != "k,v\nx,\"1,2\"" { return 2 }
    let tsv = csv_parse_with_delimiter("a\tb\n1\t2", "\t")
    if tsv != "[[\"a\",\"b\"],[\"1\",\"2\"]]" { return 3 }
    return 42
}
"#;
    let pkg_full = compile_auto(&[
        input("app", "model", model_full),
        input("app", "main", main_full),
    ])
    .unwrap();
    assert_eq!(
        PackageAvTarget::cold(&scratch("1366-v04-full"), &pkg_full)
            .unwrap()
            .run_value(),
        Ok(Value::I32(42))
    );

    // Minimal public-spec package (`Item` + `encode` + `parse_strict` only).
    let main_min = r#"
use model.Item
use std.json: encode, parse_strict

fn main() int {
    let it = Item { code: "sku-9", qty: 3, price: 4.5d }
    let doc = parse_strict(encode(it))
    if doc.get_str("code") != "sku-9" || doc.get_int("qty") != 3 { return 1 }
    return 42
}
"#;
    let pkg_min = compile_auto(&[
        input("app", "model", model_full),
        input("app", "main", main_min),
    ])
    .unwrap();
    assert_eq!(
        PackageAvTarget::cold(&scratch("1366-v04-min"), &pkg_min)
            .unwrap()
            .run_value(),
        Ok(Value::I32(42))
    );

    // V-05: removing `pub` from `Item` while keeping adjacent `pub` item `OkFlag`
    // rejects ONLY `model.Item` (`source.module-private` at `app::main`) and
    // leaves the adjacent public item usable.
    let model_stripped = r#"
use std.json.JsonEncodable

type Item as JsonEncodable {
    code Str
    qty int
    price f64
}

pub type OkFlag {
    v int
}
"#;
    let stripped_err = compile_auto(&[
        input("app", "model", model_stripped),
        input("app", "main", main_min),
    ])
    .err()
    .expect("private model.Item must be rejected");
    assert!(
        stripped_err.contains("app::main: source.module-private private type `app::model.Item`"),
        "{stripped_err}"
    );

    let adj_ok = compile_auto(&[
        input("app", "model", model_stripped),
        input(
            "app",
            "main",
            "use model.OkFlag\nfn main() int {\n    let f = OkFlag { v: 42 }\n    return f.v\n}",
        ),
    ])
    .unwrap();
    assert_eq!(
        PackageAvTarget::cold(&scratch("1366-v05-stripped-adj"), &adj_ok)
            .unwrap()
            .run_value(),
        Ok(Value::I32(42))
    );
}

#[test]
fn packages_1367_v02_v03_init_order_diamond_dual_packages_and_cycles() {
    use ace_av_core::contract::ExecOutcome;
    use ace_av_core::mir::TraceEvent;

    let compile_auto_caps = |inputs: &[PackageModuleInput], extra: &[&str]| {
        let mut c = vec![PACKAGES_CAPABILITY.into(), AUTO_SOURCE_ADMISSION_CAP.into()];
        for cap in extra {
            c.push((*cap).into());
        }
        compile_package_product_auto(inputs, "app::main", &c, FrontBudget::WORK_OWNED_64MIB)
    };

    // 1) Forward initializer: `left` depends on `right` -> 42 (never default 0).
    let fwd_prod = compile_auto(&[input(
        "app",
        "main",
        "var left int = right + 2\nvar right = 40\nfn main() int { return left }",
    )])
    .expect("forward initializer");
    assert!(fwd_prod.bound.module_init_fns.contains_key("app::main"));
    let fwd_av = PackageAvTarget::cold(&scratch("1367-fwd"), &fwd_prod).unwrap();
    assert_eq!(fwd_av.run_value(), Ok(Value::I32(42)));

    // 2) Diamond initializer: leaf initialized strictly ONCE, exact "aba" trace on cold init,
    //    empty trace + same leaf value on repeat run, identical order across input permutations.
    let diamond_src = [
        input(
            "app",
            "leaf",
            "var n int = mark_a()\npub fn read() int { return n }",
        ),
        input(
            "app",
            "left",
            "use leaf.read\nvar n = read() + mark_b()\npub fn result() int { return n }",
        ),
        input(
            "app",
            "right",
            "use leaf.read\nvar n = read() + mark_a() - 1\npub fn result() int { return n }",
        ),
        input(
            "app",
            "main",
            "use left.result as left_result\nuse right.result as right_result\nvar both = left_result() + right_result()\nfn main() int { return both + 38 }",
        ),
    ];
    let diamond_rev: Vec<_> = diamond_src.iter().cloned().rev().collect();
    let d1 = compile_auto_caps(&diamond_src, &["hir.test.trace.v1"]).expect("diamond forward");
    let d2 = compile_auto_caps(&diamond_rev, &["hir.test.trace.v1"]).expect("diamond reversed");

    // Inspect binding's actual init_order & module_init_fns without re-sorting in test.
    assert_eq!(d1.bound.module_init_order, d2.bound.module_init_order);
    assert_eq!(d1.bound.module_init_fns, d2.bound.module_init_fns);
    assert_eq!(d1.bound.input_hash, d2.bound.input_hash);
    let pos = |k: &str| {
        d1.bound
            .module_init_order
            .iter()
            .position(|x| x == k)
            .unwrap_or_else(|| {
                panic!(
                    "missing `{k}` in init order {:?}",
                    d1.bound.module_init_order
                )
            })
    };
    assert!(pos("app::leaf") < pos("app::left"));
    assert!(pos("app::leaf") < pos("app::right"));
    assert!(pos("app::left") < pos("app::main"));
    assert!(pos("app::right") < pos("app::main"));

    for (tag, prod) in [("fwd", &d1), ("rev", &d2)] {
        let av = PackageAvTarget::cold(&scratch(&format!("1367-diamond-{tag}")), prod).unwrap();
        let (first, trace1) = ace_av_core::execute_program(
            &av.current,
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
        );
        assert!(matches!(
            first,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ));
        assert_eq!(
            trace1.events,
            vec![TraceEvent::MarkA, TraceEvent::MarkB, TraceEvent::MarkA],
            "cold diamond init must trace exactly aba"
        );
        assert!(av.current.initialized());
        let (second, trace2) = ace_av_core::execute_program(
            &av.current,
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
        );
        assert!(matches!(
            second,
            ExecOutcome::Success {
                value: Value::I32(42),
                ..
            }
        ));
        assert!(
            trace2.events.is_empty(),
            "repeat run must not re-initialize globals: {:?}",
            trace2.events
        );
    }

    // 3) Same module name (`values`) with independent stateful globals in packages `one` and `two`.
    let dual_inputs = [
        input("one", "values", "var n = 3\npub fn bump() int { n = n + 1; return n }"),
        input("two", "values", "var n = 1\npub fn bump() int { n = n + 1; return n }"),
        input(
            "app",
            "main",
            "use one.values.bump as bump_one\nuse two.values.bump as bump_two\nfn main() int { return bump_one() * 10 + bump_two() }",
        ),
    ];
    let dual = compile_auto(&dual_inputs).expect("dual stateful same-name packages");
    assert!(dual.bound.units.contains_key("one::values"));
    assert!(dual.bound.units.contains_key("two::values"));
    assert!(dual.bound.module_init_fns.contains_key("one::values"));
    assert!(dual.bound.module_init_fns.contains_key("two::values"));
    assert_ne!(
        dual.bound.module_init_fns.get("one::values"),
        dual.bound.module_init_fns.get("two::values")
    );
    let dual_av = PackageAvTarget::cold(&scratch("1367-dual"), &dual).unwrap();
    assert_eq!(dual_av.run_value(), Ok(Value::I32(42)));
    // Second run increments independently (5 * 10 + 3 = 53; zero aliasing across modules).
    assert_eq!(dual_av.run_value(), Ok(Value::I32(53)));

    // 4) Both cycle diagnostics: import cycle (`source.module-cycle`) vs init cycle (`source.module-init-cycle`).
    let import_cycle = compile_auto(&[
        input("app", "a", "use b.two\npub fn one() int { return two() }"),
        input("app", "b", "use a.one\npub fn two() int { return one() }"),
        input("app", "main", "use a.one\nfn main() int { return one() }"),
    ])
    .err()
    .expect("import cycle must be rejected");
    assert!(
        import_cycle.contains("source.module-cycle"),
        "{import_cycle}"
    );

    let init_cycle = compile_auto(&[input(
        "app",
        "main",
        "var first int = second\nvar second int = first\nfn main() int { return first }",
    )])
    .err()
    .expect("initializer cycle must be rejected");
    assert!(
        init_cycle.contains("source.module-init-cycle"),
        "{init_cycle}"
    );
}

#[test]
fn packages_1367_v04_generation_a_b_c_owned_failure_rollback_and_restore() {
    use ace_av_core::contract::{ExecOutcome, TrapKind};

    let caps = vec![PACKAGES_CAPABILITY.into(), AUTO_SOURCE_ADMISSION_CAP.into()];
    let budget = FrontBudget::WORK_OWNED_64MIB;

    // 1) Old generation A holding an owned global closure + hit counter -> 42, live() == 1.
    let a_inputs = [input(
        "app",
        "main",
        r#"fn make() fn(int) -> int {
    let owned = "ok".clone()
    return move (x int) => x + owned.len()
}
var f fn(int) -> int = make()
var hit = 0
fn main() int { hit = hit + 1; return f(39) + hit }"#,
    )];
    let prod_a = compile_package_product_auto(&a_inputs, "app::main", &caps, budget).unwrap();
    let dir_a = scratch("1367-gen-a");
    let receipt_a = PackageStore::prepare(&dir_a, &prod_a, &a_inputs, &[]).unwrap();
    let gen_a = PackageAvTarget::cold(&dir_a, &prod_a).unwrap();
    let (res_a1, trace_a1) = ace_av_core::execute_program(
        &gen_a.current,
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
    );
    assert!(matches!(
        res_a1,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    let arena_a = trace_a1.arena.expect("generation A arena");
    assert_eq!(arena_a.live(), 1);

    // 2) Candidate B writes BOTH scalar (`a = 7`) and owned (`owned = "leak-check".clone()`)
    //    before trapping at `1 / z()`. Must roll back cleanly with zero leaked objects and zero half-state.
    let b_inputs = [input(
        "app",
        "main",
        r#"fn z() int { return 0 }
var a int = 7
var owned Str = "leak-check".clone()
var entry_ran int = 0
var bad int = 1 / z()
fn main() int { entry_ran = 1; return a + owned.len() + bad }"#,
    )];
    let prod_b = compile_package_product_auto(&b_inputs, "app::main", &caps, budget).unwrap();
    let gen_b = PackageAvTarget::cold(&scratch("1367-gen-b"), &prod_b).unwrap();
    let (res_b1, trace_b1) = ace_av_core::execute_program(
        &gen_b.current,
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
    );
    assert!(
        matches!(
            res_b1,
            ExecOutcome::Trap {
                kind: TrapKind::DivByZero,
                ..
            }
        ),
        "{res_b1:?}"
    );
    assert!(!gen_b.current.initialized());
    assert_eq!(trace_b1.frames_remaining, 0);
    assert!(gen_b.global_cells().iter().all(|v| *v == Value::I32(0)));
    if let Some(arena_b) = trace_b1.arena.as_ref() {
        assert_eq!(
            arena_b.live(),
            0,
            "failed candidate B must roll back owned global written before trap"
        );
    }

    // 3) Generation A keeps running unaffected (43), B retries cleanly with no half-published state,
    //    and a failed global transaction on A does not publish its increment.
    assert_eq!(gen_a.run_value(), Ok(Value::I32(43)));
    let (res_b2, trace_b2) = ace_av_core::execute_program(
        &gen_b.current,
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
    );
    assert!(matches!(
        res_b2,
        ExecOutcome::Trap {
            kind: TrapKind::DivByZero,
            ..
        }
    ));
    assert!(!gen_b.current.initialized());
    if let Some(arena_b2) = trace_b2.arena.as_ref() {
        assert_eq!(arena_b2.live(), 0);
    }

    let rollback: Result<(), ()> = gen_a.current.with_global_transaction(|| {
        assert_eq!(gen_a.run_value(), Ok(Value::I32(44)));
        Err(())
    });
    assert_eq!(rollback, Err(()));
    assert_eq!(gen_a.run_value(), Ok(Value::I32(44)));

    // 4) Cold restore + repaired generation C (`version = 2.0.0`): independent init & final release.
    let (restored_a, _) = PackageStore::restore(&dir_a, &receipt_a).unwrap();
    let gen_a_cold = PackageAvTarget::cold(&dir_a, &restored_a).unwrap();
    assert_eq!(gen_a_cold.run_value(), Ok(Value::I32(42)));

    let mut c_inputs = a_inputs.to_vec();
    c_inputs[0].version = "2.0.0".into();
    let prod_c = compile_package_product_auto(&c_inputs, "app::main", &caps, budget).unwrap();
    let gen_c = PackageAvTarget::cold(&scratch("1367-gen-c"), &prod_c).unwrap();
    let (res_c, trace_c) = ace_av_core::execute_program(
        &gen_c.current,
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
    );
    assert!(matches!(
        res_c,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    let arena_c = trace_c.arena.expect("generation C arena");
    assert_eq!(arena_c.live(), 1);
    assert_eq!(gen_a.run_value(), Ok(Value::I32(45)));

    drop(gen_b);
    drop(gen_a_cold);
    drop(gen_c);
    assert_eq!(arena_c.live(), 0);
    drop(gen_a);
    assert_eq!(arena_a.live(), 0);
}

#[test]
fn packages_1367_v05_moved_global_traps_refill_and_replacement() {
    use ace_av_core::contract::{ExecOutcome, TrapKind};

    let caps = vec![PACKAGES_CAPABILITY.into(), AUTO_SOURCE_ADMISSION_CAP.into()];
    let budget = FrontBudget::WORK_OWNED_64MIB;

    let run_checked = |tag: &str, inputs: &[PackageModuleInput]| {
        let prod = compile_package_product_auto(inputs, "app::main", &caps, budget).unwrap();
        let target = PackageAvTarget::cold(&scratch(tag), &prod).unwrap();
        let (outcome, trace) = ace_av_core::execute_program(
            &target.current,
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
        );
        (target, outcome, trace)
    };

    // 1) Move owned global cleanly -> 42, zero leaks after drop.
    let (t_ok, out_ok, tr_ok) = run_checked(
        "1367-move-ok",
        &[input(
            "app",
            "main",
            "type Packet { text Str }\nvar packet = Packet(\"answer\".clone())\nfn take(move p Packet) int { if p.text == \"answer\" { return 42 }; return 0 }\nfn main() int { return take(packet.move) }",
        )],
    );
    assert!(matches!(
        out_ok,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ));
    drop(t_ok);
    if let Some(arena) = tr_ok.arena {
        assert_eq!(arena.live(), 0);
    }

    // 2) Direct read after move -> TrapKind::GlobalMoved.
    let (t_rm, out_rm, tr_rm) = run_checked(
        "1367-read-moved",
        &[input(
            "app",
            "main",
            "type Packet { text Str }\nvar packet = Packet(\"answer\".clone())\nfn take(move p Packet) int { if p.text == \"answer\" { return 42 }; return 0 }\nfn main() int { let v = take(packet.move); return packet.text.len() + v }",
        )],
    );
    assert!(
        matches!(
            out_rm,
            ExecOutcome::Trap {
                kind: TrapKind::GlobalMoved,
                ..
            }
        ),
        "{out_rm:?}"
    );
    drop(t_rm);
    if let Some(arena) = tr_rm.arena {
        assert_eq!(arena.live(), 0);
    }

    // 3) Dependency-module read after move -> TrapKind::GlobalMoved.
    let (t_dep, out_dep, tr_dep) = run_checked(
        "1367-dep-moved",
        &[
            input(
                "app",
                "lib",
                "type Packet { text Str }\nvar packet = Packet(\"answer\".clone())\nfn consume(move p Packet) int { return p.text.len() }\npub fn run() int { let used = consume(packet.move); return used + packet.text.len() }",
            ),
            input("app", "main", "use lib.run\nfn main() int { return run() }"),
        ],
    );
    assert!(
        matches!(
            out_dep,
            ExecOutcome::Trap {
                kind: TrapKind::GlobalMoved,
                ..
            }
        ),
        "{out_dep:?}"
    );
    drop(t_dep);
    if let Some(arena) = tr_dep.arena {
        assert_eq!(arena.live(), 0);
    }

    // 4) Reassign after move -> 47, single-release on drop.
    let (t_refill, out_refill, tr_refill) = run_checked(
        "1367-refill",
        &[input(
            "app",
            "main",
            "type Packet { text Str }\nvar packet = Packet(\"answer\".clone())\nfn take(move p Packet) int { if p.text == \"answer\" { return 42 }; return 0 }\nfn main() int { let v = take(packet.move); packet = Packet(\"again\".clone()); return packet.text.len() + v }",
        )],
    );
    assert!(matches!(
        out_refill,
        ExecOutcome::Success {
            value: Value::I32(47),
            ..
        }
    ));
    let arena_refill = tr_refill.arena.expect("refill arena");
    assert_eq!(arena_refill.live(), 1);
    drop(t_refill);
    assert_eq!(arena_refill.live(), 0);

    // 5) Owned string replacement -> 5, old value released without double-free.
    let (t_str, out_str, tr_str) = run_checked(
        "1367-str-replace",
        &[input(
            "app",
            "main",
            "var title Str = \"old\".clone()\nfn main() int { title = \"hello\".clone(); return title.len() }",
        )],
    );
    assert!(matches!(
        out_str,
        ExecOutcome::Success {
            value: Value::I32(5),
            ..
        }
    ));
    let arena_str = tr_str.arena.expect("str replace arena");
    assert_eq!(arena_str.live(), 1);
    drop(t_str);
    assert_eq!(arena_str.live(), 0);
}
