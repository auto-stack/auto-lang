//! PLAN-960 packages module lane: the existing resolver, typecheck,
//! emitter and HIR verifier over the package graph (the same text-record
//! pipeline the single-module lane uses; no parallel semantic analysis).
//! Names/visibility/initialization order are bound by
//! `ace_core::source::packages`; this layer never widens them.
//!
//! The PLAN-934 per-function fact pages only cover the finite scalar
//! portable type set (`PortableTy`), so a package graph carrying text or
//! record types cannot be served by those pages — the lane runs the whole
//! resolver and relies on the binder's reuse ledger (`binding_walks`) for
//! incremental evidence. Fact-page coverage for text/record types is a
//! named query-layer follow-up, not a silent fallback.
use ace_core::atom_text::Diagnostic;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    bind_packages, BoundPackages, PackageDiagnostic, PackageModuleInput,
};
use ace_core::source::{
    emit_resolved_packages_parts, emit_resolved_packages_parts_profile, resolve_with,
    typecheck_with, CompiledSource, SourceProfile,
};

pub struct PackageProduct {
    pub compiled: CompiledSource,
    pub bound: BoundPackages,
}

/// PLAN-945：冻结 ACE 公共标准库包输入（std.math/std.text），由持有其
/// 身份的前门（`ace_core::source::packages`）再导出。
pub use ace_core::source::packages::{stdlib_aggregates_inputs, stdlib_inputs};

fn locate_all(bound: &BoundPackages, ds: Vec<Diagnostic>) -> Vec<PackageDiagnostic> {
    ds.into_iter().map(|d| bound.locate(d)).collect()
}

pub fn compile_package_product(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    let bound = bind_packages(inputs, entry, caps, budget).map_err(|e| vec![e])?;
    compile_bound_packages(bound, caps)
}

/// Compile a package closure with the ordinary Auto resolver and HIR profile.
pub fn compile_package_product_auto(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    compile_package_product_auto_prepared(inputs, entry, caps, budget, |_| Ok(()))
}

/// Run the consumer's preparation on the bound, concrete package graph.
pub fn compile_package_product_auto_prepared(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    prepare: impl FnOnce(&mut BoundPackages) -> Result<(), Vec<Diagnostic>>,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    compile_package_product_auto_prepared_with_context(inputs, entry, caps, budget, None, prepare)
}

/// PLAN-1194 (T-02): Assemble the on-demand `std` closure for ordinary Auto
/// packages (`Faces::Auto`), returning `(stdlib_inputs, needs_in_capability)`.
///
/// - Projects using only `std.math`/`std.text` (or no `std.*`) keep the
///   legacy `stdlib_inputs()` byte-identically.
/// - Projects importing assembled/data/sys/http `std.*` modules receive the
///   exact frozen closure they depend on; `stdlib_http_files()` (which carry
///   `platform.net.*`) are assembled ONLY when an HTTP module is named.
pub fn assemble_auto_package_stdlib_inputs(
    app_modules: &[(String, String)],
) -> (Vec<PackageModuleInput>, bool) {
    let mentions = |needle: &str| app_modules.iter().any(|(_, src)| src.contains(needle));
    let uses_wire = mentions("std.httpwire");
    let uses_file = mentions("std.httpfile");
    let uses_httpclient = mentions("std.httpclient");
    let uses_http = mentions("std.http.");
    let uses_httpserver = mentions("std.httpserver");
    let uses_any_http = uses_wire || uses_file || uses_httpclient || uses_http || uses_httpserver;

    let uses_signal = mentions("std.signal");
    let uses_netpoll = mentions("std.netpoll");
    let uses_thread = mentions("std.thread") || mentions("std.atomic");
    let uses_netx = mentions("std.udp")
        || mentions("std.ipc")
        || mentions("std.dns")
        || mentions("std.sysplat_netx");
    let uses_fsx = mentions("std.fsx") || mentions("std.sysplat_fsx");
    let uses_info = mentions("std.info") || mentions("std.sysplat_info");
    let uses_sysx = uses_fsx || uses_info;
    let uses_dl = mentions("std.dl") || mentions("std.sysplat_dl");
    let uses_sqlite = mentions("std.sqlite") || mentions("std.sysplat_sqlite");
    let uses_any_sys = uses_any_http
        || uses_signal
        || uses_netpoll
        || uses_thread
        || uses_netx
        || uses_sysx
        || uses_dl
        || uses_sqlite
        || [
            "std.syscommon",
            "std.sysplat_win",
            "std.sysplat_lnx",
            "std.sysplat_mac",
            "std.sysplat_mac_proc",
            "std.path",
            "std.file",
            "std.env",
            "std.process",
            "std.io",
            "std.time",
            "std.rand",
            "std.storage",
            "std.zip",
            "std.fs",
            "std.filedigest",
            "std.buffer",
            "std.bytestream",
            "std.tty",
        ]
        .iter()
        .any(|m| mentions(m));

    let uses_json = mentions("std.json");
    let uses_csv = mentions("std.csv");
    let uses_any_asm = uses_any_sys
        || uses_json
        || uses_csv
        || [
            "std.list",
            "std.char",
            "std.conv",
            "std.hash",
            "std.bytes",
            "std.map",
            "std.url",
            "std.digest",
            "std.unicode",
            "std.regex",
            "std.ffi_frame",
            "std.memstorage",
            "std.streamio",
            "std.digest_io",
            "std.collections",
            "std.algo",
            "std.crypto",
            "std.cancel",
            "std.sync",
            "std.cli",
            "std.log",
            "std.config",
            "std.archive",
            "std.ansi",
            "std.reactor",
            "std.taskgroup",
            "std.netaddr",
            "std.wsframe",
            "std.httprouter",
            "std.tz",
            "std.cryptox",
            "std.kdf",
            "std.ecc",
            "std.x509",
            "std.tar",
            "std.zipwrite",
            "std.binenc",
            "std.jsonwriter",
            "std.db",
            "std.specs",
            "std.yaml",
            "std.xml",
            "std.toml",
            "std.mime",
            "std.bigint",
            "std.decimal",
            "std.stats",
            "std.linalg",
            "std.protobuf",
            "std.hpack",
            "std.http2",
            "std.lz4",
            "std.zstd",
            "std.jwt",
            "std.totp",
            "std.mcu",
            "std.noalloc",
            "std.crc",
            "std.cobs",
            "std.slip",
            "std.mqtt",
            "std.modbus",
            "std.hal_specs",
            "std.glob",
            "std.diff",
            "std.template",
            "std.wcwidth",
            "std.metrics",
            "std.trace",
            "std.pgwire",
        ]
        .iter()
        .any(|m| mentions(m));

    if !uses_any_asm {
        return (stdlib_inputs(), false);
    }

    let mut out = Vec::new();
    let push = |out: &mut Vec<PackageModuleInput>, name: &str, content: String| {
        let base = name.trim_end_matches(".at").to_string();
        out.push(PackageModuleInput {
            package: ace_core::source::packages::STDLIB_PACKAGE.to_string(),
            version: ace_core::source::packages::STDLIB_VERSION.to_string(),
            id: base,
            source: content,
            provider: None,
        });
    };

    for (name, content) in ace_core::source::packages::stdlib_assembled_files() {
        push(&mut out, &name, content);
    }
    if uses_json {
        out.push(ace_core::source::packages::auto_json_input());
    }
    if uses_csv {
        out.push(ace_core::source::packages::auto_csv_input());
    }
    if uses_any_sys {
        for (name, content) in ace_core::source::packages::stdlib_sys_files() {
            if matches!(name.as_str(), "sysplat_mac.at" | "sysplat_mac_proc.at")
                && !mentions("std.sysplat_mac")
            {
                continue;
            }
            push(&mut out, &name, content);
        }
    }
    if uses_signal {
        for (name, content) in ace_core::source::packages::stdlib_signal_files() {
            push(&mut out, &name, content);
        }
    }
    if uses_netpoll {
        for (name, content) in ace_core::source::packages::stdlib_netpoll_files() {
            push(&mut out, &name, content);
        }
    }
    if uses_thread {
        for (name, content) in ace_core::source::packages::stdlib_thread_files() {
            push(&mut out, &name, content);
        }
    }
    if uses_netx {
        for (name, content) in ace_core::source::packages::stdlib_netx_files() {
            push(&mut out, &name, content);
        }
    }
    if uses_sysx {
        for (name, content) in ace_core::source::packages::stdlib_sysx_files() {
            let needed = match name.as_str() {
                "sysplat_fsx.at" | "fsx.at" => uses_fsx,
                "sysplat_info.at" | "info.at" => uses_info,
                _ => true,
            };
            if needed {
                push(&mut out, &name, content);
            }
        }
    }
    if uses_dl {
        for (name, content) in ace_core::source::packages::stdlib_dl_files() {
            push(&mut out, &name, content);
        }
    }
    if uses_sqlite {
        for (name, content) in ace_core::source::packages::stdlib_sqlite_files() {
            push(&mut out, &name, content);
        }
    }
    if uses_any_http {
        for (name, content) in ace_core::source::packages::stdlib_http_files() {
            let needed = match name.as_str() {
                "httpwire.at" => {
                    uses_wire || uses_file || uses_http || uses_httpclient || uses_httpserver
                }
                "httpfile.at" => uses_file || uses_http,
                "httpclient.at" => uses_httpclient || uses_http,
                "http.at" => uses_http,
                "httpserver.at" => uses_httpserver,
                _ => true,
            };
            if needed {
                push(&mut out, &name, content);
            }
        }
    }
    (out, true)
}

