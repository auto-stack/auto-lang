//! PLAN-120（U06 041）永久回归：包内多级模块路径导入。
//!
//! 041 的 store 单元写 `use bps.navigation.filetree.tree_util: toggle_id`——
//! 首段是包名，中间各段是目录模块路径，末段是符号。此前 AGE 包面只认
//! `pkg.mod: item` 两段模块名，该行被解析成模块导入后符号无处绑定，报
//! `unknown function toggle_id`。判据：多级路径在同一包内绑定到目标单元的
//! 函数；缺单元/缺包仍具名拒绝。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(package: &str, id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: package.into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn compile(
    units: &[PackageModuleInput],
) -> Result<
    ace_core::source::age_package::AgePackageCompilation,
    Vec<ace_core::atom_text::Diagnostic>,
> {
    compile_age_package(
        units,
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
}

const TOOLS: &str = "pub fn bump(n int) int {\n    return n + 1\n}\n";

const DEEP_STORE: &str = "use helper.alpha.beta.tools: bump\n\n\
store DeepStore {\n\
    model { var count int = 0 }\n\
    on {\n\
        .Bump -> { .count = bump(.count) }\n\
    }\n\
}\n";

const APP: &str = "use deep_store: DeepStore\n\n\
widget App {\n\
    msg { Init }\n\
    model { var local int = 0 }\n\
    view { text .store.count { } }\n\
    on {\n\
        .Init -> {\n\
            .store.Bump()\n\
            .local = 1\n\
        }\n\
    }\n\
}\n";

fn units(include_tools: bool, tool_package: &str) -> Vec<PackageModuleInput> {
    let mut units = vec![
        unit("app", "deep_store", DEEP_STORE),
        unit("app", "main", APP),
    ];
    if include_tools {
        units.push(unit(tool_package, "alpha.beta.tools", TOOLS));
    }
    units
}

fn codes(diagnostics: &[ace_core::atom_text::Diagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

#[test]
fn p120_deep_package_module_import_binds_the_package_function() {
    compile(&units(true, "helper")).unwrap_or_else(|ds| {
        panic!("a 4-segment module path must bind: {}", codes(&ds).join(" | "))
    });
}

#[test]
fn p120_deep_package_module_import_needs_the_module_unit() {
    let diagnostics = compile(&units(false, "helper")).expect_err("a missing module must be refused");
    let joined = codes(&diagnostics).join("\n");
    assert!(
        joined.contains("alpha.beta.tools") && joined.contains("unknown module"),
        "the rejection must name the deep module path, got:\n{joined}"
    );
}

#[test]
fn p120_deep_package_module_import_needs_the_declared_package() {
    // 单元在，但包名与导入首段不符：同样具名拒绝（不做模糊匹配）。
    let diagnostics = compile(&units(true, "hidden")).expect_err("a mismatched package must be refused");
    let joined = codes(&diagnostics).join("\n");
    assert!(
        joined.contains("unknown module"),
        "the rejection must be a named module error, got:\n{joined}"
    );
}
