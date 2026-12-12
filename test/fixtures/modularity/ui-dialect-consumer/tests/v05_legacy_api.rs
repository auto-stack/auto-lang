//! PLAN-801 V05. Keep the original case IDs after retirement of the Box Dialect API.
//! The scoped DomainDialect port now owns rollback and error reporting.
//! Verify the shared host session at both the parser field and the dialect boundary.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use auto_diagnostics::error::{AutoError, SyntaxError};
use auto_host_runtime::session::CompilerSession;
use auto_ui_dialect::ir::{Expr, Stmt};
use auto_ui_dialect::DomainDialect;
use auto_ui_dialect::UiParser as Parser;
use auto_ui_dialect::{UiCode, UiStmt};
use dialect_api_consumer::{ExternalUiDialect, Probe};
use ui_dialect_consumer::{LegacyProbe, LegacyProbeDialect};

/// Core 方言经注册入口真实解析：`probe 7` → `Stmt::Expr(Int(7))`，
/// attempt/accept 计数证明真实派发与接管（非内建替跑——内建无 probe 关键字）。
#[test]
fn v05_legacy_trait_dialect_parses_via_old_registration() {
    let probe = Arc::new(LegacyProbe::default());
    let ast = Parser::from("probe 7")
        .with_session(CompilerSession::ui())
        .with_core_dialect(Box::new(LegacyProbeDialect::new(probe.clone())))
        .parse()
        .expect("Core 注册入口必须照常工作");
    assert_eq!(probe.attempts.load(Ordering::SeqCst), 1);
    assert_eq!(probe.accepts.load(Ordering::SeqCst), 1);
    assert!(matches!(&ast.stmts[0], Stmt::Expr(Expr::Int(7))));
}

/// 领域端口 `syntax_error(String)`：Core 方言的 Err 出口
/// 产出 Generic 语法错误且消息/位置正确（&str 直传——泛型形态的证据）。
#[test]
fn v05_legacy_generic_syntax_error_and_by_value_checkpoint() {
    let probe = Arc::new(LegacyProbe::default());
    let mut parser = Parser::from("probe )")
        .with_session(CompilerSession::ui())
        .with_core_dialect(Box::new(LegacyProbeDialect::new(probe)));
    let err = parser.parse_stmt().unwrap_err();
    match &err {
        AutoError::Syntax(SyntaxError::Generic { message, .. }) => {
            assert!(
                message.contains("probe expects an expression"),
                "诊断来自领域端口 syntax_error: {message}"
            );
        }
        other => panic!("expected Generic syntax error, got {other:?}"),
    }
    // 同一方言实现仍接受有效表达式。同一解析器的恢复另在 r1 验证。
    let ast2 = Parser::from("probe 3")
        .with_session(CompilerSession::ui())
        .with_core_dialect(Box::new(LegacyProbeDialect::new(Arc::new(
            LegacyProbe::default(),
        ))))
        .parse()
        .unwrap();
    assert!(matches!(&ast2.stmts[0], Stmt::Expr(Expr::Int(3))));
}

/// Host session round-trip through the public parser field.
#[test]
fn v05_session_type_identity_across_facades() {
    // 字段构造面（SDK builder 照常）。
    let s = CompilerSession::new(auto_host_runtime::session::Scenario::UI)
        .with_backend("gpui")
        .with_debug(false)
        .with_incremental(true);
    assert!(s.is_ui());
    assert_eq!(s.backend.as_deref(), Some("gpui"));
    assert!(!s.debug);
    assert!(s.incremental);

    let parser = Parser::from("").with_session(s);
    let via_api: CompilerSession = parser.session;
    assert!(via_api.is_ui());
    assert_eq!(via_api.backend.as_deref(), Some("gpui"));

    fn matches_ui(s: &auto_host_runtime::session::CompilerSession) -> bool {
        let d = ExternalUiDialect::new(Arc::new(Probe::default()));
        d.matches(s)
    }
    assert!(matches_ui(&via_api));
    assert!(matches_ui(&CompilerSession::ui()));
    assert!(!matches_ui(&CompilerSession::core()));

    let probe = Arc::new(Probe::default());
    let ast = Parser::from("model { count int = 1 }")
        .with_session(CompilerSession::ui())
        .parse_domain(&ExternalUiDialect::new(probe.clone()))
        .map(UiCode)
        .unwrap();
    assert!(matches!(
        ast.domain_stmts().next(),
        Some(UiStmt::ModelBlock(_))
    ));
    assert_eq!(probe.accepts.load(Ordering::SeqCst), 1);
}