/// Run the consumer's preparation on the bound, concrete package graph with an
/// optional explicit `PackageAssemblyContext`.
pub fn compile_package_product_auto_prepared_with_context(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
    context: Option<&PackageAssemblyContext>,
    prepare: impl FnOnce(&mut BoundPackages) -> Result<(), Vec<Diagnostic>>,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    let mut caps = caps.to_vec();
    let packages = ace_core::source::packages::PACKAGES_CAPABILITY;
    if !caps.iter().any(|cap| cap == packages) {
        caps.push(packages.into());
    }
    // PLAN-1131 (r2): a module's legacy `use auto.str` / `use auto.result`
    // resolves against the frozen legacy modules unless the program brings
    // its own module of that name.
    let sources: Vec<&str> = inputs.iter().map(|unit| unit.source.as_str()).collect();
    let (legacy_text, legacy_result) = ace_core::source::adapter::legacy_auto_imports(&sources);
    let mut inputs_owned: Vec<PackageModuleInput> = inputs.to_vec();
    let has = |package: &str, id: &str| {
        inputs
            .iter()
            .any(|unit| unit.package == package && unit.id == id)
    };
    for (package, id, wanted, source) in [
        (
            "auto",
            "str",
            legacy_text,
            ace_core::source::adapter::legacy_auto_str_module_source(),
        ),
        (
            "auto",
            "result",
            legacy_result,
            ace_core::source::adapter::legacy_auto_result_module_source().to_string(),
        ),
    ] {
        if wanted && !has(package, id) {
            inputs_owned.push(PackageModuleInput {
                package: package.into(),
                version: "1.0.0".into(),
                id: id.into(),
                source,
                provider: None,
            });
        }
    }
    let inputs = &inputs_owned[..];
    let mut bound = match context {
        Some(ctx) => ace_core::source::packages::bind_packages_auto_with_context(
            inputs, entry, &caps, budget, ctx,
        ),
        None => ace_core::source::packages::bind_packages_auto(inputs, entry, &caps, budget),
    }
    .map_err(|e| vec![e])?;
    let profile = SourceProfile::Auto;
    ace_core::source::adapter::graft_package_stdlib_text(&mut bound)
        .map_err(|d| vec![bound.locate(d)])?;
    ace_core::source::adapter::graft_package_integer_parse(&mut bound)
        .map_err(|d| vec![bound.locate(d)])?;
    ace_core::source::adapter::graft_package_u64_parse(&mut bound)
        .map_err(|d| vec![bound.locate(d)])?;
    ace_core::source::adapter::graft_package_migration_types(&mut bound)
        .map_err(|d| vec![bound.locate(d)])?;
    ace_core::source::adapter::complete_auto_signatures(&mut bound.program)
        .map_err(|ds| locate_all(&bound, ds))?;
    // Synthesize `Map<str, V>` before `instantiate_auto_program_scoped` so
    // `discover_auto_instance_calls` (which runs `resolve`) never sees raw
    // `Map<K, V>` when a package also imports generic stdlib items (e.g. `std.json`).
    let map_start = bound.source_len() + 1;
    let (map_names, map_source) =
        ace_core::source::map_synth::synthesize_package_maps(&mut bound.program, map_start)
            .map_err(|ds| locate_all(&bound, ds))?;
    if !map_names.is_empty() {
        for mname in &map_names {
            bound.type_origins.insert(
                mname.clone(),
                ("__ace".into(), "stdlib_map".into(), mname.clone()),
            );
            for meth in [
                "new", "set", "insert", "get", "get_or", "contains", "has", "remove", "clear",
                "len", "size", "keys",
            ] {
                bound.origins.insert(
                    format!("{mname}.{meth}"),
                    (
                        "__ace".into(),
                        "stdlib_map".into(),
                        format!("{mname}.{meth}"),
                    ),
                );
            }
        }
        bound.input_hash = ace_core::runtime_contract::sha256_hex(
            format!("package/stdlib-map/1\n{}\n{map_source}", bound.input_hash).as_bytes(),
        );
        bound
            .segments
            .push(ace_core::source::packages::PackageSegment {
                package: "__ace".into(),
                module: "stdlib_map".into(),
                source: map_source,
                start: map_start,
            });
    }
    if bound.program.has_instance_templates() {
        let origins = &bound.origins;
        let type_origins = &bound.type_origins;
        let version_by_module: std::collections::BTreeMap<_, _> = inputs
            .iter()
            .map(|unit| {
                (
                    (unit.package.as_str(), unit.id.as_str()),
                    unit.version.as_str(),
                )
            })
            .collect();
        let linked = crate::instances::instantiate_auto_program_scoped(
            &mut bound.program,
            &caps,
            |symbol| {
                let (package, module, name) = origins
                    .get(symbol)
                    .or_else(|| type_origins.get(symbol))
                    .expect("package template origin");
                let version = version_by_module
                    .get(&(package.as_str(), module.as_str()))
                    .copied()
                    .unwrap_or("1.0.0");
                crate::ident::sq_hash(
                    "ac1088/package-template/v1",
                    &[
                        package.as_bytes(),
                        version.as_bytes(),
                        module.as_bytes(),
                        name.as_bytes(),
                    ],
                )
            },
        )
        .map_err(|ds| locate_all(&bound, ds))?;
        for (concrete, template) in &linked.records {
            let origin = bound.type_origins[template].clone();
            bound.type_origins.insert(concrete.clone(), origin);
        }
        for item in &bound.program.items {
            let ace_core::source::ast::Item::Type(record) = item else {
                continue;
            };
            let Some(template) = linked.records.get(&record.name.name) else {
                continue;
            };
            for method in &record.methods {
                let source = format!("{template}.{}", method.name.name);
                if let Some(origin) = bound.origins.get(&source).cloned() {
                    bound
                        .origins
                        .insert(format!("{}.{}", record.name.name, method.name.name), origin);
                }
            }
        }
        for (concrete, template) in linked.functions {
            let origin = bound.origins.get(&template).cloned().unwrap_or_else(|| {
                let (owner, method) = template.rsplit_once('.').expect("record method origin");
                let record = &linked.records[owner];
                bound.origins[&format!("{record}.{method}")].clone()
            });
            bound.origins.insert(concrete, origin);
        }
    }
    ace_core::source::json_encode_synth::synthesize_json_encodable_methods(&mut bound.program)
        .map_err(|ds| locate_all(&bound, ds))?;
    for item in &bound.program.items {
        let ace_core::source::ast::Item::Type(record) = item else {
            continue;
        };
        if let Some((pkg, module, short)) = bound.type_origins.get(&record.name.name).cloned() {
            for method in &record.methods {
                if method.name.name == "json_encode" {
                    bound
                        .origins
                        .entry(format!("{}.json_encode", record.name.name))
                        .or_insert_with(|| {
                            (pkg.clone(), module.clone(), format!("{short}.json_encode"))
                        });
                }
            }
        }
    }
    prepare(&mut bound).map_err(|ds| locate_all(&bound, ds))?;
    let resolved =
        resolve_with(&bound.program, &caps, profile).map_err(|ds| locate_all(&bound, ds))?;
    typecheck_with(&resolved, profile).map_err(|ds| locate_all(&bound, ds))?;
    let parts = emit_resolved_packages_parts_profile(&resolved, &bound, "packages", profile)
        .map_err(|ds| locate_all(&bound, ds))?;
    let checked = ace_core::verify::verify_auto_language(parts.bundle)
        .map_err(|ds| locate_all(&bound, ds))?;
    Ok(PackageProduct {
        compiled: CompiledSource {
            profile: parts.profile,
            input_hash: parts.input_hash,
            atom_text: parts.atom_text,
            checked,
        },
        bound,
    })
}

