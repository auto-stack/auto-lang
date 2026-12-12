//! PLAN-801 V03. Combine a scoped UI domain with registered Core dialects.
//! Preserve registration order, hit counts and the original statement values.

use auto_ui_dialect::{DomainDialect, DomainParseContext, DomainStmt};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use auto_diagnostics::error::AutoResult;
use auto_host_runtime::session::CompilerSession;
use auto_ui_dialect::ir::{Expr, Stmt};
use auto_ui_dialect::UiParser as Parser;
use auto_ui_dialect::{UiCode, UiStmt};
use dialect_api_consumer::{ExternalUiDialect, Probe};
use ui_dialect_consumer::{LegacyProbe, LegacyProbeDialect};

/// 同一源文件中的 UI 与 Core 语句各由相应端口接管。
#[test]
fn v03_mixed_new_and_old_dialects_dispatch_independently() {
    let model_probe = Arc::new(Probe::default());
    let legacy_probe = Arc::new(LegacyProbe::default());
    let model_ast = Parser::from("model { count int = 1 }\nprobe 7")
        .with_core_dialect(Box::new(LegacyProbeDialect::new(legacy_probe.clone())))
        .with_session(CompilerSession::ui())
        .parse_domain(&ExternalUiDialect::new(model_probe.clone()))
        .map(UiCode)
        .expect("mixed UI and Core parse");
    assert_eq!(model_probe.accepts.load(Ordering::SeqCst), 1);
    assert_eq!(legacy_probe.accepts.load(Ordering::SeqCst), 1);
    assert!(matches!(
        model_ast.domain_stmts().next(),
        Some(UiStmt::ModelBlock(_))
    ));
    assert!(matches!(
        model_ast.core_stmts().next(),
        Some(Stmt::Expr(Expr::Int(7)))
    ));
}

/// 同段（Override）内按注册顺序咨询：先注册者先被调用，其 Ok(None) 让行后
/// 后注册者接管——新接口方言间同样遵循 778 冻结的同段顺序语义。
struct YieldingDialect {
    attempts: Arc<AtomicUsize>,
}

impl DomainDialect for YieldingDialect {
    type Output = std::convert::Infallible;
    fn matches(&self, _s: &CompilerSession) -> bool {
        true
    }
    fn keywords(&self) -> &'static [&'static str] {
        &["pick"]
    }
    fn try_parse_stmt(
        &self,
        _ctx: &mut dyn DomainParseContext,
        _keyword: &str,
    ) -> AutoResult<Option<DomainStmt<std::convert::Infallible>>> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        Ok(None)
    }
}

#[test]
fn v03_same_section_registration_order_is_consulted_in_order() {
    let first_attempts = Arc::new(AtomicUsize::new(0));
    let ast = Parser::from("pick")
        .with_session(CompilerSession::ui())
        .with_core_dialect(Box::new(YieldingDialect {
            attempts: first_attempts.clone(),
        }))
        .with_core_dialect(Box::new(RecordingPickerDialect::default()))
        .parse()
        .expect("让行后后注册方言接管 pick");
    assert_eq!(first_attempts.load(Ordering::SeqCst), 1, "先注册者先被咨询");
    assert!(
        matches!(&ast.stmts[0], Stmt::Expr(Expr::Int(11))),
        "后注册者接管 pick"
    );
}

struct RecordingPickerDialect {
    accepts: AtomicUsize,
}

impl Default for RecordingPickerDialect {
    fn default() -> Self {
        Self {
            accepts: AtomicUsize::new(0),
        }
    }
}

impl DomainDialect for RecordingPickerDialect {
    type Output = std::convert::Infallible;
    fn matches(&self, _s: &CompilerSession) -> bool {
        true
    }
    fn keywords(&self) -> &'static [&'static str] {
        &["pick"]
    }
    fn try_parse_stmt(
        &self,
        ctx: &mut dyn DomainParseContext,
        _keyword: &str,
    ) -> AutoResult<Option<DomainStmt<std::convert::Infallible>>> {
        self.accepts.fetch_add(1, Ordering::SeqCst);
        ctx.expect_keyword("pick")?;
        Ok(Some(DomainStmt::Core(Stmt::Expr(Expr::Int(11)))))
    }
}

/// 显式领域组合在 session 设置后仍由同一实例执行。
#[test]
fn v03_new_registration_survives_with_session() {
    let probe = Arc::new(Probe::default());
    let ast = Parser::from("model { count int = 1 }")
        .with_session(CompilerSession::ui())
        .parse_domain(&ExternalUiDialect::new(probe.clone()))
        .map(UiCode)
        .unwrap();
    assert_eq!(probe.accepts.load(Ordering::SeqCst), 1);
    assert!(matches!(
        ast.domain_stmts().next(),
        Some(UiStmt::ModelBlock(_))
    ));
}

/// Core 场景门控在新路径派发时生效：matches() 拒绝即零咨询。
#[test]
fn v03_core_scenario_gates_new_dialect_at_dispatch() {
    let probe = Arc::new(Probe::default());
    let ast = Parser::from("model = 1")
        .parse_domain(&ExternalUiDialect::new(probe.clone()))
        .expect("Core 下 model = 1 必须按普通赋值解析");
    assert_eq!(probe.attempts.load(Ordering::SeqCst), 0);
    assert_eq!(ast.items.len(), 1);
}
