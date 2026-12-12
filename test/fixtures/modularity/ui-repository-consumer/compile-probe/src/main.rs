//! PLAN-831 C01–16 on the public owners after PLAN-1320.
//! Run default, lang-core and lang-core,ui-face separately.

fn noop_install_hook() {}

/// C01/C02/C03/C04/C05/C06/C15/C16——核心面（三种组合全部编译）。
fn core_face() -> usize {
    let mut proofs = 0usize;

    // C02：SDK 解析入口族——真实调用
    let code = auto_ui_dialect::parse_ui_code("let a = 1").expect("auto_ui_dialect::parse_ui_code");
    let _ = code;
    let preserved = auto_ui_dialect::parse_core_code("let a = 1").expect("parse_preserve_error");
    let _ = preserved;
    proofs += 2;

    // C06：公开回调 seam——真实安装 no-op 回调（探针自有进程内全局钩子）
    auto_host_runtime::runtime_globals::set_ui_host_install_hook(noop_install_hook);
    proofs += 1;

    // C03–05. Run the current AV console entry through its bytecode loader,
    // with a bounded execution policy and output capture. Keep the Rust exit public.
    let program = ace_av::console_host::compile("fn main() void { print(42) }", "d_main").unwrap();
    assert!(!program.wire().is_empty());
    let mut capture = ace_av::console_host::ConsoleCapture::default();
    let (result, _) = program
        .run(
            &["console.stdout".into()],
            &ace_av_core::av::ExecLimits::default(),
            &ace_av_core::av::CancelFlag::new(false),
            &mut capture,
        )
        .unwrap();
    assert!(matches!(
        result,
        ace_av_core::contract::ExecOutcome::Success { .. }
    ));
    assert_eq!(capture.stdout, b"42\n");
    let _trans = auto_lang_ace_host::rust_transpile::transpile_scalar_source;
    proofs += 3;

    // C01. The dialect parser now owns its scope, registry and current token.
    fn touch_parser_pub_fields(p: &auto_ui_dialect::UiParser) {
        let _scope = &p.scope;
        let _registry = &p.type_registry;
        let _cur = &p.cur;
    }
    touch_parser_pub_fields(&auto_ui_dialect::UiParser::from("let a = 1"));
    proofs += 1;

    // C15/C16：方言前端提供的类型推断上下文与共享类型表
    fn _c15(_: Option<&auto_ui_dialect::frontend::infer::InferenceContext>) {}
    fn _c16(_: Option<&auto_ui_dialect::frontend::type_registry::SharedTypeRegistry>) {}
    let _ = (&_c15, &_c16);
    proofs += 2;

    proofs
}

/// C08..C13 + 跨包类型传递/单源身份——UI 面（default 与显式 UI 组合编译）。
#[cfg(feature = "ui-face")]
fn ui_face() -> usize {
    let mut proofs = 0usize;

    // C11：UIC 指纹（真调用）
    let _fingerprint = auto_ui_compiler::generator_fingerprint();
    proofs += 1;

    // C08/C09/C10/C12/C13：模块面 pub 项类型引用（编译即证据）
    fn _c08(_: Option<auto_ui_compiler::ui_gen::shared::SharedGen>) {}
    fn _c09(_: Option<auto_ui_compiler::aura::AuraWidget>) {}
    fn _c10(_: Option<auto_ui_compiler::a2ui::A2UIError>) {}
    fn _c12(_: Option<auto_ui_runtime::native_proxy::BackProxyConfig>) {}
    fn _c13(_: Option<auto_ui_runtime::host_adapters::dialog::ParentedOsDialogProvider>) {}
    let _ = (&_c08, &_c09, &_c10, &_c12, &_c13);
    proofs += 5;

    // 跨 SDK/UI 轻数据类型传递：auto_val::Node（SDK 单源轻数据）流入
    // UI runtime 的 node_converter——同一 nominal 类型跨包可用。
    let node = auto_val::Node::new("text").with_arg("hello");
    let view = auto_ui_runtime::ui::node_converter::convert_node(&node);
    assert!(view.is_ok(), "convert_node 应接受 SDK auto_val::Node");
    proofs += 1;

    // nominal 类型身份：runtime 再导出的 Parser 与 SDK 原始 Parser 同一类型
    // （编译期即约束——不同源的同名类型在此无法通过）。
    fn same_type<T>(_: &T, _: &T) {}
    fn parser_identity(p: &auto_ui_dialect::UiParser) {
        let via_runtime: &auto_ui_runtime::Parser = p;
        same_type(p, via_runtime);
    }
    let _ = parser_identity;
    proofs += 1;

    proofs
}

/// C07/C14. The Iced facade must re-export the compiler lookup directly.
#[cfg(feature = "iced-face")]
fn iced_face() -> usize {
    let mut proofs = 0usize;

    // C14：动态构建管线族——has_ui_keywords 真调用
    assert!(
        auto_ui_runtime::has_ui_keywords("widget W { view { col { text \"hi\" } } }"),
        "has_ui_keywords 应识别 widget 源"
    );
    proofs += 1;

    // C07：ui 再导出面——新旧路径同一函数体（i18n_lookup 单源=compiler，
    // 指针级同一性是运行时可观察的单源 oracle）
    let runtime_lookup: fn(&str) -> Option<String> = auto_ui_runtime::ui::i18n_lookup::lookup;
    let direct_lookup: fn(&str) -> Option<String> = auto_ui_compiler::i18n_lookup::lookup;
    assert!(
        std::ptr::eq(runtime_lookup as *const (), direct_lookup as *const ()),
        "auto_ui_runtime::ui::i18n_lookup::lookup 与 auto_ui_compiler 直依赖必须是同一函数体"
    );
    proofs += 1;

    proofs
}

fn main() {
    let core = core_face();
    #[cfg(feature = "ui-face")]
    let ui = ui_face();
    #[cfg(not(feature = "ui-face"))]
    let ui = 0;
    #[cfg(feature = "iced-face")]
    let iced = iced_face();
    #[cfg(not(feature = "iced-face"))]
    let iced = 0;
    println!(
        "plan831-compile-probe: core face {} 项 + ui face {} 项 + iced face {} 项实编通过",
        core, ui, iced
    );
}