/// PLAN-946：aggregates 域的 packages 前门。与 [`compile_package_product`]
/// 同一 resolver/typecheck/emitter 管线，仅 profile 换为 PLAN-962 的
/// `SourceProfile::Aggregates`、HIR 验证走 closures-superset 家族入口
/// （`verify_closures`，与 `compile_aggregates_source` 一致）。承载 List
/// 参数/返回的公共函数（如 `std.list`）；基面 collections/text-record
/// packages 路径保持逐字节不动（`source.list-value-context` 拒绝仍是
/// 其冻结面，见 PLAN-946 T-01 冻结表）。
pub fn compile_package_product_aggregates(
    inputs: &[PackageModuleInput],
    entry: &str,
    caps: &[String],
    budget: FrontBudget,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    // PLAN-946: the aggregates lane carries the 962 admission capability
    // (`av.aggregates/1`) — mir_verify's PLACE relaxation, the native
    // collections emitter and the AV shared-param admission all key on it.
    let mut lane_caps: Vec<String> = caps.to_vec();
    if !lane_caps
        .iter()
        .any(|c| c == ace_core::source::AGGREGATES_ADMISSION_CAP)
    {
        lane_caps.push(ace_core::source::AGGREGATES_ADMISSION_CAP.into());
    }
    let bound =
        ace_core::source::packages::bind_packages_aggregates(inputs, entry, &lane_caps, budget)
            .map_err(|e| vec![e])?;
    compile_bound_packages_aggregates(bound, &lane_caps)
}

/// Cold/retained shared compile over an already-bound package graph. The
/// caller retains the graph's identity/visibility admission.
pub fn compile_bound_packages(
    bound: BoundPackages,
    caps: &[String],
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    let resolved = resolve_with(&bound.program, caps, SourceProfile::TextRecord)
        .map_err(|ds| locate_all(&bound, ds))?;
    typecheck_with(&resolved, SourceProfile::TextRecord).map_err(|ds| locate_all(&bound, ds))?;
    let parts = emit_resolved_packages_parts(&resolved, &bound, "packages")
        .map_err(|ds| locate_all(&bound, ds))?;
    let checked =
        ace_core::verify::verify_text_record(parts.bundle).map_err(|ds| locate_all(&bound, ds))?;
    Ok(PackageProduct {
        compiled: CompiledSource {
            profile: parts.profile,
            input_hash: parts.input_hash,
            atom_text: parts.atom_text,
            checked,
        },
        bound,
    })
}

