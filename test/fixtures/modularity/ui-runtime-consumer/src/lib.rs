//! PLAN-814 runtime and external consumer type identity.
use auto_ui_runtime::ui::{auto_val, Component, View};
use auto_ui_runtime::{install_ui_host_capabilities, AutoResult, Parser};

/// V-03：canonical Component/View 类型可用（compile + run 形态）。
#[derive(Debug)]
pub struct ProbeCounter {
    pub count: i64,
}

impl Component for ProbeCounter {
    type Msg = i64;

    fn on(&mut self, msg: Self::Msg) {
        self.count += msg;
    }

    fn view(&self) -> View<Self::Msg> {
        View::col()
            .child(View::text(format!("count:{}", self.count)))
            .build()
    }
}

/// The runtime re-exports the actual dialect parser and neutral diagnostic result.
pub fn parser_identity_pin(code: &str) -> AutoResult<auto_ui_dialect::ir::Code> {
    let mut parser: auto_ui_dialect::UiParser =
        Parser::from(code).with_session(auto_host_runtime::session::CompilerSession::core());
    parser.parse()
}

pub fn assembled_vm_stdout(code: &str) -> String {
    use ace_av::console_host::{compile, ConsoleCapture};
    use ace_av_core::{
        av::{CancelFlag, ExecLimits},
        contract::ExecOutcome,
    };
    install_ui_host_capabilities();
    assert!(
        auto_host_runtime::host_runtime::host_capabilities::process_default_frame_provider()
            .is_some()
    );
    let mut cap = ConsoleCapture::default();
    let (outcome, _) = compile(code, "d_main")
        .unwrap()
        .run(
            &["console.stdout".into()],
            &ExecLimits::default(),
            &CancelFlag::new(false),
            &mut cap,
        )
        .unwrap();
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "{outcome:?}"
    );
    String::from_utf8(cap.stdout).unwrap()
}

/// The current compiler loads the runtime's original desktop widget asset.
pub fn desktop_asset_loads() -> bool {
    let src = include_str!("../../../../../../auto-ui/crates/auto-ui-runtime/assets/desktop.at");
    let ast = auto_ui_dialect::parse_ui_code(src).unwrap();
    let mut widgets = ast.domain_stmts().filter_map(|stmt| {
        if let auto_ui_dialect::UiStmt::WidgetDecl(decl) = stmt {
            Some(auto_ui_compiler::aura::extract_widget_from_decl(decl).unwrap())
        } else {
            None
        }
    });
    let widget = widgets.next().unwrap();
    assert!(widgets.next().is_none());
    let sfc = auto_ui_compiler::ui_gen::VueGenerator::new_shadcn()
        .generate_sfc(&widget)
        .unwrap();
    assert_eq!(sfc,include_str!("../../../../../../auto-ui/crates/auto-ui-compiler/test/a2vue/desktop_surface_asset/expected.vue"));
    true
}

/// auto_val 再导出同源（V-02：ui::auto_val 路径保持）。
pub fn auto_val_reexport_pin(v: auto_val::Value) -> auto_val::Value {
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan814_v03_canonical_component_builds() {
        let c = ProbeCounter { count: 7 };
        // view 构建不 panic 即 Component/View canonical 面工作。
        let _ = c.view();
    }

    #[test]
    fn plan814_v02_parser_identity() {
        let code = parser_identity_pin("fn main() int { return 1 }")
            .expect("core parse via runtime re-export");
        assert!(!code.stmts.is_empty());
    }

    #[test]
    fn plan814_v03_assembly_and_vm_stdout() {
        let out = assembled_vm_stdout("fn main() void { print(\"runtime-consumer-ok\") }");
        assert!(out.contains("runtime-consumer-ok"), "stdout: {out}");
    }

    #[test]
    fn plan814_v03_desktop_asset_dynamic_build() {
        assert!(desktop_asset_loads(), "desktop.at widget generation failed");
    }

    #[test]
    fn plan814_v02_auto_val_reexport() {
        let v = auto_val_reexport_pin(auto_val::Value::Int(3));
        assert_eq!(v, auto_val::Value::Int(3));
    }
}
