//! PLAN-1336. External Core probe using the same scoped DomainDialect port
//! as the external model consumer. Keep the PLAN-778 error and rollback oracles.

use auto_ui_dialect::{DomainDialect, DomainParseContext, DomainStmt};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use auto_diagnostics::error::AutoResult;
use auto_host_runtime::session::{CompilerSession, Scenario};
use auto_ui_dialect::ir::{Expr, Stmt};

/// 探针计数：证明Core 方言真实被派发（attempt）与真实接管（accept）。
#[derive(Default)]
pub struct LegacyProbe {
    pub attempts: AtomicUsize,
    pub accepts: AtomicUsize,
}

/// Core 探针方言（PLAN-778 公开面钉子，PLAN-801 后保留）：
/// `probe <expr>` → `Stmt::Expr(expr)`。on/fn 体内让行（镜像内建护栏）。
pub struct LegacyProbeDialect {
    probe: Arc<LegacyProbe>,
}

impl LegacyProbeDialect {
    pub fn new(probe: Arc<LegacyProbe>) -> Self {
        Self { probe }
    }
}

impl DomainDialect for LegacyProbeDialect {
    type Output = std::convert::Infallible;
    fn matches(&self, session: &CompilerSession) -> bool {
        session.scenario == Scenario::UI
    }

    fn keywords(&self) -> &'static [&'static str] {
        &["probe"]
    }

    fn try_parse_stmt(
        &self,
        b: &mut dyn DomainParseContext,
        keyword: &str,
    ) -> AutoResult<Option<DomainStmt<std::convert::Infallible>>> {
        if keyword != "probe" {
            return Ok(None);
        }
        if b.in_on_body() || b.in_fn_body() {
            return Ok(None);
        }
        self.probe.attempts.fetch_add(1, Ordering::SeqCst);
        b.expect_keyword("probe")?;
        // Keep the diagnostic anchored immediately after the probe keyword.
        let cp = b.checkpoint();
        match b.parse_expr() {
            Ok(expr) => {
                self.probe.accepts.fetch_add(1, Ordering::SeqCst);
                Ok(Some(DomainStmt::Core(Stmt::Expr(expr))))
            }
            Err(_) => {
                b.restore(cp)?;
                Err(b.syntax_error("probe expects an expression after the keyword".into()))
            }
        }
    }
}

/// Expr 构造便利（driver 测试用）：整数字面量。
pub fn int_expr(i: i32) -> Expr {
    Expr::Int(i)
}