/// PLAN-946：已绑定包图的 aggregates 编译（镜像 [`compile_bound_packages`]，
/// 见 [`compile_package_product_aggregates`]）。
pub fn compile_bound_packages_aggregates(
    bound: BoundPackages,
    caps: &[String],
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    let resolved = resolve_with(&bound.program, caps, SourceProfile::Aggregates)
        .map_err(|ds| locate_all(&bound, ds))?;
    // PLAN-982（aggregates 文本入口裁定，2026-11-19）：**入口专属纪律＋受检
    // 产物能力写入**。借用 `str` 形参只属于入口 `fn main(input str)`（受检
    // 文本入口，`ac.runtime.text.v1` 谱系）；非入口 fn 带 `str` 形参 ⇒ 具名
    // 拒绝。入口带借用 `str` 形参 ⇒ 能力写入受检产物（运行端从入口所属单
    // 元核对能力与 `StrView` 签名——`execute_program_text_platform` 前门）。
    // 绑定层把非入口 fn 改名（`p3_<mod>_<name>`），入口保持裸名——这是车道
    // 内入口身份的结构性判据。
    let mut entry_takes_text = false;
    for f in &resolved.fns {
        if !f
            .params
            .iter()
            .any(|p| matches!(p, ace_core::source::resolve::VT::Str))
        {
            continue;
        }
        if f.name == "main" {
            entry_takes_text = true;
        } else {
            return Err(locate_all(
                &bound,
                vec![Diagnostic::new(
                    ace_core::atom_text::Stage::Text,
                    "source.text-entry-param",
                    format!(
                        "borrowed `str` parameters are the text entry's own face                          (`fn main(input str)`); `{}` is not the entry",
                        f.name
                    ),
                    f.name_span,
                )],
            ));
        }
    }
    typecheck_with(&resolved, SourceProfile::Aggregates).map_err(|ds| locate_all(&bound, ds))?;
    let parts = emit_resolved_packages_parts_profile(
        &resolved,
        &bound,
        "packages",
        SourceProfile::Aggregates,
    )
    .map_err(|ds| locate_all(&bound, ds))?;
    let mut checked =
        ace_core::verify::verify_closures(parts.bundle).map_err(|ds| locate_all(&bound, ds))?;
    if entry_takes_text {
        checked.require_capability(ace_core::text_resources::RUNTIME_TEXT_CAPABILITY);
    }
    Ok(PackageProduct {
        compiled: CompiledSource {
            profile: parts.profile,
            input_hash: parts.input_hash,
            atom_text: parts.atom_text,
            checked,
        },
        bound,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_core::source::packages::PACKAGES_CAPABILITY;

    fn input(package: &str, id: &str, source: &str) -> PackageModuleInput {
        PackageModuleInput {
            package: package.into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: source.into(),
            provider: None,
        }
    }

    #[test]
    fn package_graph_reaches_checked_hir_in_the_text_record_domain() {
        let inputs = [
            input(
                "lib",
                "std",
                "pub const BASE int = 40\npub fn greet() str { return \"m2\" }\npub type P { x int\n fn sum() int { return .x } }",
            ),
            input(
                "app",
                "main",
                "use lib.std.greet\nuse lib.std.P\nuse lib.std.BASE\nvar count int = 0\npub fn bump() int { count = count + 1\n return count }\nfn main() int { let p = P { x: BASE }\n let n = bump()\n return p.sum() + n }",
            ),
        ];
        let product = compile_package_product(
            &inputs,
            "app::main",
            &[PACKAGES_CAPABILITY.into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
        .unwrap();
        assert!(product.bound.module_init_fns.contains_key("app::main"));
        let checked = &product.compiled.checked;
        assert!(checked
            .bundle()
            .modules
            .iter()
            .any(|m| m.defs.iter().any(|d| d.id_text == "d_main")));
        let syms: Vec<&String> = checked
            .bundle()
            .modules
            .iter()
            .flat_map(|m| {
                m.defs.iter().filter_map(|d| match &d.kind {
                    ace_core::hir::DefKind::Intrinsic { symbol, .. } => Some(symbol),
                    _ => None,
                })
            })
            .collect();
        assert!(
            syms.iter()
                .any(|s| s.as_str() == "module.global.get:g3_libm3_std_BASE"),
            "{syms:?}"
        );
        assert!(
            syms.iter()
                .any(|s| s.as_str() == "module.global.set:g3_appm4_main_count"),
            "{syms:?}"
        );
    }

    #[test]
    fn package_type_and_visibility_failures_keep_source_location() {
        let inputs = [
            input("lib", "std", "pub fn give(x bool) int { return 1 }"),
            input(
                "app",
                "main",
                "use lib.std.give\nfn main() int { return give(1) }",
            ),
        ];
        let ds = compile_package_product(
            &inputs,
            "app::main",
            &[PACKAGES_CAPABILITY.into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
        .err()
        .unwrap();
        assert_eq!(ds[0].module, "app::main", "{ds:?}");
        let src = &inputs[1].source;
        assert!(
            ds[0].diagnostic.span.start >= src.find("give(1)").unwrap()
                && ds[0].diagnostic.span.end <= src.len(),
            "{ds:?}"
        );
    }

    #[test]
    fn package_generic_record_templates_reach_checked_hir_963() {
        // PLAN-963（V-G06）：记录模板在 lib 声明、实例在 app 与 lib 两侧使用，
        // 扁平程序级单态化后四端只见具体记录（模板不再抵达 resolve/HIR）。
        let inputs = [
            input(
                "lib",
                "geo",
                "pub type Point<T> { x T\n fn get() T { return .x } }\npub fn mk(v int) Point<int> { return Point { x: v } }",
            ),
            input(
                "app",
                "main",
                "use lib.geo.Point\nuse lib.geo.mk\nfn main() int { let q Point<int> = Point { x: 2 }\n let r Point<int> = mk(40)\n return q.get() + r.get() }",
            ),
        ];
        let product = compile_package_product(
            &inputs,
            "app::main",
            &[PACKAGES_CAPABILITY.into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
        .unwrap();
        let text = &product.compiled.atom_text;
        assert!(text.contains("t3_libm3_geo_Point_int"), "instance missing");
        assert!(!text.contains("Point<T>"), "template residue in atom text");
        assert!(product
            .compiled
            .checked
            .bundle()
            .modules
            .iter()
            .any(|m| m.defs.iter().any(|d| d.id_text == "d_main")));
    }
}

// ---------------------------------------------------------------------------
// PLAN-1043（T-04）：装配 lane——候选发现（宿主扫描）、按上下文组装输入、
// 显式装配编译入口。选择模型/绑定/求值都在 ace-core packages owner；本层
// 只做盘上候选闭包与入口编排，不建第二 loader/binder。
// ---------------------------------------------------------------------------

use ace_core::source::packages::{
    classify_provider_file_name, select_provider_source, PackageAssemblyContext,
    PackageDiagnostic as AsmPackageDiagnostic, PackageImplLayer, PackageModuleInput as AsmInput,
    ProviderFileKind, ProviderKind, ProviderSourceError, IN_CAPABILITY, PACKAGES_CAPABILITY,
};
use std::collections::{BTreeMap, BTreeSet};

/// 装配 lane 的能力集（packages 面 + `#in` 编译期命名空间）。
pub fn assembled_caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string(), IN_CAPABILITY.to_string()]
}

/// PLAN-972（T-02）：装配 aggregates lane 的能力集（packages 面 + `#in`
/// 编译期命名空间 + PLAN-962 `av.aggregates/1` 准入）。
pub fn assembled_aggregates_caps() -> Vec<String> {
    let mut caps = assembled_caps();
    if !caps
        .iter()
        .any(|c| c == ace_core::source::AGGREGATES_ADMISSION_CAP)
    {
        caps.push(ace_core::source::AGGREGATES_ADMISSION_CAP.into());
    }
    caps
}

/// 扫描一个平铺候选目录 → (文件名, 内容) 闭包（按名排序；非本合同文件
/// 与旧 `.vm.at` 目标层被分类器忽略）。无递归、无搜索路径猜测。
pub fn discover_provider_sources(dir: &std::path::Path) -> Result<Vec<(String, String)>, String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| format!("scan {}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| classify_provider_file_name(n).is_some())
        .collect();
    names.sort();
    let mut out = Vec::with_capacity(names.len());
    for n in names {
        let content =
            std::fs::read_to_string(dir.join(&n)).map_err(|e| format!("read {}: {e}", n))?;
        out.push((n, content));
    }
    Ok(out)
}

/// 由文件闭包 + 显式上下文组装包输入：公共 `.at` 成模块，实现候选按
/// backend/provider/target 选择挂到对应模块（选择错误具名上抛）。
/// `available` 读集同步进 ctx（增删候选即失效身份）。
pub fn assemble_package_inputs(
    files: &[(String, String)],
    entry: &str,
    ctx: &mut PackageAssemblyContext,
) -> Result<Vec<AsmInput>, String> {
    let mut publics: BTreeMap<String, String> = BTreeMap::new();
    let mut candidates: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (name, content) in files {
        match classify_provider_file_name(name) {
            Some((ProviderFileKind::Public, base)) => {
                if publics.insert(base.clone(), content.clone()).is_some() {
                    return Err(format!("duplicate public module file for `{base}`"));
                }
            }
            Some((ProviderFileKind::Provider(kind), base)) => {
                let slot = candidates.entry(base.clone()).or_default();
                let label = kind.label().to_string();
                if slot.insert(label, content.clone()).is_some() {
                    return Err(format!(
                        "duplicate `{}` provider candidate for `{base}`",
                        kind.label()
                    ));
                }
            }
            None => {}
        }
    }
    // 候选存在性读集（进 ctx 身份）。
    ctx.available = candidates
        .iter()
        .map(|(base, kinds)| {
            (
                base.clone(),
                kinds
                    .keys()
                    .filter_map(|l| match l.as_str() {
                        "at" => Some(ProviderKind::At),
                        "c" => Some(ProviderKind::C),
                        "rs" => Some(ProviderKind::Rs),
                        "py" => Some(ProviderKind::Py),
                        _ => None,
                    })
                    .collect::<BTreeSet<ProviderKind>>(),
            )
        })
        .collect();
    let entry_module = entry.rsplit("::").next().unwrap_or(entry);
    if !publics.contains_key(entry_module) {
        return Err(format!(
            "entry module `{entry_module}` has no public source"
        ));
    }
    let mut inputs = Vec::new();
    for (base, source) in &publics {
        let provider = match candidates.get(base) {
            None => None,
            Some(kinds) => {
                let set: BTreeSet<ProviderKind> = kinds
                    .keys()
                    .filter_map(|l| match l.as_str() {
                        "at" => Some(ProviderKind::At),
                        "c" => Some(ProviderKind::C),
                        "rs" => Some(ProviderKind::Rs),
                        "py" => Some(ProviderKind::Py),
                        _ => None,
                    })
                    .collect();
                let sel = select_provider_source(base, &set, ctx.backend, ctx.provider, ctx.target)
                    .map_err(|e: ProviderSourceError| format!("{}: {}", e.code(), e.message()))?;
                sel.provider.map(|kind| PackageImplLayer {
                    kind,
                    source: kinds.get(kind.label()).cloned().unwrap_or_default(),
                })
            }
        };
        inputs.push(AsmInput {
            package: entry.split("::").next().unwrap_or(entry).to_string(),
            version: "1.0.0".to_string(),
            id: base.clone(),
            source: source.clone(),
            provider,
        });
    }
    Ok(inputs)
}

/// PLAN-1043：显式装配编译入口（文件闭包 → 组装 → 绑定 → 既有管线）。
/// 调用方保留组装后的 inputs 与 ctx（进 store 身份/恢复）。
pub fn compile_assembled_package(
    files: &[(String, String)],
    entry: &str,
    budget: FrontBudget,
    ctx: &mut PackageAssemblyContext,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    let inputs = assemble_package_inputs(files, entry, ctx).map_err(|e| {
        vec![PackageDiagnostic {
            module: entry.to_string(),
            function: None,
            diagnostic: Diagnostic::new(
                ace_core::atom_text::Stage::Bind,
                "assembly.discovery",
                e,
                ace_core::atom_text::Span { start: 0, end: 0 },
            ),
        }]
    })?;
    compile_assembled_inputs(&inputs, entry, budget, ctx)
}

/// 已组装输入的装配编译（恢复/再编译共用）。
pub fn compile_assembled_inputs(
    inputs: &[AsmInput],
    entry: &str,
    budget: FrontBudget,
    ctx: &PackageAssemblyContext,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    let caps = assembled_caps();
    let bound =
        ace_core::source::packages::bind_packages_assembled(inputs, entry, &caps, budget, ctx)
            .map_err(|e| vec![convert_asm_diag(e)])?;
    compile_bound_packages(bound, &caps)
}

fn extract_ident(s: &str) -> &str {
    let end = s
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .count();
    &s[..end]
}

/// Extract referenced `std.<module>` identifiers from Auto source text, covering
/// `std.<mod>`, `std::<mod>`, and braced forms like `std.{a, b}`.
fn extract_std_module_refs(src: &str, out: &mut BTreeSet<String>) {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    while i + 4 <= bytes.len() {
        if &bytes[i..i + 3] == b"std" {
            let prev_is_ident = i > 0
                && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if !prev_is_ident {
                let sep_len = if bytes.get(i + 3) == Some(&b'.') {
                    1
                } else if bytes.get(i + 3..i + 5) == Some(b"::") {
                    2
                } else {
                    0
                };
                if sep_len > 0 {
                    let after = &src[i + 3 + sep_len..];
                    if let Some(brace_inner) = after.strip_prefix('{') {
                        if let Some(close) = brace_inner.find('}') {
                            for part in brace_inner[..close].split(',') {
                                let ident = extract_ident(part.trim());
                                if !ident.is_empty() {
                                    out.insert(ident.to_string());
                                }
                            }
                            i += 3 + sep_len + 1 + close + 1;
                            continue;
                        }
                    } else {
                        let ident = extract_ident(after);
                        if !ident.is_empty() {
                            out.insert(ident.to_string());
                        }
                    }
                }
            }
        }
        i += 1;
    }
}

/// Prune assembled `std` inputs to the transitive `std.<module>` dependency closure
/// reachable from all non-`std` inputs plus `keep_std_seeds`, preserving original input order.
fn prune_std_inputs_to_transitive_closure(
    inputs: Vec<AsmInput>,
    keep_std_seeds: &BTreeSet<String>,
) -> Vec<AsmInput> {
    let std_pkg = ace_core::source::packages::STDLIB_PACKAGE;
    let mut by_id: BTreeMap<String, usize> = BTreeMap::new();
    let mut needed: BTreeSet<String> = keep_std_seeds.clone();

    for (idx, m) in inputs.iter().enumerate() {
        if m.package == std_pkg {
            by_id.entry(m.id.clone()).or_insert(idx);
        } else {
            extract_std_module_refs(&m.source, &mut needed);
            if let Some(layer) = &m.provider {
                extract_std_module_refs(&layer.source, &mut needed);
            }
        }
    }

    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut queue: std::collections::VecDeque<String> = needed.into_iter().collect();
    while let Some(id) = queue.pop_front() {
        if !visited.insert(id.clone()) {
            continue;
        }
        if let Some(&idx) = by_id.get(&id) {
            let m = &inputs[idx];
            let mut deps = BTreeSet::new();
            extract_std_module_refs(&m.source, &mut deps);
            if let Some(layer) = &m.provider {
                extract_std_module_refs(&layer.source, &mut deps);
            }
            for dep in deps {
                if !visited.contains(&dep) {
                    queue.push_back(dep);
                }
            }
        }
    }

    inputs
        .into_iter()
        .filter(|m| m.package != std_pkg || visited.contains(&m.id))
        .collect()
}

/// PLAN-973（T-02）：系统库消费者入口——app 文件 + 972 冻结装配集 +
/// **系统库冻结装配集**（std 下的 sysplat/path/file/env/process/time/
/// rand/storage/syscommon）。两集身份同纪律；只有系统入口的消费者并入
/// sys 集，普通 972 消费者的 whole-set 构建不携带系统平台声明。
pub fn assemble_stdlib_sys_inputs(
    app_files: &[(String, String)],
    entry: &str,
    ctx: &mut PackageAssemblyContext,
) -> Result<Vec<AsmInput>, String> {
    let mut inputs = assemble_stdlib_aggregates_inputs_raw(app_files, entry, ctx)?;
    let mut sys_seeds: BTreeSet<String> = BTreeSet::new();
    let mut push = |name: &str, content: &str| {
        let base = name.trim_end_matches(".at").to_string();
        sys_seeds.insert(base.clone());
        inputs.push(AsmInput {
            package: ace_core::source::packages::STDLIB_PACKAGE.to_string(),
            version: ace_core::source::packages::STDLIB_VERSION.to_string(),
            id: base,
            source: content.to_string(),
            provider: None,
        });
    };
    let mentions = |needle: &str| app_files.iter().any(|(_, src)| src.contains(needle));
    for (name, content) in ace_core::source::packages::stdlib_sys_files() {
        if matches!(name.as_str(), "sysplat_mac.at" | "sysplat_mac_proc.at")
            && ctx.target != ace_core::source::packages::TargetOs::Macos
            && !mentions("std.sysplat_mac")
        {
            continue;
        }
        push(&name, &content);
    }
    if mentions("std.signal") {
        for (name, content) in ace_core::source::packages::stdlib_signal_files() {
            push(&name, &content);
        }
    }
    if mentions("std.netpoll") {
        for (name, content) in ace_core::source::packages::stdlib_netpoll_files() {
            push(&name, &content);
        }
    }
    if mentions("std.thread") || mentions("std.atomic") {
        for (name, content) in ace_core::source::packages::stdlib_thread_files() {
            push(&name, &content);
        }
    }
    if mentions("std.udp")
        || mentions("std.ipc")
        || mentions("std.dns")
        || mentions("std.sysplat_netx")
    {
        for (name, content) in ace_core::source::packages::stdlib_netx_files() {
            push(&name, &content);
        }
    }
    let uses_fsx2 = mentions("std.fsx") || mentions("std.sysplat_fsx");
    let uses_info2 = mentions("std.info") || mentions("std.sysplat_info");
    if uses_fsx2 || uses_info2 {
        for (name, content) in ace_core::source::packages::stdlib_sysx_files() {
            let needed = match name.as_str() {
                "sysplat_fsx.at" | "fsx.at" => uses_fsx2,
                "sysplat_info.at" | "info.at" => uses_info2,
                _ => true,
            };
            if needed {
                push(&name, &content);
            }
        }
    }
    if mentions("std.dl") || mentions("std.sysplat_dl") {
        for (name, content) in ace_core::source::packages::stdlib_dl_files() {
            push(&name, &content);
        }
    }
    if mentions("std.sqlite") || mentions("std.sysplat_sqlite") {
        for (name, content) in ace_core::source::packages::stdlib_sqlite_files() {
            push(&name, &content);
        }
    }
    // The HTTP modules carry `platform.net.*` host imports; only a consumer
    // that names them may inherit those requirements (every import of an
    // assembled package is authorized before execution).
    let uses_wire = mentions("std.httpwire");
    let uses_file = mentions("std.httpfile");
    let uses_httpclient = mentions("std.httpclient");
    let uses_httpserver = mentions("std.httpserver");
    let uses_http = mentions("std.http.");
    for (name, content) in ace_core::source::packages::stdlib_http_files() {
        let needed = match name.as_str() {
            "httpwire.at" => uses_wire || uses_file || uses_http || uses_httpclient,
            "httpfile.at" => uses_file || uses_http,
            "httpclient.at" => uses_httpclient || uses_http,
            "httpserver.at" => uses_httpserver,
            "http.at" => uses_http,
            _ => true,
        };
        if needed {
            push(&name, &content);
        }
    }
    Ok(prune_std_inputs_to_transitive_closure(inputs, &sys_seeds))
}

/// PLAN-972（T-02）：装配 aggregates 线的冻结装配 std 集输入（package
/// `std`；公共 `.at` 成模块，候选按同一显式上下文选择——现集为纯 Auto
/// 模块，无候选）。实现层身份在绑定面按 `is_frozen_std_assembled_module`
/// 逐字节核验（仓外来源拒绝）。
pub fn frozen_std_assembled_inputs(
    ctx: &mut PackageAssemblyContext,
) -> Result<Vec<AsmInput>, String> {
    let mut publics: BTreeMap<String, String> = BTreeMap::new();
    let mut candidates: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (name, content) in ace_core::source::packages::stdlib_assembled_files() {
        match classify_provider_file_name(&name) {
            Some((ProviderFileKind::Public, base)) => {
                if publics.insert(base.clone(), content.clone()).is_some() {
                    return Err(format!("duplicate std public module file for `{base}`"));
                }
            }
            Some((ProviderFileKind::Provider(_), base)) => {
                let slot = candidates.entry(base.clone()).or_default();
                let (label, kind) = match classify_provider_file_name(&name) {
                    Some((ProviderFileKind::Provider(k), _)) => (k.label().to_string(), k),
                    _ => unreachable!("classified above"),
                };
                if slot.insert(label, content.clone()).is_some() {
                    return Err(format!(
                        "duplicate `{}` std provider candidate for `{base}`",
                        kind.label()
                    ));
                }
            }
            None => {
                return Err(format!(
                    "std assembled file `{name}` is not a provider-source name"
                ))
            }
        }
    }
    let mut inputs = Vec::new();
    for (base, source) in &publics {
        let provider = match candidates.get(base) {
            None => None,
            Some(kinds) => {
                let set: BTreeSet<ProviderKind> = kinds
                    .keys()
                    .filter_map(|l| match l.as_str() {
                        "at" => Some(ProviderKind::At),
                        "c" => Some(ProviderKind::C),
                        "rs" => Some(ProviderKind::Rs),
                        "py" => Some(ProviderKind::Py),
                        _ => None,
                    })
                    .collect();
                let sel = select_provider_source(base, &set, ctx.backend, ctx.provider, ctx.target)
                    .map_err(|e: ProviderSourceError| format!("{}: {}", e.code(), e.message()))?;
                sel.provider.map(|kind| PackageImplLayer {
                    kind,
                    source: kinds.get(kind.label()).cloned().unwrap_or_default(),
                })
            }
        };
        inputs.push(AsmInput {
            package: ace_core::source::packages::STDLIB_PACKAGE.to_string(),
            version: ace_core::source::packages::STDLIB_VERSION.to_string(),
            id: base.clone(),
            source: source.clone(),
            provider,
        });
    }
    Ok(inputs)
}

fn assemble_stdlib_aggregates_inputs_raw(
    app_files: &[(String, String)],
    entry: &str,
    ctx: &mut PackageAssemblyContext,
) -> Result<Vec<AsmInput>, String> {
    let mut inputs = assemble_package_inputs(app_files, entry, ctx)?;
    inputs.extend(frozen_std_assembled_inputs(ctx)?);
    Ok(inputs)
}

/// PLAN-972（T-02）：装配 aggregates 线的应用输入组装——调用方平铺 app
/// 目录（package 取自 entry，同一 1043 单包装配规则）+ 冻结装配 std 集。
/// app 候选照常进 `ctx.available` 读集；std 集候选（现无）按 base 名并入
/// 同一读集（与 app 同名 base 保守合并失效——身份保守方向）。
pub fn assemble_stdlib_aggregates_inputs(
    app_files: &[(String, String)],
    entry: &str,
    ctx: &mut PackageAssemblyContext,
) -> Result<Vec<AsmInput>, String> {
    let inputs = assemble_stdlib_aggregates_inputs_raw(app_files, entry, ctx)?;
    Ok(prune_std_inputs_to_transitive_closure(inputs, &BTreeSet::new()))
}

/// PLAN-972（T-02）：显式装配 aggregates 编译入口（app 文件闭包 + 冻结
/// std 集 → 组装 → 装配 aggregates 绑定（packages-aggregates-ct 裁剪）→
/// 既有 aggregates 管线）。调用方保留组装后的 inputs 与 ctx（进 store
/// 身份/恢复）。
pub fn compile_assembled_aggregates_package(
    app_files: &[(String, String)],
    entry: &str,
    budget: FrontBudget,
    ctx: &mut PackageAssemblyContext,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    let inputs = assemble_stdlib_aggregates_inputs(app_files, entry, ctx).map_err(|e| {
        vec![PackageDiagnostic {
            module: entry.to_string(),
            function: None,
            diagnostic: Diagnostic::new(
                ace_core::atom_text::Stage::Bind,
                "assembly.discovery",
                e,
                ace_core::atom_text::Span { start: 0, end: 0 },
            ),
        }]
    })?;
    compile_assembled_aggregates_inputs(&inputs, entry, budget, ctx)
}

/// PLAN-972（T-02）：已组装输入的装配 aggregates 编译（恢复/再编译共用）。
pub fn compile_assembled_aggregates_inputs(
    inputs: &[AsmInput],
    entry: &str,
    budget: FrontBudget,
    ctx: &PackageAssemblyContext,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    let lane_caps = assembled_aggregates_caps();
    let bound = ace_core::source::packages::bind_packages_assembled_aggregates(
        inputs, entry, &lane_caps, budget, ctx,
    )
    .map_err(|e| vec![convert_asm_diag(e)])?;
    compile_bound_packages_aggregates(bound, &lane_caps)
}

/// PLAN-1247 T-03: opt-in package-level `use.rs` / `use.c` compilation with an
/// explicitly admitted `AdmittedForeign` provider.
pub fn compile_assembled_aggregates_inputs_with_foreign(
    inputs: &[AsmInput],
    entry: &str,
    budget: FrontBudget,
    ctx: &PackageAssemblyContext,
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
) -> Result<PackageProduct, Vec<PackageDiagnostic>> {
    let mut lane_caps = assembled_aggregates_caps();
    for cap in [
        ace_foreign_contract::manual::SOURCE_CAP,
        ace_foreign_contract::resource::RESOURCE_CAP,
    ] {
        if !lane_caps.iter().any(|c| c == cap) {
            lane_caps.push(cap.to_string());
        }
    }
    let bound = ace_core::source::packages::bind_packages_assembled_aggregates_with_foreign(
        inputs, entry, &lane_caps, budget, ctx, foreign,
    )
    .map_err(|e| vec![convert_asm_diag(e)])?;
    let resolved = ace_core::source::resolve::resolve_aggregates_with_foreign(
        &bound.program,
        &lane_caps,
        foreign,
    )
    .map_err(|ds| locate_all(&bound, ds))?;
    typecheck_with(&resolved, SourceProfile::Aggregates).map_err(|ds| locate_all(&bound, ds))?;
    let parts = emit_resolved_packages_parts_profile(
        &resolved,
        &bound,
        "packages",
        SourceProfile::Aggregates,
    )
    .map_err(|ds| locate_all(&bound, ds))?;
    let checked = ace_core::verify::verify_foreign_closures(parts.bundle, foreign)
        .map_err(|ds| locate_all(&bound, ds))?;
    Ok(PackageProduct {
        compiled: CompiledSource {
            profile: parts.profile,
            input_hash: parts.input_hash,
            atom_text: parts.atom_text,
            checked,
        },
        bound,
    })
}

fn convert_asm_diag(d: AsmPackageDiagnostic) -> PackageDiagnostic {
    d
}

/// PLAN-1282 (Wave 10-C): Declarative CAP-driven stdlib assembly entry point.
/// Solves capability constraints against `profile` (failing closed with
/// `cap.profile-forbidden`) and selects the minimal legal stdlib module closure.
pub fn assemble_stdlib_for_cap_profile(
    profile: ace_core::source::packages::CapProfile,
    app_files: &[(String, String)],
    entry: &str,
    ctx: &mut PackageAssemblyContext,
) -> Result<(Vec<AsmInput>, ace_core::source::packages::CapSolveOutcome), String> {
    let outcome = ace_core::source::packages::solve_stdlib_for_profile(profile, app_files)
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    let spec = profile.spec();
    let mut inputs = if spec.allows_os_sys {
        assemble_stdlib_sys_inputs(app_files, entry, ctx)?
    } else {
        assemble_stdlib_aggregates_inputs(app_files, entry, ctx)?
    };
    inputs.retain(|m| {
        if m.package != ace_core::source::packages::STDLIB_PACKAGE {
            return true;
        }
        let req = ace_core::source::packages::module_required_cap(&m.id);
        !spec.forbidden_caps.contains(req) && spec.allowed_caps.contains(req)
    });
    Ok((inputs, outcome))
}

#[cfg(test)]
mod assembly_closure_tests {
    use super::*;
    use ace_core::source::packages::{AssemblyBackend, ProviderChoice, TargetOs};

    #[test]
    fn aggregates_pruning_keeps_only_transitive_std_closure() {
        let mut ctx =
            PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        let inputs = assemble_stdlib_aggregates_inputs(
            &[(
                "main.at".to_string(),
                "use std.hash.codepoint_hash\nfn main() i64 { return codepoint_hash(\"a\") }".to_string(),
            )],
            "app::main",
            &mut ctx,
        )
        .expect("assemble");
        let std_ids: BTreeSet<&str> = inputs
            .iter()
            .filter(|m| m.package == ace_core::source::packages::STDLIB_PACKAGE)
            .map(|m| m.id.as_str())
            .collect();
        assert!(std_ids.contains("hash"), "missing direct dep `hash`: {std_ids:?}");
        assert!(
            std_ids.contains("bytes"),
            "missing transitive dep `bytes` used by `hash`: {std_ids:?}"
        );
        assert!(
            !std_ids.contains("pgwire") && !std_ids.contains("x509"),
            "unrelated std modules should be pruned: {std_ids:?}"
        );
    }

    #[test]
    fn sys_pruning_keeps_httpfile_transitive_deps_and_excludes_mac_on_windows() {
        let mut ctx =
            PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        let inputs = assemble_stdlib_sys_inputs(
            &[(
                "main.at".to_string(),
                "use std.httpfile.download\nfn main() int { return 0 }".to_string(),
            )],
            "app::main",
            &mut ctx,
        )
        .expect("assemble sys");
        let std_ids: BTreeSet<&str> = inputs
            .iter()
            .filter(|m| m.package == ace_core::source::packages::STDLIB_PACKAGE)
            .map(|m| m.id.as_str())
            .collect();
        assert!(std_ids.contains("httpfile"), "{std_ids:?}");
        assert!(std_ids.contains("httpwire"), "httpfile depends on httpwire: {std_ids:?}");
        assert!(std_ids.contains("bytes"), "transitive bytes missing: {std_ids:?}");
        assert!(std_ids.contains("text"), "transitive text missing: {std_ids:?}");
        assert!(
            !std_ids.contains("sysplat_mac") && !std_ids.contains("sysplat_mac_proc"),
            "Windows sys assembly must not include macOS modules: {std_ids:?}"
        );
        assert!(
            !std_ids.contains("pgwire") && !std_ids.contains("x509"),
            "unrelated std modules should be pruned: {std_ids:?}"
        );
    }

    #[test]
    fn sys_pruning_preserves_sys_platform_modules_while_pruning_unrelated_aggregates() {
        let mut ctx =
            PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        let inputs = assemble_stdlib_sys_inputs(
            &[(
                "main.at".to_string(),
                "fn main() int { return 0 }".to_string(),
            )],
            "app::main",
            &mut ctx,
        )
        .expect("assemble sys bare");
        let std_ids: BTreeSet<&str> = inputs
            .iter()
            .filter(|m| m.package == ace_core::source::packages::STDLIB_PACKAGE)
            .map(|m| m.id.as_str())
            .collect();
        assert!(std_ids.contains("sysplat_win"), "sysplat_win missing: {std_ids:?}");
        assert!(std_ids.contains("file"), "file missing: {std_ids:?}");
        assert!(
            !std_ids.contains("pgwire") && !std_ids.contains("x509"),
            "unrelated aggregates should be pruned: {std_ids:?}"
        );
    }

    #[test]
    fn unknown_std_module_still_fails_missing_at_compile() {
        let mut ctx =
            PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
        let inputs = assemble_stdlib_aggregates_inputs(
            &[(
                "main.at".to_string(),
                "use std.nonexistent.foo\nfn main() int { return foo() }".to_string(),
            )],
            "app::main",
            &mut ctx,
        )
        .expect("assemble");
        let err = compile_assembled_aggregates_inputs(
            &inputs,
            "app::main",
            FrontBudget::WORK_OWNED_64MIB,
            &ctx,
        )
        .err()
        .expect("unknown std module must reject");
        assert_eq!(err[0].diagnostic.code, "source.module-missing", "{err:?}");
    }
}
